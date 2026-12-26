#!/usr/bin/env python3
"""Clean-room 8-family objective DSP stress benchmark for Tonus (`#3308`).

Replays deterministic, seeded synthetic acoustic stress scenarios through the
real compiled `tonus-cli` binary (`replay-debug`, `replay-crosstalk`, `bench-cpu`)
without touching the golden 122-fixture `contracts/corpus/`.

Zero external Python dependencies (stdlib only).
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
from pathlib import Path
import random
import statistics
import struct
import subprocess
import sys
import tempfile
import wave

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
DEFAULT_CLI = REPO_ROOT / "core" / "target" / "release" / "tonus-cli"


def midi_to_hz(midi: int) -> float:
    return 440.0 * (2.0 ** ((midi - 69) / 12.0))


def write_wav_f32_or_pcm16(path: Path, sr: int, samples: list[float]) -> None:
    """Write mono 16-bit PCM WAV (fast, exact enough to -96 dBFS)."""
    frames = bytearray(len(samples) * 2)
    for i, s in enumerate(samples):
        if s > 1.0:
            s = 1.0
        elif s < -1.0:
            s = -1.0
        v = int(round(s * 32767.0))
        struct.pack_into("<h", frames, i * 2, v)
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(frames)


def biquad_hp2_coeffs(sr: float, fc: float, q: float) -> tuple[float, float, float, float, float]:
    w = 2.0 * math.pi * fc / sr
    cw = math.cos(w)
    sw = math.sin(w)
    alpha = sw / (2.0 * q)
    a0 = 1.0 + alpha
    b0 = (1.0 + cw) * 0.5 / a0
    b1 = -(1.0 + cw) / a0
    b2 = b0
    a1 = -2.0 * cw / a0
    a2 = (1.0 - alpha) / a0
    return b0, b1, b2, a1, a2


def apply_butterworth4_hp(samples: list[float], sr: float, fc: float) -> list[float]:
    sections = [
        biquad_hp2_coeffs(sr, fc, 0.541196100146197),
        biquad_hp2_coeffs(sr, fc, 1.3065629648763766),
    ]
    out = list(samples)
    for b0, b1, b2, a1, a2 in sections:
        z1 = 0.0
        z2 = 0.0
        for i, x in enumerate(out):
            y = b0 * x + z1
            z1 = b1 * x - a1 * y + z2
            z2 = b2 * x - a2 * y
            out[i] = y
    return out


def gen_white_noise(n: int, rng: random.Random) -> list[float]:
    raw = [rng.gauss(0.0, 1.0) for _ in range(n)]
    rms = math.sqrt(sum(v * v for v in raw) / max(n, 1))
    scale = 1.0 / max(rms, 1e-12)
    return [v * scale for v in raw]


def gen_pink_noise(n: int, rng: random.Random) -> list[float]:
    """Paul Kellet economy pink noise filter, unit-RMS normalized."""
    b0 = b1 = b2 = b3 = b4 = b5 = b6 = 0.0
    out = [0.0] * n
    for i in range(n):
        w = rng.gauss(0.0, 1.0)
        b0 = 0.99886 * b0 + w * 0.0555179
        b1 = 0.99332 * b1 + w * 0.0750759
        b2 = 0.96900 * b2 + w * 0.1538520
        b3 = 0.86650 * b3 + w * 0.3104856
        b4 = 0.55000 * b4 + w * 0.5329522
        b5 = -0.7616 * b5 - w * 0.0168980
        out[i] = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362
        b6 = w * 0.115926
    rms = math.sqrt(sum(v * v for v in out) / max(n, 1))
    scale = 1.0 / max(rms, 1e-12)
    return [v * scale for v in out]


def gen_pluck(
    sr: int,
    dur_s: float,
    f0: float,
    rms_db: float,
    *,
    b_inharm: float = 0.0,
    start_s: float = 0.0,
    decay_rate: float = 1.1,
    harm_amps: list[float] | None = None,
    h1_cents_off: float = 0.0,
    rng: random.Random | None = None,
    attack_s: float = 0.005,
) -> list[float]:
    n = int(round(sr * dur_s))
    out = [0.0] * n
    if harm_amps is None:
        # Balanced plucked-string harmonic profile (H1..H10)
        harm_amps = [0.75, 1.0, 0.65, 0.42, 0.28, 0.18, 0.12, 0.08, 0.05, 0.03]
    phases = [rng.uniform(0.0, 2.0 * math.pi) if rng else 0.0 for _ in harm_amps]
    two_pi = 2.0 * math.pi
    i0 = int(round(start_s * sr))
    for i in range(i0, n):
        dt = (i - i0) / sr
        atk = min(1.0, dt / max(attack_s, 1e-4))
        s = 0.0
        for h_idx, amp in enumerate(harm_amps):
            if amp == 0.0:
                continue
            h = h_idx + 1
            fh = f0 * h * math.sqrt(1.0 + b_inharm * h * h)
            if h == 1 and h1_cents_off != 0.0:
                fh *= 2.0 ** (h1_cents_off / 1200.0)
            if fh >= sr * 0.46:
                continue
            h_dec = math.exp(-dt * decay_rate * (1.0 + 0.12 * (h - 1)))
            s += amp * h_dec * math.sin(two_pi * fh * dt + phases[h_idx])
        out[i] = atk * s

    # Normalize active sustain window (start+20ms .. start+320ms) to target rms_db
    w0 = min(n, i0 + int(0.02 * sr))
    w1 = min(n, max(w0 + 1, i0 + int(0.32 * sr)))
    seg_rms = math.sqrt(sum(out[k] * out[k] for k in range(w0, w1)) / max(w1 - w0, 1))
    target_rms = 10.0 ** (rms_db / 20.0)
    scale = target_rms / max(seg_rms, 1e-12)
    return [v * scale for v in out]


def gen_speech_glide(sr: int, dur_s: float, rng: random.Random) -> list[float]:
    n = int(round(sr * dur_s))
    out = [0.0] * n
    phase = 0.0
    two_pi = 2.0 * math.pi
    target_rms = 10.0 ** (-26.0 / 20.0)
    for i in range(n):
        t = i / sr
        # Two pitched speech-like vowel bursts gliding rapidly across pitch
        env = 0.0
        f0 = 180.0
        if 0.25 <= t < 0.75:
            u = (t - 0.25) / 0.50
            env = math.sin(math.pi * u)
            f0 = 135.0 + 190.0 * u
        elif 1.05 <= t < 1.55:
            u = (t - 1.05) / 0.50
            env = math.sin(math.pi * u)
            f0 = 310.0 - 165.0 * u
        phase += two_pi * f0 / sr
        s = env * (0.7 * math.sin(phase) + 0.9 * math.sin(2.0 * phase) + 0.5 * math.sin(3.0 * phase) + 0.2 * math.sin(4.0 * phase))
        out[i] = s + rng.gauss(0.0, 0.002)
    rms = math.sqrt(sum(v * v for v in out) / max(n, 1))
    scale = target_rms / max(rms, 1e-12)
    return [v * scale for v in out]


def gen_claps_and_cafe(sr: int, dur_s: float, rng: random.Random) -> list[float]:
    n = int(round(sr * dur_s))
    noise = gen_pink_noise(n, rng)
    floor = 10.0 ** (-40.0 / 20.0)
    out = [v * floor for v in noise]
    for clap_t in (0.35, 0.85, 1.35):
        i0 = int(round(clap_t * sr))
        for k in range(int(0.06 * sr)):
            idx = i0 + k
            if idx >= n:
                break
            env = math.exp(-k / (0.008 * sr))
            out[idx] += 0.35 * env * rng.gauss(0.0, 1.0)
    return [max(-1.0, min(1.0, v)) for v in out]


def gen_hum(sr: int, dur_s: float, freq: float, rms_db: float = -30.0) -> list[float]:
    n = int(round(sr * dur_s))
    two_pi = 2.0 * math.pi
    amp = (10.0 ** (rms_db / 20.0)) * math.sqrt(2.0)
    return [amp * math.sin(two_pi * freq * (i / sr)) for i in range(n)]


def mix_at_db(sig: list[float], noise: list[float], noise_rms_db: float) -> list[float]:
    ng = 10.0 ** (noise_rms_db / 20.0)
    return [max(-1.0, min(1.0, a + b * ng)) for a, b in zip(sig, noise)]


def run_replay(
    cli: Path,
    wav_path: Path,
    *,
    block: int = 512,
    instrument: str = "guitar",
    material: str = "steel",
    extended: bool = False,
    custom_midis: list[int] | None = None,
) -> list[dict]:
    cmd = [
        str(cli),
        "replay-debug",
        str(wav_path),
        "--block",
        str(block),
        "--instrument",
        instrument,
        "--material",
        material,
    ]
    if extended:
        cmd.append("--extended")
    if custom_midis is not None:
        cmd.extend(["--custom-midis", ",".join(str(m) for m in custom_midis)])
    proc = subprocess.run(cmd, capture_output=True, text=True, check=True, timeout=45)
    return [json.loads(ln) for ln in proc.stdout.splitlines() if ln.strip()]


def eval_tone_rows(
    rows: list[dict],
    f0: float,
    start_s: float,
    *,
    steady_offset_s: float = 0.25,
    end_s: float | None = None,
    ttl_tol_cents: float = 100.0,
    min_steady_lock_rate: float = 0.70,
) -> dict:
    first_lock_ms: float | None = None
    steady_errs: list[float] = []
    steady_total_hops = 0
    oct_errs = 0
    total_locked = 0
    for r in rows:
        t = float(r["t_s"])
        if t <= start_s:
            continue
        if end_s is not None and t > end_s:
            continue
        in_steady = t >= start_s + steady_offset_s
        if in_steady:
            steady_total_hops += 1
        if r.get("signal_state") != 5 or not isinstance(r.get("smoothed_hz"), (int, float)):
            continue
        hz = float(r["smoothed_hz"])
        if hz <= 0.0:
            continue
        err = 1200.0 * math.log2(hz / f0)
        total_locked += 1
        if abs(err) > 600.0:
            oct_errs += 1
        if first_lock_ms is None and abs(err) <= ttl_tol_cents:
            first_lock_ms = (t - start_s) * 1000.0
        if in_steady and not r.get("decay_frozen"):
            steady_errs.append(err)
    rmse = math.sqrt(sum(e * e for e in steady_errs) / len(steady_errs)) if steady_errs else None
    steady_lock_rate = (len(steady_errs) / steady_total_hops) if steady_total_hops > 0 else 0.0
    oct_rate = (oct_errs / total_locked) if total_locked > 0 else (1.0 if first_lock_ms is None else 0.0)
    return {
        "locked": first_lock_ms is not None and len(steady_errs) >= 5 and steady_lock_rate >= min_steady_lock_rate,
        "first_lock_ms": round(first_lock_ms, 2) if first_lock_ms is not None else None,
        "rmse_cents": round(rmse, 3) if rmse is not None else None,
        "oct_errs": oct_errs,
        "locked_hops": total_locked,
        "steady_hops": len(steady_errs),
        "steady_lock_rate": round(steady_lock_rate, 3),
        "oct_rate": round(oct_rate, 4),
    }


def eval_reject_rows(rows: list[dict]) -> dict:
    hops = len(rows)
    locked = sum(1 for r in rows if r.get("signal_state") == 5)
    return {
        "hops": hops,
        "false_locked_hops": locked,
        "false_rate": round(locked / max(hops, 1), 4),
    }


def p95(values: list[float]) -> float | None:
    if not values:
        return None
    s = sorted(values)
    idx = min(len(s) - 1, int(math.ceil(0.95 * len(s))) - 1)
    return round(s[idx], 2)


def make_family_1_cases(td: Path) -> list[dict]:
    """Clean plucks: Steel F#1-E4, Nylon E2-E4, Bass A0-G2, Uke G3-A4, Violin E5; B in [0, 5e-4]."""
    specs = [
        ("f1_steel_f1sharp_b0", 48000, "guitar", "steel", [30, 35, 40, 45, 50, 55, 59, 64], 30, 0.0, False),
        ("f1_steel_e2_b4e4", 48000, "guitar", "steel", None, 40, 4e-4, False),
        ("f1_steel_a2_b2e4", 44100, "guitar", "steel", None, 45, 2e-4, False),
        ("f1_steel_d3_b0", 48000, "guitar", "steel", None, 50, 0.0, False),
        ("f1_steel_e4_b5e4", 48000, "guitar", "steel", None, 64, 5e-4, False),
        ("f1_nylon_e2_b0", 48000, "guitar", "nylon", None, 40, 0.0, False),
        ("f1_nylon_g3_b1e4", 44100, "guitar", "nylon", None, 55, 1e-4, False),
        ("f1_nylon_e4_b0", 48000, "guitar", "nylon", None, 64, 0.0, False),
        ("f1_bass_a0_b0", 48000, "bass", "steel", [21, 28, 33, 38, 43], 21, 0.0, True),
        ("f1_bass_b0_b1e4", 48000, "bass", "steel", [23, 28, 33, 38, 43], 23, 1e-4, True),
        ("f1_bass_e1_b2e4", 44100, "bass", "steel", [23, 28, 33, 38, 43], 28, 2e-4, False),
        ("f1_bass_g2_b0", 48000, "bass", "steel", [23, 28, 33, 38, 43], 43, 0.0, False),
        ("f1_uke_g3_b0", 48000, "ukulele", "nylon", None, 55, 0.0, False),
        ("f1_uke_a4_b0", 44100, "ukulele", "nylon", None, 69, 0.0, False),
        ("f1_violin_e5_b0", 48000, "ukulele", "steel", [55, 62, 69, 76], 76, 0.0, False),
    ]
    cases = []
    for idx, (cid, sr, inst, mat, midis, midi, b_val, is_sub_bass) in enumerate(specs):
        rng = random.Random(1000 + idx)
        f0 = midi_to_hz(midi)
        sig = gen_pluck(sr, 1.8, f0, -18.0, b_inharm=b_val, start_s=0.3, decay_rate=0.6 if is_sub_bass else 0.9, rng=rng)
        wav_path = td / f"{cid}.wav"
        write_wav_f32_or_pcm16(wav_path, sr, sig)
        cases.append({
            "id": cid, "family": 1, "wav": wav_path, "instrument": inst, "material": mat,
            "custom_midis": midis, "f0": f0, "start_s": 0.3, "is_sub_bass": is_sub_bass,
            "steady_offset_s": 0.35 if is_sub_bass else 0.25,
            "ttl_limit_ms": 220.0 if is_sub_bass else 110.0,
            "rmse_limit_c": 0.6,
        })
    return cases


