//! Comprehensive regression tests for `#2766` GuitarTuna-grade pitch stability,
//! `dt`-invariance, weak-H1 harmonic recovery, peg-turn tracking, soft re-plucks,
//! capture-underrun resilience (`process_synth_only`), and sharp-E note naming.

use std::f64::consts::PI;
use tonus_dsp::pipeline::{RuntimeConfig, TonusPipeline};

const TWO_PI: f64 = 2.0 * PI;

struct XorShift64(u64);

impl XorShift64 {
    fn next_f64(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x as f64) / (u64::MAX as f64)
    }

    fn gauss(&mut self, sigma: f64) -> f64 {
        let u1 = self.next_f64().max(1e-12);
        let u2 = self.next_f64();
        sigma * (-2.0 * u1.ln()).sqrt() * (TWO_PI * u2).cos()
    }
}

fn synth_decaying(
    sr: u32,
    dur_s: f64,
    f0: f64,
    harms: &[(usize, f64, f64)],
    b: f64,
    pluck_bend_cents: f64,
    beat_hz: f64,
    noise_dbfs: f64,
    hum_60_dbfs: f64,
    gain: f64,
    seed: u64,
) -> Vec<f32> {
    let n = (sr as f64 * dur_s).round() as usize;
    let mut out = Vec::with_capacity(n);
    let mut phases = vec![0.0_f64; harms.len()];
    let mut rng = XorShift64(seed);
    let noise_sigma = 10.0_f64.powf(noise_dbfs / 20.0);
    let hum_amp = 10.0_f64.powf(hum_60_dbfs / 20.0) * 2.0_f64.sqrt();
    let sr_f = sr as f64;

    for i in 0..n {
        let t = i as f64 / sr_f;
        let bend = pluck_bend_cents * (-t / 0.030).exp();
        let ratio = 2.0_f64.powf(bend / 1200.0);
        let atk = (t / 0.006).min(1.0);
        let beat = if beat_hz > 0.0 {
            1.0 + 0.15 * (TWO_PI * beat_hz * t).sin()
        } else {
            1.0
        };
        let mut acc = 0.0;
        for (idx, &(h, amp, tau)) in harms.iter().enumerate() {
            let fn_hz = (h as f64) * f0 * (1.0 + b * (h * h) as f64).sqrt() * ratio;
            if fn_hz >= sr_f * 0.48 {
                continue;
            }
            phases[idx] += TWO_PI * fn_hz / sr_f;
            acc += amp * (-t / tau).exp() * phases[idx].sin();
        }
        let s = gain * atk * beat * acc + rng.gauss(noise_sigma) + hum_amp * (TWO_PI * 60.0 * t).sin();
        out.push(s.clamp(-1.0, 1.0) as f32);
    }
    out
}

fn run_blocks(pipe: &mut TonusPipeline, samples: &[f32], block: usize, sr: u32) -> (u32, Option<f64>, Vec<(f64, f64)>) {
    let mut pos = 0;
    let mut prev_locked = false;
    let mut lock_count = 0u32;
    let mut first_lock_ms = None;
    let mut readings = Vec::new();
    while pos + block <= samples.len() {
        let frame = pipe.process_block(&samples[pos..pos + block], None);
        pos += block;
        let t_ms = (pos as f64 / sr as f64) * 1000.0;
        let locked = frame.signal_state == 5 && frame.frequency_hz > 0.0;
        if locked && !prev_locked {
            lock_count += 1;
            if first_lock_ms.is_none() {
                first_lock_ms = Some(t_ms);
            }
        }
        prev_locked = locked;
        if locked && t_ms >= 250.0 {
            readings.push((t_ms, frame.frequency_hz as f64));
        }
    }
    (lock_count, first_lock_ms, readings)
}

#[test]
fn six_decaying_strings_rock_steady() {
    let sr = 48_000u32;
    let strings = [
        ("E2", 82.4069),
        ("A2", 110.0),
        ("D3", 146.8324),
        ("G3", 195.9977),
        ("B3", 246.9417),
        ("E4", 329.6276),
    ];
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1), (5, 0.3, 0.85)];

    for (idx, (name, f0)) in strings.iter().enumerate() {
        let wav = synth_decaying(sr, 4.0, *f0, &harms, 1.8e-4, 18.0, 0.5, -46.0, -50.0, 0.35, 100 + idx as u64);
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        pipe.set_config(cfg);

        let (locks, first_ms, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert_eq!(locks, 1, "{name}: expected exactly 1 lock (no sawtooth re-lock), got {locks}");
        assert!(first_ms.is_some(), "{name}: expected lock");
        assert!(!readings.is_empty(), "{name}: expected readings after 250 ms");

        let errs: Vec<f64> = readings.iter().map(|(_, f)| 1200.0 * (f / f0).log2()).collect();
        let min_e = errs.iter().cloned().fold(f64::INFINITY, f64::min);
        let max_e = errs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let spread = max_e - min_e;
        let jumps = errs.iter().filter(|e| e.abs() > 50.0).count();
        assert_eq!(jumps, 0, "{name}: octave/hum jumps detected (min={min_e:+.2}c max={max_e:+.2}c)");
        assert!(spread <= 2.5, "{name}: spread {spread:.2}c > 2.5c (min={min_e:+.2}c max={max_e:+.2}c)");
    }
}

