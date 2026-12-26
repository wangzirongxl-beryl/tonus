//! Concurrent native SPSC command-ring stress, FIFO ordering, overflow, and pre-render tests.

#![allow(unsafe_code)]

use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use tonus_ffi::*;

struct EnginePtr(*mut TonusEngine);
unsafe impl Send for EnginePtr {}
unsafe impl Sync for EnginePtr {}

fn make_engine(max_block: u32) -> Arc<EnginePtr> {
    let cfg = TonusEngineConfig {
        sample_rate_hz: 48_000,
        max_block_frames: max_block,
        a4_milli_hz: 440_000,
        instrument: 0,
        string_material: 0,
        temperament: 0,
        route_is_speaker: 0,
    };
    let mut eng: *mut TonusEngine = ptr::null_mut();
    let st = unsafe { tonus_engine_new(&cfg, &mut eng) };
    assert_eq!(st, TonusStatus::TonusOk);
    assert!(!eng.is_null());
    Arc::new(EnginePtr(eng))
}

fn default_runtime(a4_milli_hz: u32) -> TonusRuntimeConfig {
    TonusRuntimeConfig {
        a4_milli_hz,
        tolerance_centi_cents: 400,
        chime_blank_ms: 900,
        noise_gate_rms: 0.002,
        manual_string_index: -1,
        instrument: 0,
        string_material: 0,
        temperament: 0,
        accidental_pref: 0,
        sound_enabled: 1,
        route_is_speaker: 0,
        num_strings: 6,
        _pad0: 0,
        string_midis: [40, 45, 50, 55, 59, 64, 0, 0, 0, 0, 0, 0],
    }
}

fn default_metro(bpm_milli: u32) -> TonusMetroConfig {
    TonusMetroConfig {
        bpm_milli,
        time_sig_num: 4,
        time_sig_den: 4,
        compound_6_8: 0,
        bpm_reference: 0,
        subdivision: 1,
        voice: 0,
        swing_bps: 5000,
        accents: [2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        trainer_enabled: 0,
        trainer_bars_per_step: 4,
        _pad0: 0,
        trainer_target_bpm_milli: 140_000,
        trainer_step_bpm_milli: 2_000,
    }
}

#[test]
fn fifo_ordering_and_deterministic_overflow() {
    let eng = make_engine(512);
    let raw = eng.0;

    // Enqueue ordered sequence: mute then unmute, BPM 90 -> 145, start metronome.
    let mix_mute = TonusMixConfig { guitar_gain: 0.0, metro_gain: 0.0, chime_gain: 0.0 };
    let mix_loud = TonusMixConfig { guitar_gain: 0.0, metro_gain: 1.0, chime_gain: 0.0 };
    assert_eq!(unsafe { tonus_engine_set_mix(raw, &mix_mute) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_engine_set_mix(raw, &mix_loud) }, TonusStatus::TonusOk);
    let m90 = default_metro(90_000);
    let m145 = default_metro(145_000);
    assert_eq!(unsafe { tonus_metro_configure(raw, &m90) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_configure(raw, &m145) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 0) }, TonusStatus::TonusOk);

    let mut out = [0.0f32; 512];
    let mut frame = TonusTunerFrame::default();
    assert_eq!(
        unsafe { tonus_engine_process_synth_only(raw, out.as_mut_ptr(), 512, &mut frame) },
        TonusStatus::TonusOk
    );
    assert_eq!(frame.metro_bpm_milli, 145_000, "FIFO order must apply last BPM (145)");
    let peak = out.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    assert!(peak > 0.05, "FIFO order must apply unmuted mix before click render (peak={peak})");

    // Re-reverse: loud then mute must yield silence on next downbeat reset.
    assert_eq!(unsafe { tonus_engine_set_mix(raw, &mix_loud) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_engine_set_mix(raw, &mix_mute) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 2) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 0) }, TonusStatus::TonusOk);
    // Allow 3ms exponential gain slew down over a few blocks before checking silence.
    for _ in 0..4 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, out.as_mut_ptr(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
    }
    let muted_peak = out.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    assert!(muted_peak < 1e-4, "expected muted click after slew, got {muted_peak}");

    // Deterministic overflow: ring holds exactly 256 commands; #257 returns TONUS_ERR_QUEUE_FULL.
    for i in 0..256u32 {
        let mc = default_metro(60_000 + i * 500);
        assert_eq!(
            unsafe { tonus_metro_configure(raw, &mc) },
            TonusStatus::TonusOk,
            "expected slot {i} to enqueue"
        );
    }
    let overflow_mc = default_metro(210_000);
    assert_eq!(
        unsafe { tonus_metro_configure(raw, &overflow_mc) },
        TonusStatus::TonusErrQueueFull
    );

    // Draining at block boundary applies #256 (187_500, NOT dropped 210_000) and frees the ring.
    assert_eq!(
        unsafe { tonus_engine_process_synth_only(raw, out.as_mut_ptr(), 512, &mut frame) },
        TonusStatus::TonusOk
    );
    assert_eq!(frame.metro_bpm_milli, 60_000 + 255 * 500);
    assert_eq!(unsafe { tonus_metro_configure(raw, &overflow_mc) }, TonusStatus::TonusOk);

    unsafe { tonus_engine_free(raw) };
}

