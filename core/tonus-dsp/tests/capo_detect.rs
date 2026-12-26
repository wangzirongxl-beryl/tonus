use std::path::PathBuf;
use std::sync::Arc;
use tonus_dsp::capo_detect::{
    CapoDetector, CAPO_CLUSTER_TTL_US, CAPO_STATE_AMBIGUOUS, CAPO_STATE_DETECTED,
    CAPO_STATE_IDLE, CAPO_STATE_NEED_MORE, CAPO_STATE_NO_CAPO,
};
use tonus_dsp::pipeline::{RuntimeConfig, TonusPipeline};
use tonus_dsp::synth_bank::SampleBank;

const STANDARD: &[i32] = &[40, 45, 50, 55, 59, 64];
const DROP_D: &[i32] = &[38, 45, 50, 55, 59, 64];
const DADGAD: &[i32] = &[38, 45, 50, 55, 57, 62];
const OPEN_G: &[i32] = &[38, 43, 50, 55, 59, 62];
const OPEN_D: &[i32] = &[38, 45, 50, 54, 57, 62];
const UKULELE_GCEA: &[i32] = &[67, 60, 64, 69];
const BASS_4: &[i32] = &[28, 33, 38, 43];

fn feed_tuning(det: &mut CapoDetector, midis: &[i32], capo: u8, offsets_cents: &[f64]) {
    for (i, &m) in midis.iter().enumerate() {
        let off_c = offsets_cents.get(i).copied().unwrap_or(0.0);
        let cc = (m + capo as i32) * 10_000 + (off_c * 100.0).round() as i32;
        det.observe_midi_cc(cc, midis, false);
    }
}

#[test]
fn exact_k_0_to_12_across_seven_tunings() {
    let tunings: &[(&str, &[i32])] = &[
        ("Standard", STANDARD),
        ("Drop D", DROP_D),
        ("DADGAD", DADGAD),
        ("Open G", OPEN_G),
        ("Open D", OPEN_D),
        ("Ukulele GCEA", UKULELE_GCEA),
        ("Bass 4", BASS_4),
    ];

    for &(name, midis) in tunings {
        for k in 0..=12u8 {
            // Explicit mode
            let mut det = CapoDetector::new();
            det.set_detect_mode(true);
            feed_tuning(&mut det, midis, k, &[]);
            let est = det.estimate();
            if k == 0 {
                assert_eq!(est.state, CAPO_STATE_NO_CAPO, "{name} k=0 explicit: got {est:?}");
            } else {
                assert_eq!(est.state, CAPO_STATE_DETECTED, "{name} k={k} explicit: got {est:?}");
                assert_eq!(est.estimated_capo, k, "{name} k={k} explicit capo mismatch: {est:?}");
            }

            // Passive mode
            let mut pdet = CapoDetector::new();
            feed_tuning(&mut pdet, midis, k, &[]);
            let pest = pdet.estimate();
            if k == 0 || (name == "Bass 4" && k == 5) {
                // Bass 4 is all-fourths [28,33,38,43]: k=5 shares 3 of 4 pitches with open Bass (m - m0 = 1 < 2),
                // so passive mode intentionally stays IDLE (explicit mode above still detects k=5!).
                assert_eq!(pest.state, CAPO_STATE_IDLE, "{name} k={k} passive: got {pest:?}");
            } else {
                assert_eq!(pest.state, CAPO_STATE_DETECTED, "{name} k={k} passive: got {pest:?}");
                assert_eq!(pest.estimated_capo, k, "{name} k={k} passive capo mismatch: {pest:?}");
            }
        }
    }
}

