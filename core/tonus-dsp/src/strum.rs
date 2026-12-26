//! Sample-accurate 64-slot chord arpeggio & strum event scheduler (0 RT heap allocations).
//!
//! Driven directly by `frames_rendered` inside `TonusSynth` so chord rolls, up/down strokes,
//! bass-string skipping, humanization, and chord-change damping stay jitter-free across
//! every platform without UI-thread timers (`Task.sleep` / `setTimeout`).

use tonus_theory::pitch::{midi_to_freq_hz, Temperament};

pub const STRUM_QUEUE_CAP: usize = 64;
pub const MAX_CHORD_NOTES: usize = 12;
pub const DAMP_PRE_DELAY_MS: f64 = 4.0;

pub const STROKE_PLUCK: u8 = 0;
pub const STROKE_DOWN: u8 = 1;
pub const STROKE_UP: u8 = 2;
pub const STROKE_TREBLE_UP: u8 = 3;
pub const STROKE_BASS_DOWN: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrumDirection {
    Down = 0,
    Up = 1,
    ArpUp = 2,
    ArpDown = 3,
    Pinch = 4,
}

impl StrumDirection {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Up,
            2 => Self::ArpUp,
            3 => Self::ArpDown,
            4 => Self::Pinch,
            _ => Self::Down,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrumEventKind {
    Empty = 0,
    Pluck = 1,
    Chuck = 2,
    StopString = 3,
    StopAll = 4,
}

#[derive(Clone, Copy, Debug)]
pub struct StrumEvent {
    pub trigger_frame: u64,
    pub kind: StrumEventKind,
    pub freq_hz: f64,
    pub midi_hint: i32,
    pub string_index: i8, // -1 for chuck/all or legacy untagged pluck
    pub velocity: f32,
    pub material: u8,
    pub fade_ms: f32,
    pub stroke_kind: u8, // STROKE_PLUCK=0, DOWN=1, UP=2, TREBLE_UP=3, BASS_DOWN=4
}

impl StrumEvent {
    pub const fn empty() -> Self {
        Self {
            trigger_frame: 0,
            kind: StrumEventKind::Empty,
            freq_hz: 0.0,
            midi_hint: -1,
            string_index: -1,
            velocity: 0.0,
            material: 0,
            fade_ms: 0.0,
            stroke_kind: STROKE_PLUCK,
        }
    }
}

/// Shared zero-allocation strum scheduler used by both `StrumQueue::schedule_chord` and
/// `PatternSequencer::schedule_step` so stagger, bass-skip, humanization, contour, and
/// `stroke_kind` modeling never diverge across codepaths.
#[allow(clippy::too_many_arguments)]
pub fn schedule_strum_events<R, F>(
    now_frame: u64,
    sample_rate: f64,
    notes: &[(i32, i8)],
    is_up: bool,
    all_strings_mode: bool,
    is_treble_only: bool,
    is_bass_only: bool,
    base_vel: f32,
    spread_ms_override: f32,
    step_dur_ms_opt: Option<f64>,
    material: u8,
    start_delay_frames: u64,
    a4_milli_hz: u32,
    temperament: u8,
    mut next_signed_unit: R,
    mut emit: F,
) -> u8
where
    R: FnMut() -> f64,
    F: FnMut(StrumEvent),
{
    let n = notes.len();
    if n == 0 {
        return 0;
    }

    // Skip lowest bass strings ONLY when strumming AllStrings upward on 5+ string chords.
    // Never double-skip when `target_mode == TrebleOnly` and never skip on 4-string Ukulele.
    let start_idx = if is_up && all_strings_mode {
        if base_vel < 0.65 && n >= 5 {
            2
        } else if base_vel < 0.85 && n >= 5 {
            1
        } else {
            0
        }
    } else {
        0
    };
    let playable = &notes[start_idx..n];
    let count = playable.len();
    if count == 0 {
        return 0;
    }

    let stroke_kind = if is_up && is_treble_only {
        STROKE_TREBLE_UP
    } else if is_up {
        STROKE_UP
    } else if is_bass_only {
        STROKE_BASS_DOWN
    } else {
        STROKE_DOWN
    };

    let nominal_per_str_ms = if spread_ms_override.is_finite() && spread_ms_override > 0.0 {
        (spread_ms_override as f64).clamp(1.0, 250.0)
    } else {
        match stroke_kind {
            STROKE_DOWN => 22.0,
            STROKE_BASS_DOWN => 20.0,
            STROKE_UP | STROKE_TREBLE_UP => 20.0,
            _ => 20.0,
        }
    };
    let mut total_sweep_ms = if count > 1 {
        nominal_per_str_ms * (count - 1) as f64
    } else {
        0.0
    };
    if let Some(step_ms) = step_dur_ms_opt {
        if step_ms.is_finite() && step_ms > 0.0 && total_sweep_ms > 0.0 {
            let max_sweep = 0.55 * step_ms;
            if total_sweep_ms > max_sweep {
                total_sweep_ms = max_sweep;
            }
        }
    }
    let eff_per_str_ms = if count > 1 {
        total_sweep_ms / (count - 1) as f64
    } else {
        0.0
    };
    let temp = Temperament::from_u8(temperament);
    let mut mask = 0u8;

    for i in 0..count {
        let (midi, string_index) = if is_up {
            playable[count - 1 - i]
        } else {
            playable[i]
        };
        let t_norm = if count > 1 {
            i as f64 / (count - 1) as f64
        } else {
            0.0
        };
        let raw_offset_ms = total_sweep_ms * t_norm.powf(1.16);
        let jitter_ms = if i == 0 {
            0.0
        } else {
            let jitter_amp = (0.20 * eff_per_str_ms).min(1.8);
            next_signed_unit() * jitter_amp
        };
        let off_ms = (raw_offset_ms + jitter_ms).max(0.0);
        let off_frames = ((off_ms * 0.001) * sample_rate).round() as u64;

        let contour: f32 = match stroke_kind {
            STROKE_DOWN => (1.05 - 0.19 * t_norm as f32).clamp(0.55, 1.05),
            STROKE_BASS_DOWN => (1.06 - 0.16 * t_norm as f32).clamp(0.60, 1.06),
            STROKE_UP | STROKE_TREBLE_UP => (1.06 - 0.34 * t_norm as f32).clamp(0.55, 1.06),
            _ => 1.0,
        };
        let note_vel = (base_vel * contour).clamp(0.18, 0.98);
        let freq_hz = midi_to_freq_hz(midi, a4_milli_hz, temp);
        if (0..8).contains(&string_index) {
            mask |= 1u8 << (string_index as u8);
        }
        emit(StrumEvent {
            trigger_frame: now_frame.saturating_add(start_delay_frames + off_frames),
            kind: StrumEventKind::Pluck,
            freq_hz,
            midi_hint: midi,
            string_index,
            velocity: note_vel,
            material,
            fade_ms: 0.0,
            stroke_kind,
        });
    }
    mask
}

/// Fixed-capacity deterministic event scheduler. Zero heap allocation after init.
pub struct StrumQueue {
    events: [StrumEvent; STRUM_QUEUE_CAP],
    count: usize,
    rng_state: u64,
}

impl Default for StrumQueue {
    fn default() -> Self {
        Self::new(0x5354_5255_4D5F_0001)
    }
}

impl StrumQueue {
    pub const fn new(seed: u64) -> Self {
        Self {
            events: [StrumEvent::empty(); STRUM_QUEUE_CAP],
            count: 0,
            rng_state: if seed == 0 { 0x5354_5255_4D5F_0001 } else { seed },
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[inline]
    pub fn pending_count(&self) -> usize {
        self.count
    }

    #[inline]
    pub(crate) fn next_signed_unit_state(rng_state: &mut u64) -> f64 {
        let mut x = *rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *rng_state = x;
        (x as f64 / u64::MAX as f64) * 2.0 - 1.0
    }

    #[inline]
    fn next_signed_unit(&mut self) -> f64 {
        Self::next_signed_unit_state(&mut self.rng_state)
    }

    #[inline]
    pub fn clear(&mut self) {
        self.count = 0;
    }

    /// Insert an event. If full, replaces the event furthest in the future so immediate notes win.
    pub fn push(&mut self, ev: StrumEvent) {
        if self.count < STRUM_QUEUE_CAP {
            self.events[self.count] = ev;
            self.count += 1;
            return;
        }
        let mut farthest_idx = 0usize;
        let mut farthest_frame = self.events[0].trigger_frame;
        for i in 1..STRUM_QUEUE_CAP {
            if self.events[i].trigger_frame > farthest_frame {
                farthest_frame = self.events[i].trigger_frame;
                farthest_idx = i;
            }
        }
        if ev.trigger_frame <= farthest_frame {
            self.events[farthest_idx] = ev;
        }
    }

    /// Pop up to `out.len()` events whose `trigger_frame <= current_frame`.
    /// O(1) fast path when queue is empty.
    #[inline]
    pub fn pop_due(&mut self, current_frame: u64, out: &mut [StrumEvent]) -> usize {
        if self.count == 0 || out.is_empty() {
            return 0;
        }
        let mut emitted = 0usize;
        let mut i = 0usize;
        while i < self.count && emitted < out.len() {
            if self.events[i].trigger_frame <= current_frame {
                out[emitted] = self.events[i];
                emitted += 1;
                self.count -= 1;
                self.events[i] = self.events[self.count];
                // Re-inspect swapped-in element at index `i`.
            } else {
                i += 1;
            }
        }
        emitted
    }

    /// Schedule a chord strum or arpeggio relative to `now_frame` honoring exact `a4_milli_hz`
    /// and `temperament`. Models:
    /// - Physical string-order sweeps (`low-idx -> high-idx` downstroke, reversed upstroke) so
    ///   re-entrant Ukulele High-G (`[G4, C4, E4, C5]`) plays in true physical string order
    /// - Upstroke bass-string skipping on 5+ string chords at light velocity (keeps all 4 uke strings)
    /// - Nonlinear `15–45 ms` inter-string stagger with `±1–3 ms` deterministic humanization
    /// - Natural velocity contour across strings (`Vel01` soft/finger vs `Vel03` bright/pick)
    /// - Optional `15–35 ms` chord-change damping before the new chord speaks
    #[allow(clippy::too_many_arguments)]
    pub fn schedule_chord(
        &mut self,
        now_frame: u64,
        sample_rate: f64,
        midis: &[i32],
        direction: u8,
        velocity: f32,
        spread_ms: f32,
        material: u8,
        damp_prev: bool,
        has_ringing_voices: bool,
        a4_milli_hz: u32,
        temperament: u8,
    ) {
        let dir = StrumDirection::from_u8(direction);
        let base_vel = if velocity.is_finite() { velocity.clamp(0.15, 1.0) } else { 0.82 };
        let temp = Temperament::from_u8(temperament);

        // Cancel previously queued chord notes if damping old chord so overlapping strums stay clean.
        if damp_prev {
            self.clear();
            if has_ringing_voices {
                self.push(StrumEvent {
                    trigger_frame: now_frame,
                    kind: StrumEventKind::StopAll,
                    freq_hz: 0.0,
                    midi_hint: -1,
                    string_index: -1,
                    velocity: 0.0,
                    material,
                    fade_ms: 22.0, // within 15–35 ms realistic palm/finger chord-change damping
                    stroke_kind: STROKE_PLUCK,
                });
            }
        }

        // Collect valid playable pitches (skip muted < 0) in physical string order.
        // Preserving input order is essential for re-entrant tunings such as Ukulele High-G
        // (`[G4=67, C4=60, E4=64, C5=72]`), where pitch-sorting puts string 4 behind string 2.
        let mut notes = [(0i32, -1i8); MAX_CHORD_NOTES];
        let mut n = 0usize;
        for &m in midis.iter().take(MAX_CHORD_NOTES) {
            if (12..=115).contains(&m) {
                notes[n] = (m, -1);
                n += 1;
            }
        }
        if n == 0 {
            return;
        }

        let start_delay_frames = if damp_prev && has_ringing_voices {
            (sample_rate * (DAMP_PRE_DELAY_MS * 0.001)).round() as u64
        } else {
            0
        };

        if matches!(dir, StrumDirection::Down | StrumDirection::Up) {
            let mut rng_state = self.rng_state;
            let mut next_unit = || Self::next_signed_unit_state(&mut rng_state);
            let mut pending = [StrumEvent::empty(); MAX_CHORD_NOTES];
            let mut pn = 0usize;
            let _ = schedule_strum_events(
                now_frame,
                sample_rate,
                &notes[..n],
                dir == StrumDirection::Up,
                true,
                false,
                false,
                base_vel,
                spread_ms,
                None,
                material,
                start_delay_frames,
                a4_milli_hz,
                temperament,
                &mut next_unit,
                |ev| {
                    if pn < MAX_CHORD_NOTES {
                        pending[pn] = ev;
                        pn += 1;
                    }
                },
            );
            self.rng_state = rng_state;
            for ev in pending.iter().take(pn) {
                self.push(*ev);
            }
            return;
        }

        // Arpeggio & Pinch paths
        let per_string_ms = if spread_ms.is_finite() && spread_ms > 0.0 {
            (spread_ms as f64).clamp(1.0, 250.0)
        } else {
            match dir {
                StrumDirection::ArpUp | StrumDirection::ArpDown => 120.0,
                _ => 2.5,
            }
        };
        let total_sweep_ms = if n > 1 { per_string_ms * (n - 1) as f64 } else { 0.0 };
        let start_delay_ms = if damp_prev && has_ringing_voices { DAMP_PRE_DELAY_MS } else { 0.0 };

        for i in 0..n {
            let (midi, _) = match dir {
                StrumDirection::ArpDown => notes[n - 1 - i],
                _ => notes[i],
            };
            let t_norm = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
            let raw_offset_ms = match dir {
                StrumDirection::ArpUp | StrumDirection::ArpDown => total_sweep_ms * t_norm,
                _ => if i == 0 { 0.0 } else { (i as f64) * per_string_ms },
            };
            let jitter_ms = if i == 0 { 0.0 } else { self.next_signed_unit() * 1.4 };
            let offset_ms = (start_delay_ms + raw_offset_ms + jitter_ms).max(0.0);
            let offset_frames = ((offset_ms * 0.001) * sample_rate).round() as u64;
            let contour: f32 = match dir {
                StrumDirection::ArpUp | StrumDirection::ArpDown => (0.86 + 0.12 * t_norm as f32).clamp(0.65, 1.0),
                _ => if i == 0 { 1.0 } else { 0.88 },
            };
            let note_vel = (base_vel * contour).clamp(0.12, 1.0);
            let freq_hz = midi_to_freq_hz(midi, a4_milli_hz, temp);
            self.push(StrumEvent {
                trigger_frame: now_frame.saturating_add(offset_frames),
                kind: StrumEventKind::Pluck,
                freq_hz,
                midi_hint: midi,
                string_index: -1,
                velocity: note_vel,
                material,
                fade_ms: 0.0,
                stroke_kind: STROKE_PLUCK,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_sorted_plucks(q: &mut StrumQueue) -> Vec<i32> {
        let mut out = [StrumEvent::empty(); STRUM_QUEUE_CAP];
        let n = q.pop_due(u64::MAX, &mut out);
        let mut evs: Vec<StrumEvent> = out[..n]
            .iter()
            .copied()
            .filter(|e| e.kind == StrumEventKind::Pluck)
            .collect();
        evs.sort_by_key(|e| e.trigger_frame);
        evs.into_iter().map(|e| e.midi_hint).collect()
    }

    #[test]
    fn reentrant_high_g_ukulele_strums_in_physical_string_order() {
        let high_g_c_major = [67, 60, 64, 72]; // G4, C4, E4, C5
        let mut q = StrumQueue::default();
        q.schedule_chord(0, 48_000.0, &high_g_c_major, 0, 0.66, 20.0, 1, false, false, 440_000, 0);
        assert_eq!(collect_sorted_plucks(&mut q), vec![67, 60, 64, 72]);

        // Light upstroke on 4-string chord must keep all 4 strings in reverse physical order.
        q.schedule_chord(0, 48_000.0, &high_g_c_major, 1, 0.60, 20.0, 1, false, false, 440_000, 0);
        assert_eq!(collect_sorted_plucks(&mut q), vec![72, 64, 60, 67]);
    }

    #[test]
    fn six_string_light_upstroke_still_skips_lowest_bass_strings() {
        let guitar_e = [40, 47, 52, 56, 59, 64];
        let mut q = StrumQueue::default();
        q.schedule_chord(0, 48_000.0, &guitar_e, 1, 0.60, 20.0, 0, false, false, 440_000, 0);
        assert_eq!(collect_sorted_plucks(&mut q), vec![64, 59, 56, 52]);
    }
}