#[test]
fn pre_render_trainer_playing_contract_and_bank_flag() {
    let eng = make_engine(512);
    let raw = eng.0;

    let mut tcfg = TonusTrainerConfig::default();
    tcfg.mode = 1;
    tcfg.pattern_index = 1;
    tcfg.chord_count = 1;
    tcfg.beats_per_chord = 4;
    tcfg.base_bpm_milli = 100_000;
    tcfg.speed_pct = 100;
    tcfg.slots[0].num_strings = 6;
    tcfg.slots[0].open_midis = [40, 45, 50, 55, 59, 64, 0, 0];
    tcfg.slots[0].frets = [-1, 3, 2, 0, 1, 0, -1, -1];
    assert_eq!(unsafe { tonus_trainer_configure(raw, &tcfg) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_trainer_transport(raw, 0) }, TonusStatus::TonusOk);

    let mut tf = TonusTrainerFrame::default();
    assert_eq!(unsafe { tonus_trainer_get_frame(raw, &mut tf) }, TonusStatus::TonusOk);
    assert_eq!(tf.playing, 1);

    assert_eq!(unsafe { tonus_trainer_transport(raw, 1) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_trainer_get_frame(raw, &mut tf) }, TonusStatus::TonusOk);
    assert_eq!(tf.playing, 0);

    unsafe { tonus_engine_free(raw) };
}

