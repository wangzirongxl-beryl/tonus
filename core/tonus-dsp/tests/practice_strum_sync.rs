//! Phase 1 acoustic, onset-alignment, stroke-direction, subdivision-click, count-in,
//! Rest-vs-Tie, double-offset, and mix-bus verification suite (Task #2891).

use std::f64::consts::PI;
use std::fs;
use std::sync::Arc;
use tonus_dsp::pipeline::TonusPipeline;
use tonus_dsp::sequencer::{TrainerChordSlot, TrainerConfig};
use tonus_dsp::strum::{schedule_strum_events, StrumEvent, STROKE_DOWN, STROKE_TREBLE_UP};
use tonus_dsp::synth::TonusSynth;
use tonus_dsp::synth_bank::SampleBank;
use tonus_theory::pattern_library::{find_pattern_index, get_pattern, resolve_step_strings_raw, StringTarget};

fn load_bank(name: &str, mat: u8) -> Arc<SampleBank> {
    let path = format!("{}/../../assets/audio/{name}", env!("CARGO_MANIFEST_DIR"));
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
    Arc::new(SampleBank::decode_tnbank(&bytes, Some(mat)).expect("decode_tnbank failed"))
}

fn zone_effective_t10_ms(bank: &SampleBank, idx: usize) -> (f64, f32, f32) {
    let z = &bank.zones[idx];
    let slice = &bank.pcm[z.start_offset..z.start_offset + z.sample_len];
    let inv = 1.0 / 32768.0_f32;
    let mut raw_peak = 0.0_f32;
    for &s in slice {
        let a = (s as i32).unsigned_abs() as f32 * inv;
        if a > raw_peak {
            raw_peak = a;
        }
    }
    let thresh = raw_peak * 0.10;
    let mut rel_idx = z.sample_len.saturating_sub(z.onset_start_frame);
    for (i, &s) in slice[z.onset_start_frame..].iter().enumerate() {
        let a = (s as i32).unsigned_abs() as f32 * inv;
        if a >= thresh {
            rel_idx = i;
            break;
        }
    }
    let t10_ms = (rel_idx as f64 / bank.sample_rate_hz as f64) * 1000.0;
    let norm_peak = raw_peak * z.peak_norm_gain;
    (t10_ms, raw_peak, norm_peak)
}

fn spectral_centroid_and_hf(samples: &[f32], sr: f64) -> (f64, f64) {
    // Use 4096-point Hann-windowed DFT power spectrum on the first ~180 ms (averaged over 2 frames)
    let n = 4096usize.min(samples.len());
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    let step = 4usize; // fast accurate centroid across 0..12 kHz
    let max_k = ((12_000.0 * n as f64) / sr).round() as usize;
    let max_k = max_k.min(n / 2);
    for k in (1..max_k).step_by(step) {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        let w_base = -2.0 * PI * k as f64 / n as f64;
        for (i, &x) in samples[..n].iter().enumerate() {
            let hann = 0.5 * (1.0 - (2.0 * PI * i as f64 / n as f64).cos());
            let v = x as f64 * hann;
            let ang = w_base * i as f64;
            re += v * ang.cos();
            im += v * ang.sin();
        }
        let mag2 = re * re + im * im;
        let f = k as f64 * sr / n as f64;
        num += f * mag2;
        den += mag2;
    }
    let centroid = if den > 1e-12 { num / den } else { 0.0 };

    let mut hf = 0.0_f64;
    let mut tot = 0.0_f64;
    for i in 1..samples.len() {
        let d = (samples[i] - samples[i - 1]) as f64;
        hf += d * d;
        tot += (samples[i] as f64) * (samples[i] as f64);
    }
    let hf_ratio = if tot > 1e-12 { hf / tot } else { 0.0 };
    (centroid, hf_ratio)
}

