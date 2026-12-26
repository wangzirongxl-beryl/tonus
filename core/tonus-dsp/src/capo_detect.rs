//! Zero-allocation integer centi-cent Auto Capo Detector (`k = 0..=12`).
//!
//! Taps settled pitch observations *before* string-band matching so high capos
//! (`Capo 4..12`) are observed cleanly without being dropped as out-of-band.

pub const CAPO_MAX_FRET: u8 = 12;
pub const CAPO_MAX_CLUSTERS: usize = 12;
pub const CAPO_MAX_STRINGS: usize = 12;

pub const CAPO_CLUSTER_MERGE_CC: u32 = 5_000; // ±50¢
pub const CAPO_MATCH_WINDOW_CC: u32 = 4_500;  // ±45¢
pub const CAPO_HUBER_CAP_CC: u32 = 3_500;     // 35¢ cap
pub const CAPO_CLUSTER_TTL_US: u64 = 15_000_000; // 15 s
pub const CAPO_MIN_HOLD_US: u64 = 120_000;       // 120 ms continuous post-onset lock
pub const CAPO_MIN_CONFIDENCE: f64 = 0.72;
pub const CAPO_MIN_PARTIALS: usize = 2;

pub const CAPO_STATE_IDLE: u8 = 0;
pub const CAPO_STATE_NEED_MORE: u8 = 1;
pub const CAPO_STATE_DETECTED: u8 = 2;
pub const CAPO_STATE_AMBIGUOUS: u8 = 3;
pub const CAPO_STATE_NO_CAPO: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CapoEstimate {
    pub state: u8,
    pub estimated_capo: u8,
    pub runner_up_capo: u8,
    pub matched_count: u8,
    pub unmatched_count: u8,
    pub observation_count: u8,
    pub active_mode: u8, // 0=passive, 1=explicit
    pub _pad0: u8,
    pub huber_mean_cc: u32,
    pub margin: i32,
    pub matched_string_mask: u16,
    pub distinguishing_string_mask: u16,
}

#[derive(Clone, Copy, Debug, Default)]
struct PitchCluster {
    active: bool,
    midi_cc: i32,
    count: u32,
    age_us: u64,
    last_seen_seq: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct CandidateScore {
    k: u8,
    matched: u8,
    unmatched: u8,
    huber_mean_cc: u32,
    matched_string_mask: u16,
}

#[inline]
fn candidate_better(a: CandidateScore, b: CandidateScore) -> bool {
    if a.matched != b.matched {
        return a.matched > b.matched;
    }
    if a.unmatched != b.unmatched {
        return a.unmatched < b.unmatched;
    }
    if a.huber_mean_cc != b.huber_mean_cc {
        return a.huber_mean_cc < b.huber_mean_cc;
    }
    a.k < b.k
}

/// Convert a detected frequency in Hz to integer centi-cents (`690_000 = A4`).
#[inline]
pub fn hz_to_midi_cc(hz: f64, a4_hz: f64) -> Option<i32> {
    if !hz.is_finite() || !a4_hz.is_finite() || hz <= 0.0 || a4_hz <= 0.0 {
        return None;
    }
    let val = 690_000.0 + 120_000.0 * (hz / a4_hz).log2();
    if !val.is_finite() {
        return None;
    }
    Some(val.round().clamp(0.0, 1_400_000.0) as i32)
}

#[derive(Clone, Debug)]
pub struct CapoDetector {
    clusters: [PitchCluster; CAPO_MAX_CLUSTERS],
    next_seq: u64,
    detect_mode: bool,
    estimate: CapoEstimate,
}

impl Default for CapoDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl CapoDetector {
    pub const fn new() -> Self {
        Self {
            clusters: [PitchCluster {
                active: false,
                midi_cc: 0,
                count: 0,
                age_us: 0,
                last_seen_seq: 0,
            }; CAPO_MAX_CLUSTERS],
            next_seq: 0,
            detect_mode: false,
            estimate: CapoEstimate {
                state: CAPO_STATE_IDLE,
                estimated_capo: 0,
                runner_up_capo: 0,
                matched_count: 0,
                unmatched_count: 0,
                observation_count: 0,
                active_mode: 0,
                _pad0: 0,
                huber_mean_cc: 0,
                margin: 0,
                matched_string_mask: 0,
                distinguishing_string_mask: 0,
            },
        }
    }

    pub fn reset(&mut self) {
        let mode = self.detect_mode;
        *self = Self::new();
        self.detect_mode = mode;
        self.estimate.active_mode = mode as u8;
        self.estimate.state = if mode { CAPO_STATE_NEED_MORE } else { CAPO_STATE_IDLE };
    }

