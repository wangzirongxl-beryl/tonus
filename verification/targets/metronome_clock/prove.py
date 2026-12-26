#!/usr/bin/env python3
"""Prove verification/targets/metronome_clock Rattle/AnTT contracts on Linux x86-64,
run independent Python Fraction oracle BEFORE freezing vectors (INV_ORACLE_BEFORE_FREEZE),
execute negative-control AnTT mutations, and emit vectors.json, proof_receipt.json, and atlas/."""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from typing import Any

PINNED_RATTLE = "3237c1496bb7566637d2bacf51c67d8c984d4e56"
CRATE = "tonus_metronome_clock"
TARGET_ID = "metronome_clock"
ESCAPE_RE = re.compile(
    r"(^|[^A-Za-z0-9_])(admit|admitted|sorry|axiom|postulate|unproved|unchecked|assume|partial|unsafe|extern|proved)([^A-Za-z0-9_]|$)",
    re.IGNORECASE,
)
HERE = Path(__file__).resolve().parent

NEGATIVE_CONTROLS = [
    {
        "id": "nc01_inv_zero_secular_drift",
        "invariant": "INV_ZERO_SECULAR_DRIFT",
        "fn": "bresenham_step_period",
        "old": "if den <= sum { period_int + 1 } else { period_int }",
        "new": "period_int",
        "title": "Truncating Remainder Causes Secular Tempo Drift",
        "setup": "Accumulating integer floor(sr*60/bpm) drops fractional samples every beat.",
        "interleaving": "Drops +1 carry branch in bresenham_step_period.",
        "bug_without_proof": "Drifts hundreds to thousands of samples across 10,000 beats.",
    },
    {
        "id": "nc02_inv_bresenham_rem_bound",
        "invariant": "INV_ZERO_SECULAR_DRIFT",
        "fn": "bresenham_next_rem",
        "old": "if den <= sum { sum - den } else { sum }",
        "new": "sum",
        "title": "Unbounded Remainder Overflows Denominator",
        "setup": "rem + period_rem >= den.",
        "interleaving": "Omits subtracting den when carry triggers.",
        "bug_without_proof": "Accumulator grows monotonically and corrupts beat spacing.",
    },
    {
        "id": "nc03_inv_swing_sum_preservation",
        "invariant": "INV_SWING_SUM_PRESERVATION",
        "fn": "swing_odd_frames",
        "old": "beat_frames - even",
        "new": "beat_frames / 2",
        "title": "Uncoupled Swing Odd Slot Alters Tempo",
        "setup": "Swung eighth pair at 66% swing.",
        "interleaving": "Replaces exact complement beat_frames - even with beat_frames / 2.",
        "bug_without_proof": "Swing speeds up or slows down the entire bar.",
    },
    {
        "id": "nc04_inv_compound_6_8_grouping",
        "invariant": "INV_COMPOUND_6_8_GROUPING",
        "fn": "compound_6_8_accent",
        "old": "} else if (compound_mode == 1) & (slot == 3) {\n        1",
        "new": "} else if (compound_mode == 1) & (slot == 3) {\n        0",
        "title": "Compound 6/8 Loses Secondary Macro-Beat Accent",
        "setup": "Compound 6/8 mode at slot 3 (second dotted-quarter pulse).",
        "interleaving": "Returns weak(0) instead of secondary macro accent(1).",
        "bug_without_proof": "6/8 feels like 6 flat beats instead of [3,3].",
    },
    {
        "id": "nc05_inv_trainer_ramp_bounded",
        "invariant": "INV_TRAINER_RAMP_BOUNDED",
        "fn": "trainer_next_bpm",
        "old": "if target_bpm_milli < next { target_bpm_milli } else { next }",
        "new": "next",
        "title": "BPM Trainer Overshoots Target Tempo",
        "setup": "cur=139 BPM, target=140 BPM, step=+2 BPM at bar boundary.",
        "interleaving": "Removes clamp to target_bpm_milli.",
        "bug_without_proof": "Tempo ramps past target and breaks max BPM invariant.",
    },
    {
        "id": "nc06_inv_live_bpm_phase_continuity",
        "invariant": "INV_LIVE_BPM_PHASE_CONTINUITY",
        "fn": "rescale_phase_rem",
        "old": "{\n    (old_rem * new_den) / old_den\n}",
        "new": "{\n    old_rem\n}",
        "title": "Mid-Beat BPM Change Leaves Unscaled Remainder Out of Bounds",
        "setup": "old_rem=750, old_den=1000, new_den=500.",
        "interleaving": "Keeps old_rem >= new_den instead of proportional rescale.",
        "bug_without_proof": "Fires spurious double-click or breaks phase bound invariant.",
    },
    {
        "id": "nc07_inv_stop_reset_clean",
        "invariant": "INV_STOP_RESET_CLEAN",
        "fn": "transport_next_running",
        "old": "else if (cmd == 1) | (cmd == 2) { 0 }",
        "new": "else if cmd == 2 { 0 }",
        "title": "STOP Fails to Halt Running Metronome",
        "setup": "Running=1 receives STOP(1).",
        "interleaving": "Drops cmd == 1 halt condition.",
        "bug_without_proof": "Ghost clicks continue emitting after pressing Stop.",
    },
]


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_no_escapes(rattle_dir: Path) -> dict[str, str]:
    hashes: dict[str, str] = {}
    for rel in ("BUILD.bazel", "src/main.rt", "proofs/Lib.antt"):
        p = rattle_dir / rel
        m = ESCAPE_RE.search(p.read_text(encoding="utf-8"))
        if m:
            raise RuntimeError(f"Forbidden proof escape '{m.group(2)}' in {p}")
        hashes[rel] = sha256_file(p)
    return hashes


