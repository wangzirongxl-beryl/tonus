//! Stiff-string inharmonicity estimator: f_n = n * f0 * sqrt(1 + B * n^2).
//!
//! Uses fine Goertzel frequency refinement on partials n = 1..5 to estimate
//! the dispersion coefficient `B` and correct upward harmonic pitch pull on
//! wound steel / bass strings. Zero heap allocations.

use crate::harmonics::goertzel_power;

/// Refine a partial frequency near `center_hz` by evaluating a compact 5-point
/// quadratic Goertzel peak search (+/- `span_cents`).
#[inline]
fn refine_partial_hz(window: &[f32], sample_rate: f64, center_hz: f64, span_cents: f64) -> Option<(f64, f64)> {
    if center_hz <= 10.0 || center_hz >= sample_rate * 0.45 {
        return None;
    }
    let ratio = 2.0_f64.powf(span_cents / 1200.0);
    let mut best_f = center_hz;
    let mut best_p = 0.0_f64;
    // Coarse 9-point scan across +/- span_cents
    let steps = 9;
    let log_lo = (center_hz / ratio).ln();
    let log_hi = (center_hz * ratio).ln();
    for i in 0..steps {
        let u = (i as f64) / ((steps - 1) as f64);
        let f = (log_lo + (log_hi - log_lo) * u).exp();
        let p = goertzel_power(window, sample_rate, f);
        if p > best_p {
            best_p = p;
            best_f = f;
        }
    }
    // Fine 7-point parabolic polish around best_f (+/- span_cents / 3)
    let fine_ratio = 2.0_f64.powf((span_cents / 3.0) / 1200.0);
    let fl_lo = (best_f / fine_ratio).ln();
    let fl_hi = (best_f * fine_ratio).ln();
    let mut pts = [0.0_f64; 7];
    let mut freqs = [0.0_f64; 7];
    let mut max_i = 3usize;
    for i in 0..7 {
        let u = (i as f64) / 6.0;
        let f = (fl_lo + (fl_hi - fl_lo) * u).exp();
        freqs[i] = f;
        pts[i] = goertzel_power(window, sample_rate, f);
        if pts[i] > pts[max_i] {
            max_i = i;
        }
    }
    if max_i > 0 && max_i < 6 {
        let y0 = pts[max_i - 1].max(1e-24).ln();
        let y1 = pts[max_i].max(1e-24).ln();
        let y2 = pts[max_i + 1].max(1e-24).ln();
        let denom = y0 - 2.0 * y1 + y2;
        if denom.abs() > 1e-12 {
            let delta = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
            let step_log = (fl_hi - fl_lo) / 6.0;
            return Some(((freqs[max_i].ln() + delta * step_log).exp(), pts[max_i]));
        }
    }
    Some((freqs[max_i], pts[max_i]))
}

