#![allow(unsafe_code)]

use serde_json::json;
use std::ptr;
use tonus_app::{
    spina_buf_free, spina_kernel_abi_version, spina_kernel_close, spina_kernel_dispatch,
    spina_kernel_open, spina_kernel_poll_effects, spina_kernel_snapshot, SpinaBuf,
    SpinaKernelHandle,
};

fn call_dispatch(h: *mut SpinaKernelHandle, cmd: serde_json::Value) -> (i32, serde_json::Value) {
    let bytes = serde_json::to_vec(&cmd).unwrap();
    let mut buf = SpinaBuf::EMPTY;
    let rc = spina_kernel_dispatch(h, bytes.as_ptr(), bytes.len(), &mut buf);
    let val: serde_json::Value = unsafe {
        serde_json::from_slice(std::slice::from_raw_parts(buf.ptr, buf.len)).unwrap()
    };
    spina_buf_free(buf);
    (rc, val)
}

fn call_snapshot(h: *mut SpinaKernelHandle) -> serde_json::Value {
    let mut buf = SpinaBuf::EMPTY;
    assert_eq!(spina_kernel_snapshot(h, &mut buf), 0);
    let val: serde_json::Value = unsafe {
        serde_json::from_slice(std::slice::from_raw_parts(buf.ptr, buf.len)).unwrap()
    };
    spina_buf_free(buf);
    val
}

fn call_effects(h: *mut SpinaKernelHandle) -> serde_json::Value {
    let mut buf = SpinaBuf::EMPTY;
    assert_eq!(spina_kernel_poll_effects(h, 64, &mut buf), 0);
    let val: serde_json::Value = unsafe {
        serde_json::from_slice(std::slice::from_raw_parts(buf.ptr, buf.len)).unwrap()
    };
    spina_buf_free(buf);
    val
}

