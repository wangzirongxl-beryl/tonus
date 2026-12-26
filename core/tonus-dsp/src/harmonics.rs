//! Hann-windowed Goertzel harmonic comb purity, weak-fundamental sub-octave guard,
//! and 50/60 Hz AC mains hum rejection.
//!
//! Pure fixed-point decision boundaries `sub_octave_resolve` and `hum_is_rejected`
//! mirror the formally proved Rattle `tuner_state` contract exactly.

use std::f64::consts::PI;

/// Exact Hann-windowed single-bin Goertzel power (0 alloc).
#[inline]
pub fn goertzel_power(data: &[f32], sample_rate: f64, freq_hz: f64) -> f64 {
    let n = data.len();
    if freq_hz <= 0.0 || freq_hz >= sample_rate * 0.48 || n < 16 {
        return 0.0;
    }
    let omega = 2.0 * PI * freq_hz / sample_rate;
    let coeff = 2.0 * omega.cos();
    // Incremental Hann window recurrence avoids computing cos() per sample while staying exact
    let dw = 2.0 * PI / ((n - 1) as f64);
    let cos_dw = dw.cos();
    let sin_dw = dw.sin();
    let mut cw = 1.0_f64;
    let mut sw = 0.0_f64;
    let mut s1 = 0.0_f64;
    let mut s2 = 0.0_f64;
    for &sample in data {
        let w = 0.5 * (1.0 - cw);
        let s0 = (sample as f64) * w + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
        let next_cw = cw * cos_dw - sw * sin_dw;
        let next_sw = sw * cos_dw + cw * sin_dw;
        cw = next_cw;
        sw = next_sw;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    if power > 0.0 { power } else { 0.0 }
}

/// Proved Rattle contract (`INV_OCTAVE_SUBHARM_GUARD`):
/// When enabled and `f/2 >= min_freq` with sufficient odd-harmonic ratio & SNR, snap to `f/2`.
#[inline]
pub fn sub_octave_resolve(
    cand_mhz: u64,
    min_freq_mhz: u64,
    check_sub_octave: bool,
    odd_ratio_bps: u64,
    odd_thresh_bps: u64,
    snr_bps: u64,
    snr_thresh_bps: u64,
) -> u64 {
    if !check_sub_octave { return cand_mhz; }
    let half = cand_mhz / 2;
    if half >= min_freq_mhz && odd_ratio_bps > odd_thresh_bps && snr_bps > snr_thresh_bps {
        half
    } else {
        cand_mhz
    }
}

/// Proved Rattle contract: pure 50/60 Hz AC mains hum rejection guard.
/// Rejects narrow bands around 50 Hz (48.2–51.8 Hz) and 60 Hz (58.2–61.8 Hz)
/// only when upper harmonic energy ratio `h23_ratio_bps < min_harm_ratio_bps`.
#[inline]
pub fn hum_is_rejected(freq_mhz: u64, h23_ratio_bps: u64, min_harm_ratio_bps: u64) -> bool {
    let near_50 = (48_200..=51_800).contains(&freq_mhz);
    let near_60 = (58_200..=61_800).contains(&freq_mhz);
    (near_50 || near_60) && h23_ratio_bps < min_harm_ratio_bps
}

/// Full acoustic sub-octave check & harmonic comb purity verifier over a settled window.
/// Returns `Some(verified_freq_hz)` if the candidate passes harmonic comb & hum guards.
pub fn verify_harmonics(
    window: &[f32],
    sample_rate: f64,
    raw_freq_hz: f64,
    min_freq_hz: f64,
    comb_ratio_threshold: f64,
    check_sub_octave: bool,
    odd_thresh_bps: u64,
) -> Option<f64> {
    let mut freq = raw_freq_hz;

    // 1. Sub-octave check (handles weak-fundamental E2/A2/E1/B0 locking on 2nd harmonic)
    // Hardened against mains-hum leakage: requires higher odd ratio & SNR plus dual odd-partial presence.
    if check_sub_octave && freq * 0.5 >= min_freq_hz {
        let half = freq * 0.5;
        let p_h1 = goertzel_power(window, sample_rate, half);
        let p_h2 = goertzel_power(window, sample_rate, freq);
        let p_h3 = goertzel_power(window, sample_rate, half * 3.0);
        let p_h4 = goertzel_power(window, sample_rate, freq * 2.0);
        let p_h5 = goertzel_power(window, sample_rate, half * 5.0);
        let p_n1 = goertzel_power(window, sample_rate, half * 1.5);
        let p_n2 = goertzel_power(window, sample_rate, half * 2.5);
        let noise_floor = (p_n1 + p_n2) * 1.5 + 1e-12;
        let odd_power = p_h1 + p_h3 + p_h5;
        let even_power = p_h2 + p_h4 + 1e-12;
        let odd_ratio_bps = ((odd_power / even_power) * 10_000.0).min(1_000_000.0) as u64;
        let snr_bps = ((odd_power / noise_floor) * 10_000.0).min(1_000_000_000.0) as u64;
        let dual_odd_ok = (p_h1 > noise_floor * 3.0 && p_h3 > noise_floor * 2.0)
            || (p_h3 > noise_floor * 6.0 && p_h5 > noise_floor * 3.0);
        // Guard against 50/60 Hz mains hum inducing a false sub-octave flip (e.g. A2 + 60 Hz -> 55 Hz)
        let half_in_hum_band = (46.0..=64.0).contains(&half) && min_freq_hz >= 40.0;
        let eff_odd_thresh = if half_in_hum_band {
            odd_thresh_bps.max(2500)
        } else {
            odd_thresh_bps
        };
        if dual_odd_ok {
            let resolved_mhz = sub_octave_resolve(
                (freq * 1000.0).round() as u64,
                (min_freq_hz * 1000.0).round() as u64,
                true,
                odd_ratio_bps,
                eff_odd_thresh,
                snr_bps,
                40_000, // 4.0x SNR over inter-harmonic valley
            );
            freq = (resolved_mhz as f64) * 0.001;
        }
        // Only allow double-halving on ultra-low profiles (bass/chromatic, min_freq < 40 Hz)
        // for 3rd/4th harmonic locks on weak B0 (-18 dB H1). Never double-halve on guitar/uke.
        if min_freq_hz < 40.0 && freq * 0.5 >= min_freq_hz {
            let h2 = freq * 0.5;
            let q1 = goertzel_power(window, sample_rate, h2);
            let q2 = goertzel_power(window, sample_rate, freq);
            let q3 = goertzel_power(window, sample_rate, h2 * 3.0);
            let q4 = goertzel_power(window, sample_rate, freq * 2.0);
            let q5 = goertzel_power(window, sample_rate, h2 * 5.0);
            let qn1 = goertzel_power(window, sample_rate, h2 * 1.5);
            let qn2 = goertzel_power(window, sample_rate, h2 * 2.5);
            let nf = (qn1 + qn2) * 1.5 + 1e-12;
            let op = q1 + q3 + q5;
            let ep = q2 + q4 + 1e-12;
            let dual_odd_q = (q1 > nf * 3.0 && q3 > nf * 2.0)
                || (q3 > nf * 6.0 && q5 > nf * 3.0);
            if dual_odd_q && (op / ep) > 0.06 && (op / nf) > 6.0 {
                freq = h2;
            }
        }
    }

    // 2. Harmonic comb purity (rejects voice, breath, pink noise, claps)
    let p1 = goertzel_power(window, sample_rate, freq);
    let p2 = goertzel_power(window, sample_rate, freq * 2.0);
    let p3 = goertzel_power(window, sample_rate, freq * 3.0);
    let harm_sum = p1 + p2 + p3;
    let pv1 = goertzel_power(window, sample_rate, freq * 1.5);
    let pv2 = goertzel_power(window, sample_rate, freq * 2.5);
    let valley_sum = (pv1 + pv2) * 1.5 + 1e-12;
    let comb_ratio = harm_sum / valley_sum;
    if comb_ratio < comb_ratio_threshold {
        return None;
    }

    // 3. Mains hum guard (50/60 Hz +/- 1.8 Hz pure sine with < 4% harmonics)
    let h23_ratio_bps = (((p2 + p3) / (p1 + 1e-12)) * 10_000.0).min(1_000_000.0) as u64;
    let freq_mhz = (freq * 1000.0).round() as u64;
    if hum_is_rejected(freq_mhz, h23_ratio_bps, 400) {
        return None;
    }

    Some(freq)
}