def count_rattle_proofs(main_rt: Path) -> tuple[int, int]:
    lines = main_rt.read_text(encoding="utf-8").splitlines()
    return sum(1 for ln in lines if ln == "#[total]"), sum(1 for ln in lines if ln.startswith("    ensures "))


def bazel_prove(rattle_root: Path, src_dir: Path, crate: str, *, output_base: Path | None = None) -> tuple[bool, str, Path | None]:
    pkg = Path(tempfile.mkdtemp(dir=rattle_root, prefix=f"legion_{crate}_"))
    try:
        (pkg / "src").mkdir()
        (pkg / "proofs").mkdir()
        for rel in ("BUILD.bazel", "src/main.rt", "proofs/Lib.antt"):
            shutil.copy2(src_dir / rel, pkg / rel)
        cmd = ["bazel"]
        if output_base is not None:
            cmd.append(f"--output_base={output_base}")
        cmd.extend(["build", "--jobs=4", f"//{pkg.name}:{crate}"])
        proc = subprocess.run(cmd, cwd=rattle_root, capture_output=True, text=True, timeout=300)
        out = (proc.stdout or "") + "\n" + (proc.stderr or "")
        if proc.returncode != 0:
            return False, out, None
        built = rattle_root / "bazel-bin" / pkg.name / crate
        if not built.is_file() and output_base is not None:
            bdir = subprocess.check_output(["bazel", f"--output_base={output_base}", "info", "bazel-bin"], cwd=rattle_root, text=True).strip()
            built = Path(bdir) / pkg.name / crate
        if not built.is_file():
            return False, f"missing binary {built}\n{out}", None
        dst = Path(tempfile.mkdtemp(prefix=f"bin_{crate}_")) / crate
        shutil.copy2(built, dst)
        dst.chmod(0o755)
        return True, out, dst
    finally:
        shutil.rmtree(pkg, ignore_errors=True)