#[test]
fn weak_h1_e2_and_bass_b0_with_noise_and_hum() {
    let sr = 48_000u32;
    let weak_harms = [(1, 0.1259, 2.8), (2, 1.0, 2.4), (3, 0.72, 1.9), (4, 0.45, 1.5), (5, 0.28, 1.2)];

    // 1. Weak-H1 E2 (guitar)
    {
        let f0 = 82.4069;
        let wav = synth_decaying(sr, 4.0, f0, &weak_harms, 1.8e-4, 12.0, 0.5, -46.0, -50.0, 0.35, 701);
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        pipe.set_config(cfg);
        let (locks, _, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert_eq!(locks, 1, "weak-H1 E2: expected 1 lock, got {locks}");
        let mut errs: Vec<f64> = readings.iter().map(|(_, f)| 1200.0 * (f / f0).log2()).collect();
        errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let spread = errs.last().unwrap() - errs.first().unwrap();
        let med = errs[errs.len() / 2];
        assert!(med.abs() <= 1.5, "weak-H1 E2 median {med:+.2}c");
        assert!(spread <= 2.0, "weak-H1 E2 spread {spread:.2}c > 2.0c");
    }

    // 2. Weak-H1 bass B0 (30.8677 Hz)
    {
        let f0 = 30.8677;
        let wav = synth_decaying(sr, 4.0, f0, &weak_harms, 1.8e-4, 8.0, 0.5, -46.0, -50.0, 0.35, 702);
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.instrument = 1;
        cfg.sound_enabled = false;
        cfg.num_strings = 5;
        cfg.string_midis = [23, 28, 33, 38, 43, 0, 0, 0, 0, 0, 0, 0];
        pipe.set_config(cfg);
        let (locks, _, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert_eq!(locks, 1, "weak-H1 B0: expected 1 lock, got {locks}");
        assert!(!readings.is_empty(), "weak-H1 B0: no readings");
        let mut errs: Vec<f64> = readings.iter().map(|(_, f)| 1200.0 * (f / f0).log2()).collect();
        errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let spread = errs.last().unwrap() - errs.first().unwrap();
        let med = errs[errs.len() / 2];
        assert!(med.abs() <= 1.5, "weak-H1 B0 median {med:+.2}c");
        assert!(spread <= 2.0, "weak-H1 B0 spread {spread:.2}c > 2.0c");
    }
}

#[test]
fn dt_invariance_across_web_apple_cli_blocks() {
    let sr = 48_000u32;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1), (5, 0.3, 0.85)];
    for (seed, f0) in [(901u64, 82.4069), (902u64, 110.0)] {
        let wav = synth_decaying(sr, 3.0, f0, &harms, 1.8e-4, 14.0, 0.5, -46.0, -50.0, 0.35, seed);
        let mut lock_times = Vec::new();
        let mut medians = Vec::new();
        for block in [128usize, 512, 960] {
            let mut pipe = TonusPipeline::new(sr).unwrap();
            let mut cfg = RuntimeConfig::default();
            cfg.sound_enabled = false;
            pipe.set_config(cfg);
            let (locks, first_ms, readings) = run_blocks(&mut pipe, &wav, block, sr);
            assert_eq!(locks, 1, "block={block}: expected 1 lock (0 false decays), got {locks}");
            lock_times.push(first_ms.unwrap());
            let mut freqs: Vec<f64> = readings.iter().map(|(_, f)| *f).collect();
            freqs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            medians.push(freqs[freqs.len() / 2]);
        }
        let max_dt = lock_times.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            - lock_times.iter().cloned().fold(f64::INFINITY, f64::min);
        assert!(max_dt <= 20.0, "lock time delta {max_dt:.2} ms > 20 ms ({lock_times:?})");
        let max_cents = 1200.0 * (medians.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
            / medians.iter().cloned().fold(f64::INFINITY, f64::min))
            .log2();
        assert!(max_cents < 0.5, "steady-state delta {max_cents:.3}c >= 0.5c ({medians:?})");
    }
}

