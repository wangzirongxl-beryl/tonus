//! Curated Left-Hand Chord Library SSOT for Guitar (6-str EADGBE) and
//! Ukulele (4-str High-G re-entrant & Low-G linear).
//!
//! Covers all 12 roots × 13 chord qualities (`0..=12`) × multiple playable voicings
//! (`Open`, `Barre`, `Easy`, `Slash`, `High`), plus signature slash chords transposed
//! across all 12 roots. Every `LibraryVoicing` carries exact frets, non-colliding
//! left-hand fingers (`1..=4`), barre spans, interval labels, and dynamic bass-string
//! pointers computed deterministically by `finalize_voicing`.

use crate::chords::{barre_string_ok, chord_intervals, try_assign_ergonomic_fingers, voicing_stretch_ok};
use crate::tunings::find_preset;

pub const MAX_LIB_STRINGS: usize = 8;
pub const NUM_QUALITIES: u8 = 13;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChordInstrument {
    GuitarStandard = 0,
    UkuleleHighG = 1,
    UkuleleLowG = 2,
}

impl ChordInstrument {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::UkuleleHighG,
            2 => Self::UkuleleLowG,
            _ => Self::GuitarStandard,
        }
    }

    pub fn from_preset_id(id: &str) -> Self {
        match id {
            "ukulele-standard" => Self::UkuleleHighG,
            "ukulele-low-g" => Self::UkuleleLowG,
            _ => Self::GuitarStandard,
        }
    }

    pub fn preset_id(self) -> &'static str {
        match self {
            Self::GuitarStandard => "guitar-standard",
            Self::UkuleleHighG => "ukulele-standard",
            Self::UkuleleLowG => "ukulele-low-g",
        }
    }

    pub fn open_midis(self) -> &'static [i32] {
        if let Some(p) = find_preset(self.preset_id()) {
            return p.open_midis;
        }
        match self {
            Self::GuitarStandard => &[40, 45, 50, 55, 59, 64],
            Self::UkuleleHighG => &[67, 60, 64, 69],
            Self::UkuleleLowG => &[55, 60, 64, 69],
        }
    }

    #[inline]
    pub fn num_strings(self) -> u8 {
        match self {
            Self::GuitarStandard => 6,
            Self::UkuleleHighG | Self::UkuleleLowG => 4,
        }
    }

    #[inline]
    pub fn is_reentrant(self) -> bool {
        matches!(self, Self::UkuleleHighG)
    }

    #[inline]
    pub fn default_material(self) -> u8 {
        match self {
            Self::GuitarStandard => 0, // steel
            Self::UkuleleHighG | Self::UkuleleLowG => 1, // nylon
        }
    }

    #[inline]
    pub fn max_diagram_fret(self) -> i8 {
        match self {
            Self::GuitarStandard => 15,
            Self::UkuleleHighG | Self::UkuleleLowG => 12,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoicingStyle {
    Open = 0,
    Barre = 1,
    Easy = 2,
    Slash = 3,
    High = 4,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CagedShape {
    None = 0,
    C = 1,
    A = 2,
    G = 3,
    E = 4,
    D = 5,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntervalCode {
    Muted = 0,
    R = 1,
    Min2 = 2,
    Maj2 = 3,
    Min3 = 4,
    Maj3 = 5,
    P4 = 6,
    Dim5 = 7,
    P5 = 8,
    Aug5 = 9,
    Maj6 = 10,
    Min7 = 11,
    Maj7 = 12,
    Maj9 = 13,
}

impl IntervalCode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Muted => "",
            Self::R => "R",
            Self::Min2 => "b2",
            Self::Maj2 => "2",
            Self::Min3 => "b3",
            Self::Maj3 => "3",
            Self::P4 => "4",
            Self::Dim5 => "b5",
            Self::P5 => "5",
            Self::Aug5 => "#5",
            Self::Maj6 => "6",
            Self::Min7 => "b7",
            Self::Maj7 => "7",
            Self::Maj9 => "9",
        }
    }

    pub fn from_semitone(semi: i32, quality: u8) -> Self {
        match semi.rem_euclid(12) {
            0 => Self::R,
            1 => Self::Min2,
            2 => {
                if quality == 6 {
                    Self::Maj9
                } else {
                    Self::Maj2
                }
            }
            3 => Self::Min3,
            4 => Self::Maj3,
            5 => Self::P4,
            6 => Self::Dim5,
            7 => Self::P5,
            8 => Self::Aug5,
            9 => Self::Maj6,
            10 => Self::Min7,
            _ => Self::Maj7,
        }
    }
}

pub fn quality_short_symbol(quality: u8) -> &'static str {
    match quality {
        0 => "",
        1 => "m",
        2 => "7",
        3 => "maj7",
        4 => "m7",
        5 => "sus4",
        6 => "add9",
        7 => "sus2",
        8 => "dim",
        9 => "aug",
        10 => "5",
        11 => "6",
        12 => "m6",
        _ => "",
    }
}

pub fn quality_name(quality: u8) -> &'static str {
    match quality {
        0 => "Major",
        1 => "Minor",
        2 => "Dominant 7",
        3 => "Major 7",
        4 => "Minor 7",
        5 => "Sus4",
        6 => "Add9",
        7 => "Sus2",
        8 => "Diminished",
        9 => "Augmented",
        10 => "Power",
        11 => "Major 6",
        12 => "Minor 6",
        _ => "Major",
    }
}

/// Required pitch-class offsets for a given instrument & chord quality.
pub fn required_intervals_for(instrument: ChordInstrument, quality: u8) -> &'static [i32] {
    match (instrument, quality) {
        (ChordInstrument::GuitarStandard, 0) => &[0, 4, 7],
        (ChordInstrument::GuitarStandard, 1) => &[0, 3, 7],
        _ => chord_intervals(quality).1,
    }
}

/// Allowed pitch-class offsets for a chord quality (plus optional slash bass).
pub fn allowed_intervals_for(quality: u8) -> &'static [i32] {
    chord_intervals(quality).0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibraryVoicing {
    pub instrument: ChordInstrument,
    pub root_pc: u8,
    pub quality: u8,
    pub bass_pc: i8, // -1 = root position, 0..=11 = slash bass
    pub style: VoicingStyle,
    pub caged: CagedShape,
    pub frets: [i8; MAX_LIB_STRINGS],
    pub fingers: [u8; MAX_LIB_STRINGS],
    pub num_strings: u8,
    pub base_fret: u8,
    pub barre_fret: u8,
    pub barre_from_string: u8,
    pub barre_to_string: u8,
    pub root_string_mask: u8,
    pub lowest_bass_string: u8,
    pub primary_bass_string: u8,
    pub alt_bass_string: u8,
    pub intervals: [IntervalCode; MAX_LIB_STRINGS],
    pub reentrant_bass_exact: bool,
    pub difficulty: u8, // 1=easy, 2=intermediate, 3=barre/advanced
}

