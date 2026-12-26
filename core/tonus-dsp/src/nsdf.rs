//! Pre-allocated FFT-accelerated McLeod Pitch Method (NSDF) estimator.
//!
//! Uses a self-contained iterative radix-2 Cooley-Tukey FFT with pre-computed
//! bit-reversal indices and twiddle tables (zero external dependencies, zero
//! heap allocations during `find_pitch`).

use std::f64::consts::PI;

/// Pre-allocated FFT-NSDF detector for a fixed power-of-two window size `n`.
pub struct NsdfDetector {
    n: usize,
    fft_n: usize,
    re: Vec<f64>,
    im: Vec<f64>,
    bit_rev: Vec<usize>,
    tw_re: Vec<f64>,
    tw_im: Vec<f64>,
    nsdf: Vec<f64>,
    acf: Vec<f64>,
    m_vec: Vec<f64>,
}

impl NsdfDetector {
    pub fn new(window_size: usize) -> Self {
        assert!(window_size.is_power_of_two() && window_size >= 256);
        let fft_n = window_size * 2;
        let bits = fft_n.trailing_zeros();
        let mut bit_rev = vec![0usize; fft_n];
        for (i, slot) in bit_rev.iter_mut().enumerate() {
            *slot = i.reverse_bits() >> (usize::BITS - bits);
        }
        let mut tw_re = Vec::with_capacity(fft_n / 2);
        let mut tw_im = Vec::with_capacity(fft_n / 2);
        for k in 0..(fft_n / 2) {
            let angle = -2.0 * PI * (k as f64) / (fft_n as f64);
            tw_re.push(angle.cos());
            tw_im.push(angle.sin());
        }
        Self {
            n: window_size,
            fft_n,
            re: vec![0.0; fft_n],
            im: vec![0.0; fft_n],
            bit_rev,
            tw_re,
            tw_im,
            nsdf: vec![0.0; window_size],
            acf: vec![0.0; window_size],
            m_vec: vec![0.0; window_size],
        }
    }

    #[inline]
    pub fn window_size(&self) -> usize {
        self.n
    }