#[test]
fn concurrent_setters_readers_and_render_thread_stress() {
    let eng = make_engine(512);
    let stop = Arc::new(AtomicBool::new(false));
    let rendered_blocks = Arc::new(AtomicUsize::new(0));
    let queue_full_hits = Arc::new(AtomicUsize::new(0));

    let steel_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/steel_guitar.tnbank"
    ))
    .ok();

    let setter_eng = Arc::clone(&eng);
    let setter_stop = Arc::clone(&stop);
    let setter_qf = Arc::clone(&queue_full_hits);
    let setter = thread::spawn(move || {
        let raw = setter_eng.0;
        let chord = [40i32, 45, 50, 55, 59, 64];
        let mut iter = 0u32;
        while !setter_stop.load(Ordering::Relaxed) {
            let a4 = 415_000 + (iter % 50) * 1_000;
            let rc = default_runtime(a4);
            let st1 = unsafe { tonus_engine_set_config(raw, &rc) };
            assert!(st1 == TonusStatus::TonusOk || st1 == TonusStatus::TonusErrQueueFull, "bad status {st1:?}");
            if st1 == TonusStatus::TonusErrQueueFull {
                setter_qf.fetch_add(1, Ordering::Relaxed);
            }

            let mc = default_metro(60_000 + (iter % 120) * 1_000);
            let st2 = unsafe { tonus_metro_configure(raw, &mc) };
            assert!(st2 == TonusStatus::TonusOk || st2 == TonusStatus::TonusErrQueueFull);

            let mix = TonusMixConfig {
                guitar_gain: 0.2 + ((iter % 8) as f32) * 0.1,
                metro_gain: 0.1 + ((iter % 10) as f32) * 0.08,
                chime_gain: 0.8,
            };
            let _ = unsafe { tonus_engine_set_mix(raw, &mix) };
            let _ = unsafe { tonus_metro_transport(raw, iter % 3) };
            let _ = unsafe { tonus_engine_trigger_pluck(raw, 45 + (iter % 20), (iter % 2) as u8) };
            let _ = unsafe { tonus_engine_trigger_string_pluck(raw, 52, 2, 0.7, 0) };
            let _ = unsafe { tonus_engine_trigger_chord(raw, chord.as_ptr(), chord.len(), (iter % 5) as u8, 0.6, 12.0, 0, 1) };
            let _ = unsafe { tonus_engine_trigger_chuck(raw) };
            let _ = unsafe { tonus_engine_stop_strings(raw, 15.0) };

            let mut tcfg = TonusTrainerConfig::default();
            tcfg.mode = (iter % 3 + 1) as u8;
            tcfg.pattern_index = (iter % 10) as u16;
            tcfg.chord_count = 2;
            tcfg.beats_per_chord = 4;
            tcfg.base_bpm_milli = 80_000 + (iter % 60) * 1_000;
            tcfg.speed_pct = 100;
            let _ = unsafe { tonus_trainer_configure(raw, &tcfg) };
            let _ = unsafe { tonus_trainer_transport(raw, iter % 3) };

            if iter % 200 == 0 {
                if let Some(ref bytes) = steel_bytes {
                    let st_b = unsafe { tonus_engine_load_sample_bank(raw, bytes.as_ptr(), bytes.len(), 0) };
                    assert!(st_b == TonusStatus::TonusOk || st_b == TonusStatus::TonusErrQueueFull);
                }
            }
            iter = iter.wrapping_add(1);
        }
    });

    let reader_eng = Arc::clone(&eng);
    let reader_stop = Arc::clone(&stop);
    let reader = thread::spawn(move || {
        let raw = reader_eng.0;
        let mut dbg = TonusDebugInfo::default();
        let mut tf = TonusTrainerFrame::default();
        while !reader_stop.load(Ordering::Relaxed) {
            assert_eq!(unsafe { tonus_engine_get_debug_info(raw, &mut dbg) }, TonusStatus::TonusOk);
            assert!(dbg.raw_hz.is_finite() && dbg.smoothed_hz.is_finite());
            assert_eq!(unsafe { tonus_trainer_get_frame(raw, &mut tf) }, TonusStatus::TonusOk);
            assert!(tf.playing <= 1 && tf.active_chord_slot < 8);
            let _ = unsafe { tonus_engine_has_sample_bank(raw, 0) };
        }
    });

    let render_eng = Arc::clone(&eng);
    let render_cnt = Arc::clone(&rendered_blocks);
    let render = thread::spawn(move || {
        let raw = render_eng.0;
        let mut mic = [0.0f32; 256];
        let mut phase = 0.0f64;
        for s in mic.iter_mut() {
            *s = (0.25 * (2.0 * std::f64::consts::PI * phase).sin()) as f32;
            phase += 110.0 / 48_000.0;
        }
        let mut mono_out = [0.0f32; 256];
        let mut stereo_out = [0.0f32; 512];
        let mut frame = TonusTunerFrame::default();
        for b in 0..3_000usize {
            let st = match b % 3 {
                0 => unsafe { tonus_engine_process_block(raw, mic.as_ptr(), 256, mono_out.as_mut_ptr(), &mut frame) },
                1 => unsafe { tonus_engine_process_block_stereo(raw, mic.as_ptr(), 256, stereo_out.as_mut_ptr(), &mut frame) },
                _ => unsafe { tonus_engine_process_synth_only_stereo(raw, stereo_out.as_mut_ptr(), 256, &mut frame) },
            };
            assert_eq!(st, TonusStatus::TonusOk);
            assert!(frame.frequency_hz.is_finite() && frame.cents.is_finite());
            assert!(mono_out.iter().all(|v| v.is_finite()));
            assert!(stereo_out.iter().all(|v| v.is_finite()));
            render_cnt.fetch_add(1, Ordering::Relaxed);
        }
    });

    render.join().expect("render thread panicked");
    stop.store(true, Ordering::Release);
    setter.join().expect("setter thread panicked");
    reader.join().expect("reader thread panicked");

    assert_eq!(rendered_blocks.load(Ordering::Relaxed), 3_000);
    let raw = Arc::try_unwrap(eng).ok().expect("dangling engine refs").0;
    unsafe { tonus_engine_free(raw) };
    let _ = queue_full_hits.load(Ordering::Relaxed);
}

