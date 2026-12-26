//! Transposable Chord Progressions (20) & Structured Practice Presets (7) SSOT.
//! Zero external crate dependencies: emits compact JSON for C-ABI & WASM consumers.

pub struct ProgressionChordDef {
    pub semi_offset: u8,
    pub quality: u8, // 0..=12 matching chord_library
    pub beats: u8,
    pub roman: &'static str,
}

pub struct ProgressionDef {
    pub id: &'static str,
    pub name: &'static str,
    pub default_bpm: u16,
    pub suggested_pattern_id: &'static str,
    pub chords: &'static [ProgressionChordDef],
}

pub struct PracticePresetStepDef {
    pub id: &'static str,
    pub title: &'static str,
    pub pattern_id: &'static str,
    pub chords: &'static [(u8, u8)], // (root_pc, quality)
    pub target_bpm: u16,
    pub start_bpm: u16,
    pub beats_per_chord: u8,
}

pub struct PracticePresetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub instrument_preset_id: &'static str,
    pub level: &'static str,
    pub min_bpm: u16,
    pub target_bpm: u16,
    pub steps: &'static [PracticePresetStepDef],
}

pub const PROGRESSIONS: &[ProgressionDef] = &[
    // --- Existing 8 (IDs & order preserved verbatim) ---
    ProgressionDef {
        id: "pop-1564",
        name: "I - V - vi - IV",
        default_bpm: 96,
        suggested_pattern_id: "strum-folk-island",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
            ProgressionChordDef { semi_offset: 9, quality: 1, beats: 4, roman: "vi" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
        ],
    },
    ProgressionDef {
        id: "fifties-1645",
        name: "I - vi - IV - V",
        default_bpm: 92,
        suggested_pattern_id: "strum-pop-8",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 9, quality: 1, beats: 4, roman: "vi" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
        ],
    },
    ProgressionDef {
        id: "sensitive-6415",
        name: "vi - IV - I - V",
        default_bpm: 88,
        suggested_pattern_id: "pick-pop-arpeggio",
        chords: &[
            ProgressionChordDef { semi_offset: 9, quality: 1, beats: 4, roman: "vi" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
        ],
    },
    ProgressionDef {
        id: "jazz-251",
        name: "ii - V - I",
        default_bpm: 108,
        suggested_pattern_id: "pick-bossa",
        chords: &[
            ProgressionChordDef { semi_offset: 2, quality: 4, beats: 4, roman: "ii7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
            ProgressionChordDef { semi_offset: 0, quality: 3, beats: 8, roman: "Imaj7" },
        ],
    },
    ProgressionDef {
        id: "classic-1451",
        name: "I - IV - V - I",
        default_bpm: 94,
        suggested_pattern_id: "strum-folk-basic",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
        ],
    },
    ProgressionDef {
        id: "blues-12bar",
        name: "12-Bar Blues",
        default_bpm: 100,
        suggested_pattern_id: "strum-blues-shuffle",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 2, beats: 16, roman: "I7" },
            ProgressionChordDef { semi_offset: 5, quality: 2, beats: 8, roman: "IV7" },
            ProgressionChordDef { semi_offset: 0, quality: 2, beats: 8, roman: "I7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
            ProgressionChordDef { semi_offset: 5, quality: 2, beats: 4, roman: "IV7" },
            ProgressionChordDef { semi_offset: 0, quality: 2, beats: 4, roman: "I7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
        ],
    },
    ProgressionDef {
        id: "andalusian-minor",
        name: "i - VII - VI - V",
        default_bpm: 90,
        suggested_pattern_id: "strum-rumba-flamenca",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 1, beats: 4, roman: "i" },
            ProgressionChordDef { semi_offset: 10, quality: 0, beats: 4, roman: "VII" },
            ProgressionChordDef { semi_offset: 8, quality: 0, beats: 4, roman: "VI" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
        ],
    },
    ProgressionDef {
        id: "canon-1364",
        name: "I - iii - vi - IV",
        default_bpm: 82,
        suggested_pattern_id: "pick-folk-alt-bass",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 4, quality: 1, beats: 4, roman: "iii" },
            ProgressionChordDef { semi_offset: 9, quality: 1, beats: 4, roman: "vi" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
        ],
    },

    // --- 12 New Classic Progressions (indices 8..19) ---
    ProgressionDef {
        id: "royal-road-4536",
        name: "IV - V - iii - vi (Royal Road)",
        default_bpm: 96,
        suggested_pattern_id: "strum-pop-16th-groove",
        chords: &[
            ProgressionChordDef { semi_offset: 5, quality: 3, beats: 4, roman: "IVmaj7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
            ProgressionChordDef { semi_offset: 4, quality: 4, beats: 4, roman: "iii7" },
            ProgressionChordDef { semi_offset: 9, quality: 4, beats: 4, roman: "vi7" },
        ],
    },
    ProgressionDef {
        id: "rhythm-changes-1625",
        name: "I - vi - ii - V (Turnaround)",
        default_bpm: 124,
        suggested_pattern_id: "strum-freddie-green",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 3, beats: 4, roman: "Imaj7" },
            ProgressionChordDef { semi_offset: 9, quality: 4, beats: 4, roman: "vi7" },
            ProgressionChordDef { semi_offset: 2, quality: 4, beats: 4, roman: "ii7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
        ],
    },
    ProgressionDef {
        id: "minor-blues-1465",
        name: "Minor 12-Bar Blues",
        default_bpm: 88,
        suggested_pattern_id: "strum-128-boogie",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 4, beats: 16, roman: "i7" },
            ProgressionChordDef { semi_offset: 5, quality: 4, beats: 8, roman: "iv7" },
            ProgressionChordDef { semi_offset: 0, quality: 4, beats: 8, roman: "i7" },
            ProgressionChordDef { semi_offset: 8, quality: 2, beats: 4, roman: "bVI7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
            ProgressionChordDef { semi_offset: 0, quality: 4, beats: 4, roman: "i7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
        ],
    },
    ProgressionDef {
        id: "canon-full-8bar",
        name: "Canon (I-V-vi-iii-IV-I-IV-V)",
        default_bpm: 80,
        suggested_pattern_id: "pick-classical-pima",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
            ProgressionChordDef { semi_offset: 9, quality: 1, beats: 4, roman: "vi" },
            ProgressionChordDef { semi_offset: 4, quality: 1, beats: 4, roman: "iii" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
        ],
    },
    ProgressionDef {
        id: "bossa-ipanema",
        name: "Bossa (Imaj7 - II7 - ii7 - V7)",
        default_bpm: 116,
        suggested_pattern_id: "strum-bossa-comp",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 3, beats: 4, roman: "Imaj7" },
            ProgressionChordDef { semi_offset: 2, quality: 2, beats: 4, roman: "II7" },
            ProgressionChordDef { semi_offset: 2, quality: 4, beats: 4, roman: "ii7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
        ],
    },
    ProgressionDef {
        id: "mixolydian-1741",
        name: "I - bVII - IV - I (Mixolydian)",
        default_bpm: 114,
        suggested_pattern_id: "strum-rock-drive",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 10, quality: 0, beats: 4, roman: "bVII" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
        ],
    },
    ProgressionDef {
        id: "minor-ballad-1637",
        name: "i - VI - III - VII",
        default_bpm: 60,
        suggested_pattern_id: "pick-68-ballad",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 1, beats: 2, roman: "i" },
            ProgressionChordDef { semi_offset: 8, quality: 0, beats: 2, roman: "VI" },
            ProgressionChordDef { semi_offset: 3, quality: 0, beats: 2, roman: "III" },
            ProgressionChordDef { semi_offset: 10, quality: 0, beats: 2, roman: "VII" },
        ],
    },
    ProgressionDef {
        id: "neosoul-4321",
        name: "IVmaj7 - III7 - ii7 - Imaj7",
        default_bpm: 84,
        suggested_pattern_id: "strum-neosoul-pocket",
        chords: &[
            ProgressionChordDef { semi_offset: 5, quality: 3, beats: 4, roman: "IVmaj7" },
            ProgressionChordDef { semi_offset: 4, quality: 2, beats: 4, roman: "III7" },
            ProgressionChordDef { semi_offset: 2, quality: 4, beats: 4, roman: "ii7" },
            ProgressionChordDef { semi_offset: 0, quality: 3, beats: 4, roman: "Imaj7" },
        ],
    },
    ProgressionDef {
        id: "folk-1415",
        name: "I - IV - I - V (Folk / Reggae)",
        default_bpm: 96,
        suggested_pattern_id: "strum-carter-scratch",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 5, quality: 0, beats: 4, roman: "IV" },
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
        ],
    },
    ProgressionDef {
        id: "pop-add9-1564",
        name: "Iadd9 - V - vi7 - IVmaj7",
        default_bpm: 88,
        suggested_pattern_id: "pick-waterfall-desc",
        chords: &[
            ProgressionChordDef { semi_offset: 0, quality: 6, beats: 4, roman: "Iadd9" },
            ProgressionChordDef { semi_offset: 7, quality: 0, beats: 4, roman: "V" },
            ProgressionChordDef { semi_offset: 9, quality: 4, beats: 4, roman: "vi7" },
            ProgressionChordDef { semi_offset: 5, quality: 3, beats: 4, roman: "IVmaj7" },
        ],
    },
    ProgressionDef {
        id: "jazz-minor-251",
        name: "ii7 - V7 - i7 (Minor Jazz)",
        default_bpm: 104,
        suggested_pattern_id: "pick-walking-jazz",
        chords: &[
            ProgressionChordDef { semi_offset: 2, quality: 4, beats: 4, roman: "ii7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
            ProgressionChordDef { semi_offset: 0, quality: 4, beats: 4, roman: "i7" },
        ],
    },
    ProgressionDef {
        id: "hawaiian-vamp-251",
        name: "II7 - V7 - I (Hawaiian Vamp)",
        default_bpm: 98,
        suggested_pattern_id: "strum-uke-hawaiian",
        chords: &[
            ProgressionChordDef { semi_offset: 2, quality: 2, beats: 4, roman: "II7" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
            ProgressionChordDef { semi_offset: 0, quality: 0, beats: 4, roman: "I" },
            ProgressionChordDef { semi_offset: 7, quality: 2, beats: 4, roman: "V7" },
        ],
    },
];

pub const PRACTICE_PRESETS: &[PracticePresetDef] = &[
    PracticePresetDef {
        id: "beginner-open-guitar",
        name: "Beginner Open Chords",
        instrument_preset_id: "guitar-standard",
        level: "Beginner",
        min_bpm: 60,
        target_bpm: 90,
        steps: &[
            PracticePresetStepDef { id: "g-open-1", title: "C - G Changes", pattern_id: "strum-folk-basic", chords: &[(0, 0), (7, 0)], start_bpm: 60, target_bpm: 84, beats_per_chord: 4 },
            PracticePresetStepDef { id: "g-open-2", title: "Em - Am - D", pattern_id: "strum-folk-basic", chords: &[(4, 1), (9, 1), (2, 0)], start_bpm: 64, target_bpm: 88, beats_per_chord: 4 },
            PracticePresetStepDef { id: "g-open-3", title: "Island Strum Flow", pattern_id: "strum-folk-island", chords: &[(0, 0), (7, 0), (9, 1), (2, 0)], start_bpm: 68, target_bpm: 90, beats_per_chord: 4 },
        ],
    },
    PracticePresetDef {
        id: "pop-four-guitar",
        name: "Pop Progression Fluency",
        instrument_preset_id: "guitar-standard",
        level: "Beginner",
        min_bpm: 72,
        target_bpm: 104,
        steps: &[
            PracticePresetStepDef { id: "g-pop-1", title: "C - G - Am - F (Easy)", pattern_id: "strum-folk-island", chords: &[(0, 0), (7, 0), (9, 1), (5, 0)], start_bpm: 72, target_bpm: 92, beats_per_chord: 4 },
            PracticePresetStepDef { id: "g-pop-2", title: "Pop 8th Chuck Drive", pattern_id: "strum-pop-8", chords: &[(0, 0), (7, 0), (9, 1), (5, 0)], start_bpm: 80, target_bpm: 104, beats_per_chord: 4 },
        ],
    },
    PracticePresetDef {
        id: "barre-foundations-guitar",
        name: "Barre Foundations",
        instrument_preset_id: "guitar-standard",
        level: "Intermediate",
        min_bpm: 56,
        target_bpm: 84,
        steps: &[
            PracticePresetStepDef { id: "g-bar-1", title: "F - C Transitions", pattern_id: "strum-folk-basic", chords: &[(5, 0), (0, 0)], start_bpm: 56, target_bpm: 76, beats_per_chord: 4 },
            PracticePresetStepDef { id: "g-bar-2", title: "Bm - Gm - B - C#m", pattern_id: "strum-rock-drive", chords: &[(11, 1), (7, 1), (11, 0), (1, 1)], start_bpm: 60, target_bpm: 84, beats_per_chord: 4 },
        ],
    },
    PracticePresetDef {
        id: "fingerpicking-essentials",
        name: "Fingerpicking Essentials",
        instrument_preset_id: "guitar-standard",
        level: "Intermediate",
        min_bpm: 56,
        target_bpm: 88,
        steps: &[
            PracticePresetStepDef { id: "g-pick-1", title: "Classical p-i-m-a", pattern_id: "pick-classical-pima", chords: &[(0, 0), (9, 1), (4, 1), (7, 0)], start_bpm: 56, target_bpm: 76, beats_per_chord: 4 },
            PracticePresetStepDef { id: "g-pick-2", title: "Pop Arpeggio 5323", pattern_id: "pick-pop-arpeggio", chords: &[(0, 0), (7, 0), (9, 1), (2, 1)], start_bpm: 62, target_bpm: 82, beats_per_chord: 4 },
            PracticePresetStepDef { id: "g-pick-3", title: "Classic Travis Picking", pattern_id: "pick-travis", chords: &[(0, 0), (7, 0), (9, 1), (4, 1)], start_bpm: 66, target_bpm: 88, beats_per_chord: 4 },
        ],
    },
    PracticePresetDef {
        id: "ukulele-beginner-open",
        name: "Ukulele First Chords",
        instrument_preset_id: "ukulele-standard",
        level: "Beginner",
        min_bpm: 70,
        target_bpm: 104,
        steps: &[
            PracticePresetStepDef { id: "u-open-1", title: "C - Am - F - G", pattern_id: "strum-folk-basic", chords: &[(0, 0), (9, 1), (5, 0), (7, 0)], start_bpm: 70, target_bpm: 92, beats_per_chord: 4 },
            PracticePresetStepDef { id: "u-open-2", title: "Island Strum C-G-Am-F", pattern_id: "strum-folk-island", chords: &[(0, 0), (7, 0), (9, 1), (5, 0)], start_bpm: 80, target_bpm: 104, beats_per_chord: 4 },
        ],
    },
    PracticePresetDef {
        id: "ukulele-island-grooves",
        name: "Ukulele Island Grooves",
        instrument_preset_id: "ukulele-standard",
        level: "Intermediate",
        min_bpm: 80,
        target_bpm: 116,
        steps: &[
            PracticePresetStepDef { id: "u-isl-1", title: "Island Chuck", pattern_id: "strum-uke-island-chuck", chords: &[(0, 0), (7, 2), (9, 1), (5, 0)], start_bpm: 80, target_bpm: 104, beats_per_chord: 4 },
            PracticePresetStepDef { id: "u-isl-2", title: "Reggae Skank", pattern_id: "strum-reggae-skank", chords: &[(0, 0), (2, 1), (4, 2), (5, 0)], start_bpm: 82, target_bpm: 108, beats_per_chord: 4 },
            PracticePresetStepDef { id: "u-isl-3", title: "T-I-M-A Bright Roll", pattern_id: "pick-uke-cima", chords: &[(0, 0), (7, 2), (9, 1), (5, 0)], start_bpm: 86, target_bpm: 116, beats_per_chord: 4 },
        ],
    },
    PracticePresetDef {
        id: "ukulele-low-g-fingerstyle",
        name: "Ukulele Low-G Fingerstyle",
        instrument_preset_id: "ukulele-low-g",
        level: "Intermediate",
        min_bpm: 68,
        target_bpm: 96,
        steps: &[
            PracticePresetStepDef { id: "u-lg-1", title: "Alternating Bass Folk", pattern_id: "pick-folk-alt-bass", chords: &[(0, 0), (9, 1), (5, 0), (7, 0)], start_bpm: 68, target_bpm: 88, beats_per_chord: 4 },
            PracticePresetStepDef { id: "u-lg-2", title: "Low-G Bossa Groove", pattern_id: "pick-bossa", chords: &[(0, 0), (4, 1), (2, 1), (7, 0)], start_bpm: 74, target_bpm: 96, beats_per_chord: 4 },
        ],
    },
];

/// Serialize progressions + practice presets into a single compact JSON string (zero external deps).
pub fn progressions_and_presets_json() -> String {
    let mut s = String::with_capacity(8192);
    s.push_str("{\"progressions\":[");
    for (pi, p) in PROGRESSIONS.iter().enumerate() {
        if pi > 0 { s.push(','); }
        s.push_str(&format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"default_bpm\":{},\"suggested_pattern_id\":\"{}\",\"chords\":[",
            p.id, p.name, p.default_bpm, p.suggested_pattern_id
        ));
        for (ci, c) in p.chords.iter().enumerate() {
            if ci > 0 { s.push(','); }
            s.push_str(&format!(
                "{{\"semi_offset\":{},\"quality\":{},\"beats\":{},\"roman\":\"{}\"}}",
                c.semi_offset, c.quality, c.beats, c.roman
            ));
        }
        s.push_str("]}");
    }
    s.push_str("],\"practice_presets\":[");
    for (pi, pr) in PRACTICE_PRESETS.iter().enumerate() {
        if pi > 0 { s.push(','); }
        s.push_str(&format!(
            "{{\"id\":\"{}\",\"name\":\"{}\",\"instrument_preset_id\":\"{}\",\"level\":\"{}\",\"min_bpm\":{},\"target_bpm\":{},\"steps\":[",
            pr.id, pr.name, pr.instrument_preset_id, pr.level, pr.min_bpm, pr.target_bpm
        ));
        for (si, st) in pr.steps.iter().enumerate() {
            if si > 0 { s.push(','); }
            s.push_str(&format!(
                "{{\"id\":\"{}\",\"title\":\"{}\",\"pattern_id\":\"{}\",\"start_bpm\":{},\"target_bpm\":{},\"beats_per_chord\":{},\"chords\":[",
                st.id, st.title, st.pattern_id, st.start_bpm, st.target_bpm, st.beats_per_chord
            ));
            for (ci, &(r, q)) in st.chords.iter().enumerate() {
                if ci > 0 { s.push(','); }
                s.push_str(&format!("{{\"root_pc\":{},\"quality\":{}}}", r, q));
            }
            s.push_str("]}");
        }
        s.push_str("]}");
    }
    s.push_str("]}");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chord_library::{primary_voicing, ChordInstrument, NUM_QUALITIES};
    use crate::pattern_library::find_pattern_index;

    #[test]
    fn progressions_and_presets_reference_valid_patterns() {
        assert_eq!(PROGRESSIONS.len(), 20);
        assert_eq!(PRACTICE_PRESETS.len(), 7);
        assert_eq!(PROGRESSIONS[0].id, "pop-1564");
        assert_eq!(PROGRESSIONS[7].id, "canon-1364");

        for (i, p) in PROGRESSIONS.iter().enumerate() {
            assert!(
                find_pattern_index(p.suggested_pattern_id).is_some(),
                "invalid pattern {} in progression {}",
                p.suggested_pattern_id, p.id
            );
            assert!(!p.chords.is_empty() && p.chords.len() <= 8, "invalid slot count on {}", p.id);
            for c in p.chords {
                assert!(c.semi_offset < 12);
                assert!(c.quality < NUM_QUALITIES, "invalid quality {} on {}", c.quality, p.id);
                // Verify chord library returns playable voicings on both Guitar & Ukulele
                assert!(primary_voicing(ChordInstrument::GuitarStandard, c.semi_offset, c.quality, -1).is_some());
                assert!(primary_voicing(ChordInstrument::UkuleleHighG, c.semi_offset, c.quality, -1).is_some());
            }
            for other in PROGRESSIONS.iter().skip(i + 1) {
                assert_ne!(p.id, other.id, "duplicate progression id {}", p.id);
            }
        }
        for pr in PRACTICE_PRESETS {
            assert!(!pr.steps.is_empty());
            for st in pr.steps {
                assert!(
                    find_pattern_index(st.pattern_id).is_some(),
                    "invalid pattern {} in preset {}",
                    st.pattern_id, pr.id
                );
                assert!(!st.chords.is_empty());
            }
        }
        let j = progressions_and_presets_json();
        assert!(j.contains("pop-1564") && j.contains("hawaiian-vamp-251") && j.contains("ukulele-low-g-fingerstyle"));
    }
}