def make_family_2_cases(td: Path) -> list[dict]:
    """Phone-mic 4th-order Butterworth HPF (120/150/180 Hz) + -46 dBFS pink noise on A0,B0,E1,F#1,E2,A2."""
    specs = [
        ("f2_a0_hpf120", "bass", [21, 28, 33, 38, 43], 21, 120.0, True),
        ("f2_a0_hpf150", "bass", [21, 28, 33, 38, 43], 21, 150.0, True),
        ("f2_b0_hpf120", "bass", [23, 28, 33, 38, 43], 23, 120.0, True),
        ("f2_b0_hpf150", "bass", [23, 28, 33, 38, 43], 23, 150.0, True),
        ("f2_e1_g8_hpf120", "guitar", [28, 35, 40, 45, 50, 55, 59, 64], 28, 120.0, False),
        ("f2_e1_g8_hpf150", "guitar", [28, 35, 40, 45, 50, 55, 59, 64], 28, 150.0, False),
        ("f2_f1s_g8_hpf120", "guitar", [30, 35, 40, 45, 50, 55, 59, 64], 30, 120.0, False),
        ("f2_f1s_g8_hpf150", "guitar", [30, 35, 40, 45, 50, 55, 59, 64], 30, 150.0, False),
        ("f2_e2_hpf120", "guitar", None, 40, 120.0, False),
        ("f2_e2_hpf180", "guitar", None, 40, 180.0, False),
        ("f2_a2_hpf150", "guitar", None, 45, 150.0, False),
        ("f2_a2_hpf180", "guitar", None, 45, 180.0, False),
    ]
    sr = 48000
    cases = []
    for idx, (cid, inst, midis, midi, fc, is_sub_bass) in enumerate(specs):
        rng = random.Random(2000 + idx)
        f0 = midi_to_hz(midi)
        harms = [0.8, 1.0, 0.8, 0.7, 0.6, 0.5, 0.4, 0.32, 0.25, 0.2]
        raw = gen_pluck(sr, 2.0, f0, -18.0, start_s=0.4, decay_rate=0.55, harm_amps=harms, rng=rng)
        filtered = apply_butterworth4_hp(raw, sr, fc)
        # Re-add pink noise post-HPF to represent ambient room noise + mic self-noise
        pink = gen_pink_noise(len(filtered), rng)
        sig = mix_at_db(filtered, pink, -46.0)
        wav_path = td / f"{cid}.wav"
        write_wav_f32_or_pcm16(wav_path, sr, sig)
        cases.append({
            "id": cid, "family": 2, "wav": wav_path, "instrument": inst, "material": "steel",
            "custom_midis": midis, "f0": f0, "start_s": 0.4, "is_sub_bass": is_sub_bass,
            "steady_offset_s": 0.35 if is_sub_bass else 0.28,
            "ttl_limit_ms": 350.0 if is_sub_bass else 250.0,
            "rmse_limit_c": 2.5 if is_sub_bass else 1.5,
            "zero_oct_required": midi in (40, 45),
        })
    return cases


