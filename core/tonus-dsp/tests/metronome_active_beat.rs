use tonus_dsp::metronome::{MetroConfig, MetronomeClock};
use tonus_dsp::pipeline::TonusPipeline;

#[test]
fn metronome_active_beat_matches_emitted_event_on_beat_one() {
    let mut clock = MetronomeClock::new(48_000);
    let cfg = MetroConfig {
        bpm_milli: 120_000, // 24,000 samples per quarter note @ 48 kHz
        time_sig_num: 4,
        time_sig_den: 4,
        compound_6_8: false,
        bpm_reference: 0,
        subdivision: 1,
        swing_bps: 5000,
        voice: 0,
        accents: [2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        trainer_enabled: false,
        trainer_bars_per_step: 4,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    };
    clock.configure(cfg);
    clock.transport(0); // START

    let mut events = [tonus_dsp::metronome::MetroEvent {
        offset_frames: 0,
        beat_index: 0,
        sub_index: 0,
        bar_count: 0,
        accent: 0,
        is_sub: false,
        lane: 0,
        is_gap: false,
    }; 8];

    // Beat 0 (Beat 1, strong accent == 2) fires immediately on first advance.
    let n = clock.advance(512, &mut events);
    assert_eq!(n, 1);
    assert_eq!(events[0].beat_index, 0);
    assert_eq!(events[0].accent, 2);
    assert_eq!(events[0].bar_count, 0);
    assert_eq!(clock.active_beat_index(), 0);
    assert_eq!(clock.active_bar_count(), 0);
    // Internal cursor has already moved to slot 1 for the next tick.
    assert_eq!(clock.beat_index(), 1);

    // Advance just past Beat 1 (Beat 2, accent == 1) at sample 24,000.
    let n2 = clock.advance(24_000, &mut events);
    assert_eq!(n2, 1);
    assert_eq!(events[0].beat_index, 1);
    assert_eq!(events[0].accent, 1);
    assert_eq!(clock.active_beat_index(), 1);
    assert_eq!(clock.active_bar_count(), 0);
}

#[test]
fn pipeline_tuner_frame_reports_beat_zero_while_accent_plays() {
    let mut pipe = TonusPipeline::new(48_000).expect("pipeline init");
    let cfg = MetroConfig {
        bpm_milli: 120_000,
        time_sig_num: 4,
        time_sig_den: 4,
        compound_6_8: false,
        bpm_reference: 0,
        subdivision: 1,
        swing_bps: 5000,
        voice: 0,
        accents: [2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        trainer_enabled: false,
        trainer_bars_per_step: 4,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    };
    pipe.configure_metro(cfg);
    pipe.metro_transport(0); // START

    let mut out = vec![0.0f32; 512];
    let f0 = pipe.process_synth_only(512, Some(&mut out));
    assert_eq!(f0.metro_beat_index, 0, "Beat 1 accent must light Beat 1 dot (index 0), not Beat 2");
    assert_eq!(f0.metro_bar_count, 0);

    // Advance 24,000 total samples to trigger Beat 1 (Beat 2).
    let mut remaining = 24_000 - 512 + 512;
    let mut last = f0;
    while remaining > 0 {
        let step = remaining.min(512);
        last = pipe.process_synth_only(step, Some(&mut out[..step]));
        remaining -= step;
    }
    assert_eq!(last.metro_beat_index, 1, "Beat 2 must light Beat 2 dot (index 1)");
    assert_eq!(last.metro_bar_count, 0);

    // Advance 48,000 more samples to trigger Beats 2 & 3 (still bar 0).
    let mut rem_bar = 48_000;
    while rem_bar > 0 {
        let step = rem_bar.min(512);
        last = pipe.process_synth_only(step, Some(&mut out[..step]));
        rem_bar -= step;
    }
    assert_eq!(last.metro_beat_index, 3, "Beat 4 must still show index 3 in bar 0");
    assert_eq!(last.metro_bar_count, 0);

    // Advance 24,000 more samples to trigger Bar 2 Beat 1 (index 0, bar_count 1).
    let mut rem_next = 24_000;
    while rem_next > 0 {
        let step = rem_next.min(512);
        last = pipe.process_synth_only(step, Some(&mut out[..step]));
        rem_next -= step;
    }
    assert_eq!(last.metro_beat_index, 0, "Bar 2 Beat 1 must light index 0");
    assert_eq!(last.metro_bar_count, 1);
}

#[test]
fn compound_6_8_honors_custom_accents_dotted_quarter_and_eighth() {
    let mut events = [tonus_dsp::metronome::MetroEvent {
        offset_frames: 0,
        beat_index: 0,
        sub_index: 0,
        bar_count: 0,
        accent: 0,
        is_sub: false,
        lane: 0,
        is_gap: false,
    }; 16];

    // 1. Dotted-quarter reference: beat 0 -> slot 0, beat 1 -> slot 3 (default 2 maps to secondary 3).
    let mut clock = MetronomeClock::new(48_000);
    let mut accents = [2u8, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];
    clock.configure(MetroConfig {
        bpm_milli: 60_000, // 48,000 frames per dotted-quarter macro beat -> 16,000 per eighth sub
        time_sig_num: 6,
        time_sig_den: 8,
        compound_6_8: true,
        bpm_reference: 1,
        subdivision: 1,
        swing_bps: 5000,
        voice: 0,
        accents,
        trainer_enabled: false,
        trainer_bars_per_step: 4,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    });
    clock.transport(0);
    let n = clock.advance(48_000 * 2 - 1, &mut events);
    assert_eq!(n, 6);
    assert_eq!(
        events[..6].iter().map(|e| (e.beat_index, e.sub_index, e.accent, e.is_sub)).collect::<Vec<_>>(),
        vec![
            (0, 0, 2, false),
            (0, 1, 0, true),
            (0, 2, 0, true),
            (1, 0, 3, false),
            (1, 1, 0, true),
            (1, 2, 0, true),
        ]
    );

    // Muting slot 0 and weakening slot 3 must take effect live.
    accents[0] = 0;
    accents[3] = 1;
    clock.configure(MetroConfig {
        bpm_milli: 60_000,
        time_sig_num: 6,
        time_sig_den: 8,
        compound_6_8: true,
        bpm_reference: 1,
        subdivision: 1,
        swing_bps: 5000,
        voice: 0,
        accents,
        trainer_enabled: false,
        trainer_bars_per_step: 4,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    });
    clock.transport(2); // RESET
    clock.transport(0); // START
    let n_mut = clock.advance(48_000 * 2 - 1, &mut events);
    assert_eq!(n_mut, 6);
    assert_eq!(events[0].accent, 0);
    assert_eq!(events[3].accent, 1);

    // 2. Eighth-note reference: all 6 beat dots honor cfg.accents individually.
    let mut clock8 = MetronomeClock::new(48_000);
    clock8.configure(MetroConfig {
        bpm_milli: 120_000, // 24,000 frames per eighth beat
        time_sig_num: 6,
        time_sig_den: 8,
        compound_6_8: true,
        bpm_reference: 2,
        subdivision: 1,
        swing_bps: 5000,
        voice: 0,
        accents: [2, 0, 1, 2, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        trainer_enabled: false,
        trainer_bars_per_step: 4,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    });
    clock8.transport(0);
    let n8 = clock8.advance(24_000 * 6 - 1, &mut events);
    assert_eq!(n8, 6);
    assert_eq!(
        events[..6].iter().map(|e| e.accent).collect::<Vec<_>>(),
        vec![2, 0, 1, 3, 1, 0]
    );
}

#[test]
fn pipeline_block_split_places_click_at_exact_sample_offset() {
    use tonus_dsp::metronome::MetroAdvancedConfig;

    let mut pipe = TonusPipeline::new(48_000).expect("pipeline init");
    let cfg = MetroConfig {
        bpm_milli: 120_000, // 24,000 samples/beat @ 48 kHz
        time_sig_num: 4,
        time_sig_den: 4,
        compound_6_8: false,
        bpm_reference: 0,
        subdivision: 1,
        swing_bps: 5000,
        voice: 0,
        accents: [2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        trainer_enabled: false,
        trainer_bars_per_step: 4,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    };
    pipe.configure_metro(cfg);
    pipe.metro_transport(0);

    // Process 6 blocks of 4096 frames (= 24,576 frames). Beat 2 MUST start at sample 24,000 exact!
    // Block index 5 covers global frames [20_480 .. 24_576), so offset inside block 5 = 3,520.
    let mut all = Vec::with_capacity(4096 * 6);
    for _ in 0..6 {
        let mut buf = vec![0.0f32; 4096];
        let _ = pipe.process_synth_only(4096, Some(&mut buf));
        all.extend_from_slice(&buf);
    }
    let before = all[23_990..24_000].iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    let after = all[24_000..24_040].iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    assert!(before < 1e-4, "expected silence before exact beat 2 offset 24000, got peak {before}");
    assert!(after > 0.01, "expected click onset immediately at sample 24000, got peak {after}");

    // Dual-slot simultaneous polyrhythm clicks: lane 0 + lane 1 energy exceeds lane 0 alone.
    let mut pipe_single = TonusPipeline::new(48_000).unwrap();
    pipe_single.configure_metro(cfg);
    pipe_single.metro_transport(0);
    let mut single_buf = vec![0.0f32; 512];
    let _ = pipe_single.process_synth_only(512, Some(&mut single_buf));
    let single_e: f32 = single_buf.iter().map(|x| x * x).sum();

    let mut pipe_poly = TonusPipeline::new(48_000).unwrap();
    pipe_poly.configure_metro(cfg);
    let mut adv = MetroAdvancedConfig::default();
    adv.enabled = true;
    adv.beat_count = 4;
    adv.poly_enabled = true;
    adv.poly_pulses = 3;
    adv.poly_voice = 3;
    pipe_poly.configure_metro_advanced(adv);
    pipe_poly.metro_transport(0);
    let mut poly_buf = vec![0.0f32; 512];
    let _ = pipe_poly.process_synth_only(512, Some(&mut poly_buf));
    let poly_e: f32 = poly_buf.iter().map(|x| x * x).sum();
    assert!(poly_e > single_e * 1.1, "expected dual-slot polyrhythm click energy ({poly_e}) > single ({single_e})");

    // Gap drill (play=1, mute=1): bar 0 clicks, bar 1 is strictly silent with flag 0x10 set.
    let mut pipe_gap = TonusPipeline::new(48_000).unwrap();
    pipe_gap.configure_metro(cfg);
    let mut gadv = MetroAdvancedConfig::default();
    gadv.enabled = true;
    gadv.beat_count = 4;
    gadv.gap_play_bars = 1;
    gadv.gap_mute_bars = 1;
    pipe_gap.configure_metro_advanced(gadv);
    pipe_gap.metro_transport(0);

    let mut bar0_peak = 0.0f32;
    let mut bar1_peak = 0.0f32;
    let mut bar1_gap_flag_seen = false;
    // Bar = 96,000 samples. Check first 4096 of bar 0, drain past click tails, check middle of bar 1.
    for i in 0..46 {
        let mut buf = vec![0.0f32; 4096];
        let f = pipe_gap.process_synth_only(4096, Some(&mut buf));
        let peak = buf.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
        if i == 0 { bar0_peak = peak; }
        if f.metro_bar_count == 1 && (f.metro_event_flags & 0x10) != 0 {
            bar1_gap_flag_seen = true;
        }
        // Well inside bar 1 (e.g. blocks 28..45 = samples 114k..188k, well past bar 0 click tail)
        if i >= 28 && i <= 44 && peak > bar1_peak {
            bar1_peak = peak;
        }
    }
    assert!(bar0_peak > 0.05, "expected audible click in bar 0, got {bar0_peak}");
    assert!(bar1_gap_flag_seen, "expected metro_event_flags & 0x10 during muted gap bar");
    assert!(bar1_peak < 1e-4, "expected silent audio during muted gap bar, got {bar1_peak}");
}
