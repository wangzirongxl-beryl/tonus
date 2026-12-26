#!/usr/bin/env python3
"""Prove verification/targets/music_theory Rattle/AnTT contracts on Linux x86-64,
run independent Python oracle BEFORE freezing vectors (INV_ORACLE_BEFORE_FREEZE),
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
CRATE = "tonus_music_theory"
TARGET_ID = "music_theory"
ESCAPE_RE = re.compile(
    r"(^|[^A-Za-z0-9_])(admit|admitted|sorry|axiom|postulate|unproved|unchecked|assume|partial|unsafe|extern|proved)([^A-Za-z0-9_]|$)",
    re.IGNORECASE,
)
HERE = Path(__file__).resolve().parent

NEGATIVE_CONTROLS = [
    {
        "id": "nc01_inv_temperament_monotonicity",
        "invariant": "INV_TEMPERAMENT_MONOTONICITY",
        "fn": "clamp_a4_mhz",
        "old": "if a4_mhz < 415000 { 415000 }",
        "new": "if a4_mhz < 415000 { a4_mhz }",
        "title": "A4 Calibration Below 415 Hz Unclamped",
        "setup": "User supplies A4 = 400000 mHz.",
        "interleaving": "Returns raw a4_mhz instead of clamping to 415000.",
        "bug_without_proof": "Allows invalid concert pitch calibration outside [415, 466] Hz.",
    },
    {
        "id": "nc02_inv_enharmonic_consistency",
        "invariant": "INV_ENHARMONIC_CONSISTENCY",
        "fn": "use_flats_for_spelling",
        "old": "(key_sig_neg == 1) | (tuning_is_flat == 1)",
        "new": "key_sig_neg == 1",
        "title": "Eb Standard Emits Sharp Names (C# Instead of Db)",
        "setup": "AUTO accidental mode with Eb Standard (tuning_is_flat=1, key_sig_neg=0).",
        "interleaving": "Drops tuning_is_flat == 1 check.",
        "bug_without_proof": "Flat tunings display incorrect sharps (D#/G#/C#).",
    },
    {
        "id": "nc03_inv_chord_capo_window",
        "invariant": "INV_CHORD_VOICING_SOUNDNESS",
        "fn": "voicing_fret_in_window",
        "old": "} else if fret < capo_fret {\n        false",
        "new": "} else if fret < capo_fret {\n        true",
        "title": "Chord Voicing Places Finger Behind Capo",
        "setup": "Capo at fret 3, candidate voicing uses fret 2 (not muted).",
        "interleaving": "Returns true for fret < capo_fret.",
        "bug_without_proof": "Produces physically unplayable chords behind the capo.",
    },
    {
        "id": "nc04_inv_chord_stretch",
        "invariant": "INV_CHORD_VOICING_SOUNDNESS",
        "fn": "voicing_stretch_ok",
        "old": "(max_fretted - min_fretted) <= max_stretch",
        "new": "true",
        "title": "Chord Solver Allows Impossible Finger Span",
        "setup": "Frets 1..6 with max_stretch=4.",
        "interleaving": "Skips span <= max_stretch check.",
        "bug_without_proof": "Suggests physically unplayable chord diagrams.",
    },
    {
        "id": "nc05_inv_barre_soundness",
        "invariant": "INV_CHORD_VOICING_SOUNDNESS",
        "fn": "barre_string_ok",
        "old": "(string_muted == 0) & (barre_fret <= string_fret)",
        "new": "string_muted == 0",
        "title": "Barre Spans Over Lower-Fretted String",
        "setup": "Barre on fret 2 crosses a string fretted at fret 1.",
        "interleaving": "Drops barre_fret <= string_fret guard.",
        "bug_without_proof": "Draws impossible barre lines crossing lower fretted notes.",
    },
    {
        "id": "nc06_inv_store_migration_fail_closed",
        "invariant": "INV_STORE_MIGRATION_LOSSLESS_AND_SAFE",
        "fn": "store_migrate_status",
        "old": "} else if 1 < schema_version {\n        3",
        "new": "} else if 1 < schema_version {\n        1",
        "title": "Future schema_version=2 Silently Accepted/Downgraded",
        "setup": "Valid JSON with schema_version=2 loaded by v1 app.",
        "interleaving": "Returns OK_ALREADY_V1_IDEMPOTENT(1) instead of ERR_SCHEMA_UNSUPPORTED(3).",
        "bug_without_proof": "Silently corrupts or wipes user data created by newer app versions.",
    },
    {
        "id": "nc07_inv_store_bpm_clamp",
        "invariant": "INV_STORE_MIGRATION_LOSSLESS_AND_SAFE",
        "fn": "clamp_bpm_milli",
        "old": "else if 300000 < bpm_milli { 300000 }",
        "new": "else if 300000 < bpm_milli { bpm_milli }",
        "title": "Out-of-Range BPM Passes Migration Unclamped",
        "setup": "Legacy v0 JSON contains BPM 400000 mBPM.",
        "interleaving": "Drops upper clamp at 300000.",
        "bug_without_proof": "Migrated state violates schema_v1.json maximum BPM bound.",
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
            vectors.append({"id": f"mt-{len(vectors)+1:04d}", "tag": tag, "action": action, "inputs": inputs})

    for f in (30_868, 82_407, 440_000, 880_000):
        add(1, "et_octave_freq", [f])
    for a4 in (400_000, 414_999, 415_000, 440_000, 442_000, 466_000, 466_001, 480_000):
        add(2, "clamp_a4_mhz", [a4])
    for f1, f2, m1, m2 in ((82_407, 87_307, 40, 41), (87_307, 82_407, 40, 41), (440_000, 440_000, 69, 69), (440_000, 440_000, 69, 70)):
        add(3, "temperament_strict_order", [f1, f2, m1, m2])
    for pref in (0, 1, 2):
        for kn in (0, 1):
            for tf in (0, 1):
                add(4, "use_flats_for_spelling", [pref, kn, tf])
    for midi in range(23, 72, 3):
        add(5, "spell_pc_index", [midi])
    for fret in (0, 2, 3, 5, 6, 8, 12):
        for muted in (0, 1):
            for capo in (0, 2, 3):
                for base in (1, 5):
                    add(6, "voicing_fret_in_window", [fret, muted, capo, base])
    for mn, mx, has in ((0, 0, 0), (1, 4, 1), (2, 5, 1), (1, 5, 1), (1, 6, 1), (5, 3, 1)):
        add(7, "voicing_stretch_ok", [mn, mx, 4, has])
    for in_b in (0, 1):
        for mut in (0, 1):
            for sf in (1, 2, 3):
                add(8, "barre_string_ok", [in_b, mut, sf, 2])
    for ver in (0, 1, 2, 99):
        for ok in (0, 1):
            add(9, "store_migrate_status", [ver, ok])
    for bpm in (10_000, 19_999, 20_000, 120_000, 300_000, 300_001, 400_000):
        add(10, "clamp_bpm_milli", [bpm])

    outputs = eval_batch(binary, [f"{v['tag']} " + " ".join(str(x) for x in v["inputs"]) for v in vectors])
    for v, out in zip(vectors, outputs):
        v["expected"] = out
    return {"schema": "tonus-music-theory-vectors.v1", "target": TARGET_ID, "vector_count": len(vectors), "vectors": vectors}


def write_atlas(out_dir: Path, vec_data: dict[str, Any], neg_results: list[dict[str, Any]], oracle_res: dict[str, Any]) -> None:
    atlas = out_dir / "atlas"
    atlas.mkdir(parents=True, exist_ok=True)
    lines = [
        "# `music_theory` Escalation Matrix & Invariants",
        "",
        "| Invariant | Function | Guarantee |",
        "| --- | --- | --- |",
        "| `INV_TEMPERAMENT_MONOTONICITY` | `et_octave_freq`, `clamp_a4_mhz`, `temperament_strict_order` | A4 in `[415,466]` Hz, strict order, ET octave doubling |",
        "| `INV_ENHARMONIC_CONSISTENCY` | `use_flats_for_spelling`, `spell_pc_index` | Pitch-class mod 12 bijection, explicit & flat-tuning spelling |",
        "| `INV_CHORD_VOICING_SOUNDNESS` | `voicing_fret_in_window`, `voicing_stretch_ok`, `barre_string_ok` | Valid capo, `baseFret`, finger span, contiguous barre |",
        "| `INV_STORE_MIGRATION_LOSSLESS_AND_SAFE` | `store_migrate_status`, `clamp_bpm_milli` | Fail-closed `schema_version > 1`, idempotent v1, BPM clamp |",
        "",
        f"Oracle pre-freeze: **{oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']} PASSED**. Vectors: **{vec_data['vector_count']}**.",
    ]
    (atlas / "music_theory_escalation_matrix.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

    sb = ["# `music_theory` Counterexample Storyboards", ""]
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
    (atlas / "music_theory_counterexample_storyboards.md").write_text("\n".join(sb), encoding="utf-8")

    html = f"""<!doctype html><html lang="en"><head><meta charset="utf-8"/>
