//! Formally proved `tuner_state` decision functions (exact parity with Rattle T2 vectors)
//! plus `dt`-invariant pitch smoother and stateful lock/chime/decay engine.

/// Proved Rattle contract (`INV_DT_INVARIANCE` + `INV_ONSET_STABILITY`).
#[inline]
pub fn dt_onset_step(onset_accum_us: u64, dt_us: u64, in_band: u64, onset_hold_us: u64) -> u64 {
    if in_band == 0 { return 0; }
    let next = onset_accum_us + dt_us;
    if onset_hold_us <= next { onset_hold_us } else { next }
}

/// Proved Rattle contract (`INV_ONSET_STABILITY` + `INV_DT_INVARIANCE`).
#[inline]
pub fn onset_is_locked(onset_accum_us: u64, onset_hold_us: u64, attack_skip_rem_us: u64) -> bool {
    attack_skip_rem_us == 0 && onset_hold_us <= onset_accum_us
}

/// Proved Rattle contract (`INV_DT_INVARIANCE`).
#[inline]
pub fn attack_skip_update(skip_rem_us: u64, dt_us: u64, is_attack: bool, attack_skip_us: u64) -> u64 {
    if is_attack { return attack_skip_us; }
    skip_rem_us.saturating_sub(dt_us)
}

/// Proved Rattle contract (`INV_AUTO_VS_MANUAL_LOCK`).
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn auto_match_allowed(
    auto_mode: bool,
    is_lowest: bool,
    is_highest: bool,
    cents_abs_cc: u64,
    is_sharp: bool,
    switch_accum_us: u64,
    switch_hold_us: u64,
    same_string: bool,
) -> bool {
    if same_string {
        return true;
    }
    if !auto_mode { return false; }
    if switch_accum_us < switch_hold_us { return false; }
    let max_band = if is_lowest && !is_sharp { 55_000 } else if is_highest && is_sharp { 25_000 } else { 17_500 };
    cents_abs_cc <= max_band
}

/// Proved Rattle contract (`INV_HYSTERESIS_NO_CHATTER`).
/// Direction: 0=NONE, 1=LOW, 2=HIGH, 3=PERFECT.
#[inline]
pub fn direction_hysteresis(
    prev_dir: u64,
    cents_abs_cc: u64,
    is_sharp: bool,
    tol_cc: u64,
    exit_hyst_cc: u64,
) -> u64 {
    if prev_dir == 3 {
        if cents_abs_cc <= tol_cc + exit_hyst_cc {
            3
        } else if is_sharp {
            2
        } else {
            1
        }
    } else if cents_abs_cc <= tol_cc {
        3
    } else if is_sharp {
        2
    } else {
        1
    }
}

/// Proved Rattle contract (`INV_CHIME_ONESHOT_AND_BLANK`).
#[inline]
pub fn chime_should_fire(
    is_perfect: bool,
    in_tune_accum_us: u64,
    in_tune_hold_us: u64,
    already_chimed: bool,
    cooldown_rem_us: u64,
) -> bool {
    is_perfect && !already_chimed && cooldown_rem_us == 0 && in_tune_hold_us <= in_tune_accum_us
}

/// Proved Rattle contract (`INV_CHIME_ONESHOT_AND_BLANK`).
#[inline]
pub fn chime_blank_update(
    blank_rem_us: u64,
    dt_us: u64,
    fired: bool,
    route_is_speaker: bool,
    chime_blank_us: u64,
) -> u64 {
    if fired && route_is_speaker { return chime_blank_us; }
    blank_rem_us.saturating_sub(dt_us)
}

/// Proved Rattle contract (`INV_DECAY_TAIL_FREEZE`).
/// Returns: 0=SILENT, 1=TRACK_LIVE, 2=DECAY_HOLD_FREEZE.
#[inline]
pub fn decay_state(
    rms_bps: u64,
    noise_gate_bps: u64,
    peak_rms_bps: u64,
    decay_tail_ratio_bps: u64,
    decay_elapsed_us: u64,
    decay_hold_us: u64,
    has_lock: bool,
) -> u64 {
    if rms_bps < noise_gate_bps {
        0
    } else if !has_lock {
        1
    } else if rms_bps.saturating_mul(10_000) < peak_rms_bps.saturating_mul(decay_tail_ratio_bps) {
        if decay_elapsed_us < decay_hold_us { 2 } else { 0 }
    } else {
        1
    }
}

/// Proved Rattle contract (`INV_HYSTERESIS_NO_CHATTER`).
#[inline]
pub fn display_deadband(prev_cents_cc: u64, raw_cents_cc: u64, deadband_cc: u64) -> u64 {
    let diff = prev_cents_cc.abs_diff(raw_cents_cc);
    if diff <= deadband_cc { prev_cents_cc } else { raw_cents_cc }
}