/// Estimate `(f0_hz, inharmonicity_b)` using stabilized per-pluck `B_ema` state.
///
/// - Gates partials on local partial SNR >= 10 dB (`p_n > valley_n * 10.0`).
/// - Updates `b_ema` (`alpha = 0.15`, clamped `[0, 0.0012]`) only when `can_update_b`,
///   at least 3 strong partials pass, and max regression residual is `< 3.0` cents.
/// - Computes `f0` as amplitude×SNR-weighted mean of `f_n / (n * sqrt(1 + b_ema * n^2))`.
/// Zero heap allocations.
pub fn estimate_f0_with_b(
    window: &[f32],
    sample_rate: f64,
    approx_f0_hz: f64,
    b_ema: f64,
    b_ema_valid: bool,
    can_update_b: bool,
) -> (f64, f64, bool) {
    let mut ns = [0usize; 5];
    let mut f_peaks = [0.0_f64; 5];
    let mut powers = [0.0_f64; 5];
    let mut snrs = [0.0_f64; 5];
    let mut count = 0usize;

    let max_span_cents = 22.0;
    let b_hint = if b_ema_valid { b_ema.clamp(0.0, 0.0012) } else { 0.0002 };

    for n in 1..=5usize {
        let nominal = approx_f0_hz * (n as f64);
        if nominal >= sample_rate * 0.43 {
            break;
        }
        let stretch_center = nominal * (1.0 + b_hint * (n * n) as f64).sqrt();
        if let Some((f_peak, power)) = refine_partial_hz(window, sample_rate, stretch_center, max_span_cents) {
            if power <= 1e-10 {
                continue;
            }
            let hi_f = nominal + 0.5 * approx_f0_hz;
            let p_hi = if hi_f < sample_rate * 0.47 {
                goertzel_power(window, sample_rate, hi_f)
            } else {
                0.0
            };
            let lo_f = nominal - 0.5 * approx_f0_hz;
            let valley_n = if lo_f > 10.0 && hi_f < sample_rate * 0.47 {
                let p_lo = goertzel_power(window, sample_rate, lo_f);
                0.5 * (p_lo + p_hi) + 1e-12
            } else if hi_f < sample_rate * 0.47 {
                p_hi + 1e-12
            } else {
                goertzel_power(window, sample_rate, lo_f) + 1e-12
            };
            // Local partial SNR >= 10 dB gate (p_n > valley_n * 10.0)
            let snr = power / valley_n;
            if snr > 10.0 {
                ns[count] = n;
                f_peaks[count] = f_peak;
                powers[count] = power;
                snrs[count] = snr;
                count += 1;
            }
        }
    }

    if count == 0 {
        return (approx_f0_hz, b_ema, b_ema_valid);
    }

    // Update per-pluck B_ema only during strong, clean onset/sustain when >= 3 partials pass.
    // If a single partial (e.g. weak H1 next to strong H2 or HP slope on B0) exceeds 3.0c residual
    // and >= 4 partials passed, retry regression excluding that single worst outlier.
    let mut b_use = if b_ema_valid { b_ema.clamp(0.0, 0.0012) } else { 0.0 };
    let mut valid_out = b_ema_valid;

    if can_update_b && count >= 3 {
        let regress_b = |skip_idx: Option<usize>| -> Option<(f64, f64, usize)> {
            let mut s_w = 0.0_f64;
            let mut s_wx = 0.0_f64;
            let mut s_wy = 0.0_f64;
            let mut s_wxx = 0.0_f64;
            let mut s_wxy = 0.0_f64;
            let mut used = 0usize;
            for i in 0..count {
                if skip_idx == Some(i) {
                    continue;
                }
                let n = ns[i] as f64;
                let x = n * n;
                let y = (f_peaks[i] / n).powi(2);
                let w = powers[i].sqrt();
                s_w += w;
                s_wx += w * x;
                s_wy += w * y;
                s_wxx += w * x * x;
                s_wxy += w * x * y;
                used += 1;
            }
            if used < 3 {
                return None;
            }
            let denom = s_w * s_wxx - s_wx * s_wx;
            if denom.abs() < 1e-9 {
                return None;
            }
            let intercept = (s_wxx * s_wy - s_wx * s_wxy) / denom;
            let slope = (s_w * s_wxy - s_wx * s_wy) / denom;
            if intercept <= 0.0 || !intercept.is_finite() || !slope.is_finite() {
                return None;
            }
            let f0_reg = intercept.sqrt();
            let b_raw = (slope / intercept).clamp(0.0, 0.0012);
            let drift_cents = (1200.0 * (f0_reg / approx_f0_hz).log2()).abs();
            if !f0_reg.is_finite() || drift_cents > 25.0 {
                return None;
            }
            let mut max_resid = 0.0_f64;
            let mut worst_i = 0usize;
            for i in 0..count {
                if skip_idx == Some(i) {
                    continue;
                }
                let n = ns[i] as f64;
                let f_pred = n * f0_reg * (1.0 + b_raw * n * n).sqrt();
                let resid = (1200.0 * (f_peaks[i] / f_pred).log2()).abs();
                if resid > max_resid {
                    max_resid = resid;
                    worst_i = i;
                }
            }
            Some((b_raw, max_resid, worst_i))
        };

        let accepted_b = if let Some((b_raw, max_resid, worst_i)) = regress_b(None) {
            if max_resid < 3.0 {
                Some(b_raw)
            } else if count >= 4 {
                regress_b(Some(worst_i)).and_then(|(b2, r2, _)| if r2 < 3.0 { Some(b2) } else { None })
            } else {
                None
            }
        } else {
            None
        };

        if let Some(b_raw) = accepted_b {
            b_use = if valid_out {
                (b_use + 0.15 * (b_raw - b_use)).clamp(0.0, 0.0012)
            } else {
                b_raw
            };
            valid_out = true;
        }
    }

    // Compute f0 as amplitude x SNR_dB-weighted mean of f_n / (n * sqrt(1 + b_ema * n^2))
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for i in 0..count {
        let n = ns[i] as f64;
        let f0_i = f_peaks[i] / (n * (1.0 + b_use * n * n).sqrt());
        let snr_db = (10.0 * snrs[i].log10()).max(1.0);
        let w = powers[i].sqrt() * snr_db;
        num += w * f0_i;
        den += w;
    }
    if den <= 1e-18 {
        return (approx_f0_hz, b_use, valid_out);
    }
    let f0_est = num / den;
    let diff_cents = (1200.0 * (f0_est / approx_f0_hz).log2()).abs();
    if diff_cents > 25.0 || !f0_est.is_finite() {
        return (approx_f0_hz, b_use, valid_out);
    }
    (f0_est, b_use, valid_out)
}

/// Convenience stateless wrapper around `estimate_f0_with_b`.
pub fn estimate_f0_and_b(window: &[f32], sample_rate: f64, approx_f0_hz: f64) -> (f64, f64) {
    let (f0, b, _) = estimate_f0_with_b(window, sample_rate, approx_f0_hz, 0.0, false, true);
    (f0, b)
}
