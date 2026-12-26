//! Seam 3: Transport owner mutual exclusion, metronome presets/math, tap tempo, and mix levels.

use crate::types::{
    MetroAdvancedParamsOut, MetroParamsOut, MetroPresetDef, MixParamsOut, TransportOwner,
    DEFAULT_GUITAR_VOLUME, DEFAULT_METRO_VOLUME,
};

pub const METRO_PRESETS: &[MetroPresetDef] = &[
    // Standard (4)
    MetroPresetDef { id: "std-4-4", category: "standard", name_key: "presetStd44", name_fallback: "4/4 Standard", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: false },
    MetroPresetDef { id: "std-3-4", category: "standard", name_key: "presetStd34", name_fallback: "3/4 Waltz", time_sig_num: 3, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1], beat_subdivisions: &[1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: false },
    MetroPresetDef { id: "std-2-4", category: "standard", name_key: "presetStd24", name_fallback: "2/4 March", time_sig_num: 2, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1], beat_subdivisions: &[1, 1], beat_sub_masks: &[0x3F, 0x3F], beat_accents: &[2, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: false },
    MetroPresetDef { id: "std-6-8", category: "standard", name_key: "presetStd68", name_fallback: "6/8 Compound", time_sig_num: 6, time_sig_den: 8, compound_6_8: true, bpm_reference: "dotted_quarter", beat_weights: &[3, 3], beat_subdivisions: &[3, 3], beat_sub_masks: &[0x3F, 0x3F], beat_accents: &[2, 1, 1, 3, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: false },
    // Mixed Fills (6)
    MetroPresetDef { id: "mix-44-2223", category: "mixed", name_key: "presetMix44_2223", name_fallback: "4/4 [2-2-2-3] Triplet Turn", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[2, 2, 2, 3], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "mix-44-2233", category: "mixed", name_key: "presetMix44_2233", name_fallback: "4/4 [2-2-3-3] Half-Bar Shift", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[2, 2, 3, 3], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 3, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "mix-44-4443", category: "mixed", name_key: "presetMix44_4443", name_fallback: "4/4 [4-4-4-3] 16th-to-Triplet", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[4, 4, 4, 3], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "mix-44-2232", category: "mixed", name_key: "presetMix44_2232", name_fallback: "4/4 [2-2-3-2] Beat-3 Triplet", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[2, 2, 3, 2], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 3, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "mix-44-3222", category: "mixed", name_key: "presetMix44_3222", name_fallback: "4/4 [3-2-2-2] Opening Triplet", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[3, 2, 2, 2], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "mix-44-4445", category: "mixed", name_key: "presetMix44_4445", name_fallback: "4/4 [4-4-4-5] Quintuplet Ramp", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[4, 4, 4, 5], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    // Odd & Aksak (5)
    MetroPresetDef { id: "odd-54-32", category: "odd", name_key: "presetOdd54_32", name_fallback: "5/4 [3+2] Take Five", time_sig_num: 5, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 3, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "odd-54-23", category: "odd", name_key: "presetOdd54_23", name_fallback: "5/4 [2+3] Asymmetric", time_sig_num: 5, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 3, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "odd-78-223", category: "odd", name_key: "presetOdd78_223", name_fallback: "7/8 [2+2+3] Balkan Aksak", time_sig_num: 7, time_sig_den: 8, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[2, 2, 3], beat_subdivisions: &[2, 2, 3], beat_sub_masks: &[0x3F, 0x3F, 0x3F], beat_accents: &[2, 3, 3], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "odd-78-322", category: "odd", name_key: "presetOdd78_322", name_fallback: "7/8 [3+2+2] Balkan Aksak", time_sig_num: 7, time_sig_den: 8, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[3, 2, 2], beat_subdivisions: &[3, 2, 2], beat_sub_masks: &[0x3F, 0x3F, 0x3F], beat_accents: &[2, 3, 3], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "odd-98-2223", category: "odd", name_key: "presetOdd98_2223", name_fallback: "9/8 [2+2+2+3] Blue Rondo", time_sig_num: 9, time_sig_den: 8, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[2, 2, 2, 3], beat_subdivisions: &[2, 2, 2, 3], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 3, 3, 3], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    // Polyrhythm (3)
    MetroPresetDef { id: "poly-3-2", category: "poly", name_key: "presetPoly32", name_fallback: "3:2 Hemiola", time_sig_num: 2, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1], beat_subdivisions: &[1, 1], beat_sub_masks: &[0x3F, 0x3F], beat_accents: &[2, 1], sub_accent_level: 0, poly_enabled: true, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "poly-4-3", category: "poly", name_key: "presetPoly43", name_fallback: "4:3 Cross-Rhythm", time_sig_num: 3, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1], beat_subdivisions: &[1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1], sub_accent_level: 0, poly_enabled: true, poly_pulses: 4, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "poly-5-4", category: "poly", name_key: "presetPoly54", name_fallback: "5:4 Cross-Rhythm", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: true, poly_pulses: 5, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    // Pocket & Gap (4)
    MetroPresetDef { id: "pocket-backbeat", category: "pocket", name_key: "presetPocketBackbeat", name_fallback: "4/4 Backbeat (2 & 4)", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[0, 2, 0, 2], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "pocket-offbeat-and", category: "pocket", name_key: "presetPocketOffbeatAnd", name_fallback: "4/4 Off-beat \"&\"", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[2, 2, 2, 2], beat_sub_masks: &[0b10, 0b10, 0b10, 0b10], beat_accents: &[2, 1, 1, 1], sub_accent_level: 1, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 0, gap_mute_bars: 0, uses_advanced_engine: true },
    MetroPresetDef { id: "gap-3-1", category: "pocket", name_key: "presetGap31", name_fallback: "Gap 3 Play / 1 Mute", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 3, gap_mute_bars: 1, uses_advanced_engine: true },
    MetroPresetDef { id: "gap-2-2", category: "pocket", name_key: "presetGap22", name_fallback: "Gap 2 Play / 2 Mute", time_sig_num: 4, time_sig_den: 4, compound_6_8: false, bpm_reference: "quarter", beat_weights: &[1, 1, 1, 1], beat_subdivisions: &[1, 1, 1, 1], beat_sub_masks: &[0x3F, 0x3F, 0x3F, 0x3F], beat_accents: &[2, 1, 1, 1], sub_accent_level: 0, poly_enabled: false, poly_pulses: 3, poly_span_beats: 0, poly_voice: 3, gap_play_bars: 2, gap_mute_bars: 2, uses_advanced_engine: true },
];

pub fn find_metro_preset(id: &str) -> Option<&'static MetroPresetDef> {
    METRO_PRESETS.iter().find(|p| p.id == id)
}

