# `tuner_state` Escalation Matrix & Invariants

| Invariant | Function | Condition | Outcome |
| --- | --- | --- | --- |
| `INV_DT_INVARIANCE` | `dt_onset_step`, `attack_skip_update` | Any hop interval | Physical `us` elapsed accumulation |
| `INV_ONSET_STABILITY` | `onset_is_locked` | `onset_accum < onset_hold` or attack skip active | Locked = `false` |
| `INV_OCTAVE_SUBHARM_GUARD` | `sub_octave_resolve` | `f/2 >= min_freq` + odd ratio + SNR | Snaps to `f/2` |
| `INV_AUTO_VS_MANUAL_LOCK` | `auto_match_allowed` | `auto_mode == 0` or out-of-band | Blocks switch |
| `INV_HYSTERESIS_NO_CHATTER` | `direction_hysteresis`, `display_deadband` | Already `PERFECT` | Schmitt exit `tol + exit_hyst` |
| `INV_CHIME_ONESHOT_AND_BLANK` | `chime_should_fire`, `chime_blank_update` | One-shot + speaker route | Arms `chime_blank_us` |
| `INV_DECAY_TAIL_FREEZE` | `decay_state` | Tail < ratio while above noise gate | Holds `DECAY_HOLD_FREEZE(2)` |

Oracle pre-freeze: **48/48 PASSED**. Vectors: **690**.
