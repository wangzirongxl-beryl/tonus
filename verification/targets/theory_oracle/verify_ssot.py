#!/usr/bin/env python3
"""Independent zero-human music-theory SSOT verifier for Tonus.

Runs `tonus-cli dump-theory-ssot` (or a prebuilt binary via --cli) and verifies every
chord, movable expansion, solver output, capo transposition, rhythm pattern, progression,
Roman numeral, starter drill, and legacy seed JSON against first-principles music theory.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys

REPO_ROOT = Path(__file__).resolve().parents[3]

# Independent first-principles pitch-class intervals relative to root (0..11)
QUALITY_ALLOWED = {
    0: {0, 4, 7},        # major
    1: {0, 3, 7},        # minor
    2: {0, 4, 7, 10},    # dom7
    3: {0, 4, 7, 11},    # maj7
    4: {0, 3, 7, 10},    # min7
    5: {0, 5, 7},        # sus4
    6: {0, 4, 7, 2},     # add9
    7: {0, 2, 7},        # sus2
    8: {0, 3, 6},        # dim
    9: {0, 4, 8},        # aug
    10: {0, 7},          # power 5
    11: {0, 4, 7, 9},    # maj6
    12: {0, 3, 7, 9},    # min6
}

QUALITY_REQUIRED_BASE = {
    0: {0, 4},
    1: {0, 3},
    2: {0, 4, 10},
    3: {0, 4, 11},
    4: {0, 3, 10},
    5: {0, 5, 7},
    6: {0, 4, 2},
    7: {0, 2, 7},
    8: {0, 3, 6},
    9: {0, 4, 8},
    10: {0, 7},
    11: {0, 4, 9},
    12: {0, 3, 9},
}

QUALITY_NAME_TO_CODE = {
    "major": 0, "minor": 1, "dom7": 2, "maj7": 3, "min7": 4,
    "sus4": 5, "add9": 6, "sus2": 7, "dim": 8, "aug": 9,
    "5": 10, "6": 11, "m6": 12,
}

# Explicit mapping from legacy seed IDs (preserved for web/linux compatibility) to Rust SSOT IDs
RHYTHM_SEED_TO_SSOT = {
    "folk-island": "strum-folk-island",
    "pop-basic-8": "strum-pop-8",
    "rock-drive": "strum-rock-drive",
    "waltz-34": "strum-waltz-34",
    "pick-5323": "pick-pop-arpeggio",
    "pick-travis": "pick-travis",
    "pick-68-ballad": "pick-68-ballad",
    "groove-blues": "strum-blues-shuffle",
    "groove-reggae": "strum-reggae-skank",
    "groove-bossa": "pick-bossa",
}

DEGREE_MAJOR = {"I": 0, "II": 2, "III": 4, "IV": 5, "V": 7, "VI": 9, "VII": 11}
DEGREE_MINOR = {"I": 0, "II": 2, "III": 3, "IV": 5, "V": 7, "VI": 8, "VII": 10}


def required_pcs(root: int, quality: int, is_guitar: bool, is_library: bool) -> set[int]:
    if is_library and is_guitar and quality in (0, 1):
        ivs = QUALITY_ALLOWED[quality]
    else:
        ivs = QUALITY_REQUIRED_BASE[quality]
    return {(root + iv) % 12 for iv in ivs}


def check_voicing(
    *,
    ctx: str,
    open_midis: list[int],
    frets: list[int],
    fingers: list[int],
    root_pc: int,
    quality: int,
    bass_pc: int,
    capo_fret: int,
    base_fret: int,
    barre_fret: int,
    barre_from: int,
    barre_to: int,
    max_diagram_fret: int | None,
    is_reentrant: bool,
    is_guitar: bool,
    is_library: bool,
    style: int | None,
    max_stretch: int,
) -> list[str]:
    errs: list[str] = []
    n = len(open_midis)
    if len(frets) != n or len(fingers) != n:
        return [f"{ctx}: length mismatch frets={len(frets)} fingers={len(fingers)} n={n}"]

    allowed = {(root_pc + iv) % 12 for iv in QUALITY_ALLOWED[quality]}
    if bass_pc >= 0 and quality == 1 and (bass_pc - root_pc) % 12 == 10:
        allowed.add(bass_pc % 12)
    req = required_pcs(root_pc, quality, is_guitar, is_library)

    sounding: set[int] = set()
    seen_s = False
    ended_s = False
    min_rel = 999
    max_rel = 0
    has_fretted = False
    finger_fret: dict[int, int] = {}
    lowest_midi = 999
    lowest_pc = -1

    for s in range(n):
        f = frets[s]
        fg = fingers[s]
        if f < 0:
            if fg != 0:
                errs.append(f"{ctx}: muted string {s} has nonzero finger {fg}")
            if seen_s:
                ended_s = True
            continue
        if ended_s and (style is None or style not in (3, 4)):
            errs.append(f"{ctx}: internal mute before string {s} frets={frets}")
        seen_s = True
        if f < capo_fret:
            errs.append(f"{ctx}: string {s} fret {f} behind capo {capo_fret}")
        if max_diagram_fret is not None and f > max_diagram_fret:
            errs.append(f"{ctx}: string {s} fret {f} exceeds max {max_diagram_fret}")
        midi = open_midis[s] + f
        pc = midi % 12
        if pc not in allowed:
            errs.append(f"{ctx}: string {s} fret {f} sounds non-chord pc={pc} allowed={sorted(allowed)}")
        sounding.add(pc)
        if midi < lowest_midi:
            lowest_midi = midi
            lowest_pc = pc

        rel = f - capo_fret
        if rel == 0:
            if fg != 0:
                errs.append(f"{ctx}: open/capo string {s} fret {f} has nonzero finger {fg}")
        else:
            has_fretted = True
            min_rel = min(min_rel, rel)
            max_rel = max(max_rel, rel)
            if not (1 <= fg <= 4):
                errs.append(f"{ctx}: fretted string {s} fret {f} has invalid finger {fg}")
                continue
            in_barre = barre_fret > 0 and f == barre_fret and barre_from <= s <= barre_to
            if in_barre:
                if fg != 1:
                    errs.append(f"{ctx}: barre string {s} fret {f} must use finger 1 (got {fg})")
            else:
                if fg in finger_fret:
                    errs.append(f"{ctx}: finger {fg} overloaded (fret {finger_fret[fg]} and string {s} fret {f}) frets={frets} fingers={fingers}")
                finger_fret[fg] = f

    if not req.issubset(sounding):
        errs.append(f"{ctx}: missing required tones {sorted(req - sounding)} frets={frets}")
    if has_fretted and (max_rel - min_rel) > max_stretch:
        errs.append(f"{ctx}: stretch {max_rel - min_rel} > {max_stretch} frets={frets}")
    if barre_fret > 0:
        if barre_fret <= capo_fret or barre_from >= barre_to or barre_to >= n:
            errs.append(f"{ctx}: invalid barre metadata fret={barre_fret} span={barre_from}..{barre_to}")
        else:
            for s in range(barre_from, barre_to + 1):
                if frets[s] < barre_fret:
                    errs.append(f"{ctx}: barre span includes lower/muted string {s} fret={frets[s]} < {barre_fret}")
                if frets[s] == barre_fret and fingers[s] != 1:
                    errs.append(f"{ctx}: barre string {s} at fret {barre_fret} missing finger 1")
    if bass_pc >= 0:
        if is_reentrant:
            if (bass_pc % 12) not in sounding:
                errs.append(f"{ctx}: reentrant slash chord missing bass pc {bass_pc}")
        elif lowest_pc != (bass_pc % 12):
            errs.append(f"{ctx}: slash chord lowest bass pc={lowest_pc} != expected {bass_pc % 12}")
    if style == 0 and (base_fret != 1 or (has_fretted and max_rel > 4)):
        errs.append(f"{ctx}: open style violates base_fret={base_fret} max_rel={max_rel}")
    return errs


def beats_per_bar_for_pattern(pat: dict) -> int:
    if pat["compound_6_8"] and pat["bpm_ref"] == 1:
        return 4 if pat["time_sig_num"] == 12 else 2
    return int(pat["time_sig_num"])


def parse_roman(roman: str, minor_tonic: bool) -> tuple[int, int]:
    import re
    m = re.match(r"^(b|#)?(III|II|IV|I|VII|VI|V|iii|ii|iv|i|vii|vi|v)(maj7|add9|m7|7)?$", roman)
    if not m:
        raise ValueError(f"Unparseable Roman numeral: {roman!r}")
    acc, deg, ext = m.groups()
    table = DEGREE_MINOR if (minor_tonic and acc is None) else DEGREE_MAJOR
    semi = (table[deg.upper()] + (-1 if acc == "b" else (1 if acc == "#" else 0))) % 12
    is_minor_case = deg.islower()
    q_map = {
        (False, None): 0,
        (True, None): 1,
        (False, "7"): 2,
        (False, "maj7"): 3,
        (True, "7"): 4,
        (False, "add9"): 6,
    }
    if (is_minor_case, ext) not in q_map:
        raise ValueError(f"Unsupported Roman numeral quality: {roman!r}")
    return semi, q_map[(is_minor_case, ext)]


def load_ssot(cli_path: Path | None) -> dict:
    if cli_path is not None:
        cmd = [str(cli_path), "dump-theory-ssot"]
    else:
        cmd = ["cargo", "run", "--quiet", "--manifest-path", str(REPO_ROOT / "core/Cargo.toml"), "-p", "tonus-cli", "--", "dump-theory-ssot"]
    proc = subprocess.run(cmd, cwd=REPO_ROOT, capture_output=True, text=True, check=True, timeout=180)
    return json.loads(proc.stdout)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cli", type=Path, help="Optional prebuilt tonus-cli path")
    args = ap.parse_args()

    ssot = load_ssot(args.cli)
    errors: list[str] = []

    inst_by_id = {i["id"]: i for i in ssot["instruments"]}

    # 1. Zero silent drops across ALL curated & in-range movable expansions
    drops = [e for e in ssot["table_audit"] if not e["valid"]]
    if drops:
        for d in drops[:10]:
            errors.append(f"SILENT_DROP {d['kind']} {d['instrument']} r={d['root_pc']} q={d['quality']} frets={d['frets']} fingers={d['fingers']}")
        if len(drops) > 10:
            errors.append(f"SILENT_DROP total={len(drops)}")

    # 2. Full chord library soundness, finger validity, barre validity, completeness
    coverage: dict[tuple[str, int, int], int] = {}
    for v in ssot["chord_library"]:
        inst = inst_by_id[v["instrument"]]
        ctx = f"lib:{v['instrument']}:r{v['root_pc']}:q{v['quality']}:b{v['bass_pc']}:f{v['frets']}"
        errors.extend(check_voicing(
            ctx=ctx,
            open_midis=inst["open_midis"],
            frets=v["frets"],
            fingers=v["fingers"],
            root_pc=v["root_pc"],
            quality=v["quality"],
            bass_pc=v["bass_pc"],
            capo_fret=0,
            base_fret=v["base_fret"],
            barre_fret=v["barre_fret"],
            barre_from=v["barre_from"],
            barre_to=v["barre_to"],
            max_diagram_fret=inst["max_diagram_fret"],
            is_reentrant=inst["is_reentrant"],
            is_guitar=(inst["id"] == "guitar-standard"),
            is_library=True,
            style=v["style"],
            max_stretch=(3 if v["style"] == 2 else 4),
        ))
        if v["bass_pc"] < 0:
            key = (v["instrument"], v["root_pc"], v["quality"])
            coverage[key] = coverage.get(key, 0) + 1

    for inst_id in inst_by_id:
        for r in range(12):
            for q in range(13):
                cnt = coverage.get((inst_id, r, q), 0)
                if cnt < 2:
                    errors.append(f"COVERAGE {inst_id} r={r} q={q}: only {cnt} voicings (need >= 2)")

    # 3. Capo & solver soundness
    for sv in ssot["solver_samples"]:
        inst = inst_by_id[sv["instrument"]]
        ctx = f"solver:{sv['instrument']}:r{sv['root_pc']}:q{sv['quality']}:capo{sv['capo_fret']}:f{sv['frets']}"
        errors.extend(check_voicing(
            ctx=ctx,
            open_midis=inst["open_midis"],
            frets=sv["frets"],
            fingers=sv["fingers"],
            root_pc=sv["root_pc"],
            quality=sv["quality"],
            bass_pc=-1,
            capo_fret=sv["capo_fret"],
            base_fret=sv["base_fret"],
            barre_fret=sv["barre_fret"],
            barre_from=sv["barre_from"],
            barre_to=sv["barre_to"],
            max_diagram_fret=None,
            is_reentrant=inst["is_reentrant"],
            is_guitar=(inst["id"] == "guitar-standard"),
            is_library=False,
            style=None,
            max_stretch=4,
        ))

    # 4. Rhythm patterns: subdivision sums, zero dead swing_bps, zero dangling tie(), C-ABI limits
    pat_by_id: dict[str, dict] = {}
    for p in ssot["patterns"]:
        pid = p["id"]
        if pid in pat_by_id:
            errors.append(f"RHYTHM duplicate id {pid}")
        pat_by_id[pid] = p
        if len(pid.encode("utf-8")) > 31:
            errors.append(f"RHYTHM id too long for C-ABI: {pid}")
        if len(p["title"].encode("utf-8")) > 39:
            errors.append(f"RHYTHM title too long for C-ABI: {p['title']}")
        steps = p["steps"]
        if len(steps) != p["step_count"]:
            errors.append(f"RHYTHM {pid}: step_count {p['step_count']} != len(steps) {len(steps)}")
        if p["compound_6_8"] and p["bpm_ref"] == 1:
            expected_steps = 12 if p["time_sig_num"] == 12 else 6
        else:
            expected_steps = p["time_sig_num"] * p["subdivision"]
        if len(steps) != expected_steps:
            errors.append(f"RHYTHM {pid}: len(steps)={len(steps)} != expected {expected_steps}")
        if p["swing_bps"] > 5000:
            if p["compound_6_8"] or p["subdivision"] not in (2, 4):
                errors.append(f"RHYTHM {pid}: dead swing_bps={p['swing_bps']} (compound={p['compound_6_8']} sub={p['subdivision']})")
        if not any(st["action"] not in (0, 1) for st in steps):
            errors.append(f"RHYTHM {pid}: contains no playable hits")
        for si, st in enumerate(steps):
            if st["action"] == 1:  # Tie
                if si == 0:
                    errors.append(f"RHYTHM {pid}: dangling tie at step 0")
                else:
                    prev_act = steps[si - 1]["action"]
                    if prev_act in (0, 4):  # Rest or Chuck
                        errors.append(f"RHYTHM {pid}: dangling tie at step {si} after action={prev_act}")

    # 5. Progressions: Roman numerals, bar-count honesty, slot count <= 8, valid pattern refs
    bundle = ssot["bundle"]
    for prog in bundle["progressions"]:
        pid = prog["id"]
        spid = prog["suggested_pattern_id"]
        if spid not in pat_by_id:
            errors.append(f"PROG {pid}: unknown suggested_pattern_id {spid}")
            continue
        pat = pat_by_id[spid]
        bpb = beats_per_bar_for_pattern(pat)
        chords = prog["chords"]
        if not (1 <= len(chords) <= 8):
            errors.append(f"PROG {pid}: chord slot count {len(chords)} not in 1..8")
        total_beats = sum(int(c["beats"]) for c in chords)
        if total_beats % bpb != 0:
            errors.append(f"PROG {pid}: total_beats={total_beats} not integer multiple of bpb={bpb} ({spid})")
        bars = total_beats // bpb
        if "12-Bar" in prog["name"] and bars != 12:
            errors.append(f"PROG {pid} ({prog['name']}): expected 12 bars, got {bars} (beats={total_beats}, bpb={bpb})")
        if "8bar" in pid and bars != 8:
            errors.append(f"PROG {pid}: expected 8 bars, got {bars}")
        minor_tonic = any(c["semi_offset"] == 0 and c["roman"].startswith("i") for c in chords) or chords[0]["roman"].startswith("i")
        for ci, c in enumerate(chords):
            try:
                exp_semi, exp_q = parse_roman(c["roman"], minor_tonic)
                if c["semi_offset"] != exp_semi or c["quality"] != exp_q:
                    errors.append(f"PROG {pid}[{ci}] roman={c['roman']}: got (semi={c['semi_offset']}, q={c['quality']}), expected ({exp_semi}, {exp_q})")
            except ValueError as ex:
                errors.append(f"PROG {pid}[{ci}]: {ex}")

    for pr in bundle["practice_presets"]:
        for st in pr["steps"]:
            if st["pattern_id"] not in pat_by_id:
                errors.append(f"PRESET {pr['id']}/{st['id']}: unknown pattern_id {st['pattern_id']}")
            if "6/8" in st["title"] and not pat_by_id.get(st["pattern_id"], {}).get("compound_6_8", False):
                errors.append(f"PRESET {pr['id']}/{st['id']}: title claims 6/8 but pattern {st['pattern_id']} is not compound")

    # 6. Legacy seed JSON drift check against Rust SSOT
    guitar_voicings: dict[tuple[int, int], list[dict]] = {}
    for v in ssot["chord_library"]:
        if v["instrument"] == "guitar-standard" and v["bass_pc"] < 0:
            key = (v["root_pc"], v["quality"])
            guitar_voicings.setdefault(key, []).append(v)

    chords_seed = json.loads((REPO_ROOT / "contracts/chords_seed.json").read_text(encoding="utf-8"))
    for ch in chords_seed["chords"]:
        qcode = QUALITY_NAME_TO_CODE[ch["quality"]]
        candidates = guitar_voicings.get((ch["root_pc"], qcode), [])
        if not candidates:
            errors.append(f"SEED_CHORD {ch['id']}: missing voicings in Rust SSOT")
            continue
        sb = ch.get("barre")
        matched = False
        for sv in candidates:
            exp_b = (
                {"fret": sv["barre_fret"], "from_string": sv["barre_from"], "to_string": sv["barre_to"]}
                if sv["barre_fret"] > 0
                else None
            )
            if (
                ch["frets"] == sv["frets"]
                and ch["fingers"] == sv["fingers"]
                and ch["base_fret"] == sv["base_fret"]
                and sb == exp_b
            ):
                matched = True
                break
        if not matched:
            errors.append(
                f"SEED_CHORD {ch['id']}: voicing drift frets={ch['frets']} fingers={ch['fingers']} base={ch['base_fret']} barre={sb}"
            )
        exp_pcs = {(ch["root_pc"] + iv) % 12 for iv in QUALITY_ALLOWED[qcode]}
        exp_req = {(ch["root_pc"] + iv) % 12 for iv in QUALITY_REQUIRED_BASE[qcode]}
        if set(ch["pitch_classes"]) != exp_pcs:
            errors.append(f"SEED_CHORD {ch['id']}: pitch_classes drift")
        if set(ch["required_pitch_classes"]) != exp_req:
            errors.append(f"SEED_CHORD {ch['id']}: required_pitch_classes drift")

    rhythms_seed = json.loads((REPO_ROOT / "contracts/rhythms_seed.json").read_text(encoding="utf-8"))
    act_to_seed = {0: "-", 1: "~", 2: "D", 3: "U", 4: "X"}
    for rp in rhythms_seed["patterns"]:
        sid = RHYTHM_SEED_TO_SSOT.get(rp["id"])
        if not sid or sid not in pat_by_id:
            errors.append(f"SEED_RHYTHM {rp['id']}: missing SSOT mapping")
            continue
        sp = pat_by_id[sid]
        for f_seed, f_ssot in (("bpm", "default_bpm"), ("time_sig_num", "time_sig_num"), ("time_sig_den", "time_sig_den"), ("compound_6_8", "compound_6_8"), ("swing_bps", "swing_bps")):
            if rp[f_seed] != sp[f_ssot]:
                errors.append(f"SEED_RHYTHM {rp['id']}.{f_seed}: drift seed={rp[f_seed]} ssot={sp[f_ssot]}")
        if len(rp["steps"]) != len(sp["steps"]):
            errors.append(f"SEED_RHYTHM {rp['id']}: step count drift seed={len(rp['steps'])} ssot={len(sp['steps'])}")
            continue
        for si, (rs, ss) in enumerate(zip(rp["steps"], sp["steps"])):
            sa = ss["action"]
            if sa in act_to_seed:
                if rs["type"] != act_to_seed[sa]:
                    errors.append(f"SEED_RHYTHM {rp['id']}[{si}]: type drift seed={rs['type']} ssot={act_to_seed[sa]}")
            elif sa == 5:
                if rs["type"] not in ("P", "i", "m", "a", "p"):
                    errors.append(f"SEED_RHYTHM {rp['id']}[{si}]: expected pluck finger, got {rs['type']}")
            seed_acc = bool(rs.get("accent", False))
            ssot_acc = ss["accent"] in (2, 3)
            if seed_acc != ssot_acc:
                errors.append(f"SEED_RHYTHM {rp['id']}[{si}]: accent drift seed={seed_acc} ssot={ss['accent']}")

    if errors:
        print(f"FAIL: theory_ssot_oracle found {len(errors)} error(s):", file=sys.stderr)
        for e in errors[:40]:
            print(f"  - {e}", file=sys.stderr)
        return 1

    print(
        json.dumps(
            {
                "ok": True,
                "target": "theory_ssot_oracle",
                "table_audit_checked": len(ssot["table_audit"]),
                "chord_library_checked": len(ssot["chord_library"]),
                "solver_samples_checked": len(ssot["solver_samples"]),
                "patterns_checked": len(ssot["patterns"]),
                "progressions_checked": len(bundle["progressions"]),
                "presets_checked": len(bundle["practice_presets"]),
                "seed_chords_checked": len(chords_seed["chords"]),
                "seed_patterns_checked": len(rhythms_seed["patterns"]),
            },
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