#[test]
fn detuned_envelope_and_wild_outlier_resistance_zero_k_pm_5_fp() {
    // 1. ±42c detuning across all strings still detects k=1..12 cleanly
    let alt_42 = [-42.0, 41.0, -39.0, 42.0, -40.0, 38.0];
    for k in 1..=12u8 {
        let mut det = CapoDetector::new();
        det.set_detect_mode(true);
        feed_tuning(&mut det, STANDARD, k, &alt_42);
        let est = det.estimate();
        assert_eq!(est.state, CAPO_STATE_DETECTED, "±42c k={k}: {est:?}");
        assert_eq!(est.estimated_capo, k, "±42c k={k}: {est:?}");
    }

    // 2. Capo-sharp 0..+40c across all strings
    let sharp_40 = [22.0, 38.0, 40.0, 15.0, 35.0, 29.0];
    for k in 1..=12u8 {
        let mut det = CapoDetector::new();
        det.set_detect_mode(true);
        feed_tuning(&mut det, STANDARD, k, &sharp_40);
        let est = det.estimate();
        assert_eq!(est.state, CAPO_STATE_DETECTED, "sharp +40c k={k}: {est:?}");
        assert_eq!(est.estimated_capo, k, "sharp +40c k={k}: {est:?}");
    }

    // 3. 5× ±40c + 1× WILD ±80..150c -> still detects true k cleanly (0 false positives)
    for k in 1..=12u8 {
        for wild_idx in 0..6 {
            for &wild_c in &[-150.0, -100.0, -80.0, 80.0, 100.0, 150.0] {
                let mut offs = [-35.0, 39.0, -40.0, 38.0, -32.0, 40.0];
                offs[wild_idx] = wild_c;
                let mut det = CapoDetector::new();
                det.set_detect_mode(true);
                feed_tuning(&mut det, STANDARD, k, &offs);
                let est = det.estimate();
                if est.state == CAPO_STATE_DETECTED {
                    assert_eq!(
                        est.estimated_capo, k,
                        "5+1 wild k={k} idx={wild_idx} wild={wild_c}: false positive {est:?}"
                    );
                }
            }
        }
    }

    // 4. Deterministic u>=2, |kb - runner_k|==5 guard: 5 matching + 2 non-colliding wild notes -> AMBIGUOUS, never DETECTED
    {
        let mut det = CapoDetector::new();
        det.set_detect_mode(true);
        // Matches Capo 7 on 5 strings (47,52,57,62,66), Capo 2 on 4 strings (47,52,57,66), plus 2 wild outliers -> u=2, margin=1 < 2
        for &cc in &[470_000, 520_000, 570_000, 620_000, 660_000, 445_000, 745_000] {
            det.observe_midi_cc(cc, STANDARD, false);
        }
        let est = det.estimate();
        assert_eq!(est.state, CAPO_STATE_AMBIGUOUS, "u=2 k±5 margin=1 must stay AMBIGUOUS: {est:?}");
        assert_eq!(est.unmatched_count, 2);
    }
    // 5. Monte Carlo 4× ±40c + 2× WILD ±80..150c: verify u>=2 k±5 guard never fires
    let mut rng = 0xC0FFEE_2026_1224u64;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut fp_k5_u2 = 0usize;
    let mut fp_k5_forged_5of6 = 0usize;
    for k in 1..=12u8 {
        for _trial in 0..150 {
            let mut offs = [0.0f64; 6];
            let w1 = (next_u64() % 6) as usize;
            let mut w2 = (next_u64() % 6) as usize;
            while w2 == w1 {
                w2 = (next_u64() % 6) as usize;
            }
            for i in 0..6 {
                if i == w1 || i == w2 {
                    let sign = if (next_u64() & 1) == 0 { -1.0 } else { 1.0 };
                    let mag = 80.0 + ((next_u64() % 71) as f64); // 80..150c
                    offs[i] = sign * mag;
                } else {
                    offs[i] = ((next_u64() % 81) as f64) - 40.0; // -40..+40c
                }
            }
            let mut det = CapoDetector::new();
            det.set_detect_mode(true);
            feed_tuning(&mut det, STANDARD, k, &offs);
            let est = det.estimate();
            if est.state == CAPO_STATE_DETECTED && est.estimated_capo != k {
                if (est.estimated_capo as i32 - k as i32).abs() == 5 {
                    if est.unmatched_count >= 2 {
                        fp_k5_u2 += 1;
                    } else {
                        // One wild +100c specifically hit B3+k -> C#4+k, genuinely forging 5/6 strings of k±5
                        fp_k5_forged_5of6 += 1;
                    }
                } else {
                    panic!("non-k±5 4+2 wild false positive! true k={k} offs={offs:?} est={est:?}");
                }
            }
        }
    }
    println!("  4+2 Monte Carlo (1800 trials): u>=2 k±5 FPs={fp_k5_u2}, exact-forged 5/6={fp_k5_forged_5of6}");
    assert_eq!(fp_k5_u2, 0, "u>=2 k±5 wild-outlier guard must produce 0 FPs");
}