#[test]
fn peg_turn_tracks_fast_when_strong() {
    let sr = 48_000u32;
    let f0 = 110.0;
    let total_s = 1.6;
    let n = (sr as f64 * total_s) as usize;
    let mut wav = Vec::with_capacity(n);
    let mut phase = 0.0_f64;
    let sr_f = sr as f64;
    for i in 0..n {
        let t = i as f64 / sr_f;
        let cents = if t < 0.6 {
            0.0
        } else if t < 1.0 {
            20.0 * ((t - 0.6) / 0.4)
        } else {
            20.0
        };
        let f_inst = f0 * 2.0_f64.powf(cents / 1200.0);
        phase += TWO_PI * f_inst / sr_f;
        // Keep env_rms >= 0.45 * peak_rms throughout peg turn
        let env = 0.35 * (t / 0.006).min(1.0) * (1.0 - 0.25 * (t / total_s));
        let s = env * (0.55 * phase.sin() + 0.85 * (2.0 * phase).sin() + 0.5 * (3.0 * phase).sin());
        wav.push(s.clamp(-1.0, 1.0) as f32);
    }

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    let block = 960usize;
    let mut pos = 0;
    let mut settled_at_ms = None;
    let mut final_cents = 0.0_f64;
    while pos + block <= wav.len() {
        let frame = pipe.process_block(&wav[pos..pos + block], None);
        pos += block;
        let t_ms = (pos as f64 / sr_f) * 1000.0;
        if frame.signal_state == 5 && frame.frequency_hz > 0.0 {
            let err_from_20 = (1200.0 * (frame.frequency_hz as f64 / f0).log2() - 20.0).abs();
            if t_ms >= 1000.0 && settled_at_ms.is_none() && err_from_20 <= 3.0 {
                settled_at_ms = Some(t_ms - 1000.0);
            }
            final_cents = 1200.0 * (frame.frequency_hz as f64 / f0).log2();
        }
    }
    let dt = settled_at_ms.expect("expected peg turn to settle within +-3c of +20c");
    assert!(dt < 200.0, "peg turn took {dt:.1} ms >= 200 ms (final={final_cents:+.2}c)");
}

#[test]
fn soft_repluck_clean_reset_and_settle() {
    let sr = 48_000u32;
    let f1 = 82.4069;
    let f2 = 82.4069 * 2.0_f64.powf(8.0 / 1200.0); // soft re-pluck tuned +8c higher
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1)];
    let first = synth_decaying(sr, 1.6, f1, &harms, 1.8e-4, 15.0, 0.0, -48.0, -52.0, 0.22, 301);
    let tail_rms_est = {
        let slice = &first[first.len() - 4800..];
        (slice.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / slice.len() as f64).sqrt()
    };
    // Soft re-pluck at 2.4x previous slow RMS with +18c attack bend
    let gain2 = tail_rms_est * 2.4 * 2.0_f64.sqrt();
    let second = synth_decaying(sr, 1.5, f2, &harms, 1.8e-4, 18.0, 0.0, -48.0, -52.0, gain2, 302);
    let mut combined = first;
    combined.extend_from_slice(&second);

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    let block = 960usize;
    let mut pos = 0;
    let mut after_repluck_errs = Vec::new();
    while pos + block <= combined.len() {
        let frame = pipe.process_block(&combined[pos..pos + block], None);
        pos += block;
        let t_s = pos as f64 / sr as f64;
        if t_s >= 2.0 && frame.signal_state == 5 && frame.frequency_hz > 0.0 {
            after_repluck_errs.push(1200.0 * (frame.frequency_hz as f64 / f2).log2());
        }
    }
    assert!(!after_repluck_errs.is_empty(), "expected settled readings after soft re-pluck");
    let last_err = after_repluck_errs.last().copied().unwrap().abs();
    assert!(last_err <= 2.0, "soft re-pluck settled err {last_err:.2}c > 2.0c ({after_repluck_errs:?})");
}

#[test]
fn process_synth_only_underrun_resilience() {
    let sr = 48_000u32;
    let f0 = 110.0;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4)];
    let wav = synth_decaying(sr, 1.5, f0, &harms, 1.5e-4, 0.0, 0.0, -50.0, -54.0, 0.35, 501);

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    let block = 512usize;
    let mut pos = 0;
    let mut locked_frame = None;
    while pos + block <= sr as usize / 2 {
        let f = pipe.process_block(&wav[pos..pos + block], None);
        pos += block;
        if f.signal_state == 5 && f.frequency_hz > 0.0 {
            locked_frame = Some(f);
        }
    }
    let before = locked_frame.expect("expected lock before simulated underrun");

    pipe.metro_transport(0); // start metronome
    pipe.trigger_pluck(220.0, 0);

    let mut synth = [0.0f32; 512];
    let mut synth_energy = 0.0f32;
    for _ in 0..8 {
        let f = pipe.process_synth_only(512, Some(&mut synth));
        assert_eq!(f.signal_state, 5, "underrun must preserve lock state");
        assert!((f.frequency_hz - before.frequency_hz).abs() < 1e-4, "underrun must not mutate pitch");
        assert_eq!(f.matched_string_index, before.matched_string_index);
        synth_energy += synth.iter().map(|s| s.abs()).sum::<f32>();
    }
    assert!(synth_energy > 0.5, "process_synth_only must keep rendering synth/metronome");

    // Resume normal mic blocks and confirm smooth continuation
    let resumed = pipe.process_block(&wav[pos..pos + block], Some(&mut synth));
    assert_eq!(resumed.signal_state, 5);
    assert!((1200.0 * (resumed.frequency_hz as f64 / f0).log2()).abs() < 2.0);
}

