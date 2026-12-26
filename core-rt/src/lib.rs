#![no_std]
#![deny(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::integer_division
)]

//! Panic-free, zero-allocation, zero-`unsafe` `#![no_std]` real-time audio
//! transport primitives for Tonus (`audio_rt = true` Spina `core-rt` profile).
//!
//! No `catch_unwind` is permitted here; FFI panic guards live strictly in
//! `core/tonus-app` and `core/tonus-ffi`.

use core::sync::atomic::{fence, AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// Fixed-size `Copy` frame snapshot published from an audio DSP thread to UI.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TonusRtFrameSnapshot {
    pub frame_index: u64,
    pub frequency_hz: f32,
    pub target_frequency_hz: f32,
    pub cents: f32,
    pub confidence: f32,
    pub rms: f32,
    pub db: f32,
    pub detected_midi: i32,
    pub matched_string_index: i32,
    pub signal_state: u8,
    pub direction: u8,
    pub in_tune: u8,
    pub mic_blank_active: u8,
}

impl Default for TonusRtFrameSnapshot {
    fn default() -> Self {
        Self {
            frame_index: 0,
            frequency_hz: 0.0,
            target_frequency_hz: 0.0,
            cents: 0.0,
            confidence: 0.0,
            rms: 0.0,
            db: -80.0,
            detected_midi: 0,
            matched_string_index: -1,
            signal_state: 0,
            direction: 0,
            in_tune: 0,
            mic_blank_active: 0,
        }
    }
}

/// Lock-free single-producer / single-consumer audio sample ring buffer.
/// `N` should be a power of two (masked via `N - 1`; zero integer division).
pub struct SampleRing<const N: usize> {
    slots: [AtomicU32; N],
    write_idx: AtomicUsize,
    read_idx: AtomicUsize,
    sample_rate_hz: AtomicU32,
    dropped_frames: AtomicU64,
}

impl<const N: usize> SampleRing<N> {
    #[allow(clippy::declare_interior_mutable_const)]
    const ZERO_SLOT: AtomicU32 = AtomicU32::new(0);

