//! Context-aware enharmonic spelling (mirrors proved Rattle `music_theory` contract).

const SHARP_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLAT_NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];

/// Proved Rattle contract (`INV_ENHARMONIC_CONSISTENCY`).
/// `acc_pref`: 0=AUTO, 1=SHARPS, 2=FLATS.
#[inline]
pub fn use_flats_for_spelling(acc_pref: u64, key_sig_neg: bool, tuning_is_flat: bool) -> bool {
    match acc_pref {
        1 => false,
        2 => true,
        _ => key_sig_neg || tuning_is_flat,
    }
}

/// Proved Rattle contract (`INV_ENHARMONIC_CONSISTENCY`).
#[inline]
pub fn spell_pc_index(midi: i32) -> i32 {
    midi.rem_euclid(12)
}

/// Spell a MIDI note into canonical note name (e.g., `"Eb"`, `"F#"`, `"A"`).
pub fn spell_note(midi: i32, acc_pref: u8, key_sig_fifths: i32, tuning_is_flat: bool) -> &'static str {
    let pc = spell_pc_index(midi) as usize;
    if use_flats_for_spelling(acc_pref as u64, key_sig_fifths < 0, tuning_is_flat) {
        FLAT_NAMES[pc]
    } else {
        SHARP_NAMES[pc]
    }
}

/// Spell a MIDI note with scientific octave number (e.g., MIDI 23 -> `"B0"`, MIDI 69 -> `"A4"`).
pub fn spell_note_with_octave(midi: i32, acc_pref: u8, key_sig_fifths: i32, tuning_is_flat: bool) -> String {
    let name = spell_note(midi, acc_pref, key_sig_fifths, tuning_is_flat);
    let octave = midi.div_euclid(12) - 1;
    format!("{name}{octave}")
}