def run_negative_controls(rattle_root: Path, src_dir: Path, crate: str, *, output_base: Path | None = None) -> list[dict[str, Any]]:
    orig_rt = (src_dir / "src/main.rt").read_text(encoding="utf-8")
    results: list[dict[str, Any]] = []
    for nc in NEGATIVE_CONTROLS:
        if orig_rt.count(nc["old"]) != 1:
            raise RuntimeError(f"Negative control {nc['id']}: expected 1 match for snippet")
        mut_rt = orig_rt.replace(nc["old"], nc["new"], 1)
        with tempfile.TemporaryDirectory(prefix=f"neg_{nc['id']}_") as td:
            mdir = Path(td)
            (mdir / "src").mkdir()
            (mdir / "proofs").mkdir()
            shutil.copy2(src_dir / "BUILD.bazel", mdir / "BUILD.bazel")
            shutil.copy2(src_dir / "proofs/Lib.antt", mdir / "proofs/Lib.antt")
            (mdir / "src/main.rt").write_text(mut_rt, encoding="utf-8")
            ok, out, bin_p = bazel_prove(rattle_root, mdir, crate, output_base=output_base)
            if bin_p:
                shutil.rmtree(bin_p.parent, ignore_errors=True)
            if ok:
                raise RuntimeError(f"NEGATIVE CONTROL FAILED: {nc['id']} compiled cleanly!")
            diag = ""
            fn_marker = f"`{nc['fn']}`"
            for ln in out.splitlines():
                if fn_marker in ln and ("doesn't prove" in ln or "error" in ln.lower()):
                    diag = ln.strip()
                    break
            if not diag:
                raise RuntimeError(f"NEGATIVE CONTROL {nc['id']} failed without expected AnTT diagnostic for {fn_marker}:\n{out[-800:]}")
            results.append({
                "id": nc["id"], "invariant": nc["invariant"], "fn": nc["fn"],
                "title": nc["title"], "setup": nc["setup"], "interleaving": nc["interleaving"],
                "bug_without_proof": nc["bug_without_proof"], "caught_by_antt": True, "diagnostic": diag,
            })
            print(f"[ANTT CAUGHT] {nc['id']} ({nc['invariant']}) -> {diag}", flush=True)
    return results


def eval_batch(binary: Path, queries: list[str]) -> list[int]:
    proc = subprocess.run([str(binary)], input="\n".join(queries) + "\n", capture_output=True, text=True, check=True, timeout=60)
    rows = [int(ln.strip()) for ln in proc.stdout.splitlines() if ln.strip()]
    if len(rows) != len(queries):
        raise RuntimeError(f"Batch mismatch: sent {len(queries)} got {len(rows)}")
    return rows


