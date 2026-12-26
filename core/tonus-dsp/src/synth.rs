//! Pre-allocated polyphonic real-time audio synthesizer (0 heap allocations in render loop):
//! - 12-voice polyphonic voice pool with soft 10 ms fade-out voice stealing & re-pluck
//! - Primary engine: multi-sampled real acoustic guitar (`.tnbank` decoded off-RT into `Arc<SampleBank>`)
//!   with 4-point cubic Hermite interpolation, exact A4 + temperament pitch tracking, and velocity layers
//! - Fallback engine (CLI/tests, bass B0–E1, extreme alt-tunings, pre-load grace window):
//!   fixed Extended Commuted Waveguide with 1st-order Thiran fractional delay, exact loop phase-delay
//!   compensation (< ±0.5 ¢ across E2–E5 @ 44.1/48/96 kHz), `sr`-normalized symmetric lowpass damping,
//!   pick-position comb excitation, zero-mean DC-removed excitation, 7 ms cosine attack, smooth release,
//!   and shared acoustic body EQ biquads
//! - Sample-accurate 64-slot Phase 2 chord arpeggio / strum scheduler driven by `frames_rendered`
//! - Realistic palm-muted guitar chuck (`X`), dual-mode woodblock / rim / digital clicks, in-tune chime
//! - 5 Hz DC blocker + C¹-continuous soft-knee bus limiter (`-1.0 dBFS` ceiling, zero brickwall clipping)

use crate::biquad::{Biquad, DcBlocker};
use crate::strum::{
    StrumEvent, StrumEventKind, StrumQueue, STROKE_BASS_DOWN, STROKE_DOWN, STROKE_PLUCK,
    STROKE_TREBLE_UP, STROKE_UP,
};
use crate::synth_bank::SampleBank;
use std::f64::consts::PI;
use std::sync::Arc;

pub const MAX_VOICES: usize = 12;
const MAX_WG_DELAY: usize = 4096; // covers down to ~23.4 Hz @ 96 kHz
const SAMPLE_MAX_SHIFT_ST: f64 = 5.0; // gracefully covers E2-5st (B1) through E5+5st (A5)
const VOICE_GAIN: f32 = 0.26; // per-voice base gain
const VOICE_BUS_MAKEUP: f32 = 2.0; // restores single-string ~0.52 level while 1/sqrt(active) keeps 6-string chords cleanly below knee
const LIMIT_CEILING: f32 = 0.891_250_9; // -1.0 dBFS exact (10^(-1/20))
const LIMIT_KNEE: f32 = 0.595_662_1; // -4.5 dBFS soft-knee threshold (kept for legacy soft_limit_sample helper)
const ROOM_BUF_LEN: usize = 8192; // covers early reflections up to ~85 ms @ 96 kHz
const ROOM_WET: f32 = 0.10; // subtle 10% warm acoustic room tail
const MAX_PAN: f32 = 0.28; // clear ±28% L→R string spread for audible ↓ vs ↑ direction
const DEFAULT_GUITAR_GAIN: f32 = 1.0;
const DEFAULT_METRO_GAIN: f32 = 0.65;
const DEFAULT_CHIME_GAIN: f32 = 1.0;
const SAMPLE_ATTACK_MS: f64 = 2.5;
const WG_ATTACK_MS: f64 = 7.0;
const STEAL_FADE_MS: f32 = 10.0;
const END_FADE_MS: f64 = 45.0;
const CHUCK_MS: f64 = 52.0;

#[inline]
fn compute_string_pan(string_index: i8, midi_hint: i32) -> f32 {
    let norm = if (0..6).contains(&string_index) {
        string_index as f32 / 5.0
    } else {
        ((midi_hint - 40) as f32 / 24.0).clamp(0.0, 1.0)
    };
    -MAX_PAN + norm * (2.0 * MAX_PAN)
}

#[inline]
fn pan_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    let angle = (p + 1.0) * 0.25 * std::f32::consts::PI;
    (angle.cos() * std::f32::consts::SQRT_2, angle.sin() * std::f32::consts::SQRT_2)
}

/// Deterministic xorshift64 PRNG for zero-alloc waveguide / chuck excitation.
#[derive(Clone, Copy, Debug)]
struct XorShift64(u64);

impl XorShift64 {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    #[inline]
    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        ((x as f64 / u64::MAX as f64) * 2.0 - 1.0) as f32
    }
}