#[derive(Clone, Debug)]
pub struct TransportMetroState {
    pub bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub compound_6_8: bool,
    pub bpm_reference: String,
    pub subdivision: u8,
    pub metro_voice: u8,
    pub swing_bps: u16,
    pub accents: Vec<u8>,
    pub trainer_enabled: bool,
    pub trainer_target_bpm: f64,
    pub trainer_step_bpm: f64,
    pub trainer_bars_per_step: u8,
    pub rhythm_preset_id: String,
    pub metro_advanced_enabled: bool,
    pub beat_weights: Vec<u8>,
    pub beat_subdivisions: Vec<u8>,
    pub beat_sub_masks: Vec<u8>,
    pub sub_accent_level: u8,
    pub poly_enabled: bool,
    pub poly_pulses: u8,
    pub poly_span_beats: u8,
    pub poly_voice: u8,
    pub gap_play_bars: u8,
    pub gap_mute_bars: u8,
    pub metro_is_gap_bar: bool,
    pub metro_running: bool,
    pub is_editing_bpm: bool,
    pub metro_beat_index: usize,
    pub metro_sub_index: usize,
    pub metro_bar_count: u64,
    pub metro_phase_q16: u16,
    pub metro_volume: f64,
    pub practice_guitar_volume: f64,
    pub last_non_zero_metro_volume: f64,
    pub last_non_zero_guitar_volume: f64,
    pub transport_owner: TransportOwner,
    pub tap_timestamps: Vec<f64>,
}