/// Deterministically derive intervals, masks, base_fret, bass-string pointers, and
/// re-entrant exactness directly from `(instrument, frets, root_pc, quality, bass_pc)`.
#[allow(clippy::too_many_arguments)]
pub fn finalize_voicing(
    instrument: ChordInstrument,
    root_pc: u8,
    quality: u8,
    bass_pc: i8,
    style: VoicingStyle,
    caged: CagedShape,
    raw_frets: [i8; MAX_LIB_STRINGS],
    raw_fingers: [u8; MAX_LIB_STRINGS],
    barre_fret: u8,
    barre_from: u8,
    barre_to: u8,
    difficulty: u8,
) -> LibraryVoicing {
    let open_midis = instrument.open_midis();
    let n = open_midis.len().min(MAX_LIB_STRINGS);
    let root = (root_pc % 12) as i32;
    let target_bass = if bass_pc >= 0 { (bass_pc % 12) as i32 } else { root };
    let fifth_pc = (root + 7).rem_euclid(12);

    let mut frets = [-1i8; MAX_LIB_STRINGS];
    let mut fingers = [0u8; MAX_LIB_STRINGS];
    let mut intervals = [IntervalCode::Muted; MAX_LIB_STRINGS];
    let mut root_string_mask = 0u8;
    let mut min_fretted = i8::MAX;
    let mut max_fretted = 0i8;
    let mut has_fretted = false;

    let mut lowest_midi = i32::MAX;
    let mut lowest_bass_string = 0u8;
    let mut primary_midi = i32::MAX;
    let mut primary_bass_string: Option<u8> = None;

    let mut sounding: [(i32, usize, i32); MAX_LIB_STRINGS] = [(0, 0, 0); MAX_LIB_STRINGS];
    let mut sounding_len = 0usize;

    for s in 0..n {
        let f = raw_frets[s];
        frets[s] = f;
        if f < 0 {
            fingers[s] = 0;
            intervals[s] = IntervalCode::Muted;
            continue;
        }
        fingers[s] = raw_fingers[s];
        if f > 0 {
            has_fretted = true;
            min_fretted = min_fretted.min(f);
            max_fretted = max_fretted.max(f);
        }
        let midi = open_midis[s] + f as i32;
        let pc = midi.rem_euclid(12);
        if pc == root {
            root_string_mask |= 1u8 << s;
        }
        intervals[s] = IntervalCode::from_semitone(pc - root, quality);
        if midi < lowest_midi {
            lowest_midi = midi;
            lowest_bass_string = s as u8;
        }
        if pc == target_bass && midi < primary_midi {
            primary_midi = midi;
            primary_bass_string = Some(s as u8);
        }
        sounding[sounding_len] = (midi, s, pc);
        sounding_len += 1;
    }

    let primary = primary_bass_string.unwrap_or(lowest_bass_string);

    // Sort sounding strings ascending by MIDI pitch so lower-half works even on re-entrant High-G.
    for i in 1..sounding_len {
        let key = sounding[i];
        let mut j = i;
        while j > 0 && sounding[j - 1].0 > key.0 {
            sounding[j] = sounding[j - 1];
            j -= 1;
        }
        sounding[j] = key;
    }

    let lower_cap = if n >= 6 { 3 } else { 2 }.min(sounding_len);
    let mut alt_bass_string: Option<u8> = None;
    // Prefer chordal 5th among lower sounding strings for authentic Travis / Waltz / Folk bass.
    for &(_, s, pc) in sounding.iter().take(lower_cap) {
        if s as u8 != primary && pc == fifth_pc {
            alt_bass_string = Some(s as u8);
            break;
        }
    }
    if alt_bass_string.is_none() {
        for &(_, s, _) in sounding.iter().take(lower_cap) {
            if s as u8 != primary {
                alt_bass_string = Some(s as u8);
                break;
            }
        }
    }
    if alt_bass_string.is_none() {
        for &(_, s, _) in sounding.iter().take(sounding_len) {
            if s as u8 != primary {
                alt_bass_string = Some(s as u8);
                break;
            }
        }
    }
    let alt = alt_bass_string.unwrap_or(primary);

    let base_fret = if !has_fretted || style == VoicingStyle::Open || max_fretted <= 4 {
        1u8
    } else {
        min_fretted.max(1) as u8
    };

    let reentrant_bass_exact = if bass_pc >= 0 {
        lowest_midi != i32::MAX && lowest_midi.rem_euclid(12) == (bass_pc as i32).rem_euclid(12)
    } else if instrument.is_reentrant() {
        lowest_midi != i32::MAX && lowest_midi.rem_euclid(12) == root
    } else {
        true
    };

    LibraryVoicing {
        instrument,
        root_pc: root_pc % 12,
        quality,
        bass_pc: if bass_pc >= 0 { bass_pc % 12 } else { -1 },
        style,
        caged,
        frets,
        fingers,
        num_strings: n as u8,
        base_fret,
        barre_fret,
        barre_from_string: barre_from,
        barre_to_string: barre_to,
        root_string_mask,
        lowest_bass_string,
        primary_bass_string: primary,
        alt_bass_string: alt,
        intervals,
        reentrant_bass_exact,
        difficulty,
    }
}

/// Detect contiguous barre on `min_fretted` only when `open_strings == 0` or explicitly requested.
fn detect_barre_strict(frets: &[i8; MAX_LIB_STRINGS], n: usize, force_barre_fret: i8) -> (u8, u8, u8) {
    if force_barre_fret <= 0 {
        return (0, 0, 0);
    }
    let mut first: Option<usize> = None;
    let mut last = 0usize;
    let mut hits = 0usize;
    for (i, &f) in frets.iter().take(n).enumerate() {
        if f == force_barre_fret {
            if first.is_none() {
                first = Some(i);
            }
            last = i;
            hits += 1;
        }
    }
    if let Some(f0) = first {
        if hits >= 2 && f0 < last {
            let ok = (f0..=last).all(|idx| {
                let sf = frets[idx];
                barre_string_ok(true, sf < 0, sf.max(0) as u64, force_barre_fret as u64)
            });
            if ok {
                return (force_barre_fret as u8, f0 as u8, last as u8);
            }
        }
    }
    (0, 0, 0)
}

#[derive(Clone, Copy)]
struct CuratedSpec {
    root: u8,
    quality: u8,
    bass: i8,
    style: VoicingStyle,
    caged: CagedShape,
    frets: [i8; MAX_LIB_STRINGS],
    fingers: [u8; MAX_LIB_STRINGS],
    barre_fret: u8,
    barre_from: u8,
    barre_to: u8,
    diff: u8,
}

#[derive(Clone, Copy)]
struct MovableSpec {
    base_root: u8,
    quality: u8,
    style: VoicingStyle,
    caged: CagedShape,
    frets: [i8; MAX_LIB_STRINGS], // relative to base_root position (can use 0 for barre base)
    barre_on_zero: bool,
    diff: u8,
}

const fn pad6(f: [i8; 6]) -> [i8; MAX_LIB_STRINGS] {
    [f[0], f[1], f[2], f[3], f[4], f[5], -1, -1]
}
const fn fg6(f: [u8; 6]) -> [u8; MAX_LIB_STRINGS] {
    [f[0], f[1], f[2], f[3], f[4], f[5], 0, 0]
}
const fn pad4(f: [i8; 4]) -> [i8; MAX_LIB_STRINGS] {
    [f[0], f[1], f[2], f[3], -1, -1, -1, -1]
}
const fn fg4(f: [u8; 4]) -> [u8; MAX_LIB_STRINGS] {
    [f[0], f[1], f[2], f[3], 0, 0, 0, 0]
}

fn is_valid_voicing_for(v: &LibraryVoicing, allow_bass_outside_triad: bool) -> bool {
    let open = v.instrument.open_midis();
    let n = v.num_strings as usize;
    let root = v.root_pc as i32;
    let mut allowed_mask = 0u16;
    for &iv in allowed_intervals_for(v.quality) {
        allowed_mask |= 1u16 << (root + iv).rem_euclid(12);
    }
    if allow_bass_outside_triad && v.bass_pc >= 0 {
        allowed_mask |= 1u16 << (v.bass_pc as i32).rem_euclid(12);
    }
    let mut req_mask = 0u16;
    for &iv in required_intervals_for(v.instrument, v.quality) {
        req_mask |= 1u16 << (root + iv).rem_euclid(12);
    }

    let mut sounding_mask = 0u16;
    let mut min_f = i8::MAX;
    let mut max_f = 0i8;
    let mut has_f = false;
    let mut seen_s = false;
    let mut ended_s = false;
    let mut finger_fret = [0i8; 5]; // 1..=4
    let mut fret_used_mask = [0u16; 16]; // non-barre fingers used on each fret

    for s in 0..n {
        let f = v.frets[s];
        let fg = v.fingers[s];
        if f < 0 {
            if fg != 0 {
                return false;
            }
            if seen_s {
                ended_s = true;
            }
            continue;
        }
        if ended_s && v.style != VoicingStyle::Slash && v.style != VoicingStyle::High {
            return false;
        }
        seen_s = true;
        if f > v.instrument.max_diagram_fret() {
            return false;
        }
        let pc = (open[s] + f as i32).rem_euclid(12);
        if (allowed_mask & (1u16 << pc)) == 0 {
            return false;
        }
        sounding_mask |= 1u16 << pc;

        if f == 0 {
            if fg != 0 {
                return false;
            }
        } else {
            if !(1..=4).contains(&fg) {
                return false;
            }
            has_f = true;
            min_f = min_f.min(f);
            max_f = max_f.max(f);
            let is_barre_str = v.barre_fret > 0
                && f == v.barre_fret as i8
                && s >= v.barre_from_string as usize
                && s <= v.barre_to_string as usize;
            if is_barre_str {
                if fg != 1 {
                    return false;
                }
            } else {
                // Non-barre fingers cannot share two different frets or collide on the same fret
                if finger_fret[fg as usize] != 0 && finger_fret[fg as usize] != f {
                    return false;
                }
                finger_fret[fg as usize] = f;
                let bit = 1u16 << fg;
                if (fret_used_mask[f as usize] & bit) != 0 {
                    return false;
                }
                fret_used_mask[f as usize] |= bit;
            }
        }
    }

    if (sounding_mask & req_mask) != req_mask {
        return false;
    }
    if has_f {
        let max_stretch = if v.style == VoicingStyle::Easy { 3 } else { 4 };
        if !voicing_stretch_ok(min_f as u64, max_f as u64, max_stretch, true) {
            return false;
        }
    }
    if v.style == VoicingStyle::Open && (v.base_fret != 1 || max_f > 4) {
        return false;
    }
    if v.barre_fret > 0 {
        if v.barre_from_string >= v.barre_to_string {
            return false;
        }
        for s in (v.barre_from_string as usize)..=(v.barre_to_string as usize) {
            let sf = v.frets[s];
            if !barre_string_ok(true, sf < 0, sf.max(0) as u64, v.barre_fret as u64) {
                return false;
            }
            if sf == v.barre_fret as i8 && v.fingers[s] != 1 {
                return false;
            }
        }
    }
    if v.bass_pc >= 0 && !v.instrument.is_reentrant() {
        let low_pc = (open[v.lowest_bass_string as usize]
            + v.frets[v.lowest_bass_string as usize] as i32)
            .rem_euclid(12);
        if low_pc != (v.bass_pc as i32).rem_euclid(12) {
            return false;
        }
    }
    if v.bass_pc >= 0 && v.instrument.is_reentrant() && (sounding_mask & (1u16 << v.bass_pc)) == 0 {
        return false;
    }
    if v.frets[v.primary_bass_string as usize] < 0 || v.frets[v.alt_bass_string as usize] < 0 {
        return false;
    }
    true
}