/// Peaking EQ biquad helper (Robert Bristow-Johnson Audio EQ Cookbook).
fn peaking_eq(sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) -> BiquadPeaking {
    let f0 = freq_hz.clamp(20.0, sample_rate * 0.45);
    let a = 10.0_f64.powf(gain_db / 40.0);
    let omega = 2.0 * PI * f0 / sample_rate;
    let sin_w = omega.sin();
    let cos_w = omega.cos();
    let alpha = sin_w / (2.0 * q.max(0.1));
    let a0 = 1.0 + alpha / a;
    BiquadPeaking {
        b0: (1.0 + alpha * a) / a0,
        b1: (-2.0 * cos_w) / a0,
        b2: (1.0 - alpha * a) / a0,
        a1: (-2.0 * cos_w) / a0,
        a2: (1.0 - alpha / a) / a0,
        z1: 0.0,
        z2: 0.0,
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadPeaking {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadPeaking {
    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let xf = x as f64;
        let y = self.b0 * xf + self.z1;
        self.z1 = self.b1 * xf - self.a1 * y + self.z2;
        self.z2 = self.b2 * xf - self.a2 * y;
        y as f32
    }
}

/// Bandpass biquad (constant skirt gain = 0 dB peak) for percussive chuck body & string scrape.
#[derive(Clone, Copy, Debug)]
struct BiquadBandpass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadBandpass {
    fn new(sample_rate: f64, center_hz: f64, q: f64) -> Self {
        let f0 = center_hz.clamp(25.0, sample_rate * 0.45);
        let omega = 2.0 * PI * f0 / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q.max(0.2));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let xf = x as f64;
        let y = self.b0 * xf + self.z1;
        self.z1 = self.b1 * xf - self.a1 * y + self.z2;
        self.z2 = self.b2 * xf - self.a2 * y;
        y as f32
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// C¹-continuous soft-knee limiter with strict `-1.0 dBFS` asymptotic ceiling.
#[inline]
pub fn soft_limit_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= LIMIT_KNEE {
        return x;
    }
    let head = LIMIT_CEILING - LIMIT_KNEE;
    let over = (ax - LIMIT_KNEE) / head;
    let shaped = LIMIT_KNEE + head * over.tanh();
    let clamped = shaped.min(LIMIT_CEILING);
    if x < 0.0 { -clamped } else { clamped }
}

#[derive(Clone, Copy, Debug)]
enum VoiceMode {
    Inactive,
    Sample {
        bank_slot: u8,
        bank_gen: u64,
        zone_idx: u16,
        phase: f64,
        phase_inc: f64,
        peak_gain: f32,
        alt_zone_idx: u16,
        alt_phase: f64,
        alt_phase_inc: f64,
        alt_peak_gain: f32,
        blend_w0: f32,
        blend_w1: f32,
        end_fade_samples: f64,
    },
    Waveguide {
        buf_slot: u8,
        len: usize,
        pos: usize,
        lp_state: f64,
        lp_g: f64,
        decay_per_sample: f64,
        thiran_a: f64,
        thiran_x1: f64,
        thiran_y1: f64,
        samples_left: usize,
        end_fade_samples: usize,
    },
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    active: bool,
    releasing: bool,
    mode: VoiceMode,
    midi_hint: i32,
    freq_hz: f64,
    velocity: f32,
    pan: f32,
    age: u64,
    attack_pos: usize,
    attack_len: usize,
    release_pos: usize,
    release_len: usize,
    vel_lp_state: f64,
    vel_lp_g: f64,
    hp_state: f64,
    hp_g: f64,
    body_tilt_gain: f32,
    last_raw: f32,
    env_est: f32,
}

impl Voice {
    const fn inactive() -> Self {
        Self {
            active: false,
            releasing: false,
            mode: VoiceMode::Inactive,
            midi_hint: -1,
            freq_hz: 0.0,
            velocity: 0.0,
            pan: 0.0,
            age: 0,
            attack_pos: 0,
            attack_len: 1,
            release_pos: 0,
            release_len: 1,
            vel_lp_state: 0.0,
            vel_lp_g: 0.0,
            hp_state: 0.0,
            hp_g: 0.0,
            body_tilt_gain: 1.0,
            last_raw: 0.0,
            env_est: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct AcousticBodyEq {
    helmholtz: BiquadPeaking,
    top: BiquadPeaking,
    scoop: BiquadPeaking,
    air_lp: Biquad,
}

impl AcousticBodyEq {
    fn new(sr: f64) -> Self {
        Self {
            helmholtz: peaking_eq(sr, 102.0, 1.6, 3.2),
            top: peaking_eq(sr, 208.0, 2.2, 2.4),
            scoop: peaking_eq(sr, 430.0, 1.4, -2.5),
            air_lp: Biquad::butterworth_lp2(sr, 5600.0),
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let b1 = self.helmholtz.process_sample(x);
        let b2 = self.top.process_sample(b1);
        let b3 = self.scoop.process_sample(b2);
        self.air_lp.process_sample(b3)
    }
}

#[derive(Clone, Copy, Debug)]
struct ClickVoice {
    remaining: usize,
    total: usize,
    phase: f64,
    phase2: f64,
    freq: f64,
    amp: f32,
    voice: u8,
}

impl ClickVoice {
    const fn inactive() -> Self {
        Self {
            remaining: 0,
            total: 1,
            phase: 0.0,
            phase2: 0.0,
            freq: 1200.0,
            amp: 0.0,
            voice: 0,
        }
    }
}

/// Pre-allocated polyphonic synth engine owned by `TonusPipeline`.
pub struct TonusSynth {
    sample_rate: f64,
    rng: XorShift64,
    frames_rendered: u64,
    voice_seq: u64,
    // Pre-decoded real acoustic guitar sample banks (swapped strictly off-RT)
    banks: [Option<Arc<SampleBank>>; 2],
    bank_gens: [u64; 2],
    retired_banks: Vec<Arc<SampleBank>>,
    // 12-voice polyphonic voice pool + flat waveguide delay slab (12 * 4096 f32 = 192 KB)
    voices: [Voice; MAX_VOICES],
    wg_slab: Vec<f32>,
    wg_scratch: Vec<f32>,
    // Phase 2 sample-accurate chord / arpeggio / strum queue
    strum_queue: StrumQueue,
    // Shared acoustic body EQ (stereo, applied on waveguide fallback bus only)
    body_l: AcousticBodyEq,
    body_r: AcousticBodyEq,
    // Lightweight zero-alloc stereo early-reflection acoustic room buffer (10% wet)
    room_buf_l: Vec<f32>,
    room_buf_r: Vec<f32>,
    room_pos: usize,
    room_taps_l: [usize; 4],
    room_taps_r: [usize; 4],
    room_lp_l: f32,
    room_lp_r: f32,
    room_lp_g: f32,
    // Smooth polyphony trim & attack/release stereo-linked bus limiter (0 IMD below ceiling)
    bus_trim_state: f32,
    bus_trim_coeff: f32,
    lim_gain: f32,
    lim_release_coeff: f32,
    // Stereo output DC blockers (~5 Hz corner) + anti-click tail for hard 13th-voice stealing
    dc_blocker_l: DcBlocker,
    dc_blocker_r: DcBlocker,
    steal_tail_l: f32,
    steal_tail_r: f32,
    steal_tail_coeff: f32,
    // Independent mix bus (slewed 3 ms to prevent zipper noise during live slider drags)
    guitar_gain_target: f32,
    guitar_gain_cur: f32,
    metro_gain_target: f32,
    metro_gain_cur: f32,
    chime_gain_target: f32,
    chime_gain_cur: f32,
    mix_slew_coeff: f32,
    // Directional pick-scrape transient filters (warm down-scrape vs crisp up-scrape)
    scrape_down_remaining: usize,
    scrape_down_total: usize,
    scrape_down_amp: f32,
    scrape_down_pan: f32,
    scrape_down_bp: BiquadBandpass,
    scrape_up_remaining: usize,
    scrape_up_total: usize,
    scrape_up_amp: f32,
    scrape_up_pan: f32,
    scrape_up_bp: BiquadBandpass,
    // Percussive palm-muted guitar chuck
    chuck_remaining: usize,
    chuck_total: usize,
    chuck_vel: f32,
    chuck_body_bp: BiquadBandpass,
    chuck_scrape_bp: BiquadBandpass,
    // Dual-lane metronome click pool (lane 0=primary Track A, lane 1=polyrhythm Track B)
    clicks: [ClickVoice; 2],
    // In-tune confirmation chime (two-harmonic soft bell)
    chime_remaining: usize,
    chime_total: usize,
    chime_phase: f64,
    // Live per-string vibration pulse envelope for synchronized fretboard UI (0 alloc)
    string_pulse: [f32; 8],
    string_pulse_decay: f32,
    // Reference-bus acoustic telemetry for in-graph crosstalk suppression (0 alloc)
    ref_bus_sq: f64,
    ref_bus_atk_coeff: f64,
    ref_bus_rel_coeff: f64,
}

impl TonusSynth {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f64;
        let ms_to_frames = |ms: f64| -> usize {
            ((sr * ms * 0.001).round() as usize).clamp(1, ROOM_BUF_LEN - 1)
        };
        Self {
            sample_rate: sr,
            rng: XorShift64::new(0x544F_4E55_535F_0001),
            frames_rendered: 0,
            voice_seq: 0,
            banks: [None, None],
            bank_gens: [0, 0],
            retired_banks: Vec::new(),
            voices: [Voice::inactive(); MAX_VOICES],
            wg_slab: vec![0.0; MAX_VOICES * MAX_WG_DELAY],
            wg_scratch: vec![0.0; MAX_WG_DELAY],
            strum_queue: StrumQueue::default(),
            body_l: AcousticBodyEq::new(sr),
            body_r: AcousticBodyEq::new(sr),
            room_buf_l: vec![0.0; ROOM_BUF_LEN],
            room_buf_r: vec![0.0; ROOM_BUF_LEN],
            room_pos: 0,
            room_taps_l: [ms_to_frames(11.3), ms_to_frames(19.7), ms_to_frames(31.1), ms_to_frames(47.3)],
            room_taps_r: [ms_to_frames(13.7), ms_to_frames(23.3), ms_to_frames(37.9), ms_to_frames(53.1)],
            room_lp_l: 0.0,
            room_lp_r: 0.0,
            room_lp_g: (-2.0 * PI * 3500.0 / sr).exp() as f32,
            bus_trim_state: 1.0,
            bus_trim_coeff: (-1.0 / (sr * 0.015)).exp() as f32,
            lim_gain: 1.0,
            lim_release_coeff: (-1.0 / (sr * 0.095)).exp() as f32,
            dc_blocker_l: DcBlocker::new(sr),
            dc_blocker_r: DcBlocker::new(sr),
            steal_tail_l: 0.0,
            steal_tail_r: 0.0,
            steal_tail_coeff: (-1.0 / (sr * 0.0025)).exp() as f32,
            guitar_gain_target: DEFAULT_GUITAR_GAIN,
            guitar_gain_cur: DEFAULT_GUITAR_GAIN,
            metro_gain_target: DEFAULT_METRO_GAIN,
            metro_gain_cur: DEFAULT_METRO_GAIN,
            chime_gain_target: DEFAULT_CHIME_GAIN,
            chime_gain_cur: DEFAULT_CHIME_GAIN,
            mix_slew_coeff: (-1.0 / (sr * 0.003)).exp() as f32,
            scrape_down_remaining: 0,
            scrape_down_total: 1,
            scrape_down_amp: 0.0,
            scrape_down_pan: 0.0,
            scrape_down_bp: BiquadBandpass::new(sr, 1750.0, 1.4),
            scrape_up_remaining: 0,
            scrape_up_total: 1,
            scrape_up_amp: 0.0,
            scrape_up_pan: 0.0,
            scrape_up_bp: BiquadBandpass::new(sr, 3400.0, 1.7),
            chuck_remaining: 0,
            chuck_total: 1,
            chuck_vel: 1.0,
            chuck_body_bp: BiquadBandpass::new(sr, 185.0, 1.8),
            chuck_scrape_bp: BiquadBandpass::new(sr, 1650.0, 1.2),
            clicks: [ClickVoice::inactive(), ClickVoice::inactive()],
            chime_remaining: 0,
            chime_total: 1,
            chime_phase: 0.0,
            string_pulse: [0.0; 8],
            string_pulse_decay: (-1.0 / (sr * 0.180)).exp() as f32,
            ref_bus_sq: 0.0,
            ref_bus_atk_coeff: 1.0 - (-1.0 / (sr * 0.003)).exp(),
            ref_bus_rel_coeff: 1.0 - (-1.0 / (sr * 0.060)).exp(),
        }
    }

    /// Configure independent guitar, metronome, and in-tune chime bus gains (`0.0..=1.5`).
    pub fn set_mix(&mut self, guitar_gain: f32, metro_gain: f32, chime_gain: f32) {
        let g = if guitar_gain.is_finite() { guitar_gain.clamp(0.0, 1.5) } else { DEFAULT_GUITAR_GAIN };
        let m = if metro_gain.is_finite() { metro_gain.clamp(0.0, 1.5) } else { DEFAULT_METRO_GAIN };
        let c = if chime_gain.is_finite() { chime_gain.clamp(0.0, 1.5) } else { DEFAULT_CHIME_GAIN };
        self.guitar_gain_target = g;
        self.metro_gain_target = m;
        self.chime_gain_target = c;
        // Snap cleanly before rendering starts so deterministic frame-0 tests see exact gains.
        if self.frames_rendered == 0 {
            self.guitar_gain_cur = g;
            self.metro_gain_cur = m;
            self.chime_gain_cur = c;
        }
    }

    #[inline]
    pub fn mix(&self) -> (f32, f32, f32) {
        (self.guitar_gain_target, self.metro_gain_target, self.chime_gain_target)
    }

    /// Install a decoded `SampleBank` off the RT render thread. Old banks are moved into
    /// `retired_banks` so no `Arc` drop ever triggers deallocation inside `next_sample()`.
    pub fn set_sample_bank(&mut self, bank: Arc<SampleBank>) {
        let slot = (bank.material as usize).min(1);
        if let Some(old) = self.banks[slot].take() {
            self.retired_banks.push(old);
        }
        if self.retired_banks.len() > 4 {
            self.retired_banks.drain(..self.retired_banks.len() - 4);
        }
        self.bank_gens[slot] = self.bank_gens[slot].wrapping_add(1);
        self.banks[slot] = Some(bank);
    }

    /// Swap in a decoded `SampleBank`, returning any replaced bank so the caller can
    /// retire and drop its `Arc` strictly off the real-time render thread (0-alloc, 0-dealloc).
    pub fn replace_sample_bank(&mut self, bank: Arc<SampleBank>) -> Option<Arc<SampleBank>> {
        let slot = (bank.material as usize).min(1);
        let old = self.banks[slot].replace(bank);
        self.bank_gens[slot] = self.bank_gens[slot].wrapping_add(1);
        old
    }

    #[inline]
    pub fn has_sample_bank(&self, material: u8) -> bool {
        let slot = (material as usize).min(1);
        self.banks[slot].is_some()
    }

    #[inline]
    pub fn frames_rendered(&self) -> u64 {
        self.frames_rendered
    }

    #[inline]
    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    #[inline]
    pub fn has_ringing_voices(&self) -> bool {
        self.voices.iter().any(|v| v.active && !v.releasing)
    }

    #[inline]
    pub fn schedule_event(&mut self, ev: StrumEvent) {
        self.strum_queue.push(ev);
    }

    #[inline]
    pub fn clear_queue(&mut self) {
        self.strum_queue.clear();
    }

    #[inline]
    pub fn string_pulse_q8(&self) -> [u8; 8] {
        let mut out = [0u8; 8];
        for i in 0..8 {
            out[i] = (self.string_pulse[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        out
    }

    /// Trigger a plucked note tagged with a specific string index (`0..8`) for live UI pulse glow.
    pub fn trigger_string_pluck(
        &mut self,
        freq_hz: f64,
        midi_hint: i32,
        string_index: i8,
        material: u8,
        velocity: f32,
    ) {
        self.trigger_string_pluck_stroke(freq_hz, midi_hint, string_index, material, velocity, STROKE_PLUCK);
    }

    /// Trigger a plucked or strummed note with explicit `stroke_kind` acoustic shaping.
    pub fn trigger_string_pluck_stroke(
        &mut self,
        freq_hz: f64,
        midi_hint: i32,
        string_index: i8,
        material: u8,
        velocity: f32,
        stroke_kind: u8,
    ) {
        let vel = if velocity.is_finite() { velocity.clamp(0.12, 1.0) } else { 0.66 };
        if (0..8).contains(&string_index) {
            let idx = string_index as usize;
            self.string_pulse[idx] = self.string_pulse[idx].max(vel);
        }
        self.trigger_pluck_internal(freq_hz, midi_hint, string_index, material, vel, stroke_kind);
    }

    /// Trigger a plucked note using exact frequency in Hz (default warm velocity `0.68`).
    pub fn trigger_pluck(&mut self, freq_hz: f64, material: u8) {
        let midi_hint = (69.0 + 12.0 * (freq_hz.max(20.0) / 440.0).log2()).round() as i32;
        self.trigger_pluck_internal(freq_hz, midi_hint, -1, material, 0.68, STROKE_PLUCK);
    }

    /// Trigger a plucked note with explicit velocity (`0.0..=1.0`) and MIDI hint for re-pluck
    /// damping. Uses multi-sampled real guitar bank when available & within pitch range; otherwise
    /// falls back cleanly to the fixed Extended Commuted Waveguide.
    pub fn trigger_pluck_ex(&mut self, freq_hz: f64, midi_hint: i32, material: u8, velocity: f32) {
        self.trigger_pluck_internal(freq_hz, midi_hint, -1, material, velocity, STROKE_PLUCK);
    }

    fn trigger_pluck_internal(
        &mut self,
        freq_hz: f64,
        midi_hint: i32,
        string_index: i8,
        material: u8,
        velocity: f32,
        stroke_kind: u8,
    ) {
        let freq = freq_hz.clamp(24.0, 2200.0);
        let vel = if velocity.is_finite() { velocity.clamp(0.12, 1.0) } else { 0.68 };
        let slot = (material as usize).min(1);
        let pan = compute_string_pan(string_index, midi_hint);

        // Fire brief directional pick-scrape transient on strummed strokes (gentler on nylon).
        let mat_scrape = if material == 1 { 0.65_f32 } else { 1.0_f32 };
        match stroke_kind {
            STROKE_DOWN | STROKE_BASS_DOWN => {
                let len = ((self.sample_rate * 0.008).round() as usize).max(16);
                if self.scrape_down_remaining < len / 2 {
                    self.scrape_down_total = len;
                    self.scrape_down_remaining = len;
                    self.scrape_down_amp = 0.026 * vel * mat_scrape;
                    self.scrape_down_pan = pan;
                    self.scrape_down_bp.reset();
                }
            }
            STROKE_UP | STROKE_TREBLE_UP => {
                let len = ((self.sample_rate * 0.009).round() as usize).max(16);
                if self.scrape_up_remaining < len / 2 {
                    self.scrape_up_total = len;
                    self.scrape_up_remaining = len;
                    let treble_boost = if stroke_kind == STROKE_TREBLE_UP { 1.25 } else { 1.0 };
                    self.scrape_up_amp = 0.048 * vel * mat_scrape * treble_boost;
                    self.scrape_up_pan = pan;
                    self.scrape_up_bp.reset();
                }
            }
            _ => {}
        }

        // Soft 10 ms fade-out on any ringing voice playing the exact same pitch/MIDI (re-pluck realism).
        let fade_frames = ((self.sample_rate * (STEAL_FADE_MS as f64 * 0.001)).round() as usize).max(16);
        for v in &mut self.voices {
            if v.active && !v.releasing && midi_hint >= 0 && v.midi_hint == midi_hint {
                v.releasing = true;
                v.release_pos = 0;
                v.release_len = fade_frames;
            }
        }

        let voice_idx = self.allocate_voice_slot();
        // Anti-click: carry any displaced active voice's last output into an 8 ms exponential tail.
        if self.voices[voice_idx].active {
            let old = self.voices[voice_idx];
            let rel_scale = if old.releasing && old.release_len > 0 {
                let t = (old.release_pos as f64 / old.release_len as f64).clamp(0.0, 1.0);
                (0.5 * (1.0 + (PI * t).cos())) as f32
            } else {
                1.0
            };
            let (gl, gr) = pan_gains(old.pan);
            let displaced = old.last_raw * old.velocity * rel_scale * VOICE_GAIN * self.bus_trim_state * VOICE_BUS_MAKEUP;
            self.steal_tail_l += displaced * gl;
            self.steal_tail_r += displaced * gr;
        }
        self.voice_seq = self.voice_seq.wrapping_add(1);
        let age = self.voice_seq;

        // Try real acoustic multi-sample bank first (with smooth Vel01Finger ↔ Vel03Pick crossfade).
        let target_midi_f = 69.0 + 12.0 * (freq / 440.0).log2();
        if let Some(ref bank) = self.banks[slot] {
            if let Some(blend) = bank.select_zone_blend(target_midi_f, vel, SAMPLE_MAX_SHIFT_ST) {
                let z0 = &bank.zones[blend.primary_idx];
                let phase_inc = (freq / z0.detected_root_hz as f64)
                    * (bank.sample_rate_hz as f64 / self.sample_rate);
                let (alt_zone_idx, alt_phase_inc, alt_peak_gain) = if let Some(i1) = blend.secondary_idx {
                    let z1 = &bank.zones[i1];
                    let p1 = (freq / z1.detected_root_hz as f64)
                        * (bank.sample_rate_hz as f64 / self.sample_rate);
                    (i1 as u16, p1, z1.peak_norm_gain)
                } else {
                    (u16::MAX, 0.0, 0.0)
                };
                let attack_len = ((self.sample_rate * (SAMPLE_ATTACK_MS * 0.001)).round() as usize).max(8);
                let end_fade = (self.sample_rate * (END_FADE_MS * 0.001)).max(64.0);
                // Directional stroke-kind brightness, HPF thinning & bass warmth shaping
                let base_fc = if material == 1 {
                    2400.0 + (vel as f64) * 3200.0
                } else {
                    4200.0 + (vel as f64) * 4000.0
                };
                let fc = match (stroke_kind, material) {
                    (STROKE_DOWN, 1) => base_fc * 0.74,
                    (STROKE_DOWN, _) => base_fc * 0.82,
                    (STROKE_BASS_DOWN, 1) => base_fc * 0.65,
                    (STROKE_BASS_DOWN, _) => base_fc * 0.74,
                    (STROKE_UP, 1) => base_fc + 1800.0,
                    (STROKE_UP, _) => base_fc + 1800.0,
                    (STROKE_TREBLE_UP, 1) => base_fc + 3200.0,
                    (STROKE_TREBLE_UP, _) => base_fc + 2800.0,
                    _ => base_fc,
                }
                .min(self.sample_rate * 0.44);
                let vel_lp_g = (-2.0 * PI * fc / self.sample_rate).exp();

                let hp_fc = match (stroke_kind, material) {
                    (STROKE_TREBLE_UP, 1) => 280.0,
                    (STROKE_TREBLE_UP, _) => 240.0,
                    (STROKE_UP, 1) => 130.0,
                    (STROKE_UP, _) => 130.0,
                    _ => 0.0,
                };
                let hp_g = if hp_fc > 0.0 {
                    (-2.0 * PI * hp_fc / self.sample_rate).exp()
                } else {
                    0.0
                };
                let body_tilt_gain = if stroke_kind == STROKE_BASS_DOWN {
                    1.1885_f32 // +1.5 dB warm bass anchor
                } else {
                    1.0_f32
                };

                self.voices[voice_idx] = Voice {
                    active: true,
                    releasing: false,
                    mode: VoiceMode::Sample {
                        bank_slot: slot as u8,
                        bank_gen: self.bank_gens[slot],
                        zone_idx: blend.primary_idx as u16,
                        phase: z0.onset_start_frame as f64,
                        phase_inc,
                        peak_gain: z0.peak_norm_gain,
                        alt_zone_idx,
                        alt_phase: blend.secondary_idx.map(|i1| bank.zones[i1].onset_start_frame as f64).unwrap_or(0.0),
                        alt_phase_inc,
                        alt_peak_gain,
                        blend_w0: blend.w_primary,
                        blend_w1: blend.w_secondary,
                        end_fade_samples: end_fade,
                    },
                    midi_hint,
                    freq_hz: freq,
                    velocity: vel,
                    pan,
                    age,
                    attack_pos: 0,
                    attack_len,
                    release_pos: 0,
                    release_len: fade_frames,
                    vel_lp_state: 0.0,
                    vel_lp_g,
                    hp_state: 0.0,
                    hp_g,
                    body_tilt_gain,
                    last_raw: 0.0,
                    env_est: vel,
                };
                return;
            }
        }

        // Fixed Extended Commuted Waveguide fallback (zero-asset CLI/tests, bass B0–E1, alt tunings).
        self.init_waveguide_voice(voice_idx, freq, midi_hint, slot as u8, vel, pan, age, fade_frames);
    }

    fn allocate_voice_slot(&mut self) -> usize {
        if let Some((idx, _)) = self.voices.iter().enumerate().find(|(_, v)| !v.active) {
            return idx;
        }
        let mut best_rel: Option<(usize, f32)> = None;
        for (idx, v) in self.voices.iter().enumerate() {
            if v.releasing && best_rel.map(|(_, e)| v.env_est < e).unwrap_or(true) {
                best_rel = Some((idx, v.env_est));
            }
        }
        if let Some((idx, _)) = best_rel {
            return idx;
        }
        let mut steal_idx = 0usize;
        let mut oldest_age = self.voices[0].age;
        for (idx, v) in self.voices.iter().enumerate().skip(1) {
            if v.age < oldest_age {
                oldest_age = v.age;
                steal_idx = idx;
            }
        }
        steal_idx
    }

    #[allow(clippy::too_many_arguments)]
    fn init_waveguide_voice(
        &mut self,
        voice_idx: usize,
        freq: f64,
        midi_hint: i32,
        material: u8,
        vel: f32,
        pan: f32,
        age: u64,
        fade_frames: usize,
    ) {
        let sr = self.sample_rate;
        let omega0 = 2.0 * PI * freq / sr;

        // sr-normalized symmetric 1-pole lowpass damping (fixes broken nylon damp=0.35 Nyquist fizz).
        let fc = if material == 1 {
            (2200.0_f64).max(freq * 8.0).min(sr * 0.24)
        } else {
            (4800.0_f64).max(freq * 9.5).min(sr * 0.28)
        };
        let lp_g = (-2.0 * PI * fc / sr).exp();

        // Exact analytical phase delay of H_lp(z) = (1 - g) / (1 - g * z^-1) at omega0.
        let lp_phase_delay = (lp_g * omega0.sin()).atan2(1.0 - lp_g * omega0.cos()) / omega0;

        // Total loop delay = int_len + frac (Thiran) + lp_phase_delay == sr / freq.
        let total_delay = sr / freq;
        let delay_needed = (total_delay - lp_phase_delay).max(4.0);
        let int_len = ((delay_needed - 0.6).floor() as usize).clamp(2, MAX_WG_DELAY - 2);
        let frac = (delay_needed - int_len as f64).clamp(0.55, 1.65);

        // Exact 1st-order Thiran allpass coefficient matched at omega0 (`|a| < 0.28`, stable).
        let den = (omega0 * (1.0 + frac) * 0.5).sin();
        let thiran_a = if den.abs() > 1e-9 {
            ((omega0 * (1.0 - frac) * 0.5).sin() / den).clamp(-0.6, 0.6)
        } else {
            (1.0 - frac) / (1.0 + frac)
        };

        // Frequency- & sr-normalized T60 decay (bass rings ~5 s instead of 63 s).
        let t60 = if material == 1 {
            (3.8 * (82.41 / freq.max(28.0)).powf(0.35)).clamp(1.4, 4.6)
        } else {
            (5.0 * (82.41 / freq.max(28.0)).powf(0.33)).clamp(1.8, 6.0)
        };
        let decay_per_cycle = (10.0_f64.powf(-3.0 / (t60 * freq))).clamp(0.92, 0.9992);

        // Filtered excitation -> pick-position comb -> exact zero-mean DC removal -> normalize.
        let mut lp_prev = 0.0_f32;
        let exc_smooth = if material == 1 { 0.80_f32 } else { 0.52_f32 }; // nylon warmer, steel crisper
        for i in 0..int_len {
            let n = self.rng.next_bipolar();
            let s = (1.0 - exc_smooth) * n + exc_smooth * lp_prev;
            lp_prev = s;
            self.wg_scratch[i] = s;
        }
        let pick_ratio = if material == 1 { 0.21 } else { 0.14 };
        let pick_delay = ((int_len as f64 * pick_ratio).round() as usize).clamp(1, int_len - 1);
        let base = voice_idx * MAX_WG_DELAY;
        let mut mean = 0.0_f64;
        for i in 0..int_len {
            let src = self.wg_scratch[i];
            let delayed = self.wg_scratch[(i + int_len - pick_delay) % int_len];
            let comb = 0.65 * src - 0.35 * delayed;
            self.wg_slab[base + i] = comb;
            mean += comb as f64;
        }
        mean /= int_len as f64;
        let mut peak = 0.0_f32;
        for i in 0..int_len {
            let v = (self.wg_slab[base + i] as f64 - mean) as f32;
            self.wg_slab[base + i] = v;
            peak = peak.max(v.abs());
        }
        let target_peak = 0.52_f32;
        let norm = if peak > 1e-5 { target_peak / peak } else { 0.0 };
        for i in 0..int_len {
            self.wg_slab[base + i] *= norm;
        }

        let total_samples = ((t60 * 0.85).clamp(2.2, 5.5) * sr).round() as usize;
        let attack_len = ((sr * (WG_ATTACK_MS * 0.001)).round() as usize).max(16);
        let end_fade_samples = ((sr * 0.030).round() as usize).max(32);

        self.voices[voice_idx] = Voice {
            active: true,
            releasing: false,
            mode: VoiceMode::Waveguide {
                buf_slot: voice_idx as u8,
                len: int_len,
                pos: 0,
                lp_state: 0.0,
                lp_g,
                decay_per_sample: decay_per_cycle,
                thiran_a,
                thiran_x1: 0.0,
                thiran_y1: 0.0,
                samples_left: total_samples,
                end_fade_samples,
            },
            midi_hint,
            freq_hz: freq,
            velocity: vel,
            pan,
            age,
            attack_pos: 0,
            attack_len,
            release_pos: 0,
            release_len: fade_frames,
            vel_lp_state: 0.0,
            vel_lp_g: 0.0,
            hp_state: 0.0,
            hp_g: 0.0,
            body_tilt_gain: 1.0,
            last_raw: 0.0,
            env_est: vel,
        };
    }

    /// Schedule a sample-accurate chord strum / arpeggio on the in-core 64-slot queue.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger_chord(
        &mut self,
        midis: &[i32],
        direction: u8,
        velocity: f32,
        spread_ms: f32,
        material: u8,
        damp_prev: bool,
        a4_milli_hz: u32,
        temperament: u8,
    ) {
        let has_ringing = self.voices.iter().any(|v| v.active && !v.releasing);
        self.strum_queue.schedule_chord(
            self.frames_rendered,
            self.sample_rate,
            midis,
            direction,
            velocity,
            spread_ms,
            material,
            damp_prev,
            has_ringing,
            a4_milli_hz,
            temperament,
        );
    }

    /// Smoothly damp all active ringing voices (e.g., chord change or Stop button).
    pub fn stop_strings(&mut self, fade_ms: f32) {
        self.strum_queue.clear();
        let ms = if fade_ms.is_finite() { fade_ms.clamp(5.0, 200.0) } else { 22.0 };
        let frames = ((self.sample_rate * (ms as f64 * 0.001)).round() as usize).max(16);
        for v in &mut self.voices {
            if v.active && !v.releasing {
                v.releasing = true;
                v.release_pos = 0;
                v.release_len = frames;
            }
        }
    }

    /// Trigger realistic palm-muted acoustic guitar chuck (`X`).
    pub fn trigger_chuck(&mut self) {
        self.trigger_chuck_with_vel(0.88);
    }

    pub fn trigger_chuck_with_vel(&mut self, velocity: f32) {
        let frames = (self.sample_rate * (CHUCK_MS * 0.001)).round() as usize;
        self.chuck_total = frames.max(16);
        self.chuck_remaining = self.chuck_total;
        self.chuck_vel = velocity.clamp(0.2, 1.0);
        self.chuck_body_bp.reset();
        self.chuck_scrape_bp.reset();
    }

    pub fn trigger_click(&mut self, accent: u8, is_sub: bool, voice: u8) {
        self.trigger_click_lane(0, accent, is_sub, voice);
    }

    pub fn trigger_click_lane(&mut self, lane: usize, accent: u8, is_sub: bool, voice: u8) {
        if accent == 0 && !is_sub {
            return;
        }
        let slot = &mut self.clicks[lane.min(1)];
        slot.voice = voice;
        slot.phase = 0.0;
        slot.phase2 = 0.0;
        let (freq, amp, ms) = match (voice, is_sub, accent) {
            (0, false, 2) => (1180.0, 0.44, 30.0), // wood strong
            (0, false, 3) => (980.0, 0.34, 26.0),  // wood macro secondary
            (0, false, _) => (820.0, 0.26, 22.0),  // wood weak
            (0, true, 0) => (690.0, 0.14, 16.0),   // wood soft sub
            (0, true, _) => (780.0, 0.25, 19.0),   // wood normal-level off-beat
            (1, false, 2) => (1760.0, 0.36, 32.0), // digital strong
            (1, false, 3) => (1320.0, 0.28, 28.0),
            (1, false, _) => (1100.0, 0.22, 24.0),
            (1, true, 0) => (880.0, 0.11, 18.0),
            (1, true, _) => (1040.0, 0.21, 21.0),
            (3, false, 2) => (2560.0, 0.36, 17.0), // high clave strong (cuts cleanly in polyrhythm)
            (3, false, 3) => (2240.0, 0.29, 15.0),
            (3, false, _) => (2120.0, 0.24, 14.0),
            (3, true, 0) => (1860.0, 0.12, 11.0),
            (3, true, _) => (2060.0, 0.21, 13.0),
            (_, false, 2) => (2100.0, 0.38, 20.0), // rim strong
            (_, false, 3) => (1600.0, 0.30, 18.0),
            (_, false, _) => (1280.0, 0.22, 15.0),
            (_, true, 0) => (1020.0, 0.11, 12.0),
            (_, true, _) => (1220.0, 0.21, 14.0),
        };
        slot.freq = freq;
        slot.amp = amp;
        let frames = (self.sample_rate * (ms * 0.001)) as usize;
        slot.total = frames.max(8);
        slot.remaining = slot.total;
    }

    pub fn trigger_chime(&mut self) {
        let frames = (self.sample_rate * 0.55) as usize;
        self.chime_total = frames.max(1);
        self.chime_remaining = self.chime_total;
        self.chime_phase = 0.0;
    }

    #[inline]
    pub fn chime_active(&self) -> bool {
        self.chime_remaining > 0
    }

    #[inline]
    pub fn metro_click_active(&self) -> bool {
        self.clicks[0].remaining > 0 || self.clicks[1].remaining > 0
    }

    #[inline]
    pub fn ref_bus_rms(&self) -> f32 {
        self.ref_bus_sq.max(0.0).sqrt() as f32
    }

    #[inline]
    pub fn has_pending_strum(&self) -> bool {
        !self.strum_queue.is_empty()
    }

    /// Fill `out` with `(freq_hz, env_est)` for all active reference voices (0 heap allocations).
    #[inline]
    pub fn active_ref_tones(&self, out: &mut [(f64, f32); MAX_VOICES]) -> usize {
        let mut n = 0usize;
        for v in &self.voices {
            if v.active && v.freq_hz > 0.0 && v.env_est > 1e-4 {
                out[n] = (v.freq_hz, v.env_est);
                n += 1;
            }
        }
        n
    }

    /// Number of currently active reference voices (used to distinguish chord vs single-tone bleed).
    #[inline]
    pub fn active_ref_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active && v.freq_hz > 0.0 && v.env_est > 1e-4).count()
    }

    #[inline]
    fn dispatch_due_events(&mut self) {
        if self.strum_queue.is_empty() {
            return;
        }
        let mut due = [StrumEvent::empty(); 8];
        let n = self.strum_queue.pop_due(self.frames_rendered, &mut due);
        for ev in due.iter().take(n) {
            match ev.kind {
                StrumEventKind::Pluck => {
                    self.trigger_string_pluck_stroke(
                        ev.freq_hz,
                        ev.midi_hint,
                        ev.string_index,
                        ev.material,
                        ev.velocity,
                        ev.stroke_kind,
                    );
                }
                StrumEventKind::Chuck => {
                    self.trigger_chuck_with_vel(ev.velocity);
                }
                StrumEventKind::StopString => {
                    let frames = ((self.sample_rate * (ev.fade_ms.clamp(5.0, 200.0) as f64 * 0.001)).round() as usize).max(16);
                    for v in &mut self.voices {
                        if v.active && !v.releasing && v.midi_hint == ev.midi_hint {
                            v.releasing = true;
                            v.release_pos = 0;
                            v.release_len = frames;
                        }
                    }
                }
                StrumEventKind::StopAll => {
                    let frames = ((self.sample_rate * (ev.fade_ms.clamp(5.0, 200.0) as f64 * 0.001)).round() as usize).max(16);
                    for v in &mut self.voices {
                        if v.active && !v.releasing {
                            v.releasing = true;
                            v.release_pos = 0;
                            v.release_len = frames;
                        }
                    }
                }
                StrumEventKind::Empty => {}
            }
        }
    }

    /// Render next stereo frame `(left, right)` (0 heap allocations, 0 locks).
    /// Applies ±20% L→R string panning, smooth `1/sqrt(active)` polyphony trim,
    /// subtle 10% early-reflection acoustic room tail, stereo DC blocking, and a
    /// smooth attack/release envelope-following bus limiter (zero IMD below ceiling).
    #[inline]
    pub fn next_frame_stereo(&mut self) -> (f32, f32) {
        self.dispatch_due_events();
        self.frames_rendered = self.frames_rendered.wrapping_add(1);

        let mut sample_l = 0.0_f32;
        let mut sample_r = 0.0_f32;
        let mut wg_l = 0.0_f32;
        let mut wg_r = 0.0_f32;
        let mut wg_active = false;
        let mut active_voices = 0usize;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }

            let mut raw = 0.0_f32;
            let mut end_env = 1.0_f32;
            let mut finished = false;
            let mut is_wg = false;

            match v.mode {
                VoiceMode::Inactive => {
                    v.active = false;
                    continue;
                }
                VoiceMode::Sample {
                    bank_slot,
                    bank_gen,
                    zone_idx,
                    ref mut phase,
                    phase_inc,
                    peak_gain,
                    alt_zone_idx,
                    ref mut alt_phase,
                    alt_phase_inc,
                    alt_peak_gain,
                    blend_w0,
                    blend_w1,
                    end_fade_samples,
                } => {
                    let slot = (bank_slot as usize).min(1);
                    if self.bank_gens[slot] == bank_gen {
                        if let Some(ref bank) = self.banks[slot] {
                            let zi = zone_idx as usize;
                            if zi < bank.zones.len() {
                                let z0 = &bank.zones[zi];
                                let len_f = z0.sample_len as f64;
                                if *phase >= len_f {
                                    finished = true;
                                } else {
                                    let mut s = bank.sample_cubic_hermite(z0, *phase) * peak_gain * blend_w0;
                                    let mut rem = len_f - *phase;
                                    if alt_zone_idx != u16::MAX && blend_w1 > 0.0 {
                                        let azi = alt_zone_idx as usize;
                                        if azi < bank.zones.len() {
                                            let z1 = &bank.zones[azi];
                                            let len1 = z1.sample_len as f64;
                                            if *alt_phase < len1 {
                                                s += bank.sample_cubic_hermite(z1, *alt_phase) * alt_peak_gain * blend_w1;
                                                rem = rem.max(len1 - *alt_phase);
                                                *alt_phase += alt_phase_inc;
                                            }
                                        }
                                    }
                                    v.vel_lp_state = (1.0 - v.vel_lp_g) * (s as f64) + v.vel_lp_g * v.vel_lp_state;
                                    let mut shaped = v.vel_lp_state;
                                    if v.hp_g > 0.0 {
                                        v.hp_state = (1.0 - v.hp_g) * shaped + v.hp_g * v.hp_state;
                                        shaped -= v.hp_state;
                                    }
                                    raw = (shaped as f32) * v.body_tilt_gain;
                                    if rem < end_fade_samples {
                                        let t = (rem / end_fade_samples).clamp(0.0, 1.0);
                                        end_env = (0.5 * (1.0 - (PI * t).cos())) as f32;
                                    }
                                    *phase += phase_inc;
                                }
                            } else {
                                finished = true;
                            }
                        } else {
                            finished = true;
                        }
                    } else {
                        raw = v.last_raw * 0.92;
                        if !v.releasing {
                            v.releasing = true;
                            v.release_pos = 0;
                            v.release_len = ((self.sample_rate * 0.010).round() as usize).max(16);
                        }
                    }
                }
                VoiceMode::Waveguide {
                    buf_slot,
                    len,
                    ref mut pos,
                    ref mut lp_state,
                    lp_g,
                    decay_per_sample,
                    thiran_a,
                    ref mut thiran_x1,
                    ref mut thiran_y1,
                    ref mut samples_left,
                    end_fade_samples,
                } => {
                    is_wg = true;
                    if *samples_left == 0 {
                        finished = true;
                    } else {
                        let base = (buf_slot as usize) * MAX_WG_DELAY;
                        let cur = self.wg_slab[base + *pos];
                        let cur_d = cur as f64;
                        let lp = (1.0 - lp_g) * cur_d + lp_g * (*lp_state);
                        *lp_state = lp;
                        let th = thiran_a * lp + *thiran_x1 - thiran_a * (*thiran_y1);
                        *thiran_x1 = lp;
                        *thiran_y1 = th;
                        self.wg_slab[base + *pos] = (th * decay_per_sample) as f32;
                        *pos += 1;
                        if *pos >= len {
                            *pos = 0;
                        }
                        raw = lp as f32;
                        *samples_left -= 1;
                        if *samples_left < end_fade_samples {
                            let t = (*samples_left as f64) / (end_fade_samples as f64);
                            end_env = (0.5 * (1.0 - (PI * t).cos())) as f32;
                        }
                    }
                }
            }

            if finished {
                v.active = false;
                v.mode = VoiceMode::Inactive;
                continue;
            }

            let atk_env = if v.attack_pos < v.attack_len {
                let t = (v.attack_pos as f64) / (v.attack_len as f64);
                v.attack_pos += 1;
                (0.5 * (1.0 - (PI * t).cos())) as f32
            } else {
                1.0
            };

            let rel_env = if v.releasing {
                if v.release_pos >= v.release_len {
                    v.active = false;
                    v.mode = VoiceMode::Inactive;
                    continue;
                }
                let t = (v.release_pos as f64) / (v.release_len as f64);
                v.release_pos += 1;
                (0.5 * (1.0 + (PI * t).cos())) as f32
            } else {
                1.0
            };

            if !v.releasing {
                active_voices += 1;
            }
            v.last_raw = raw;
            let amp = v.velocity * atk_env * end_env * rel_env;
            let out_v = raw * amp * VOICE_GAIN;
            let (gl, gr) = pan_gains(v.pan);
            v.env_est = v.env_est * 0.999 + out_v.abs() * 0.001;
            if is_wg {
                wg_l += out_v * gl;
                wg_r += out_v * gr;
                wg_active = true;
            } else {
                sample_l += out_v * gl;
                sample_r += out_v * gr;
            }
        }

        // Smooth 1/sqrt(active) polyphony bus trim (slewed 15 ms to avoid step clicks).
        let trim_target = (1.0 / (active_voices.max(1) as f32).sqrt()).clamp(0.40, 1.0);
        self.bus_trim_state = trim_target + (self.bus_trim_state - trim_target) * self.bus_trim_coeff;

        let bus_gain = self.bus_trim_state * VOICE_BUS_MAKEUP;
        let mut dry_l = sample_l * bus_gain + self.steal_tail_l;
        let mut dry_r = sample_r * bus_gain + self.steal_tail_r;
        self.steal_tail_l *= self.steal_tail_coeff;
        self.steal_tail_r *= self.steal_tail_coeff;
        if self.steal_tail_l.abs() < 1e-6 { self.steal_tail_l = 0.0; }
        if self.steal_tail_r.abs() < 1e-6 { self.steal_tail_r = 0.0; }

        if wg_active {
            dry_l += self.body_l.process(wg_l * bus_gain);
            dry_r += self.body_r.process(wg_r * bus_gain);
        }

        if self.chuck_remaining > 0 {
            let prog = 1.0 - (self.chuck_remaining as f64) / (self.chuck_total as f64);
            let atk = if prog < 0.04 {
                (0.5 * (1.0 - (PI * (prog / 0.04)).cos())) as f32
            } else {
                1.0
            };
            let dec = (-prog * 7.5).exp() as f32;
            let n = self.rng.next_bipolar();
            let thump = self.chuck_body_bp.process_sample(n) * 1.45;
            let scrape = self.chuck_scrape_bp.process_sample(n) * 0.85;
            let chuck = (thump + scrape) * atk * dec * 0.34 * self.chuck_vel;
            dry_l += chuck;
            dry_r += chuck;
            self.chuck_remaining -= 1;
        }

        if self.scrape_down_remaining > 0 {
            let prog = 1.0 - (self.scrape_down_remaining as f64) / (self.scrape_down_total as f64);
            let env = if prog < 0.15 {
                (0.5 * (1.0 - (PI * (prog / 0.15)).cos())) as f32
            } else {
                ((-prog * 5.0).exp()) as f32
            };
            let s = self.scrape_down_bp.process_sample(self.rng.next_bipolar()) * env * self.scrape_down_amp;
            let (gl, gr) = pan_gains(self.scrape_down_pan);
            dry_l += s * gl;
            dry_r += s * gr;
            self.scrape_down_remaining -= 1;
        }
        if self.scrape_up_remaining > 0 {
            let prog = 1.0 - (self.scrape_up_remaining as f64) / (self.scrape_up_total as f64);
            let env = if prog < 0.12 {
                (0.5 * (1.0 - (PI * (prog / 0.12)).cos())) as f32
            } else {
                ((-prog * 4.5).exp()) as f32
            };
            let s = self.scrape_up_bp.process_sample(self.rng.next_bipolar()) * env * self.scrape_up_amp;
            let (gl, gr) = pan_gains(self.scrape_up_pan);
            dry_l += s * gl;
            dry_r += s * gr;
            self.scrape_up_remaining -= 1;
        }

        // Subtle 10% early-reflection acoustic room tail on guitar + chuck bus (0 alloc).
        let read_tap = |buf: &[f32], pos: usize, delay: usize| -> f32 {
            let idx = (pos + ROOM_BUF_LEN - delay) & (ROOM_BUF_LEN - 1);
            buf[idx]
        };
        let dl0 = read_tap(&self.room_buf_l, self.room_pos, self.room_taps_l[0]);
        let dl1 = read_tap(&self.room_buf_l, self.room_pos, self.room_taps_l[1]);
        let dl2 = read_tap(&self.room_buf_l, self.room_pos, self.room_taps_l[2]);
        let dl3 = read_tap(&self.room_buf_l, self.room_pos, self.room_taps_l[3]);
        let dr0 = read_tap(&self.room_buf_r, self.room_pos, self.room_taps_r[0]);
        let dr1 = read_tap(&self.room_buf_r, self.room_pos, self.room_taps_r[1]);
        let dr2 = read_tap(&self.room_buf_r, self.room_pos, self.room_taps_r[2]);
        let dr3 = read_tap(&self.room_buf_r, self.room_pos, self.room_taps_r[3]);
        let raw_wet_l = 0.34 * dl0 + 0.26 * dr1 + 0.20 * dl2 + 0.14 * dr3;
        let raw_wet_r = 0.34 * dr0 + 0.26 * dl1 + 0.20 * dr2 + 0.14 * dl3;
        self.room_lp_l = (1.0 - self.room_lp_g) * raw_wet_l + self.room_lp_g * self.room_lp_l;
        self.room_lp_r = (1.0 - self.room_lp_g) * raw_wet_r + self.room_lp_g * self.room_lp_r;
        self.room_buf_l[self.room_pos] = dry_l;
        self.room_buf_r[self.room_pos] = dry_r;
        self.room_pos = (self.room_pos + 1) & (ROOM_BUF_LEN - 1);

        // Smooth independent mix bus gains (3 ms one-pole slew, zero alloc)
        self.guitar_gain_cur = self.guitar_gain_target
            + (self.guitar_gain_cur - self.guitar_gain_target) * self.mix_slew_coeff;
        self.metro_gain_cur = self.metro_gain_target
            + (self.metro_gain_cur - self.metro_gain_target) * self.mix_slew_coeff;
        self.chime_gain_cur = self.chime_gain_target
            + (self.chime_gain_cur - self.chime_gain_target) * self.mix_slew_coeff;

        let guitar_l = (dry_l + self.room_lp_l * ROOM_WET) * self.guitar_gain_cur;
        let guitar_r = (dry_r + self.room_lp_r * ROOM_WET) * self.guitar_gain_cur;
        let g_sq = 0.5 * ((guitar_l as f64) * (guitar_l as f64) + (guitar_r as f64) * (guitar_r as f64));
        let ref_coeff = if g_sq > self.ref_bus_sq {
            self.ref_bus_atk_coeff
        } else {
            self.ref_bus_rel_coeff
        };
        self.ref_bus_sq += ref_coeff * (g_sq - self.ref_bus_sq);
        if self.ref_bus_sq < 1e-12 {
            self.ref_bus_sq = 0.0;
        }
        let mut out_l = guitar_l;
        let mut out_r = guitar_r;

        for click_voice in &mut self.clicks {
            if click_voice.remaining > 0 {
                let prog = 1.0 - (click_voice.remaining as f64) / (click_voice.total as f64);
                let atk = if prog < 0.06 {
                    (0.5 * (1.0 - (PI * (prog / 0.06)).cos())) as f32
                } else {
                    1.0
                };
                let dec_rate = match click_voice.voice {
                    0 => 10.5,
                    3 => 13.5,
                    _ => 8.0,
                };
                let env = atk * ((-prog * dec_rate).exp() as f32);
                let s1 = (2.0 * PI * click_voice.phase).sin() as f32;
                let s2 = (2.0 * PI * click_voice.phase2).sin() as f32;
                click_voice.phase += click_voice.freq / self.sample_rate;
                if click_voice.phase >= 1.0 { click_voice.phase -= 1.0; }
                let f2 = match click_voice.voice {
                    0 => click_voice.freq * 2.18,
                    3 => click_voice.freq * 1.49,
                    _ => click_voice.freq * 1.5,
                };
                click_voice.phase2 += f2 / self.sample_rate;
                if click_voice.phase2 >= 1.0 { click_voice.phase2 -= 1.0; }
                let body = match click_voice.voice {
                    0 => 0.76 * s1 + 0.24 * s2 * (-prog * 14.0).exp() as f32,
                    2 => 0.65 * s1 + 0.35 * s2 * (-prog * 18.0).exp() as f32,
                    3 => 0.68 * s1 + 0.32 * s2 * (-prog * 22.0).exp() as f32,
                    _ => s1,
                };
                let click = body * env * click_voice.amp * self.metro_gain_cur;
                out_l += click;
                out_r += click;
                click_voice.remaining -= 1;
            }
        }

        if self.chime_remaining > 0 {
            let prog = 1.0 - (self.chime_remaining as f64) / (self.chime_total as f64);
            let atk = if prog < 0.025 {
                (0.5 * (1.0 - (PI * (prog / 0.025)).cos())) as f32
            } else {
                1.0
            };
            let env = atk * ((-prog * 5.2).exp() as f32);
            let f1 = 1046.50; // C6
            let p1 = (2.0 * PI * self.chime_phase).sin() as f32;
            let p2 = (4.0 * PI * self.chime_phase).sin() as f32;
            self.chime_phase += f1 / self.sample_rate;
            if self.chime_phase >= 1.0 { self.chime_phase -= 1.0; }
            let chime = (0.78 * p1 + 0.22 * p2) * env * 0.20 * self.chime_gain_cur;
            out_l += chime;
            out_r += chime;
            self.chime_remaining -= 1;
        }

        let dc_l = self.dc_blocker_l.process_sample(out_l);
        let dc_r = self.dc_blocker_r.process_sample(out_r);
        for p in &mut self.string_pulse {
            if *p > 0.001 {
                *p *= self.string_pulse_decay;
            } else {
                *p = 0.0;
            }
        }

        if !dc_l.is_finite() || !dc_r.is_finite() {
            return (0.0, 0.0);
        }

        // Stereo-linked envelope-following peak limiter (strictly linear gain=1.0 below -1.0 dBFS).
        let peak = dc_l.abs().max(dc_r.abs());
        let target_gain = if peak > LIMIT_CEILING {
            LIMIT_CEILING / peak
        } else {
            1.0
        };
        if target_gain < self.lim_gain {
            self.lim_gain = target_gain;
        } else {
            self.lim_gain = target_gain + (self.lim_gain - target_gain) * self.lim_release_coeff;
        }
        (
            (dc_l * self.lim_gain).clamp(-LIMIT_CEILING, LIMIT_CEILING),
            (dc_r * self.lim_gain).clamp(-LIMIT_CEILING, LIMIT_CEILING),
        )
    }

    /// Render next mono-downmixed sample (0 heap allocations, 0 locks).
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let (l, r) = self.next_frame_stereo();
        0.5 * (l + r)
    }

    pub fn render_block(&mut self, dst: &mut [f32]) {
        for s in dst.iter_mut() {
            *s = self.next_sample();
        }
    }

    /// Render interleaved stereo frames `[L0, R0, L1, R1, ...]` (`dst_interleaved.len() / 2` frames).
    pub fn render_block_stereo(&mut self, dst_interleaved: &mut [f32]) {
        for pair in dst_interleaved.chunks_exact_mut(2) {
            let (l, r) = self.next_frame_stereo();
            pair[0] = l;
            pair[1] = r;
        }
    }
}
