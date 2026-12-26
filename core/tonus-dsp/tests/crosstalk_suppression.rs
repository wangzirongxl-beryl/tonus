//! Integration tests for Wave 3 in-graph reference-tone / chord / click crosstalk suppression.

use std::f64::consts::PI;
use tonus_dsp::metronome::MetroConfig;
use tonus_dsp::pipeline::{RuntimeConfig, TonusPipeline, SIGNAL_PITCH};
use tonus_theory::pitch::{midi_to_freq_hz, Temperament};

fn run_bleed_sim(
    mode: &str,
    ref_midi: i32,
    coupling_db: f64,
    delay_ms: f64,
    route_is_speaker: bool,
    override_midi: Option<i32>,
) -> (usize, usize, Option<f64>, Option<f64>) {
    let sr = 48_000u32;
    let block = 256usize;
    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.route_is_speaker = route_is_speaker;
    pipe.set_config(cfg);

    let ref_gain = 10.0_f64.powf(coupling_db / 20.0) as f32;
    let delay_frames = ((sr as f64 * delay_ms * 0.001).round() as usize).max(1);
    let step = block.min(delay_frames).max(1);
    let mut delay_buf = vec![0.0_f32; delay_frames + step * 2];
    let mut w_idx = 0usize;
    let mut r_idx = delay_buf.len() - delay_frames;
    let mut synth_out = vec![0.0_f32; step];
    let mut mic_in = vec![0.0_f32; step];

    let total_frames = (sr as usize) * 2;
    let mut pos = 0usize;
    let mut triggered = false;
    let mut ref_peak = 0.0_f32;
    let mut lp_state = 0.0_f32;
    let mut false_locked_hops = 0usize;
    let mut self_chimes = 0usize;
    let override_at_s = 0.55_f64;
    let override_hz = override_midi.map(|m| midi_to_freq_hz(m, 440_000, Temperament::Equal));
    let mut ov_first_ms: Option<f64> = None;
    let mut ov_sq = 0.0_f64;
    let mut ov_n = 0usize;

    while pos + step <= total_frames {
        let t_s = pos as f64 / sr as f64;
        if !triggered && t_s >= 0.08 {
            triggered = true;
            match mode {
                "chord" => pipe.trigger_chord(&[40, 45, 50, 55, 59, 64], 0, 0.9, 18.0, 0, true),
                "metro" => {
                    let mut mc = MetroConfig::default();
                    mc.bpm_milli = 120_000;
                    pipe.configure_metro(mc);
                    pipe.metro_transport(0);
                }
                _ => pipe.trigger_pluck_midi(ref_midi, 0, 0.9),
            }
        }
        for n in 0..step {
            let delayed = delay_buf[r_idx];
            r_idx = (r_idx + 1) % delay_buf.len();
            lp_state += 0.35 * (delayed - lp_state);
            let mut s = lp_state * ref_gain;
            if let Some(ohz) = override_hz {
                let sample_t = (pos + n) as f64 / sr as f64;
                if sample_t >= override_at_s {
                    let dt = sample_t - override_at_s;
                    let atk = (dt / 0.005).min(1.0);
                    let dec = (-dt * 0.45).exp();
                    let amp = (ref_peak.max(0.08) * ref_gain * 10.0_f32.powf(10.0 / 20.0)).min(0.45) as f64;
                    let tp = 2.0 * PI * dt * ohz;
                    s += (amp * atk * dec * (0.65 * tp.sin() + 0.9 * (2.0 * tp).sin() + 0.5 * (3.0 * tp).sin() + 0.25 * (4.0 * tp).sin())) as f32;
                }
            }
            mic_in[n] = s.clamp(-1.0, 1.0);
        }
        let frame = pipe.process_block(&mic_in, Some(&mut synth_out));
        let mut sq = 0.0_f32;
        for &y in &synth_out {
            sq += y * y;
            delay_buf[w_idx] = y;
            w_idx = (w_idx + 1) % delay_buf.len();
        }
        ref_peak = ref_peak.max((sq / step as f32).sqrt());
        pos += step;
        let cur_t = pos as f64 / sr as f64;
        if frame.chime_triggered && override_hz.map_or(true, |ohz| cur_t < override_at_s || (frame.frequency_hz as f64 - ohz).abs() > 10.0) {
            self_chimes += 1;
        }
        if pipe.debug_info().hop_ran == 0 {
            continue;
        }
        if frame.signal_state == SIGNAL_PITCH && frame.frequency_hz > 0.0 {
            if let Some(ohz) = override_hz {
                if cur_t >= override_at_s {
                    let err_c = 1200.0 * ((frame.frequency_hz as f64) / ohz).log2();
                    if ov_first_ms.is_none() && err_c.abs() < 100.0 {
                        ov_first_ms = Some((cur_t - override_at_s) * 1000.0);
                    }
                    if cur_t >= override_at_s + 0.25 && !frame.decay_frozen {
                        ov_sq += err_c * err_c;
                        ov_n += 1;
                    }
                } else {
                    false_locked_hops += 1;
                }
            } else {
                false_locked_hops += 1;
            }
        }
    }
    let rmse = if ov_n >= 15 { Some((ov_sq / ov_n as f64).sqrt()) } else { None };
    (false_locked_hops, self_chimes, ov_first_ms, rmse)
}

