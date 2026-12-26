#!/usr/bin/env python3
"""Offline pluck-by-pluck analyzer for Tonus Debug Mode sessions.

Reads `audio.wav` (IEEE Float32 / PCM16 / PCM32) and `telemetry.jsonl` from a
TonusDebug session directory, segments each plucked string, computes two
independent reference F0 estimates directly from `audio.wav`:
  1. High-resolution zero-padded Hann FFT + Harmonic Product Spectrum + parabolic peak fit
  2. FFT-accelerated YIN (CMNDF) with parabolic interpolation

Compares reference Hz against Tonus live `raw_hz`, `smoothed_hz`, `cents`,
`needle_angle_deg`, `note_name`, `matched_string`, and gate/reject state.

Pure Python 3 stdlib (zero external dependencies).
"""

from __future__ import annotations

import argparse
import json
import math
import pathlib
import statistics
import struct
import sys
import wave
from collections import Counter
from typing import Any


def _bit_reverse_indices(n: int) -> list[int]:
    bits = n.bit_length() - 1
    out = [0] * n
    for i in range(n):
        rev = 0
        x = i
        for _ in range(bits):
            rev = (rev << 1) | (x & 1)
            x >>= 1
        out[i] = rev
    return out


_FFT_CACHE: dict[int, tuple[list[int], list[list[complex]]]] = {}


def _fft_tables(n: int) -> tuple[list[int], list[list[complex]]]:
    cached = _FFT_CACHE.get(n)
    if cached is not None:
        return cached
    bit_rev = _bit_reverse_indices(n)
    stages: list[list[complex]] = []
    size = 2
    while size <= n:
        half = size // 2
        w_step = -2.0 * math.pi / size
        stages.append([complex(math.cos(w_step * k), math.sin(w_step * k)) for k in range(half)])
        size <<= 1
    _FFT_CACHE[n] = (bit_rev, stages)
    return bit_rev, stages


def fft(buf: list[complex], inverse: bool = False) -> list[complex]:
    n = len(buf)
    if n == 0 or (n & (n - 1)) != 0:
        raise ValueError(f"FFT size must be power of two, got {n}")
    bit_rev, stages = _fft_tables(n)
    a = [buf[j] for j in bit_rev]
    for stage_idx, twiddles in enumerate(stages):
        size = 1 << (stage_idx + 1)
        half = size // 2
        for start in range(0, n, size):
            for k in range(half):
                w = twiddles[k].conjugate() if inverse else twiddles[k]
                t = w * a[start + k + half]
                u = a[start + k]
                a[start + k] = u + t
                a[start + k + half] = u - t
    if inverse:
        inv_n = 1.0 / n
        a = [x * inv_n for x in a]
    return a


def next_pow2(n: int) -> int:
    p = 1
    while p < n:
        p <<= 1
    return p


