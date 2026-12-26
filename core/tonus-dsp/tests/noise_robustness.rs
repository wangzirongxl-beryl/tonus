//! Wave 1 noise robustness tests (`#3308`):
//! - Stationary-noise deadlock fixed (`E2` locks in `-40 dBFS` white & pink noise)
//! - Uncapped adaptive `env_floor` tracks `-36 dBFS` stationary noise with 0 false locks
//! - Quiet-room soft nylon `A2` at `-54 dBFS` locks cleanly under default gate
//! - Explicit user `noise_gate_rms > 0.0041` slider still overrides the adaptive floor

use std::f64::consts::PI;
use tonus_dsp::pipeline::{RuntimeConfig, TonusPipeline, SIGNAL_PITCH};

struct Lcg(u64);

impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 32) as u32
    }
    fn next_signed(&mut self) -> f64 {
        (self.next_u32() as f64 / u32::MAX as f64) * 2.0 - 1.0
    }
    fn next_gauss(&mut self) -> f64 {
        // Sum of 6 uniform samples scaled to unit variance (deterministic, stdlib-only)
        let mut s = 0.0;
        for _ in 0..6 {
            s += self.next_signed();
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

fn gen_white_unit(n: usize, seed: u64) -> Vec<f64> {
    let mut rng = Lcg(seed);
    let mut out: Vec<f64> = (0..n).map(|_| rng.next_gauss()).collect();
    let rms = (out.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt().max(1e-12);
    for v in &mut out {
        *v /= rms;
    }
    out
}

fn gen_pluck(sr: u32, n: usize, f0: f64, rms_db: f64, start_s: f64) -> Vec<f64> {
    let mut out = vec![0.0_f64; n];
    let i0 = (start_s * sr as f64).round() as usize;
    let amps = [0.75, 1.0, 0.65, 0.42, 0.28, 0.18, 0.12];
    for (i, slot) in out.iter_mut().enumerate().skip(i0) {
        let dt = (i - i0) as f64 / sr as f64;
        let atk = (dt / 0.005).min(1.0);
        let mut s = 0.0;
        for (hi, &a) in amps.iter().enumerate() {
            let h = (hi + 1) as f64;
            s += a * (-dt * 0.5 * (1.0 + 0.1 * hi as f64)).exp() * (2.0 * PI * f0 * h * dt).sin();
        }
        *slot = atk * s;
    }
    let w0 = (i0 + (0.02 * sr as f64) as usize).min(n);
    let w1 = (i0 + (0.32 * sr as f64) as usize).clamp(w0 + 1, n);
    let seg_rms = (out[w0..w1].iter().map(|v| v * v).sum::<f64>() / (w1 - w0) as f64).sqrt().max(1e-12);
    let scale = 10.0_f64.powf(rms_db / 20.0) / seg_rms;
    for v in &mut out {
        *v *= scale;
    }
    out
}

#[test]
fn e2_locks_in_minus_40db_white_and_pink_noise_at_12db_and_6db_snr() {
    let sr = 48_000u32;
    let n = sr as usize * 2;
    let f_e2 = 82.4069;
    let noise_db = -40.0;
    let noise_gain = 10.0_f64.powf(noise_db / 20.0);

    for (label, noise) in [
        ("white", gen_white_unit(n, 101)),
        ("pink", gen_pink_unit(n, 202)),
    ] {
        for snr_db in [12.0, 6.0] {
            let tone = gen_pluck(sr, n, f_e2, noise_db + snr_db, 0.5);
            let mix: Vec<f32> = tone
                .iter()
                .zip(noise.iter())
                .map(|(&t, &nz)| (t + nz * noise_gain).clamp(-1.0, 1.0) as f32)
                .collect();

            let mut pipe = TonusPipeline::new(sr).unwrap();
            let mut cfg = RuntimeConfig::default();
            cfg.sound_enabled = false;
            pipe.set_config(cfg);

            let mut locked_hops = 0usize;
            for chunk in mix.chunks_exact(512) {
                let f = pipe.process_block(chunk, None);
                if f.signal_state == SIGNAL_PITCH && f.frequency_hz > 0.0 {
                    let err_c = (1200.0 * (f.frequency_hz as f64 / f_e2).log2()).abs();
                    assert!(err_c < 25.0, "{label} snr={snr_db}dB bad pitch err {err_c:.2}c");
                    locked_hops += 1;
                }
            }
            assert!(
                locked_hops >= 40,
                "{label} snr={snr_db}dB deadlocked: only {locked_hops} locked blocks"
            );
        }
    }
}

#[test]
fn env_floor_adapts_above_old_42db_cap_without_false_locks() {
    let sr = 48_000u32;
    let n = sr as usize * 2;
    let noise_gain = 10.0_f64.powf(-36.0 / 20.0);
    let mix: Vec<f32> = gen_pink_unit(n, 303)
        .into_iter()
        .map(|nz| (nz * noise_gain).clamp(-1.0, 1.0) as f32)
        .collect();

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    let mut false_locks = 0usize;
    for chunk in mix.chunks_exact(512) {
        let f = pipe.process_block(chunk, None);
        if f.signal_state == SIGNAL_PITCH {
            false_locks += 1;
        }
    }
    let nf_db = 20.0 * (pipe.debug_info().noise_floor_rms as f64).max(1e-6).log10();
    assert_eq!(false_locks, 0, "expected 0 false locks in -36 dBFS pink noise");
    assert!(
        nf_db > -40.5,
        "env_floor stayed capped below -36 dBFS room floor: {nf_db:.2} dBFS"
    );
}

#[test]
fn quiet_nylon_a2_locks_at_minus_54db_and_slider_override_is_honored() {
    let sr = 48_000u32;
    let n = sr as usize * 2;
    let f_a2 = 110.0;
    let tone = gen_pluck(sr, n, f_a2, -54.0, 0.3);
    let noise = gen_pink_unit(n, 404);
    let ng = 10.0_f64.powf(-75.0 / 20.0);
    let mix: Vec<f32> = tone
        .iter()
        .zip(noise.iter())
        .map(|(&t, &nz)| (t + nz * ng).clamp(-1.0, 1.0) as f32)
        .collect();

    // Default noise_gate_rms (0.0040) delegates to adaptive floor -> locks cleanly.
    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.string_material = 1;
    cfg.sound_enabled = false;
    pipe.set_config(cfg);
    let mut locked = 0usize;
    for chunk in mix.chunks_exact(512) {
        let f = pipe.process_block(chunk, None);
        if f.signal_state == SIGNAL_PITCH {
            let err_c = (1200.0 * (f.frequency_hz as f64 / f_a2).log2()).abs();
            assert!(err_c < 2.0, "quiet nylon A2 err={err_c:.2}c");
            locked += 1;
        }
    }
    assert!(locked >= 30, "expected quiet -54 dBFS nylon A2 lock, got {locked} blocks");

    // Explicit slider override (> 0.0041, e.g. 0.010 = -40 dBFS) gates out the -54 dBFS pluck.
    let mut pipe2 = TonusPipeline::new(sr).unwrap();
    cfg.noise_gate_rms = 0.010;
    pipe2.set_config(cfg);
    let mut locked2 = 0usize;
    for chunk in mix.chunks_exact(512) {
        let f = pipe2.process_block(chunk, None);
        if f.signal_state == SIGNAL_PITCH {
            locked2 += 1;
        }
    }
    assert_eq!(locked2, 0, "explicit noise_gate_rms=0.010 must gate out -54 dBFS pluck");
}

#[test]
fn env_floor_recovers_downward_from_noisy_room_to_quiet_nylon_pluck() {
    let sr = 48_000u32;
    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.string_material = 1;
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    // 1. Adapt upward in -36 dBFS pink noise (2.0 s).
    let loud_gain = 10.0_f64.powf(-36.0 / 20.0);
    let loud: Vec<f32> = gen_pink_unit(sr as usize * 2, 505)
        .into_iter()
        .map(|z| (z * loud_gain).clamp(-1.0, 1.0) as f32)
        .collect();
    for chunk in loud.chunks_exact(512) {
        let _ = pipe.process_block(chunk, None);
    }
    let nf_loud_db = 20.0 * (pipe.debug_info().noise_floor_rms as f64).max(1e-6).log10();
    assert!(nf_loud_db > -40.5, "expected elevated floor after -36 dBFS noise, got {nf_loud_db:.2} dBFS");

    // 2. Room quiets down to -75 dBFS for 4.0 s (> 3.2 s min-stats window).
    let quiet_gain = 10.0_f64.powf(-75.0 / 20.0);
    let quiet: Vec<f32> = gen_pink_unit(sr as usize * 4, 506)
        .into_iter()
        .map(|z| (z * quiet_gain).clamp(-1.0, 1.0) as f32)
        .collect();
    for chunk in quiet.chunks_exact(512) {
        let _ = pipe.process_block(chunk, None);
    }
    let nf_quiet_db = 20.0 * (pipe.debug_info().noise_floor_rms as f64).max(1e-6).log10();
    assert!(nf_quiet_db < -60.0, "noise floor failed to recover downward: {nf_quiet_db:.2} dBFS");

    // 3. Soft -52 dBFS nylon A2 pluck must lock cleanly on the SAME pipeline instance.
    let n_pluck = sr as usize * 2;
    let tone = gen_pluck(sr, n_pluck, 110.0, -52.0, 0.3);
    let tail_noise = gen_pink_unit(n_pluck, 507);
    let mix: Vec<f32> = tone
        .iter()
        .zip(tail_noise.iter())
        .map(|(&t, &z)| (t + z * quiet_gain).clamp(-1.0, 1.0) as f32)
        .collect();
    let mut locked = 0usize;
    for chunk in mix.chunks_exact(512) {
        let f = pipe.process_block(chunk, None);
        if f.signal_state == SIGNAL_PITCH && (1200.0 * (f.frequency_hz as f64 / 110.0).log2()).abs() < 2.0 {
            locked += 1;
        }
    }
    assert!(locked >= 30, "expected quiet -52 dBFS nylon lock after room quieted, got {locked} blocks");
}