impl Default for TransportMetroState {
    fn default() -> Self {
        Self {
            bpm: 100.0,
            time_sig_num: 4,
            time_sig_den: 4,
            compound_6_8: false,
            bpm_reference: "quarter".to_string(),
            subdivision: 1,
            metro_voice: 0,
            swing_bps: 5000,
            accents: vec![2, 1, 1, 1],
            trainer_enabled: false,
            trainer_target_bpm: 140.0,
            trainer_step_bpm: 2.0,
            trainer_bars_per_step: 4,
            rhythm_preset_id: "std-4-4".to_string(),
            metro_advanced_enabled: false,
            beat_weights: vec![1, 1, 1, 1],
            beat_subdivisions: vec![1, 1, 1, 1],
            beat_sub_masks: vec![0x3F, 0x3F, 0x3F, 0x3F],
            sub_accent_level: 0,
            poly_enabled: false,
            poly_pulses: 3,
            poly_span_beats: 0,
            poly_voice: 3,
            gap_play_bars: 0,
            gap_mute_bars: 0,
            metro_is_gap_bar: false,
            metro_running: false,
            is_editing_bpm: false,
            metro_beat_index: 0,
            metro_sub_index: 0,
            metro_bar_count: 1,
            metro_phase_q16: 0,
            metro_volume: DEFAULT_METRO_VOLUME,
            practice_guitar_volume: DEFAULT_GUITAR_VOLUME,
            last_non_zero_metro_volume: DEFAULT_METRO_VOLUME,
            last_non_zero_guitar_volume: DEFAULT_GUITAR_VOLUME,
            transport_owner: TransportOwner::None,
            tap_timestamps: Vec::new(),
        }
    }
}

impl TransportMetroState {
    pub fn is_compound_dotted_quarter(&self) -> bool {
        (self.time_sig_num == 6 || self.time_sig_num == 12)
            && self.time_sig_den == 8
            && self.compound_6_8
            && self.bpm_reference == "dotted_quarter"
    }

    pub fn effective_subdivision(&self) -> u8 {
        if self.is_compound_dotted_quarter() {
            3
        } else {
            self.subdivision.clamp(1, 4)
        }
    }

    pub fn is_swing_enabled(&self) -> bool {
        let eff = self.effective_subdivision();
        !self.is_compound_dotted_quarter() && (eff == 2 || eff == 4)
    }

    pub fn active_metro_beat_count(&self) -> usize {
        if self.metro_advanced_enabled {
            self.beat_subdivisions.len().max(self.beat_weights.len()).clamp(1, 16)
        } else if self.is_compound_dotted_quarter() {
            2
        } else {
            (self.time_sig_num as usize).clamp(1, 16)
        }
    }

    pub fn accent_slot(&self, beat_index: usize) -> usize {
        if self.is_compound_dotted_quarter() {
            beat_index * 3
        } else {
            beat_index
        }
    }

    pub fn cycle_accent(&mut self, beat_index: usize) -> bool {
        let slot = self.accent_slot(beat_index);
        if slot >= 16 {
            return false;
        }
        if self.accents.len() <= slot {
            self.accents.resize(slot + 1, 1);
        }
        let cur = self.accents[slot];
        self.accents[slot] = match cur {
            2 | 3 => 1,
            1 => 0,
            _ => 2,
        };
        true
    }

    pub fn ensure_advanced_beat_arrays(&mut self, count: Option<usize>) {
        let target = count.unwrap_or_else(|| self.active_metro_beat_count()).clamp(1, 16);
        self.beat_weights.resize(target, 1);
        let fill_sub = self.subdivision.clamp(1, 6);
        self.beat_subdivisions.resize(target, fill_sub);
        self.beat_sub_masks.resize(target, 0x3F);
        while self.accents.len() < target {
            self.accents.push(if self.accents.is_empty() { 2 } else { 1 });
        }
        if self.metro_advanced_enabled && self.accents.len() > target {
            self.accents.truncate(target);
        }
    }

    pub fn apply_metro_preset_id(&mut self, id: &str) -> bool {
        let Some(p) = find_metro_preset(id) else {
            return false;
        };
        self.rhythm_preset_id = p.id.to_string();
        self.time_sig_num = p.time_sig_num;
        self.time_sig_den = p.time_sig_den;
        self.compound_6_8 = p.compound_6_8;
        self.bpm_reference = p.bpm_reference.to_string();
        self.beat_weights = p.beat_weights.to_vec();
        self.beat_subdivisions = p.beat_subdivisions.to_vec();
        self.beat_sub_masks = p.beat_sub_masks.to_vec();
        self.accents = p.beat_accents.to_vec();
        self.subdivision = p.beat_subdivisions.first().copied().unwrap_or(1).clamp(1, 4);
        self.sub_accent_level = p.sub_accent_level;
        self.poly_enabled = p.poly_enabled;
        self.poly_pulses = p.poly_pulses;
        self.poly_span_beats = p.poly_span_beats;
        self.poly_voice = p.poly_voice;
        self.gap_play_bars = p.gap_play_bars;
        self.gap_mute_bars = p.gap_mute_bars;
        self.metro_advanced_enabled = p.uses_advanced_engine;
        self.metro_is_gap_bar = false;
        true
    }

