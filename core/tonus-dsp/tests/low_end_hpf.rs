//! Wave 2 low-end phone-mic HPF + pink-noise tests (`#3308`):
//! - Bass `A0` (27.5 Hz) & `B0` (30.87 Hz) lock under 4th-order 120/150 Hz HPF + -46 dBFS pink noise
//! - 8-string guitar `E1` (41.2 Hz) & `F#1` (46.25 Hz) lock via dual-band L3 fusion under 120/150 Hz HPF + -46 dBFS pink noise

use std::f64::consts::PI;
use tonus_dsp::biquad::Butterworth4;
use tonus_dsp::pipeline::{RuntimeConfig, TonusPipeline, MAX_STRINGS, SIGNAL_PITCH};

struct Lcg(u64);

impl Lcg {
    fn next_gauss(&mut self) -> f64 {
        let mut s = 0.0;
        for _ in 0..6 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            s += ((self.0 >> 32) as u32 as f64 / u32::MAX as f64) * 2.0 - 1.0;
        }
        s * (0.5_f64).sqrt()
    }
}

fn gen_pink_unit(n: usize, seed: u64) -> Vec<f64> {
    let mut rng = Lcg(seed);
    let (mut b0, mut b1, mut b2, mut b3, mut b4, mut b5, mut b6) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut out = vec![0.0_f64; n];
    for slot in &mut out {
        let w = rng.next_gauss();
        b0 = 0.99886 * b0 + w * 0.0555179;
        b1 = 0.99332 * b1 + w * 0.0750759;
        b2 = 0.96900 * b2 + w * 0.1538520;
        b3 = 0.86650 * b3 + w * 0.3104856;
        b4 = 0.55000 * b4 + w * 0.5329522;
        b5 = -0.7616 * b5 - w * 0.0168980;
        *slot = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362;
        b6 = w * 0.115926;
    }
    let rms = (out.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt().max(1e-12);
    for v in &mut out {
        *v /= rms;
    }
    out
}

fn make_hpf_pink_pluck(sr: u32, f0: f64, hpf_hz: f64, seed: u64) -> Vec<f32> {
    let n = sr as usize * 2;
    let i0 = (0.4 * sr as f64) as usize;
    let harms = [0.8, 1.0, 0.8, 0.7, 0.6, 0.5, 0.4, 0.32, 0.25, 0.2];
    let mut sig = vec![0.0_f64; n];
    for (i, slot) in sig.iter_mut().enumerate().skip(i0) {
        let dt = (i - i0) as f64 / sr as f64;
        let atk = (dt / 0.005).min(1.0);
        let mut s = 0.0;
        for (hi, &a) in harms.iter().enumerate() {
            let h = (hi + 1) as f64;
            s += a * (-dt * 0.55 * (1.0 + 0.12 * hi as f64)).exp() * (2.0 * PI * f0 * h * dt).sin();
        }
        *slot = atk * s;
    }
    let w0 = i0 + (0.02 * sr as f64) as usize;
    let w1 = i0 + (0.32 * sr as f64) as usize;
    let seg_rms = (sig[w0..w1].iter().map(|v| v * v).sum::<f64>() / (w1 - w0) as f64).sqrt().max(1e-12);
    let scale = 10.0_f64.powf(-18.0 / 20.0) / seg_rms;
    let mut hpf = Butterworth4::highpass(sr as f64, hpf_hz);
    let pink = gen_pink_unit(n, seed);
    let ng = 10.0_f64.powf(-46.0 / 20.0);
    sig.iter()
        .zip(pink.iter())
        .map(|(&s, &nz)| {
            let y = hpf.process_sample((s * scale) as f32) as f64;
            (y + nz * ng).clamp(-1.0, 1.0) as f32
        })
        .collect()
}

#[test]
fn low_end_bass_and_8str_guitar_lock_under_phone_hpf_plus_pink_noise() {
    let sr = 48_000u32;
    let cases: &[(&str, u8, &[i32], f64, f64, u64)] = &[
        ("A0 HPF120", 1, &[21, 28, 33, 38, 43], 27.5, 120.0, 701),
        ("A0 HPF150", 1, &[21, 28, 33, 38, 43], 27.5, 150.0, 702),
        ("B0 HPF150", 1, &[23, 28, 33, 38, 43], 30.8677, 150.0, 703),
        ("E1 8str HPF120", 0, &[28, 35, 40, 45, 50, 55, 59, 64], 41.2034, 120.0, 704),
        ("E1 8str HPF150", 0, &[28, 35, 40, 45, 50, 55, 59, 64], 41.2034, 150.0, 705),
        ("F#1 8str HPF150", 0, &[30, 35, 40, 45, 50, 55, 59, 64], 46.2493, 150.0, 706),
    ];

    for &(label, inst, midis, f0, hpf_hz, seed) in cases {
        let wav = make_hpf_pink_pluck(sr, f0, hpf_hz, seed);
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        cfg.instrument = inst;
        cfg.num_strings = midis.len() as u8;
        cfg.string_midis = [0; MAX_STRINGS];
        cfg.string_midis[..midis.len()].copy_from_slice(midis);
        pipe.set_config(cfg);

        let mut errs_sq = 0.0_f64;
        let mut n_steady = 0usize;
        let mut oct_errs = 0usize;
        for (bi, chunk) in wav.chunks_exact(512).enumerate() {
            let f = pipe.process_block(chunk, None);
            let t_s = ((bi + 1) * 512) as f64 / sr as f64;
            if f.signal_state == SIGNAL_PITCH && f.frequency_hz > 0.0 {
                let err_c = 1200.0 * (f.frequency_hz as f64 / f0).log2();
                if err_c.abs() > 600.0 {
                    oct_errs += 1;
                }
                if t_s >= 0.75 && !f.decay_frozen {
                    errs_sq += err_c * err_c;
                    n_steady += 1;
                }
            }
        }
        assert_eq!(oct_errs, 0, "{label}: unexpected octave error");
        assert!(n_steady >= 60, "{label}: expected >= 60 locked steady blocks, got {n_steady}");
        let rmse = (errs_sq / n_steady as f64).sqrt();
        assert!(rmse <= 1.5, "{label}: RMSE {rmse:.3}c > 1.5c");
    }
}