fn push_unique(out: &mut Vec<LibraryVoicing>, v: LibraryVoicing) {
    let n = v.num_strings as usize;
    let dup = out.iter().any(|existing| {
        existing.instrument == v.instrument
            && existing.root_pc == v.root_pc
            && existing.quality == v.quality
            && existing.bass_pc == v.bass_pc
            && existing.frets[..n] == v.frets[..n]
    });
    if !dup {
        out.push(v);
    }
}

fn expand_movable(
    inst: ChordInstrument,
    spec: &MovableSpec,
    root_pc: u8,
    allow_min_shift: i8,
    out: &mut Vec<LibraryVoicing>,
) {
    let n = inst.num_strings() as usize;
    let max_fret = inst.max_diagram_fret();
    let base_shift = (root_pc as i8 - spec.base_root as i8).rem_euclid(12);
    let mut shifts = [base_shift, base_shift + 12];
    if base_shift < allow_min_shift {
        shifts[0] = base_shift + 12;
        shifts[1] = 127;
    }
    for shift in shifts {
        if shift > max_fret || shift < allow_min_shift {
            continue;
        }
        let mut frets = [-1i8; MAX_LIB_STRINGS];
        let mut ok = true;
        let mut min_f = i8::MAX;
        let mut max_f = 0i8;
        for s in 0..n {
            let rf = spec.frets[s];
            if rf < 0 {
                frets[s] = -1;
            } else {
                let af = rf + shift;
                if af < 0 || af > max_fret {
                    ok = false;
                    break;
                }
                frets[s] = af;
                if af > 0 {
                    min_f = min_f.min(af);
                    max_f = max_f.max(af);
                }
            }
        }
        if !ok {
            continue;
        }
        let (bf, bfrom, bto) = if spec.barre_on_zero && shift > 0 {
            detect_barre_strict(&frets, n, shift)
        } else {
            (0, 0, 0)
        };
        let Some(fingers) = try_assign_ergonomic_fingers(&frets, n, 0, bf, bfrom, bto) else {
            continue;
        };
        let style = if shift == 0 && max_f <= 4 && spec.style == VoicingStyle::Barre {
            VoicingStyle::Open
        } else if min_f >= 5 && (spec.style == VoicingStyle::Barre || spec.style == VoicingStyle::Easy) {
            VoicingStyle::High
        } else {
            spec.style
        };
        let v = finalize_voicing(
            inst,
            root_pc,
            spec.quality,
            -1,
            style,
            spec.caged,
            frets,
            fingers,
            bf,
            bfrom,
            bto,
            if shift == 0 { 1 } else { spec.diff },
        );
        if is_valid_voicing_for(&v, false) {
            push_unique(out, v);
        }
    }
}