#[test]
fn stop_survives_256_entry_queue_saturation_and_keeps_beat_at_zero() {
    let eng = make_engine(512);
    let raw = eng.0;

    // Exact Finding #2 repro: 48 kHz, 120 BPM, start metronome, process 512 frames,
    // enqueue 256 identical runtime settings without rendering, issue Stop,
    // then process 60 blocks of 512 frames with null output.
    let mc = default_metro(120_000);
    let rc = default_runtime(440_000);
    let mut frame = TonusTunerFrame::default();
    assert_eq!(unsafe { tonus_metro_configure(raw, &mc) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 0) }, TonusStatus::TonusOk);
    assert_eq!(
        unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
        TonusStatus::TonusOk
    );

    for i in 0..256 {
        assert_eq!(
            unsafe { tonus_engine_set_config(raw, &rc) },
            TonusStatus::TonusOk,
            "expected runtime setting {i} to fill SPSC ring"
        );
    }
    // 257th non-stop command must still return QueueFull.
    assert_eq!(
        unsafe { tonus_engine_set_config(raw, &rc) },
        TonusStatus::TonusErrQueueFull
    );
    // Stop MUST succeed via dedicated atomic priority slot.
    assert_eq!(unsafe { tonus_metro_transport(raw, 1) }, TonusStatus::TonusOk);

    for _ in 0..60 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
        assert_eq!(frame.metro_beat_index, 0, "beat index must stay 0 after saturated Stop");
        assert_eq!(frame.metro_bar_count, 0, "bar count must stay 0 after saturated Stop");
    }

    // Same guarantee for trainer Stop under 256-entry saturation.
    let mut tcfg = TonusTrainerConfig::default();
    tcfg.mode = 1;
    tcfg.pattern_index = 1;
    tcfg.chord_count = 1;
    tcfg.beats_per_chord = 4;
    tcfg.base_bpm_milli = 120_000;
    tcfg.speed_pct = 100;
    tcfg.slots[0].num_strings = 6;
    tcfg.slots[0].open_midis = [40, 45, 50, 55, 59, 64, 0, 0];
    tcfg.slots[0].frets = [-1, 3, 2, 0, 1, 0, -1, -1];
    assert_eq!(unsafe { tonus_trainer_configure(raw, &tcfg) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_trainer_transport(raw, 0) }, TonusStatus::TonusOk);
    assert_eq!(
        unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
        TonusStatus::TonusOk
    );
    for _ in 0..256 {
        assert_eq!(unsafe { tonus_engine_set_config(raw, &rc) }, TonusStatus::TonusOk);
    }
    assert_eq!(unsafe { tonus_trainer_transport(raw, 1) }, TonusStatus::TonusOk);
    for _ in 0..60 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
        assert_eq!(frame.metro_beat_index, 0, "trainer Stop must also stop shared clock");
    }
    let mut tf = TonusTrainerFrame::default();
    assert_eq!(unsafe { tonus_trainer_get_frame(raw, &mut tf) }, TonusStatus::TonusOk);
    assert_eq!(tf.playing, 0, "trainer frame must report stopped after saturated Stop");

    unsafe { tonus_engine_free(raw) };
}

#[test]
fn urgent_stop_and_queued_start_preserve_sequence_order() {
    let eng = make_engine(512);
    let raw = eng.0;
    let mc = default_metro(120_000);
    let rc = default_runtime(440_000);
    let mut frame = TonusTunerFrame::default();

    // Queue START + 255 configs (fills ring), then urgent STOP -> STOP has newer seq so beat stays 0.
    assert_eq!(unsafe { tonus_metro_configure(raw, &mc) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 0) }, TonusStatus::TonusOk);
    for _ in 0..254 {
        assert_eq!(unsafe { tonus_engine_set_config(raw, &rc) }, TonusStatus::TonusOk);
    }
    assert_eq!(unsafe { tonus_metro_transport(raw, 1) }, TonusStatus::TonusOk); // urgent STOP
    for _ in 0..60 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
        assert_eq!(frame.metro_beat_index, 0);
    }

    // Now RESET, drain, then confirm a fresh START advances beat index cleanly again.
    assert_eq!(unsafe { tonus_metro_transport(raw, 2) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 0) }, TonusStatus::TonusOk);
    let mut max_beat = 0u8;
    for _ in 0..60 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
        max_beat = max_beat.max(frame.metro_beat_index);
    }
    assert!(max_beat >= 1, "fresh START after urgent STOP must advance beat index (got {max_beat})");

    unsafe { tonus_engine_free(raw) };
}

#[test]
fn render_drain_is_bounded_and_concurrent_stop_wins() {
    let eng = make_engine(512);
    let raw = eng.0;
    let mc = default_metro(120_000);
    let rc = default_runtime(440_000);
    let mut frame = TonusTunerFrame::default();
    assert_eq!(unsafe { tonus_metro_configure(raw, &mc) }, TonusStatus::TonusOk);
    assert_eq!(unsafe { tonus_metro_transport(raw, 0) }, TonusStatus::TonusOk);
    assert_eq!(
        unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
        TonusStatus::TonusOk
    );

    // Flood ring from background thread while render thread issues blocks + Stop.
    let stop_flood = Arc::new(AtomicBool::new(false));
    let flood_eng = Arc::clone(&eng);
    let flood_flag = Arc::clone(&stop_flood);
    let flooder = thread::spawn(move || {
        let r = flood_eng.0;
        while !flood_flag.load(Ordering::Relaxed) {
            let _ = unsafe { tonus_engine_set_config(r, &rc) };
        }
    });

    assert_eq!(unsafe { tonus_metro_transport(raw, 1) }, TonusStatus::TonusOk);
    for _ in 0..60 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
    }
    stop_flood.store(true, Ordering::Release);
    flooder.join().expect("flooder panicked");

    // Once stopped under continuous flood, beat index must have stopped advancing.
    let stopped_beat = frame.metro_beat_index;
    for _ in 0..60 {
        assert_eq!(
            unsafe { tonus_engine_process_synth_only(raw, ptr::null_mut(), 512, &mut frame) },
            TonusStatus::TonusOk
        );
        assert_eq!(frame.metro_beat_index, stopped_beat);
    }
    unsafe { tonus_engine_free(raw) };
}