def make_family_3_cases(td: Path) -> list[dict]:
    """2nd-harmonic-dominant, missing-H1, dipole E4, body-coupled D3 (H1 -19c)."""
    sr = 48000
    specs = [
        ("f3_e2_h1_m40db", 40, [0.004, 0.40, 0.05, 0.032, 0.008], 0.0),
        ("f3_e2_h1_zero", 40, [0.0, 0.40, 0.14, 0.08, 0.04], 0.0),
        ("f3_a2_h1_zero", 45, [0.0, 0.45, 0.18, 0.10, 0.05], 0.0),
        ("f3_e4_dipole_h2_p13db", 64, [0.09, 0.40, 0.12, 0.06, 0.03], 0.0),
        ("f3_d3_wolf_h1_m19c", 50, [0.45, 0.25, 0.16, 0.10, 0.07, 0.045], -19.0),
    ]
    cases = []
    for idx, (cid, midi, harms, h1_off) in enumerate(specs):
        rng = random.Random(3000 + idx)
        f0 = midi_to_hz(midi)
        sig = gen_pluck(sr, 1.8, f0, -18.0, start_s=0.3, harm_amps=harms, h1_cents_off=h1_off, decay_rate=0.7, rng=rng)
        wav_path = td / f"{cid}.wav"
        write_wav_f32_or_pcm16(wav_path, sr, sig)
        cases.append({
            "id": cid, "family": 3, "wav": wav_path, "instrument": "guitar", "material": "steel",
            "custom_midis": None, "f0": f0, "start_s": 0.3,
            "steady_offset_s": 0.25, "ttl_limit_ms": 160.0, "rmse_limit_c": 1.0,
        })
    return cases


