# `metronome_clock` Escalation Matrix & Invariants

| Invariant | Function | Guarantee |
| --- | --- | --- |
| `INV_ZERO_SECULAR_DRIFT` | `bresenham_next_rem`, `bresenham_next_carry`, `bresenham_step_period` | 0-sample cumulative error over 10,000+ beats |
| `INV_SWING_SUM_PRESERVATION` | `swing_even_frames`, `swing_odd_frames` | `even + odd == beat_frames` identically |
| `INV_COMPOUND_6_8_GROUPING` | `compound_6_8_accent`, `compound_6_8_beats_per_bar` | `[3,3]` macro accent & dotted-quarter/eighth ref |
| `INV_TRAINER_RAMP_BOUNDED` | `trainer_next_bpm` | Bar-boundary ramp, never overshoots target |
| `INV_LIVE_BPM_PHASE_CONTINUITY` | `rescale_phase_rem` | Proportional rescale strictly `< new_den` |
| `INV_STOP_RESET_CLEAN` | `transport_next_running`, `reset_counter_value` | Immediate halt on STOP, idempotent zero on RESET |

Oracle pre-freeze: **47/47 PASSED**. Vectors: **362**.