#[test]
fn sharp_e_never_displays_d_sharp() {
    let sr = 48_000u32;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1)];
    let cases = [
        ("E2", 82.4069, 40i32, 0i32),
        ("E4", 329.6276, 64i32, 5i32),
    ];

    for (name, base_hz, base_midi, expected_str_idx) in cases {
        for cents_off in [30.0f64, 60.0, 90.0] {
            let f0 = base_hz * 2.0_f64.powf(cents_off / 1200.0);
            let wav = synth_decaying(sr, 1.5, f0, &harms, 1.8e-4, 0.0, 0.0, -46.0, -50.0, 0.35, 800 + cents_off as u64);

            // Guitar Standard auto mode
            let mut g_pipe = TonusPipeline::new(sr).unwrap();
            let mut g_cfg = RuntimeConfig::default();
            g_cfg.sound_enabled = false;
            g_pipe.set_config(g_cfg);
            let mut last_g = None;
            for chunk in wav.chunks_exact(960) {
                let f = g_pipe.process_block(chunk, None);
                if f.signal_state == 5 && f.frequency_hz > 0.0 {
                    assert_ne!(f.detected_midi.rem_euclid(12), 3, "guitar {name}+{cents_off}c emitted D#!");
                    last_g = Some(f);
                }
            }
            let gf = last_g.expect("expected lock in guitar mode");
            assert_eq!(gf.matched_string_index, expected_str_idx, "guitar {name}+{cents_off}c matched wrong string");
            assert!(gf.cents > 0.0, "guitar {name}+{cents_off}c cents must be sharp (+), got {}", gf.cents);
            assert_eq!(gf.direction, 2, "guitar {name}+{cents_off}c direction must be high (2)");
            let expected_midi = if cents_off > 50.0 { base_midi + 1 } else { base_midi };
            assert_eq!(gf.detected_midi, expected_midi, "guitar {name}+{cents_off}c wrong detected_midi");

            // Chromatic mode
            let mut c_pipe = TonusPipeline::new(sr).unwrap();
            let mut c_cfg = RuntimeConfig::default();
            c_cfg.instrument = 3;
            c_cfg.sound_enabled = false;
            c_pipe.set_config(c_cfg);
            let mut last_c = None;
            for chunk in wav.chunks_exact(960) {
                let f = c_pipe.process_block(chunk, None);
                if f.signal_state == 5 && f.frequency_hz > 0.0 {
                    assert_ne!(f.detected_midi.rem_euclid(12), 3, "chromatic {name}+{cents_off}c emitted D#!");
                    last_c = Some(f);
                }
            }
            let cf = last_c.expect("expected lock in chromatic mode");
            assert_eq!(cf.matched_string_index, -1);
            assert_eq!(cf.detected_midi, expected_midi, "chromatic {name}+{cents_off}c wrong detected_midi");
        }
    }
}

#[test]
fn sympathetic_lower_strings_never_collapse_pitch() {
    let sr = 48_000u32;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1), (5, 0.3, 0.85)];
    let cases = [
        ("E4+sympE2@-24dB", 329.6276, 82.4069),
        ("D3+sympA2@-24dB", 146.8324, 110.0),
        ("E4+sympE3@-24dB", 329.6276, 164.8138),
    ];

    for (idx, (label, f0, symp_hz)) in cases.iter().enumerate() {
        let mut wav = synth_decaying(sr, 2.0, *f0, &harms, 1.5e-4, 8.0, 0.0, -52.0, -60.0, 0.35, 1200 + idx as u64);
        let symp_amp = 0.35 * 10.0_f64.powf(-24.0 / 20.0);
        for (i, sample) in wav.iter_mut().enumerate() {
            let t = i as f64 / sr as f64;
            let symp = symp_amp * (TWO_PI * symp_hz * t).sin();
            *sample = (*sample as f64 + symp).clamp(-1.0, 1.0) as f32;
        }

        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        pipe.set_config(cfg);
        let (_, _, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert!(!readings.is_empty(), "{label}: expected pitch lock");
        let errs: Vec<f64> = readings.iter().map(|(_, f)| 1200.0 * (f / f0).log2()).collect();
        let max_abs = errs.iter().map(|e| e.abs()).fold(0.0_f64, f64::max);
        assert!(max_abs < 20.0, "{label}: sub-octave collapse detected (max |err| = {max_abs:.2}c, errs={errs:?})");
    }
}

#[test]
fn a2_plus_60hz_hum_never_collapses_to_55hz() {
    let sr = 48_000u32;
    let f0 = 110.0;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1), (5, 0.3, 0.85)];
    let mut wav = synth_decaying(sr, 2.5, f0, &harms, 1.5e-4, 8.0, 0.0, -52.0, -80.0, 0.35, 1301);
    let hum_amp = 0.35 * 10.0_f64.powf(-24.0 / 20.0);
    for (i, sample) in wav.iter_mut().enumerate() {
        let t = i as f64 / sr as f64;
        *sample = (*sample as f64 + hum_amp * (TWO_PI * 60.0 * t).sin()).clamp(-1.0, 1.0) as f32;
    }

    for (mode, instrument) in [("guitar", 0u8), ("chromatic", 3u8)] {
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.instrument = instrument;
        cfg.sound_enabled = false;
        pipe.set_config(cfg);
        let (_, _, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert!(!readings.is_empty(), "{mode}: expected lock on A2+60Hz hum");
        let max_abs = readings
            .iter()
            .map(|(_, f)| (1200.0 * (f / f0).log2()).abs())
            .fold(0.0_f64, f64::max);
        assert!(max_abs < 15.0, "{mode}: A2+60Hz collapsed (max |err| = {max_abs:.2}c)");
    }
}