fn write_stereo_wav(path: &str, stereo: &[f32], sr: u32) {
    let frames = stereo.len() / 2;
    let data_bytes = (stereo.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in stereo {
        let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        wav.extend_from_slice(&q.to_le_bytes());
    }
    let _ = frames;
    let _ = fs::write(path, &wav);
}

#[test]
fn tnbank_zones_onset_trimmed_and_normalized() {
    for (name, mat) in [("steel_guitar.tnbank", 0u8), ("nylon_guitar.tnbank", 1u8)] {
        let bank = load_bank(name, mat);
        assert_eq!(bank.zones.len(), 36);
        let mut max_t10 = 0.0_f64;
        for idx in 0..bank.zones.len() {
            let z = &bank.zones[idx];
            let (t10_ms, raw_peak, norm_peak) = zone_effective_t10_ms(&bank, idx);
            max_t10 = max_t10.max(t10_ms);
            let target = if z.vel_layer == 0 { 0.55_f32 } else { 0.78_f32 };
            let db_err = 20.0 * (norm_peak / target).max(1e-6).log10();
            assert!(
                t10_ms <= 6.0,
                "{name} z{idx} (midi={} vl={}): effective t_10%={t10_ms:.2}ms > 6.0ms (raw_onset={})",
                z.midi_note,
                z.vel_layer,
                z.onset_start_frame
            );
            assert!(
                (-4.8..=1.0).contains(&db_err),
                "{name} z{idx} (midi={} vl={}): norm_peak={norm_peak:.3} (raw={raw_peak:.3}, gain={:.2}) {db_err:+.2} dB vs target {target:.2}",
                z.midi_note,
                z.vel_layer,
                z.peak_norm_gain
            );
        }
        println!("BANK TRIM OK {name}: max effective t_10% = {max_t10:.2} ms across 36 zones");
    }
}

#[test]
fn royal_road_strum_arrival_order_is_strictly_monotonic_and_no_double_skip() {
    let steel = load_bank("steel_guitar.tnbank", 0);
    let nylon = load_bank("nylon_guitar.tnbank", 1);
    let pat_idx = find_pattern_index("strum-pop-16th-groove").unwrap();
    let pat = get_pattern(pat_idx).unwrap();
    let open = [40, 45, 50, 55, 59, 64];
    let chords: &[(&str, [i8; 6])] = &[
        ("Fmaj7", [-1, -1, 3, 2, 1, 0]),
        ("G7", [3, 2, 0, 0, 0, 1]),
        ("Em7", [0, 2, 0, 0, 0, 0]),
        ("Am7", [-1, 0, 2, 0, 1, 0]),
    ];
    let sr = 48_000.0;
    let step_dur_ms = (60_000.0 / 84.0) / 4.0;

    for (bank, mat_name) in [(steel.as_ref(), "steel"), (nylon.as_ref(), "nylon")] {
        for &(cname, frets) in chords {
            for (si, step) in pat.steps.iter().enumerate() {
                if !matches!(step.action, tonus_theory::pattern_library::StepAction::StrumDown | tonus_theory::pattern_library::StepAction::StrumUp) {
                    continue;
                }
                let mut resolved = [0u8; 8];
                let cnt = resolve_step_strings_raw(&open, &frets, 6, 0, 1, 0, step, &mut resolved);
                let notes: Vec<(i32, i8)> = resolved[..cnt]
                    .iter()
                    .map(|&s| (open[s as usize] + frets[s as usize] as i32, s as i8))
                    .collect();
                let is_up = step.action == tonus_theory::pattern_library::StepAction::StrumUp;
                let base_vel: f32 = match (is_up, step.accent) {
                    (true, 0) => 0.66,
                    (false, 0) => 0.56,
                    (_, 2) => 0.90,
                    _ => 0.74,
                };
                let mut evs: Vec<StrumEvent> = Vec::new();
                let mut seed = 0x544F_4E55_535F_5345u64;
                let mut next_unit = || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed as f64 / u64::MAX as f64) * 2.0 - 1.0
                };
                schedule_strum_events(
                    0,
                    sr,
                    &notes,
                    is_up,
                    step.target_mode == StringTarget::AllStrings,
                    step.target_mode == StringTarget::TrebleOnly,
                    step.target_mode == StringTarget::BassOnly,
                    base_vel,
                    0.0,
                    Some(step_dur_ms),
                    0,
                    0,
                    440_000,
                    0,
                    &mut next_unit,
                    |ev| evs.push(ev),
                );
                // Verify G7/Em7/Am7 TrebleOnly keeps all 4 strings (no double-skip bug!)
                if step.target_mode == StringTarget::TrebleOnly && cname != "Fmaj7" {
                    assert_eq!(evs.len(), 4, "{mat_name} {cname} step {si}: expected 4 treble strings (no double-skip), got {}", evs.len());
                }
                let mut arrivals_ms = Vec::new();
                for ev in &evs {
                    let blend = bank.select_zone_blend(ev.midi_hint as f64, ev.velocity, 5.0).unwrap();
                    let (t10_ms, _, _) = zone_effective_t10_ms(bank, blend.primary_idx);
                    let sched_ms = (ev.trigger_frame as f64 / sr) * 1000.0;
                    arrivals_ms.push((ev.string_index, sched_ms + t10_ms, ev.stroke_kind));
                }
                for w in arrivals_ms.windows(2) {
                    assert!(
                        w[1].1 > w[0].1 + 1.0,
                        "{mat_name} {cname} step {si} (is_up={is_up}): non-monotonic arrival s{}@{:.2}ms -> s{}@{:.2}ms",
                        w[0].0,
                        w[0].1,
                        w[1].0,
                        w[1].1
                    );
                }
                if is_up {
                    assert_eq!(arrivals_ms[0].2, STROKE_TREBLE_UP);
                    assert!(arrivals_ms.last().unwrap().0 < arrivals_ms[0].0, "upstroke must go high->low string");
                } else {
                    assert_eq!(arrivals_ms[0].2, STROKE_DOWN);
                    assert!(arrivals_ms.last().unwrap().0 > arrivals_ms[0].0, "downstroke must go low->high string");
                }
            }
        }
        println!("MONOTONIC OK {mat_name}: all Fmaj7/G7/Em7/Am7 D & U-T steps strictly monotonic, 0 double-skips");
    }
}

