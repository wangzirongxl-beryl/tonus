//! Proves `0` heap allocations, `0` reallocations, and `0` deallocations on the audio render
//! thread through the C-ABI SPSC command ring — including concurrent tuning, mix, BPM,
//! chord, trainer, and hot `.tnbank` sample-bank replacement pushes.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use tonus_ffi::*;

struct CountingAlloc;

static TRACK_TID: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static DEALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);

#[cfg(unix)]
extern "C" {
    fn pthread_self() -> usize;
}

#[inline]
fn current_tid() -> usize {
    #[cfg(unix)]
    {
        unsafe { pthread_self() }
    }
    #[cfg(not(unix))]
    {
        1
    }
}

#[inline]
fn is_tracked_thread() -> bool {
    let tid = TRACK_TID.load(Ordering::Relaxed);
    tid != 0 && tid == current_tid()
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if is_tracked_thread() {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if is_tracked_thread() {
            DEALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if is_tracked_thread() {
            REALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

struct EnginePtr(*mut TonusEngine);
unsafe impl Send for EnginePtr {}
unsafe impl Sync for EnginePtr {}

#[test]
fn ffi_render_thread_zero_alloc_under_concurrent_commands_and_bank_swaps() {
    let cfg = TonusEngineConfig {
        sample_rate_hz: 48_000,
        max_block_frames: 512,
        a4_milli_hz: 440_000,
        instrument: 0,
        string_material: 0,
        temperament: 0,
        route_is_speaker: 0,
    };
    let mut eng: *mut TonusEngine = ptr::null_mut();
    assert_eq!(unsafe { tonus_engine_new(&cfg, &mut eng) }, TonusStatus::TonusOk);
    let shared = Arc::new(EnginePtr(eng));

    let steel_bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/audio/steel_guitar.tnbank"
    ))
    .ok();

    let mut mic = [0.0f32; 256];
    let mut stereo_out = [0.0f32; 512];
    let mut frame = TonusTunerFrame::default();
    let mut dbg = TonusDebugInfo::default();
    let mut tf = TonusTrainerFrame::default();
    let mut phase = 0.0f64;
    for s in mic.iter_mut() {
        *s = (0.3 * (2.0 * std::f64::consts::PI * phase).sin()) as f32;
        phase += 110.0 / 48_000.0;
    }

    // Warm up once outside measurement window.
    assert_eq!(
        unsafe { tonus_engine_process_block_stereo(shared.0, mic.as_ptr(), 256, stereo_out.as_mut_ptr(), &mut frame) },
        TonusStatus::TonusOk
    );

    let stop = Arc::new(AtomicBool::new(false));
    let p_eng = Arc::clone(&shared);
    let p_stop = Arc::clone(&stop);
    let producer = thread::spawn(move || {
        let raw = p_eng.0;
        let chord = [40i32, 45, 50, 55, 59, 64];
        let mut i = 0u32;
        while !p_stop.load(Ordering::Relaxed) {
            let mix = TonusMixConfig { guitar_gain: 0.7, metro_gain: 0.5, chime_gain: 1.0 };
            let _ = unsafe { tonus_engine_set_mix(raw, &mix) };
            let mc = TonusMetroConfig {
                bpm_milli: 90_000 + (i % 50) * 1_000,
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
                trainer_target_bpm_milli: 120_000,
                trainer_step_bpm_milli: 2_000,
            };
            let _ = unsafe { tonus_metro_configure(raw, &mc) };
            let _ = unsafe { tonus_engine_trigger_chord(raw, chord.as_ptr(), chord.len(), 0, 0.7, 15.0, 0, 1) };
            if i % 64 == 0 {
                if let Some(ref bytes) = steel_bytes {
                    let _ = unsafe { tonus_engine_load_sample_bank(raw, bytes.as_ptr(), bytes.len(), 0) };
                }
            }
            i = i.wrapping_add(1);
        }
    });

    ALLOCS.store(0, Ordering::SeqCst);
    DEALLOCS.store(0, Ordering::SeqCst);
    REALLOCS.store(0, Ordering::SeqCst);
    TRACK_TID.store(current_tid(), Ordering::SeqCst);

    let iterations = if cfg!(debug_assertions) { 1_000 } else { 10_000 };
    let mut checksum = 0.0f32;
    for _ in 0..iterations {
        let st = unsafe {
            tonus_engine_process_block_stereo(shared.0, mic.as_ptr(), 256, stereo_out.as_mut_ptr(), &mut frame)
        };
        let _ = unsafe { tonus_engine_get_debug_info(shared.0, &mut dbg) };
        let _ = unsafe { tonus_trainer_get_frame(shared.0, &mut tf) };
        if st != TonusStatus::TonusOk {
            TRACK_TID.store(0, Ordering::SeqCst);
            panic!("unexpected status {st:?}");
        }
        checksum += stereo_out[0] + frame.frequency_hz;
    }

    TRACK_TID.store(0, Ordering::SeqCst);
    stop.store(true, Ordering::Release);
    producer.join().expect("producer thread panicked");

    let a = ALLOCS.load(Ordering::SeqCst);
    let r = REALLOCS.load(Ordering::SeqCst);
    let d = DEALLOCS.load(Ordering::SeqCst);
    std::hint::black_box(checksum);
    let raw = Arc::try_unwrap(shared).ok().expect("dangling refs").0;
    unsafe { tonus_engine_free(raw) };
    assert_eq!((a, r, d), (0, 0, 0), "RT alloc/dealloc detected via FFI: allocs={a} reallocs={r} deallocs={d}");
}
