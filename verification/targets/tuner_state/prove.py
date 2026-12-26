#!/usr/bin/env python3
"""Prove verification/targets/tuner_state Rattle/AnTT contracts on Linux x86-64,
run independent Python oracle BEFORE freezing vectors (INV_ORACLE_BEFORE_FREEZE),
execute negative-control AnTT mutations (one per invariant), and emit vectors.json,
vectors.json.sha256, target.json, proof_receipt.json, and atlas/ artifacts."""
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
CRATE = "tonus_tuner_state"
TARGET_ID = "tuner_state"
ESCAPE_RE = re.compile(
    r"(^|[^A-Za-z0-9_])(admit|admitted|sorry|axiom|postulate|unproved|unchecked|assume|partial|unsafe|extern|proved)([^A-Za-z0-9_]|$)",
    re.IGNORECASE,
)
HERE = Path(__file__).resolve().parent

NEGATIVE_CONTROLS = [
    {
        "id": "nc01_inv_dt_invariance",
        "invariant": "INV_DT_INVARIANCE",
        "fn": "dt_onset_step",
        "old": "let next = onset_accum_us + dt_us;",
        "new": "let next = onset_accum_us + 1;",
        "title": "Frame-Counted Onset Replaces Physical dt Accumulation",
        "setup": "Onset accumulator advances under differing hop intervals (10ms vs 42ms).",
        "interleaving": "Replaces physical dt_us addition with constant +1 hop increment.",
        "bug_without_proof": "Lock latency shifts 4x when audio sample rate or buffer hop changes.",
    },
    {
        "id": "nc02_inv_onset_stability",
        "invariant": "INV_ONSET_STABILITY",
        "fn": "onset_is_locked",
        "old": "(attack_skip_rem_us == 0) & (onset_hold_us <= onset_accum_us)",
        "new": "attack_skip_rem_us == 0",
        "title": "Unstable Transient Locks Without Meeting Onset Hold",
        "setup": "Single frame arrives with attack_skip_rem_us=0 and onset_accum_us < onset_hold_us.",
        "interleaving": "Drops onset_hold_us <= onset_accum_us guard.",
        "bug_without_proof": "Gliding vowels and stray pluck artifacts flicker onto the display.",
    },
    {
        "id": "nc03_inv_octave_subharm_guard",
        "invariant": "INV_OCTAVE_SUBHARM_GUARD",
        "fn": "sub_octave_resolve",
        "old": "if (min_freq_mhz <= half) & (odd_thresh_bps < odd_ratio_bps) & (snr_thresh_bps < snr_bps) {",
        "new": "if (min_freq_mhz <= half) & (odd_thresh_bps < odd_ratio_bps) & (snr_thresh_bps < 0) {",
        "title": "Sub-Octave Guard Disabled Causes E2 2nd Harmonic Mislabel",
        "setup": "E2 weak fundamental locks at 164.814 Hz with valid odd ratio and SNR.",
        "interleaving": "Forces SNR check false, returning 164.814 Hz (E3) instead of 82.407 Hz (E2).",
        "bug_without_proof": "Wound low strings mislabel an octave high (e.g., E2 appears as D3).",
    },
    {
        "id": "nc04_inv_auto_vs_manual_lock",
        "invariant": "INV_AUTO_VS_MANUAL_LOCK",
        "fn": "auto_match_allowed",
        "old": "} else if auto_mode == 0 {\n        false",
        "new": "} else if auto_mode == 0 {\n        true",
        "title": "Manual Peg Lock Leaks Into String Switching",
        "setup": "User selects MANUAL mode (auto_mode=0) while playing an adjacent string (same_string=0).",
        "interleaving": "Returns true instead of false when auto_mode == 0.",
        "bug_without_proof": "Tuner jumps away from the user's manually locked tuning peg.",
    },
    {
        "id": "nc05_inv_hysteresis_no_chatter",
        "invariant": "INV_HYSTERESIS_NO_CHATTER",
        "fn": "direction_hysteresis",
        "old": "if cents_abs_cc <= (tol_cc + exit_hyst_cc) {",
        "new": "if cents_abs_cc <= tol_cc {",
        "title": "Missing Exit Hysteresis Causes PERFECT <-> LOW Chatter",
        "setup": "Already in PERFECT(3) at 4.5 cents with tol=4.0c and exit_hyst=1.5c.",
        "interleaving": "Drops exit_hyst_cc from Schmitt trigger threshold.",
        "bug_without_proof": "Green/amber in-tune indicator strobes noisily right at ±tolerance.",
    },
    {
        "id": "nc06_inv_chime_oneshot_and_blank",
        "invariant": "INV_CHIME_ONESHOT_AND_BLANK",
        "fn": "chime_blank_update",
        "old": "if (fired == 1) & (route_is_speaker == 1) {\n        chime_blank_us",
        "new": "if (fired == 1) & (route_is_speaker == 1) {\n        0",
        "title": "Speaker Chime Drops Mic Blanking Window",
        "setup": "Chime fires over device speaker (fired=1, route_is_speaker=1).",
        "interleaving": "Sets mic blanking duration to 0 instead of chime_blank_us.",
        "bug_without_proof": "Microphone hears its own chime and falsely self-locks.",
    },
    {
        "id": "nc07_inv_chime_repeat",
        "invariant": "INV_CHIME_ONESHOT_AND_BLANK",
        "fn": "chime_should_fire",
        "old": "(is_perfect == 1) & (already_chimed == 0) & (cooldown_rem_us == 0) & (in_tune_hold_us <= in_tune_accum_us)",
        "new": "(is_perfect == 1) & (cooldown_rem_us == 0) & (in_tune_hold_us <= in_tune_accum_us)",
        "title": "In-Tune Chime Refires Continuously While String Sustains",
        "setup": "String remains PERFECT after already_chimed=1 and cooldown expired.",
        "interleaving": "Drops already_chimed == 0 guard.",
        "bug_without_proof": "Bell chimes repeatedly on a single tuned pluck.",
    },
    {
        "id": "nc08_inv_decay_tail_freeze",
        "invariant": "INV_DECAY_TAIL_FREEZE",
        "fn": "decay_state",
        "old": "if decay_elapsed_us < decay_hold_us { 2 } else { 0 }",
        "new": "if decay_elapsed_us < decay_hold_us { 1 } else { 0 }",
        "title": "Decay Tail Tracks Room Noise Instead of Freezing Pitch",
        "setup": "Locked string falls below decay tail ratio while still above noise gate.",
        "interleaving": "Returns TRACK_LIVE(1) instead of DECAY_HOLD_FREEZE(2).",
        "bug_without_proof": "Needle drifts erratically into room noise at the end of every pluck.",
    },
]


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_no_escapes(rattle_dir: Path) -> dict[str, str]:
    hashes: dict[str, str] = {}
    for rel in ("BUILD.bazel", "src/main.rt", "proofs/Lib.antt"):
        p = rattle_dir / rel
        text = p.read_text(encoding="utf-8")
        m = ESCAPE_RE.search(text)
        if m:
            raise RuntimeError(f"Forbidden proof escape '{m.group(2)}' in {p}")
        hashes[rel] = sha256_file(p)
    return hashes