fn guitar_curated() -> &'static [CuratedSpec] {
    const TABLE: &[CuratedSpec] = &[
        // Major (0)
        CuratedSpec { root: 0, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,2,0,1,0]), fingers: fg6([0,3,2,0,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,2,0,0,0,3]), fingers: fg6([2,1,0,0,0,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,2,0,0,3,3]), fingers: fg6([2,1,0,0,3,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,2]), fingers: fg6([0,0,0,1,3,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 9, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,2,0]), fingers: fg6([0,0,1,2,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,2,1,0,0]), fingers: fg6([0,2,3,1,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 5, quality: 0, bass: -1, style: VoicingStyle::Easy, caged: CagedShape::E, frets: pad6([-1,-1,3,2,1,1]), fingers: fg6([0,0,3,2,1,1]), barre_fret: 1, barre_from: 4, barre_to: 5, diff: 2 },
        CuratedSpec { root: 5, quality: 0, bass: -1, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([1,3,3,2,1,1]), fingers: fg6([1,3,4,2,1,1]), barre_fret: 1, barre_from: 0, barre_to: 5, diff: 3 },
        // Minor (1)
        CuratedSpec { root: 0, quality: 1, bass: -1, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad6([-1,3,1,0,1,-1]), fingers: fg6([0,3,1,0,2,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 0, quality: 1, bass: -1, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,3,5,5,4,3]), fingers: fg6([0,1,3,4,2,1]), barre_fret: 3, barre_from: 1, barre_to: 5, diff: 3 },
        CuratedSpec { root: 9, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,1,0]), fingers: fg6([0,0,2,3,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,2,0,0,0]), fingers: fg6([0,2,3,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,1]), fingers: fg6([0,0,0,2,3,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 11, quality: 1, bass: 6, style: VoicingStyle::Slash, caged: CagedShape::A, frets: pad6([-1,-1,4,4,3,2]), fingers: fg6([0,0,3,4,2,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Bm/F#
        CuratedSpec { root: 11, quality: 1, bass: -1, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,2,4,4,3,2]), fingers: fg6([0,1,3,4,2,1]), barre_fret: 2, barre_from: 1, barre_to: 5, diff: 3 },
        // Dom7 (2)
        CuratedSpec { root: 0, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,2,3,1,0]), fingers: fg6([0,3,2,4,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,2,0,0,0,1]), fingers: fg6([3,2,0,0,0,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,1,2]), fingers: fg6([0,0,0,2,1,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 9, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,0,2,0]), fingers: fg6([0,0,2,0,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,0,1,0,0]), fingers: fg6([0,2,0,1,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 11, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,2,1,2,0,2]), fingers: fg6([0,2,1,3,0,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        // Maj7 (3)
        CuratedSpec { root: 0, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,2,0,0,0]), fingers: fg6([0,3,2,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 5, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([-1,-1,3,2,1,0]), fingers: fg6([0,0,3,2,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,2,0,0,0,2]), fingers: fg6([3,2,0,0,0,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,2,2]), fingers: fg6([0,0,0,1,2,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 9, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,1,2,0]), fingers: fg6([0,0,2,1,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,1,1,0,0]), fingers: fg6([0,3,1,2,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        // Min7 (4)
        CuratedSpec { root: 0, quality: 4, bass: -1, style: VoicingStyle::Easy, caged: CagedShape::A, frets: pad6([-1,3,5,3,4,3]), fingers: fg6([0,1,3,1,2,1]), barre_fret: 3, barre_from: 1, barre_to: 5, diff: 2 },
        CuratedSpec { root: 9, quality: 4, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,0,1,0]), fingers: fg6([0,0,2,0,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 4, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,0,0,0,0]), fingers: fg6([0,2,0,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 4, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,1,1]), fingers: fg6([0,0,0,2,1,1]), barre_fret: 1, barre_from: 4, barre_to: 5, diff: 1 },
        // Sus4 (5)
        CuratedSpec { root: 9, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,3,0]), fingers: fg6([0,0,1,2,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,3]), fingers: fg6([0,0,0,1,2,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,2,2,0,0]), fingers: fg6([0,1,2,3,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,3,0,0,1,3]), fingers: fg6([2,3,0,0,1,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 0, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,3,0,1,1]), fingers: fg6([0,3,4,0,1,1]), barre_fret: 1, barre_from: 4, barre_to: 5, diff: 2 },
        // Add9 (6)
        CuratedSpec { root: 0, quality: 6, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,2,0,3,0]), fingers: fg6([0,2,1,0,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 6, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,2,0,2,0,3]), fingers: fg6([2,1,0,3,0,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 9, quality: 6, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,4,2,0]), fingers: fg6([0,0,1,4,2,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 4, quality: 6, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,4,1,0,0]), fingers: fg6([0,2,4,1,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 2, quality: 6, bass: 6, style: VoicingStyle::Slash, caged: CagedShape::D, frets: pad6([-1,-1,4,2,3,0]), fingers: fg6([0,0,3,1,2,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Dadd9/F#
        // Sus2 (7)
        CuratedSpec { root: 9, quality: 7, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,0,0]), fingers: fg6([0,0,1,2,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 7, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,0]), fingers: fg6([0,0,0,1,2,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 4, quality: 7, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,4,4,0,0]), fingers: fg6([0,1,3,4,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 0, quality: 7, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,0,0,3,3]), fingers: fg6([0,1,0,0,2,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        // Dim (8)
        CuratedSpec { root: 11, quality: 8, bass: -1, style: VoicingStyle::Open, caged: CagedShape::None, frets: pad6([-1,2,3,4,3,-1]), fingers: fg6([0,1,2,4,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        // Aug (9)
        CuratedSpec { root: 0, quality: 9, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,2,1,1,0]), fingers: fg6([0,4,3,1,1,0]), barre_fret: 1, barre_from: 3, barre_to: 4, diff: 2 },
        // Power (10)
        CuratedSpec { root: 4, quality: 10, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,2,-1,-1,-1]), fingers: fg6([0,1,2,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 9, quality: 10, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,-1,-1]), fingers: fg6([0,0,1,2,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 10, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,-1]), fingers: fg6([0,0,0,1,2,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        // Major 6 (11)
        CuratedSpec { root: 0, quality: 11, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad6([-1,3,2,2,1,0]), fingers: fg6([0,4,2,3,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 7, quality: 11, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad6([3,2,0,0,0,0]), fingers: fg6([2,1,0,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 9, quality: 11, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,2,2]), fingers: fg6([0,0,1,1,1,1]), barre_fret: 2, barre_from: 2, barre_to: 5, diff: 2 },
        CuratedSpec { root: 2, quality: 11, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,0,2]), fingers: fg6([0,0,0,1,0,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        // Minor 6 (12)
        CuratedSpec { root: 0, quality: 12, bass: -1, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad6([-1,3,1,2,1,3]), fingers: fg6([0,3,1,2,1,4]), barre_fret: 1, barre_from: 2, barre_to: 4, diff: 2 },
        CuratedSpec { root: 9, quality: 12, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad6([-1,0,2,2,1,2]), fingers: fg6([0,0,2,3,1,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 },
        CuratedSpec { root: 4, quality: 12, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad6([0,2,2,0,2,0]), fingers: fg6([0,1,2,0,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        CuratedSpec { root: 2, quality: 12, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad6([-1,-1,0,2,0,1]), fingers: fg6([0,0,0,2,0,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 },
        // Curated Open Slash Chords
        CuratedSpec { root: 0, quality: 0, bass: 4, style: VoicingStyle::Slash, caged: CagedShape::C, frets: pad6([0,3,2,0,1,0]), fingers: fg6([0,3,2,0,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // C/E
        CuratedSpec { root: 0, quality: 0, bass: 7, style: VoicingStyle::Slash, caged: CagedShape::C, frets: pad6([3,3,2,0,1,0]), fingers: fg6([3,4,2,0,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // C/G
        CuratedSpec { root: 2, quality: 0, bass: 6, style: VoicingStyle::Slash, caged: CagedShape::D, frets: pad6([2,0,0,2,3,2]), fingers: fg6([1,0,0,2,4,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // D/F#
        CuratedSpec { root: 7, quality: 0, bass: 11, style: VoicingStyle::Slash, caged: CagedShape::G, frets: pad6([-1,2,0,0,3,3]), fingers: fg6([0,1,0,0,3,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // G/B
        CuratedSpec { root: 9, quality: 1, bass: 7, style: VoicingStyle::Slash, caged: CagedShape::A, frets: pad6([3,0,2,2,1,0]), fingers: fg6([4,0,2,3,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Am/G
        CuratedSpec { root: 9, quality: 1, bass: 0, style: VoicingStyle::Slash, caged: CagedShape::A, frets: pad6([-1,3,2,2,1,0]), fingers: fg6([0,4,2,3,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Am/C
        CuratedSpec { root: 4, quality: 1, bass: 7, style: VoicingStyle::Slash, caged: CagedShape::E, frets: pad6([3,2,2,0,0,0]), fingers: fg6([3,1,2,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Em/G
        CuratedSpec { root: 2, quality: 1, bass: 5, style: VoicingStyle::Slash, caged: CagedShape::D, frets: pad6([-1,-1,3,2,3,1]), fingers: fg6([0,0,3,2,4,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Dm/F
        CuratedSpec { root: 2, quality: 1, bass: 9, style: VoicingStyle::Slash, caged: CagedShape::D, frets: pad6([-1,0,0,2,3,1]), fingers: fg6([0,0,0,2,3,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Dm/A
        CuratedSpec { root: 9, quality: 1, bass: 4, style: VoicingStyle::Slash, caged: CagedShape::A, frets: pad6([0,0,2,2,1,0]), fingers: fg6([0,0,2,3,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Am/E
        CuratedSpec { root: 4, quality: 1, bass: 11, style: VoicingStyle::Slash, caged: CagedShape::E, frets: pad6([-1,2,2,0,0,0]), fingers: fg6([0,1,2,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Em/B
    ];
    TABLE
}

fn guitar_movables() -> &'static [MovableSpec] {
    const TABLE: &[MovableSpec] = &[
        // 0: Major — E-barre, A-barre, D-easy (top 4 strings)
        MovableSpec { base_root: 4, quality: 0, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([0,2,2,1,0,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 9, quality: 0, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,2,2,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 0, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,2]), barre_on_zero: false, diff: 2 },
        // 1: Minor — E-barre, A-barre, Easy top-3/4
        MovableSpec { base_root: 4, quality: 1, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([0,2,2,0,0,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 9, quality: 1, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,2,1,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 1, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,1]), barre_on_zero: false, diff: 2 },
        // 2: Dom7 — E-barre, A-barre, Easy shell
        MovableSpec { base_root: 4, quality: 2, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([0,2,0,1,0,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 9, quality: 2, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,0,2,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 2, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,1,2]), barre_on_zero: false, diff: 2 },
        // 3: Maj7 — A-barre, D-easy, E-high
        MovableSpec { base_root: 9, quality: 3, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,1,2,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 3, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,2,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 4, quality: 3, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([0,2,1,1,0,0]), barre_on_zero: true, diff: 3 },
        // 4: Min7 — E-barre, A-barre, D-easy
        MovableSpec { base_root: 4, quality: 4, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([0,2,0,0,0,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 9, quality: 4, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,0,1,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 4, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,1,1]), barre_on_zero: true, diff: 2 },
        // 5: Sus4 — E-barre, A-barre, D-easy
        MovableSpec { base_root: 4, quality: 5, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad6([0,2,2,2,0,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 9, quality: 5, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,2,3,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 5, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,3]), barre_on_zero: false, diff: 2 },
        // 6: Add9 — A-form (base A=9), E-form (base E=4), C-form (base C=0) — all root-in-bass
        MovableSpec { base_root: 9, quality: 6, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,4,2,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 4, quality: 6, style: VoicingStyle::High, caged: CagedShape::E, frets: pad6([0,2,4,1,-1,-1]), barre_on_zero: false, diff: 3 },
        MovableSpec { base_root: 0, quality: 6, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad6([-1,3,2,0,3,0]), barre_on_zero: true, diff: 2 },
        // 7: Sus2 — A-barre, D-easy, E-high
        MovableSpec { base_root: 9, quality: 7, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad6([-1,0,2,2,0,0]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 2, quality: 7, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,0]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 4, quality: 7, style: VoicingStyle::High, caged: CagedShape::E, frets: pad6([0,2,4,4,-1,-1]), barre_on_zero: false, diff: 3 },
        // 8: Dim — A-root, E-root, D-root top 4
        MovableSpec { base_root: 9, quality: 8, style: VoicingStyle::Easy, caged: CagedShape::A, frets: pad6([-1,0,1,2,1,-1]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 2, quality: 8, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,1,3,1]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 4, quality: 8, style: VoicingStyle::Easy, caged: CagedShape::E, frets: pad6([0,1,2,0,-1,-1]), barre_on_zero: true, diff: 2 },
        // 9: Aug — C-form (top 4 strings), E-form 4-str shell, A-form
        MovableSpec { base_root: 0, quality: 9, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad6([-1,3,2,1,1,-1]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 4, quality: 9, style: VoicingStyle::Easy, caged: CagedShape::E, frets: pad6([0,3,2,1,-1,-1]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 9, quality: 9, style: VoicingStyle::Easy, caged: CagedShape::A, frets: pad6([-1,0,3,2,2,-1]), barre_on_zero: false, diff: 2 },
        // 10: Power (5) — E-root, A-root, D-root
        MovableSpec { base_root: 4, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::E, frets: pad6([0,2,2,-1,-1,-1]), barre_on_zero: false, diff: 1 },
        MovableSpec { base_root: 9, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::A, frets: pad6([-1,0,2,2,-1,-1]), barre_on_zero: false, diff: 1 },
        MovableSpec { base_root: 2, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,3,-1]), barre_on_zero: false, diff: 1 },
        // 11: Major 6 — root-in-bass E/G-shell (G6=[3,-1,2,4,3,-1]), D-easy, C-form shell
        MovableSpec { base_root: 7, quality: 11, style: VoicingStyle::High, caged: CagedShape::E, frets: pad6([3,-1,2,4,3,-1]), barre_on_zero: false, diff: 3 },
        MovableSpec { base_root: 2, quality: 11, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,0,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 0, quality: 11, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad6([-1,3,2,2,1,-1]), barre_on_zero: false, diff: 2 },
        // 12: Minor 6 — root-in-bass G-shell (Gm6=[3,-1,2,3,3,-1]), D-easy, E-form
        MovableSpec { base_root: 7, quality: 12, style: VoicingStyle::High, caged: CagedShape::E, frets: pad6([3,-1,2,3,3,-1]), barre_on_zero: false, diff: 3 },
        MovableSpec { base_root: 2, quality: 12, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad6([-1,-1,0,2,0,1]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 4, quality: 12, style: VoicingStyle::Easy, caged: CagedShape::E, frets: pad6([0,2,2,0,2,0]), barre_on_zero: true, diff: 2 },
    ];
    TABLE
}

/// Guitar movable slash chord templates covering I/3, I/5, i/b3, i/5, i/b7 across all 12 roots.
fn expand_guitar_slash(root_pc: u8, out: &mut Vec<LibraryVoicing>) {
    let inst = ChordInstrument::GuitarStandard;
    let specs: &[(u8, u8, i8, [i8; 6])] = &[
        // I/3: root=5 (F), bass=9 (A) -> A2(0 on str1), F3(3 on str2), A3(2 on str3), C4(1 on str4)
        (5, 0, 9, [-1, 0, 3, 2, 1, -1]),
        // I/5: root=5 (F), bass=0 (C) -> C3(3 on str1), F3(3 on str2), A3(2 on str3), C4(1 on str4)
        (5, 0, 0, [-1, 3, 3, 2, 1, -1]),
        // i/b3: root=9 (A), bass=0 (C) -> C3(3 on str1), E3(2 on str2), A3(2 on str3), C4(1 on str4)
        (9, 1, 0, [-1, 3, 2, 2, 1, -1]),
        // i/5: root=2 (D), bass=9 (A) -> A2(0 on str1), D3(0 on str2), A3(2 on str3), D4(3 on str4), F4(1 on str5)
        (2, 1, 9, [-1, 0, 0, 2, 3, 1]),
        // i/b7: root=9 (A), bass=7 (G) -> G2(3 on str0), A2(0 on str1), E3(2 on str2), A3(2 on str3), C4(1 on str4)
        (9, 1, 7, [3, 0, 2, 2, 1, -1]),
        // Alternate I/3 from D shape: D/F# = [2,0,0,2,3,2]
        (2, 0, 6, [2, 0, 0, 2, 3, 2]),
        // Alternate I/5 from E shape: E/B = [-1,2,2,1,0,0]
        (4, 0, 11, [-1, 2, 2, 1, 0, 0]),
        // Alternate i/b3 from E shape: Em/G = [3,2,2,0,0,0]
        (4, 1, 7, [3, 2, 2, 0, 0, 0]),
        // Alternate i/5 from A shape: Am/E = [0,0,2,2,1,0]
        (9, 1, 4, [0, 0, 2, 2, 1, 0]),
        // Alternate I/3 from C shape: C/E = [0,3,2,0,1,0]
        (0, 0, 4, [0, 3, 2, 0, 1, 0]),
    ];
    for &(base_root, quality, base_bass, shape) in specs {
        let shift = (root_pc as i8 - base_root as i8).rem_euclid(12);
        let target_bass = ((base_bass as i8) + shift).rem_euclid(12);
        let mut frets = pad6(shape);
        let mut ok = true;
        let mut max_f = 0i8;
        for f in frets.iter_mut().take(6) {
            if *f >= 0 {
                *f += shift;
                if *f > 15 {
                    ok = false;
                }
                max_f = max_f.max(*f);
            }
        }
        if !ok {
            continue;
        }
        let Some(fingers) = try_assign_ergonomic_fingers(&frets, 6, 0, 0, 0, 0) else {
            continue;
        };
        let v = finalize_voicing(
            inst,
            root_pc,
            quality,
            target_bass,
            VoicingStyle::Slash,
            CagedShape::None,
            frets,
            fingers,
            0,
            0,
            0,
            if max_f <= 4 { 2 } else { 3 },
        );
        let allow_outside = quality == 1 && (target_bass - root_pc as i8).rem_euclid(12) == 10;
        if is_valid_voicing_for(&v, allow_outside) {
            push_unique(out, v);
        }
    }
}

fn ukulele_curated(inst: ChordInstrument) -> &'static [CuratedSpec] {
    let _ = inst;
    const TABLE: &[CuratedSpec] = &[
        // Major (0) — canonical Ukulele open shapes
        CuratedSpec { root: 0, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,0,0,3]), fingers: fg4([0,0,0,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // C
        CuratedSpec { root: 7, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad4([0,2,3,2]), fingers: fg4([0,1,3,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // G
        CuratedSpec { root: 2, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad4([2,2,2,0]), fingers: fg4([1,2,3,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // D
        CuratedSpec { root: 9, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([2,1,0,0]), fingers: fg4([2,1,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // A
        CuratedSpec { root: 5, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([2,0,1,0]), fingers: fg4([2,0,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // F
        CuratedSpec { root: 10, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([3,2,1,1]), fingers: fg4([3,2,1,1]), barre_fret: 1, barre_from: 2, barre_to: 3, diff: 2 }, // Bb
        CuratedSpec { root: 4, quality: 0, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([1,4,0,2]), fingers: fg4([1,4,0,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 3 }, // E
        CuratedSpec { root: 4, quality: 0, bass: -1, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad4([4,4,4,2]), fingers: fg4([2,3,4,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // E high-easy
        // Minor (1)
        CuratedSpec { root: 9, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([2,0,0,0]), fingers: fg4([2,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Am
        CuratedSpec { root: 4, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([0,4,3,2]), fingers: fg4([0,3,2,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Em
        CuratedSpec { root: 2, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad4([2,2,1,0]), fingers: fg4([2,3,1,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Dm
        CuratedSpec { root: 7, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad4([0,2,3,1]), fingers: fg4([0,2,3,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Gm
        CuratedSpec { root: 11, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([4,2,2,2]), fingers: fg4([3,1,1,1]), barre_fret: 2, barre_from: 1, barre_to: 3, diff: 2 }, // Bm
        CuratedSpec { root: 5, quality: 1, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([1,0,1,3]), fingers: fg4([1,0,2,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Fm
        // Dom7 (2)
        CuratedSpec { root: 7, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad4([0,2,1,2]), fingers: fg4([0,2,1,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // G7
        CuratedSpec { root: 0, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,0,0,1]), fingers: fg4([0,0,0,1]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // C7
        CuratedSpec { root: 2, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad4([2,2,2,3]), fingers: fg4([1,1,1,2]), barre_fret: 2, barre_from: 0, barre_to: 2, diff: 2 }, // D7
        CuratedSpec { root: 9, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([0,1,0,0]), fingers: fg4([0,1,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // A7
        CuratedSpec { root: 4, quality: 2, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([1,2,0,2]), fingers: fg4([1,2,0,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // E7
        // Maj7 (3)
        CuratedSpec { root: 0, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,0,0,2]), fingers: fg4([0,0,0,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Cmaj7
        CuratedSpec { root: 5, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([2,4,1,3]), fingers: fg4([2,4,1,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 3 }, // Fmaj7
        CuratedSpec { root: 7, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad4([0,2,2,2]), fingers: fg4([0,1,2,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Gmaj7
        CuratedSpec { root: 9, quality: 3, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([1,1,0,0]), fingers: fg4([1,2,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Amaj7
        // Min7 (4)
        CuratedSpec { root: 9, quality: 4, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([0,0,0,0]), fingers: fg4([0,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Am7
        CuratedSpec { root: 2, quality: 4, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad4([2,2,1,3]), fingers: fg4([2,3,1,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Dm7
        CuratedSpec { root: 4, quality: 4, bass: -1, style: VoicingStyle::Open, caged: CagedShape::E, frets: pad4([0,2,0,2]), fingers: fg4([0,1,0,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Em7
        // Sus4 (5)
        CuratedSpec { root: 7, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad4([0,2,3,3]), fingers: fg4([0,1,2,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Gsus4
        CuratedSpec { root: 0, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,0,1,3]), fingers: fg4([0,0,1,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Csus4
        CuratedSpec { root: 2, quality: 5, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad4([0,2,3,0]), fingers: fg4([0,1,2,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Dsus4
        // Add9 (6)
        CuratedSpec { root: 0, quality: 6, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,2,0,3]), fingers: fg4([0,1,0,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Cadd9
        CuratedSpec { root: 7, quality: 6, bass: -1, style: VoicingStyle::Open, caged: CagedShape::G, frets: pad4([2,2,3,2]), fingers: fg4([1,1,2,1]), barre_fret: 2, barre_from: 0, barre_to: 3, diff: 2 }, // Gadd9
        // Sus2 (7)
        CuratedSpec { root: 2, quality: 7, bass: -1, style: VoicingStyle::Open, caged: CagedShape::D, frets: pad4([2,2,0,0]), fingers: fg4([1,2,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Dsus2
        CuratedSpec { root: 0, quality: 7, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,2,3,3]), fingers: fg4([0,1,2,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // wait G+0=G, C+2=D, E+3=G, A+3=C -> Csus2!
        // Dim (8)
        CuratedSpec { root: 0, quality: 8, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([-1,3,2,3]), fingers: fg4([0,2,1,3]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 2 }, // Cdim triad = Eb,Gb,C
        // Aug (9)
        CuratedSpec { root: 0, quality: 9, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([1,0,0,3]), fingers: fg4([1,0,0,4]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // Caug = G#,C,E,C
        // Power (10)
        CuratedSpec { root: 0, quality: 10, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,0,3,3]), fingers: fg4([0,0,1,2]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // C5 = G,C,G,C
        // Maj6 (11)
        CuratedSpec { root: 0, quality: 11, bass: -1, style: VoicingStyle::Open, caged: CagedShape::C, frets: pad4([0,0,0,0]), fingers: fg4([0,0,0,0]), barre_fret: 0, barre_from: 0, barre_to: 0, diff: 1 }, // C6 = G,C,E,A
        // Min6 (12)
        CuratedSpec { root: 9, quality: 12, bass: -1, style: VoicingStyle::Open, caged: CagedShape::A, frets: pad4([2,4,2,3]), fingers: fg4([1,4,1,3]), barre_fret: 2, barre_from: 0, barre_to: 2, diff: 2 }, // Am6 = A,E,F#,C
    ];
    TABLE
}

fn ukulele_movables() -> &'static [MovableSpec] {
    const TABLE: &[MovableSpec] = &[
        // Two distinct movable shapes per quality so max_fret <= 12 holds across ALL 12 roots!
        // 0: Major — C-shape [0,0,0,3], A-shape [2,1,0,0], F-shape [2,0,1,0]
        MovableSpec { base_root: 0, quality: 0, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,0,0,3]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 9, quality: 0, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([2,1,0,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 5, quality: 0, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad4([2,0,1,0]), barre_on_zero: true, diff: 2 },
        // 1: Minor — Am-shape [2,0,0,0], Dm-shape [2,2,1,0], Gm-shape [0,2,3,1]
        MovableSpec { base_root: 9, quality: 1, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([2,0,0,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 2, quality: 1, style: VoicingStyle::Barre, caged: CagedShape::D, frets: pad4([2,2,1,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 7, quality: 1, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,3,1]), barre_on_zero: true, diff: 2 },
        // 2: Dom7 — C7-shape [0,0,0,1], G7-shape [0,2,1,2], A7-shape [0,1,0,0]
        MovableSpec { base_root: 0, quality: 2, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,0,0,1]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 7, quality: 2, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,1,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 9, quality: 2, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([0,1,0,0]), barre_on_zero: true, diff: 2 },
        // 3: Maj7 — Cmaj7-shape [0,0,0,2], Amaj7-shape [1,1,0,0], Gmaj7-shape [0,2,2,2]
        MovableSpec { base_root: 0, quality: 3, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,0,0,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 9, quality: 3, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([1,1,0,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 7, quality: 3, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,2,2]), barre_on_zero: true, diff: 2 },
        // 4: Min7 — Am7-shape [0,0,0,0], Em7-shape [0,2,0,2], Dm7-shape [2,2,1,3]
        MovableSpec { base_root: 9, quality: 4, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([0,0,0,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 4, quality: 4, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad4([0,2,0,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 2, quality: 4, style: VoicingStyle::Barre, caged: CagedShape::D, frets: pad4([2,2,1,3]), barre_on_zero: true, diff: 3 },
        // 5: Sus4 — Csus4 [0,0,1,3], Dsus4 [0,2,3,0], Gsus4 [0,2,3,3]
        MovableSpec { base_root: 0, quality: 5, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,0,1,3]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 2, quality: 5, style: VoicingStyle::Barre, caged: CagedShape::D, frets: pad4([0,2,3,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 7, quality: 5, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,3,3]), barre_on_zero: true, diff: 2 },
        // 6: Add9 — Cadd9 [0,2,0,3], Gadd9 [2,2,3,2], Aadd9 [2,1,0,2]? check A,C#,E,B -> G+2=A, C+1=C#, E+0=E, A+2=B!
        MovableSpec { base_root: 0, quality: 6, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,2,0,3]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 9, quality: 6, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([2,1,0,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 5, quality: 6, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad4([0,0,1,0]), barre_on_zero: true, diff: 2 }, // G,C,F,A -> Fadd9 missing nothing!
        // 7: Sus2 — Dsus2 [2,2,0,0], Csus2 [0,2,3,3], Asus2 [2,4,0,0]
        MovableSpec { base_root: 2, quality: 7, style: VoicingStyle::Barre, caged: CagedShape::D, frets: pad4([2,2,0,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 0, quality: 7, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,2,3,3]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 7, quality: 7, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,3,0]), barre_on_zero: true, diff: 2 }, // wait G,D,G,A = Gsus2!
        // 8: Dim — [2,3,2,3] wait check: G+2=A, C+3=Eb, E+2=Gb, A+3=C -> Cdim7? No A is 6th! For triad dim [0,3,6]: Cdim = C,Eb,Gb!
        // G+0=G, C+3=Eb... no! Cdim = [5,3,2,3] (C,Eb,Gb,C) OR [2,3,2,3] minus A -> G+11=F# [ -1,3,2,3 ] = Eb,Gb,C!
        MovableSpec { base_root: 0, quality: 8, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad4([-1,3,2,3]), barre_on_zero: false, diff: 2 }, // Eb,Gb,C
        MovableSpec { base_root: 7, quality: 8, style: VoicingStyle::Easy, caged: CagedShape::G, frets: pad4([0,1,3,1]), barre_on_zero: true, diff: 2 }, // G,Db,G,Bb
        MovableSpec { base_root: 2, quality: 8, style: VoicingStyle::Easy, caged: CagedShape::D, frets: pad4([1,2,1,-1]), barre_on_zero: true, diff: 2 }, // Ab,D,F
        // 9: Aug — Caug [1,0,0,3], Faug [2,1,1,0], Eaug [1,0,0,3] (symmetrical every 4 st!)
        MovableSpec { base_root: 0, quality: 9, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([1,0,0,3]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 4, quality: 9, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad4([1,0,0,3]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 8, quality: 9, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([1,0,0,3]), barre_on_zero: true, diff: 2 },
        // 10: Power (5) — C5 [0,0,3,3], C5-low [0,0,3,-1], C5-hi [-1,0,3,3], G5 [0,2,3,-1], A5 [2,4,0,-1]
        MovableSpec { base_root: 0, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad4([0,0,3,3]), barre_on_zero: true, diff: 1 },
        MovableSpec { base_root: 0, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad4([0,0,3,-1]), barre_on_zero: true, diff: 1 },
        MovableSpec { base_root: 0, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::C, frets: pad4([-1,0,3,3]), barre_on_zero: true, diff: 1 },
        MovableSpec { base_root: 7, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::G, frets: pad4([0,2,3,-1]), barre_on_zero: true, diff: 1 },
        MovableSpec { base_root: 7, quality: 10, style: VoicingStyle::Easy, caged: CagedShape::G, frets: pad4([-1,2,3,5]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 9, quality: 10, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([2,4,0,-1]), barre_on_zero: false, diff: 2 },
        // 11: Major 6 — C6 [0,0,0,0], F6 [2,2,1,3], G6 [0,2,0,2]
        MovableSpec { base_root: 0, quality: 11, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([0,0,0,0]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 5, quality: 11, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad4([2,2,1,3]), barre_on_zero: true, diff: 3 },
        MovableSpec { base_root: 7, quality: 11, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,0,2]), barre_on_zero: true, diff: 2 },
        // 12: Minor 6 — Am6 [2,4,2,3], Dm6 [2,2,1,2], Gm6 [0,2,0,1], Cm6 [2,3,3,3], Fm6 [1,2,1,3]
        MovableSpec { base_root: 9, quality: 12, style: VoicingStyle::Barre, caged: CagedShape::A, frets: pad4([2,4,2,3]), barre_on_zero: false, diff: 3 },
        MovableSpec { base_root: 2, quality: 12, style: VoicingStyle::Barre, caged: CagedShape::D, frets: pad4([2,2,1,2]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 7, quality: 12, style: VoicingStyle::Barre, caged: CagedShape::G, frets: pad4([0,2,0,1]), barre_on_zero: true, diff: 2 },
        MovableSpec { base_root: 0, quality: 12, style: VoicingStyle::Barre, caged: CagedShape::C, frets: pad4([2,3,3,3]), barre_on_zero: false, diff: 2 },
        MovableSpec { base_root: 5, quality: 12, style: VoicingStyle::Barre, caged: CagedShape::E, frets: pad4([1,2,1,3]), barre_on_zero: false, diff: 2 },
    ];
    TABLE
}

fn expand_ukulele_slash(inst: ChordInstrument, root_pc: u8, out: &mut Vec<LibraryVoicing>) {
    // Low-G linear order: str0=G3(55), str1=C4(60), str2=E4(64), str3=A4(69).
    // Placing bass note on str0 (or muting str0 and placing bass on str1) yields exact lowest MIDI on Low-G!
    let specs: &[(u8, u8, i8, [i8; 4])] = &[
        // I/3: G/B -> str0=B3(4), str1=D4(2), str2=G4(3), str3=B4(2) = [4,2,3,2]
        (7, 0, 11, [4, 2, 3, 2]),
        // I/5: C/G -> str0=G3(0), str1=C4(0), str2=E4(0), str3=C5(3) = [0,0,0,3]
        (0, 0, 7, [0, 0, 0, 3]),
        // i/b3: Em/G -> str0=G3(0), str1=E4(4), str2=G4(3), str3=B4(2) = [0,4,3,2]
        (4, 1, 7, [0, 4, 3, 2]),
        // i/5: Dm/A -> str0=A3(2), str1=D4(2), str2=F4(1), str3=A4(0) = [2,2,1,0]
        (2, 1, 9, [2, 2, 1, 0]),
        // i/b7: Am/G -> str0=G3(0), str1=C4(0), str2=E4(0), str3=A4(0) = [0,0,0,0]
        (9, 1, 7, [0, 0, 0, 0]),
        // Extra I/3 starting at C/E -> [-1,4,0,3]? E,E,C missing G -> F/A = [2,0,1,0]! (A3,C4,F4,A4!)
        (5, 0, 9, [2, 0, 1, 0]),
        // Extra I/5 starting at D/A -> [2,2,2,0] (A3,D4,F#4,A4!)
        (2, 0, 9, [2, 2, 2, 0]),
        // Extra i/b3 starting at Am/C -> [-1,0,0,0] (C,E,A!)
        (9, 1, 0, [-1, 0, 0, 0]),
    ];
    for &(base_root, quality, base_bass, shape) in specs {
        let shift = (root_pc as i8 - base_root as i8).rem_euclid(12);
        let target_bass = ((base_bass as i8) + shift).rem_euclid(12);
        let mut frets = pad4(shape);
        let mut ok = true;
        let mut max_f = 0i8;
        for f in frets.iter_mut().take(4) {
            if *f >= 0 {
                *f += shift;
                if *f > 12 {
                    ok = false;
                }
                max_f = max_f.max(*f);
            }
        }
        if !ok {
            continue;
        }
        let Some(fingers) = try_assign_ergonomic_fingers(&frets, 4, 0, 0, 0, 0) else {
            continue;
        };
        let v = finalize_voicing(
            inst,
            root_pc,
            quality,
            target_bass,
            VoicingStyle::Slash,
            CagedShape::None,
            frets,
            fingers,
            0,
            0,
            0,
            if max_f <= 4 { 2 } else { 3 },
        );
        let allow_outside = quality == 1 && (target_bass - root_pc as i8).rem_euclid(12) == 10;
        if is_valid_voicing_for(&v, allow_outside) {
            push_unique(out, v);
        }
    }
}

/// Build the complete deduplicated voicing list for one `(instrument, root_pc, quality, bass_pc)`.
/// Passing `bass_pc == -1` returns root-position voicings sorted (`Open`, `Easy`, `Barre`, `High`).
/// Passing `bass_pc in 0..=11` returns slash voicings for that bass PC.
pub fn query_chords(
    instrument: ChordInstrument,
    root_pc: u8,
    quality: u8,
    bass_pc: i8,
) -> Vec<LibraryVoicing> {
    let root = root_pc % 12;
    let q = if quality < NUM_QUALITIES { quality } else { 0 };
    let mut out = Vec::with_capacity(8);

    match instrument {
        ChordInstrument::GuitarStandard => {
            for spec in guitar_curated() {
                if spec.root == root && spec.quality == q && spec.bass == bass_pc {
                    let v = finalize_voicing(
                        instrument,
                        root,
                        q,
                        spec.bass,
                        spec.style,
                        spec.caged,
                        spec.frets,
                        spec.fingers,
                        spec.barre_fret,
                        spec.barre_from,
                        spec.barre_to,
                        spec.diff,
                    );
                    let allow_outside = q == 1 && bass_pc >= 0 && (bass_pc - root as i8).rem_euclid(12) == 10;
                    if is_valid_voicing_for(&v, allow_outside) {
                        push_unique(&mut out, v);
                    }
                }
            }
            if bass_pc < 0 {
                for spec in guitar_movables() {
                    if spec.quality == q {
                        expand_movable(instrument, spec, root, 0, &mut out);
                    }
                }
            } else {
                let mut slashes = Vec::new();
                expand_guitar_slash(root, &mut slashes);
                for v in slashes {
                    if v.quality == q && v.bass_pc == bass_pc % 12 {
                        push_unique(&mut out, v);
                    }
                }
            }
        }
        ChordInstrument::UkuleleHighG | ChordInstrument::UkuleleLowG => {
            for spec in ukulele_curated(instrument) {
                if spec.root == root && spec.quality == q && spec.bass == bass_pc {
                    let v = finalize_voicing(
                        instrument,
                        root,
                        q,
                        spec.bass,
                        spec.style,
                        spec.caged,
                        spec.frets,
                        spec.fingers,
                        spec.barre_fret,
                        spec.barre_from,
                        spec.barre_to,
                        spec.diff,
                    );
                    if is_valid_voicing_for(&v, false) {
                        push_unique(&mut out, v);
                    }
                }
            }
            if bass_pc < 0 {
                for spec in ukulele_movables() {
                    if spec.quality == q {
                        expand_movable(instrument, spec, root, 0, &mut out);
                    }
                }
            } else {
                let mut slashes = Vec::new();
                expand_ukulele_slash(instrument, root, &mut slashes);
                for v in slashes {
                    if v.quality == q && v.bass_pc == bass_pc % 12 {
                        push_unique(&mut out, v);
                    }
                }
            }
        }
    }

    out.sort_by(|a, b| {
        let style_rank = |s: VoicingStyle| match s {
            VoicingStyle::Open => 0u8,
            VoicingStyle::Easy => 1,
            VoicingStyle::Slash => 2,
            VoicingStyle::Barre => 3,
            VoicingStyle::High => 4,
        };
        style_rank(a.style)
            .cmp(&style_rank(b.style))
            .then_with(|| a.base_fret.cmp(&b.base_fret))
            .then_with(|| a.difficulty.cmp(&b.difficulty))
    });
    out
}

/// Return all slash voicings for a given `(instrument, root_pc)` across the 5 signature bass degrees.
pub fn query_slash_chords_for_root(instrument: ChordInstrument, root_pc: u8) -> Vec<LibraryVoicing> {
    let root = root_pc % 12;
    let mut out = Vec::new();
    match instrument {
        ChordInstrument::GuitarStandard => {
            for spec in guitar_curated() {
                if spec.root == root && spec.bass >= 0 {
                    let v = finalize_voicing(
                        instrument,
                        root,
                        spec.quality,
                        spec.bass,
                        spec.style,
                        spec.caged,
                        spec.frets,
                        spec.fingers,
                        spec.barre_fret,
                        spec.barre_from,
                        spec.barre_to,
                        spec.diff,
                    );
                    let allow_outside = spec.quality == 1 && (spec.bass - root as i8).rem_euclid(12) == 10;
                    if is_valid_voicing_for(&v, allow_outside) {
                        push_unique(&mut out, v);
                    }
                }
            }
            expand_guitar_slash(root, &mut out);
        }
        ChordInstrument::UkuleleHighG | ChordInstrument::UkuleleLowG => {
            expand_ukulele_slash(instrument, root, &mut out);
        }
    }
    out
}

/// Return the canonical primary voicing for `(instrument, root_pc, quality, bass_pc)`.
pub fn primary_voicing(
    instrument: ChordInstrument,
    root_pc: u8,
    quality: u8,
    bass_pc: i8,
) -> Option<LibraryVoicing> {
    query_chords(instrument, root_pc, quality, bass_pc).into_iter().next()
}

/// Total deduplicated chord voicings across the entire library for one instrument.
pub fn all_voicings_for(instrument: ChordInstrument) -> Vec<LibraryVoicing> {
    let mut all = Vec::new();
    for root in 0..12u8 {
        for q in 0..NUM_QUALITIES {
            for v in query_chords(instrument, root, q, -1) {
                push_unique(&mut all, v);
            }
        }
        for v in query_slash_chords_for_root(instrument, root) {
            push_unique(&mut all, v);
        }
    }
    all
}

/// Audit record for checking zero silent drops across curated & movable tables.
#[derive(Clone, Debug)]
pub struct TableDropEntry {
    pub kind: &'static str,
    pub instrument: ChordInstrument,
    pub root_pc: u8,
    pub quality: u8,
    pub bass_pc: i8,
    pub frets: [i8; MAX_LIB_STRINGS],
    pub fingers: [u8; MAX_LIB_STRINGS],
    pub num_strings: u8,
    pub valid: bool,
}

/// Return every curated and in-range movable expansion alongside its validity flag so tests
/// and the external Python theory oracle can prove zero silent drops.
pub fn audit_table_expansions() -> Vec<TableDropEntry> {
    let mut out = Vec::new();
    let instruments = [
        ChordInstrument::GuitarStandard,
        ChordInstrument::UkuleleHighG,
        ChordInstrument::UkuleleLowG,
    ];
    for inst in instruments {
        let curated = match inst {
            ChordInstrument::GuitarStandard => guitar_curated(),
            ChordInstrument::UkuleleHighG | ChordInstrument::UkuleleLowG => ukulele_curated(inst),
        };
        for spec in curated {
            let v = finalize_voicing(
                inst,
                spec.root,
                spec.quality,
                spec.bass,
                spec.style,
                spec.caged,
                spec.frets,
                spec.fingers,
                spec.barre_fret,
                spec.barre_from,
                spec.barre_to,
                spec.diff,
            );
            let allow_outside = spec.quality == 1
                && spec.bass >= 0
                && (spec.bass - spec.root as i8).rem_euclid(12) == 10;
            out.push(TableDropEntry {
                kind: "curated",
                instrument: inst,
                root_pc: spec.root,
                quality: spec.quality,
                bass_pc: spec.bass,
                frets: v.frets,
                fingers: v.fingers,
                num_strings: v.num_strings,
                valid: is_valid_voicing_for(&v, allow_outside),
            });
        }
        let movables = match inst {
            ChordInstrument::GuitarStandard => guitar_movables(),
            ChordInstrument::UkuleleHighG | ChordInstrument::UkuleleLowG => ukulele_movables(),
        };
        let n = inst.num_strings() as usize;
        let max_fret = inst.max_diagram_fret();
        for spec in movables {
            for root_pc in 0..12u8 {
                let base_shift = (root_pc as i8 - spec.base_root as i8).rem_euclid(12);
                for shift in [base_shift, base_shift + 12] {
                    if shift > max_fret || shift < 0 {
                        continue;
                    }
                    let mut frets = [-1i8; MAX_LIB_STRINGS];
                    let mut ok = true;
                    let mut min_f = i8::MAX;
                    let mut max_f = 0i8;
                    for s in 0..n {
                        let rf = spec.frets[s];
                        if rf < 0 {
                            frets[s] = -1;
                        } else {
                            let af = rf + shift;
                            if af < 0 || af > max_fret {
                                ok = false;
                                break;
                            }
                            frets[s] = af;
                            if af > 0 {
                                min_f = min_f.min(af);
                            }
                            max_f = max_f.max(af);
                        }
                    }
                    if !ok {
                        continue;
                    }
                    let (bf, bfrom, bto) = if spec.barre_on_zero && shift > 0 {
                        detect_barre_strict(&frets, n, shift)
                    } else {
                        (0, 0, 0)
                    };
                    let fingers_opt = try_assign_ergonomic_fingers(&frets, n, 0, bf, bfrom, bto);
                    let valid = if let Some(fingers) = fingers_opt {
                        let style = if shift == 0 && max_f <= 4 && spec.style == VoicingStyle::Barre {
                            VoicingStyle::Open
                        } else if min_f >= 5 && (spec.style == VoicingStyle::Barre || spec.style == VoicingStyle::Easy) {
                            VoicingStyle::High
                        } else {
                            spec.style
                        };
                        let v = finalize_voicing(
                            inst,
                            root_pc,
                            spec.quality,
                            -1,
                            style,
                            spec.caged,
                            frets,
                            fingers,
                            bf,
                            bfrom,
                            bto,
                            if shift == 0 { 1 } else { spec.diff },
                        );
                        is_valid_voicing_for(&v, false)
                    } else {
                        false
                    };
                    out.push(TableDropEntry {
                        kind: "movable",
                        instrument: inst,
                        root_pc,
                        quality: spec.quality,
                        bass_pc: -1,
                        frets,
                        fingers: fingers_opt.unwrap_or([0; MAX_LIB_STRINGS]),
                        num_strings: n as u8,
                        valid,
                    });
                }
            }
        }
    }
    out
}

/// Convenience helper: convert a `LibraryVoicing` to sounding MIDI notes per string (`-1` muted).
pub fn voicing_midis(v: &LibraryVoicing) -> [i32; MAX_LIB_STRINGS] {
    let open = v.instrument.open_midis();
    let mut midis = [-1i32; MAX_LIB_STRINGS];
    for s in 0..(v.num_strings as usize).min(MAX_LIB_STRINGS) {
        if v.frets[s] >= 0 {
            midis[s] = open[s] + v.frets[s] as i32;
        }
    }
    midis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_invariants_across_entire_library() {
        let instruments = [
            ChordInstrument::GuitarStandard,
            ChordInstrument::UkuleleHighG,
            ChordInstrument::UkuleleLowG,
        ];
        for inst in instruments {
            let all = all_voicings_for(inst);
            println!("CHORD_LIBRARY_COUNT {inst:?} = {}", all.len());
            let min_expected = match inst {
                ChordInstrument::GuitarStandard => 420,
                ChordInstrument::UkuleleHighG | ChordInstrument::UkuleleLowG => 260,
            };
            assert!(
                all.len() >= min_expected,
                "{inst:?}: expected >= {min_expected} voicings, got {}",
                all.len()
            );

            // INV_BASS_AND_COMPLETENESS: every (inst, root, quality) has >= 2 distinct voicings
            for root in 0..12u8 {
                for q in 0..NUM_QUALITIES {
                    let vs = query_chords(inst, root, q, -1);
                    assert!(
                        vs.len() >= 2,
                        "{inst:?} root={root} q={q} ({}) only has {} voicing(s)",
                        quality_name(q),
                        vs.len()
                    );
                }
            }

            // Validate every voicing against all 8 invariants
            for v in &all {
                let allow_outside = v.quality == 1
                    && v.bass_pc >= 0
                    && (v.bass_pc - v.root_pc as i8).rem_euclid(12) == 10;
                assert!(
                    is_valid_voicing_for(v, allow_outside),
                    "Invariant violation on {inst:?} root={} q={} bass={} style={:?} frets={:?} fingers={:?} barre={}/{}..{}",
                    v.root_pc,
                    v.quality,
                    v.bass_pc,
                    v.style,
                    &v.frets[..v.num_strings as usize],
                    &v.fingers[..v.num_strings as usize],
                    v.barre_fret,
                    v.barre_from_string,
                    v.barre_to_string,
                );
                assert!(
                    !(v.style == VoicingStyle::Easy && v.base_fret >= 5),
                    "High-neck voicing labeled Easy on {inst:?} root={} q={} base={} frets={:?}",
                    v.root_pc,
                    v.quality,
                    v.base_fret,
                    &v.frets[..v.num_strings as usize]
                );
                // Check Ukulele MIDI stays within nylon_guitar.tnbank range (35..=81)
                if matches!(inst, ChordInstrument::UkuleleHighG | ChordInstrument::UkuleleLowG) {
                    let open = inst.open_midis();
                    for s in 0..v.num_strings as usize {
                        if v.frets[s] >= 0 {
                            let m = open[s] + v.frets[s] as i32;
                            assert!(
                                (35..=81).contains(&m),
                                "Ukulele MIDI {m} outside nylon sample bank on {inst:?} root={} q={} f={:?}",
                                v.root_pc, v.quality, &v.frets[..4]
                            );
                        }
                    }
                }
                // Check re-entrant exact flag honesty
                let open = inst.open_midis();
                let low_midi = open[v.lowest_bass_string as usize]
                    + v.frets[v.lowest_bass_string as usize] as i32;
                if v.bass_pc >= 0 {
                    assert_eq!(
                        v.reentrant_bass_exact,
                        low_midi.rem_euclid(12) == (v.bass_pc as i32).rem_euclid(12)
                    );
                }
            }
        }
    }

    #[test]
    fn reentrant_high_g_uses_c4_not_g4_as_lowest_bass() {
        let c_hi = primary_voicing(ChordInstrument::UkuleleHighG, 0, 0, -1).unwrap();
        assert_eq!(&c_hi.frets[..4], &[0, 0, 0, 3]);
        assert_eq!(c_hi.lowest_bass_string, 1, "C4 string 1 must be lowest on High-G");
        assert_eq!(c_hi.primary_bass_string, 1);

        let c_lo = primary_voicing(ChordInstrument::UkuleleLowG, 0, 0, -1).unwrap();
        assert_eq!(c_lo.lowest_bass_string, 0, "G3 string 0 must be lowest on Low-G");
        assert_eq!(c_lo.primary_bass_string, 1, "C4 string 1 must be root bass on Low-G");
    }

    #[test]
    fn open_am_and_e_have_non_colliding_fingers() {
        let am = primary_voicing(ChordInstrument::GuitarStandard, 9, 1, -1).unwrap();
        assert_eq!(&am.frets[..6], &[-1, 0, 2, 2, 1, 0]);
        assert_eq!(&am.fingers[..6], &[0, 0, 2, 3, 1, 0]);
        let e = primary_voicing(ChordInstrument::GuitarStandard, 4, 0, -1).unwrap();
        assert_eq!(&e.frets[..6], &[0, 2, 2, 1, 0, 0]);
        assert_eq!(&e.fingers[..6], &[0, 2, 3, 1, 0, 0]);
    }

    #[test]
    fn root_position_guitar_voicings_have_root_as_lowest_sounding_note() {
        let inst = ChordInstrument::GuitarStandard;
        let open = inst.open_midis();
        for v in query_all_guitar_and_check() {
            if v.bass_pc == -1 {
                let mut lowest_midi = i32::MAX;
                for s in 0..v.num_strings as usize {
                    if v.frets[s] >= 0 {
                        lowest_midi = lowest_midi.min(open[s] + v.frets[s] as i32);
                    }
                }
                assert!(lowest_midi < i32::MAX);
                assert_eq!(
                    lowest_midi.rem_euclid(12) as u8,
                    v.root_pc,
                    "Guitar root-position voicing r={} q={} frets={:?} has bass pc {} instead of root {}",
                    v.root_pc,
                    v.quality,
                    &v.frets[..v.num_strings as usize],
                    lowest_midi.rem_euclid(12),
                    v.root_pc
                );
            }
        }
    }

    fn query_all_guitar_and_check() -> Vec<LibraryVoicing> {
        let mut out = Vec::new();
        for root in 0u8..12 {
            for q in 0u8..13 {
                out.extend(query_chords(ChordInstrument::GuitarStandard, root, q, -1));
            }
        }
        out
    }
}
