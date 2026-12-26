#!/usr/bin/env python3
"""Offline real-guitar session evaluator for Tonus Debug Mode recordings.

Replays one or more local Debug Mode session directories (or standalone WAVs)
through the compiled `tonus-cli replay-debug` binary, groups locked hops into
per-pluck segments, and reports octave errors, chime glitches, and optional
speech-window false locks.

Privacy invariant: never hardcode or commit personal audio paths or recordings.

Examples:
  python3 scripts/eval_real_sessions.py /path/to/session_dir
  python3 scripts/eval_real_sessions.py /path/to/session_dir --sound-enabled \
      --expect-plucks 12 --speech-range 59:64 --speech-range 97:112.5
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import statistics
import subprocess
import sys
from typing import Any

STD_STRINGS = [
    ("E2", 40, 82.4069),
    ("A2", 45, 110.0000),
    ("D3", 50, 146.8324),
    ("G3", 55, 195.9977),
    ("B3", 59, 246.9417),
    ("E4", 64, 329.6276),
]

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CLI = REPO_ROOT / "core" / "target" / "release" / "tonus-cli"


def nearest_std_string(hz: float) -> tuple[str, float]:
    best_name = "--"
    best_c = 0.0
    best_abs = 1e9
    for name, _midi, ref_hz in STD_STRINGS:
        c = 1200.0 * math.log2(hz / ref_hz)
        if abs(c) < best_abs:
            best_abs = abs(c)
            best_name = name
            best_c = c
    return (best_name if best_abs <= 175.0 else "--"), best_c


def parse_range(spec: str) -> tuple[float, float]:
    parts = spec.split(":", 1)
    if len(parts) != 2:
        raise ValueError(f"Invalid range '{spec}', expected start:end in seconds")
    lo, hi = float(parts[0]), float(parts[1])
    if hi <= lo:
        raise ValueError(f"Range end must exceed start: '{spec}'")
    return lo, hi


def resolve_wav(target: Path) -> Path:
    if target.is_dir():
        wav = target / "audio.wav"
        if not wav.is_file():
            raise FileNotFoundError(f"No audio.wav found inside {target}")
        return wav
    if not target.is_file():
        raise FileNotFoundError(f"WAV file not found: {target}")
    return target


def segment_runs(rows: list[dict[str, Any]]) -> list[dict[str, Any]]:
    runs: list[dict[str, Any]] = []
    cur: dict[str, Any] | None = None

    def flush() -> None:
        nonlocal cur
        if cur is None:
            return
        hzs = cur["hzs"]
        if len(hzs) >= 2:
            med_hz = statistics.median(hzs)
            st, med_c = nearest_std_string(med_hz)
            errs = [1200.0 * math.log2(h / med_hz) for h in hzs]
            runs.append({
                "t0": round(cur["t0"], 2),
                "t1": round(cur["t1"], 2),
                "duration_ms": round((cur["t1"] - cur["t0"]) * 1000.0, 1),
                "hops": len(hzs),
                "string": st,
                "median_hz": round(med_hz, 2),
                "median_cents": round(med_c, 1),
                "spread_c": round(max(errs) - min(errs), 1),
                "max_dev_c": round(max(abs(e) for e in errs), 1),
                "chime_events": cur["chime_events"],
                "decay_frozen_hops": cur["decay_frozen_hops"],
            })
        cur = None

    for r in rows:
        hz = r.get("smoothed_hz")
        locked = r.get("signal_state") == 5 and isinstance(hz, (int, float)) and hz > 0.0
        t_s = float(r["t_s"])
        if not locked:
            flush()
            continue
        st, _ = nearest_std_string(float(hz))
        if cur is not None:
            gap = t_s - cur["t1"]
            jump_c = abs(1200.0 * math.log2(float(hz) / cur["last_hz"]))
            if gap > 0.12 or st != cur["string"] or jump_c > 55.0:
                flush()
        if cur is None:
            cur = {
                "t0": t_s,
                "t1": t_s,
                "string": st,
                "last_hz": float(hz),
                "hzs": [float(hz)],
                "chime_events": 1 if r.get("chime_triggered") else 0,
                "decay_frozen_hops": 1 if r.get("decay_frozen") else 0,
            }
        else:
            cur["t1"] = t_s
            cur["last_hz"] = float(hz)
            cur["hzs"].append(float(hz))
            if r.get("chime_triggered"):
                cur["chime_events"] += 1
            if r.get("decay_frozen"):
                cur["decay_frozen_hops"] += 1
    flush()
    return runs


def eval_session(
    cli: Path,
    target: Path,
    *,
    block_size: int,
    sound_enabled: bool,
    speech_ranges: list[tuple[float, float]],
    expect_windows: list[dict[str, Any]] | None,
) -> dict[str, Any]:
    wav = resolve_wav(target)
    cmd = [str(cli), "replay-debug", str(wav), "--block", str(block_size)]
    if sound_enabled:
        cmd.append("--sound-enabled")
    proc = subprocess.run(cmd, capture_output=True, text=True, check=True, timeout=180)
    rows = [json.loads(line) for line in proc.stdout.splitlines() if line.strip()]
    runs = segment_runs(rows)

    # Detect chime pulls: any locked hop within 450 ms of a chime_triggered event jumping > 25c
    chime_times = [float(r["t_s"]) for r in rows if r.get("chime_triggered")]
    chime_glitches = 0
    for r in rows:
        if r.get("signal_state") == 5 and isinstance(r.get("smoothed_hz"), (int, float)):
            t_s = float(r["t_s"])
            if any(0.0 < t_s - ct <= 0.45 for ct in chime_times):
                cents = r.get("cents")
                if isinstance(cents, (int, float)) and abs(float(cents)) > 25.0:
                    chime_glitches += 1

    # Detect sustained false locks (> 100 ms) inside any caller-supplied speech intervals
    speech_false_locks: list[dict[str, Any]] = []
    for lo, hi in speech_ranges:
        for run in runs:
            ov_lo = max(lo, run["t0"])
            ov_hi = min(hi, run["t1"])
            if (ov_hi - ov_lo) > 0.100:
                speech_false_locks.append({**run, "speech_window": [lo, hi]})

    # Score against optional expected pluck windows [{"t0":..., "t1":..., "string":..., "expected_hz":...}]
    window_results: list[dict[str, Any]] = []
    octave_errors = 0
    matched_count = 0
    if expect_windows:
        for w in expect_windows:
            lo = float(w["t0"])
            hi = float(w["t1"])
            exp_str = w["string"]
            exp_hz = w.get("expected_hz")
            tol_c = float(w.get("tol_cents", 20.0))
            hits = [
                r for r in rows
                if lo <= float(r["t_s"]) <= hi
                and r.get("signal_state") == 5
                and isinstance(r.get("smoothed_hz"), (int, float))
                and float(r["smoothed_hz"]) > 0.0
            ]
            if not hits:
                window_results.append({"window": [lo, hi], "expected": exp_str, "ok": False, "reason": "no_lock"})
                continue
            hzs = [float(r["smoothed_hz"]) for r in hits]
            med_hz = statistics.median(hzs)
            got_str, _ = nearest_std_string(med_hz)
            ref_hz = float(exp_hz) if exp_hz else next(f for n, _, f in STD_STRINGS if n == exp_str)
            err_c = 1200.0 * math.log2(med_hz / ref_hz)
            oct_err = any(abs(1200.0 * math.log2(h / ref_hz)) > 600.0 for h in hzs)
            if oct_err:
                octave_errors += 1
            ok = (got_str == exp_str) and not oct_err and (abs(err_c) <= tol_c if exp_hz else True)
            if ok:
                matched_count += 1
            window_results.append({
                "window": [lo, hi],
                "expected": exp_str,
                "got": got_str,
                "hops": len(hits),
                "median_hz": round(med_hz, 2),
                "err_cents": round(err_c, 2),
                "octave_error": oct_err,
                "ok": ok,
            })

    ok = (chime_glitches == 0) and (len(speech_false_locks) == 0) and (octave_errors == 0)
    if expect_windows is not None:
        ok = ok and (matched_count == len(expect_windows))

    return {
        "session": str(target.name),
        "hops": len(rows),
        "run_count": len(runs),
        "chime_events": len(chime_times),
        "chime_glitches": chime_glitches,
        "speech_false_locks": speech_false_locks,
        "octave_errors": octave_errors,
        "expected_count": len(expect_windows) if expect_windows is not None else None,
        "matched_count": matched_count if expect_windows is not None else None,
        "windows": window_results,
        "runs": runs,
        "ok": ok,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("sessions", nargs="+", type=Path, help="Session dir(s) containing audio.wav or WAV path(s)")
    ap.add_argument("--cli", type=Path, default=DEFAULT_CLI)
    ap.add_argument("--block", type=int, default=512)
    ap.add_argument("--sound-enabled", action="store_true")
    ap.add_argument("--speech-range", action="append", default=[], help="start:end seconds (repeatable)")
    ap.add_argument("--expect-json", type=Path, default=None, help="Optional JSON mapping session name to expected pluck windows")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    if not args.no_build and (args.cli == DEFAULT_CLI or not args.cli.is_file()):
        subprocess.run(
            ["cargo", "build", "--release", "--offline", "--locked", "--manifest-path", str(REPO_ROOT / "core" / "Cargo.toml"), "-p", "tonus-cli"],
            check=True,
        )

    speech_ranges = [parse_range(r) for r in args.speech_range]
    expect_map: dict[str, list[dict[str, Any]]] = {}
    if args.expect_json is not None:
        expect_map = json.loads(args.expect_json.read_text(encoding="utf-8"))

    results = []
    all_ok = True
    for target in args.sessions:
        expect_w = expect_map.get(target.name)
        res = eval_session(
            args.cli,
            target,
            block_size=args.block,
            sound_enabled=args.sound_enabled,
            speech_ranges=speech_ranges,
            expect_windows=expect_w,
        )
        results.append(res)
        if not res["ok"]:
            all_ok = False

    if args.json:
        print(json.dumps({"ok": all_ok, "sessions": results}, indent=2))
    else:
        for res in results:
            print(f"=== {res['session']} (runs={res['run_count']}, chimes={res['chime_events']}, chime_glitches={res['chime_glitches']}, speech_false_locks={len(res['speech_false_locks'])}, oct_err={res['octave_errors']}) ===")
            for run in res["runs"]:
                print(
                    f"  {run['t0']:6.2f}..{run['t1']:6.2f}s ({run['hops']:2d} hops)  "
                    f"{run['string']:<2s}  {run['median_hz']:7.2f} Hz ({run['median_cents']:+6.1f}c)  "
                    f"spread={run['spread_c']:4.1f}c"
                    + (f"  [CHIME×{run['chime_events']}]" if run["chime_events"] else "")
                )
            if res["windows"]:
                print(f"  -- Expected windows: {res['matched_count']}/{res['expected_count']} matched --")
                for w in res["windows"]:
                    status = "OK" if w["ok"] else "FAIL"
                    print(f"    [{status}] {w['window'][0]:.2f}..{w['window'][1]:.2f}s exp={w['expected']} got={w.get('got','--')} hz={w.get('median_hz','--')} err={w.get('err_cents','--')}c hops={w.get('hops',0)}")
            if res["speech_false_locks"]:
                print("  -- Speech false locks (>100ms): --")
                for fl in res["speech_false_locks"]:
                    print(f"    [FAIL] {fl['t0']:.2f}..{fl['t1']:.2f}s {fl['string']} {fl['median_hz']:.2f} Hz (win={fl['speech_window']})")

    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