#[test]
fn up_treble_is_brighter_and_pans_opposite_to_down() {
    let steel = load_bank("steel_guitar.tnbank", 0);
    let nylon = load_bank("nylon_guitar.tnbank", 1);
    let sr = 48_000usize;
    let chords: &[(&str, [i32; 4], [i8; 4])] = &[
        ("Fmaj7", [53, 57, 60, 64], [2, 3, 4, 5]),
        ("G7", [43, 47, 50, 55], [0, 1, 2, 3]), // checked with full 6 below
    ];
    let _ = chords;
    let full_chords: &[(&str, &[i32], &[i8], &[i32], &[i8])] = &[
        ("Fmaj7", &[53, 57, 60, 64], &[2, 3, 4, 5], &[57, 60, 64], &[3, 4, 5]),
        ("G7", &[43, 47, 50, 55, 59, 65], &[0, 1, 2, 3, 4, 5], &[50, 55, 59, 65], &[2, 3, 4, 5]),
    ];

    for (bank, mat, name) in [(steel, 0u8, "steel"), (nylon, 1u8, "nylon")] {
        for &(cname, d_midis, d_strs, u_midis, u_strs) in full_chords {
            let render = |midis: &[i32], strs: &[i8], is_up: bool, is_treb: bool, vel: f32| -> Vec<f32> {
                let mut synth = TonusSynth::new(sr as u32);
                synth.set_sample_bank(bank.clone());
                synth.set_mix(1.0, 0.0, 0.0);
                let notes: Vec<(i32, i8)> = midis.iter().zip(strs.iter()).map(|(&m, &s)| (m, s)).collect();
                let mut seed = 0x1234_5678_9ABC_DEF0u64;
                schedule_strum_events(
                    0,
                    sr as f64,
                    &notes,
                    is_up,
                    !is_treb,
                    is_treb,
                    false,
                    vel,
                    0.0,
                    Some((60_000.0 / 84.0) / 4.0),
                    mat,
                    0,
                    440_000,
                    0,
                    || {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        (seed as f64 / u64::MAX as f64) * 2.0 - 1.0
                    },
                    |ev| synth.schedule_event(ev),
                );
                let frames = sr / 2;
                let mut buf = vec![0.0f32; frames * 2];
                synth.render_block_stereo(&mut buf);
                buf
            };

            let d_stereo = render(d_midis, d_strs, false, false, 0.90);
            let u_stereo = render(u_midis, u_strs, true, true, 0.66);
            let d_mono: Vec<f32> = d_stereo.chunks_exact(2).map(|p| 0.5 * (p[0] + p[1])).collect();
            let u_mono: Vec<f32> = u_stereo.chunks_exact(2).map(|p| 0.5 * (p[0] + p[1])).collect();

            let (d_cent, d_hf) = spectral_centroid_and_hf(&d_mono[..8192], sr as f64);
            let (u_cent, u_hf) = spectral_centroid_and_hf(&u_mono[..8192], sr as f64);

            // Early 40 ms pan polarity: Down starts on bass (L > R), Up starts on treble (R > L)
            let early = (sr as f64 * 0.040) as usize;
            let lr_ratio = |st: &[f32]| -> f64 {
                let mut el = 0.0_f64;
                let mut er = 0.0_f64;
                for p in st[..early * 2].chunks_exact(2) {
                    el += (p[0] as f64) * (p[0] as f64);
                    er += (p[1] as f64) * (p[1] as f64);
                }
                el / er.max(1e-12)
            };
            let d_lr = lr_ratio(&d_stereo);
            let u_lr = lr_ratio(&u_stereo);

            println!(
                "  SPECTRAL {name} {cname}: D centroid={d_cent:.0}Hz hf={d_hf:.4} earlyL/R={d_lr:.2} | U-T centroid={u_cent:.0}Hz hf={u_hf:.4} earlyL/R={u_lr:.2} | ratio={:.2}x",
                u_cent / d_cent.max(1.0)
            );
            assert!(
                u_cent >= d_cent * 1.25,
                "{name} {cname}: U-T centroid ({u_cent:.0} Hz) must be >= 1.25x D-All ({d_cent:.0} Hz)"
            );
            assert!(
                d_lr > u_lr * 1.5,
                "{name} {cname}: expected D early L/R ({d_lr:.2}) strongly left of U-T ({u_lr:.2})"
            );
            assert!(d_lr > 1.0 && u_lr < 1.0, "{name} {cname}: expected opposite pan polarity: d={d_lr:.2} u={u_lr:.2}");
        }
    }
}

