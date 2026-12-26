//! Mandatory `cabi-bytes` p99 latency benchmark: 10,000 warm control-plane dispatches per workload
//! (`dispatch -> snapshot -> poll_effects -> buf_free`), covering both scalar no-effect commands
//! and heavy effect-emitting commands (`SyncEngine` + full `SaveState` persisted JSON).
//! Asserts `rc == 0` inside every timed iteration. Pass bar: p99 < 100 us per workload.

use std::hint::black_box;
use std::ptr;
use std::time::Instant;
use tonus_app::{
    spina_buf_free, spina_kernel_abi_version, spina_kernel_close, spina_kernel_dispatch,
    spina_kernel_open, spina_kernel_poll_effects, spina_kernel_snapshot, SpinaBuf,
    SpinaKernelHandle,
};

const WARMUP: usize = 500;
const N: usize = 10_000;

fn run_workload(handle: *mut SpinaKernelHandle, name: &str, cmds: &[&[u8]]) -> f64 {
    for i in 0..WARMUP {
        let cmd = cmds[i % cmds.len()];
        let mut d = SpinaBuf::EMPTY;
        let mut s = SpinaBuf::EMPTY;
        let mut e = SpinaBuf::EMPTY;
        assert_eq!(spina_kernel_dispatch(handle, cmd.as_ptr(), cmd.len(), &mut d), 0);
        assert_eq!(spina_kernel_snapshot(handle, &mut s), 0);
        assert_eq!(spina_kernel_poll_effects(handle, 16, &mut e), 0);
        assert!(d.len > 0 && s.len > 0 && e.len > 0);
        black_box((d.len, s.len, e.len));
        spina_buf_free(d);
        spina_buf_free(s);
        spina_buf_free(e);
    }

    let mut samples_ns = Vec::with_capacity(N);
    let mut saw_effect_bytes = 0usize;
    for i in 0..N {
        let cmd = cmds[i % cmds.len()];
        let t0 = Instant::now();
        let mut d = SpinaBuf::EMPTY;
        let mut s = SpinaBuf::EMPTY;
        let mut e = SpinaBuf::EMPTY;
        let rc_d = spina_kernel_dispatch(handle, cmd.as_ptr(), cmd.len(), &mut d);
        let rc_s = spina_kernel_snapshot(handle, &mut s);
        let rc_e = spina_kernel_poll_effects(handle, 16, &mut e);
        assert_eq!(rc_d, 0, "dispatch failed in {name} iter {i}");
        assert_eq!(rc_s, 0, "snapshot failed in {name} iter {i}");
        assert_eq!(rc_e, 0, "poll_effects failed in {name} iter {i}");
        assert!(d.len > 0 && s.len > 0 && e.len > 0);
        saw_effect_bytes = saw_effect_bytes.max(e.len);
        black_box((d.len, s.len, e.len));
        spina_buf_free(d);
        spina_buf_free(s);
        spina_buf_free(e);
        samples_ns.push(t0.elapsed().as_nanos() as u64);
    }

    samples_ns.sort_unstable();
    let p50 = samples_ns[(N * 50) / 100] as f64 / 1000.0;
    let p95 = samples_ns[(N * 95) / 100] as f64 / 1000.0;
    let p99 = samples_ns[(N * 99) / 100] as f64 / 1000.0;
    let max = samples_ns[N - 1] as f64 / 1000.0;
    println!("[{name}] p50={p50:.2}us p95={p95:.2}us p99={p99:.2}us max={max:.2}us max_effects_bytes={saw_effect_bytes}");
    p99
}

fn main() {
    assert_eq!(spina_kernel_abi_version(), 1);
    let mut handle: *mut SpinaKernelHandle = ptr::null_mut();
    let mut open_buf = SpinaBuf::EMPTY;
    assert_eq!(spina_kernel_open(ptr::null(), 0, &mut handle, &mut open_buf), 0);
    assert!(!handle.is_null());
    spina_buf_free(open_buf);

    let scalar_cmds: [&[u8]; 1] = [br#"{"cmd":"set_bpm","bpm":120}"#];
    let save_cmds: [&[u8]; 2] = [
        br#"{"cmd":"apply_tuner_capo","fret":2,"sync_chords":false}"#,
        br#"{"cmd":"apply_tuner_capo","fret":0,"sync_chords":false}"#,
    ];
    let metro_cmds: [&[u8]; 2] = [
        br#"{"cmd":"apply_metro_preset","preset_id":"odd-78-223"}"#,
        br#"{"cmd":"apply_metro_preset","preset_id":"std-4-4"}"#,
    ];
    let mixed_cmds: [&[u8]; 6] = [
        br#"{"cmd":"set_bpm","bpm":112}"#,
        br#"{"cmd":"apply_tuner_capo","fret":2,"sync_chords":true}"#,
        br#"{"cmd":"apply_metro_preset","preset_id":"odd-78-223"}"#,
        br#"{"cmd":"toggle_metro_mute"}"#,
        br#"{"cmd":"toggle_starred_chord","root_pc":0,"quality":0,"bass_pc":-1}"#,
        br#"{"cmd":"apply_tuner_capo","fret":0,"sync_chords":true}"#,
    ];

    println!("cabi-bytes benchmark ({N} warm dispatches/workload, rc==0 asserted inline)");
    let mut worst_p99 = 0.0f64;
    worst_p99 = worst_p99.max(run_workload(handle, "scalar_set_bpm", &scalar_cmds));
    worst_p99 = worst_p99.max(run_workload(handle, "effect_capo_sync_save", &save_cmds));
    worst_p99 = worst_p99.max(run_workload(handle, "effect_metro_advanced_save", &metro_cmds));
    worst_p99 = worst_p99.max(run_workload(handle, "mixed_control_plane", &mixed_cmds));

    spina_kernel_close(handle);

    if worst_p99 >= 100.0 {
        eprintln!("FAIL: worst p99 ({worst_p99:.2} us) >= 100 us bar");
        std::process::exit(1);
    }
    println!("PASS: all workloads p99 < 100 us (worst={worst_p99:.2} us)");
}
