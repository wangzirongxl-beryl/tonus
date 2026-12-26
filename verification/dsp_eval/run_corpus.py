#!/usr/bin/env python3
"""Evaluate Tonus real DSP pipeline against all 104 golden WAV fixtures + zero-alloc check.

Uses contracts/corpus/generate_corpus.py into a temporary directory, verifies
all 104 fixture SHA-256 hashes against manifest.json, and executes the real
compiled `tonus-cli eval-wav` binary across every fixture.
"""
from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
CORPUS_GEN = REPO_ROOT / "contracts" / "corpus" / "generate_corpus.py"
MANIFEST = REPO_ROOT / "contracts" / "corpus" / "manifest.json"
DEFAULT_CLI = REPO_ROOT / "core" / "target" / "release" / "tonus-cli"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cli", type=Path, default=DEFAULT_CLI)
    ap.add_argument("--check-zero-alloc", action="store_true")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    # Always run incremental release build (when using default CLI path) so a
    # stale tonus-cli binary can never mask regressions against HEAD.
    if args.cli == DEFAULT_CLI or not args.cli.is_file():
        subprocess.run(
            ["cargo", "build", "--release", "--offline", "--locked", "--manifest-path", str(REPO_ROOT / "core" / "Cargo.toml"), "-p", "tonus-cli"],
            check=True,
        )

    zero_alloc_ok = None
    if args.check_zero_alloc:
        proc = subprocess.run(
            ["cargo", "test", "--release", "--offline", "--manifest-path", str(REPO_ROOT / "core" / "Cargo.toml"), "-p", "tonus-dsp", "--test", "zero_alloc"],
            capture_output=True, text=True, check=True,
        )
        zero_alloc_ok = proc.returncode == 0

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    failures: list[dict] = []
    summaries: dict[str, dict] = {}

    with tempfile.TemporaryDirectory(prefix="tonus_dsp_eval_") as td:
        out_dir = Path(td)
        # Generate & verify SHA-256 hashes of all 104 deterministic WAV fixtures
        subprocess.run([sys.executable, str(CORPUS_GEN), "--out-dir", str(out_dir), "--verify", str(MANIFEST)], check=True, capture_output=True, text=True)

        for fx in manifest["fixtures"]:
            wav_path = out_dir / fx["path"]
            cat = fx["category"]
            stats = summaries.setdefault(cat, {"total": 0, "passed": 0, "max_median_c": 0.0, "octave_errors": 0, "false_locks": 0})
            stats["total"] += 1

            if "expected_sequence" in fx:
                proc = subprocess.run(
                    [str(args.cli), "replay-debug", str(wav_path), "--block", "512", "--instrument", fx["instrument"], "--material", fx["string_material"]],
                    capture_output=True, text=True, check=True, timeout=30,
                )
                rows = [json.loads(ln) for ln in proc.stdout.splitlines() if ln.strip()]
                budget = fx.get("median_cents_budget", 3.0)
                seq_fail = None
                for seg in fx["expected_sequence"]:
                    f0 = seg["expected_freq_hz"]
                    hits = [
                        float(r["smoothed_hz"]) for r in rows
                        if seg["t_start_s"] <= float(r["t_s"]) <= seg["t_end_s"]
                        and r.get("signal_state") == 5
                        and isinstance(r.get("smoothed_hz"), (int, float))
                        and float(r["smoothed_hz"]) > 0.0
                    ]
                    if not hits:
                        seq_fail = {"id": fx["id"], "category": cat, "reason": "seq_no_lock", "expected_hz": f0, "window": [seg["t_start_s"], seg["t_end_s"]]}
                        break
                    errs = [abs(1200.0 * math.log2(f / f0)) for f in hits]
                    med_c = statistics.median(errs)
                    oct_errs = sum(1 for e in errs if e > 600.0)
                    stats["max_median_c"] = max(stats["max_median_c"], med_c)
                    stats["octave_errors"] += oct_errs
                    if med_c > budget or oct_errs > 0:
                        seq_fail = {
                            "id": fx["id"], "category": cat, "reason": "seq_accuracy_or_octave",
                            "expected_hz": f0, "window": [seg["t_start_s"], seg["t_end_s"]],
                            "median_hz": round(statistics.median(hits), 3),
                            "median_cents": round(med_c, 3), "budget_cents": budget,
                            "octave_errors": oct_errs,
                        }
                        break
                if seq_fail:
                    failures.append(seq_fail)
                else:
                    stats["passed"] += 1
                continue

            if fx.get("eval_start_ms") is not None or fx.get("max_cents_budget") is not None:
                proc = subprocess.run(
                    [str(args.cli), "replay-debug", str(wav_path), "--block", "512", "--instrument", fx["instrument"], "--material", fx["string_material"], "--extended"],
                    capture_output=True, text=True, check=True, timeout=30,
                )
                rows = [json.loads(ln) for ln in proc.stdout.splitlines() if ln.strip()]
                start_s = float(fx.get("eval_start_ms", 250)) / 1000.0
                freqs = [
                    float(r["smoothed_hz"]) for r in rows
                    if float(r["t_s"]) >= start_s
                    and r.get("signal_state") == 5
                    and not r.get("decay_frozen")
                    and isinstance(r.get("smoothed_hz"), (int, float))
                    and float(r["smoothed_hz"]) > 0.0
                ]
                res = {"any_lock": any(r.get("signal_state") == 5 for r in rows), "first_lock_ms": -1.0, "freqs": freqs}
            else:
                proc = subprocess.run(
                    [str(args.cli), "eval-wav", str(wav_path), fx["instrument"], fx["string_material"]],
                    capture_output=True, text=True, check=True, timeout=30,
                )
                res = json.loads(proc.stdout)

            if fx["expected_lock"]:
                f0 = fx["expected_freq_hz"]
                freqs = res["freqs"]
                if not freqs:
                    failures.append({"id": fx["id"], "category": cat, "reason": "no_lock", "first_lock_ms": res["first_lock_ms"]})
                    continue
                errs = [abs(1200.0 * math.log2(f / f0)) for f in freqs]
                med_c = statistics.median(errs)
                max_c = max(errs)
                p95_c = sorted(errs)[min(len(errs) - 1, int(0.95 * len(errs)))]
                oct_errs = sum(1 for e in errs if e > 600.0)
                stats["max_median_c"] = max(stats["max_median_c"], med_c)
                stats["octave_errors"] += oct_errs
                budget = fx.get("median_cents_budget", 1.5)
                max_budget = fx.get("max_cents_budget")
                if med_c > budget or oct_errs > 0 or (max_budget is not None and max_c > max_budget):
                    failures.append({
                        "id": fx["id"], "category": cat, "reason": "accuracy_or_octave",
                        "expected_hz": f0, "median_hz": statistics.median(freqs),
                        "median_cents": round(med_c, 3), "max_cents": round(max_c, 3),
                        "p95_cents": round(p95_c, 3),
                        "budget_cents": budget, "octave_errors": oct_errs,
                    })
                else:
                    stats["passed"] += 1
            else:
                if res["any_lock"]:
                    stats["false_locks"] += 1
                    failures.append({
                        "id": fx["id"], "category": cat, "reason": "false_lock",
                        "first_lock_ms": res["first_lock_ms"],
                        "median_hz": statistics.median(res["freqs"]) if res["freqs"] else None,
                    })
                else:
                    stats["passed"] += 1

    report = {
        "ok": len(failures) == 0,
        "replay_target": "REAL_IMPL",
        "zero_alloc_verified": zero_alloc_ok,
        "fixture_count": manifest["fixture_count"],
        "passed_count": manifest["fixture_count"] - len(failures),
        "failed_count": len(failures),
        "categories": summaries,
        "failures": failures,
    }
    print(json.dumps(report, indent=2))
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
