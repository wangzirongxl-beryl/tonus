# `music_theory` Counterexample Storyboards

## 1. A4 Calibration Below 415 Hz Unclamped (`INV_TEMPERAMENT_MONOTONICITY`)
- **Function:** `clamp_a4_mhz`
- **Setup:** User supplies A4 = 400000 mHz.
- **Fault:** Returns raw a4_mhz instead of clamping to 415000.
- **Risk:** Allows invalid concert pitch calibration outside [415, 466] Hz.
- **AnTT Verdict:** `CAUGHT` (`error: `clamp_a4_mhz` has goals that its tactic doesn't prove`)

## 2. Eb Standard Emits Sharp Names (C# Instead of Db) (`INV_ENHARMONIC_CONSISTENCY`)
- **Function:** `use_flats_for_spelling`
- **Setup:** AUTO accidental mode with Eb Standard (tuning_is_flat=1, key_sig_neg=0).
- **Fault:** Drops tuning_is_flat == 1 check.
- **Risk:** Flat tunings display incorrect sharps (D#/G#/C#).
- **AnTT Verdict:** `CAUGHT` (`error: `use_flats_for_spelling` has goals that its tactic doesn't prove`)

## 3. Chord Voicing Places Finger Behind Capo (`INV_CHORD_VOICING_SOUNDNESS`)
- **Function:** `voicing_fret_in_window`
- **Setup:** Capo at fret 3, candidate voicing uses fret 2 (not muted).
- **Fault:** Returns true for fret < capo_fret.
- **Risk:** Produces physically unplayable chords behind the capo.
- **AnTT Verdict:** `CAUGHT` (`error: `voicing_fret_in_window` has goals that its tactic doesn't prove`)

## 4. Chord Solver Allows Impossible Finger Span (`INV_CHORD_VOICING_SOUNDNESS`)
- **Function:** `voicing_stretch_ok`
- **Setup:** Frets 1..6 with max_stretch=4.
- **Fault:** Skips span <= max_stretch check.
- **Risk:** Suggests physically unplayable chord diagrams.
- **AnTT Verdict:** `CAUGHT` (`error: `voicing_stretch_ok` has goals that its tactic doesn't prove`)

## 5. Barre Spans Over Lower-Fretted String (`INV_CHORD_VOICING_SOUNDNESS`)
- **Function:** `barre_string_ok`
- **Setup:** Barre on fret 2 crosses a string fretted at fret 1.
- **Fault:** Drops barre_fret <= string_fret guard.
- **Risk:** Draws impossible barre lines crossing lower fretted notes.
- **AnTT Verdict:** `CAUGHT` (`error: `barre_string_ok` has goals that its tactic doesn't prove`)

## 6. Future schema_version=2 Silently Accepted/Downgraded (`INV_STORE_MIGRATION_LOSSLESS_AND_SAFE`)
- **Function:** `store_migrate_status`
- **Setup:** Valid JSON with schema_version=2 loaded by v1 app.
- **Fault:** Returns OK_ALREADY_V1_IDEMPOTENT(1) instead of ERR_SCHEMA_UNSUPPORTED(3).
- **Risk:** Silently corrupts or wipes user data created by newer app versions.
- **AnTT Verdict:** `CAUGHT` (`error: `store_migrate_status` has goals that its tactic doesn't prove`)

## 7. Out-of-Range BPM Passes Migration Unclamped (`INV_STORE_MIGRATION_LOSSLESS_AND_SAFE`)
- **Function:** `clamp_bpm_milli`
- **Setup:** Legacy v0 JSON contains BPM 400000 mBPM.
- **Fault:** Drops upper clamp at 300000.
- **Risk:** Migrated state violates schema_v1.json maximum BPM bound.
- **AnTT Verdict:** `CAUGHT` (`error: `clamp_bpm_milli` has goals that its tactic doesn't prove`)