    /// Toggle explicit detect mode. Always clears stale clusters when enabling so prior
    /// un-capoed or chord notes cannot pollute the new capo sweep.
    pub fn set_detect_mode(&mut self, enabled: bool) {
        let was_enabled = self.detect_mode;
        self.detect_mode = enabled;
        if enabled {
            self.clusters = [PitchCluster::default(); CAPO_MAX_CLUSTERS];
            self.next_seq = 0;
            self.estimate = CapoEstimate {
                state: CAPO_STATE_NEED_MORE,
                active_mode: 1,
                ..Default::default()
            };
        } else if was_enabled {
            *self = Self::new();
        }
    }

    #[inline]
    pub fn detect_mode(&self) -> bool {
        self.detect_mode
    }

    #[inline]
    pub fn estimate(&self) -> CapoEstimate {
        self.estimate
    }

    #[inline]
    pub fn observation_count(&self) -> usize {
        self.clusters.iter().filter(|c| c.active).count()
    }

    /// Age all active clusters and expire any older than `CAPO_CLUSTER_TTL_US`.
    pub fn advance(&mut self, dt_us: u64, string_midis: &[i32], is_chromatic: bool) {
        let mut expired = false;
        for c in &mut self.clusters {
            if c.active {
                c.age_us = c.age_us.saturating_add(dt_us);
                if c.age_us > CAPO_CLUSTER_TTL_US {
                    *c = PitchCluster::default();
                    expired = true;
                }
            }
        }
        if expired {
            self.recompute(string_midis, is_chromatic);
        }
    }

    /// Record one gated pre-match pitch observation (0 heap allocs).
    pub fn observe(
        &mut self,
        hz: f64,
        a4_hz: f64,
        n_partials: usize,
        confidence: f64,
        hold_us: u64,
        string_midis: &[i32],
        is_chromatic: bool,
    ) {
        if is_chromatic || string_midis.len() < 3 {
            self.estimate = CapoEstimate {
                state: CAPO_STATE_IDLE,
                active_mode: self.detect_mode as u8,
                ..Default::default()
            };
            return;
        }
        if n_partials < CAPO_MIN_PARTIALS || confidence < CAPO_MIN_CONFIDENCE || hold_us < CAPO_MIN_HOLD_US {
            return;
        }
        let Some(midi_cc) = hz_to_midi_cc(hz, a4_hz) else {
            return;
        };
        self.observe_midi_cc(midi_cc, string_midis, is_chromatic);
    }

    /// Directly ingest a pitch in centi-cents (shared by `observe` and deterministic tests).
    pub fn observe_midi_cc(&mut self, midi_cc: i32, string_midis: &[i32], is_chromatic: bool) {
        if is_chromatic || string_midis.len() < 3 {
            self.estimate = CapoEstimate {
                state: CAPO_STATE_IDLE,
                active_mode: self.detect_mode as u8,
                ..Default::default()
            };
            return;
        }
        if !(0..=1_400_000).contains(&midi_cc) {
            return;
        }
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        let seq = self.next_seq;

        let mut best_slot: Option<usize> = None;
        let mut best_dist: u32 = CAPO_CLUSTER_MERGE_CC + 1;
        for (i, c) in self.clusters.iter().enumerate() {
            if !c.active {
                continue;
            }
            let diff = ((c.midi_cc as i64) - (midi_cc as i64)).unsigned_abs();
            if diff <= CAPO_CLUSTER_MERGE_CC as u64 {
                let dist = diff as u32;
                if dist < best_dist {
                    best_dist = dist;
                    best_slot = Some(i);
                }
            }
        }

        if let Some(i) = best_slot {
            let c = &mut self.clusters[i];
            c.count = c.count.saturating_add(1).min(32);
            let n = c.count as i64;
            c.midi_cc = ((c.midi_cc as i64 * (n - 1) + midi_cc as i64) / n) as i32;
            c.age_us = 0;
            c.last_seen_seq = seq;
        } else {
            let slot = self
                .clusters
                .iter()
                .position(|c| !c.active)
                .unwrap_or_else(|| {
                    let mut victim = 0usize;
                    for i in 1..CAPO_MAX_CLUSTERS {
                        let a = self.clusters[i];
                        let b = self.clusters[victim];
                        if a.age_us > b.age_us
                            || (a.age_us == b.age_us && a.last_seen_seq < b.last_seen_seq)
                        {
                            victim = i;
                        }
                    }
                    victim
                });
            self.clusters[slot] = PitchCluster {
                active: true,
                midi_cc,
                count: 1,
                age_us: 0,
                last_seen_seq: seq,
            };
        }

        self.recompute(string_midis, is_chromatic);
    }

