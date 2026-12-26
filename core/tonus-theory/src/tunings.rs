//! Built-in instrument & tuning registry matching `contracts/tunings_seed.json`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instrument {
    Guitar = 0,
    Bass = 1,
    Ukulele = 2,
    Chromatic = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct TuningPresetRef {
    pub id: &'static str,
    pub instrument: Instrument,
    pub tuning_is_flat: bool,
    pub headstock_type: &'static str,
    pub open_midis: &'static [i32],
}

pub const TUNING_PRESETS: &[TuningPresetRef] = &[
    TuningPresetRef { id: "guitar-standard", instrument: Instrument::Guitar, tuning_is_flat: false, headstock_type: "3x3", open_midis: &[40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-drop-d", instrument: Instrument::Guitar, tuning_is_flat: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-half-step-down", instrument: Instrument::Guitar, tuning_is_flat: true, headstock_type: "3x3", open_midis: &[39, 44, 49, 54, 58, 63] },
    TuningPresetRef { id: "guitar-open-g", instrument: Instrument::Guitar, tuning_is_flat: false, headstock_type: "3x3", open_midis: &[38, 43, 50, 55, 59, 62] },
    TuningPresetRef { id: "guitar-dadgad", instrument: Instrument::Guitar, tuning_is_flat: false, headstock_type: "3x3", open_midis: &[38, 45, 50, 55, 57, 62] },
    TuningPresetRef { id: "guitar-7-standard", instrument: Instrument::Guitar, tuning_is_flat: false, headstock_type: "6inline", open_midis: &[35, 40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "guitar-8-standard", instrument: Instrument::Guitar, tuning_is_flat: false, headstock_type: "6inline", open_midis: &[30, 35, 40, 45, 50, 55, 59, 64] },
    TuningPresetRef { id: "bass-standard", instrument: Instrument::Bass, tuning_is_flat: false, headstock_type: "4inline", open_midis: &[28, 33, 38, 43] },
    TuningPresetRef { id: "bass-5-standard", instrument: Instrument::Bass, tuning_is_flat: false, headstock_type: "5inline", open_midis: &[23, 28, 33, 38, 43] },
    TuningPresetRef { id: "bass-6-standard", instrument: Instrument::Bass, tuning_is_flat: false, headstock_type: "3x3", open_midis: &[23, 28, 33, 38, 43, 48] },
    TuningPresetRef { id: "ukulele-standard", instrument: Instrument::Ukulele, tuning_is_flat: false, headstock_type: "2x2", open_midis: &[67, 60, 64, 69] },
    TuningPresetRef { id: "ukulele-low-g", instrument: Instrument::Ukulele, tuning_is_flat: false, headstock_type: "2x2", open_midis: &[55, 60, 64, 69] },
    TuningPresetRef { id: "chromatic", instrument: Instrument::Chromatic, tuning_is_flat: false, headstock_type: "none", open_midis: &[] },
];

pub fn find_preset(id: &str) -> Option<&'static TuningPresetRef> {
    TUNING_PRESETS.iter().find(|p| p.id == id)
}
