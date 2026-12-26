# `metronome_clock` Counterexample Storyboards

## 1. Truncating Remainder Causes Secular Tempo Drift (`INV_ZERO_SECULAR_DRIFT`)
- **Function:** `bresenham_step_period`
- **Setup:** Accumulating integer floor(sr*60/bpm) drops fractional samples every beat.
- **Fault:** Drops +1 carry branch in bresenham_step_period.
- **Risk:** Drifts hundreds to thousands of samples across 10,000 beats.
- **AnTT Verdict:** `CAUGHT` (`error: `bresenham_step_period` has goals that its tactic doesn't prove`)

## 2. Unbounded Remainder Overflows Denominator (`INV_ZERO_SECULAR_DRIFT`)
- **Function:** `bresenham_next_rem`
- **Setup:** rem + period_rem >= den.
- **Fault:** Omits subtracting den when carry triggers.
- **Risk:** Accumulator grows monotonically and corrupts beat spacing.
- **AnTT Verdict:** `CAUGHT` (`error: `bresenham_next_rem` has goals that its tactic doesn't prove`)

## 3. Uncoupled Swing Odd Slot Alters Tempo (`INV_SWING_SUM_PRESERVATION`)
- **Function:** `swing_odd_frames`
- **Setup:** Swung eighth pair at 66% swing.
- **Fault:** Replaces exact complement beat_frames - even with beat_frames / 2.
- **Risk:** Swing speeds up or slows down the entire bar.
- **AnTT Verdict:** `CAUGHT` (`error: `swing_odd_frames` has goals that its tactic doesn't prove`)

## 4. Compound 6/8 Loses Secondary Macro-Beat Accent (`INV_COMPOUND_6_8_GROUPING`)
- **Function:** `compound_6_8_accent`
- **Setup:** Compound 6/8 mode at slot 3 (second dotted-quarter pulse).
- **Fault:** Returns weak(0) instead of secondary macro accent(1).
- **Risk:** 6/8 feels like 6 flat beats instead of [3,3].
- **AnTT Verdict:** `CAUGHT` (`error: `compound_6_8_accent` has goals that its tactic doesn't prove`)

## 5. BPM Trainer Overshoots Target Tempo (`INV_TRAINER_RAMP_BOUNDED`)
- **Function:** `trainer_next_bpm`
- **Setup:** cur=139 BPM, target=140 BPM, step=+2 BPM at bar boundary.
- **Fault:** Removes clamp to target_bpm_milli.
- **Risk:** Tempo ramps past target and breaks max BPM invariant.
- **AnTT Verdict:** `CAUGHT` (`error: `trainer_next_bpm` has goals that its tactic doesn't prove`)

## 6. Mid-Beat BPM Change Leaves Unscaled Remainder Out of Bounds (`INV_LIVE_BPM_PHASE_CONTINUITY`)
- **Function:** `rescale_phase_rem`
- **Setup:** old_rem=750, old_den=1000, new_den=500.
- **Fault:** Keeps old_rem >= new_den instead of proportional rescale.
- **Risk:** Fires spurious double-click or breaks phase bound invariant.
- **AnTT Verdict:** `CAUGHT` (`error: `rescale_phase_rem` has goals that its tactic doesn't prove`)

## 7. STOP Fails to Halt Running Metronome (`INV_STOP_RESET_CLEAN`)
- **Function:** `transport_next_running`
- **Setup:** Running=1 receives STOP(1).
- **Fault:** Drops cmd == 1 halt condition.
- **Risk:** Ghost clicks continue emitting after pressing Stop.
- **AnTT Verdict:** `CAUGHT` (`error: `transport_next_running` has goals that its tactic doesn't prove`)
