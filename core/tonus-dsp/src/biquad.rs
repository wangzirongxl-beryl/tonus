//! Zero-allocation biquad filters, DC blocker, Butterworth HP/LP, and dual-band bass decimator.

use std::f64::consts::PI;

/// 2nd-order Direct Form II Transposed biquad filter (scalar, 0 alloc).
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub const fn identity() -> Self {
        Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0 }
    }

    pub fn lowpass(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let fc = cutoff_hz.clamp(10.0, sample_rate * 0.45);
        let omega = 2.0 * PI * fc / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 - cos_w) * 0.5) / a0;
        let b1 = (1.0 - cos_w) / a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) / a0;
        let a2 = (1.0 - alpha) / a0;
        Self { b0, b1, b2, a1, a2, z1: 0.0, z2: 0.0 }
    }

    pub fn highpass(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let fc = cutoff_hz.clamp(8.0, sample_rate * 0.45);
        let omega = 2.0 * PI * fc / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 + cos_w) * 0.5) / a0;
        let b1 = -(1.0 + cos_w) / a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) / a0;
        let a2 = (1.0 - alpha) / a0;
        Self { b0, b1, b2, a1, a2, z1: 0.0, z2: 0.0 }
    }

    pub fn butterworth_lp2(sample_rate: f64, cutoff_hz: f64) -> Self {
        Self::lowpass(sample_rate, cutoff_hz, std::f64::consts::FRAC_1_SQRT_2)
    }

    pub fn butterworth_hp2(sample_rate: f64, cutoff_hz: f64) -> Self {
        Self::highpass(sample_rate, cutoff_hz, std::f64::consts::FRAC_1_SQRT_2)
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let xf = x as f64;
        let y = self.b0 * xf + self.z1;
        self.z1 = self.b1 * xf - self.a1 * y + self.z2;
        self.z2 = self.b2 * xf - self.a2 * y;
        y as f32
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_in_place(&mut self, buf: &mut [f32]) {
        for s in buf.iter_mut() {
            *s = self.process_sample(*s);
        }
    }
}

/// 4th-order Butterworth cascade (two 2nd-order sections with standard Qs).
#[derive(Clone, Copy, Debug)]
pub struct Butterworth4 {
    s1: Biquad,
    s2: Biquad,
}

impl Butterworth4 {
    pub fn lowpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        // Exact 4th-order Butterworth pole Q factors
        Self {
            s1: Biquad::lowpass(sample_rate, cutoff_hz, 0.541_196_100_146_197),
            s2: Biquad::lowpass(sample_rate, cutoff_hz, 1.306_562_964_876_376_6),
        }
    }

    pub fn highpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        Self {
            s1: Biquad::highpass(sample_rate, cutoff_hz, 0.541_196_100_146_197),
            s2: Biquad::highpass(sample_rate, cutoff_hz, 1.306_562_964_876_376_6),
        }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        self.s2.process_sample(self.s1.process_sample(x))
    }

    #[inline]
    pub fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }
}

/// Single-pole DC blocker with sample-rate-normalized pole (~5 Hz corner).
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl DcBlocker {
    pub fn new(sample_rate: f64) -> Self {
        let r = (-2.0 * PI * 5.0 / sample_rate.max(1.0)).exp();
        Self { r, x1: 0.0, y1: 0.0 }
    }

    #[inline]
    pub fn process_sample(&mut self, x: f32) -> f32 {
        let xf = x as f64;
        let y = xf - self.x1 + self.r * self.y1;
        self.x1 = xf;
        self.y1 = y;
        y as f32
    }

    #[inline]
    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// Anti-aliased integer decimator for low-frequency bass band (~12 kHz effective).
/// For 44.1 kHz -> ÷4 (11.025 kHz); 48 kHz -> ÷4 (12 kHz); 96 kHz -> ÷8 (12 kHz).
/// A 2048-sample window then spans 170.7–185.8 ms (5.27–5.73 cycles of 30.87 Hz B0).
#[derive(Clone, Copy, Debug)]
pub struct BassDecimator {
    factor: usize,
    phase: usize,
    aa_lp: Butterworth4,
    hp: Biquad,
    effective_rate: f64,
}

impl BassDecimator {
    pub fn new(sample_rate: u32) -> Self {
        let factor = if sample_rate >= 88_200 {
            8
        } else if sample_rate >= 44_100 {
            4
        } else {
            1
        };
        let eff = sample_rate as f64 / factor as f64;
        // Steep anti-alias LP well below decimated Nyquist and above bass upper harmonics
        let aa_cutoff = (eff * 0.25).min(1200.0);
        Self {
            factor,
            phase: 0,
            aa_lp: Butterworth4::lowpass(sample_rate as f64, aa_cutoff),
            hp: Biquad::butterworth_hp2(eff, 22.0),
            effective_rate: eff,
        }
    }

    #[inline]
    pub fn factor(&self) -> usize {
        self.factor
    }

    #[inline]
    pub fn effective_rate(&self) -> f64 {
        self.effective_rate
    }

    #[inline]
    pub fn set_hpf_hz(&mut self, cutoff_hz: f64) {
        self.hp = Biquad::butterworth_hp2(self.effective_rate, cutoff_hz);
    }

    #[inline]
    pub fn push(&mut self, sample: f32) -> Option<f32> {
        let filtered = self.aa_lp.process_sample(sample);
        self.phase += 1;
        if self.phase >= self.factor {
            self.phase = 0;
            Some(self.hp.process_sample(filtered))
        } else {
            None
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.phase = 0;
        self.aa_lp.reset();
        self.hp.reset();
    }
}

/// Compute RMS and peak sample magnitude of a slice (0 alloc).
#[inline]
pub fn signal_level(buf: &[f32]) -> (f32, f32) {
    if buf.is_empty() {
        return (0.0, 0.0);
    }
    let mut sum_sq = 0.0_f64;
    let mut peak = 0.0_f32;
    for &v in buf {
        let a = v.abs();
        if a > peak {
            peak = a;
        }
        let vd = v as f64;
        sum_sq += vd * vd;
    }
    let rms = (sum_sq / buf.len() as f64).sqrt() as f32;
    (rms, peak)
}