#[test]
fn consecutive_e2_then_a2_transitions_cleanly() {
    let sr = 48_000u32;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4), (4, 0.5, 1.1)];
    let mut wav = synth_decaying(sr, 1.5, 82.4069, &harms, 1.5e-4, 12.0, 0.0, -50.0, -60.0, 0.35, 1401);
    let a2 = synth_decaying(sr, 1.5, 110.0, &harms, 1.5e-4, 12.0, 0.0, -50.0, -60.0, 0.32, 1402);
    wav.extend_from_slice(&a2);

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    let mut pos = 0usize;
    let block = 960usize;
    let mut saw_e2 = false;
    let mut settled_a2 = Vec::new();
    while pos + block <= wav.len() {
        let f = pipe.process_block(&wav[pos..pos + block], None);
        pos += block;
        let t_s = pos as f64 / sr as f64;
        if f.signal_state == 5 && f.frequency_hz > 0.0 {
            if t_s < 1.4 && (f.frequency_hz as f64 - 82.41).abs() < 2.0 {
                saw_e2 = true;
            }
            if t_s >= 2.1 {
                settled_a2.push(f);
            }
        }
    }
    assert!(saw_e2, "expected initial E2 lock");
    assert!(!settled_a2.is_empty(), "expected unfrozen A2 frames after consecutive pluck");
    let last = settled_a2.last().unwrap();
    assert!(!last.decay_frozen, "A2 must not stay decay-frozen on E2");
    assert_eq!(last.matched_string_index, 1, "expected match on A2 (string index 1), got {}", last.matched_string_index);
    let err = (1200.0 * (last.frequency_hz as f64 / 110.0).log2()).abs();
    assert!(err < 5.0, "expected settled A2 within 5c, got {err:.2}c ({} Hz)", last.frequency_hz);
}

#[test]
fn temperament_changes_target_frequency() {
    let sr = 48_000u32;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4)];
    let e4_hz = 329.6276; // MIDI 64 (E4)
    let wav = synth_decaying(sr, 1.0, e4_hz, &harms, 0.0, 0.0, 0.0, -56.0, -80.0, 0.35, 1501);

    let run_temp = |temp: u8| -> f32 {
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        cfg.temperament = temp;
        pipe.set_config(cfg);
        let mut last = 0.0;
        for chunk in wav.chunks_exact(960) {
            let f = pipe.process_block(chunk, None);
            if f.signal_state == 5 {
                last = f.target_frequency_hz;
            }
        }
        last
    };

    let et_target = run_temp(0);
    let just_target = run_temp(1);
    let sweetened_target = run_temp(4);
    assert!(et_target > 329.0 && et_target < 330.0);
    assert!((just_target - et_target).abs() > 0.2, "Just temperament must differ from ET: et={et_target} just={just_target}");
    assert!((sweetened_target - et_target).abs() > 0.1, "Sweetened temperament must differ from ET: et={et_target} sw={sweetened_target}");
}

#[test]
fn chime_blanking_suppresses_actions_and_reacquires() {
    let sr = 48_000u32;
    let harms = [(1, 0.55, 2.2), (2, 1.0, 1.8), (3, 0.75, 1.4)];
    let mut wav = synth_decaying(sr, 1.2, 110.0, &harms, 0.0, 0.0, 0.0, -56.0, -80.0, 0.35, 1601);
    // Append a clean D3 immediately after chime trigger period so stale ring would stay on A2
    wav.extend_from_slice(&synth_decaying(sr, 1.4, 146.8324, &harms, 0.0, 0.0, 0.0, -56.0, -80.0, 0.35, 1602));

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = true;
    cfg.route_is_speaker = true;
    cfg.chime_blank_ms = 600;
    pipe.set_config(cfg);

    let mut saw_a2_chime = false;
    let mut saw_d3_chime = false;
    let mut saw_blank_suppressed = false;
    let mut last_frame = None;
    let mut pos = 0usize;
    for chunk in wav.chunks_exact(960) {
        let f = pipe.process_block(chunk, None);
        pos += 960;
        let t_s = pos as f64 / sr as f64;
        if f.chime_triggered {
            if t_s < 1.2 {
                assert!(!saw_a2_chime, "chime must fire at most once while locked on A2");
                saw_a2_chime = true;
            } else {
                assert!(!saw_d3_chime, "chime must fire at most once while locked on D3");
                saw_d3_chime = true;
            }
        }
        if f.mic_blank_active {
            assert_eq!(f.signal_state, 2, "chime blank must emit MUTED (2) and suppress stale actions");
            assert_eq!(f.direction, 0, "chime blank must withdraw direction cues");
            assert!(!f.in_tune, "chime blank must withdraw in_tune state");
            assert!(!f.chime_triggered, "chime must never fire during blanking");
            assert_eq!(f.frequency_hz, 0.0, "chime blank must clear frequency");
            assert_eq!(f.matched_string_index, -1, "chime blank must clear target string");
            saw_blank_suppressed = true;
        }
        last_frame = Some(f);
    }
    assert!(saw_a2_chime, "expected chime to trigger on tuned A2");
    assert!(saw_blank_suppressed, "expected chime blanking window to suppress actions");
    let end = last_frame.unwrap();
    assert!((end.frequency_hz - 146.83).abs() < 2.0, "ring should have drained during blanking and re-acquired D3, got {} Hz", end.frequency_hz);
}