#[test]
fn bounce_royal_road_pop16_wav_artifacts() {
    let steel = load_bank("steel_guitar.tnbank", 0);
    let nylon = load_bank("nylon_guitar.tnbank", 1);
    let pat_idx = find_pattern_index("strum-pop-16th-groove").unwrap();
    let sr = 48_000u32;
    let open = [40, 45, 50, 55, 59, 64, 0, 0];
    let make_slot = |frets: [i8; 8], root_pc: u8, pb: u8, ab: u8| TrainerChordSlot {
        open_midis: open,
        frets,
        num_strings: 6,
        root_pc,
        bass_pc: -1,
        primary_bass_string: pb,
        alt_bass_string: ab,
        lowest_bass_string: pb,
        beats: 4,
    };

    for (bank, mat, name) in [(steel, 0u8, "steel"), (nylon, 1u8, "nylon")] {
        let mut p = TonusPipeline::new(sr).unwrap();
        p.set_sample_bank(bank);
        p.set_mix(1.0, 0.65, 1.0);
        let mut cfg = TrainerConfig::default();
        cfg.mode = 1;
        cfg.pattern_index = pat_idx as u16;
        cfg.chord_count = 4;
        cfg.beats_per_chord = 4;
        cfg.base_bpm_milli = 84_000;
        cfg.click_mix = 2;
        cfg.material = mat;
        cfg.slots[0] = make_slot([-1, -1, 3, 2, 1, 0, -1, -1], 5, 2, 2); // Fmaj7
        cfg.slots[1] = make_slot([3, 2, 0, 0, 0, 1, -1, -1], 7, 0, 1);   // G7
        cfg.slots[2] = make_slot([0, 2, 0, 0, 0, 0, -1, -1], 4, 0, 1);   // Em7
        cfg.slots[3] = make_slot([-1, 0, 2, 0, 1, 0, -1, -1], 9, 1, 2);  // Am7
        p.configure_trainer(cfg);
        p.trainer_transport(0);

        let total_frames = (sr as f64 * 16.0 * (60.0 / 84.0)) as usize;
        let mut out = vec![0.0f32; total_frames * 2];
        let mut pos = 0usize;
        while pos < total_frames {
            let chunk = (total_frames - pos).min(512);
            let _ = p.process_synth_only_stereo(chunk, Some(&mut out[pos * 2..(pos + chunk) * 2]));
            pos += chunk;
        }
        let peak = out.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
        assert!(peak > 0.10 && peak <= 0.891_251, "{name} royal road bounce peak={peak:.4}");
        write_stereo_wav(&format!("/tmp/tonus_royal_road_pop16_{name}.wav"), &out, sr);
    }
}