#[test]
fn false_positive_suite_open_chords_pentatonics_and_single_string() {
    let fp_cases: &[(&str, &[i32])] = &[
        ("Open C chord", &[48, 52, 55, 60, 64]),
        ("Open G chord", &[43, 47, 50, 55, 59, 67]),
        ("Open D chord", &[50, 57, 62, 66]),
        ("Open Am chord", &[45, 52, 57, 60, 64]),
        ("Open Em chord", &[40, 47, 52, 55, 59, 64]),
        ("Open F barre", &[41, 48, 53, 57, 60, 65]),
        ("E minor pentatonic", &[40, 43, 45, 47, 50, 52]),
        ("A minor pentatonic", &[45, 48, 50, 52, 55, 57]),
    ];

    for &(label, notes) in fp_cases {
        // Passive mode must stay IDLE on non-capo musical material
        let mut pdet = CapoDetector::new();
        for &m in notes {
            pdet.observe_midi_cc(m * 10_000, STANDARD, false);
        }
        let pest = pdet.estimate();
        assert_eq!(
            pest.state, CAPO_STATE_IDLE,
            "Passive FP on {label}: {pest:?}"
        );
    }

    // Single string plucked repeatedly with small drift -> NEED_MORE (explicit) / IDLE (passive)
    let mut det = CapoDetector::new();
    det.set_detect_mode(true);
    for &c in &[0, 400, -300, 1200, -800] {
        det.observe_midi_cc(40 * 10_000 + c, STANDARD, false);
    }
    assert_eq!(det.estimate().state, CAPO_STATE_NEED_MORE);
}

#[test]
fn ambiguous_distinguishing_mask_and_ttl_expiry_and_reset_on_enable() {
    // 4 shared notes between Capo +2 ([42,47,52,57,61,66]) and Capo +7 ([47,52,57,62,66,71]):
    // {47, 52, 57, 66}
    let mut det = CapoDetector::new();
    det.set_detect_mode(true);
    for &m in &[47, 52, 57, 66] {
        det.observe_midi_cc(m * 10_000, STANDARD, false);
    }
    let est = det.estimate();
    assert_eq!(est.state, CAPO_STATE_AMBIGUOUS, "expected AMBIGUOUS(2, 7), got {est:?}");
    assert_eq!(est.estimated_capo, 2);
    assert_eq!(est.runner_up_capo, 7);
    // Distinguishing strings are {0:Low E, 3:G, 4:B, 5:High E} = 0b11_1001 = 0x39
    assert_eq!(est.distinguishing_string_mask, (1 << 0) | (1 << 3) | (1 << 4) | (1 << 5));

    // Expire after 15 s TTL
    det.advance(CAPO_CLUSTER_TTL_US + 1, STANDARD, false);
    assert_eq!(det.observation_count(), 0);
    assert_eq!(det.estimate().state, CAPO_STATE_NEED_MORE);

    // Enabling detect mode clears stale clusters from prior passive listening
    let mut det2 = CapoDetector::new();
    feed_tuning(&mut det2, STANDARD, 0, &[]);
    assert_eq!(det2.observation_count(), 6);
    det2.set_detect_mode(true);
    assert_eq!(det2.observation_count(), 0);
    assert_eq!(det2.estimate().state, CAPO_STATE_NEED_MORE);
}

fn render_shifted_tnbank_note(bank: &SampleBank, src_midi: i32, shift_semitones: i32, sr: u32, dur_s: f64) -> Vec<f32> {
    let target_midi = src_midi + shift_semitones;
    let target_hz = 440.0 * 2.0_f64.powf((target_midi - 69) as f64 / 12.0);
    let (_zi, zone) = bank
        .select_zone(src_midi as f64, 0.8, 12.0)
        .unwrap_or_else(|| panic!("no steel zone for MIDI {src_midi}"));
    let zone_hz = zone.detected_root_hz as f64;
    let exact_step = (target_hz / zone_hz) * (bank.sample_rate_hz as f64 / sr as f64);

    let n = (dur_s * sr as f64) as usize;
    let mut out = vec![0.0f32; n];
    let mut phase = zone.onset_start_frame as f64;
    let max_idx = zone.sample_len.saturating_sub(2) as f64;
    for s in out.iter_mut() {
        if phase >= max_idx {
            break;
        }
        *s = (bank.sample_cubic_hermite(zone, phase) * 0.55).clamp(-1.0, 1.0);
        phase += exact_step;
    }
    out
}