def read_wav_mono(path: pathlib.Path) -> tuple[int, list[float]]:
    """Read WAV supporting IEEE float32 (tag 3), PCM16 (tag 1), PCM32 (tag 1)."""
    raw = path.read_bytes()
    if len(raw) < 44 or raw[0:4] != b"RIFF" or raw[8:12] != b"WAVE":
        raise ValueError(f"Invalid WAV file: {path}")

    pos = 12
    fmt_tag = None
    channels = 1
    sample_rate = 0
    bits_per_sample = 0
    data_bytes = b""

    while pos + 8 <= len(raw):
        chunk_id = raw[pos : pos + 4]
        chunk_size = struct.unpack_from("<I", raw, pos + 4)[0]
        pos += 8
        payload = raw[pos : pos + chunk_size]
        if chunk_id == b"fmt " and len(payload) >= 16:
            fmt_tag, channels, sample_rate, _byte_rate, _block_align, bits_per_sample = struct.unpack_from(
                "<HHIIHH", payload, 0
            )
        elif chunk_id == b"data":
            data_bytes = payload
            break
        pos += chunk_size + (chunk_size & 1)

    if fmt_tag is None or sample_rate <= 0:
        # Fallback to stdlib wave module for simple PCM
        with wave.open(str(path), "rb") as wf:
            sample_rate = wf.getframerate()
            channels = wf.getnchannels()
            sw = wf.getsampwidth()
            frames = wf.readframes(wf.getnframes())
            if sw == 2:
                vals = struct.unpack(f"<{len(frames) // 2}h", frames)
                samples = [v / 32768.0 for v in vals]
            elif sw == 4:
                vals = struct.unpack(f"<{len(frames) // 4}i", frames)
                samples = [v / 2147483648.0 for v in vals]
            else:
                raise ValueError(f"Unsupported PCM sample width: {sw}")
    elif fmt_tag == 3 and bits_per_sample == 32:
        count = len(data_bytes) // 4
        samples = list(struct.unpack_from(f"<{count}f", data_bytes, 0))
    elif fmt_tag == 1 and bits_per_sample == 16:
        count = len(data_bytes) // 2
        samples = [v / 32768.0 for v in struct.unpack_from(f"<{count}h", data_bytes, 0)]
    elif fmt_tag == 1 and bits_per_sample == 32:
        count = len(data_bytes) // 4
        samples = [v / 2147483648.0 for v in struct.unpack_from(f"<{count}i", data_bytes, 0)]
    else:
        raise ValueError(f"Unsupported WAV format tag={fmt_tag}, bits={bits_per_sample}")

    if channels > 1:
        mono: list[float] = []
        usable = (len(samples) // channels) * channels
        inv_c = 1.0 / channels
        for i in range(0, usable, channels):
            mono.append(sum(samples[i : i + channels]) * inv_c)
        return sample_rate, mono
    return sample_rate, samples


def load_telemetry(path: pathlib.Path) -> tuple[list[dict[str, Any]], list[tuple[int, int]]]:
    """Load telemetry.jsonl and compute cumulative sample ranges [start_sample, end_sample]."""
    if not path.exists():
        return [], []
    records: list[dict[str, Any]] = []
    sample_ranges: list[tuple[int, int]] = []
    cursor = 0
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        rec = json.loads(line)
        buf_frames = int(rec.get("buffer_frames") or 0)
        start = cursor
        end = cursor + max(0, buf_frames)
        cursor = end
        records.append(rec)
        sample_ranges.append((start, end))
    return records, sample_ranges


def rms_db(samples: list[float]) -> float:
    if not samples:
        return -80.0
    mean_sq = sum(x * x for x in samples) / len(samples)
    if mean_sq <= 1e-10:
        return -80.0
    return max(-80.0, min(0.0, 10.0 * math.log10(mean_sq)))


def segment_plucks(
    samples: list[float],
    sample_rate: int,
    min_rms_db: float = -45.0,
    min_duration_ms: float = 250.0,
    gap_ms: float = 180.0,
) -> list[tuple[int, int]]:
    """Segment distinct plucked notes from the RMS envelope with attack-transient detection."""
    win = max(128, int(sample_rate * 0.020))
    hop = max(64, int(sample_rate * 0.010))
    if len(samples) < win:
        return []

    dbs: list[float] = []
    for start in range(0, len(samples) - win + 1, hop):
        dbs.append(rms_db(samples[start : start + win]))

    if not dbs:
        return []
    sorted_dbs = sorted(dbs)
    floor_db = sorted_dbs[max(0, len(sorted_dbs) // 5)]
    thresh_db = max(min_rms_db, floor_db + 10.0)

    segments: list[tuple[int, int]] = []
    min_hops = max(1, int(math.ceil((min_duration_ms / 1000.0) * sample_rate / hop)))
    gap_hops = max(1, int(math.ceil((gap_ms / 1000.0) * sample_rate / hop)))
    reattack_jump_db = 9.0

    in_seg = False
    seg_start = 0
    last_loud = 0
    running_peak = -80.0

    for i, db in enumerate(dbs):
        loud = db >= thresh_db
        if not in_seg:
            if loud:
                in_seg = True
                seg_start = i
                last_loud = i
                running_peak = db
        else:
            # Split cleanly on a new sharp re-pluck while the previous string is still decaying
            prev_db = dbs[i - 1] if i > 0 else db
            if loud and (i - seg_start) >= min_hops and (db - prev_db) >= reattack_jump_db and db >= running_peak - 10.0:
                segments.append((seg_start * hop, (i * hop)))
                seg_start = i
                last_loud = i
                running_peak = db
                continue
            if loud:
                last_loud = i
                if db > running_peak:
                    running_peak = db
            elif (i - last_loud) >= gap_hops:
                if (last_loud - seg_start) >= min_hops:
                    segments.append((seg_start * hop, min(len(samples), last_loud * hop + win)))
                in_seg = False
                running_peak = -80.0

    if in_seg and (last_loud - seg_start) >= min_hops:
        segments.append((seg_start * hop, min(len(samples), last_loud * hop + win)))
    return segments


def parabolic_interp(y0: float, y1: float, y2: float) -> float:
    denom = y0 - 2.0 * y1 + y2
    if abs(denom) < 1e-18:
        return 0.0
    return max(-0.5, min(0.5, 0.5 * (y0 - y2) / denom))


def ref_f0_fft_hps(
    window: list[float],
    sample_rate: int,
    fmin: float = 28.0,
    fmax: float = 1000.0,
) -> float | None:
    """Zero-padded Hann FFT + Harmonic Product Spectrum + fine log-magnitude peak fit."""
    n = len(window)
    if n < 512:
        return None
    # Remove DC offset
    mean_v = sum(window) / n
    fft_n = max(16384, next_pow2(n * 4))
    if fft_n > 65536:
        fft_n = 65536
    buf = [0j] * fft_n
    denom = max(1, n - 1)
    for i in range(n):
        w = 0.5 * (1.0 - math.cos(2.0 * math.pi * i / denom))
        buf[i] = complex((window[i] - mean_v) * w, 0.0)

    spec = fft(buf, inverse=False)
    half = fft_n // 2
    mag = [abs(spec[k]) for k in range(half)]

    bin_hz = sample_rate / fft_n
    k_lo = max(2, int(math.floor(fmin / bin_hz)))
    k_hi = min(half - 2, int(math.ceil(fmax / bin_hz)))
    if k_lo >= k_hi:
        return None

    # HPS across harmonics 1..4 to suppress missing-fundamental octave errors
    best_k = k_lo
    best_score = -1.0
    for k in range(k_lo, k_hi + 1):
        if k * 4 >= half:
            break
        s = mag[k] * (mag[k * 2] + 1e-9) * (mag[k * 3] + 1e-9) * (mag[k * 4] + 1e-9)
        if s > best_score:
            best_score = s
            best_k = k

    if best_score <= 0.0:
        return None

    # Refine locally in the raw magnitude spectrum (log-domain parabolic fit)
    search_lo = max(k_lo, best_k - 6)
    search_hi = min(k_hi, best_k + 6)
    peak_k = max(range(search_lo, search_hi + 1), key=lambda k: mag[k])
    y0 = math.log(max(mag[peak_k - 1], 1e-18))
    y1 = math.log(max(mag[peak_k], 1e-18))
    y2 = math.log(max(mag[peak_k + 1], 1e-18))
    delta = parabolic_interp(y0, y1, y2)
    return (peak_k + delta) * bin_hz


def ref_f0_yin(
    window: list[float],
    sample_rate: int,
    fmin: float = 28.0,
    fmax: float = 1000.0,
    threshold: float = 0.12,
) -> tuple[float | None, float]:
    """FFT-accelerated YIN (CMNDF) returning (freq_hz, confidence_1_minus_cmndf)."""
    n = min(len(window), 8192)
    if n < 512:
        return None, 0.0
    win = window[:n]
    mean_v = sum(win) / n
    x = [v - mean_v for v in win]

    half_n = n // 2
    fft_n = next_pow2(n * 2)
    buf_a = [complex(x[i], 0.0) for i in range(half_n)] + [0j] * (fft_n - half_n)
    buf_b = [complex(x[i], 0.0) for i in range(n)] + [0j] * (fft_n - n)
    spec_a = fft(buf_a, inverse=False)
    spec_b = fft(buf_b, inverse=False)
    cross_spec = [a.conjugate() * b for a, b in zip(spec_a, spec_b)]
    acf = fft(cross_spec, inverse=True)

    # Prefix squared sums for exact difference function d(tau)
    sq_pref = [0.0] * (n + 1)
    for i, v in enumerate(x):
        sq_pref[i + 1] = sq_pref[i] + v * v

    max_tau = min(half_n - 2, int(math.ceil(sample_rate / fmin)))
    min_tau = max(2, int(math.floor(sample_rate / fmax)))
    if min_tau >= max_tau:
        return None, 0.0

    cmndf = [1.0] * (max_tau + 2)
    running_sum = 0.0
    for tau in range(1, max_tau + 2):
        # Difference over fixed window W = half_n
        e0 = sq_pref[half_n] - sq_pref[0]
        e1 = sq_pref[half_n + tau] - sq_pref[tau] if (half_n + tau) <= n else 0.0
        if (half_n + tau) > n:
            break
        d_tau = max(0.0, e0 + e1 - 2.0 * acf[tau].real)
        running_sum += d_tau
        cmndf[tau] = (d_tau * tau / running_sum) if running_sum > 1e-18 else 1.0

    tau_pick = None
    tau = min_tau
    while tau < max_tau:
        if cmndf[tau] < threshold:
            while tau + 1 < max_tau and cmndf[tau + 1] < cmndf[tau]:
                tau += 1
            tau_pick = tau
            break
        tau += 1

    if tau_pick is None:
        tau_pick = min(range(min_tau, max_tau), key=lambda t: cmndf[t])
    if tau_pick <= 1 or tau_pick >= max_tau:
        return None, 0.0
    delta = parabolic_interp(cmndf[tau_pick - 1], cmndf[tau_pick], cmndf[tau_pick + 1])
    freq = sample_rate / (tau_pick + delta)
    conf = max(0.0, min(1.0, 1.0 - cmndf[tau_pick]))
    return freq, conf


def cents_diff(freq_hz: float | None, ref_hz: float | None) -> float | None:
    if not freq_hz or not ref_hz or freq_hz <= 0 or ref_hz <= 0:
        return None
    return 1200.0 * math.log2(freq_hz / ref_hz)


def median_or_none(values: list[float]) -> float | None:
    return statistics.median(values) if values else None


def analyze_session(
    session_dir: pathlib.Path,
    min_rms_db: float,
    min_duration_ms: float,
    gap_ms: float,
) -> dict[str, Any]:
    wav_path = session_dir / "audio.wav"
    tel_path = session_dir / "telemetry.jsonl"
    if not wav_path.exists():
        raise FileNotFoundError(f"Missing {wav_path}")

    sample_rate, samples = read_wav_mono(wav_path)
    telemetry, sample_ranges = load_telemetry(tel_path)
    segments = segment_plucks(samples, sample_rate, min_rms_db=min_rms_db, min_duration_ms=min_duration_ms, gap_ms=gap_ms)

    rows: list[dict[str, Any]] = []
    for idx, (s_start, s_end) in enumerate(segments, 1):
        # Skip first 80 ms attack transient and analyze clean sustain window up to 500 ms
        skip = min(int(sample_rate * 0.080), max(0, (s_end - s_start) // 4))
        win_start = s_start + skip
        win_end = min(s_end, win_start + int(sample_rate * 0.500))
        sustain = samples[win_start:win_end]
        if len(sustain) < 1024:
            sustain = samples[s_start:s_end]

        ref_fft = ref_f0_fft_hps(sustain, sample_rate)
        ref_yin, yin_conf = ref_f0_yin(sustain, sample_rate)
        fft_yin_cents = cents_diff(ref_fft, ref_yin)
        ref_agree = fft_yin_cents is not None and abs(fft_yin_cents) <= 10.0
        ref_hz = ref_yin if (ref_yin and (ref_agree or yin_conf >= 0.85)) else (ref_fft or ref_yin)

        matched_frames: list[dict[str, Any]] = []
        if sample_ranges:
            for rec, (r0, r1) in zip(telemetry, sample_ranges):
                if r1 > win_start and r0 < s_end:
                    matched_frames.append(rec)

        raw_vals = [float(r["raw_hz"]) for r in matched_frames if r.get("raw_hz") is not None and float(r["raw_hz"]) > 0]
        smooth_vals = [
            float(r["smoothed_hz"]) for r in matched_frames if r.get("smoothed_hz") is not None and float(r["smoothed_hz"]) > 0
        ]
        target_vals = [float(r["target_hz"]) for r in matched_frames if r.get("target_hz") is not None and float(r["target_hz"]) > 0]
        tonus_cents_vals = [float(r["cents"]) for r in matched_frames if r.get("cents") is not None]
        angle_vals = [float(r["needle_angle_deg"]) for r in matched_frames if r.get("needle_angle_deg") is not None]
        conf_vals = [float(r["confidence"]) for r in matched_frames if r.get("confidence") is not None]
        note_counter = Counter(str(r.get("note_name") or "") for r in matched_frames if r.get("note_name"))
        str_counter = Counter(str(r.get("matched_string") or "") for r in matched_frames if r.get("matched_string"))
        gate_counter = Counter(
            f"{r.get('gate_state', '?')}/{r.get('reject_reason', '?')}"
            if r.get("reject_reason") not in (None, "none")
            else str(r.get("gate_state", "?"))
            for r in matched_frames
        )

        tonus_raw = median_or_none(raw_vals)
        tonus_smooth = median_or_none(smooth_vals)
        tonus_target = median_or_none(target_vals)
        tonus_cents = median_or_none(tonus_cents_vals)
        needle_deg = median_or_none(angle_vals)

        raw_err = cents_diff(tonus_raw, ref_hz)
        smooth_err = cents_diff(tonus_smooth, ref_hz)
        octave_flag = (
            (raw_err is not None and abs(abs(raw_err) - 1200.0) < 80.0)
            or (smooth_err is not None and abs(abs(smooth_err) - 1200.0) < 80.0)
        )

        rows.append(
            {
                "pluck": idx,
                "start_s": round(s_start / sample_rate, 3),
                "dur_s": round((s_end - s_start) / sample_rate, 3),
                "rms_db": round(rms_db(sustain), 1),
                "ref_fft_hz": round(ref_fft, 3) if ref_fft else None,
                "ref_yin_hz": round(ref_yin, 3) if ref_yin else None,
                "ref_yin_conf": round(yin_conf, 3),
                "ref_agree": ref_agree,
                "ref_hz": round(ref_hz, 3) if ref_hz else None,
                "tonus_raw_hz": round(tonus_raw, 3) if tonus_raw else None,
                "tonus_smooth_hz": round(tonus_smooth, 3) if tonus_smooth else None,
                "tonus_target_hz": round(tonus_target, 3) if tonus_target else None,
                "tonus_cents": round(tonus_cents, 2) if tonus_cents is not None else None,
                "raw_err_cents": round(raw_err, 2) if raw_err is not None else None,
                "smooth_err_cents": round(smooth_err, 2) if smooth_err is not None else None,
                "needle_deg": round(needle_deg, 2) if needle_deg is not None else None,
                "note": note_counter.most_common(1)[0][0] if note_counter else "—",
                "matched_string": str_counter.most_common(1)[0][0] if str_counter else "—",
                "conf": round(statistics.mean(conf_vals), 3) if conf_vals else 0.0,
                "gate": gate_counter.most_common(1)[0][0] if gate_counter else "—",
                "frames": len(matched_frames),
                "octave_err": octave_flag,
            }
        )

    smooth_errs = [abs(r["smooth_err_cents"]) for r in rows if r["smooth_err_cents"] is not None]
    drops_audio = int(telemetry[-1].get("dropped_audio_samples", 0)) if telemetry else 0
    drops_tel = int(telemetry[-1].get("dropped_telemetry_frames", 0)) if telemetry else 0
    return {
        "session_dir": str(session_dir),
        "sample_rate": sample_rate,
        "duration_s": round(len(samples) / max(1, sample_rate), 3),
        "telemetry_frames": len(telemetry),
        "dropped_audio_samples": drops_audio,
        "dropped_telemetry_frames": drops_tel,
        "plucks": rows,
        "summary": {
            "pluck_count": len(rows),
            "median_abs_smooth_err_cents": round(statistics.median(smooth_errs), 2) if smooth_errs else None,
            "max_abs_smooth_err_cents": round(max(smooth_errs), 2) if smooth_errs else None,
            "octave_errors": sum(1 for r in rows if r["octave_err"]),
            "ref_disagreements": sum(1 for r in rows if not r["ref_agree"]),
        },
    }


def fmt(val: Any, spec: str = "") -> str:
    if val is None:
        return "—"
    return format(val, spec) if spec else str(val)


def print_report(result: dict[str, Any]) -> None:
    print(f"Tonus Debug Session: {result['session_dir']}")
    print(
        f"Audio: {result['sample_rate']} Hz, {result['duration_s']:.2f}s | "
        f"Telemetry: {result['telemetry_frames']} frames | "
        f"Drops: audio={result['dropped_audio_samples']} tel={result['dropped_telemetry_frames']}"
    )
    print("-" * 124)
    header = (
        f"{'#':>2} {'Start':>6} {'dB':>5} {'Ref Hz':>8} {'FFT/YIN':>9} "
        f"{'Raw Hz':>8} {'Smth Hz':>8} {'RawErr':>7} {'SmErr':>7} "
        f"{'Needle':>7} {'Note/Str':>9} {'Gate'}"
    )
    print(header)
    print("-" * 124)
    for r in result["plucks"]:
        fft_yin_flag = "OK" if r["ref_agree"] else f"DIFF({fmt(r['ref_fft_hz'], '.1f')})"
        note_str = f"{r['note']}/{r['matched_string']}"
        print(
            f"{r['pluck']:>2} "
            f"{r['start_s']:>5.2f}s "
            f"{r['rms_db']:>5.1f} "
            f"{fmt(r['ref_hz'], '.2f'):>8} "
            f"{fft_yin_flag:>9} "
            f"{fmt(r['tonus_raw_hz'], '.2f'):>8} "
            f"{fmt(r['tonus_smooth_hz'], '.2f'):>8} "
            f"{fmt(r['raw_err_cents'], '+.1f'):>7} "
            f"{fmt(r['smooth_err_cents'], '+.1f'):>7} "
            f"{fmt(r['needle_deg'], '+.1f') + '°' if r['needle_deg'] is not None else '—':>7} "
            f"{note_str:>9} "
            f"{r['gate']}"
        )
    print("-" * 124)
    s = result["summary"]
    print(
        f"Summary: plucks={s['pluck_count']} | "
        f"median|err|={fmt(s['median_abs_smooth_err_cents'], '.2f')}c | "
        f"max|err|={fmt(s['max_abs_smooth_err_cents'], '.2f')}c | "
        f"octave_errors={s['octave_errors']} | "
        f"ref_disagreements={s['ref_disagreements']}"
    )


def main() -> int:
    parser = argparse.ArgumentParser(description="Analyze a Tonus Debug Mode session directory.")
    parser.add_argument("session_dir", type=pathlib.Path, help="Path containing audio.wav and telemetry.jsonl")
    parser.add_argument("--min-rms-db", type=float, default=-45.0, help="Minimum RMS dB threshold for plucks")
    parser.add_argument("--min-duration-ms", type=float, default=250.0, help="Minimum pluck duration in ms")
    parser.add_argument("--gap-ms", type=float, default=180.0, help="Silence gap in ms to close a pluck segment")
    parser.add_argument("--json", action="store_true", help="Emit JSON output instead of table")
    args = parser.parse_args()

    result = analyze_session(
        args.session_dir,
        min_rms_db=args.min_rms_db,
        min_duration_ms=args.min_duration_ms,
        gap_ms=args.gap_ms,
    )
    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print_report(result)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