#[test]
fn zero_double_offset_jitter_across_block_sizes() {
    let steel = load_bank("steel_guitar.tnbank", 0);
    let pat_idx = find_pattern_index("strum-pop-16th-groove").unwrap();
    let sr = 48_000u32;

    let reggae_idx = find_pattern_index("strum-reggae-skank").unwrap();
    let measure_reggae_delta = |block: usize| -> i64 {
        let render = |g: f32, m: f32| -> usize {
            let mut p = TonusPipeline::new(sr).unwrap();
            p.set_sample_bank(steel.clone());
            p.set_mix(g, m, 0.0);
            let mut cfg = TrainerConfig::default();
            cfg.mode = 1;
            cfg.pattern_index = reggae_idx as u16;
            cfg.chord_count = 1;
            cfg.beats_per_chord = 4;
            cfg.base_bpm_milli = 86_000;
            cfg.click_mix = 2; // emits click on Beat 1 & sub too!
            p.configure_trainer(cfg);
            p.trainer_transport(0);
            let total = sr as usize;
            let mut out = vec![0.0f32; total * 2];
            let mut pos = 0usize;
            while pos < total {
                let chunk = (total - pos).min(block);
                let _ = p.process_synth_only_stereo(chunk, Some(&mut out[pos * 2..(pos + chunk) * 2]));
                pos += chunk;
            }
            // Find onset on step 1 (1&, around ~16744 frames @ 86 BPM, well inside a 4096-frame block!)
            let search_start = 10_000usize;
            for i in search_start..total {
                let a = out[i * 2].abs().max(out[i * 2 + 1].abs());
                if a > 0.005 {
                    return i;
                }
            }
            panic!("onset missing block={block}");
        };
        let click_f = render(0.0, 1.0) as i64;
        let gtr_f = render(1.0, 0.0) as i64;
        println!("  OFFSET block={block}: click={click_f} guitar={gtr_f} delta={} frames", gtr_f - click_f);
        gtr_f - click_f
    };

    let d64 = measure_reggae_delta(64);
    let d4096 = measure_reggae_delta(4096);
    assert!(
        (d4096 - d64).abs() <= 2,
        "double-offset bug detected! delta@64={d64} vs delta@4096={d4096} (diff={})",
        d4096 - d64
    );
    let _ = pat_idx;
}