def count_rattle_proofs(main_rt: Path) -> tuple[int, int]:
    lines = main_rt.read_text(encoding="utf-8").splitlines()
    return (
        sum(1 for ln in lines if ln == "#[total]"),
        sum(1 for ln in lines if ln.startswith("    ensures ")),
    )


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
                "id": nc["id"],
                "invariant": nc["invariant"],
                "fn": nc["fn"],
                "title": nc["title"],
                "setup": nc["setup"],
                "interleaving": nc["interleaving"],
                "bug_without_proof": nc["bug_without_proof"],
                "caught_by_antt": True,
                "diagnostic": diag,
            })
            print(f"[ANTT CAUGHT] {nc['id']} ({nc['invariant']}) -> {diag}", flush=True)
    return results


def eval_batch(binary: Path, queries: list[str]) -> list[int]:
    payload = "\n".join(queries) + "\n"
    proc = subprocess.run([str(binary)], input=payload, capture_output=True, text=True, check=True, timeout=60)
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
            vectors.append({"id": f"ts-{len(vectors)+1:04d}", "tag": tag, "action": action, "inputs": inputs})

    for acc in (0, 20_000, 50_000, 60_000):
        for dt in (10_000, 21_000, 42_000):
            for ib in (0, 1):
                add(1, "dt_onset_step", [acc, dt, ib, 60_000])
    for acc in (0, 59_999, 60_000, 90_000):
        for sk in (0, 1, 10_000):
            add(2, "onset_is_locked", [acc, 60_000, sk])
    for rem in (0, 20_000, 50_000):
        for dt in (10_000, 21_000, 42_000):
            for atk in (0, 1):
                add(3, "attack_skip_update", [rem, dt, atk, 50_000])
    for cand in (61_736, 100_000, 164_814, 392_000):
        for minf in (26_000, 55_000, 170_000):
            for chk in (0, 1):
                for odd in (10, 45):
                    for snr in (10_000, 18_000):
                        add(4, "sub_octave_resolve", [cand, minf, chk, odd, 25, snr, 12_500])
    for auto in (0, 1):
        for low, high in ((0, 0), (1, 0), (0, 1)):
            for cents in (500, 17_500, 18_000, 25_000, 25_100, 55_000, 55_100):
                for sharp in (0, 1):
                    for sw in (80_000, 120_000):
                        for same in (0, 1):
                            add(5, "auto_match_allowed", [auto, low, high, cents, sharp, sw, 120_000, same])
    for prev in (0, 1, 2, 3):
        for cents in (0, 399, 400, 401, 550, 551, 1200):
            for sharp in (0, 1):
                add(6, "direction_hysteresis", [prev, cents, sharp, 400, 150])
    for perf in (0, 1):
        for acc in (0, 249_999, 250_000):
            for already in (0, 1):
                for cd in (0, 100):
                    add(7, "chime_should_fire", [perf, acc, 250_000, already, cd])
    for rem in (0, 50_000, 900_000):
        for dt in (20_000, 100_000):
            for fired in (0, 1):
                for spk in (0, 1):
                    add(8, "chime_blank_update", [rem, dt, fired, spk, 900_000])
    for rms in (8, 12, 50, 200):
        for el in (0, 100_000, 450_000):
            for lock in (0, 1):
                add(9, "decay_state", [rms, 12, 500, 2000, el, 450_000, lock])
    for prev in (0, 1000, 5000):
        for raw in (950, 960, 1000, 1040, 1045, 1046, 1100):
            add(10, "display_deadband", [prev, raw, 45])
    for freq in (30_868, 48_199, 48_200, 50_000, 51_800, 51_801, 58_200, 60_000, 61_800, 61_801, 82_407):
        for hr in (0, 200, 399, 400, 4500):
            add(11, "hum_is_rejected", [freq, hr, 400])

    queries = [f"{v['tag']} " + " ".join(str(x) for x in v["inputs"]) for v in vectors]
    outputs = eval_batch(binary, queries)
    for v, out in zip(vectors, outputs):
        v["expected"] = out
    return {"schema": "tonus-tuner-state-vectors.v1", "target": TARGET_ID, "vector_count": len(vectors), "vectors": vectors}


