# `music_theory` Escalation Matrix & Invariants

| Invariant | Function | Guarantee |
| --- | --- | --- |
| `INV_TEMPERAMENT_MONOTONICITY` | `et_octave_freq`, `clamp_a4_mhz`, `temperament_strict_order` | A4 in `[415,466]` Hz, strict order, ET octave doubling |
| `INV_ENHARMONIC_CONSISTENCY` | `use_flats_for_spelling`, `spell_pc_index` | Pitch-class mod 12 bijection, explicit & flat-tuning spelling |
| `INV_CHORD_VOICING_SOUNDNESS` | `voicing_fret_in_window`, `voicing_stretch_ok`, `barre_string_ok` | Valid capo, `baseFret`, finger span, contiguous barre |
| `INV_STORE_MIGRATION_LOSSLESS_AND_SAFE` | `store_migrate_status`, `clamp_bpm_milli` | Fail-closed `schema_version > 1`, idempotent v1, BPM clamp |

Oracle pre-freeze: **39/39 PASSED**. Vectors: **162**.