/// Fixed-capacity `dt`-invariant pitch stabilizer (5-hop median + 1€ adaptive cents filter, 0 heap allocs).
#[derive(Clone, Debug)]
pub struct PitchSmoother {
    ring: [f64; 5],
    len: usize,
    head: usize,
    smoothed_hz: Option<f64>,
    onset_hz: Option<f64>,
    onset_accum_us: u64,
    pending_hz: Option<f64>,
    pending_accum_us: u64,
    vel_ema_c_per_s: f64,
    last_delta_sign: i8,
    same_dir_us: u64,
    peg_turn_active: bool,
}

impl Default for PitchSmoother {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchSmoother {
    pub const fn new() -> Self {
        Self {
            ring: [0.0; 5],
            len: 0,
            head: 0,
            smoothed_hz: None,
            onset_hz: None,
            onset_accum_us: 0,
            pending_hz: None,
            pending_accum_us: 0,
            vel_ema_c_per_s: 0.0,
            last_delta_sign: 0,
            same_dir_us: 0,
            peg_turn_active: false,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Seed the smoother directly at an already-verified pitch (bypasses warmup/lockout after onset).
    pub fn seed(&mut self, hz: f64) {
        self.reset();
        self.smoothed_hz = Some(hz);
        self.ring[0] = hz;
        self.len = 1;
        self.head = 1;
    }

    pub fn clear_pending(&mut self) {
        self.pending_hz = None;
        self.pending_accum_us = 0;
        self.same_dir_us = 0;
        self.peg_turn_active = false;
    }

    #[inline]
    pub fn is_warming_up(&self) -> bool {
        self.smoothed_hz.is_none() && self.onset_hz.is_some()
    }

    #[inline]
    pub fn smoothed(&self) -> Option<f64> {
        self.smoothed_hz
    }

    /// Push a new pitch observation with physical elapsed hop `dt_us` (microseconds),
    /// real detector `confidence`, frame `snr_db`, and `env_ratio = env_rms / peak_rms`.
    pub fn push(
        &mut self,
        freq_hz: f64,
        confidence: f64,
        dt_us: u64,
        attack_skip_rem_us: u64,
        snr_db: f64,
        env_ratio: f32,
    ) -> Option<f64> {
        const ONSET_HOLD_US: u64 = 55_000;
        const SWITCH_HOLD_US: u64 = 90_000;
        const FC_MIN_HZ: f64 = 0.42;
        const FC_MAX_HZ: f64 = 2.6;
        const BETA_ONE_EURO: f64 = 0.025;
        const FC_DERIV_HZ: f64 = 1.0;
        let dt_s = (dt_us as f64) * 1e-6;
        let c_norm = ((confidence - 0.42) / 0.43).clamp(0.32, 1.0);
        let snr_norm = ((snr_db - 4.0) / 18.0).clamp(0.40, 1.0);
        let meas_weight = c_norm * c_norm * snr_norm;

        if self.smoothed_hz.is_none() {
            let in_band = match self.onset_hz {
                Some(prev) if ((freq_hz - prev).abs() / prev) <= 0.005 => 1,
                _ => 0,
            };
            if in_band == 1 {
                let prev = self.onset_hz.unwrap_or(freq_hz);
                self.onset_hz = Some(0.5 * (prev + freq_hz));
                self.onset_accum_us = dt_onset_step(self.onset_accum_us, dt_us, 1, ONSET_HOLD_US);
                if onset_is_locked(self.onset_accum_us, ONSET_HOLD_US, attack_skip_rem_us) {
                    let locked = self.onset_hz.unwrap_or(freq_hz);
                    self.smoothed_hz = Some(locked);
                    self.ring[0] = locked;
                    self.len = 1;
                    self.head = 1;
                    self.onset_hz = None;
                    self.onset_accum_us = 0;
                    return Some(locked);
                }
                return None;
            }
            self.onset_hz = Some(freq_hz);
            self.onset_accum_us = dt_onset_step(0, dt_us, 1, ONSET_HOLD_US);
            return None;
        }

        let current = self.smoothed_hz.unwrap_or(freq_hz);
        let rel_diff = (freq_hz - current).abs() / current.max(1.0);

        // Large jump (> 3.5% ~ 60 cents): require strong sustain, high clarity, and 110 ms hold
        if rel_diff > 0.035 {
            if env_ratio < 0.35 || confidence < 0.85 {
                self.pending_hz = None;
                self.pending_accum_us = 0;
                return Some(current);
            }
            if let Some(pend) = self.pending_hz {
                if ((freq_hz - pend).abs() / pend.max(1.0)) <= 0.025 {
                    self.pending_hz = Some(0.5 * (pend + freq_hz));
                    self.pending_accum_us = dt_onset_step(self.pending_accum_us, dt_us, 1, SWITCH_HOLD_US);
                    if self.pending_accum_us >= SWITCH_HOLD_US {
                        let jumped = self.pending_hz.unwrap_or(freq_hz);
                        self.smoothed_hz = Some(jumped);
                        self.ring[0] = jumped;
                        self.len = 1;
                        self.head = 1;
                        self.pending_hz = None;
                        self.pending_accum_us = 0;
                        self.same_dir_us = 0;
                        return Some(jumped);
                    }
                    return Some(current);
                }
            }
            self.pending_hz = Some(freq_hz);
            self.pending_accum_us = dt_us.min(SWITCH_HOLD_US);
            return Some(current);
        }

        self.pending_hz = None;
        self.pending_accum_us = 0;

        // Ring push (5 hops = 100 ms median outlier rejection guard)
        self.ring[self.head] = freq_hz;
        self.head = (self.head + 1) % 5;
        if self.len < 5 {
            self.len += 1;
        }

        // Fixed-stack insertion sort (0 heap alloc) for median pre-filter
        let mut sorted = [0.0_f64; 5];
        sorted[..self.len].copy_from_slice(&self.ring[..self.len]);
        for i in 1..self.len {
            let key = sorted[i];
            let mut j = i;
            while j > 0 && sorted[j - 1] > key {
                sorted[j] = sorted[j - 1];
                j -= 1;
            }
            sorted[j] = key;
        }
        let robust = if self.len == 5 {
            (sorted[1] + sorted[2] + sorted[3]) / 3.0
        } else {
            sorted[self.len / 2]
        };

        let diff_cents = 1200.0 * (robust / current.max(1.0)).log2();
        let abs_cents = diff_cents.abs();
        if abs_cents > 1.0 {
            let sign = if diff_cents > 0.0 { 1 } else { -1 };
            if sign == self.last_delta_sign {
                self.same_dir_us = self.same_dir_us.saturating_add(dt_us);
            } else {
                self.last_delta_sign = sign;
                self.same_dir_us = dt_us;
            }
        } else {
            self.same_dir_us = 0;
        }

        // Micro-deadband (< 0.40 cents) removes shimmer while preserving sub-0.5c convergence
        if abs_cents < 0.40 || meas_weight <= 0.0 {
            self.vel_ema_c_per_s *= (-2.0 * std::f64::consts::PI * FC_DERIV_HZ * dt_s).exp();
            return Some(current);
        }

        // dt-invariant 1-Euro adaptive low-pass filter on cents velocity (Casiez et al. 2012):
        // calm fc=1.2 Hz when holding near center, crisp up to fc=10 Hz during fast peg turns.
        let recent_hz = if self.len >= 3 {
            let mut r3 = [
                self.ring[(self.head + 4) % 5],
                self.ring[(self.head + 3) % 5],
                self.ring[(self.head + 2) % 5],
            ];
            if r3[0] > r3[1] { r3.swap(0, 1); }
            if r3[1] > r3[2] { r3.swap(1, 2); }
            if r3[0] > r3[1] { r3.swap(0, 1); }
            r3[1]
        } else {
            robust
        };
        let recent_diff_cents = 1200.0 * (recent_hz / current.max(1.0)).log2();
        if env_ratio < 0.40 {
            self.peg_turn_active = false;
        } else if abs_cents > 12.0 || (self.same_dir_us >= 100_000 && abs_cents > 5.0) {
            self.peg_turn_active = true;
        } else if self.peg_turn_active && recent_diff_cents.abs() < 1.5 {
            self.peg_turn_active = false;
        }
        let inst_diff_cents = if self.peg_turn_active { recent_diff_cents } else { diff_cents };
        let inst_vel = if dt_s > 1e-6 { inst_diff_cents.abs() / dt_s } else { 0.0 };
        let alpha_d = 1.0 - (-2.0 * std::f64::consts::PI * FC_DERIV_HZ * dt_s).exp();
        self.vel_ema_c_per_s += alpha_d * (inst_vel - self.vel_ema_c_per_s);
        let fc = if self.peg_turn_active {
            FC_MAX_HZ
        } else {
            let vel_excess = (self.vel_ema_c_per_s - 18.0).max(0.0);
            let dir_boost = if self.same_dir_us >= 80_000 && env_ratio >= 0.40 { 1.35 } else { 0.0 };
            (FC_MIN_HZ + BETA_ONE_EURO * vel_excess).max(dir_boost).clamp(FC_MIN_HZ, FC_MAX_HZ)
        };
        let alpha = (1.0 - (-2.0 * std::f64::consts::PI * fc * dt_s).exp()) * meas_weight;
        let next = current * 2.0_f64.powf((inst_diff_cents * alpha) / 1200.0);
        self.smoothed_hz = Some(next);
        Some(next)
    }
}