#[test]
fn cabi_bytes_open_dispatch_snapshot_effects_and_lossless_roundtrip() {
    assert_eq!(spina_kernel_abi_version(), 1);
    let legacy = json!({
        "schema_version": 1,
        "language": "en",
        "theme": "emerald",
        "headstock_style": "acoustic",
        "string_material": "steel",
        "preset_id": "guitar-standard",
        "future_root_key": {"nested": 42},
        "tuner": {
            "a4_hz": 440.0,
            "temperament": "equal",
            "accidental_pref": "auto",
            "tolerance_cents": 4.0,
            "noise_gate_rms": 0.0012,
            "sound_enabled": true,
            "chime_blank_ms": 900,
            "haptics_enabled": true,
            "auto_mode": true,
            "capo_fret": 3,
            "future_tuner_flag": "keep_me"
        },
        "metronome": {
            "bpm": 100.0,
            "time_sig_num": 4,
            "time_sig_den": 4,
            "compound_6_8": false,
            "bpm_reference": "quarter",
            "subdivision": 1,
            "swing_bps": 5000,
            "voice": "wood",
            "accents": [2, 1, 1, 1],
            "trainer_enabled": false,
            "trainer_target_bpm": 140.0,
            "trainer_step_bpm": 2.0,
            "trainer_bars_per_step": 4,
            "future_metro_tag": true
        }
    });
    let cfg = serde_json::to_vec(&json!({ "persisted_json": legacy.to_string() })).unwrap();
    let mut h: *mut SpinaKernelHandle = ptr::null_mut();
    let mut open_buf = SpinaBuf::EMPTY;
    assert_eq!(spina_kernel_open(cfg.as_ptr(), cfg.len(), &mut h, &mut open_buf), 0);
    assert!(!h.is_null());
    spina_buf_free(open_buf);

    // 1. Legacy 0.0012 migrated to 0.0040; tunerCapoFret stays ephemeral 0; capoFret persisted 3.
    let snap = call_snapshot(h);
    assert!((snap["noise_gate_rms"].as_f64().unwrap() - 0.0040).abs() < 1e-6);
    assert_eq!(snap["capo_fret"], 3);
    assert_eq!(snap["tuner_capo_fret"], 0);

    // 2. Lossless export preserves unknown keys at root/tuner/metronome.
    let (rc, exp) = call_dispatch(h, json!({ "cmd": "export_persisted_json" }));
    assert_eq!(rc, 0);
    let saved: serde_json::Value = serde_json::from_str(exp["value"]["json"].as_str().unwrap()).unwrap();
    assert_eq!(saved["future_root_key"]["nested"], 42);
    assert_eq!(saved["tuner"]["future_tuner_flag"], "keep_me");
    assert_eq!(saved["metronome"]["future_metro_tag"], true);
    assert!((saved["tuner"]["noise_gate_rms"].as_f64().unwrap() - 0.0040).abs() < 1e-6);

    // 3. Capo FSM: explicit detect forces autoMode and emits StartMic.
    let _ = call_dispatch(h, json!({ "cmd": "set_auto_mode", "auto_mode": false }));
    let (rc, _) = call_dispatch(h, json!({ "cmd": "set_capo_detect_mode", "enabled": true }));
    assert_eq!(rc, 0);
    let snap = call_snapshot(h);
    assert_eq!(snap["auto_mode"], true);
    assert_eq!(snap["capo_detect_mode"], true);
    assert_eq!(snap["capo_estimate"]["state"], 1);
    let effs = call_effects(h);
    assert!(effs["effects"].as_array().unwrap().iter().any(|e| e["kind"] == "start_mic"));

    // 4. apply_tuner_capo(2, sync_chords: false) keeps Chords capo at 3, shifts summary to Capo 2.
    let (rc, _) = call_dispatch(h, json!({ "cmd": "apply_tuner_capo", "fret": 2, "sync_chords": false }));
    assert_eq!(rc, 0);
    let snap = call_snapshot(h);
    assert_eq!(snap["tuner_capo_fret"], 2);
    assert_eq!(snap["capo_fret"], 3);
    assert_eq!(snap["active_tuning_summary_text"], "F# B E A C# F#");
    let _ = call_effects(h);

    // 5. Passive polled capo ignored while tuner_capo_fret > 0.
    let _ = call_dispatch(h, json!({
        "cmd": "apply_polled_capo_estimate",
        "estimate": {
            "state": 2, "estimated_capo": 5, "runner_up_capo": 0,
            "matched_count": 6, "unmatched_count": 0, "observation_count": 6,
            "active_mode": false, "huber_mean_cc": 100, "margin": 3,
            "matched_string_mask": 63, "distinguishing_string_mask": 0
        }
    }));
    assert_eq!(call_snapshot(h)["capo_estimate"]["state"], 0);

    // 6. Tap tempo + metro preset + volume mute roundtrip.
    let _ = call_dispatch(h, json!({ "cmd": "tap_tempo", "now_s": 10.0 }));
    let (_, tap) = call_dispatch(h, json!({ "cmd": "tap_tempo", "now_s": 10.5 }));
    assert_eq!(tap["value"]["bpm"], 120.0);
    let _ = call_dispatch(h, json!({ "cmd": "apply_metro_preset", "preset_id": "odd-78-223" }));
    assert_eq!(call_snapshot(h)["metro_pattern_badge_text"], "7/8 [2+2+3]");
    let _ = call_dispatch(h, json!({ "cmd": "toggle_metro_mute" }));
    assert_eq!(call_snapshot(h)["metro_volume"], 0.0);
    let _ = call_dispatch(h, json!({ "cmd": "toggle_metro_mute" }));
    assert!(call_snapshot(h)["metro_volume"].as_f64().unwrap() > 0.2);

    // 7. Trainer count-in exclusion, distinguishable live-frame path, ghost-credit clear, and streak.
    let (rc, _) = call_dispatch(h, json!({ "cmd": "sync_snapshot_fields", "trainer_mode": "chord_drill", "trainer_playing": true, "trainer_count_in_bars": 1, "trainer_bpm": 120.0 }));
    assert_eq!(rc, 0);
    // Static count-in is 2s (earliest_practice_at_s=102.0), so flushing at 110.0 without live frames
    // would earn 8s. Because observe_trainer_frame reports in_count_in=true, pending stays 0 and earned=false.
    let (rc, _) = call_dispatch(h, json!({ "cmd": "begin_trainer_segment", "now_s": 100.0, "include_count_in": true }));
    assert_eq!(rc, 0);
    let (rc, _) = call_dispatch(h, json!({
        "cmd": "observe_trainer_frame",
        "now_s": 101.0,
        "trainer_frame": {
            "playing": true, "in_count_in": true, "count_in_beats_left": 2,
            "active_chord_slot": 0, "next_chord_slot": 1, "beats_until_change": 4,
            "active_finger_mask": 0, "active_action": 0, "active_step": -1,
            "plucked_string_mask": 0, "mic_match_score_q8": 0, "practice_bar": 0,
            "current_bpm_milli": 120000, "last_onset_err_ms": 0, "string_pulse_q8": [0,0,0,0,0,0,0,0]
        }
    }));
    assert_eq!(rc, 0);
    let (rc, res) = call_dispatch(h, json!({ "cmd": "flush_and_record_trainer_session", "now_s": 110.0, "today_day": "2026-12-25" }));
    assert_eq!(rc, 0);
    assert_eq!(res["value"]["earned"], false);
    assert_eq!(call_snapshot(h)["pending_trainer_eligible_seconds"], 0);

    // Ghost-credit regression: flush 6s pending -> clear_pending_credit (abort) -> 0 pending.
    let (rc, _) = call_dispatch(h, json!({ "cmd": "begin_trainer_segment", "now_s": 150.0, "include_count_in": false }));
    assert_eq!(rc, 0);
    let (rc, fl) = call_dispatch(h, json!({ "cmd": "flush_trainer_segment", "now_s": 156.0 }));
    assert_eq!(rc, 0);
    assert_eq!(fl["value"]["pending_seconds"], 6);
    let (rc, clr) = call_dispatch(h, json!({ "cmd": "clear_pending_credit" }));
    assert_eq!(rc, 0);
    assert_eq!(clr["value"]["pending_seconds"], 0);
    assert_eq!(call_snapshot(h)["pending_trainer_eligible_seconds"], 0);

    // Distinguishable positive control: static count-in is 8s (2 bars @ 60bpm => earliest=208.0),
    // but live frame exits count-in at 201.0 with practice_bar=0. Flushing at 206.0 yields 5s live
    // (0s static) and earns credit purely via the live-frame path (no practice_bar bypass).
    let (rc, _) = call_dispatch(h, json!({ "cmd": "sync_snapshot_fields", "trainer_count_in_bars": 2, "trainer_bpm": 60.0 }));
    assert_eq!(rc, 0);
    let (rc, _) = call_dispatch(h, json!({ "cmd": "begin_trainer_segment", "now_s": 200.0, "include_count_in": true }));
    assert_eq!(rc, 0);
    let (rc, _) = call_dispatch(h, json!({
        "cmd": "observe_trainer_frame",
        "now_s": 201.0,
        "trainer_frame": {
            "playing": true, "in_count_in": false, "count_in_beats_left": 0,
            "active_chord_slot": 0, "next_chord_slot": 1, "beats_until_change": 4,
            "active_finger_mask": 0, "active_action": 1, "active_step": 0,
            "plucked_string_mask": 0, "mic_match_score_q8": 0, "practice_bar": 0,
            "current_bpm_milli": 60000, "last_onset_err_ms": 0, "string_pulse_q8": [0,0,0,0,0,0,0,0]
        }
    }));
    assert_eq!(rc, 0);
    let (rc, res) = call_dispatch(h, json!({ "cmd": "flush_and_record_trainer_session", "now_s": 206.0, "today_day": "2026-12-25" }));
    assert_eq!(rc, 0);
    assert_eq!(res["value"]["earned"], true);
    assert_eq!(res["value"]["progress"]["streak_days"], 1);
    assert_eq!(res["value"]["progress"]["total_practice_s"], 5);

    // 8. Fixture loading works in Rust.
    let (rc, fx) = call_dispatch(h, json!({ "cmd": "apply_fixture", "name": "capo_active_2", "now_s": 500.0 }));
    assert_eq!(rc, 0);
    assert_eq!(fx["value"]["found"], true);
    let snap = call_snapshot(h);
    assert_eq!(snap["fixture_locked"], true);
    assert_eq!(snap["tuner_capo_fret"], 2);
    assert_eq!(snap["frame"]["detected_midi"], 61);

    spina_kernel_close(h);
}