<title>Tonus music_theory Loop Map</title>
<style>body{{font-family:-apple-system,sans-serif;background:#0f1117;color:#e6edf3;margin:24px}}
svg{{background:#161b22;border:1px solid #30363d;border-radius:10px;width:100%;max-width:960px}}
.n rect{{fill:#21262d;stroke:#f59e0b;stroke-width:1.5;rx:8}}.n text{{fill:#e6edf3;font-size:12px;text-anchor:middle;font-weight:600}}
.e{{stroke:#8b949e;stroke-width:1.4;fill:none;marker-end:url(#a)}}</style></head><body>
<h1>Tonus <code>music_theory</code> Loop Map</h1>
<p>Pinned Rattle: <code>{PINNED_RATTLE[:12]}</code> · Vectors: {vec_data['vector_count']} · Negative controls: {len(neg_results)}/{len(neg_results)} · Oracle: {oracle_res['scenarios_passed']}/{oracle_res['scenarios_total']}</p>
<svg viewBox="0 0 920 200"><defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="#8b949e"/></marker></defs>
<g class="n"><rect x="20" y="75" width="160" height="40"/><text x="100" y="99">A4 / TEMPERAMENT</text></g>
<g class="n"><rect x="220" y="75" width="150" height="40"/><text x="295" y="99">SPELL_NOTE</text></g>
<g class="n"><rect x="410" y="30" width="210" height="40"/><text x="515" y="54">CHORD_VOICING_GATE</text></g>
<g class="n"><rect x="410" y="120" width="210" height="40"/><text x="515" y="144">STORE_MIGRATE_V0_V1</text></g>
<g class="n"><rect x="665" y="120" width="220" height="40"/><text x="775" y="144">FAIL_CLOSED (&gt;v1)</text></g>
<path class="e" d="M180 95 L220 95"/><path class="e" d="M370 85 L410 50"/>
<path class="e" d="M370 105 L410 140"/><path class="e" d="M620 140 L665 140"/></svg></body></html>\n"""
    (atlas / "music_theory_loop_map.html").write_text(html, encoding="utf-8")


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