    pub fn set_beat_subdivision(&mut self, index: usize, value: u8) -> bool {
        let clamped = value.clamp(1, 6);
        self.ensure_advanced_beat_arrays(None);
        if index >= self.beat_subdivisions.len() {
            return false;
        }
        self.metro_advanced_enabled = true;
        self.beat_subdivisions[index] = clamped;
        let active_mask = (1u8 << clamped) - 1;
        if index < self.beat_sub_masks.len() && (self.beat_sub_masks[index] & active_mask) == 0 {
            self.beat_sub_masks[index] = 0x3F;
        }
        true
    }

    pub fn toggle_beat_sub_slot(&mut self, beat_index: usize, slot_index: usize) -> bool {
        self.ensure_advanced_beat_arrays(None);
        if beat_index >= self.beat_sub_masks.len() || slot_index >= 6 {
            return false;
        }
        self.metro_advanced_enabled = true;
        self.beat_sub_masks[beat_index] ^= 1u8 << (slot_index as u8);
        true
    }

    pub fn set_standard_signature(&mut self, num: u8, den: u8) {
        self.time_sig_num = num;
        self.time_sig_den = den;
        let is_68 = num == 6 && den == 8;
        self.compound_6_8 = is_68;
        self.bpm_reference = if is_68 {
            "dotted_quarter".to_string()
        } else {
            "quarter".to_string()
        };
        self.accents = (0..num as usize)
            .map(|i| {
                if i == 0 || (is_68 && i == 3) {
                    2
                } else {
                    1
                }
            })
            .collect();
        self.beat_weights = if is_68 {
            vec![3, 3]
        } else {
            vec![1; num as usize]
        };
        let base_sub = self.subdivision.clamp(1, 6);
        self.beat_subdivisions = if is_68 {
            vec![3, 3]
        } else {
            vec![base_sub; num as usize]
        };
        self.beat_sub_masks = vec![0x3F; self.beat_subdivisions.len()];
        self.metro_advanced_enabled = self.poly_enabled
            || (self.gap_play_bars > 0 && self.gap_mute_bars > 0)
            || self.sub_accent_level > 0;
        self.rhythm_preset_id = format!("std-{num}-{den}");
    }

    pub fn metro_pattern_badge_text(&self) -> String {
        let mut base = format!("{}/{}", self.time_sig_num, self.time_sig_den);
        let n = self.active_metro_beat_count();
        if self.metro_advanced_enabled {
            let subs: Vec<u8> = (0..n)
                .map(|i| self.beat_subdivisions.get(i).copied().unwrap_or(1))
                .collect();
            let weights: Vec<u8> = (0..n)
                .map(|i| self.beat_weights.get(i).copied().unwrap_or(1))
                .collect();
            let weights_vary = weights.iter().any(|&w| w != weights[0]);
            let subs_vary = subs.iter().any(|&s| s != subs[0]);
            if weights_vary {
                let s = weights.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("+");
                base.push_str(&format!(" [{s}]"));
            } else if subs_vary {
                let s = subs.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("-");
                base.push_str(&format!(" [{s}]"));
            }
        } else if self.compound_6_8 && self.time_sig_num == 6 {
            base.push_str(" [3+3]");
        }
        if self.poly_enabled {
            base.push_str(&format!(" · {}:{}", self.poly_pulses, n));
        }
        if self.gap_play_bars > 0 && self.gap_mute_bars > 0 {
            base.push_str(&format!(" · {}+{}", self.gap_play_bars, self.gap_mute_bars));
        }
        base
    }

    pub fn tap_tempo(&mut self, now_s: f64) -> Option<f64> {
        if let Some(&last) = self.tap_timestamps.last() {
            let dt = now_s - last;
            if dt >= 3.0 || dt < 0.0 {
                self.tap_timestamps.clear();
            } else if dt <= (1.0 / 6.0) {
                return None;
            }
        }
        self.tap_timestamps.push(now_s);
        if self.tap_timestamps.len() > 8 {
            let drop_n = self.tap_timestamps.len() - 8;
            self.tap_timestamps.drain(0..drop_n);
        }
        if self.tap_timestamps.len() < 2 {
            return None;
        }
        let mut sum = 0.0;
        let mut cnt = 0usize;
        for w in self.tap_timestamps.windows(2) {
            let dt = w[1] - w[0];
            if dt > (1.0 / 6.0) && dt < 3.0 {
                sum += dt;
                cnt += 1;
            }
        }
        if cnt == 0 {
            return None;
        }
        let avg = sum / cnt as f64;
        let next = (60.0 / avg).round().clamp(20.0, 300.0);
        self.bpm = next;
        Some(next)
    }