#[test]
fn speaker_ref_pluck_chord_and_metro_produce_zero_false_locks() {
    for &(mode, midi, db, delay) in &[
        ("pluck", 40, -12.0, 8.0),
        ("pluck", 55, -6.0, 12.0),
        ("pluck", 55, -12.0, 6.0),
        ("pluck", 64, -18.0, 16.0),
        ("chord", 55, -12.0, 10.0),
        ("metro", 55, -6.0, 4.0),
    ] {
        let (locked, chimes, _, _) = run_bleed_sim(mode, midi, db, delay, true, None);
        assert_eq!(locked, 0, "{mode} midi={midi} db={db} false-locked {locked} hops");
        assert_eq!(chimes, 0, "{mode} midi={midi} db={db} self-chimed {chimes} times");
    }
}

#[test]
fn loud_live_pluck_overrides_active_reference_tone() {
    let (false_pre, chimes, ov_ms, rmse) = run_bleed_sim("pluck", 55, -12.0, 8.0, true, Some(45));
    assert_eq!(false_pre, 0, "pre-override ref tone false-locked {false_pre} hops");
    assert_eq!(chimes, 0, "ref tone self-chimed {chimes} times");
    let ms = ov_ms.expect("override A2 failed to lock");
    let err = rmse.expect("override A2 missing steady samples");
    assert!(ms <= 180.0, "override A2 lock too slow: {ms:.2} ms");
    assert!(err <= 1.5, "override A2 RMSE too high: {err:.3} c");
}

#[test]
fn headphone_route_passes_through_without_echo_suppression() {
    let (locked, _, _, _) = run_bleed_sim("pluck", 55, -12.0, 6.0, false, None);
    assert!(locked > 0, "expected headphone route (route_is_speaker=false) to pass signal through");
}

#[test]
fn speaker_volume_jump_and_fifth_harmonic_remain_suppressed() {
    let sr = 48_000u32;
    let step = 128usize;
    let delay_frames = (sr as f64 * 0.040).round() as usize;
    let mut delay_buf = vec![0.0_f32; delay_frames + step * 2];
    let (mut w_idx, mut r_idx) = (0usize, delay_buf.len() - delay_frames);
    let mut synth_out = vec![0.0_f32; step];
    let mut mic_in = vec![0.0_f32; step];
    let mut pipe = TonusPipeline::new(sr).unwrap();
    pipe.set_config(RuntimeConfig::default());

    let mut false_locks = 0usize;
    let mut chimes = 0usize;
    for b in 0..1600usize {
        if b == 100 || b == 850 {
            pipe.trigger_pluck_midi(45, 0, 0.9);
        }
        let gain = if b < 850 { 0.1_f32 } else { 0.8_f32 };
        for s in mic_in.iter_mut() {
            *s = (delay_buf[r_idx] * gain).clamp(-1.0, 1.0);
            r_idx = (r_idx + 1) % delay_buf.len();
        }
        let f = pipe.process_block(&mic_in, Some(&mut synth_out));
        for &y in &synth_out {
            delay_buf[w_idx] = y;
            w_idx = (w_idx + 1) % delay_buf.len();
        }
        if f.signal_state == SIGNAL_PITCH {
            false_locks += 1;
        }
        if f.chime_triggered {
            chimes += 1;
        }
    }
    assert_eq!(false_locks, 0, "speaker gain jump 0.1->0.8 caused {false_locks} false pitch blocks");
    assert_eq!(chimes, 0, "speaker gain jump 0.1->0.8 caused {chimes} self-chimes");
}

#[test]
fn bundled_steel_bank_constant_bleed_suppresses_fifth_harmonic_and_e4_overrides_e2() {
    let bank_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/audio/steel_guitar.tnbank");
    let bytes = std::fs::read(bank_path).expect("bundled steel_guitar.tnbank missing");
    let bank = std::sync::Arc::new(tonus_dsp::synth_bank::SampleBank::decode_tnbank(&bytes, Some(0)).unwrap());

    // 1. Constant 0.1 coupling with bundled steel bank (40 ms delay) must not self-lock on 5x harmonic (550 Hz).
    let sr = 48_000u32;
    let step = 128usize;
    let delay_frames = (sr as f64 * 0.040).round() as usize;
    let mut delay_buf = vec![0.0_f32; delay_frames + step * 2];
    let (mut w_idx, mut r_idx) = (0usize, delay_buf.len() - delay_frames);
    let mut synth_out = vec![0.0_f32; step];
    let mut mic_in = vec![0.0_f32; step];
    let mut pipe = TonusPipeline::new(sr).unwrap();
    pipe.set_sample_bank(bank);
    pipe.set_config(RuntimeConfig::default());

    let mut false_locks = 0usize;
    for b in 0..1600usize {
        if b == 100 || b == 850 {
            pipe.trigger_pluck_midi(45, 0, 0.9);
        }
        for s in mic_in.iter_mut() {
            *s = (delay_buf[r_idx] * 0.1_f32).clamp(-1.0, 1.0);
            r_idx = (r_idx + 1) % delay_buf.len();
        }
        let f = pipe.process_block(&mic_in, Some(&mut synth_out));
        for &y in &synth_out {
            delay_buf[w_idx] = y;
            w_idx = (w_idx + 1) % delay_buf.len();
        }
        if f.signal_state == SIGNAL_PITCH {
            false_locks += 1;
        }
    }
    assert_eq!(false_locks, 0, "bundled steel_guitar.tnbank 0.1 bleed false-locked {false_locks} blocks");

    // 2. Genuine E4 live pluck (+10 dB over -18 dB E2 reference bleed) must still lock cleanly.
    let (false_pre, _, ov_ms, rmse) = run_bleed_sim("pluck", 40, -18.0, 8.0, true, Some(64));
    assert_eq!(false_pre, 0, "E2 bleed false-locked {false_pre} hops before E4 override");
    assert!(ov_ms.expect("E4 override over E2 failed to lock") <= 180.0);
    assert!(rmse.expect("E4 override over E2 lacked steady samples") <= 1.5);
}
