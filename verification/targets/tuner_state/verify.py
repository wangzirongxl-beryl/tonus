#!/usr/bin/env python3
"""Stage 3 real-target differential replay & live source-mutant verifier for `tuner_state`.

Enforces INV_REAL_TARGET_REPLAY:
  - Executes the REAL compiled `tonus-cli` binary (`replay_target: "REAL_IMPL"`).
  - Contains zero mocks. Fails closed if `tonus-cli` is not yet built.
  - Verifies proof_receipt.json, target.json, Rattle input hashes, and vectors.json.sha256.
  - Mutates real Rust files in temp copies when run with `--mutate` (default in Stage 3).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from typing import Any

TARGET_DIR = Path(__file__).resolve().parent
REPO_ROOT = TARGET_DIR.parents[2]
DEFAULT_CLI = REPO_ROOT / "core" / "target" / "release" / "tonus-cli"


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_proof_artifacts() -> tuple[dict[str, Any], dict[str, Any], str]:
    meta = json.loads((TARGET_DIR / "target.json").read_text(encoding="utf-8"))
    receipt = json.loads((TARGET_DIR / "proof_receipt.json").read_text(encoding="utf-8"))
    if receipt.get("proof_escapes") != 0:
        raise RuntimeError("proof_escapes != 0")
    if not receipt.get("oracle_passed"):
        raise RuntimeError("INV_ORACLE_BEFORE_FREEZE: oracle_passed is not true")
    if receipt["rattle"] != meta["rattle"] or receipt["binary_sha256"] != meta["binary_sha256"]:
        raise RuntimeError("rattle/binary hash mismatch between target.json and proof_receipt.json")
    rattle_dir = TARGET_DIR / "rattle" / meta["crate"]
    for rel, expected_sha in meta["inputs"].items():
        if sha256_file(rattle_dir / rel) != expected_sha or receipt["inputs"].get(rel) != expected_sha:
            raise RuntimeError(f"Rattle input {rel} hash drifted")
    vec_bytes = (TARGET_DIR / "vectors.json").read_bytes()
    actual_sha = hashlib.sha256(vec_bytes).hexdigest()
    lock_line = (TARGET_DIR / "vectors.json.sha256").read_text(encoding="utf-8").strip().split()[0]
    if actual_sha != meta["vectors_sha256"] or actual_sha != receipt["vectors_sha256"] or actual_sha != lock_line:
        raise RuntimeError(f"vectors.json SHA-256 mismatch: {actual_sha}")
    return meta, json.loads(vec_bytes.decode("utf-8")), actual_sha


def replay_vectors(cli_path: Path, vectors: list[dict[str, Any]]) -> list[dict[str, Any]]:
    payload = "\n".join(f"{v['tag']} " + " ".join(str(x) for x in v["inputs"]) for v in vectors) + "\n"
    proc = subprocess.run([str(cli_path), "replay-tuner-state"], input=payload, capture_output=True, text=True, timeout=60)
    if proc.returncode != 0:
        raise RuntimeError(f"tonus-cli replay-tuner-state failed ({proc.returncode}): {proc.stderr.strip()}")
    outs = [int(ln.strip()) for ln in proc.stdout.splitlines() if ln.strip()]
    if len(outs) != len(vectors):
        raise RuntimeError(f"Output count mismatch: sent {len(vectors)} got {len(outs)}")
    return [
        {"id": v["id"], "action": v["action"], "expected": v["expected"], "got": got}
        for v, got in zip(vectors, outs) if got != v["expected"]
    ]


def _write_with_bumped_mtime(path: Path, text: str) -> None:
    prev_ns = path.stat().st_mtime_ns if path.exists() else 0
    path.write_text(text, encoding="utf-8")
    target_ns = max(time.time_ns(), prev_ns + 1_000_000)
    os.utime(path, ns=(target_ns, target_ns))


def run_mutations(vectors: list[dict[str, Any]]) -> list[dict[str, Any]]:
    muts = json.loads((TARGET_DIR / "mutations.json").read_text(encoding="utf-8"))
    results = []
    with tempfile.TemporaryDirectory(prefix="mut_tuner_state_") as td:
        root_td = Path(td)
        core_copy = root_td / "core"
        shutil.copytree(REPO_ROOT / "core", core_copy, ignore=shutil.ignore_patterns("target"))
        target_dir = root_td / "target"
        env = dict(os.environ)
        env["CARGO_TARGET_DIR"] = str(target_dir)
        mutated_cli = target_dir / "release" / "tonus-cli"
        for m in muts:
            src_path = REPO_ROOT / m["file"]
            orig_text = src_path.read_text(encoding="utf-8")
            if orig_text.count(m["old"]) != 1:
                raise RuntimeError(f"Mutation {m['id']} site count != 1 in {m['file']}")
            target_file = root_td / m["file"]
            try:
                _write_with_bumped_mtime(target_file, orig_text.replace(m["old"], m["new"], 1))
                build = subprocess.run(
                    ["cargo", "build", "--release", "--offline", "--manifest-path", str(core_copy / "Cargo.toml"), "-p", "tonus-cli"],
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=180,
                )
                if build.returncode != 0:
                    raise RuntimeError(f"Mutated build failed for {m['id']}: {build.stderr[-600:]}")
                mismatches = replay_vectors(mutated_cli, vectors)
                if not mismatches:
                    raise RuntimeError(f"SURVIVED MUTANT against REAL_IMPL: {m['id']}")
                results.append({"id": m["id"], "invariant": m["invariant"], "killed": True, "divergences": len(mismatches)})
            finally:
                _write_with_bumped_mtime(target_file, orig_text)
    return results


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cli", type=Path, default=DEFAULT_CLI)
    ap.add_argument("--no-mutate", action="store_true")
    args = ap.parse_args()

    _, data, actual_sha = verify_proof_artifacts()
    if not args.cli.is_file():
        print(json.dumps({
            "ok": False, "target": "tuner_state", "replay_target": "REAL_IMPL",
            "status": "AWAITING_REAL_IMPL", "vectors_sha256": actual_sha,
            "reason": f"Real binary not yet built: {args.cli} (expected in Phase 1 W1.2)",
        }, indent=2), file=sys.stderr)
        return 3
    mismatches = replay_vectors(args.cli, data["vectors"])
    if mismatches:
        raise RuntimeError(f"Diverged on {len(mismatches)} vectors: {mismatches[:3]}")
    mut_results = [] if args.no_mutate else run_mutations(data["vectors"])
    print(json.dumps({
        "ok": True, "target": "tuner_state", "replay_target": "REAL_IMPL",
        "vectors_sha256": actual_sha, "vectors_replayed": len(data["vectors"]),
        "divergences": 0, "source_mutants_total": len(mut_results),
        "source_mutants_killed": sum(1 for m in mut_results if m["killed"]),
    }, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
