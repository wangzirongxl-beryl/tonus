#!/usr/bin/env python3
"""Independent SSOT verifier for Tonus's 109-preset tuning catalog (`contracts/tunings_seed.json`).

Checks:
- schema_version == 1 and catalog_version == 2
- 10 families with unique IDs and sequential sort_order 0..9
- 12 instruments referencing valid families and dsp_profiles
- Exactly 109 presets with globally unique IDs and expected family counts
- All 13 legacy v1.0.0 preset IDs preserved verbatim
- Zero duplicate pitch sets within any (instrument, variant)
- Valid scientific pitch mapping (midi <-> label + octave, Hz in 27..665 Hz, MIDI in 21..76)
- Unique string IDs within every preset (mandatory for unison/paired presets)
- Paired course invariants (course_id 1..6, octave delta == 12, unison delta == 0)
- Headstock types, accidental contexts, categories, and dsp_profiles match schema_v1.json
- Optional `--check-i18n` checks all family, instrument, and preset name_keys across 22 locales
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys

REPO_ROOT = Path(__file__).resolve().parents[3]

LEGACY_IDS = (
    "guitar-standard",
    "guitar-drop-d",
    "guitar-half-step-down",
    "guitar-open-g",
    "guitar-dadgad",
    "guitar-7-standard",
    "guitar-8-standard",
    "bass-standard",
    "bass-5-standard",
    "bass-6-standard",
    "ukulele-standard",
    "ukulele-low-g",
    "chromatic",
)

EXPECTED_FAMILY_COUNTS = {
    "guitar": 48,
    "bass": 14,
    "ukulele": 8,
    "violin-family": 15,
    "banjo": 9,
    "mandolin": 5,
    "cavaquinho": 3,
    "balalaika": 6,
    "chromatic": 1,
}

VALID_DSP_PROFILES = {"guitar", "bass", "ukulele", "chromatic"}
VALID_CATEGORIES = {"standard", "power", "open", "extras"}
VALID_ACCIDENTALS = {"auto", "sharps", "flats"}
VALID_SIDES = {"left", "right"}
VALID_COURSE_ROLES = {"primary", "octave", "unison"}

NOTE_PC = {
    "C": 0, "B#": 0,
    "C#": 1, "Db": 1,
    "D": 2,
    "D#": 3, "Eb": 3,
    "E": 4, "Fb": 4,
    "F": 5, "E#": 5,
    "F#": 6, "Gb": 6,
    "G": 7,
    "G#": 8, "Ab": 8,
    "A": 9,
    "A#": 10, "Bb": 10,
    "B": 11, "Cb": 11,
}


def midi_to_hz(midi: int) -> float:
    return 440.0 * (2.0 ** ((midi - 69) / 12.0))


def lookup_dotted(doc: dict, dotted_key: str):
    cur = doc
    for part in dotted_key.split("."):
        if not isinstance(cur, dict) or part not in cur:
            return None
        cur = cur[part]
    return cur


def verify_catalog(*, check_i18n: bool = False) -> tuple[list[str], dict]:
    errors: list[str] = []
    seed_path = REPO_ROOT / "contracts/tunings_seed.json"
    schema_path = REPO_ROOT / "contracts/schema_v1.json"

    seed = json.loads(seed_path.read_text(encoding="utf-8"))
    schema = json.loads(schema_path.read_text(encoding="utf-8"))

    if seed.get("schema_version") != 1:
        errors.append(f"schema_version must be 1, got {seed.get('schema_version')!r}")
    if seed.get("catalog_version") != 2:
        errors.append(f"catalog_version must be 2, got {seed.get('catalog_version')!r}")

    ct_props = schema["properties"]["custom_tunings"]["items"]["properties"]
    schema_instruments = set(ct_props["instrument"]["enum"])
    schema_headstocks = set(ct_props["headstock_type"]["enum"])
    schema_dsp = set(ct_props["dsp_profile"]["enum"])
    if schema_dsp != VALID_DSP_PROFILES:
        errors.append(f"schema dsp_profile enum mismatch: {sorted(schema_dsp)}")
    if schema["properties"]["schema_version"].get("const") != 1:
        errors.append("schema_v1.json schema_version const must remain 1")

    # Families
    families = seed.get("families", [])
    if len(families) != 10:
        errors.append(f"expected 10 families, got {len(families)}")
    family_ids: set[str] = set()
    sort_orders: list[int] = []
    for fam in families:
        fid = fam.get("id")
        if not fid or fid in family_ids:
            errors.append(f"duplicate/empty family id: {fid!r}")
        family_ids.add(fid)
        sort_orders.append(fam.get("sort_order"))
        if not fam.get("name_key"):
            errors.append(f"family {fid} missing name_key")
        if not fam.get("icon"):
            errors.append(f"family {fid} missing icon")
    if sort_orders != list(range(10)):
        errors.append(f"family sort_order must be 0..9, got {sort_orders}")

    # Instruments
    instruments = seed.get("instruments", [])
    if len(instruments) != 12:
        errors.append(f"expected 12 instruments, got {len(instruments)}")
    inst_map: dict[str, dict] = {}
    for inst in instruments:
        iid = inst.get("id")
        if not iid or iid in inst_map:
            errors.append(f"duplicate/empty instrument id: {iid!r}")
            continue
        inst_map[iid] = inst
        if iid not in schema_instruments:
            errors.append(f"instrument {iid} missing from schema_v1.json enum")
        if inst.get("family") not in family_ids:
            errors.append(f"instrument {iid} references unknown family {inst.get('family')!r}")
        if inst.get("dsp_profile") not in VALID_DSP_PROFILES:
            errors.append(f"instrument {iid} invalid dsp_profile {inst.get('dsp_profile')!r}")
        if not inst.get("key"):
            errors.append(f"instrument {iid} missing key")
    if set(inst_map.keys()) != schema_instruments:
        errors.append(
            f"instrument set drift seed={sorted(inst_map.keys())} schema={sorted(schema_instruments)}"
        )

    # Presets
    presets = seed.get("presets", [])
    if len(presets) != 109:
        errors.append(f"expected 109 presets, got {len(presets)}")

    seen_ids: set[str] = set()
    pitch_sets: dict[tuple[str, str], dict[tuple[int, ...], str]] = {}
    family_counts: dict[str, int] = {}
    paired_preset_count = 0
    min_midi_seen = 999
    max_midi_seen = -1

    for p in presets:
        pid = p.get("id", "")
        if not pid or len(pid) > 64:
            errors.append(f"invalid preset id length: {pid!r}")
            continue
        if pid in seen_ids:
            errors.append(f"duplicate preset id: {pid}")
        seen_ids.add(pid)

        inst_id = p.get("instrument")
        fam_id = p.get("family")
        variant = p.get("variant")
        category = p.get("category")
        dsp_prof = p.get("dsp_profile")
        acc_ctx = p.get("accidental_context")
        headstock = p.get("headstock_type")
        paired = bool(p.get("paired_courses", False))
        if paired:
            paired_preset_count += 1

        if inst_id not in inst_map:
            errors.append(f"{pid}: unknown instrument {inst_id!r}")
        elif inst_map[inst_id]["family"] != fam_id:
            errors.append(f"{pid}: family {fam_id!r} != instrument.family {inst_map[inst_id]['family']!r}")
        family_counts[fam_id] = family_counts.get(fam_id, 0) + 1

        if not variant:
            errors.append(f"{pid}: missing variant")
        if category not in VALID_CATEGORIES:
            errors.append(f"{pid}: invalid category {category!r}")
        if dsp_prof not in VALID_DSP_PROFILES:
            errors.append(f"{pid}: invalid dsp_profile {dsp_prof!r}")
        if acc_ctx not in VALID_ACCIDENTALS:
            errors.append(f"{pid}: invalid accidental_context {acc_ctx!r}")
        if headstock not in schema_headstocks:
            errors.append(f"{pid}: unsupported headstock_type {headstock!r}")
        if p.get("name_key") != f"tuningPresets.{pid}":
            errors.append(f"{pid}: expected name_key 'tuningPresets.{pid}', got {p.get('name_key')!r}")
        name = p.get("name")
        if not isinstance(name, dict):
            errors.append(f"{pid}: name must be object")
        else:
            for lang in ("en", "zh", "ja", "es"):
                if not str(name.get(lang, "")).strip():
                    errors.append(f"{pid}: missing name.{lang}")
        if not str(p.get("short_name", "")).strip():
            errors.append(f"{pid}: missing short_name")

        strings = p.get("strings", [])
        if p.get("string_count") != len(strings):
            errors.append(f"{pid}: string_count {p.get('string_count')} != len(strings) {len(strings)}")
        if inst_id == "chromatic":
            if len(strings) != 0 or headstock != "none":
                errors.append(f"{pid}: chromatic must have 0 strings and headstock 'none'")
        else:
            if not (1 <= len(strings) <= 12):
                errors.append(f"{pid}: string count {len(strings)} out of 1..12")
            if headstock == "none":
                errors.append(f"{pid}: stringed preset cannot use headstock 'none'")

        sids: set[str] = set()
        midis: list[int] = []
        courses: dict[int, list[dict]] = {}
        for idx, s in enumerate(strings):
            sid = s.get("id", "")
            if not sid or sid in sids:
                errors.append(f"{pid}[{idx}]: empty or duplicate string id {sid!r}")
            sids.add(sid)

            lbl = s.get("label", "")
            octv = s.get("octave")
            midi = s.get("midi")
            if lbl not in NOTE_PC:
                errors.append(f"{pid}.{sid}: invalid note label {lbl!r}")
            if not isinstance(octv, int) or not (0 <= octv <= 8):
                errors.append(f"{pid}.{sid}: invalid octave {octv!r}")
            if not isinstance(midi, int) or not (21 <= midi <= 76):
                errors.append(f"{pid}.{sid}: built-in midi {midi!r} outside 21..76")
            else:
                min_midi_seen = min(min_midi_seen, midi)
                max_midi_seen = max(max_midi_seen, midi)
                hz = midi_to_hz(midi)
                if not (27.0 <= hz <= 665.0):
                    errors.append(f"{pid}.{sid}: hz {hz:.2f} outside 27..665")
                if lbl in NOTE_PC and isinstance(octv, int):
                    expected_midi = (octv + 1) * 12 + NOTE_PC[lbl]
                    if midi != expected_midi:
                        errors.append(
                            f"{pid}.{sid}: midi {midi} != expected {expected_midi} for {lbl}{octv}"
                        )
                midis.append(midi)

            if s.get("side") not in VALID_SIDES:
                errors.append(f"{pid}.{sid}: invalid side {s.get('side')!r}")
            pos = s.get("position")
            if not isinstance(pos, int) or not (0 <= pos <= 11):
                errors.append(f"{pid}.{sid}: invalid position {pos!r}")
            gauge = s.get("gauge")
            if not isinstance(gauge, int) or not (1 <= gauge <= 8):
                errors.append(f"{pid}.{sid}: invalid gauge {gauge!r}")
            snum = s.get("string_number")
            if not isinstance(snum, int) or not (1 <= snum <= 12):
                errors.append(f"{pid}.{sid}: invalid string_number {snum!r}")

            if paired:
                cid = s.get("course_id")
                role = s.get("course_role")
                if not isinstance(cid, int) or not (1 <= cid <= 6):
                    errors.append(f"{pid}.{sid}: paired preset requires course_id 1..6, got {cid!r}")
                elif role not in VALID_COURSE_ROLES:
                    errors.append(f"{pid}.{sid}: invalid course_role {role!r}")
                else:
                    courses.setdefault(cid, []).append(s)

        if paired:
            if not courses:
                errors.append(f"{pid}: paired_courses=true but no courses found")
            for cid, members in courses.items():
                if len(members) == 2:
                    roles = {m["course_role"] for m in members}
                    m0, m1 = members[0]["midi"], members[1]["midi"]
                    if roles == {"unison"}:
                        if m0 != m1:
                            errors.append(f"{pid} course {cid}: unison pair midi mismatch {m0} != {m1}")
                    elif roles == {"octave", "primary"}:
                        hi = next(m["midi"] for m in members if m["course_role"] == "octave")
                        lo = next(m["midi"] for m in members if m["course_role"] == "primary")
                        if hi - lo != 12:
                            errors.append(f"{pid} course {cid}: octave pair delta {hi - lo} != 12")
                    else:
                        errors.append(f"{pid} course {cid}: invalid pair roles {sorted(roles)}")
                elif len(members) == 1:
                    if members[0]["course_role"] != "primary":
                        errors.append(f"{pid} course {cid}: single-string course must be primary")
                else:
                    errors.append(f"{pid} course {cid}: unexpected member count {len(members)}")

        # Zero duplicate pitch sets within (instrument, variant)
        if inst_id != "chromatic":
            bucket = pitch_sets.setdefault((inst_id, variant), {})
            key = tuple(midis)
            if key in bucket:
                errors.append(
                    f"duplicate pitch set in ({inst_id}, {variant}): {pid} == {bucket[key]} {list(key)}"
                )
            else:
                bucket[key] = pid

    for legacy in LEGACY_IDS:
        if legacy not in seen_ids:
            errors.append(f"missing legacy preset id: {legacy}")

    if family_counts != EXPECTED_FAMILY_COUNTS:
        errors.append(
            f"family counts mismatch got={dict(sorted(family_counts.items()))} "
            f"expected={dict(sorted(EXPECTED_FAMILY_COUNTS.items()))}"
        )

    i18n_checked = 0
    if check_i18n:
        i18n_dir = REPO_ROOT / "contracts/i18n"
        keys = (
            [f["name_key"] for f in families]
            + [i["key"] for i in instruments]
            + [p["name_key"] for p in presets]
        )
        for lp in sorted(i18n_dir.glob("*.json")):
            doc = json.loads(lp.read_text(encoding="utf-8"))
            i18n_checked += 1
            for k in keys:
                val = lookup_dotted(doc, k)
                if not isinstance(val, str) or not val.strip():
                    errors.append(f"i18n {lp.name}: missing/empty key {k}")

    report = {
        "ok": not errors,
        "target": "tuning_catalog_oracle",
        "catalog_version": seed.get("catalog_version"),
        "families_checked": len(families),
        "instruments_checked": len(instruments),
        "presets_checked": len(presets),
        "legacy_ids_preserved": sum(1 for x in LEGACY_IDS if x in seen_ids),
        "paired_presets_checked": paired_preset_count,
        "midi_range": [min_midi_seen, max_midi_seen],
        "hz_range": [round(midi_to_hz(min_midi_seen), 2), round(midi_to_hz(max_midi_seen), 2)]
        if min_midi_seen <= max_midi_seen
        else [],
        "family_counts": dict(sorted(family_counts.items())),
        "i18n_locales_checked": i18n_checked,
    }
    return errors, report


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--check-i18n",
        action="store_true",
        help="Also verify all family, instrument, and preset name_keys across contracts/i18n/*.json",
    )
    args = ap.parse_args()
    errors, report = verify_catalog(check_i18n=args.check_i18n)
    if errors:
        print(f"FAIL: tuning_catalog_oracle found {len(errors)} error(s):", file=sys.stderr)
        for e in errors[:50]:
            print(f"  - {e}", file=sys.stderr)
        return 1
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