def make_family_4_cases(td: Path) -> list[dict]:
    """Noisy room: stationary pink/white alone, speech, claps, 50/60 Hz hum + tones at 0/6/12 dB SNR."""
    sr = 48000
    cases = []
    # Noise-only & distractor rejection cases
    reject_specs = [
        ("f4_rej_pink_m40", gen_pink_noise(sr * 2, random.Random(4001)), -40.0),
        ("f4_rej_pink_m36", gen_pink_noise(sr * 2, random.Random(4002)), -36.0),
        ("f4_rej_white_m40", gen_white_noise(sr * 2, random.Random(4003)), -40.0),
        ("f4_rej_white_m36", gen_white_noise(sr * 2, random.Random(4004)), -36.0),
    ]
    for cid, noise, ndb in reject_specs:
        g = 10.0 ** (ndb / 20.0)
        sig = [max(-1.0, min(1.0, v * g)) for v in noise]
        wav_path = td / f"{cid}.wav"
        write_wav_f32_or_pcm16(wav_path, sr, sig)
        cases.append({"id": cid, "family": 4, "kind": "reject", "wav": wav_path, "instrument": "guitar", "material": "steel"})

    distractors = [
        ("f4_rej_speech_glide", gen_speech_glide(sr, 2.0, random.Random(4005))),
        ("f4_rej_claps_cafe", gen_claps_and_cafe(sr, 2.0, random.Random(4006))),
        ("f4_rej_hum_50hz", gen_hum(sr, 2.0, 50.0, -30.0)),
        ("f4_rej_hum_60hz", gen_hum(sr, 2.0, 60.0, -30.0)),
    ]
    for cid, sig in distractors:
        wav_path = td / f"{cid}.wav"
        write_wav_f32_or_pcm16(wav_path, sr, sig)
        cases.append({"id": cid, "family": 4, "kind": "reject", "wav": wav_path, "instrument": "guitar", "material": "steel"})

    # Tone + noise (0.5 s noise prelude) at -40 dBFS noise floor
    noise_db = -40.0
    for idx, (midi, label) in enumerate([(40, "e2"), (45, "a2"), (55, "g3"), (64, "e4")]):
        f0 = midi_to_hz(midi)
        for ntype in ("pink", "white"):
            for snr_db in (12.0, 6.0, 0.0):
                if ntype == "white" and label not in ("e2", "e4"):
                    continue
                cid = f"f4_{label}_{ntype}_snr{int(snr_db)}"
                rng = random.Random(4100 + idx * 30 + (0 if ntype == "pink" else 10) + int(snr_db))
                tone = gen_pluck(sr, 2.5, f0, noise_db + snr_db, start_s=0.5, decay_rate=0.45, rng=rng)
                noise = gen_pink_noise(len(tone), rng) if ntype == "pink" else gen_white_noise(len(tone), rng)
                sig = mix_at_db(tone, noise, noise_db)
                wav_path = td / f"{cid}.wav"
                write_wav_f32_or_pcm16(wav_path, sr, sig)
                rmse_lim = 1.5 if snr_db >= 12.0 else (2.5 if snr_db >= 6.0 else 4.0)
                ttl_lim = 220.0 if snr_db >= 12.0 else (320.0 if snr_db >= 6.0 else 500.0)
                cases.append({
                    "id": cid, "family": 4, "kind": "tone", "wav": wav_path,
                    "instrument": "guitar", "material": "steel", "f0": f0, "start_s": 0.5,
                    "snr_db": snr_db, "note": label, "steady_offset_s": 0.30,
                    "rmse_limit_c": rmse_lim, "ttl_limit_ms": ttl_lim,
                })
    return cases


