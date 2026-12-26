//! `schema_version = 1` validation, fail-closed checks, and lossless `v0 -> v1` migration.
//! Boundary predicates mirror the proved Rattle `music_theory` contract.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const CURRENT_SCHEMA_VERSION: u64 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    SchemaInvalid(String),
    SchemaUnsupported(u64),
    Io(String),
}

/// Proved Rattle contract (`INV_STORE_MIGRATION_LOSSLESS_AND_SAFE`).
/// Returns: 0 = OK_MIGRATED_V0_TO_V1, 1 = OK_ALREADY_V1_IDEMPOTENT,
///          2 = ERR_SCHEMA_INVALID, 3 = ERR_SCHEMA_UNSUPPORTED.
#[inline]
pub fn store_migrate_status(schema_version: u64, json_valid: bool) -> u64 {
    if !json_valid { return 2; }
    if schema_version > 1 { return 3; }
    if schema_version == 1 { 1 } else { 0 }
}

/// Proved Rattle contract (`INV_STORE_MIGRATION_LOSSLESS_AND_SAFE`).
#[inline]
pub fn clamp_bpm_milli(bpm_milli: u64) -> u64 {
    bpm_milli.clamp(20_000, 300_000)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TunerSettingsV1 {
    pub a4_hz: f64,
    pub temperament: String,
    pub accidental_pref: String,
    pub tolerance_cents: f64,
    pub noise_gate_rms: f64,
    pub sound_enabled: bool,
    pub chime_blank_ms: u32,
    pub haptics_enabled: bool,
    pub auto_mode: bool,
    #[serde(default)]
    pub capo_fret: u8,
    #[serde(default)]
    pub guitar_volume: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MetroSettingsV1 {
    pub bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub compound_6_8: bool,
    pub bpm_reference: String,
    pub subdivision: u8,
    pub swing_bps: u16,
    pub voice: String,
    pub accents: Vec<u8>,
    pub trainer_enabled: bool,
    pub trainer_target_bpm: f64,
    pub trainer_step_bpm: f64,
    pub trainer_bars_per_step: u8,
    #[serde(default)]
    pub rhythm_preset_id: Option<String>,
    #[serde(default)]
    pub beat_weights: Option<Vec<u8>>,
    #[serde(default)]
    pub beat_subdivisions: Option<Vec<u8>>,
    #[serde(default)]
    pub beat_sub_masks: Option<Vec<u8>>,
    #[serde(default)]
    pub sub_accent_level: Option<u8>,
    #[serde(default)]
    pub poly_enabled: Option<bool>,
    #[serde(default)]
    pub poly_pulses: Option<u8>,
    #[serde(default)]
    pub poly_span_beats: Option<u8>,
    #[serde(default)]
    pub poly_voice: Option<u8>,
    #[serde(default)]
    pub gap_play_bars: Option<u8>,
    #[serde(default)]
    pub gap_mute_bars: Option<u8>,
    #[serde(default)]
    pub metro_volume: Option<f32>,
    #[serde(default)]
    pub guitar_volume: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct PresetProgressV1 {
    #[serde(default)]
    pub completed_steps: Vec<String>,
    #[serde(default)]
    pub best_bpm: f64,
    #[serde(default)]
    pub last_practiced_unix_s: u64,
    #[serde(default)]
    pub mastery_pct: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct TrainerProgressV1 {
    #[serde(default)]
    pub preset_progress: BTreeMap<String, PresetProgressV1>,
    #[serde(default)]
    pub pattern_best_bpm: BTreeMap<String, f64>,
    #[serde(default)]
    pub chord_pair_best_bpm: BTreeMap<String, f64>,
    #[serde(default)]
    pub streak_days: u32,
    #[serde(default)]
    pub last_session_day: String,
    #[serde(default)]
    pub total_practice_s: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TonusStateV1 {
    pub schema_version: u64,
    pub language: String,
    pub theme: String,
    pub headstock_style: String,
    pub string_material: String,
    #[serde(default)]
    pub left_handed: bool,
    pub preset_id: String,
    pub input_device_label: Option<String>,
    pub tuner: TunerSettingsV1,
    pub metronome: MetroSettingsV1,
    #[serde(default)]
    pub tuned_strings: BTreeMap<String, bool>,
    #[serde(default)]
    pub starred_chords: Vec<String>,
    #[serde(default)]
    pub custom_tunings: Vec<Value>,
    #[serde(default)]
    pub practice_log: Vec<Value>,
    #[serde(default)]
    pub trainer_progress: Option<TrainerProgressV1>,
}

impl Default for TonusStateV1 {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            language: "en".to_string(),
            theme: "emerald".to_string(),
            headstock_style: "acoustic".to_string(),
            string_material: "steel".to_string(),
            left_handed: false,
            preset_id: "guitar-standard".to_string(),
            input_device_label: None,
            tuner: TunerSettingsV1 {
                a4_hz: 440.0,
                temperament: "equal".to_string(),
                accidental_pref: "auto".to_string(),
                tolerance_cents: 4.0,
                noise_gate_rms: 0.0040,
                sound_enabled: true,
                chime_blank_ms: 900,
                haptics_enabled: true,
                auto_mode: true,
                capo_fret: 0,
                guitar_volume: None,
            },
            metronome: MetroSettingsV1 {
                bpm: 100.0,
                time_sig_num: 4,
                time_sig_den: 4,
                compound_6_8: false,
                bpm_reference: "quarter".to_string(),
                subdivision: 1,
                swing_bps: 5000,
                voice: "wood".to_string(),
                accents: vec![2, 1, 1, 1],
                trainer_enabled: false,
                trainer_target_bpm: 140.0,
                trainer_step_bpm: 2.0,
                trainer_bars_per_step: 4,
                rhythm_preset_id: None,
                beat_weights: None,
                beat_subdivisions: None,
                beat_sub_masks: None,
                sub_accent_level: None,
                poly_enabled: None,
                poly_pulses: None,
                poly_span_beats: None,
                poly_voice: None,
                gap_play_bars: None,
                gap_mute_bars: None,
                metro_volume: None,
                guitar_volume: None,
            },
            tuned_strings: BTreeMap::new(),
            starred_chords: Vec::new(),
            custom_tunings: Vec::new(),
            practice_log: Vec::new(),
            trainer_progress: None,
        }
    }
}

pub const SUPPORTED_LANGUAGES: &[&str] = &[
    "en", "zh", "zh-Hant", "ja", "ko", "es", "fr", "de", "it", "pt-BR",
    "ru", "uk", "pl", "nl", "sv", "tr", "ar", "he", "hi", "id", "th", "vi",
];

/// Normalizes persisted/legacy locale codes (e.g. `zh-Hans`, `zh-CN`, `pt`, `iw`, `in`)
/// onto the canonical 22-locale set while keeping `"zh"` as canonical Simplified Chinese.
pub fn normalize_language_code(val: Option<&str>) -> String {
    let Some(raw) = val else {
        return "en".to_string();
    };
    let trimmed = raw.trim().replace('_', "-");
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "zh-hans" | "zh-cn" | "zh-sg" | "zh-hans-cn" | "zh-hans-sg" => return "zh".to_string(),
        "zh-hant" | "zh-tw" | "zh-hk" | "zh-mo" | "zh-hant-tw" | "zh-hant-hk" | "zh-hant-mo" => {
            return "zh-Hant".to_string();
        }
        "pt" | "pt-br" => return "pt-BR".to_string(),
        "iw" => return "he".to_string(),
        "in" => return "id".to_string(),
        _ => {}
    }
    if let Some(&canonical) = SUPPORTED_LANGUAGES.iter().find(|c| c.eq_ignore_ascii_case(&lower)) {
        return canonical.to_string();
    }
    "en".to_string()
}

fn clamp_enum<'a>(val: Option<&str>, allowed: &[&'a str], fallback: &'a str) -> String {
    match val {
        Some(s) if allowed.contains(&s) => s.to_string(),
        _ => fallback.to_string(),
    }
}