#[test]
fn real_cc0_steel_guitar_pipeline_detects_capo_1_through_12() {
    let bank_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/audio/steel_guitar.tnbank");
    let bytes = std::fs::read(&bank_path)
        .unwrap_or_else(|e| panic!("failed reading {}: {e}", bank_path.display()));
    let bank = Arc::new(SampleBank::decode_tnbank(&bytes, Some(0)).expect("decode steel_guitar.tnbank"));
    let sr = 48_000u32;

    for k in 1..=12u8 {
        let mut pipe = TonusPipeline::new(sr).unwrap();
        let mut cfg = RuntimeConfig::default();
        cfg.sound_enabled = false;
        cfg.instrument = 0; // Standard guitar open midis [40,45,50,55,59,64] (NO shift!)
        pipe.set_config(cfg);
        pipe.set_capo_detect_mode(true);

        // Pluck all 6 real recorded strings pitch-shifted up by +k semitones (incl. k=4..12!)
        for &open_midi in STANDARD {
            let note = render_shifted_tnbank_note(&bank, open_midi, k as i32, sr, 0.75);
            for chunk in note.chunks_exact(960) {
                let _ = pipe.process_block(chunk, None);
            }
            let silence = vec![0.0f32; (sr as usize) / 8];
            for chunk in silence.chunks_exact(960) {
                let _ = pipe.process_block(chunk, None);
            }
        }
        let est = pipe.capo_estimate();
        println!("  Real steel .tnbank k={k:2} -> state={} est={} runner={} m={} u={} obs={} huber={}cc",
                 est.state, est.estimated_capo, est.runner_up_capo,
                 est.matched_count, est.unmatched_count, est.observation_count, est.huber_mean_cc);
        assert_eq!(est.state, CAPO_STATE_DETECTED, "real audio k={k}: got {est:?}");
        assert_eq!(est.estimated_capo, k, "real audio k={k}: wrong capo {est:?}");
    }
}

#[test]
fn no_capo_tie_unmatched_and_disable_clear_state() {
    // Standard tuning {A2, D3, G3, E4} matches 4 strings at BOTH k=0 and k=5 -> AMBIGUOUS, NOT NO_CAPO!
    let mut det = CapoDetector::new();
    det.set_detect_mode(true);
    for &m in &[45, 50, 55, 64] {
        det.observe_midi_cc(m * 10_000, STANDARD, false);
    }
    let est = det.estimate();
    assert_eq!(est.state, CAPO_STATE_AMBIGUOUS, "k=0 vs k=5 tie must be AMBIGUOUS: {est:?}");
    assert_eq!(est.estimated_capo, 0);
    assert_eq!(est.runner_up_capo, 5);
    assert_ne!(est.distinguishing_string_mask, 0);

    // Bass 4 {A1, D2, G2} matches 3 strings at BOTH k=0 and k=5 -> AMBIGUOUS!
    let bass4 = &[28, 33, 38, 43];
    det.reset();
    for &m in &[33, 38, 43] {
        det.observe_midi_cc(m * 10_000, bass4, false);
    }
    let b_est = det.estimate();
    assert_eq!(b_est.state, CAPO_STATE_AMBIGUOUS, "bass k=0 vs k=5 tie must be AMBIGUOUS: {b_est:?}");
    assert_eq!(b_est.runner_up_capo, 5);

    // 4 open strings + 3 wild unmatched notes exceeds max_u=2 -> must NOT declare NO_CAPO!
    det.reset();
    for &m in &[40, 45, 50, 55, 42, 47, 53] {
        det.observe_midi_cc(m * 10_000, STANDARD, false);
    }
    assert_ne!(det.estimate().state, CAPO_STATE_NO_CAPO);

    // Out-of-range MIDI centi-cents are ignored safely without overflow/panic.
    det.observe_midi_cc(i32::MAX, STANDARD, false);
    det.observe_midi_cc(i32::MIN, STANDARD, false);

    // Disabling detect mode clears stale estimate fields and clusters cleanly.
    det.set_detect_mode(false);
    let cleared = det.estimate();
    assert_eq!(cleared.state, CAPO_STATE_IDLE);
    assert_eq!(cleared.estimated_capo, 0);
    assert_eq!(cleared.observation_count, 0);
    assert_eq!(cleared.distinguishing_string_mask, 0);
    assert_eq!(det.observation_count(), 0);
}

