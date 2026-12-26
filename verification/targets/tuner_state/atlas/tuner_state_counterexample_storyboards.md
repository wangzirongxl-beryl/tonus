# `tuner_state` Counterexample Storyboards

## 1. Frame-Counted Onset Replaces Physical dt Accumulation (`INV_DT_INVARIANCE`)
- **Function:** `dt_onset_step`
- **Setup:** Onset accumulator advances under differing hop intervals (10ms vs 42ms).
- **Fault:** Replaces physical dt_us addition with constant +1 hop increment.
- **Risk:** Lock latency shifts 4x when audio sample rate or buffer hop changes.
- **AnTT Verdict:** `CAUGHT` (`error: `dt_onset_step` has goals that its tactic doesn't prove`)

## 2. Unstable Transient Locks Without Meeting Onset Hold (`INV_ONSET_STABILITY`)
- **Function:** `onset_is_locked`
- **Setup:** Single frame arrives with attack_skip_rem_us=0 and onset_accum_us < onset_hold_us.
- **Fault:** Drops onset_hold_us <= onset_accum_us guard.
- **Risk:** Gliding vowels and stray pluck artifacts flicker onto the display.
- **AnTT Verdict:** `CAUGHT` (`error: `onset_is_locked` has goals that its tactic doesn't prove`)

## 3. Sub-Octave Guard Disabled Causes E2 2nd Harmonic Mislabel (`INV_OCTAVE_SUBHARM_GUARD`)
- **Function:** `sub_octave_resolve`
- **Setup:** E2 weak fundamental locks at 164.814 Hz with valid odd ratio and SNR.
- **Fault:** Forces SNR check false, returning 164.814 Hz (E3) instead of 82.407 Hz (E2).
- **Risk:** Wound low strings mislabel an octave high (e.g., E2 appears as D3).
- **AnTT Verdict:** `CAUGHT` (`error: `sub_octave_resolve` has goals that its tactic doesn't prove`)

## 4. Manual Peg Lock Leaks Into String Switching (`INV_AUTO_VS_MANUAL_LOCK`)
- **Function:** `auto_match_allowed`
- **Setup:** User selects MANUAL mode (auto_mode=0) while playing an adjacent string (same_string=0).
- **Fault:** Returns true instead of false when auto_mode == 0.
- **Risk:** Tuner jumps away from the user's manually locked tuning peg.
- **AnTT Verdict:** `CAUGHT` (`error: `auto_match_allowed` has goals that its tactic doesn't prove`)

## 5. Missing Exit Hysteresis Causes PERFECT <-> LOW Chatter (`INV_HYSTERESIS_NO_CHATTER`)
- **Function:** `direction_hysteresis`
- **Setup:** Already in PERFECT(3) at 4.5 cents with tol=4.0c and exit_hyst=1.5c.
- **Fault:** Drops exit_hyst_cc from Schmitt trigger threshold.
- **Risk:** Green/amber in-tune indicator strobes noisily right at ±tolerance.
- **AnTT Verdict:** `CAUGHT` (`error: `direction_hysteresis` has goals that its tactic doesn't prove`)

## 6. Speaker Chime Drops Mic Blanking Window (`INV_CHIME_ONESHOT_AND_BLANK`)
- **Function:** `chime_blank_update`
- **Setup:** Chime fires over device speaker (fired=1, route_is_speaker=1).
- **Fault:** Sets mic blanking duration to 0 instead of chime_blank_us.
- **Risk:** Microphone hears its own chime and falsely self-locks.
- **AnTT Verdict:** `CAUGHT` (`error: `chime_blank_update` has goals that its tactic doesn't prove`)

## 7. In-Tune Chime Refires Continuously While String Sustains (`INV_CHIME_ONESHOT_AND_BLANK`)
- **Function:** `chime_should_fire`
- **Setup:** String remains PERFECT after already_chimed=1 and cooldown expired.
- **Fault:** Drops already_chimed == 0 guard.
- **Risk:** Bell chimes repeatedly on a single tuned pluck.
- **AnTT Verdict:** `CAUGHT` (`error: `chime_should_fire` has goals that its tactic doesn't prove`)

## 8. Decay Tail Tracks Room Noise Instead of Freezing Pitch (`INV_DECAY_TAIL_FREEZE`)
- **Function:** `decay_state`
- **Setup:** Locked string falls below decay tail ratio while still above noise gate.
- **Fault:** Returns TRACK_LIVE(1) instead of DECAY_HOLD_FREEZE(2).
- **Risk:** Needle drifts erratically into room noise at the end of every pluck.
- **AnTT Verdict:** `CAUGHT` (`error: `decay_state` has goals that its tactic doesn't prove`)
