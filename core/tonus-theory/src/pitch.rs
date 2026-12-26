//! A4 calibration (415–466 Hz) and temperament frequency calculations.
//! Fixed-point boundary functions mirror the proved Rattle `music_theory` contract.

pub const A4_MIN_MHZ: u64 = 415_000;
pub const A4_MAX_MHZ: u64 = 466_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temperament {
    Equal = 0,
    Just = 1,
    Pythagorean = 2,
    Meantone = 3,
    Sweetened = 4,
}

impl Temperament {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Just,
            2 => Self::Pythagorean,
            3 => Self::Meantone,
            4 => Self::Sweetened,
            _ => Self::Equal,
        }
    }
}

/// Proved Rattle contract (`INV_TEMPERAMENT_MONOTONICITY`).
#[inline]
pub fn et_octave_freq(base_mhz: u64) -> u64 {
    base_mhz * 2
}

/// Proved Rattle contract (`INV_TEMPERAMENT_MONOTONICITY`).
#[inline]
pub fn clamp_a4_mhz(a4_mhz: u64) -> u64 {
    a4_mhz.clamp(415_000, 466_000)
}

/// Proved Rattle contract (`INV_TEMPERAMENT_MONOTONICITY`).
#[inline]
pub fn temperament_strict_order(f1_mhz: u64, f2_mhz: u64, m1: u64, m2: u64) -> bool {
    if m1 < m2 { f1_mhz < f2_mhz } else { true }
}

/// Cents offset per pitch class (0 = C .. 11 = B) relative to Equal Temperament.
const JUST_OFFSETS_CENTS: [f64; 12] = [0.0, 11.73, 3.91, 15.64, -13.69, -1.96, -9.78, 1.96, 13.69, -15.64, -3.91, -11.73];
const PYTH_OFFSETS_CENTS: [f64; 12] = [0.0, -9.78, 3.91, -5.87, 7.82, -1.96, 11.73, 1.96, -7.82, 5.87, -3.91, 9.78];
const MEANTONE_OFFSETS_CENTS: [f64; 12] = [0.0, -24.0, -6.84, 10.26, -13.69, 3.42, -20.53, -3.42, -27.37, -10.26, 6.84, -17.11];
/// Mild guitar sweetened offsets (James Taylor / Peterson-inspired low-cent compensation).
const SWEETENED_OFFSETS_CENTS: [f64; 12] = [0.0, 0.0, -2.0, 0.0, -1.0, 0.0, 0.0, -2.0, 0.0, -2.0, 0.0, -2.0];

pub fn midi_to_freq_hz(midi: i32, a4_milli_hz: u32, temperament: Temperament) -> f64 {
    let a4 = (clamp_a4_mhz(a4_milli_hz as u64) as f64) * 0.001;
    let et = a4 * 2.0_f64.powf((midi - 69) as f64 / 12.0);
    let pc = midi.rem_euclid(12) as usize;
    let offset_cents = match temperament {
        Temperament::Equal => 0.0,
        Temperament::Just => JUST_OFFSETS_CENTS[pc] - JUST_OFFSETS_CENTS[9],
        Temperament::Pythagorean => PYTH_OFFSETS_CENTS[pc] - PYTH_OFFSETS_CENTS[9],
        Temperament::Meantone => MEANTONE_OFFSETS_CENTS[pc] - MEANTONE_OFFSETS_CENTS[9],
        Temperament::Sweetened => SWEETENED_OFFSETS_CENTS[pc],
    };
    et * 2.0_f64.powf(offset_cents / 1200.0)
}