def make_family_5_cases(td: Path) -> list[dict]:
    """Quiet-room soft nylon plucks @ -46 / -50 / -54 dBFS in -75 dBFS room."""
    sr = 48000
    cases = []
    for idx, (midi, label) in enumerate([(40, "e2"), (45, "a2"), (55, "g3"), (64, "e4")]):
        f0 = midi_to_hz(midi)
        for level_db in (-46.0, -50.0, -54.0):
            cid = f"f5_nylon_{label}_m{int(abs(level_db))}db"
            rng = random.Random(5000 + idx * 10 + int(abs(level_db)))
            tone = gen_pluck(sr, 2.0, f0, level_db, start_s=0.3, decay_rate=0.6, rng=rng)
            noise = gen_pink_noise(len(tone), rng)
            sig = mix_at_db(tone, noise, -75.0)
            wav_path = td / f"{cid}.wav"
            write_wav_f32_or_pcm16(wav_path, sr, sig)
            cases.append({
                "id": cid, "family": 5, "wav": wav_path, "instrument": "guitar", "material": "nylon",
                "f0": f0, "start_s": 0.3, "steady_offset_s": 0.25,
                "ttl_limit_ms": 180.0, "rmse_limit_c": 1.0,
            })
    return cases


def make_family_6_cases(td: Path) -> list[dict]:
    """Fast string switches (0.5 s steps E2->A2->D3->G3->B3->E4), +-20c smooth peg turn, hard B3->E2 jump."""
    sr = 48000
    # 1. 6-string sequence (0.3 s warmed mic pre-roll + 0.5 s each = 3.3 s)
    midis = [40, 45, 50, 55, 59, 64]
    pre_s = 0.3
    pre_n = int(round(sr * pre_s))
    seq = [0.0] * (pre_n + sr * 3)
    rng = random.Random(6001)
    for si, m in enumerate(midis):
        f0 = midi_to_hz(m)
        seg = gen_pluck(sr, 0.5, f0, -18.0, decay_rate=1.2, rng=rng)
        off = pre_n + si * (sr // 2)
        seq[off:off + len(seg)] = seg
    w_seq = td / "f6_fast_switch_6str.wav"
    write_wav_f32_or_pcm16(w_seq, sr, seq)

    # 2. Smooth +-20c peg turn on A2 (0.8 s steady -20c, 0.4 s ramp to 0c, 0.8 s hold 0c)
    f_a2 = midi_to_hz(45)
    peg = [0.0] * (sr * 2)
    phase = 0.0
    two_pi = 2.0 * math.pi
    for i in range(len(peg)):
        t = i / sr
        if t < 0.7:
            c = -20.0
        elif t < 1.0:
            c = -20.0 * (1.0 - (t - 0.7) / 0.3)
        else:
            c = 0.0
        f0 = f_a2 * (2.0 ** (c / 1200.0))
        phase += two_pi * f0 / sr
        peg[i] = 0.16 * (0.65 * math.sin(phase) + math.sin(2.0 * phase) + 0.55 * math.sin(3.0 * phase) + 0.3 * math.sin(4.0 * phase))
    w_peg = td / "f6_peg_turn_a2.wav"
    write_wav_f32_or_pcm16(w_peg, sr, peg)

    # 3. Hard step jump B3 -> E2 at t=0.8 s
    jump = [0.0] * (sr * 2)
    b3_seg = gen_pluck(sr, 0.8, midi_to_hz(59), -18.0, decay_rate=0.8, rng=random.Random(6003))
    e2_seg = gen_pluck(sr, 1.2, midi_to_hz(40), -18.0, decay_rate=0.8, rng=random.Random(6004))
    jump[:len(b3_seg)] = b3_seg
    jump[len(b3_seg):len(b3_seg) + len(e2_seg)] = e2_seg
    w_jump = td / "f6_hard_jump_b3_e2.wav"
    write_wav_f32_or_pcm16(w_jump, sr, jump)

    return [
        {"id": "f6_fast_switch_6str", "family": 6, "kind": "seq", "wav": w_seq, "midis": midis, "pre_s": pre_s},
        {"id": "f6_peg_turn_a2", "family": 6, "kind": "peg", "wav": w_peg, "f0": f_a2, "settle_start_s": 1.0},
        {"id": "f6_hard_jump_b3_e2", "family": 6, "kind": "jump", "wav": w_jump, "f_from": midi_to_hz(59), "f_to": midi_to_hz(40), "jump_s": 0.8},
    ]


def run_family_7_crosstalk(cli: Path) -> dict:
    specs = [
        ("f7_pluck_e2_m12db", ["--mode", "pluck", "--midi", "40", "--coupling-db", "-12", "--delay-ms", "8"]),
        ("f7_pluck_g3_m6db", ["--mode", "pluck", "--midi", "55", "--coupling-db", "-6", "--delay-ms", "12"]),
        ("f7_pluck_g3_m12db", ["--mode", "pluck", "--midi", "55", "--coupling-db", "-12", "--delay-ms", "6"]),
        ("f7_pluck_e4_m18db", ["--mode", "pluck", "--midi", "64", "--coupling-db", "-18", "--delay-ms", "16"]),
        ("f7_chord_m12db", ["--mode", "chord", "--coupling-db", "-12", "--delay-ms", "10"]),
        ("f7_metro_m6db", ["--mode", "metro", "--coupling-db", "-6", "--delay-ms", "4"]),
        ("f7_override_a2_over_g3_m12db", ["--mode", "pluck", "--midi", "55", "--coupling-db", "-12", "--delay-ms", "8", "--override-midi", "45", "--override-at-s", "0.55", "--override-gain-db", "10"]),
    ]
    results = []
    false_locks = 0
    self_chimes = 0
    ov_ttls: list[float] = []
    ov_rmses: list[float] = []
    ov_ok = True
    for cid, extra in specs:
        proc = subprocess.run([str(cli), "replay-crosstalk"] + extra, capture_output=True, text=True, check=True, timeout=30)
        res = json.loads(proc.stdout)
        res["id"] = cid
        false_locks += int(res["false_locked_hops"])
        self_chimes += int(res["self_chimes"])
        is_ov = "--override-midi" in extra
        if is_ov:
            ms = res["override_first_lock_ms"]
            rmse = res["override_rmse_cents"]
            if ms is None or rmse is None or ms > 180.0 or rmse > 1.5 or res["override_oct_errs"] > 0:
                ov_ok = False
            if ms is not None:
                ov_ttls.append(ms)
            if rmse is not None:
                ov_rmses.append(rmse)
        results.append(res)
    ok = false_locks == 0 and self_chimes == 0 and ov_ok
    return {
        "family": 7,
        "name": "reference_tone_crosstalk",
        "ok": ok,
        "false_locked_hops": false_locks,
        "self_chimes": self_chimes,
        "override_ttl_ms": p95(ov_ttls),
        "override_rmse_cents": round(max(ov_rmses), 3) if ov_rmses else None,
        "cases": results,
    }


def run_family_8_cpu(cli: Path, skip_zero_alloc: bool) -> dict:
    proc = subprocess.run([str(cli), "bench-cpu", "--blocks", "4000", "--block", "256"], capture_output=True, text=True, check=True, timeout=60)
    cpu = json.loads(proc.stdout)
    pitch_ok = cpu["pitch_only_rt_ratio"] <= 0.15
    za_ok = True
    za_ratio = None
    if not skip_zero_alloc:
        import time
        t0 = time.monotonic()
        p = subprocess.run(
            ["cargo", "test", "--release", "--offline", "--manifest-path", str(REPO_ROOT / "core" / "Cargo.toml"), "-p", "tonus-dsp", "--test", "zero_alloc"],
            capture_output=True, text=True, check=True,
        )
        wall = time.monotonic() - t0
        # 100k + 50k blocks @ 256 / 48 kHz = 800.0 s audio
        za_ratio = round(wall / 800.0, 4)
        za_ok = p.returncode == 0 and za_ratio <= 0.50
    return {
        "family": 8,
        "name": "rt_cpu_budget",
        "ok": pitch_ok and (skip_zero_alloc or za_ok),
        "pitch_only_rt_ratio": cpu["pitch_only_rt_ratio"],
        "bass_only_rt_ratio": cpu["bass_only_rt_ratio"],
        "synth_only_rt_ratio": cpu["synth_only_rt_ratio"],
        "combined_rt_ratio": cpu["combined_rt_ratio"],
        "zero_alloc_rt_ratio": za_ratio,
        "raw": cpu,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cli", type=Path, default=DEFAULT_CLI)
    ap.add_argument("--families", default="1,2,3,4,5,6,7,8")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--skip-zero-alloc", action="store_true", help="Skip 800s cargo zero_alloc test in family 8 (still runs bench-cpu)")
    ap.add_argument("--save-json", type=Path, default=None)
    ap.add_argument("--summary", action="store_true")
    args = ap.parse_args()

    want = {int(x.strip()) for x in args.families.split(",") if x.strip()}
    if not args.no_build and (args.cli == DEFAULT_CLI or not args.cli.is_file()):
        subprocess.run(
            ["cargo", "build", "--release", "--offline", "--locked", "--manifest-path", str(REPO_ROOT / "core" / "Cargo.toml"), "-p", "tonus-cli"],
            check=True,
        )

    families_out: dict[str, dict] = {}
    with tempfile.TemporaryDirectory(prefix="tonus_stress_") as td_s:
        td = Path(td_s)
        wav_cases: list[dict] = []
        if 1 in want:
            wav_cases.extend(make_family_1_cases(td))
        if 2 in want:
            wav_cases.extend(make_family_2_cases(td))
        if 3 in want:
            wav_cases.extend(make_family_3_cases(td))
        if 4 in want:
            wav_cases.extend(make_family_4_cases(td))
        if 5 in want:
            wav_cases.extend(make_family_5_cases(td))
        if 6 in want:
            wav_cases.extend(make_family_6_cases(td))

        def _exec_case(c: dict) -> dict:
            rows = run_replay(
                args.cli,
                c["wav"],
                instrument=c.get("instrument", "guitar"),
                material=c.get("material", "steel"),
                custom_midis=c.get("custom_midis"),
            )
            fam = c["family"]
            if fam in (1, 2, 3, 5) or (fam == 4 and c.get("kind") == "tone"):
                min_rate = 0.35 if (fam == 4 and c.get("snr_db") == 0.0) else 0.70
                res = eval_tone_rows(
                    rows, c["f0"], c["start_s"],
                    steady_offset_s=c["steady_offset_s"],
                    min_steady_lock_rate=min_rate,
                )
                res["id"] = c["id"]
                res["family"] = fam
                res["ok"] = (
                    res["locked"]
                    and (res["rmse_cents"] is not None and res["rmse_cents"] <= c["rmse_limit_c"])
                    and (res["first_lock_ms"] is not None and res["first_lock_ms"] <= c["ttl_limit_ms"])
                    and (res["oct_errs"] == 0 if c.get("zero_oct_required", True) else res["oct_rate"] <= 0.01)
                )
                if fam == 4:
                    res["snr_db"] = c["snr_db"]
                    res["note"] = c["note"]
                return res
            if fam == 4 and c.get("kind") == "reject":
                res = eval_reject_rows(rows)
                res["id"] = c["id"]
                res["family"] = fam
                res["ok"] = res["false_rate"] <= 0.005
                return res
            if fam == 6 and c["kind"] == "seq":
                midis = c["midis"]
                pre_s = float(c.get("pre_s", 0.0))
                seg_results = []
                wrong_pairings = 0
                ttls = []
                rmses = []
                oct_errs = 0
                for si, m in enumerate(midis):
                    s0 = pre_s + si * 0.5
                    s1 = pre_s + (si + 1) * 0.5
                    f0 = midi_to_hz(m)
                    ev = eval_tone_rows(rows, f0, s0, steady_offset_s=0.22, end_s=s1)
                    if ev["first_lock_ms"] is not None:
                        ttls.append(ev["first_lock_ms"])
                    if ev["rmse_cents"] is not None:
                        rmses.append(ev["rmse_cents"])
                    oct_errs += ev["oct_errs"]
                    exp_labels = ["E2", "A2", "D3", "G3", "B3", "E4"]
                    for r in rows:
                        t = float(r["t_s"])
                        if s0 + 0.16 <= t <= s1 and r.get("signal_state") == 5:
                            if r.get("matched_string") != exp_labels[si]:
                                wrong_pairings += 1
                    seg_results.append({"midi": m, **ev})
                ok = (
                    all(sr["locked"] for sr in seg_results)
                    and wrong_pairings == 0
                    and oct_errs == 0
                    and (p95(ttls) is not None and p95(ttls) <= 110.0)
                    and (max(rmses) <= 1.5 if rmses else False)
                )
                return {
                    "id": c["id"], "family": 6, "ok": ok, "ttls_ms": ttls, "ttl_p95_ms": p95(ttls),
                    "max_rmse_c": max(rmses) if rmses else None, "wrong_pairings": wrong_pairings,
                    "oct_errs": oct_errs, "segments": seg_results,
                }
            if fam == 6 and c["kind"] == "peg":
                f0 = c["f0"]
                pre_errs = [
                    abs(1200.0 * math.log2(float(r["smoothed_hz"]) / (f0 * (2.0 ** (-20.0 / 1200.0)))))
                    for r in rows
                    if 0.35 <= float(r["t_s"]) <= 0.68 and r.get("signal_state") == 5 and float(r["smoothed_hz"]) > 0.0
                ]
                pre_ok = len(pre_errs) >= 5 and max(pre_errs) <= 2.5
                post_rows = [r for r in rows if float(r["t_s"]) >= c["settle_start_s"]]
                settle_ms = None
                stayed_settled = False
                for idx_r, r in enumerate(post_rows):
                    if r.get("signal_state") == 5 and float(r["smoothed_hz"]) > 0.0:
                        err = abs(1200.0 * math.log2(float(r["smoothed_hz"]) / f0))
                        if err <= 2.0:
                            rem = post_rows[idx_r:]
                            if len(rem) >= 10 and all(
                                rr.get("signal_state") == 5
                                and float(rr["smoothed_hz"]) > 0.0
                                and abs(1200.0 * math.log2(float(rr["smoothed_hz"]) / f0)) <= 2.5
                                for rr in rem
                            ):
                                settle_ms = round((float(r["t_s"]) - c["settle_start_s"]) * 1000.0, 2)
                                stayed_settled = True
                                break
                ok = pre_ok and stayed_settled and settle_ms is not None and settle_ms <= 120.0
                return {"id": c["id"], "family": 6, "ok": ok, "peg_settle_ms": settle_ms, "pre_ok": pre_ok, "stayed_settled": stayed_settled}
            if fam == 6 and c["kind"] == "jump":
                ev = eval_tone_rows(rows, c["f_to"], c["jump_s"], steady_offset_s=0.25)
                ok = (
                    ev["locked"]
                    and ev["oct_errs"] == 0
                    and (ev["first_lock_ms"] is not None and ev["first_lock_ms"] <= 110.0)
                    and (ev["rmse_cents"] is not None and ev["rmse_cents"] <= 1.5)
                )
                return {"id": c["id"], "family": 6, "ok": ok, **ev}
            raise ValueError(f"unexpected case {c}")

        with ThreadPoolExecutor(max_workers=4) as ex:
            done_cases = list(ex.map(_exec_case, wav_cases))

        for fam_id, fam_name in [
            (1, "clean_plucks"),
            (2, "phone_hpf_plus_pink"),
            (3, "missing_h1_dipole_wolf"),
            (4, "noisy_room_and_distractors"),
            (5, "quiet_nylon_plucks"),
            (6, "fast_switch_and_peg_turn"),
        ]:
            if fam_id not in want:
                continue
            cs = [x for x in done_cases if x["family"] == fam_id]
            tone_cs = [x for x in cs if "rmse_cents" in x and "false_rate" not in x]
            rej_cs = [x for x in cs if "false_rate" in x]
            # For Family 4, 0 dB SNR only requires >= 80% lock rate on E4/G3/A2
            if fam_id == 4:
                f4_ok = all(x["ok"] for x in rej_cs) and all(x["ok"] for x in tone_cs if x.get("snr_db", 12) >= 6.0)
                snr0_hi = [x for x in tone_cs if x.get("snr_db") == 0.0 and x.get("note") in ("e4", "g3", "a2")]
                snr0_lock_rate = sum(1 for x in snr0_hi if x["locked"]) / max(len(snr0_hi), 1)
                f4_ok = f4_ok and snr0_lock_rate >= 0.80
                ok = f4_ok
            else:
                ok = all(x["ok"] for x in cs)
            rmses = [x.get("rmse_cents", x.get("max_rmse_c")) for x in cs if x.get("rmse_cents") is not None or x.get("max_rmse_c") is not None]
            ttls = [x.get("first_lock_ms", x.get("ttl_p95_ms")) for x in cs if x.get("first_lock_ms") is not None or x.get("ttl_p95_ms") is not None]
            oct_tot = sum(x.get("oct_errs", 0) for x in cs)
            locked_n = sum(1 for x in tone_cs if x["locked"])
            max_false = max((x["false_rate"] for x in rej_cs), default=0.0)
            families_out[str(fam_id)] = {
                "family": fam_id,
                "name": fam_name,
                "ok": ok,
                "passed": sum(1 for x in cs if x["ok"]),
                "total": len(cs),
                "locked": f"{locked_n}/{len(tone_cs)}" if tone_cs else "n/a",
                "max_rmse_c": round(max(rmses), 3) if rmses else None,
                "ttl_p95_ms": p95(ttls),
                "oct_errs": oct_tot,
                "max_false_rate": max_false,
                "cases": cs,
            }

        if 7 in want:
            families_out["7"] = run_family_7_crosstalk(args.cli)
        if 8 in want:
            families_out["8"] = run_family_8_cpu(args.cli, args.skip_zero_alloc)

    all_ok = all(v["ok"] for v in families_out.values())
    report = {
        "ok": all_ok,
        "families": families_out,
    }
    if args.save_json:
        args.save_json.write_text(json.dumps(report, indent=2), encoding="utf-8")

    if args.summary:
        print("FAM | NAME                       | STATUS | PASS   | LOCK  | MAX_RMSE | TTL_P95  | OCT | FALSE")
        print("----+----------------------------+--------+--------+-------+----------+----------+-----+------")
        for k in sorted(families_out, key=int):
            f = families_out[k]
            st = "PASS" if f["ok"] else "FAIL"
            if k == "7":
                print(f"  7 | {f['name']:<26} | {st:<6} | {'-':<6} | {'-':<5} | {str(f['override_rmse_cents']):>8} | {str(f['override_ttl_ms']):>8} |   0 | {f['false_locked_hops']}h/{f['self_chimes']}c")
            elif k == "8":
                print(f"  8 | {f['name']:<26} | {st:<6} | {'-':<6} | {'-':<5} | pitch={f['pitch_only_rt_ratio']:.3f}x bass={f['bass_only_rt_ratio']:.3f}x synth={f['synth_only_rt_ratio']:.3f}x comb={f['combined_rt_ratio']:.3f}x za={f['zero_alloc_rt_ratio']}")
            else:
                print(
                    f"  {k} | {f['name']:<26} | {st:<6} | {f['passed']}/{f['total']:<4} | "
                    f"{f['locked']:<5} | {str(f['max_rmse_c']):>8} | {str(f['ttl_p95_ms']):>8} | "
                    f"{f['oct_errs']:>3} | {f['max_false_rate']:.3f}"
                )
    else:
        print(json.dumps(report, indent=2))
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