    pub const fn new(default_sample_rate_hz: u32) -> Self {
        Self {
            slots: [Self::ZERO_SLOT; N],
            write_idx: AtomicUsize::new(0),
            read_idx: AtomicUsize::new(0),
            sample_rate_hz: AtomicU32::new(default_sample_rate_hz),
            dropped_frames: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn set_sample_rate_hz(&self, sr: u32) {
        if sr > 0 {
            self.sample_rate_hz.store(sr, Ordering::Relaxed);
        }
    }

    #[inline]
    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn push(&self, sample: f32) -> bool {
        if N < 2 || !N.is_power_of_two() {
            self.dropped_frames.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let mask = N - 1;
        let w = self.write_idx.load(Ordering::Relaxed) & mask;
        let r = self.read_idx.load(Ordering::Acquire) & mask;
        let next = w.wrapping_add(1) & mask;
        if next == r {
            self.dropped_frames.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if let Some(slot) = self.slots.get(w) {
            slot.store(sample.to_bits(), Ordering::Relaxed);
            self.write_idx.store(next, Ordering::Release);
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn drain_into(&self, out: &mut [f32]) -> usize {
        if N < 2 || !N.is_power_of_two() {
            return 0;
        }
        let mask = N - 1;
        let mut r = self.read_idx.load(Ordering::Relaxed) & mask;
        let w = self.write_idx.load(Ordering::Acquire) & mask;
        let mut written = 0usize;
        for dst in out.iter_mut() {
            if r == w {
                break;
            }
            if let Some(slot) = self.slots.get(r) {
                *dst = f32::from_bits(slot.load(Ordering::Relaxed));
                written = written.saturating_add(1);
                r = r.wrapping_add(1) & mask;
            } else {
                break;
            }
        }
        self.read_idx.store(r, Ordering::Release);
        written
    }
}

/// Lock-free atomic seqlock mailbox for publishing `TonusRtFrameSnapshot`
/// from a real-time DSP thread to a non-RT UI thread with zero heap allocs.
pub struct FrameMailbox {
    seq: AtomicU64,
    frame_index: AtomicU64,
    frequency_bits: AtomicU32,
    target_bits: AtomicU32,
    cents_bits: AtomicU32,
    confidence_bits: AtomicU32,
    rms_bits: AtomicU32,
    db_bits: AtomicU32,
    detected_midi: AtomicU32,
    matched_string_index: AtomicU32,
    packed_flags: AtomicU32,
}

impl Default for FrameMailbox {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameMailbox {
    pub const fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            frame_index: AtomicU64::new(0),
            frequency_bits: AtomicU32::new(0),
            target_bits: AtomicU32::new(0),
            cents_bits: AtomicU32::new(0),
            confidence_bits: AtomicU32::new(0),
            rms_bits: AtomicU32::new(0),
            db_bits: AtomicU32::new((-80.0_f32).to_bits()),
            detected_midi: AtomicU32::new(0),
            matched_string_index: AtomicU32::new((-1_i32) as u32),
            packed_flags: AtomicU32::new(0),
        }
    }

    #[inline]
    pub fn store(&self, snap: TonusRtFrameSnapshot) {
        let s = self.seq.load(Ordering::Relaxed);
        // Mark writer active (odd) and emit a Release fence before payload stores so
        // weakly-ordered CPUs (aarch64/armv7) cannot hoist payload writes ahead of `s + 1`.
        self.seq.store(s.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        self.frame_index.store(snap.frame_index, Ordering::Relaxed);
        self.frequency_bits.store(snap.frequency_hz.to_bits(), Ordering::Relaxed);
        self.target_bits.store(snap.target_frequency_hz.to_bits(), Ordering::Relaxed);
        self.cents_bits.store(snap.cents.to_bits(), Ordering::Relaxed);
        self.confidence_bits.store(snap.confidence.to_bits(), Ordering::Relaxed);
        self.rms_bits.store(snap.rms.to_bits(), Ordering::Relaxed);
        self.db_bits.store(snap.db.to_bits(), Ordering::Relaxed);
        self.detected_midi.store(snap.detected_midi as u32, Ordering::Relaxed);
        self.matched_string_index.store(snap.matched_string_index as u32, Ordering::Relaxed);
        let flags = (snap.signal_state as u32)
            | ((snap.direction as u32) << 8)
            | ((snap.in_tune as u32) << 16)
            | ((snap.mic_blank_active as u32) << 24);
        self.packed_flags.store(flags, Ordering::Relaxed);
        self.seq.store(s.wrapping_add(2), Ordering::Release);
    }

    #[inline]
    pub fn load(&self) -> Option<TonusRtFrameSnapshot> {
        let mut attempts = 0u32;
        while attempts < 4 {
            let s1 = self.seq.load(Ordering::Acquire);
            if (s1 & 1) == 1 {
                attempts = attempts.saturating_add(1);
                continue;
            }
            let flags = self.packed_flags.load(Ordering::Relaxed);
            let out = TonusRtFrameSnapshot {
                frame_index: self.frame_index.load(Ordering::Relaxed),
                frequency_hz: f32::from_bits(self.frequency_bits.load(Ordering::Relaxed)),
                target_frequency_hz: f32::from_bits(self.target_bits.load(Ordering::Relaxed)),
                cents: f32::from_bits(self.cents_bits.load(Ordering::Relaxed)),
                confidence: f32::from_bits(self.confidence_bits.load(Ordering::Relaxed)),
                rms: f32::from_bits(self.rms_bits.load(Ordering::Relaxed)),
                db: f32::from_bits(self.db_bits.load(Ordering::Relaxed)),
                detected_midi: self.detected_midi.load(Ordering::Relaxed) as i32,
                matched_string_index: self.matched_string_index.load(Ordering::Relaxed) as i32,
                signal_state: (flags & 0xFF) as u8,
                direction: ((flags >> 8) & 0xFF) as u8,
                in_tune: ((flags >> 16) & 0xFF) as u8,
                mic_blank_active: ((flags >> 24) & 0xFF) as u8,
            };
            // Acquire fence prevents weakly-ordered payload loads from moving past `s2`.
            fence(Ordering::Acquire);
            let s2 = self.seq.load(Ordering::Relaxed);
            if s1 == s2 {
                return Some(out);
            }
            attempts = attempts.saturating_add(1);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn sample_ring_wrap_drop_and_invalid_size() {
        let ring: SampleRing<4> = SampleRing::new(48_000);
        assert!(ring.push(0.25));
        assert!(ring.push(0.5));
        assert!(ring.push(0.75));
        assert!(!ring.push(1.0));
        assert_eq!(ring.dropped_frames(), 1);
        let mut out = [0.0f32; 4];
        let n = ring.drain_into(&mut out);
        assert_eq!(n, 3);
        assert_eq!(out.get(..3), Some([0.25, 0.5, 0.75].as_slice()));
        assert!(ring.push(-0.5));
        assert_eq!(ring.drain_into(&mut out), 1);
        assert_eq!(out.first().copied(), Some(-0.5));

        let bad: SampleRing<3> = SampleRing::new(48_000);
        assert!(!bad.push(0.1));
        assert_eq!(bad.dropped_frames(), 1);
        assert_eq!(bad.drain_into(&mut out), 0);
    }

    #[test]
    fn mailbox_roundtrip() {
        let mb = FrameMailbox::new();
        let snap = TonusRtFrameSnapshot {
            frame_index: 42,
            frequency_hz: 246.94,
            target_frequency_hz: 246.942,
            cents: -0.1,
            confidence: 0.99,
            rms: 0.2,
            db: -14.0,
            detected_midi: 59,
            matched_string_index: 4,
            signal_state: 5,
            direction: 3,
            in_tune: 1,
            mic_blank_active: 0,
        };
        mb.store(snap);
        assert_eq!(mb.load(), Some(snap));
    }

    #[test]
    fn mailbox_concurrent_zero_torn_reads() {
        let mb = Arc::new(FrameMailbox::new());
        let done = Arc::new(AtomicBool::new(false));
        let w_mb = Arc::clone(&mb);
        let w_done = Arc::clone(&done);
        let writer = thread::spawn(move || {
            for i in 1..=50_000u64 {
                let s = (i & 0x3F) as f32;
                w_mb.store(TonusRtFrameSnapshot {
                    frame_index: i,
                    frequency_hz: s + 100.0,
                    target_frequency_hz: s + 200.0,
                    cents: s,
                    confidence: 0.5 + (s * 0.005),
                    rms: s * 0.01,
                    db: -s,
                    detected_midi: (i % 128) as i32,
                    matched_string_index: (i % 6) as i32,
                    signal_state: (i % 8) as u8,
                    direction: (i % 4) as u8,
                    in_tune: (i & 1) as u8,
                    mic_blank_active: ((i >> 1) & 1) as u8,
                });
            }
            w_done.store(true, Ordering::Release);
        });
        let mut observed = 0u64;
        while !done.load(Ordering::Acquire) {
            if let Some(snap) = mb.load() {
                if snap.frame_index > 0 {
                    let i = snap.frame_index;
                    let s = (i & 0x3F) as f32;
                    assert_eq!(snap.frequency_hz, s + 100.0);
                    assert_eq!(snap.target_frequency_hz, s + 200.0);
                    assert_eq!(snap.cents, s);
                    assert_eq!(snap.detected_midi, (i % 128) as i32);
                    assert_eq!(snap.matched_string_index, (i % 6) as i32);
                    assert_eq!(snap.signal_state, (i % 8) as u8);
                    assert_eq!(snap.direction, (i % 4) as u8);
                    assert_eq!(snap.in_tune, (i & 1) as u8);
                    assert_eq!(snap.mic_blank_active, ((i >> 1) & 1) as u8);
                    observed += 1;
                }
            }
        }
        assert!(writer.join().is_ok());
        assert!(observed > 0, "reader should observe snapshots");
    }

    #[test]
    fn sample_ring_concurrent_fifo_ordering() {
        let ring = Arc::new(SampleRing::<256>::new(48_000));
        let done = Arc::new(AtomicBool::new(false));
        let p_ring = Arc::clone(&ring);
        let p_done = Arc::clone(&done);
        let prod = thread::spawn(move || {
            let mut v = 1u32;
            while v <= 20_000 {
                if p_ring.push(v as f32) {
                    v += 1;
                } else {
                    thread::yield_now();
                }
            }
            p_done.store(true, Ordering::Release);
        });
        let mut expected = 1u32;
        let mut buf = [0.0f32; 32];
        while expected <= 20_000 {
            let n = ring.drain_into(&mut buf);
            for &sample in buf.iter().take(n) {
                assert_eq!(sample, expected as f32);
                expected += 1;
            }
            if n == 0 && !done.load(Ordering::Acquire) {
                thread::yield_now();
            }
        }
        assert!(prod.join().is_ok());
    }
}