def write_atlas(out_dir: Path, vec_data: dict[str, Any], neg_results: list[dict[str, Any]], oracle_res: dict[str, Any]) -> None:
    atlas = out_dir / "atlas"
    atlas.mkdir(parents=True, exist_ok=True)
    lines = [
        "# `tuner_state` Escalation Matrix & Invariants",
        "",
        "| Invariant | Function | Condition | Outcome |",
        "| --- | --- | --- | --- |",
        "| `INV_DT_INVARIANCE` | `dt_onset_step`, `attack_skip_update` | Any hop interval | Physical `us` elapsed accumulation |",
        "| `INV_ONSET_STABILITY` | `onset_is_locked` | `onset_accum < onset_hold` or attack skip active | Locked = `false` |",
        "| `INV_OCTAVE_SUBHARM_GUARD` | `sub_octave_resolve` | `f/2 >= min_freq` + odd ratio + SNR | Snaps to `f/2` |",
        "| `INV_AUTO_VS_MANUAL_LOCK` | `auto_match_allowed` | `auto_mode == 0` or out-of-band | Blocks switch |",
        "| `INV_HYSTERESIS_NO_CHATTER` | `direction_hysteresis`, `display_deadband` | Already `PERFECT` | Schmitt exit `tol + exit_hyst` |",
        "| `INV_CHIME_ONESHOT_AND_BLANK` | `chime_should_fire`, `chime_blank_update` | One-shot + speaker route | Arms `chime_blank_us` |",
        "| `INV_DECAY_TAIL_FREEZE` | `decay_state` | Tail < ratio while above noise gate | Holds `DECAY_HOLD_FREEZE(2)` |",
        "",
        f"Oracle pre-freeze: **{oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']} PASSED**. Vectors: **{vec_data['vector_count']}**.",
    ]
    (atlas / "tuner_state_escalation_matrix.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

    sb = ["# `tuner_state` Counterexample Storyboards", ""]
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
    (atlas / "tuner_state_counterexample_storyboards.md").write_text("\n".join(sb), encoding="utf-8")

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"/>
<title>Tonus tuner_state Loop Map</title>
<style>body{{font-family:-apple-system,sans-serif;background:#0f1117;color:#e6edf3;margin:24px}}
svg{{background:#161b22;border:1px solid #30363d;border-radius:10px;width:100%;max-width:960px}}
.n rect{{fill:#21262d;stroke:#34d399;stroke-width:1.5;rx:8}}.n text{{fill:#e6edf3;font-size:12px;text-anchor:middle;font-weight:600}}
.e{{stroke:#8b949e;stroke-width:1.4;fill:none;marker-end:url(#a)}}</style></head><body>
<h1>Tonus <code>tuner_state</code> Loop Map</h1>
<p>Pinned Rattle: <code>{PINNED_RATTLE[:12]}</code> · Vectors: {vec_data['vector_count']} · Negative controls: {len(neg_results)}/{len(neg_results)} · Oracle: {oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']}</p>
<svg viewBox="0 0 920 220"><defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="#8b949e"/></marker></defs>
<g class="n"><rect x="20" y="80" width="110" height="40"/><text x="75" y="104">SILENT</text></g>
<g class="n"><rect x="170" y="80" width="130" height="40"/><text x="235" y="104">ATTACK_SKIP</text></g>
<g class="n"><rect x="340" y="80" width="130" height="40"/><text x="405" y="104">ONSET_HOLD</text></g>
<g class="n"><rect x="510" y="80" width="150" height="40"/><text x="585" y="104">LOCKED_DISPLAY</text></g>
<g class="n"><rect x="700" y="30" width="180" height="40"/><text x="790" y="54">CHIME + MIC_BLANK</text></g>
<g class="n"><rect x="700" y="130" width="180" height="40"/><text x="790" y="154">DECAY_HOLD_FREEZE</text></g>
<path class="e" d="M130 100 L170 100"/><path class="e" d="M300 100 L340 100"/><path class="e" d="M470 100 L510 100"/>
<path class="e" d="M660 90 L700 50"/><path class="e" d="M660 110 L700 150"/></svg></body></html>\n"""
    (atlas / "tuner_state_loop_map.html").write_text(html, encoding="utf-8")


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