fn migrate_flat_obj(obj: &serde_json::Map<String, Value>) -> TonusStateV1 {
    let mut st = TonusStateV1::default();
    st.language = normalize_language_code(
        obj.get("tuner_lang_v1")
            .or_else(|| obj.get("language"))
            .or_else(|| obj.get("lang"))
            .and_then(Value::as_str),
    );
    st.theme = clamp_enum(obj.get("tuner_theme_v1").or_else(|| obj.get("theme")).and_then(Value::as_str), &["emerald", "amber", "paper", "cobalt", "auto"], "emerald");
    st.headstock_style = clamp_enum(obj.get("tuner_headstock_v1").or_else(|| obj.get("headstock_style")).and_then(Value::as_str), &["acoustic", "electric", "classical", "minimal"], "acoustic");
    st.string_material = clamp_enum(obj.get("tuner_string_material_v1").or_else(|| obj.get("string_material")).and_then(Value::as_str), &["steel", "nylon"], "steel");
    if let Some(lh) = obj.get("left_handed").and_then(Value::as_bool) { st.left_handed = lh; }
    if let Some(pid) = obj.get("tuner_preset_id").or_else(|| obj.get("preset_id")).and_then(Value::as_str) {
        if !pid.is_empty() && pid.len() <= 64 { st.preset_id = pid.to_string(); }
    }
    if let Some(lbl) = obj.get("tuner_mic_device_label_v1").or_else(|| obj.get("input_device_label")).and_then(Value::as_str) {
        st.input_device_label = Some(lbl.chars().take(160).collect());
    }
    if let Some(a4) = obj.get("a4Hz").or_else(|| obj.get("a4_hz")).and_then(Value::as_f64) {
        if a4.is_finite() { st.tuner.a4_hz = a4.clamp(415.0, 466.0); }
    }
    if let Some(tol) = obj.get("toleranceCents").or_else(|| obj.get("tolerance_cents")).and_then(Value::as_f64) {
        if tol.is_finite() { st.tuner.tolerance_cents = tol.clamp(0.5, 15.0); }
    }
    if let Some(ng) = obj.get("noiseGateRms").or_else(|| obj.get("noise_gate_rms")).and_then(Value::as_f64) {
        if ng.is_finite() { st.tuner.noise_gate_rms = ng.clamp(0.0001, 0.05); }
    }
    if let Some(se) = obj.get("soundEnabled").or_else(|| obj.get("sound_enabled")).and_then(Value::as_bool) {
        st.tuner.sound_enabled = se;
    }
    if let Some(he) = obj.get("hapticsEnabled").or_else(|| obj.get("haptics_enabled")).and_then(Value::as_bool) {
        st.tuner.haptics_enabled = he;
    }
    if let Some(cf) = obj.get("capo_fret").and_then(Value::as_u64) {
        st.tuner.capo_fret = cf.min(12) as u8;
    }
    if let Some(temp) = obj.get("temperament").and_then(Value::as_str) {
        st.tuner.temperament = clamp_enum(Some(temp), &["equal", "just", "pythagorean", "meantone", "sweetened"], "equal");
    }
    if let Some(acc) = obj.get("accidental_pref").and_then(Value::as_str) {
        st.tuner.accidental_pref = clamp_enum(Some(acc), &["auto", "sharps", "flats"], "auto");
    }
    if let Some(cb) = obj.get("chime_blank_ms").and_then(Value::as_u64) {
        st.tuner.chime_blank_ms = cb.min(1800) as u32;
    }
    if let Some(te) = obj.get("trainer_enabled").and_then(Value::as_bool) {
        st.metronome.trainer_enabled = te;
    }
    if let Some(ts) = obj.get("tuned_strings") {
        match ts {
            Value::Array(arr) => {
                for item in arr {
                    if let Some(k) = item.as_str() {
                        st.tuned_strings.insert(k.to_string(), true);
                    }
                }
            }
            Value::Object(map) => {
                for (k, v) in map {
                    if let Some(b) = v.as_bool() {
                        st.tuned_strings.insert(k.clone(), b);
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(ct) = obj.get("custom_tunings").and_then(Value::as_array) {
        st.custom_tunings = ct.clone();
    }
    if let Some(bpm) = obj.get("tuner_metro_bpm").or_else(|| obj.get("bpm")).and_then(Value::as_f64) {
        if bpm.is_finite() {
            st.metronome.bpm = (clamp_bpm_milli((bpm.max(0.0) * 1000.0).round() as u64) as f64) * 0.001;
        }
    }
    st
}

/// Migrate a spike `v0` JSON document or validate an existing `schema_version = 1` document.
/// Fails closed on invalid JSON (`SchemaInvalid`) or `schema_version > 1` (`SchemaUnsupported`).
pub fn migrate_json_str(in_json: &str) -> Result<TonusStateV1, StoreError> {
    let val: Value = match serde_json::from_str(in_json) {
        Ok(v) => v,
        Err(e) => {
            let _ = store_migrate_status(0, false);
            return Err(StoreError::SchemaInvalid(e.to_string()));
        }
    };
    let obj = val.as_object().ok_or_else(|| StoreError::SchemaInvalid("root must be JSON object".into()))?;
    let ver = match obj.get("schema_version") {
        None => 0u64,
        Some(v) => v.as_u64().ok_or_else(|| StoreError::SchemaInvalid("schema_version must be non-negative integer".into()))?,
    };
    match store_migrate_status(ver, true) {
        2 => Err(StoreError::SchemaInvalid("invalid schema".into())),
        3 => Err(StoreError::SchemaUnsupported(ver)),
        1 => {
            let is_android_flat_v1 = !obj.contains_key("tuner")
                && !obj.contains_key("metronome")
                && !obj.contains_key("starred_chords")
                && !obj.contains_key("practice_log")
                && !obj.contains_key("trainer_progress")
                && (obj.contains_key("dynamic_color")
                    || obj.contains_key("a4_hz")
                    || obj.contains_key("trainer_enabled")
                    || obj.get("custom_tunings").map_or(false, Value::is_array));
            if is_android_flat_v1 {
                return Ok(migrate_flat_obj(obj));
            }
            let mut st: TonusStateV1 = serde_json::from_value(val)
                .map_err(|e| StoreError::SchemaInvalid(e.to_string()))?;
            st.language = normalize_language_code(Some(&st.language));
            st.tuner.a4_hz = st.tuner.a4_hz.clamp(415.0, 466.0);
            st.metronome.bpm = (clamp_bpm_milli((st.metronome.bpm * 1000.0).round() as u64) as f64) * 0.001;
            Ok(st)
        }
        _ => Ok(migrate_flat_obj(obj)),
    }
}