#[test]
fn click_mix_modes_and_independent_mix_bus() {
    let pat_idx = find_pattern_index("strum-pop-16th-groove").unwrap();
    let sr = 48_000u32;

    let render_rms = |click_mix: u8, guitar_gain: f32, metro_gain: f32| -> Vec<f32> {
        let mut p = TonusPipeline::new(sr).unwrap();
        p.set_mix(guitar_gain, metro_gain, 0.0);
        let mut cfg = TrainerConfig::default();
        cfg.mode = 1;
        cfg.pattern_index = pat_idx as u16;
        cfg.chord_count = 1;
        cfg.beats_per_chord = 4;
        cfg.base_bpm_milli = 120_000; // 0.5s/beat, 0.125s/16th = 6000 frames/16th
        cfg.click_mix = click_mix;
        p.configure_trainer(cfg);
        p.trainer_transport(0);
        let total = sr as usize * 2; // 1 full bar
        let mut out = vec![0.0f32; total];
        let mut pos = 0usize;
        while pos < total {
            let chunk = (total - pos).min(512);
            let _ = p.process_synth_only(chunk, Some(&mut out[pos..pos + chunk]));
            pos += chunk;
        }
        out
    };

    let rms_slice = |b: &[f32], s: usize, e: usize| -> f64 {
        let sl = &b[s..e];
        (sl.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / sl.len() as f64).sqrt()
    };

    let off = render_rms(0, 0.0, 1.0);
    let beats_only = render_rms(1, 0.0, 1.0);
    let full = render_rms(2, 0.0, 1.0);
    let muted_metro = render_rms(2, 1.0, 0.0);

    // Beat 1 `e` starts at frame 6000, `&` at 12000, `a` at 18000
    assert!(rms_slice(&off, 0, off.len()) < 1e-6, "click_mix=0 must be silent");
    assert!(rms_slice(&beats_only, 0, 2000) > 0.015, "click_mix=1 must click on Beat 1, got {:.5}", rms_slice(&beats_only, 0, 2000));
    assert!(rms_slice(&beats_only, 6000, 8000) < 1e-4, "click_mix=1 must stay silent on 1e");
    assert!(rms_slice(&beats_only, 12000, 14000) < 1e-4, "click_mix=1 must stay silent on 1&");
    assert!(rms_slice(&full, 6000, 8000) > 0.006, "click_mix=2 must click on 1e, got {:.5}", rms_slice(&full, 6000, 8000));
    assert!(rms_slice(&full, 12000, 14000) > 0.006, "click_mix=2 must click on 1&, got {:.5}", rms_slice(&full, 12000, 14000));
    assert!(rms_slice(&full, 18000, 20000) > 0.006, "click_mix=2 must click on 1a, got {:.5}", rms_slice(&full, 18000, 20000));
    assert!(rms_slice(&muted_metro, 6000, 8000) > 0.01, "guitar_gain=1 must still play guitar");

    let p_default = TonusPipeline::new(sr).unwrap();
    let (dg, dm, dc) = p_default.mix();
    assert!((dg - 1.0).abs() < 1e-5 && (dm - 0.65).abs() < 1e-5 && (dc - 1.0).abs() < 1e-5);
    println!("CLICK MIX OK: full 1e={:.4} 1&={:.4} 1a={:.4} | beats_only 1e={:.6}", rms_slice(&full, 6000, 8000), rms_slice(&full, 12000, 14000), rms_slice(&full, 18000, 20000), rms_slice(&beats_only, 6000, 8000));
}