#[test]
fn cabi_error_and_fail_closed_boundary_paths() {
    // 1. Null pointers return rc=1; close(null) and buf_free(EMPTY) are safe no-ops.
    let mut h: *mut SpinaKernelHandle = ptr::null_mut();
    let mut buf = SpinaBuf::EMPTY;
    assert_eq!(spina_kernel_open(ptr::null(), 0, ptr::null_mut(), &mut buf), 1);
    assert_eq!(spina_kernel_open(ptr::null(), 0, &mut h, ptr::null_mut()), 1);
    assert_eq!(spina_kernel_dispatch(ptr::null_mut(), b"{}".as_ptr(), 2, &mut buf), 1);
    assert_eq!(spina_kernel_snapshot(ptr::null_mut(), &mut buf), 1);
    assert_eq!(spina_kernel_poll_effects(ptr::null_mut(), 4, &mut buf), 1);
    spina_kernel_close(ptr::null_mut());
    spina_buf_free(SpinaBuf::EMPTY);

    // 2. Invalid open config JSON returns rc=2 with null handle.
    let bad_cfg = b"{not json";
    assert_eq!(spina_kernel_open(bad_cfg.as_ptr(), bad_cfg.len(), &mut h, &mut buf), 2);
    assert!(h.is_null());
    spina_buf_free(buf);

    // 3. Future schema_version=2 reports persisted_load_error and blocks SaveState until acknowledged.
    let future_cfg = serde_json::to_vec(&json!({
        "persisted_json": r#"{"schema_version":2,"future":true}"#
    }))
    .unwrap();
    let mut open_buf = SpinaBuf::EMPTY;
    assert_eq!(spina_kernel_open(future_cfg.as_ptr(), future_cfg.len(), &mut h, &mut open_buf), 0);
    assert!(!h.is_null());
    let open_val: serde_json::Value = unsafe {
        serde_json::from_slice(std::slice::from_raw_parts(open_buf.ptr, open_buf.len)).unwrap()
    };
    spina_buf_free(open_buf);
    assert!(open_val["persisted_load_error"].as_str().unwrap().contains("SchemaUnsupported"));
    assert!(call_snapshot(h)["persisted_load_error"].is_string());

    // Mutating command must NOT emit SaveState while blocked, and export_persisted_json must fail closed (rc=4).
    let (rc, _) = call_dispatch(h, json!({ "cmd": "set_capo_fret", "fret": 2 }));
    assert_eq!(rc, 0);
    let effs = call_effects(h);
    assert!(!effs["effects"].as_array().unwrap().iter().any(|e| e["kind"] == "save_state"));
    let (rc, exp_blocked) = call_dispatch(h, json!({ "cmd": "export_persisted_json" }));
    assert_eq!(rc, 4);
    assert_eq!(exp_blocked["ok"], false);
    assert!(exp_blocked["error"].as_str().unwrap().contains("SchemaUnsupported"));

    // Invalid command JSON -> rc=2; unknown command / missing field -> rc=4.
    let bad_cmd = b"{bad";
    assert_eq!(spina_kernel_dispatch(h, bad_cmd.as_ptr(), bad_cmd.len(), &mut buf), 2);
    spina_buf_free(buf);
    let (rc, unk) = call_dispatch(h, json!({ "cmd": "no_such_command" }));
    assert_eq!(rc, 4);
    assert_eq!(unk["ok"], false);
    let (rc, miss) = call_dispatch(h, json!({ "cmd": "load_persisted_json" }));
    assert_eq!(rc, 4);
    assert_eq!(miss["ok"], false);

    // Explicit acknowledgement clears block and restores SaveState emission and export_persisted_json.
    let (rc, _) = call_dispatch(h, json!({ "cmd": "acknowledge_persisted_load_error" }));
    assert_eq!(rc, 0);
    assert!(call_snapshot(h).get("persisted_load_error").is_none());
    let (rc, exp_ok) = call_dispatch(h, json!({ "cmd": "export_persisted_json" }));
    assert_eq!(rc, 0);
    assert_eq!(exp_ok["ok"], true);
    assert!(exp_ok["value"]["json"].is_string());
    let (rc, _) = call_dispatch(h, json!({ "cmd": "set_capo_fret", "fret": 4 }));
    assert_eq!(rc, 0);
    let effs = call_effects(h);
    assert!(effs["effects"].as_array().unwrap().iter().any(|e| e["kind"] == "save_state"));

    spina_kernel_close(h);
}
