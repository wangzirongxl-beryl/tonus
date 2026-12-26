#!/usr/bin/env python3
"""Deterministic golden WAV/JSON DSP test corpus generator for Tonus (W0.3).

Pure Python stdlib (zero numpy/scipy requirement) so hashes are byte-for-byte
reproducible across macOS arm64 and Linux x86_64 without committing bulky
WAV blobs into Git.

Usage:
  python3 contracts/corpus/generate_corpus.py --out-dir /tmp/tonus_corpus --write-manifest contracts/corpus/manifest.json
  python3 contracts/corpus/generate_corpus.py --out-dir /tmp/tonus_corpus --verify contracts/corpus/manifest.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
from pathlib import Path
import random
import struct
import sys
import wave
from typing import Any

SEED = 20261221
TWO_PI = 2.0 * math.pi
SAMPLE_RATES = (44100, 48000, 96000)


def write_wav_pcm16(path: Path, sample_rate: int, samples: list[float]) -> str:
    path.parent.mkdir(parents=True, exist_ok=True)
    peak = max((abs(s) for s in samples), default=0.0)
    scale = 0.85 / peak if peak > 0.99 else 1.0
    frames = bytearray()
    for s in samples:
        v = max(-1.0, min(1.0, s * scale))
        iv = int(round(v * 32767.0))
        frames.extend(struct.pack("<h", iv))
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate)
        wf.writeframes(bytes(frames))
    return hashlib.sha256(path.read_bytes()).hexdigest()


def synth_string_tone(
    sample_rate: int,
    duration_s: float,
    f0_hz: float,
    harmonics: list[tuple[int, float, float]],
    *,
    inharmonicity_b: float = 0.0,
    attack_s: float = 0.008,
    pluck_sharp_cents: float = 0.0,
    noise_level: float = 0.0,
    rng: random.Random,
) -> list[float]:
    n = int(round(sample_rate * duration_s))
    out: list[float] = [0.0] * n
    phases = [0.0] * len(harmonics)
    for i in range(n):
        t = i / sample_rate
        # Brief initial pluck pitch excursion decays exponentially over 25 ms
        bend_cents = pluck_sharp_cents * math.exp(-t / 0.025) if pluck_sharp_cents else 0.0
        bend_ratio = 2.0 ** (bend_cents / 1200.0)
        env_attack = 1.0 if attack_s <= 0.0 else min(1.0, t / attack_s)
        acc = 0.0
        for idx, (h_num, amp, tau_s) in enumerate(harmonics):
            f_n = h_num * f0_hz * math.sqrt(1.0 + inharmonicity_b * (h_num * h_num)) * bend_ratio
            if f_n >= sample_rate * 0.48:
                continue
            phases[idx] += TWO_PI * f_n / sample_rate
            acc += amp * math.exp(-t / tau_s) * math.sin(phases[idx])
        sample = env_attack * acc
        if noise_level > 0.0:
            sample += rng.gauss(0.0, noise_level)
        out[i] = sample * 0.5
    return out


def synth_mains_hum(
    sample_rate: int,
    duration_s: float,
    f0_hz: float,
    h2_ratio: float,
    rng: random.Random,
) -> list[float]:
    n = int(round(sample_rate * duration_s))
    out: list[float] = [0.0] * n
    for i in range(n):
        t = i / sample_rate
        val = math.sin(TWO_PI * f0_hz * t) + h2_ratio * math.sin(TWO_PI * (2.0 * f0_hz) * t)
        out[i] = 0.35 * val + rng.gauss(0.0, 0.0005)
    return out


def synth_speech_glide(sample_rate: int, duration_s: float, f_start: float, f_end: float, rng: random.Random) -> list[float]:
    n = int(round(sample_rate * duration_s))
    out: list[float] = [0.0] * n
    phase = 0.0
    for i in range(n):
        t = i / sample_rate
        u = t / duration_s
        f_inst = f_start + (f_end - f_start) * u + 12.0 * math.sin(TWO_PI * 5.8 * t)
        phase += TWO_PI * f_inst / sample_rate
        env = math.sin(math.pi * u)
        breath = rng.gauss(0.0, 0.14)
        out[i] = 0.35 * env * (0.6 * math.sin(phase) + 0.3 * math.sin(2.0 * phase) + breath)
    return out


def synth_pink_noise(sample_rate: int, duration_s: float, rng: random.Random) -> list[float]:
    n = int(round(sample_rate * duration_s))
    b0 = b1 = b2 = b3 = b4 = b5 = b6 = 0.0
    out: list[float] = [0.0] * n
    for i in range(n):
        white = rng.gauss(0.0, 0.25)
        b0 = 0.99886 * b0 + white * 0.0555179
        b1 = 0.99332 * b1 + white * 0.0750759
        b2 = 0.96900 * b2 + white * 0.1538520
        b3 = 0.86650 * b3 + white * 0.3104856
        b4 = 0.55000 * b4 + white * 0.5329522
        b5 = -0.7616 * b5 - white * 0.0168980
        out[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.08
        b6 = white * 0.115926
    return out


def synth_claps(sample_rate: int, duration_s: float, rng: random.Random) -> list[float]:
    n = int(round(sample_rate * duration_s))
    out: list[float] = [0.0] * n
    for offset_s in (0.15, 0.45, 0.78):
        start = int(round(offset_s * sample_rate))
        clap_len = int(round(0.045 * sample_rate))
        for j in range(clap_len):
            idx = start + j
            if idx >= n:
                break
            t = j / sample_rate
            out[idx] += 0.8 * math.exp(-t / 0.008) * rng.gauss(0.0, 1.0)
    return out


def synth_chime_loopback(
    sample_rate: int,
    duration_s: float,
    f0_hz: float,
    harmonics: list[tuple[int, float, float]],
    chime_start_s: float,
    chime_dur_s: float,
    chime_amp: float,
    rng: random.Random,
) -> list[float]:
    out = synth_string_tone(
        sample_rate,
        duration_s,
        f0_hz,
        harmonics,
        inharmonicity_b=0.00012,
        attack_s=0.006,
        pluck_sharp_cents=6.0,
        noise_level=0.0015,
        rng=rng,
    )
    start = int(round(chime_start_s * sample_rate))
    length = int(round(chime_dur_s * sample_rate))
    for j in range(length):
        idx = start + j
        if idx >= len(out):
            break
        t = j / sample_rate
        env = min(1.0, t / 0.008) * math.exp(-t / 0.14)
        # C6 (1046.50 Hz) + 2nd harmonic (2093.0 Hz) self-chime loopback
        out[idx] += chime_amp * env * (
            math.sin(TWO_PI * 1046.5 * t) + 0.25 * math.sin(TWO_PI * 2093.0 * t)
        )
    return out


def synth_hum50_stack_tone(
    sample_rate: int,
    duration_s: float,
    prelude_s: float,
    f0_hz: float,
    harmonics: list[tuple[int, float, float]],
    gain: float,
    rng: random.Random,
) -> list[float]:
    n = int(round(sample_rate * duration_s))
    prelude_n = int(round(prelude_s * sample_rate))
    out: list[float] = [0.0] * n
    # Chinese 50 Hz mains hum stack + room noise floor
    for i in range(n):
        t = i / sample_rate
        hum = (
            0.0014 * math.sin(TWO_PI * 49.8 * t)
            + 0.00045 * math.sin(TWO_PI * 99.6 * t)
            + 0.00028 * math.sin(TWO_PI * 149.4 * t)
        )
        out[i] = hum + rng.gauss(0.0, 0.0008)
    tone = synth_string_tone(
        sample_rate,
        duration_s - prelude_s,
        f0_hz,
        harmonics,
        inharmonicity_b=0.00012,
        attack_s=0.008,
        pluck_sharp_cents=8.0,
        noise_level=0.0,
        rng=rng,
    )
    for j, v in enumerate(tone):
        idx = prelude_n + j
        if idx < n:
            out[idx] += v * (gain / 0.5)
    return out


def synth_body_coupled_d3(
    sample_rate: int,
    duration_s: float,
    f0_hz: float,
    h1_shift_cents: float,
    rng: random.Random,
) -> list[float]:
    n = int(round(sample_rate * duration_s))
    out: list[float] = [0.0] * n
    h1_hz = f0_hz * (2.0 ** (h1_shift_cents / 1200.0))
    partials = [
        (h1_hz, 1.0, 0.34),
        (2.0 * f0_hz, 0.55, 2.2),
        (3.0 * f0_hz, 0.35, 1.8),
        (4.0 * f0_hz, 0.22, 1.4),
        (5.0 * f0_hz, 0.15, 1.2),
        (6.0 * f0_hz, 0.10, 1.0),
        (7.0 * f0_hz, 0.07, 0.85),
        (8.0 * f0_hz, 0.05, 0.70),
    ]
    for i in range(n):
        t = i / sample_rate
        env_atk = min(1.0, t / 0.006)
        acc = 0.0
        for freq, amp, tau in partials:
            if freq >= sample_rate * 0.48:
                continue
            acc += amp * math.exp(-t / tau) * math.sin(TWO_PI * freq * t)
        out[i] = 0.45 * env_atk * acc + rng.gauss(0.0, 0.0012)
    return out


def synth_speech_glide_burst(sample_rate: int, duration_s: float, rng: random.Random) -> list[float]:
    n = int(round(sample_rate * duration_s))
    out: list[float] = [0.0] * n
    # Multi-syllable Mandarin-like tone glides between 120 and 205 Hz with brief gaps
    segments = [
        (0.08, 0.42, 130.0, 198.0),
        (0.50, 0.82, 205.0, 122.0),
        (0.92, 1.28, 145.0, 192.0),
        (1.38, 1.72, 188.0, 125.0),
    ]
    for t0, t1, f_a, f_b in segments:
        i0 = int(round(t0 * sample_rate))
        i1 = min(n, int(round(t1 * sample_rate)))
        dur = max(1e-3, t1 - t0)
        phase = 0.0
        for i in range(i0, i1):
            t = (i - i0) / sample_rate
            u = t / dur
            f_inst = f_a + (f_b - f_a) * u + 8.0 * math.sin(TWO_PI * 6.2 * t)
            phase += TWO_PI * f_inst / sample_rate
            env = math.sin(math.pi * u)
            out[i] += 0.30 * env * (
                0.55 * math.sin(phase)
                + 0.35 * math.sin(2.0 * phase)
                + 0.15 * math.sin(3.0 * phase)
                + rng.gauss(0.0, 0.12)
            )
    return out


def synth_unmuted_arpeggio(
    sample_rate: int,
    spacing_s: float,
    tail_s: float,
    rng: random.Random,
) -> list[float]:
    notes = [
        (40, 0.10, 2.8, [(1, 0.05, 2.2), (2, 1.0, 2.6), (3, 0.30, 2.0), (4, 0.22, 1.6), (5, 0.10, 1.3)]),
        (45, 0.10, 2.4, [(1, 0.85, 2.4), (2, 0.55, 1.9), (3, 0.30, 1.5), (4, 0.18, 1.2)]),
        (50, 0.10, 2.2, [(1, 0.90, 2.2), (2, 0.55, 1.8), (3, 0.28, 1.4), (4, 0.15, 1.1)]),
        (55, 0.10, 1.9, [(1, 0.85, 1.9), (2, 0.45, 1.5), (3, 0.25, 1.2), (4, 0.16, 1.0)]),
        (59, 0.10, 1.6, [(1, 0.85, 1.6), (2, 0.48, 1.3), (3, 0.28, 1.0), (4, 0.14, 0.8)]),
        (64, 0.10, 1.4, [(1, 0.30, 1.4), (2, 0.95, 1.3), (3, 0.35, 1.1), (4, 0.22, 0.9), (5, 0.12, 0.7)]),
    ]
    total_s = len(notes) * spacing_s + tail_s
    n = int(round(sample_rate * total_s))
    out: list[float] = [rng.gauss(0.0, 0.0005) for _ in range(n)]
    for idx, (midi, start_offset, dur_s, harms) in enumerate(notes):
        start_s = start_offset + idx * spacing_s
        tone = synth_string_tone(
            sample_rate,
            dur_s,
            midi_to_hz(midi),
            harms,
            inharmonicity_b=0.00010,
            attack_s=0.006,
            pluck_sharp_cents=6.0,
            noise_level=0.0,
            rng=rng,
        )
        i0 = int(round(start_s * sample_rate))
        for j, v in enumerate(tone):
            if i0 + j < n:
                out[i0 + j] += v * 0.75
    return out


def midi_to_hz(midi: float, a4: float = 440.0) -> float:
    return a4 * (2.0 ** ((midi - 69.0) / 12.0))


def build_fixture_specs() -> list[dict[str, Any]]:
    specs: list[dict[str, Any]] = []

    # 1. Steel acoustic/electric (44.1 / 48 / 96 kHz): E2-E4 + 7-str B1 + 8-str F#1
    steel_harmonics = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1), (5, 0.3, 0.85)]
    steel_notes = [("f_sharp1", 30), ("b1", 35), ("e2", 40), ("a2", 45), ("d3", 50), ("g3", 55), ("b3", 59), ("e4", 64)]
    for sr in SAMPLE_RATES:
        for label, midi in steel_notes:
            f0 = round(midi_to_hz(midi), 4)
            specs.append({
                "id": f"steel_{label}_{sr}",
                "category": "steel",
                "instrument": "guitar",
                "string_material": "steel",
                "sample_rate_hz": sr,
                "duration_s": 1.25,
                "expected_freq_hz": f0,
                "expected_lock": True,
                "median_cents_budget": 0.5,
                "p95_cents_budget": 1.0,
                "lock_latency_ms_budget": 120,
                "params": {"harmonics": steel_harmonics, "inharmonicity_b": 0.00012, "attack_s": 0.006, "pluck_sharp_cents": 9.0, "noise_level": 0.002},
            })

    # 2. Nylon classical (44.1 / 48 / 96 kHz)
    nylon_harmonics = [(1, 1.0, 1.3), (2, 0.48, 0.9), (3, 0.22, 0.65), (4, 0.09, 0.45)]
    nylon_notes = [("e2", 40), ("a2", 45), ("d3", 50), ("g3", 55), ("b3", 59), ("e4", 64)]
    for sr in SAMPLE_RATES:
        for label, midi in nylon_notes:
            f0 = round(midi_to_hz(midi), 4)
            specs.append({
                "id": f"nylon_{label}_{sr}",
                "category": "nylon",
                "instrument": "guitar",
                "string_material": "nylon",
                "sample_rate_hz": sr,
                "duration_s": 1.2,
                "expected_freq_hz": f0,
                "expected_lock": True,
                "median_cents_budget": 0.5,
                "p95_cents_budget": 1.0,
                "lock_latency_ms_budget": 140,
                "params": {"harmonics": nylon_harmonics, "inharmonicity_b": 0.00008, "attack_s": 0.014, "pluck_sharp_cents": 4.0, "noise_level": 0.0015},
            })

    # 3. Bass 4- & 5-string incl. B0 (30.87 Hz) weak fundamental (-18 dB H1 vs H2)
    bass_weak_h = [(1, 0.1259, 2.8), (2, 1.0, 2.4), (3, 0.72, 1.9), (4, 0.45, 1.5), (5, 0.28, 1.2)]
    bass_notes = [("b0_weak", 23), ("e1_weak", 28), ("a1", 33), ("d2", 38), ("g2", 43)]
    for sr in SAMPLE_RATES:
        for label, midi in bass_notes:
            f0 = round(midi_to_hz(midi), 4)
            specs.append({
                "id": f"bass_{label}_{sr}",
                "category": "bass",
                "instrument": "bass",
                "string_material": "steel",
                "sample_rate_hz": sr,
                "duration_s": 1.5,
                "expected_freq_hz": f0,
                "expected_lock": True,
                "median_cents_budget": 1.0,
                "octave_error_budget": 0.0,
                "params": {"harmonics": bass_weak_h, "inharmonicity_b": 0.00018, "attack_s": 0.010, "pluck_sharp_cents": 6.0, "noise_level": 0.0015},
            })

    # 4. Ukulele High-G & Low-G
    uke_harmonics = [(1, 1.0, 0.9), (2, 0.52, 0.7), (3, 0.26, 0.5), (4, 0.12, 0.35)]
    uke_notes = [("g3_low", 55), ("c4", 60), ("e4", 64), ("g4_high", 67), ("a4", 69)]
    for sr in SAMPLE_RATES:
        for label, midi in uke_notes:
            f0 = round(midi_to_hz(midi), 4)
            specs.append({
                "id": f"ukulele_{label}_{sr}",
                "category": "ukulele",
                "instrument": "ukulele",
                "string_material": "nylon",
                "sample_rate_hz": sr,
                "duration_s": 1.0,
                "expected_freq_hz": f0,
                "expected_lock": True,
                "median_cents_budget": 0.5,
                "params": {"harmonics": uke_harmonics, "inharmonicity_b": 0.00005, "attack_s": 0.009, "pluck_sharp_cents": 5.0, "noise_level": 0.001},
            })

    # 5. Inharmonicity sweep at 48 kHz: B in [0, 5e-4]
    for idx, b_val in enumerate((0.0, 0.00005, 0.00015, 0.0003, 0.0005)):
        specs.append({
            "id": f"inharm_e2_b{idx}_48000",
            "category": "inharmonicity",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": 48000,
            "duration_s": 1.4,
            "expected_freq_hz": round(midi_to_hz(40), 4),
            "expected_lock": True,
            "median_cents_budget": 1.5,
            "params": {"harmonics": steel_harmonics, "inharmonicity_b": b_val, "attack_s": 0.006, "pluck_sharp_cents": 0.0, "noise_level": 0.001},
        })

    # 6. Mains hum rejection (50/60 Hz +/- 1.5 Hz, < 3% H2) vs real detuned low string at 58 Hz
    for sr in SAMPLE_RATES:
        for hum_hz in (48.5, 50.0, 51.5, 58.5, 60.0, 61.5):
            specs.append({
                "id": f"hum_{str(hum_hz).replace('.', 'p')}hz_{sr}",
                "category": "mains_hum",
                "instrument": "guitar",
                "string_material": "steel",
                "sample_rate_hz": sr,
                "duration_s": 1.2,
                "expected_freq_hz": None,
                "expected_lock": False,
                "false_lock_budget": 0.0,
                "params": {"kind": "hum", "f0_hz": hum_hz, "h2_ratio": 0.025},
            })
        specs.append({
            "id": f"real_detuned_string_58hz_{sr}",
            "category": "mains_hum_control",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.25,
            "expected_freq_hz": 58.0,
            "expected_lock": True,
            "median_cents_budget": 1.0,
            "params": {"harmonics": steel_harmonics, "inharmonicity_b": 0.00012, "attack_s": 0.006, "pluck_sharp_cents": 0.0, "noise_level": 0.001},
        })

    # 7. Speech glides, pink noise, claps (44.1 / 48 kHz)
    for sr in (44100, 48000):
        specs.append({
            "id": f"speech_glide_{sr}",
            "category": "noise_rejection",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.2,
            "expected_freq_hz": None,
            "expected_lock": False,
            "false_lock_budget": 0.0,
            "params": {"kind": "speech", "f_start": 115.0, "f_end": 265.0},
        })
        specs.append({
            "id": f"pink_noise_{sr}",
            "category": "noise_rejection",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.0,
            "expected_freq_hz": None,
            "expected_lock": False,
            "false_lock_budget": 0.0,
            "params": {"kind": "pink"},
        })
        specs.append({
            "id": f"claps_{sr}",
            "category": "noise_rejection",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.0,
            "expected_freq_hz": None,
            "expected_lock": False,
            "false_lock_budget": 0.0,
            "params": {"kind": "claps"},
        })

    # 8. Adversarial real-guitar fixtures (+18 -> 122 total)
    # 8a. Missing-fundamental E2 (H1=-40 dB, H3=-18 dB, H5=-34 dB re: H2)
    missing_fund_e2_h = [
        (1, 0.010, 2.2), (2, 1.0, 2.2), (3, 0.1259, 1.9), (4, 0.080, 1.6),
        (5, 0.020, 1.3), (6, 0.030, 1.1), (7, 0.015, 0.9), (8, 0.010, 0.8),
    ]
    for sr in SAMPLE_RATES:
        specs.append({
            "id": f"adv_missing_fund_e2_{sr}",
            "category": "adversarial",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.5,
            "expected_freq_hz": round(midi_to_hz(40), 4),
            "expected_lock": True,
            "median_cents_budget": 1.5,
            "octave_error_budget": 0.0,
            "params": {"harmonics": missing_fund_e2_h, "inharmonicity_b": 0.00012, "attack_s": 0.006, "pluck_sharp_cents": 6.0, "noise_level": 0.0012},
        })

    # 8b. Dipole-boosted E4 (H2=+13 dB re: H1)
    dipole_e4_h = [
        (1, 0.2239, 1.4), (2, 1.0, 1.3), (3, 0.28, 1.1), (4, 0.18, 0.95), (5, 0.08, 0.8), (6, 0.04, 0.65),
    ]
    for sr in SAMPLE_RATES:
        specs.append({
            "id": f"adv_dipole_e4_{sr}",
            "category": "adversarial",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.4,
            "expected_freq_hz": round(midi_to_hz(64), 4),
            "expected_lock": True,
            "median_cents_budget": 1.5,
            "octave_error_budget": 0.0,
            "params": {"harmonics": dipole_e4_h, "inharmonicity_b": 0.00010, "attack_s": 0.006, "pluck_sharp_cents": 6.0, "noise_level": 0.0012},
        })

    # 8c. Self-chime loopback (A2 + C6 1046.5 Hz @ -22 dBFS during sustain)
    for sr in SAMPLE_RATES:
        specs.append({
            "id": f"adv_chime_loopback_a2_{sr}",
            "category": "adversarial",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.5,
            "expected_freq_hz": round(midi_to_hz(45), 4),
            "expected_lock": True,
            "median_cents_budget": 1.0,
            "max_cents_budget": 15.0,
            "octave_error_budget": 0.0,
            "params": {"kind": "chime_loopback", "harmonics": steel_harmonics, "chime_start_s": 0.55, "chime_dur_s": 0.40, "chime_amp": 0.11},
        })

    # 8d. Chinese 50 Hz mains hum stack (49.8 + 99.6 + 149.4 Hz) + weak E2 / A2 / D3
    for label, midi, gain in (("e2", 40, 0.10), ("a2", 45, 0.10), ("d3", 50, 0.10)):
        specs.append({
            "id": f"adv_hum50_stack_{label}_48000",
            "category": "adversarial",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": 48000,
            "duration_s": 1.8,
            "expected_freq_hz": round(midi_to_hz(midi), 4),
            "expected_lock": True,
            "eval_start_ms": 600,
            "median_cents_budget": 1.5,
            "octave_error_budget": 0.0,
            "params": {"kind": "hum50_stack", "prelude_s": 0.30, "harmonics": steel_harmonics, "gain": gain},
        })

    # 8e. Body-coupled D3 (H1 shifted -19c from H2..H8)
    for sr in SAMPLE_RATES:
        specs.append({
            "id": f"adv_body_coupled_d3_{sr}",
            "category": "adversarial",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": sr,
            "duration_s": 1.6,
            "expected_freq_hz": round(midi_to_hz(50), 4),
            "expected_lock": True,
            "eval_start_ms": 300,
            "median_cents_budget": 2.0,
            "octave_error_budget": 0.0,
            "params": {"kind": "body_coupled_d3", "h1_shift_cents": -19.0},
        })

    # 8f. Multi-syllable speech glide burst (120-205 Hz) -> 0 false locks
    specs.append({
        "id": "adv_speech_glide_burst_48000",
        "category": "adversarial_reject",
        "instrument": "guitar",
        "string_material": "steel",
        "sample_rate_hz": 48000,
        "duration_s": 1.8,
        "expected_freq_hz": None,
        "expected_lock": False,
        "false_lock_budget": 0.0,
        "params": {"kind": "speech_glide_burst"},
    })

    # 8g. Unmuted 6-string arpeggios (0.4 s and 1.2 s spacing)
    for label, spacing_s, tail_s in (("0p4s", 0.4, 0.8), ("1p2s", 1.2, 1.0)):
        std_midis = [40, 45, 50, 55, 59, 64]
        expected_seq = [
            {
                "t_start_s": round(0.10 + idx * spacing_s + 0.14, 3),
                "t_end_s": round(0.10 + (idx + 1) * spacing_s, 3),
                "expected_freq_hz": round(midi_to_hz(m), 4),
            }
            for idx, m in enumerate(std_midis)
        ]
        specs.append({
            "id": f"adv_unmuted_arpeggio_{label}_48000",
            "category": "adversarial_sequence",
            "instrument": "guitar",
            "string_material": "steel",
            "sample_rate_hz": 48000,
            "duration_s": round(6 * spacing_s + tail_s, 3),
            "expected_freq_hz": None,
            "expected_lock": True,
            "expected_sequence": expected_seq,
            "median_cents_budget": 3.0,
            "octave_error_budget": 0.0,
            "params": {"kind": "unmuted_arpeggio", "spacing_s": spacing_s, "tail_s": tail_s},
        })

    return specs


def render_fixture(spec: dict[str, Any], rng: random.Random) -> list[float]:
    p = spec["params"]
    sr = spec["sample_rate_hz"]
    dur = spec["duration_s"]
    kind = p.get("kind", "string")
    if kind == "hum":
        return synth_mains_hum(sr, dur, p["f0_hz"], p["h2_ratio"], rng)
    if kind == "speech":
        return synth_speech_glide(sr, dur, p["f_start"], p["f_end"], rng)
    if kind == "speech_glide_burst":
        return synth_speech_glide_burst(sr, dur, rng)
    if kind == "pink":
        return synth_pink_noise(sr, dur, rng)
    if kind == "claps":
        return synth_claps(sr, dur, rng)
    if kind == "chime_loopback":
        return synth_chime_loopback(sr, dur, spec["expected_freq_hz"], p["harmonics"], p["chime_start_s"], p["chime_dur_s"], p["chime_amp"], rng)
    if kind == "hum50_stack":
        return synth_hum50_stack_tone(sr, dur, p["prelude_s"], spec["expected_freq_hz"], p["harmonics"], p["gain"], rng)
    if kind == "body_coupled_d3":
        return synth_body_coupled_d3(sr, dur, spec["expected_freq_hz"], p["h1_shift_cents"], rng)
    if kind == "unmuted_arpeggio":
        return synth_unmuted_arpeggio(sr, p["spacing_s"], p["tail_s"], rng)
    return synth_string_tone(
        sr,
        dur,
        spec["expected_freq_hz"],
        p["harmonics"],
        inharmonicity_b=p.get("inharmonicity_b", 0.0),
        attack_s=p.get("attack_s", 0.008),
        pluck_sharp_cents=p.get("pluck_sharp_cents", 0.0),
        noise_level=p.get("noise_level", 0.0),
        rng=rng,
    )


def generate_all(out_dir: Path) -> dict[str, Any]:
    specs = build_fixture_specs()
    entries: list[dict[str, Any]] = []
    for spec in specs:
        # Derive per-fixture deterministic RNG seed so subset generation stays identical
        fix_seed = int(hashlib.sha256(f"{SEED}:{spec['id']}".encode("utf-8")).hexdigest()[:16], 16)
        rng = random.Random(fix_seed)
        samples = render_fixture(spec, rng)
        rel_wav = f"{spec['category']}/{spec['id']}.wav"
        wav_path = out_dir / rel_wav
        sha = write_wav_pcm16(wav_path, spec["sample_rate_hz"], samples)
        entry = {
            k: v for k, v in spec.items() if k != "params"
        }
        entry["path"] = rel_wav
        entry["num_samples"] = len(samples)
        entry["sha256"] = sha
        entry["params"] = spec["params"]
        entries.append(entry)
    return {
        "schema_version": 1,
        "generator": "contracts/corpus/generate_corpus.py",
        "rng_seed": SEED,
        "sample_format": "pcm_s16le_mono",
        "spike_parity_reference": {
            "source_ref": "archive/spike-pwa:src/audio/pitchDetection.ts",
            "pitchy_version": "4.1.0",
            "status": "PENDING_PITCHY_RUNTIME",
            "note": "node_modules is absent in clean-room checkout; Phase 1 dsp_eval runs spike parity when pitchy 4.1.0 is provisioned in eval env.",
        },
        "fixture_count": len(entries),
        "fixtures": entries,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out-dir", type=Path, required=True)
    ap.add_argument("--write-manifest", type=Path, default=None)
    ap.add_argument("--verify", type=Path, default=None)
    args = ap.parse_args()

    manifest = generate_all(args.out_dir)

    if args.write_manifest is not None:
        args.write_manifest.parent.mkdir(parents=True, exist_ok=True)
        args.write_manifest.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        print(json.dumps({"ok": True, "wrote": str(args.write_manifest), "fixture_count": manifest["fixture_count"]}))
        return 0

    if args.verify is not None:
        expected = json.loads(args.verify.read_text(encoding="utf-8"))
        if expected["fixture_count"] != manifest["fixture_count"]:
            raise RuntimeError(f"Fixture count mismatch: expected {expected['fixture_count']}, got {manifest['fixture_count']}")
        exp_map = {f["id"]: f["sha256"] for f in expected["fixtures"]}
        for f in manifest["fixtures"]:
            if exp_map.get(f["id"]) != f["sha256"]:
                raise RuntimeError(f"SHA-256 mismatch for {f['id']}: expected {exp_map.get(f['id'])}, got {f['sha256']}")
        print(json.dumps({"ok": True, "verified": manifest["fixture_count"], "all_sha256_match": True}))
        return 0

    print(json.dumps({"ok": True, "fixture_count": manifest["fixture_count"], "out_dir": str(args.out_dir)}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