#[test]
fn chord_drill_count_in_zero_guitar_energy_through_beat4_a() {
    let steel = load_bank("steel_guitar.tnbank", 0);
    let pat_idx = find_pattern_index("strum-pop-16th-groove").unwrap();
    let sr = 48_000u32;
    let mut p = TonusPipeline::new(sr).unwrap();
    p.set_sample_bank(steel);
    p.set_mix(1.0, 0.0, 0.0); // mute click so ANY output is guitar leakage!

    let mut cfg = TrainerConfig::default();
    cfg.mode = 3; // ChordDrill
    cfg.pattern_index = pat_idx as u16;
    cfg.chord_count = 2;
    cfg.beats_per_chord = 4;
    cfg.count_in_bars = 1;
    cfg.base_bpm_milli = 120_000; // 2.0 s = 96000 frames exact count-in bar
    cfg.ramp_enabled = 1;
    cfg.ramp_bars_per_step = 1;
    cfg.ramp_target_bpm_milli = 132_000;
    cfg.ramp_step_bpm_milli = 4_000;
    p.configure_trainer(cfg);
    p.trainer_transport(0);

    let bar_frames = (sr * 2) as usize; // 96000 frames
    let mut buf = vec![0.0f32; bar_frames + 2048];
    let mut pos = 0usize;
    while pos < bar_frames {
        let chunk = (bar_frames - pos).min(512);
        let _ = p.process_synth_only(chunk, Some(&mut buf[pos..pos + chunk]));
        let tf = p.trainer_frame();
        if pos + chunk < bar_frames - 512 {
            assert_eq!(tf.in_count_in, 1, "exited count-in early at frame {}", pos + chunk);
        }
        pos += chunk;
    }
    let count_in_peak = buf[..bar_frames - 1].iter().fold(0.0f32, |m, &s| m.max(s.abs()));
    assert_eq!(count_in_peak, 0.0, "guitar leaked inside count-in bar! peak={count_in_peak}");

    // Cross into real Bar 1 Beat 1
    let _ = p.process_synth_only(512, Some(&mut buf[bar_frames..bar_frames + 512]));
    let tf1 = p.trainer_frame();
    assert_eq!(tf1.in_count_in, 0, "expected real Bar 1 Beat 1 to exit count-in");
    assert_eq!(tf1.practice_bar, 0, "expected Bar 1 (practice_bar=0), got {}", tf1.practice_bar);
    assert_eq!(tf1.current_bpm_milli, 120_000, "tempo ramp must NOT fire on Bar 1 Beat 1");
    assert_eq!(tf1.active_chord_slot, 0);
    assert_eq!(tf1.active_step, 0);
    let bar1_peak = buf[bar_frames..bar_frames + 512].iter().fold(0.0f32, |m, &s| m.max(s.abs()));
    assert!(bar1_peak > 0.01, "expected Bar 1 Beat 1 guitar attack, peak={bar1_peak}");
    println!("COUNT-IN OK: bar0 peak={count_in_peak:.6}, bar1_beat1 practice_bar={} bpm={} peak={bar1_peak:.4}", tf1.practice_bar, tf1.current_bpm_milli);
}

#[test]
fn rest_damps_strings_while_tie_sustains() {
    let steel = load_bank("steel_guitar.tnbank", 0);
    let sr = 48_000u32;

    let render = |pat_id: &str| -> Vec<f32> {
        let mut p = TonusPipeline::new(sr).unwrap();
        p.set_sample_bank(steel.clone());
        p.set_mix(1.0, 0.0, 0.0);
        let mut cfg = TrainerConfig::default();
        cfg.mode = 1;
        cfg.pattern_index = find_pattern_index(pat_id).unwrap() as u16;
        cfg.chord_count = 1;
        cfg.beats_per_chord = 4;
        cfg.base_bpm_milli = 84_000;
        p.configure_trainer(cfg);
        p.trainer_transport(0);
        let frames = sr as usize;
        let mut out = vec![0.0f32; frames];
        let mut pos = 0usize;
        while pos < frames {
            let chunk = (frames - pos).min(512);
            let _ = p.process_synth_only(chunk, Some(&mut out[pos..pos + chunk]));
            pos += chunk;
        }
        out
    };

    // Pop 16th has D(2,All) on step 0 then tie() on steps 1,2,3 -> rings loud at 400 ms!
    // Freddie Green has D(2,Bass) on step 0 then rest() on step 1 -> damped at 400 ms!
    let sustain = render("strum-pop-16th-groove");
    let damped = render("strum-freddie-green");
    let rms = |b: &[f32]| -> f64 {
        let sl = &b[24_000..28_000]; // 500..583 ms
        (sl.iter().map(|&x| (x as f64) * (x as f64)).sum::<f64>() / sl.len() as f64).sqrt()
    };
    let r_sus = rms(&sustain);
    let r_dmp = rms(&damped);
    println!("REST VS TIE: tie_rms={r_sus:.4} rest_rms={r_dmp:.5}");
    assert!(r_sus > r_dmp * 5.0, "expected Tie sustain ({r_sus:.4}) >> Rest damped ({r_dmp:.5})");
}
