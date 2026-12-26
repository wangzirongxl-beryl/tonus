//! Built-in instrument & tuning registry generated 1:1 from `contracts/tunings_seed.json`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    Guitar = 0,
    Bass = 1,
    Ukulele = 2,
    Chromatic = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TuningFamilyRef {
    pub id: &'static str,
    pub name_key: &'static str,
    pub icon: &'static str,
    pub sort_order: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct TuningPresetRef {
    pub id: &'static str,
    pub instrument: Instrument,
    pub instrument_id: &'static str,
    pub family: &'static str,
    pub variant: &'static str,
    pub category: &'static str,
    pub tuning_is_flat: bool,
    pub paired_courses: bool,
    pub headstock_type: &'static str,
    pub open_midis: &'static [i32],
}

pub const TUNING_FAMILIES: &[TuningFamilyRef] = &[
    TuningFamilyRef { id: "guitar", name_key: "instruments.guitar", icon: "guitar", sort_order: 0 },
    TuningFamilyRef { id: "bass", name_key: "instruments.bass", icon: "bass", sort_order: 1 },
    TuningFamilyRef { id: "ukulele", name_key: "instruments.ukulele", icon: "ukulele", sort_order: 2 },
    TuningFamilyRef { id: "violin-family", name_key: "instruments.violinFamily", icon: "violin", sort_order: 3 },
    TuningFamilyRef { id: "banjo", name_key: "instruments.banjo", icon: "banjo", sort_order: 4 },
    TuningFamilyRef { id: "mandolin", name_key: "instruments.mandolin", icon: "mandolin", sort_order: 5 },
    TuningFamilyRef { id: "cavaquinho", name_key: "instruments.cavaquinho", icon: "cavaquinho", sort_order: 6 },
    TuningFamilyRef { id: "balalaika", name_key: "instruments.balalaika", icon: "balalaika", sort_order: 7 },
    TuningFamilyRef { id: "custom", name_key: "instruments.custom", icon: "sliders", sort_order: 8 },
    TuningFamilyRef { id: "chromatic", name_key: "instruments.chromatic", icon: "chromatic", sort_order: 9 },
];

pub const TUNING_PRESETS: &[TuningPresetRef] = &[
    TuningPresetRef { id: "guitar-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-drop-d", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-drop-cs", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[37, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-drop-c", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 43, 48, 53, 57, 62] },
    TuningPresetRef { id: "guitar-drop-b", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[35, 42, 47, 52, 56, 61] },
    TuningPresetRef { id: "guitar-drop-as", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "3x3", open_midis: &[34, 41, 46, 51, 55, 60] },
    TuningPresetRef { id: "guitar-drop-a", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[33, 40, 45, 50, 54, 59] },
    TuningPresetRef { id: "guitar-half-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "3x3", open_midis: &[39, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-full-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 43, 48, 53, 57, 62] },
    TuningPresetRef { id: "guitar-cs-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[37, 42, 47, 52, 56, 61] },
    TuningPresetRef { id: "guitar-c-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 41, 46, 51, 55, 60] },
    TuningPresetRef { id: "guitar-b-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[35, 40, 45, 50, 54, 59] },
    TuningPresetRef { id: "guitar-a-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[33, 38, 43, 48, 52, 57] },
    TuningPresetRef { id: "guitar-open-c", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 43, 48, 55, 60, 64] },
    TuningPresetRef { id: "guitar-open-c2", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 43, 48, 52, 55, 60] },
    TuningPresetRef { id: "guitar-open-d", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 54, 57, 62] },
    TuningPresetRef { id: "guitar-open-dm", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 53, 57, 62] },
    TuningPresetRef { id: "guitar-open-e", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 47, 52, 56, 59, 64] },
    TuningPresetRef { id: "guitar-open-em", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 47, 52, 55, 59, 64] },
    TuningPresetRef { id: "guitar-open-f", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 41, 48, 53, 57, 65] },
    TuningPresetRef { id: "guitar-open-g", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 43, 50, 55, 59, 62] },
    TuningPresetRef { id: "guitar-open-a", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 45, 52, 57, 61, 64] },
    TuningPresetRef { id: "guitar-open-a2", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 45, 49, 52, 57, 64] },
    TuningPresetRef { id: "guitar-open-am", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 45, 52, 57, 60, 64] },
    TuningPresetRef { id: "guitar-dadgad", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 55, 57, 62] },
    TuningPresetRef { id: "guitar-double-drop-d", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 55, 59, 62] },
    TuningPresetRef { id: "guitar-all-fourths", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[40, 45, 50, 55, 60, 65] },
    TuningPresetRef { id: "guitar-new-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 43, 50, 57, 64, 67] },
    TuningPresetRef { id: "guitar-nashville", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[52, 57, 62, 67, 59, 64] },
    TuningPresetRef { id: "guitar-facgce", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[41, 45, 48, 55, 60, 64] },
    TuningPresetRef { id: "guitar-orkney", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "6-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[36, 43, 50, 55, 60, 62] },
    TuningPresetRef { id: "guitar-7-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "7-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[35, 40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-7-drop-a", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "7-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[33, 40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-7-drop-ab", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "7-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "6inline", open_midis: &[32, 39, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-7-drop-g", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "7-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[31, 38, 43, 48, 53, 57, 62] },
    TuningPresetRef { id: "guitar-7-half-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "7-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "6inline", open_midis: &[34, 39, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-7-full-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "7-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[33, 38, 43, 48, 53, 57, 62] },
    TuningPresetRef { id: "guitar-8-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "8-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[30, 35, 40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-8-drop-e", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "8-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[28, 35, 40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-8-drop-eb", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "8-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "6inline", open_midis: &[27, 34, 39, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-8-half-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "8-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "6inline", open_midis: &[29, 34, 39, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-8-e-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "8-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "6inline", open_midis: &[28, 33, 38, 43, 48, 53, 57, 62] },
    TuningPresetRef { id: "guitar-12-standard", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "12-string", category: "standard", tuning_is_flat: false, paired_courses: true, headstock_type: "6x6", open_midis: &[52, 40, 57, 45, 62, 50, 67, 55, 59, 59, 64, 64] },
    TuningPresetRef { id: "guitar-12-half-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "12-string", category: "power", tuning_is_flat: true, paired_courses: true, headstock_type: "6x6", open_midis: &[51, 39, 56, 44, 61, 49, 66, 54, 58, 58, 63, 63] },
    TuningPresetRef { id: "guitar-12-full-step-down", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "12-string", category: "power", tuning_is_flat: false, paired_courses: true, headstock_type: "6x6", open_midis: &[50, 38, 55, 43, 60, 48, 65, 53, 57, 57, 62, 62] },
    TuningPresetRef { id: "guitar-12-drop-d", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "12-string", category: "power", tuning_is_flat: false, paired_courses: true, headstock_type: "6x6", open_midis: &[50, 38, 57, 45, 62, 50, 67, 55, 59, 59, 64, 64] },
    TuningPresetRef { id: "guitar-12-open-g", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "12-string", category: "open", tuning_is_flat: false, paired_courses: true, headstock_type: "6x6", open_midis: &[50, 38, 55, 43, 62, 50, 67, 55, 59, 59, 62, 62] },
    TuningPresetRef { id: "guitar-12-dadgad", instrument: Instrument::Guitar, instrument_id: "guitar", family: "guitar", variant: "12-string", category: "extras", tuning_is_flat: false, paired_courses: true, headstock_type: "6x6", open_midis: &[50, 38, 57, 45, 62, 50, 67, 55, 57, 57, 62, 62] },
    TuningPresetRef { id: "bass-standard", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "4-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "4inline", open_midis: &[28, 33, 38, 43] },
    TuningPresetRef { id: "bass-drop-d", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "4-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "4inline", open_midis: &[26, 33, 38, 43] },
    TuningPresetRef { id: "bass-half-step-down", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "4-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "4inline", open_midis: &[27, 32, 37, 42] },
    TuningPresetRef { id: "bass-full-step-down", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "4-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "4inline", open_midis: &[26, 31, 36, 41] },
    TuningPresetRef { id: "bass-drop-c", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "4-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "4inline", open_midis: &[24, 31, 36, 41] },
    TuningPresetRef { id: "bass-bead", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "4-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "4inline", open_midis: &[23, 28, 33, 38] },
    TuningPresetRef { id: "bass-5-standard", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "5-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "5inline", open_midis: &[23, 28, 33, 38, 43] },
    TuningPresetRef { id: "bass-5-drop-a", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "5-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "5inline", open_midis: &[21, 28, 33, 38, 43] },
    TuningPresetRef { id: "bass-5-half-step-down", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "5-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "5inline", open_midis: &[22, 27, 32, 37, 42] },
    TuningPresetRef { id: "bass-5-full-step-down", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "5-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "5inline", open_midis: &[21, 26, 31, 36, 41] },
    TuningPresetRef { id: "bass-5-tenor-eadgc", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "5-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "5inline", open_midis: &[28, 33, 38, 43, 48] },
    TuningPresetRef { id: "bass-6-standard", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "6-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[23, 28, 33, 38, 43, 48] },
    TuningPresetRef { id: "bass-6-drop-a", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "6-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "3x3", open_midis: &[21, 28, 33, 38, 43, 48] },
    TuningPresetRef { id: "bass-6-half-step-down", instrument: Instrument::Bass, instrument_id: "bass", family: "bass", variant: "6-string", category: "power", tuning_is_flat: true, paired_courses: false, headstock_type: "3x3", open_midis: &[22, 27, 32, 37, 42, 47] },
    TuningPresetRef { id: "ukulele-standard", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[67, 60, 64, 69] },
    TuningPresetRef { id: "ukulele-low-g", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[55, 60, 64, 69] },
    TuningPresetRef { id: "ukulele-baritone", instrument: Instrument::Guitar, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[50, 55, 59, 64] },
    TuningPresetRef { id: "ukulele-d-tuning", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[69, 62, 66, 71] },
    TuningPresetRef { id: "ukulele-canadian", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[57, 62, 66, 71] },
    TuningPresetRef { id: "ukulele-slack-key", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[67, 60, 64, 67] },
    TuningPresetRef { id: "ukulele-half-step-down", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "power", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[66, 59, 63, 68] },
    TuningPresetRef { id: "ukulele-open-c", instrument: Instrument::Ukulele, instrument_id: "ukulele", family: "ukulele", variant: "4-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[67, 60, 64, 72] },
    TuningPresetRef { id: "violin-standard", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[55, 62, 69, 76] },
    TuningPresetRef { id: "violin-cross-a", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[57, 64, 69, 76] },
    TuningPresetRef { id: "violin-cross-g", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[55, 62, 67, 74] },
    TuningPresetRef { id: "violin-cajun", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[53, 60, 67, 74] },
    TuningPresetRef { id: "violin-old-time-d", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[57, 62, 69, 74] },
    TuningPresetRef { id: "violin-open-d", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[50, 62, 69, 74] },
    TuningPresetRef { id: "violin-calico", instrument: Instrument::Ukulele, instrument_id: "violin", family: "violin-family", variant: "violin", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[57, 64, 69, 73] },
    TuningPresetRef { id: "viola-standard", instrument: Instrument::Guitar, instrument_id: "viola", family: "violin-family", variant: "viola", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[48, 55, 62, 69] },
    TuningPresetRef { id: "viola-cross-g", instrument: Instrument::Guitar, instrument_id: "viola", family: "violin-family", variant: "viola", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[48, 55, 62, 67] },
    TuningPresetRef { id: "cello-standard", instrument: Instrument::Guitar, instrument_id: "cello", family: "violin-family", variant: "cello", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[36, 43, 50, 57] },
    TuningPresetRef { id: "cello-drop-g", instrument: Instrument::Guitar, instrument_id: "cello", family: "violin-family", variant: "cello", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[36, 43, 50, 55] },
    TuningPresetRef { id: "cello-solo", instrument: Instrument::Guitar, instrument_id: "cello", family: "violin-family", variant: "cello", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[38, 45, 52, 59] },
    TuningPresetRef { id: "double-bass-standard", instrument: Instrument::Bass, instrument_id: "double_bass", family: "violin-family", variant: "double-bass", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[28, 33, 38, 43] },
    TuningPresetRef { id: "double-bass-5-string", instrument: Instrument::Bass, instrument_id: "double_bass", family: "violin-family", variant: "double-bass", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "3x2", open_midis: &[23, 28, 33, 38, 43] },
    TuningPresetRef { id: "double-bass-solo", instrument: Instrument::Bass, instrument_id: "double_bass", family: "violin-family", variant: "double-bass", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[30, 35, 40, 45] },
    TuningPresetRef { id: "banjo-5-open-g", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "5-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "4x1", open_midis: &[67, 50, 55, 59, 62] },
    TuningPresetRef { id: "banjo-5-double-c", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "5-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "4x1", open_midis: &[67, 48, 55, 60, 62] },
    TuningPresetRef { id: "banjo-5-sawmill", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "5-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "4x1", open_midis: &[67, 50, 55, 60, 62] },
    TuningPresetRef { id: "banjo-5-open-d", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "5-string", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "4x1", open_midis: &[66, 50, 54, 57, 62] },
    TuningPresetRef { id: "banjo-5-c-standard", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "5-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "4x1", open_midis: &[67, 48, 55, 59, 62] },
    TuningPresetRef { id: "banjo-5-g-minor", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "5-string", category: "open", tuning_is_flat: true, paired_courses: false, headstock_type: "4x1", open_midis: &[67, 50, 55, 58, 62] },
    TuningPresetRef { id: "banjo-4-tenor", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "4-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[48, 55, 62, 69] },
    TuningPresetRef { id: "banjo-4-tenor-irish", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "4-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[43, 50, 57, 64] },
    TuningPresetRef { id: "banjo-4-plectrum", instrument: Instrument::Ukulele, instrument_id: "banjo", family: "banjo", variant: "4-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[48, 55, 59, 62] },
    TuningPresetRef { id: "mandolin-standard", instrument: Instrument::Ukulele, instrument_id: "mandolin", family: "mandolin", variant: "4-course", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[55, 62, 69, 76] },
    TuningPresetRef { id: "mandolin-8-standard", instrument: Instrument::Ukulele, instrument_id: "mandolin", family: "mandolin", variant: "8-string", category: "standard", tuning_is_flat: false, paired_courses: true, headstock_type: "4x4", open_midis: &[55, 55, 62, 62, 69, 69, 76, 76] },
    TuningPresetRef { id: "mandolin-gdad", instrument: Instrument::Ukulele, instrument_id: "mandolin", family: "mandolin", variant: "4-course", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[55, 62, 69, 74] },
    TuningPresetRef { id: "mandolin-cross-a", instrument: Instrument::Ukulele, instrument_id: "mandolin", family: "mandolin", variant: "4-course", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[57, 64, 69, 76] },
    TuningPresetRef { id: "mandolin-open-g", instrument: Instrument::Ukulele, instrument_id: "mandolin", family: "mandolin", variant: "4-course", category: "open", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[55, 62, 67, 71] },
    TuningPresetRef { id: "cavaquinho-standard", instrument: Instrument::Ukulele, instrument_id: "cavaquinho", family: "cavaquinho", variant: "4-string", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[62, 67, 71, 74] },
    TuningPresetRef { id: "cavaquinho-alt-g", instrument: Instrument::Ukulele, instrument_id: "cavaquinho", family: "cavaquinho", variant: "4-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[62, 67, 71, 76] },
    TuningPresetRef { id: "cavaquinho-portuguese", instrument: Instrument::Ukulele, instrument_id: "cavaquinho", family: "cavaquinho", variant: "4-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x2", open_midis: &[60, 67, 69, 74] },
    TuningPresetRef { id: "balalaika-prima", instrument: Instrument::Ukulele, instrument_id: "balalaika", family: "balalaika", variant: "3-string", category: "standard", tuning_is_flat: false, paired_courses: true, headstock_type: "2x1", open_midis: &[64, 64, 69] },
    TuningPresetRef { id: "balalaika-prima-alt", instrument: Instrument::Ukulele, instrument_id: "balalaika", family: "balalaika", variant: "3-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x1", open_midis: &[64, 69, 74] },
    TuningPresetRef { id: "balalaika-secunda", instrument: Instrument::Ukulele, instrument_id: "balalaika", family: "balalaika", variant: "3-string", category: "extras", tuning_is_flat: false, paired_courses: true, headstock_type: "2x1", open_midis: &[57, 57, 62] },
    TuningPresetRef { id: "balalaika-alto", instrument: Instrument::Ukulele, instrument_id: "balalaika", family: "balalaika", variant: "3-string", category: "extras", tuning_is_flat: false, paired_courses: true, headstock_type: "2x1", open_midis: &[52, 52, 57] },
    TuningPresetRef { id: "balalaika-bass", instrument: Instrument::Guitar, instrument_id: "balalaika", family: "balalaika", variant: "3-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x1", open_midis: &[40, 45, 50] },
    TuningPresetRef { id: "balalaika-contrabass", instrument: Instrument::Bass, instrument_id: "balalaika", family: "balalaika", variant: "3-string", category: "extras", tuning_is_flat: false, paired_courses: false, headstock_type: "2x1", open_midis: &[28, 33, 38] },
    TuningPresetRef { id: "chromatic", instrument: Instrument::Chromatic, instrument_id: "chromatic", family: "chromatic", variant: "chromatic", category: "standard", tuning_is_flat: false, paired_courses: false, headstock_type: "none", open_midis: &[] },
];

pub fn find_preset(id: &str) -> Option<&'static TuningPresetRef> {
    TUNING_PRESETS.iter().find(|p| p.id == id)
}

pub fn presets_in_family<'a>(family: &'a str) -> impl Iterator<Item = &'static TuningPresetRef> + 'a {
    TUNING_PRESETS.iter().filter(move |p| p.family == family)
}

pub fn dsp_profile_for(instrument_id: &str) -> Instrument {
    match instrument_id {
        "guitar" | "viola" | "cello" => Instrument::Guitar,
        "bass" | "double_bass" => Instrument::Bass,
        "chromatic" => Instrument::Chromatic,
        _ => Instrument::Ukulele,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED_JSON: &str = include_str!("../../../contracts/tunings_seed.json");

    fn extract_str<'a>(obj: &'a str, key: &str) -> Option<&'a str> {
        let needle = format!("\"{key}\": \"");
        let start = obj.find(&needle)? + needle.len();
        let rest = &obj[start..];
        let end = rest.find('"')?;
        Some(&rest[..end])
    }

    fn extract_midis(block: &str) -> Vec<i32> {
        let mut out = Vec::new();
        let mut rest = block;
        while let Some(pos) = rest.find("\"midi\": ") {
            let after = &rest[pos + "\"midi\": ".len()..];
            let end = after
                .find(|c: char| !c.is_ascii_digit() && c != '-')
                .unwrap_or(after.len());
            if let Ok(m) = after[..end].parse::<i32>() {
                out.push(m);
            }
            rest = &after[end..];
        }
        out
    }

    #[test]
    fn registry_matches_tunings_seed_json_without_drift() {
        assert_eq!(TUNING_FAMILIES.len(), 10);
        assert_eq!(TUNING_PRESETS.len(), 109);
        let presets_pos = SEED_JSON.find("\"presets\": [").expect("presets section");
        let tail = &SEED_JSON[presets_pos..];
        let chunks: Vec<&str> = tail.split("\n    {\n").skip(1).collect();
        assert_eq!(chunks.len(), TUNING_PRESETS.len(), "seed preset count drifted");
        for (chunk, pref) in chunks.iter().zip(TUNING_PRESETS.iter()) {
            assert_eq!(extract_str(chunk, "id"), Some(pref.id));
            assert_eq!(extract_str(chunk, "instrument"), Some(pref.instrument_id));
            assert_eq!(extract_str(chunk, "family"), Some(pref.family));
            assert_eq!(extract_str(chunk, "variant"), Some(pref.variant));
            assert_eq!(extract_str(chunk, "category"), Some(pref.category));
            assert_eq!(extract_str(chunk, "headstock_type"), Some(pref.headstock_type));
            let is_flat = extract_str(chunk, "accidental_context") == Some("flats");
            assert_eq!(is_flat, pref.tuning_is_flat, "accidental drift on {}", pref.id);
            let paired = chunk.contains("\"paired_courses\": true");
            assert_eq!(paired, pref.paired_courses, "paired_courses drift on {}", pref.id);
            let dsp = match extract_str(chunk, "dsp_profile") {
                Some("guitar") => Instrument::Guitar,
                Some("bass") => Instrument::Bass,
                Some("ukulele") => Instrument::Ukulele,
                Some("chromatic") => Instrument::Chromatic,
                other => panic!("invalid dsp_profile {other:?} on {}", pref.id),
            };
            assert_eq!(dsp, pref.instrument, "dsp_profile drift on {}", pref.id);
            assert_eq!(extract_midis(chunk), pref.open_midis, "midi drift on {}", pref.id);
        }
    }
}