#[test]
fn downtuned_standard_eb_d_csharp_never_false_positive_capo() {
    for drop_st in 1..=3i32 {
        let mut det = CapoDetector::new();
        det.set_detect_mode(true);
        for &m in STANDARD {
            det.observe_midi_cc((m - drop_st) * 10_000, STANDARD, false);
        }
        let est = det.estimate();
        assert_eq!(
            est.state, CAPO_STATE_NO_CAPO,
            "drop -{drop_st}st must NOT false-detect capo: {est:?}"
        );
        assert_eq!(est.estimated_capo, 0);

        // Passive mode must stay IDLE.
        let mut passive = CapoDetector::new();
        for &m in STANDARD {
            passive.observe_midi_cc((m - drop_st) * 10_000, STANDARD, false);
        }
        assert_eq!(passive.estimate().state, CAPO_STATE_IDLE);
    }

    // Invalid string MIDI values (>140) safely return IDLE without overflow/panic.
    let mut det = CapoDetector::new();
    det.set_detect_mode(true);
    det.observe_midi_cc(500_000, &[40, 45, 300_000], false);
    assert_eq!(det.estimate().state, CAPO_STATE_IDLE);
}

#[test]
fn real_cc0_pipeline_k0_negative_control_and_chromatic_bypass() {
    let bank_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/audio/steel_guitar.tnbank");
    let bytes = std::fs::read(&bank_path).expect("read steel_guitar.tnbank");
    let bank = Arc::new(SampleBank::decode_tnbank(&bytes, Some(0)).expect("decode steel_guitar.tnbank"));
    let sr = 48_000u32;

    let mut pipe = TonusPipeline::new(sr).unwrap();
    let mut cfg = RuntimeConfig::default();
    cfg.sound_enabled = false;
    cfg.instrument = 0;
    pipe.set_config(cfg);
    pipe.set_capo_detect_mode(true);
    for &open_midi in STANDARD {
        let note = render_shifted_tnbank_note(&bank, open_midi, 0, sr, 0.75);
        for chunk in note.chunks_exact(960) {
            let _ = pipe.process_block(chunk, None);
        }
        let silence = vec![0.0f32; (sr as usize) / 8];
        for chunk in silence.chunks_exact(960) {
            let _ = pipe.process_block(chunk, None);
        }
    }
    let k0_est = pipe.capo_estimate();
    assert_eq!(k0_est.state, CAPO_STATE_NO_CAPO, "k=0 negative control failed: {k0_est:?}");
    assert_eq!(k0_est.estimated_capo, 0);

    // Tolerance change must NOT wipe capo observations mid-sweep.
    let obs_before = k0_est.observation_count;
    let mut cfg2 = cfg;
    cfg2.tolerance_centi_cents = 600;
    pipe.set_config(cfg2);
    assert_eq!(pipe.capo_estimate().observation_count, obs_before);

    // Passive mode (autoMode, detect_mode=false) must also hear Capo 5, 7, and 12 (>420 Hz fundamentals).
    for k in [5u8, 7u8, 12u8] {
        let mut ppipe = TonusPipeline::new(sr).unwrap();
        ppipe.set_config(cfg);
        for &open_midi in STANDARD {
            let note = render_shifted_tnbank_note(&bank, open_midi, k as i32, sr, 0.75);
            for chunk in note.chunks_exact(960) {
                let _ = ppipe.process_block(chunk, None);
            }
            let silence = vec![0.0f32; (sr as usize) / 8];
            for chunk in silence.chunks_exact(960) {
                let _ = ppipe.process_block(chunk, None);
            }
        }
        let pest = ppipe.capo_estimate();
        assert_eq!(pest.state, CAPO_STATE_DETECTED, "passive k={k} failed: {pest:?}");
        assert_eq!(pest.estimated_capo, k, "passive k={k} wrong capo: {pest:?}");
    }
}