    pub fn set_metro_volume(&mut self, value: f64) {
        let clamped = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            DEFAULT_METRO_VOLUME
        };
        self.metro_volume = clamped;
        if clamped > 0.01 {
            self.last_non_zero_metro_volume = clamped;
        }
    }

    pub fn set_practice_guitar_volume(&mut self, value: f64) {
        let clamped = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            DEFAULT_GUITAR_VOLUME
        };
        self.practice_guitar_volume = clamped;
        if clamped > 0.01 {
            self.last_non_zero_guitar_volume = clamped;
        }
    }

    pub fn toggle_metro_mute(&mut self) {
        if self.metro_volume > 0.01 {
            self.last_non_zero_metro_volume = self.metro_volume;
            self.set_metro_volume(0.0);
        } else {
            let restore = self.last_non_zero_metro_volume.max(0.25);
            self.set_metro_volume(restore);
        }
    }

    pub fn toggle_guitar_mute(&mut self) {
        if self.practice_guitar_volume > 0.01 {
            self.last_non_zero_guitar_volume = self.practice_guitar_volume;
            self.set_practice_guitar_volume(0.0);
        } else {
            let restore = self.last_non_zero_guitar_volume.max(0.35);
            self.set_practice_guitar_volume(restore);
        }
    }

    pub fn apply_polled_bpm(&mut self, milli: u32, trainer_playing: bool) {
        if self.metro_running && !trainer_playing && !self.is_editing_bpm && milli >= 20_000 {
            self.bpm = (milli as f64) / 1000.0;
        }
    }

    pub fn mix_params(&self) -> MixParamsOut {
        MixParamsOut {
            guitar_gain: self.practice_guitar_volume.clamp(0.0, 1.0) as f32,
            metro_gain: self.metro_volume.clamp(0.0, 1.0) as f32,
            chime_gain: 1.0,
        }
    }

    pub fn metro_params(&self) -> MetroParamsOut {
        MetroParamsOut {
            bpm_milli: (self.bpm * 1000.0).round() as u32,
            time_sig_num: self.time_sig_num,
            time_sig_den: self.time_sig_den,
            compound_6_8: self.compound_6_8,
            bpm_reference: self.bpm_reference.clone(),
            subdivision: self.subdivision,
            voice: self.metro_voice,
            swing_bps: self.swing_bps,
            accents: self.accents.clone(),
            trainer_enabled: self.trainer_enabled,
            trainer_bars_per_step: self.trainer_bars_per_step,
            trainer_target_bpm_milli: (self.trainer_target_bpm * 1000.0).round() as u32,
            trainer_step_bpm_milli: (self.trainer_step_bpm * 1000.0).round() as u32,
        }
    }

    pub fn metro_advanced_params(&self) -> MetroAdvancedParamsOut {
        let count = self.active_metro_beat_count();
        let mut w = [1u8; 16];
        let mut s = [1u8; 16];
        let mut m = [0x3Fu8; 16];
        let mut a = [1u8; 16];
        for i in 0..16 {
            w[i] = self.beat_weights.get(i).copied().unwrap_or(1).clamp(1, 8);
            s[i] = self
                .beat_subdivisions
                .get(i)
                .copied()
                .unwrap_or_else(|| self.subdivision.clamp(1, 6))
                .clamp(1, 6);
            m[i] = self.beat_sub_masks.get(i).copied().unwrap_or(0x3F) & 0x3F;
            a[i] = self
                .accents
                .get(i)
                .copied()
                .unwrap_or(if i == 0 { 2 } else { 1 })
                .min(3);
        }
        MetroAdvancedParamsOut {
            enabled: self.metro_advanced_enabled,
            beat_count: count as u8,
            sub_accent_level: self.sub_accent_level.min(1),
            poly_enabled: self.poly_enabled,
            poly_pulses: self.poly_pulses.clamp(1, 12),
            poly_span_beats: self.poly_span_beats.min(16),
            poly_voice: self.poly_voice.min(3),
            gap_play_bars: self.gap_play_bars.min(16),
            gap_mute_bars: self.gap_mute_bars.min(8),
            beat_weights: w,
            beat_subdivisions: s,
            beat_sub_masks: m,
            beat_accents: a,
        }
    }
}