    pub fn recompute(&mut self, string_midis: &[i32], is_chromatic: bool) {
        let n_tgt = string_midis.len().min(CAPO_MAX_STRINGS);
        if is_chromatic || n_tgt < 3 {
            self.estimate = CapoEstimate {
                state: CAPO_STATE_IDLE,
                active_mode: self.detect_mode as u8,
                ..Default::default()
            };
            return;
        }

        let mut obs = [0i32; CAPO_MAX_CLUSTERS];
        let mut n_obs = 0usize;
        for c in &self.clusters {
            if c.active {
                obs[n_obs] = c.midi_cc;
                n_obs += 1;
            }
        }
        // Insertion sort ascending (n_obs <= 12)
        for i in 1..n_obs {
            let v = obs[i];
            let mut j = i;
            while j > 0 && obs[j - 1] > v {
                obs[j] = obs[j - 1];
                j -= 1;
            }
            obs[j] = v;
        }

        if n_obs == 0 {
            self.estimate = CapoEstimate {
                state: if self.detect_mode { CAPO_STATE_NEED_MORE } else { CAPO_STATE_IDLE },
                active_mode: self.detect_mode as u8,
                ..Default::default()
            };
            return;
        }

        // Pre-sort base tuning `(midi, orig_idx)` once; adding `k` preserves sorted order!
        let mut base = [(0i32, 0usize); CAPO_MAX_STRINGS];
        for (i, &m) in string_midis[..n_tgt].iter().enumerate() {
            if !(0..=140).contains(&m) {
                self.estimate = CapoEstimate {
                    state: CAPO_STATE_IDLE,
                    active_mode: self.detect_mode as u8,
                    ..Default::default()
                };
                return;
            }
            base[i] = (m, i);
        }
        for i in 1..n_tgt {
            let v = base[i];
            let mut j = i;
            while j > 0 && base[j - 1].0 > v.0 {
                base[j] = base[j - 1];
                j -= 1;
            }
            base[j] = v;
        }

        // Track best downtuning fit (`k in -6..=-1`, e.g. Eb/D/C# standard) so a uniform
        // downward tuning shift can never be misclassified as Capo +4/+3 with 2 "outliers".
        let mut best_neg_matched: u8 = 0;
        for k_neg in -6i64..=-1i64 {
            let k_cc = k_neg * 10_000;
            let mut oi = 0usize;
            let mut ti = 0usize;
            let mut matched_neg: u8 = 0;
            while oi < n_obs && ti < n_tgt {
                let target_cc = (base[ti].0 as i64) * 10_000 + k_cc;
                let diff = (obs[oi] as i64) - target_cc;
                if diff.unsigned_abs() <= CAPO_MATCH_WINDOW_CC as u64 {
                    matched_neg = matched_neg.saturating_add(1);
                    oi += 1;
                    ti += 1;
                } else if diff < 0 {
                    oi += 1;
                } else {
                    ti += 1;
                }
            }
            if matched_neg > best_neg_matched {
                best_neg_matched = matched_neg;
            }
        }

        let mut best = CandidateScore::default();
        let mut runner = CandidateScore::default();
        let mut score0 = CandidateScore::default();
        let mut has_best = false;
        let mut has_runner = false;

        for k in 0..=CAPO_MAX_FRET {
            let k_cc = (k as i64) * 10_000;
            let mut oi = 0usize;
            let mut ti = 0usize;
            let mut matched: u8 = 0;
            let mut huber_sum: u32 = 0;
            let mut mask: u16 = 0;

            while oi < n_obs && ti < n_tgt {
                let target_cc = (base[ti].0 as i64) * 10_000 + k_cc;
                let diff = (obs[oi] as i64) - target_cc;
                let abs_diff = diff.unsigned_abs();
                if abs_diff <= CAPO_MATCH_WINDOW_CC as u64 {
                    matched = matched.saturating_add(1);
                    let capped = (abs_diff as u32).min(CAPO_HUBER_CAP_CC);
                    huber_sum = huber_sum.saturating_add(capped);
                    mask |= 1u16 << (base[ti].1 as u32);
                    oi += 1;
                    ti += 1;
                } else if diff < 0 {
                    oi += 1;
                } else {
                    ti += 1;
                }
            }

            let unmatched = (n_obs.saturating_sub(matched as usize)) as u8;
            let huber_mean_cc = if matched > 0 {
                huber_sum / (matched as u32)
            } else {
                0
            };
            let cand = CandidateScore {
                k,
                matched,
                unmatched,
                huber_mean_cc,
                matched_string_mask: mask,
            };
            if k == 0 {
                score0 = cand;
            }
            if !has_best || candidate_better(cand, best) {
                if has_best {
                    runner = best;
                    has_runner = true;
                }
                best = cand;
                has_best = true;
            } else if !has_runner || candidate_better(cand, runner) {
                runner = cand;
                has_runner = true;
            }
        }

        let min_m = ((2 * n_tgt + 2) / 3).max(3) as u8;
        let kb = best.k;
        let m = best.matched;
        let u = best.unmatched;
        let m2 = if has_runner { runner.matched } else { 0 };
        let m0 = score0.matched;
        let margin = m as i32 - m2 as i32;

        let mut est_capo = kb;
        let (state, dist_mask) = if self.detect_mode {
            let max_u: u8 = if n_tgt >= 6 { 2 } else { 1 };
            let req_margin: i32 = if u >= 2 && (kb as i32 - runner.k as i32).abs() == 5 { 2 } else { 1 };
            if kb == 0 {
                if m >= min_m && u <= max_u && margin >= req_margin {
                    (CAPO_STATE_NO_CAPO, 0u16)
                } else if m >= min_m {
                    (CAPO_STATE_AMBIGUOUS, Self::distinguishing_mask(&string_midis[..n_tgt], 0, runner.k))
                } else {
                    (CAPO_STATE_NEED_MORE, 0u16)
                }
            } else if best_neg_matched > m && best_neg_matched >= min_m {
                // Uniform downtuning (e.g. Eb/D/C# standard) explains strictly more strings than Capo +kb.
                est_capo = 0;
                (CAPO_STATE_NO_CAPO, 0u16)
            } else if best_neg_matched == m && m >= min_m {
                (CAPO_STATE_AMBIGUOUS, Self::distinguishing_mask(&string_midis[..n_tgt], kb, runner.k))
            } else {
                let m0_gap: i32 = if (m as usize) >= n_tgt.saturating_sub(1) && u == 0 { 1 } else { 2 };
                if m >= min_m && u <= max_u && margin >= req_margin && (m as i32 - m0 as i32) >= m0_gap {
                    (CAPO_STATE_DETECTED, 0u16)
                } else if m >= min_m {
                    (CAPO_STATE_AMBIGUOUS, Self::distinguishing_mask(&string_midis[..n_tgt], kb, runner.k))
                } else {
                    (CAPO_STATE_NEED_MORE, 0u16)
                }
            }
        } else if kb == 0 || best_neg_matched >= m {
            (CAPO_STATE_IDLE, 0u16)
        } else {
            let passive_ok = if n_tgt >= 6 {
                ((m as usize) >= n_tgt && u <= 1 && margin >= 1 && (m as i32 - m0 as i32) >= 2)
                    || ((m as usize) == n_tgt.saturating_sub(1) && u == 0 && margin >= 2 && (m as i32 - m0 as i32) >= 2)
            } else {
                (m as usize) == n_tgt && u == 0 && margin >= 1 && (m as i32 - m0 as i32) >= 2
            };
            if passive_ok {
                (CAPO_STATE_DETECTED, 0u16)
            } else {
                (CAPO_STATE_IDLE, 0u16)
            }
        };

        self.estimate = CapoEstimate {
            state,
            estimated_capo: est_capo,
            runner_up_capo: if has_runner { runner.k } else { 0 },
            matched_count: m,
            unmatched_count: u,
            observation_count: n_obs as u8,
            active_mode: self.detect_mode as u8,
            _pad0: 0,
            huber_mean_cc: best.huber_mean_cc,
            margin,
            matched_string_mask: best.matched_string_mask,
            distinguishing_string_mask: dist_mask,
        };
    }

    /// Symmetric difference `(S + kb) Δ (S + kr)` indexed back to original string bits `0..N-1`.
    fn distinguishing_mask(string_midis: &[i32], kb: u8, kr: u8) -> u16 {
        let mut mask = 0u16;
        let kb_i = kb as i32;
        let kr_i = kr as i32;
        for (i, &s) in string_midis.iter().enumerate() {
            let pitch_b = s + kb_i;
            let pitch_r = s + kr_i;
            let in_kr = string_midis.iter().any(|&t| t + kr_i == pitch_b);
            let in_kb = string_midis.iter().any(|&t| t + kb_i == pitch_r);
            if !in_kr || !in_kb {
                mask |= 1u16 << (i as u32);
            }
        }
        mask
    }
}