#[test]
fn b3_with_sympathetic_e2_full_harmonic_series_never_jumps() {
    let sr = 48_000u32;
    let b3 = 246.9417_f64;
    let e2 = 82.4069_f64;
    let b3_harms = [(1, 0.55, 2.0), (2, 1.0, 1.7), (3, 0.72, 1.3), (4, 0.45, 1.0), (5, 0.25, 0.8)];
    let b3_fast_harms = [(1, 0.55, 1.1), (2, 1.0, 0.9), (3, 0.72, 0.7), (4, 0.45, 0.55), (5, 0.25, 0.45)];
    let e2_harms = [(1, 0.55, 2.6), (2, 1.0, 2.2), (3, 0.75, 1.8), (4, 0.50, 1.5), (5, 0.30, 1.2)];

    let cases: &[(&str, &[(usize, f64, f64)], f64, f64, u64)] = &[
        ("B3+sympE2@-30dB", &b3_harms, -30.0, 2.5, 28121),
        ("B3+sympE2@-24dB", &b3_harms, -24.0, 2.5, 28122),
        ("B3_decay+sympE2@-30dB", &b3_fast_harms, -30.0, 2.8, 28123),
    ];

    for &(label, bh, symp_db, dur_s, seed) in cases {
        let mut wav = synth_decaying(sr, dur_s, b3, bh, 1.5e-4, 10.0, 0.0, -52.0, -60.0, 0.35, seed);
        let symp_gain = 0.35 * 10.0_f64.powf(symp_db / 20.0);
        let symp = synth_decaying(sr, dur_s, e2, &e2_harms, 1.8e-4, 0.0, 0.0, -90.0, -90.0, symp_gain, seed + 100);
        for (dst, s) in wav.iter_mut().zip(symp.iter()) {
            *dst = (*dst + *s).clamp(-1.0, 1.0);
        }

        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        pipe.set_config(cfg);
        let (locks, _, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert_eq!(locks, 1, "{label}: expected rock-steady single lock with zero drop/re-lock flicker, got {locks}");
        assert!(readings.len() >= 100, "{label}: expected continuous tracking coverage, got {} frames", readings.len());
        let max_abs = readings
            .iter()
            .map(|(_, f)| (1200.0 * (f / b3).log2()).abs())
            .fold(0.0_f64, f64::max);
        let jumps = readings
            .iter()
            .filter(|(_, f)| (1200.0 * (f / b3).log2()).abs() > 25.0)
            .count();
        println!("  {label}: locks={locks} n={} max|err|={max_abs:.2}c jumps={jumps}", readings.len());
        assert_eq!(jumps, 0, "{label}: jumped away from B3 (max |err|={max_abs:.2}c)");
        assert!(max_abs < 12.0, "{label}: drift too large ({max_abs:.2}c)");
    }
}

#[test]
fn b3_to_intentional_e2_pluck_switches_promptly() {
    let sr = 48_000u32;
    let b3 = 246.9417_f64;
    let e2 = 82.4069_f64;
    let harms = [(1, 0.55, 2.0), (2, 1.0, 1.7), (3, 0.75, 1.4), (4, 0.50, 1.1), (5, 0.30, 0.85)];

    let mut wav = synth_decaying(sr, 1.2, b3, &harms, 1.5e-4, 8.0, 0.0, -52.0, -60.0, 0.35, 28130);
    let e2_pluck = synth_decaying(sr, 1.4, e2, &harms, 1.8e-4, 10.0, 0.0, -52.0, -60.0, 0.35, 28131);
    let tail_start = (sr as f64 * 1.15) as usize;
    let mut combined = wav;
    let overlap_end = combined.len().min(tail_start + e2_pluck.len());
    for i in tail_start..overlap_end {
        combined[i] = (combined[i] * 0.35 + e2_pluck[i - tail_start]).clamp(-1.0, 1.0);
    }
    if tail_start + e2_pluck.len() > combined.len() {
        combined.extend_from_slice(&e2_pluck[(overlap_end - tail_start)..]);
    }
    wav = combined;

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    pipe.set_config(cfg);

    let block = 960usize;
    let mut pos = 0usize;
    let mut saw_b3 = false;
    let mut first_e2_ms: Option<f64> = None;
    let mut settled_e2 = Vec::new();
    while pos + block <= wav.len() {
        let f = pipe.process_block(&wav[pos..pos + block], None);
        pos += block;
        let t_ms = (pos as f64 / sr as f64) * 1000.0;
        if f.signal_state == 5 && f.frequency_hz > 0.0 {
            if t_ms < 1100.0 && (1200.0 * (f.frequency_hz as f64 / b3).log2()).abs() < 15.0 {
                saw_b3 = true;
            }
            if t_ms >= 1150.0 && (1200.0 * (f.frequency_hz as f64 / e2).log2()).abs() < 15.0 {
                if first_e2_ms.is_none() {
                    first_e2_ms = Some(t_ms - 1150.0);
                }
                if t_ms >= 1650.0 {
                    settled_e2.push(1200.0 * (f.frequency_hz as f64 / e2).log2());
                }
            }
        }
    }
    assert!(saw_b3, "expected initial B3 lock before E2 pluck");
    let switch_ms = first_e2_ms.expect("expected prompt switch to intentional E2 pluck");
    println!("  B3->E2 switch_ms={switch_ms:.1} ms, settled_n={}", settled_e2.len());
    assert!(switch_ms <= 300.0, "E2 switch took {switch_ms:.1} ms > 300 ms");
    assert!(!settled_e2.is_empty(), "expected steady E2 readings after switch");
    let max_e2_err = settled_e2.iter().map(|e| e.abs()).fold(0.0_f64, f64::max);
    assert!(max_e2_err < 10.0, "E2 settled error too large: {max_e2_err:.2}c");
}

#[test]
fn real_b3_with_sympathetic_e2_missing_fund_and_full_never_jumps() {
    let sr = 48_000u32;
    let b3 = 246.9417_f64;
    let e2 = 82.4069_f64;
    // Measured S2 B3 harmonic profile (H1 > H2 > H3 > H4)
    let real_b3_harms = [(1, 1.0, 1.4), (2, 0.42, 1.2), (3, 0.18, 0.9), (4, 0.06, 0.7)];
    let e2_full_harms = [(1, 0.55, 2.6), (2, 1.0, 2.2), (3, 0.75, 1.8), (4, 0.50, 1.5), (5, 0.30, 1.2)];
    let e2_missing_fund = [(1, 0.01, 2.6), (2, 1.0, 2.2), (3, 0.15, 1.8), (4, 0.043, 1.5)];
    let e2_only_h2 = [(1, 1.0, 2.2)];

    let cases: &[(&str, f64, &[(usize, f64, f64)], f64, f64, f64, u64)] = &[
        ("REAL_B3+E2full@-24dB", e2, &e2_full_harms, -24.0, 0.0, 3.0, 30611),
        ("REAL_B3+E2missFund@-18dB", e2, &e2_missing_fund, -18.0, 0.0, 3.0, 30612),
        ("REAL_B3+E2missFund@-14dB", e2, &e2_missing_fund, -14.0, 0.0, 3.0, 30613),
        ("REAL_B3+E2missFund@-12dB", e2, &e2_missing_fund, -12.0, 0.0, 3.0, 30614),
        ("REAL_B3+only164p8Hz@-16dB", 164.8138, &e2_only_h2, -16.0, 0.0, 3.0, 30615),
        ("REAL_B3+delayed_E2missFund@-12dB", e2, &e2_missing_fund, -12.0, 0.25, 3.0, 30616),
    ];

    for &(label, symp_hz, symp_harms, symp_db, delay_s, dur_s, seed) in cases {
        let mut wav = synth_decaying(sr, dur_s, b3, &real_b3_harms, 1.5e-4, 10.0, 0.0, -52.0, -60.0, 0.35, seed);
        let symp_gain = 0.35 * 10.0_f64.powf(symp_db / 20.0);
        let symp_dur = (dur_s - delay_s).max(0.2);
        let symp = synth_decaying(sr, symp_dur, symp_hz, symp_harms, 1.8e-4, 0.0, 0.0, -90.0, -90.0, symp_gain, seed + 100);
        let start = (delay_s * sr as f64) as usize;
        let fade_len = (0.08 * sr as f64) as usize;
        for (i, &s) in symp.iter().enumerate() {
            let idx = start + i;
            if idx >= wav.len() {
                break;
            }
            let ramp = if delay_s > 0.0 && i < fade_len {
                i as f64 / fade_len.max(1) as f64
            } else {
                1.0
            };
            wav[idx] = (wav[idx] + s * ramp as f32).clamp(-1.0, 1.0);
        }

        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        pipe.set_config(cfg);
        let (locks, _, readings) = run_blocks(&mut pipe, &wav, 960, sr);
        assert_eq!(locks, 1, "{label}: expected rock-steady single lock with zero drop/re-lock flicker, got {locks}");
        assert!(readings.len() >= 100, "{label}: expected continuous tracking coverage, got {} frames", readings.len());
        let max_abs = readings
            .iter()
            .map(|(_, f)| (1200.0 * (f / b3).log2()).abs())
            .fold(0.0_f64, f64::max);
        let jumps = readings
            .iter()
            .filter(|(_, f)| (1200.0 * (f / b3).log2()).abs() > 25.0)
            .count();
        println!("  {label}: locks={locks} n={} max|err|={max_abs:.2}c jumps={jumps}", readings.len());
        assert_eq!(jumps, 0, "{label}: jumped away from B3 (max |err|={max_abs:.2}c)");
        assert!(max_abs < 12.0, "{label}: drift too large ({max_abs:.2}c)");
    }
}

#[test]
fn chimed_mask_prevents_repeated_chime_and_blanking_on_repluck_of_tuned_string() {
    let sr = 48_000u32;
    let b3 = 246.9417_f64;
    let e4 = 329.6276_f64;
    let b3_harms = [(1, 1.0, 1.2), (2, 0.42, 1.0), (3, 0.18, 0.8), (4, 0.06, 0.6)];
    let e4_harms = [(1, 1.0, 1.1), (2, 0.40, 0.9), (3, 0.15, 0.7)];

    let mut wav = Vec::new();
    // 1. Pluck tuned B3 (1.8s so it rings through the chime blanking window and into the re-pluck)
    wav.extend(synth_decaying(sr, 1.8, b3, &b3_harms, 1.5e-4, 8.0, 0.0, -52.0, -60.0, 0.35, 30621));
    // 2. Hard re-pluck of tuned B3 while still ringing, with a +14c sharp excursion lasting
    //    ~130 ms past attack skip (strictly > 6c tol+2c and strictly < 180 ms CHIME_UNLATCH_HOLD_US),
    //    then settling back to 0c — must enter the unlatch-hold branch yet never re-chime or blank!
    let b3_sharp14 = b3 * 2.0_f64.powf(14.0 / 1200.0);
    let mut repluck = synth_decaying(sr, 0.09, b3_sharp14, &b3_harms, 1.5e-4, 0.0, 0.0, -52.0, -60.0, 0.38, 30622);
    let settle_tail = synth_decaying(sr, 0.90, b3, &b3_harms, 1.5e-4, 0.0, 0.0, -52.0, -60.0, 0.32, 30626);
    repluck.extend_from_slice(&settle_tail);
    let repluck_start = (sr as f64 * 1.65) as usize;
    if wav.len() < repluck_start + repluck.len() {
        wav.resize(repluck_start + repluck.len(), 0.0);
    }
    for (i, &s) in repluck.iter().enumerate() {
        wav[repluck_start + i] = (wav[repluck_start + i] * 0.25 + s).clamp(-1.0, 1.0);
    }
    let e4_start = repluck_start + repluck.len() + (sr as usize / 2);
    wav.resize(e4_start, 0.0);
    // 3. Pluck tuned E4 (1.1s) -> different string, MUST chime once!
    wav.extend(synth_decaying(sr, 1.1, e4, &e4_harms, 1.5e-4, 8.0, 0.0, -52.0, -60.0, 0.35, 30623));

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = true;
    cfg.route_is_speaker = true;
    cfg.chime_blank_ms = 500;
    pipe.set_config(cfg);

    let mut b3_chimes = 0usize;
    let mut e4_chimes = 0usize;
    let mut repluck_blanks = 0usize;
    let mut sharp_excursion_hops = 0usize;
    let mut pos = 0usize;
    let repluck_t = repluck_start as f64 / sr as f64;
    let e4_t = e4_start as f64 / sr as f64;
    for chunk in wav.chunks_exact(960) {
        let f = pipe.process_block(chunk, None);
        pos += 960;
        let t_s = pos as f64 / sr as f64;
        if t_s >= repluck_t && t_s < e4_t && f.signal_state == 5 && f.matched_string_index == 4 && f.cents > 6.0 {
            sharp_excursion_hops += 1;
        }
        if f.chime_triggered {
            if t_s < e4_t {
                b3_chimes += 1;
            } else {
                e4_chimes += 1;
            }
        }
        if t_s >= repluck_t && t_s < e4_t && f.mic_blank_active {
            repluck_blanks += 1;
        }
    }
    assert!(sharp_excursion_hops >= 2, "expected hard re-pluck to genuinely enter >+6c unlatch-hold branch, saw {sharp_excursion_hops} hops");
    assert_eq!(b3_chimes, 1, "B3 must chime exactly once across ringing re-pluck with <180ms +14c glide");
    assert_eq!(repluck_blanks, 0, "re-plucking already-tuned B3 must not re-blank the mic");
    assert_eq!(e4_chimes, 1, "newly tuned E4 must still chime once");

    // 4. Out-of-tune drift (> tol + exit_hyst) clears B3's latch, then re-tuning chimes again.
    let mut detuned_wav = Vec::new();
    let b3_flat = b3 * 2.0_f64.powf(-18.0 / 1200.0);
    detuned_wav.extend(synth_decaying(sr, 0.9, b3_flat, &b3_harms, 1.5e-4, 8.0, 0.0, -52.0, -60.0, 0.35, 30624));
    detuned_wav.resize(detuned_wav.len() + (sr as usize / 2), 0.0);
    detuned_wav.extend(synth_decaying(sr, 1.1, b3, &b3_harms, 1.5e-4, 8.0, 0.0, -52.0, -60.0, 0.35, 30625));
    let mut b3_retuned_chimes = 0usize;
    for chunk in detuned_wav.chunks_exact(960) {
        let f = pipe.process_block(chunk, None);
        if f.chime_triggered {
            b3_retuned_chimes += 1;
        }
    }
    assert_eq!(b3_retuned_chimes, 1, "B3 must chime again after tracked out-of-tune drift");
}