    #[inline]
    fn fft_in_place(&mut self, inverse: bool) {
        let n = self.fft_n;
        for i in 0..n {
            let j = self.bit_rev[i];
            if i < j {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }
        let mut len = 2usize;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            let mut start = 0usize;
            while start < n {
                for k in 0..half {
                    let tw_idx = k * step;
                    let wr = self.tw_re[tw_idx];
                    let wi = if inverse { -self.tw_im[tw_idx] } else { self.tw_im[tw_idx] };
                    let a = start + k;
                    let b = a + half;
                    let tr = wr * self.re[b] - wi * self.im[b];
                    let ti = wr * self.im[b] + wi * self.re[b];
                    self.re[b] = self.re[a] - tr;
                    self.im[b] = self.im[a] - ti;
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
                start += len;
            }
            len <<= 1;
        }
        if inverse {
            let inv_n = 1.0 / (n as f64);
            for i in 0..n {
                self.re[i] *= inv_n;
                self.im[i] *= inv_n;
            }
        }
    }

    /// Find pitch frequency (Hz) and clarity (0..1) using McLeod Pitch Method.
    /// Zero heap allocations.
    pub fn find_pitch(
        &mut self,
        window: &[f32],
        sample_rate: f64,
        min_freq_hz: f64,
        max_freq_hz: f64,
        clarity_threshold: f64,
    ) -> Option<(f64, f64)> {
        self.find_pitch_with_hint(window, sample_rate, min_freq_hz, max_freq_hz, clarity_threshold, None)
    }

    /// Find pitch frequency (Hz) and clarity (0..1) using McLeod Pitch Method, optionally
    /// biasing toward `expected_freq_hz` (±6% tau window) when already locked and not re-plucking.
    /// Zero heap allocations.
    pub fn find_pitch_with_hint(
        &mut self,
        window: &[f32],
        sample_rate: f64,
        min_freq_hz: f64,
        max_freq_hz: f64,
        clarity_threshold: f64,
        expected_freq_hz: Option<f64>,
    ) -> Option<(f64, f64)> {
        if window.len() < self.n || min_freq_hz <= 0.0 || max_freq_hz <= min_freq_hz {
            return None;
        }
        let n = self.n;
        let offset = window.len() - n;
        let win = &window[offset..];

        // Zero-pad into FFT buffer
        for i in 0..n {
            self.re[i] = win[i] as f64;
            self.im[i] = 0.0;
        }
        for i in n..self.fft_n {
            self.re[i] = 0.0;
            self.im[i] = 0.0;
        }

        // Autocorrelation via FFT -> |X|^2 -> IFFT
        self.fft_in_place(false);
        for i in 0..self.fft_n {
            let r = self.re[i];
            let im = self.im[i];
            self.re[i] = r * r + im * im;
            self.im[i] = 0.0;
        }
        self.fft_in_place(true);

        for tau in 0..n {
            self.acf[tau] = self.re[tau];
        }

        // McLeod normalizing term m(tau) = sum(x_i^2, i=0..n-tau-1) + sum(x_{i+tau}^2, i=0..n-tau-1)
        let mut total_energy = 0.0_f64;
        for &x in win {
            let xd = x as f64;
            total_energy += xd * xd;
        }
        if total_energy <= 1e-12 {
            return None;
        }
        let mut m = 2.0 * total_energy;
        self.m_vec[0] = m;
        self.nsdf[0] = 1.0;
        for tau in 1..n {
            let left = win[tau - 1] as f64;
            let right = win[n - tau] as f64;
            m -= left * left + right * right;
            self.m_vec[tau] = m;
            self.nsdf[tau] = if m > 1e-12 {
                (2.0 * self.acf[tau] / m).clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }

        let min_tau = ((sample_rate / max_freq_hz).floor() as usize).max(2);
        let max_tau = ((sample_rate / min_freq_hz).ceil() as usize).min(n - 2);
        if min_tau >= max_tau {
            return None;
        }

        // Find the first negative zero-crossing after lag 0, then pick key maxima in positive lobes.
        let mut i = 1usize;
        while i < max_tau && self.nsdf[i] > 0.0 {
            i += 1;
        }
        let mut best_global_val = 0.0_f64;
        let mut chosen_tau = 0.0_f64;
        let mut chosen_val = 0.0_f64;

        // First pass: find highest positive-lobe maximum strictly inside [min_tau, max_tau]
        let mut scan = i.max(1);
        while scan < max_tau {
            while scan < max_tau && self.nsdf[scan] <= 0.0 {
                scan += 1;
            }
            if scan >= max_tau {
                break;
            }
            let mut lobe_max_val = -1.0_f64;
            while scan < max_tau && self.nsdf[scan] > 0.0 {
                if scan >= min_tau && self.nsdf[scan] > lobe_max_val {
                    lobe_max_val = self.nsdf[scan];
                }
                scan += 1;
            }
            if lobe_max_val > best_global_val {
                best_global_val = lobe_max_val;
            }
        }

        if best_global_val < clarity_threshold {
            return None;
        }

        // Helper for parabolic peak interpolation around `lobe_idx`.
        let interpolate = |nsdf: &[f64], lobe_idx: usize| -> (f64, f64) {
            let y0 = nsdf[lobe_idx - 1];
            let y1 = nsdf[lobe_idx];
            let y2 = nsdf[lobe_idx + 1];
            let denom = y0 - 2.0 * y1 + y2;
            let shift = if denom.abs() > 1e-12 {
                (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            (lobe_idx as f64 + shift, (y1 - 0.25 * (y0 - y2) * shift).clamp(0.0, 1.0))
        };

        // Optional continuity bias when locked & not re-plucking: prefer lobe within +/-6% of expected_tau
        // as long as its peak reaches >= 0.80 * best_global_val (and clarity_threshold).
        if let Some(ef) = expected_freq_hz {
            if ef.is_finite() && ef >= min_freq_hz && ef <= max_freq_hz {
                let exp_tau = sample_rate / ef;
                let lo_tau = exp_tau * 0.94;
                let hi_tau = exp_tau * 1.06;
                let bias_thresh = (best_global_val * 0.80).max(clarity_threshold);
                let mut best_bias_val = -1.0_f64;
                let mut best_bias_idx = 0usize;
                let mut scan_b = i.max(1);
                while scan_b < max_tau {
                    while scan_b < max_tau && self.nsdf[scan_b] <= 0.0 {
                        scan_b += 1;
                    }
                    if scan_b >= max_tau {
                        break;
                    }
                    let mut lobe_idx = scan_b;
                    let mut lobe_val = -1.0_f64;
                    while scan_b < max_tau && self.nsdf[scan_b] > 0.0 {
                        if scan_b >= min_tau && self.nsdf[scan_b] > lobe_val {
                            lobe_val = self.nsdf[scan_b];
                            lobe_idx = scan_b;
                        }
                        scan_b += 1;
                    }
                    let tau_f = lobe_idx as f64;
                    if lobe_val >= bias_thresh
                        && lobe_idx >= min_tau
                        && lobe_idx + 1 < n
                        && tau_f >= lo_tau
                        && tau_f <= hi_tau
                        && lobe_val > best_bias_val
                    {
                        best_bias_val = lobe_val;
                        best_bias_idx = lobe_idx;
                    }
                }
                if best_bias_idx >= min_tau && best_bias_idx + 1 < n {
                    let (t, v) = interpolate(&self.nsdf, best_bias_idx);
                    chosen_tau = t;
                    chosen_val = v;
                }
            }
        }

        // Second pass (MPM rule): take the FIRST key maximum >= k * best_global_val
        // Use k = 0.90 to favor true fundamental even when 2nd harmonic is strong.
        if chosen_tau <= 0.0 {
            let threshold = best_global_val * 0.90;
            let mut scan2 = i.max(1);
            while scan2 < max_tau {
                while scan2 < max_tau && self.nsdf[scan2] <= 0.0 {
                    scan2 += 1;
                }
                if scan2 >= max_tau {
                    break;
                }
                let mut lobe_idx = scan2;
                let mut lobe_val = -1.0_f64;
                while scan2 < max_tau && self.nsdf[scan2] > 0.0 {
                    if scan2 >= min_tau && self.nsdf[scan2] > lobe_val {
                        lobe_val = self.nsdf[scan2];
                        lobe_idx = scan2;
                    }
                    scan2 += 1;
                }
                if lobe_val >= threshold && lobe_idx >= min_tau && lobe_idx + 1 < n {
                    let (t, v) = interpolate(&self.nsdf, lobe_idx);
                    chosen_tau = t;
                    chosen_val = v;
                    break;
                }
            }
        }

        if chosen_tau <= 0.0 {
            return None;
        }
        let freq = sample_rate / chosen_tau;
        if !freq.is_finite() || freq < min_freq_hz || freq > max_freq_hz || chosen_val < clarity_threshold {
            return None;
        }
        Some((freq, chosen_val))
    }

    /// Compute zero-padded Hann-windowed one-sided power spectral density into `out_psd`
    /// reusing this detector's pre-allocated FFT buffers. Zero heap allocations.
    pub(crate) fn compute_hann_psd(&mut self, window: &[f32], hann: &[f64], norm: f64, out_psd: &mut [f64]) {
        // Allow zero-padded windows larger than `self.n` (e.g. 3072-sample bass window in 4096-pt FFT).
        let n = window.len().min(hann.len()).min(self.fft_n);
        for i in 0..n {
            self.re[i] = (window[i] as f64) * hann[i];
            self.im[i] = 0.0;
        }
        for i in n..self.fft_n {
            self.re[i] = 0.0;
            self.im[i] = 0.0;
        }
        self.fft_in_place(false);
        let bins = out_psd.len().min(self.fft_n / 2);
        for k in 0..bins {
            let r = self.re[k];
            let im = self.im[k];
            out_psd[k] = (r * r + im * im) * norm;
        }
        for slot in &mut out_psd[bins..] {
            *slot = 0.0;
        }
    }

    /// Return up to 4 strongest positive-lobe NSDF peaks `(freq_hz, clarity)` sorted descending
    /// by clarity, without any `±6%` continuity lock trap. Zero heap allocations.
    pub(crate) fn compute_nsdf_top_peaks(
        &mut self,
        window: &[f32],
        sample_rate: f64,
        min_freq_hz: f64,
        max_freq_hz: f64,
        clarity_threshold: f64,
        out: &mut [(f64, f64); 4],
    ) -> usize {
        if window.len() < self.n || min_freq_hz <= 0.0 || max_freq_hz <= min_freq_hz {
            return 0;
        }
        let n = self.n;
        let offset = window.len() - n;
        let win = &window[offset..];

        for i in 0..n {
            self.re[i] = win[i] as f64;
            self.im[i] = 0.0;
        }
        for i in n..self.fft_n {
            self.re[i] = 0.0;
            self.im[i] = 0.0;
        }
        self.fft_in_place(false);
        for i in 0..self.fft_n {
            let r = self.re[i];
            let im = self.im[i];
            self.re[i] = r * r + im * im;
            self.im[i] = 0.0;
        }
        self.fft_in_place(true);
        for tau in 0..n {
            self.acf[tau] = self.re[tau];
        }

        let mut total_energy = 0.0_f64;
        for &x in win {
            let xd = x as f64;
            total_energy += xd * xd;
        }
        if total_energy <= 1e-12 {
            return 0;
        }
        let mut m = 2.0 * total_energy;
        self.m_vec[0] = m;
        self.nsdf[0] = 1.0;
        for tau in 1..n {
            let left = win[tau - 1] as f64;
            let right = win[n - tau] as f64;
            m -= left * left + right * right;
            self.m_vec[tau] = m;
            self.nsdf[tau] = if m > 1e-12 {
                (2.0 * self.acf[tau] / m).clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }

        let min_tau = ((sample_rate / max_freq_hz).floor() as usize).max(2);
        let max_tau = ((sample_rate / min_freq_hz).ceil() as usize).min(n - 2);
        if min_tau >= max_tau {
            return 0;
        }

        // Skip lag-0 lobe
        let mut scan = 1usize;
        while scan < max_tau && self.nsdf[scan] > 0.0 {
            scan += 1;
        }

        let mut count = 0usize;
        while scan < max_tau {
            while scan < max_tau && self.nsdf[scan] <= 0.0 {
                scan += 1;
            }
            if scan >= max_tau {
                break;
            }
            let mut lobe_idx = scan;
            let mut lobe_val = -1.0_f64;
            while scan < max_tau && self.nsdf[scan] > 0.0 {
                if scan >= min_tau && self.nsdf[scan] > lobe_val {
                    lobe_val = self.nsdf[scan];
                    lobe_idx = scan;
                }
                scan += 1;
            }
            if lobe_val >= clarity_threshold && lobe_idx >= min_tau && lobe_idx + 1 < n {
                let y0 = self.nsdf[lobe_idx - 1];
                let y1 = self.nsdf[lobe_idx];
                let y2 = self.nsdf[lobe_idx + 1];
                let denom = y0 - 2.0 * y1 + y2;
                let shift = if denom.abs() > 1e-12 {
                    (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
                } else {
                    0.0
                };
                let tau_interp = lobe_idx as f64 + shift;
                let val_interp = (y1 - 0.25 * (y0 - y2) * shift).clamp(0.0, 1.0);
                let freq = sample_rate / tau_interp;
                if freq.is_finite() && freq >= min_freq_hz && freq <= max_freq_hz && val_interp >= clarity_threshold {
                    if count < 4 {
                        out[count] = (freq, val_interp);
                        count += 1;
                    } else {
                        let mut min_i = 0usize;
                        for j in 1..4 {
                            if out[j].1 < out[min_i].1 {
                                min_i = j;
                            }
                        }
                        if val_interp > out[min_i].1 {
                            out[min_i] = (freq, val_interp);
                        }
                    }
                }
            }
        }

        // Sort descending by clarity
        for i in 0..count {
            for j in (i + 1)..count {
                if out[j].1 > out[i].1 {
                    out.swap(i, j);
                }
            }
        }
        count
    }
}