def generate_vectors(binary: Path) -> dict[str, Any]:
    vectors: list[dict[str, Any]] = []
    seen: set[tuple[int, tuple[int, ...]]] = set()

    def add(tag: int, action: str, inputs: list[int]) -> None:
        key = (tag, tuple(inputs))
        if key not in seen:
            seen.add(key)
            vectors.append({"id": f"mc-{len(vectors)+1:04d}", "tag": tag, "action": action, "inputs": inputs})

    for den in (7, 100, 1000):
        for rem in (0, 1, den // 2, den - 1):
            for prem in (0, 1, den // 2, den - 1):
                add(1, "bresenham_next_rem", [rem, prem, den])
                add(2, "bresenham_next_carry", [rem, prem, den])
                add(3, "bresenham_step_period", [24000, rem, prem, den])
    for bf in (22050, 24001, 41143, 48000):
        for sw in (5000, 5800, 6600, 6667, 7500):
            add(4, "swing_even_frames", [bf, sw])
            add(5, "swing_odd_frames", [bf, sw])
    for slot in range(6):
        for cm in (0, 1):
            add(6, "compound_6_8_accent", [slot, cm])
    for cm in (0, 1):
        for ref in (0, 1, 2):
            add(7, "compound_6_8_beats_per_bar", [cm, ref])
    for cur in (60_000, 139_000, 140_000, 299_000):
        for bar in (0, 4, 5, 8):
            for sub in (0, 1):
                for beat in (0, 1):
                    for en in (0, 1):
                        add(8, "trainer_next_bpm", [cur, 140_000, 2_000, bar, 4, sub, beat, en])
    for orem in (0, 250, 750, 999):
        for nden in (333, 800, 1000, 1200):
            add(9, "rescale_phase_rem", [orem, 1000, nden])
    for run in (0, 1):
        for cmd in (0, 1, 2, 3):
            add(10, "transport_next_running", [run, cmd])
            add(11, "reset_counter_value", [cmd, 42 if run else 0])

    outputs = eval_batch(binary, [f"{v['tag']} " + " ".join(str(x) for x in v["inputs"]) for v in vectors])
    for v, out in zip(vectors, outputs):
        v["expected"] = out
    return {"schema": "tonus-metronome-clock-vectors.v1", "target": TARGET_ID, "vector_count": len(vectors), "vectors": vectors}


def write_atlas(out_dir: Path, vec_data: dict[str, Any], neg_results: list[dict[str, Any]], oracle_res: dict[str, Any]) -> None:
    atlas = out_dir / "atlas"
    atlas.mkdir(parents=True, exist_ok=True)
    lines = [
        "# `metronome_clock` Escalation Matrix & Invariants",
        "",
        "| Invariant | Function | Guarantee |",
        "| --- | --- | --- |",
        "| `INV_ZERO_SECULAR_DRIFT` | `bresenham_next_rem`, `bresenham_next_carry`, `bresenham_step_period` | 0-sample cumulative error over 10,000+ beats |",
        "| `INV_SWING_SUM_PRESERVATION` | `swing_even_frames`, `swing_odd_frames` | `even + odd == beat_frames` identically |",
        "| `INV_COMPOUND_6_8_GROUPING` | `compound_6_8_accent`, `compound_6_8_beats_per_bar` | `[3,3]` macro accent & dotted-quarter/eighth ref |",
        "| `INV_TRAINER_RAMP_BOUNDED` | `trainer_next_bpm` | Bar-boundary ramp, never overshoots target |",
        "| `INV_LIVE_BPM_PHASE_CONTINUITY` | `rescale_phase_rem` | Proportional rescale strictly `< new_den` |",
        "| `INV_STOP_RESET_CLEAN` | `transport_next_running`, `reset_counter_value` | Immediate halt on STOP, idempotent zero on RESET |",
        "",
        f"Oracle pre-freeze: **{oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']} PASSED**. Vectors: **{vec_data['vector_count']}**.",
    ]
    (atlas / "metronome_clock_escalation_matrix.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

    sb = ["# `metronome_clock` Counterexample Storyboards", ""]
    for i, nc in enumerate(neg_results, 1):
        sb.extend([
            f"## {i}. {nc['title']} (`{nc['invariant']}`)",
            f"- **Function:** `{nc['fn']}`",
            f"- **Setup:** {nc['setup']}",
            f"- **Fault:** {nc['interleaving']}",
            f"- **Risk:** {nc['bug_without_proof']}",
            f"- **AnTT Verdict:** `CAUGHT` (`{nc['diagnostic']}`)",
            "",
        ])
    (atlas / "metronome_clock_counterexample_storyboards.md").write_text("\n".join(sb), encoding="utf-8")

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"/>
<title>Tonus metronome_clock Loop Map</title>
<style>body{{font-family:-apple-system,sans-serif;background:#0f1117;color:#e6edf3;margin:24px}}
svg{{background:#161b22;border:1px solid #30363d;border-radius:10px;width:100%;max-width:960px}}
.n rect{{fill:#21262d;stroke:#58a6ff;stroke-width:1.5;rx:8}}.n text{{fill:#e6edf3;font-size:12px;text-anchor:middle;font-weight:600}}
.e{{stroke:#8b949e;stroke-width:1.4;fill:none;marker-end:url(#a)}}</style></head><body>
<h1>Tonus <code>metronome_clock</code> Loop Map</h1>
<p>Pinned Rattle: <code>{PINNED_RATTLE[:12]}</code> · Vectors: {vec_data['vector_count']} · Negative controls: {len(neg_results)}/{len(neg_results)} · Oracle: {oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']}</p>
<svg viewBox="0 0 920 200"><defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="#8b949e"/></marker></defs>
<g class="n"><rect x="20" y="75" width="110" height="40"/><text x="75" y="99">STOPPED</text></g>
<g class="n"><rect x="170" y="75" width="170" height="40"/><text x="255" y="99">BRESENHAM_TICK</text></g>
<g class="n"><rect x="380" y="75" width="150" height="40"/><text x="455" y="99">SWING_PAIR</text></g>
<g class="n"><rect x="570" y="30" width="160" height="40"/><text x="650" y="54">6/8 MACRO [3,3]</text></g>
<g class="n"><rect x="570" y="120" width="160" height="40"/><text x="650" y="144">TRAINER_RAMP</text></g>
<g class="n"><rect x="765" y="75" width="135" height="40"/><text x="832" y="99">PHASE_RESCALE</text></g>
<path class="e" d="M130 95 L170 95"/><path class="e" d="M340 95 L380 95"/><path class="e" d="M530 85 L570 50"/>
<path class="e" d="M530 105 L570 140"/><path class="e" d="M730 95 L765 95"/></svg></body></html>\n"""
    (atlas / "metronome_clock_loop_map.html").write_text(html, encoding="utf-8")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--rattle-root", type=Path, required=True)
    ap.add_argument("--out-dir", type=Path, required=True)
    ap.add_argument("--output-base", type=Path, default=None)
    args = ap.parse_args()

    rattle_root = args.rattle_root.resolve()
    output_base = args.output_base.resolve() if args.output_base else None
    rev = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=rattle_root, text=True).strip()
    if rev != PINNED_RATTLE:
        raise RuntimeError(f"Unexpected Rattle rev {rev} != {PINNED_RATTLE}")

    rattle_dir = HERE / "rattle" / CRATE
    input_hashes = check_no_escapes(rattle_dir)
    total_fns, ensures_clauses = count_rattle_proofs(rattle_dir / "src/main.rt")
    print(f"[PROVE] {TARGET_ID}: {total_fns} #[total] fns, {ensures_clauses} ensures clauses, 0 escapes", flush=True)

    ok, out, bin_path = bazel_prove(rattle_root, rattle_dir, CRATE, output_base=output_base)
    if not ok or bin_path is None:
        print(out, file=sys.stderr)
        raise RuntimeError(f"Rattle proof FAILED for {TARGET_ID}")
    bin_sha = sha256_file(bin_path)
    print(f"[PROVED] {TARGET_ID} binary sha256={bin_sha}", flush=True)

    try:
        oracle_proc = subprocess.run([sys.executable, str(HERE / "oracle.py"), "--binary", str(bin_path)], capture_output=True, text=True, check=True, timeout=60)
        oracle_res = json.loads(oracle_proc.stdout)
        print(f"[ORACLE] {oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']} scenarios PASSED pre-freeze", flush=True)
        neg_results = run_negative_controls(rattle_root, rattle_dir, CRATE, output_base=output_base)
        vec_data = generate_vectors(bin_path)
    finally:
        shutil.rmtree(bin_path.parent, ignore_errors=True)

    args.out_dir.mkdir(parents=True, exist_ok=True)
    vec_path = args.out_dir / "vectors.json"
    vec_path.write_text(json.dumps(vec_data, indent=2) + "\n", encoding="utf-8")
    vec_sha = sha256_file(vec_path)
    (args.out_dir / "vectors.json.sha256").write_text(f"{vec_sha}  vectors.json\n", encoding="utf-8")
    write_atlas(args.out_dir, vec_data, neg_results, oracle_res)

    meta = {
        "target": TARGET_ID, "crate": CRATE, "rattle": PINNED_RATTLE,
        "total_functions": total_fns, "ensures_clauses": ensures_clauses,
        "zero_proof_escapes": True, "oracle_passed": True,
        "oracle_scenarios_total": oracle_res["scenarios_total"],
        "oracle_scenarios_passed": oracle_res["scenarios_passed"],
        "binary_sha256": bin_sha, "vectors_sha256": vec_sha,
        "vector_count": vec_data["vector_count"], "inputs": input_hashes,
        "negative_controls": neg_results,
    }
    (args.out_dir / "target.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")

    receipt = {
        "target": TARGET_ID, "crate": CRATE, "rattle": PINNED_RATTLE,
        "proved_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "prover_host": "linux-x86_64", "binary_sha256": bin_sha, "vectors_sha256": vec_sha,
        "total_functions": total_fns, "ensures_clauses": ensures_clauses, "proof_escapes": 0,
        "oracle_passed": True, "oracle_scenarios_total": oracle_res["scenarios_total"],
        "oracle_scenarios_passed": oracle_res["scenarios_passed"],
        "vector_count": vec_data["vector_count"],
        "negative_controls_total": len(neg_results),
        "negative_controls_caught": sum(1 for x in neg_results if x["caught_by_antt"]),
        "inputs": input_hashes,
    }
    (args.out_dir / "proof_receipt.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt, indent=2), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
