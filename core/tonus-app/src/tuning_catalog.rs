//! Rust-owned tuning catalog, grouping, search, unison partner helper, and validated Custom Tuning CRUD.
//!
//! Keeps `schema_version = 1` strictly additive and prevents oversized platform Store files
//! (`spina.ratchet.json`). All custom tunings are validated individually so a single malformed
//! persisted entry is quarantined with a warning instead of bricking `state_v1.json`.

use crate::types::{LocalizedText, TuningPresetDef, TuningStringDef};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
use tonus_theory::spelling::spell_note;

pub const TUNING_CATALOG_VERSION: u32 = 2;
pub const MAX_CUSTOM_TUNINGS: usize = 64;
pub const MAX_CUSTOM_STRINGS: usize = 12;
pub const MAX_CUSTOM_NAME_LEN: usize = 80;
pub const MAX_CUSTOM_ID_LEN: usize = 64;
pub const MIN_CUSTOM_MIDI: i32 = 12;
pub const MAX_CUSTOM_MIDI: i32 = 108;

pub const VALID_INSTRUMENTS: &[&str] = &[
    "guitar",
    "bass",
    "ukulele",
    "violin",
    "viola",
    "cello",
    "double_bass",
    "banjo",
    "mandolin",
    "cavaquinho",
    "balalaika",
    "chromatic",
];

pub const VALID_DSP_PROFILES: &[&str] = &["guitar", "bass", "ukulele", "chromatic"];

pub const VALID_HEADSTOCK_TYPES: &[&str] = &[
    "3x3", "4inline", "5inline", "6inline", "6x6", "4x4", "3x2", "2x2", "4x1", "2x1", "custom",
    "none",
];

pub const VALID_ACCIDENTALS: &[&str] = &["auto", "sharps", "flats"];
pub const VALID_COURSE_ROLES: &[&str] = &["primary", "octave", "unison"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatalogLoadReport {
    pub valid: Vec<TuningPresetDef>,
    pub quarantined_count: usize,
    pub quarantined_raw: Vec<Value>,
    pub warnings: Vec<String>,
}

pub fn default_dsp_profile(instrument: &str) -> &'static str {
    match instrument {
        "guitar" | "viola" | "cello" => "guitar",
        "bass" | "double_bass" => "bass",
        "chromatic" => "chromatic",
        _ => "ukulele",
    }
}

pub fn default_family(instrument: &str) -> &'static str {
    match instrument {
        "guitar" => "guitar",
        "bass" => "bass",
        "ukulele" => "ukulele",
        "violin" | "viola" | "cello" | "double_bass" => "violin-family",
        "banjo" => "banjo",
        "mandolin" => "mandolin",
        "cavaquinho" => "cavaquinho",
        "balalaika" => "balalaika",
        "chromatic" => "chromatic",
        _ => "custom",
    }
}

pub fn default_headstock_for(instrument: &str, string_count: usize, paired_courses: bool) -> &'static str {
    match (instrument, string_count, paired_courses) {
        (_, 12, true) => "6x6",
        (_, 8, true) => "4x4",
        ("guitar", 6, false) => "3x3",
        ("guitar", 7 | 8, false) => "6inline",
        ("bass", 4, false) => "4inline",
        ("bass", 5, false) => "5inline",
        ("bass", 6, false) => "3x3",
        ("double_bass", 5, false) => "3x2",
        ("banjo", 5, false) => "4x1",
        ("balalaika", 3, _) => "2x1",
        ("ukulele" | "violin" | "viola" | "cello" | "double_bass" | "banjo" | "mandolin" | "cavaquinho", 4, false) => "2x2",
        _ => "custom",
    }
}

pub fn localized_same(name: &str) -> LocalizedText {
    let s = name.to_string();
    LocalizedText {
        zh: s.clone(),
        en: s.clone(),
        ja: s.clone(),
        es: s,
    }
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_CUSTOM_ID_LEN
        && !id.starts_with('.')
        && !id.ends_with('.')
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        let low = ch.to_ascii_lowercase();
        if low.is_ascii_alphanumeric() {
            out.push(low);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 36 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "tuning".to_string()
    } else {
        out
    }
}

fn generate_unique_custom_id(
    name: &str,
    builtin_ids: &BTreeSet<String>,
    existing_ids: &BTreeSet<String>,
    fallback_seq: usize,
) -> String {
    let slug = slugify(name);
    let base = format!("custom-{slug}");
    if is_valid_id(&base) && !builtin_ids.contains(&base) && !existing_ids.contains(&base) {
        return base;
    }
    let mut n = fallback_seq.max(2);
    loop {
        let candidate = format!("custom-{slug}-{n}");
        let trimmed = if candidate.len() > MAX_CUSTOM_ID_LEN {
            format!("custom-{n}")
        } else {
            candidate
        };
        if !builtin_ids.contains(&trimmed) && !existing_ids.contains(&trimmed) {
            return trimmed;
        }
        n += 1;
    }
}

fn default_side_and_pos(index: usize, total: usize, headstock: &str) -> (String, i32) {
    match headstock {
        "4inline" | "5inline" => ("left".to_string(), index as i32),
        "2x1" if total == 3 => match index {
            0 => ("left".to_string(), 0),
            1 => ("left".to_string(), 1),
            _ => ("right".to_string(), 0),
        },
        "4x1" if total == 5 => match index {
            0 => ("left".to_string(), 2),
            1 => ("left".to_string(), 0),
            2 => ("left".to_string(), 1),
            3 => ("right".to_string(), 1),
            _ => ("right".to_string(), 0),
        },
        _ => {
            let left_n = total.div_ceil(2);
            if index < left_n {
                ("left".to_string(), index as i32)
            } else {
                let right_n = total - left_n;
                let rpos = (right_n - 1).saturating_sub(index - left_n);
                ("right".to_string(), rpos as i32)
            }
        }
    }
}

fn default_gauge(index: usize, total: usize) -> i32 {
    let rem = total.saturating_sub(index) as i32;
    rem.clamp(1, 8)
}

fn note_label_for_midi(midi: i32, acc_ctx: &str) -> String {
    let acc_code = match acc_ctx {
        "sharps" => 1,
        "flats" => 2,
        _ => 0,
    };
    let is_flat = acc_ctx == "flats";
    spell_note(midi, acc_code, 0, is_flat).to_string()
}

fn infer_accidental_from_strings(strings: &[TuningStringDef]) -> &'static str {
    if strings.iter().any(|s| s.label.contains('b')) {
        "flats"
    } else {
        "sharps"
    }
}

fn build_short_name(name: &str, strings: &[TuningStringDef]) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() <= 16 {
        return trimmed.to_string();
    }
    if strings.len() <= 6 {
        let notes: String = strings.iter().map(|s| s.label.as_str()).collect();
        if !notes.is_empty() && notes.len() <= 16 {
            return notes;
        }
    }
    trimmed.chars().take(16).collect()
}

fn validate_string_def(s: &TuningStringDef, seen_ids: &mut BTreeSet<String>) -> Result<(), String> {
    if s.id.trim().is_empty() || s.id.len() > 32 {
        return Err(format!("invalid string id '{}'", s.id));
    }
    if !seen_ids.insert(s.id.clone()) {
        return Err(format!("duplicate string id '{}'", s.id));
    }
    if s.label.trim().is_empty() || s.label.len() > 8 {
        return Err(format!("invalid string label '{}'", s.label));
    }
    if !(0..=8).contains(&s.octave) {
        return Err(format!("string '{}' octave {} out of 0..=8", s.id, s.octave));
    }
    if !(MIN_CUSTOM_MIDI..=MAX_CUSTOM_MIDI).contains(&s.midi) {
        return Err(format!("string '{}' midi {} out of 12..=108", s.id, s.midi));
    }
    if s.side != "left" && s.side != "right" {
        return Err(format!("string '{}' invalid side '{}'", s.id, s.side));
    }
    if !(0..=11).contains(&s.position) {
        return Err(format!("string '{}' position {} out of 0..=11", s.id, s.position));
    }
    if !(1..=8).contains(&s.gauge) {
        return Err(format!("string '{}' gauge {} out of 1..=8", s.id, s.gauge));
    }
    if !(1..=12).contains(&s.string_number) {
        return Err(format!("string '{}' string_number {} out of 1..=12", s.id, s.string_number));
    }
    if let Some(cid) = s.course_id {
        if !(1..=6).contains(&cid) {
            return Err(format!("string '{}' course_id {cid} out of 1..=6", s.id));
        }
    }
    if let Some(ref role) = s.course_role {
        if !VALID_COURSE_ROLES.contains(&role.as_str()) {
            return Err(format!("string '{}' invalid course_role '{}'", s.id, role));
        }
    }
    Ok(())
}

/// Strictly parse and validate a persisted `custom_tunings[]` entry matching `contracts/schema_v1.json`.
pub fn parse_persisted_custom_tuning(
    val: &Value,
    builtin_ids: &BTreeSet<String>,
) -> Result<TuningPresetDef, String> {
    let obj = val.as_object().ok_or_else(|| "custom tuning must be JSON object".to_string())?;
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .ok_or_else(|| "missing id".to_string())?;
    if !is_valid_id(id) {
        return Err(format!("invalid custom tuning id '{id}'"));
    }
    if builtin_ids.contains(id) {
        return Err(format!("custom tuning id '{id}' collides with built-in preset"));
    }
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .ok_or_else(|| format!("custom tuning '{id}': missing name"))?;
    if name.is_empty() || name.chars().count() > MAX_CUSTOM_NAME_LEN {
        return Err(format!("custom tuning '{id}': name length must be 1..={MAX_CUSTOM_NAME_LEN}"));
    }
    let instrument = obj
        .get("instrument")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("custom tuning '{id}': missing instrument"))?;
    if !VALID_INSTRUMENTS.contains(&instrument) {
        return Err(format!("custom tuning '{id}': invalid instrument '{instrument}'"));
    }
    let dsp_profile = match obj.get("dsp_profile").and_then(Value::as_str) {
        Some(dp) if VALID_DSP_PROFILES.contains(&dp) => dp.to_string(),
        Some(other) => return Err(format!("custom tuning '{id}': invalid dsp_profile '{other}'")),
        None => default_dsp_profile(instrument).to_string(),
    };
    let raw_strings = obj
        .get("strings")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("custom tuning '{id}': missing strings array"))?;
    if raw_strings.is_empty() || raw_strings.len() > MAX_CUSTOM_STRINGS {
        return Err(format!("custom tuning '{id}': strings count must be 1..={MAX_CUSTOM_STRINGS}"));
    }
    let mut strings = Vec::with_capacity(raw_strings.len());
    let mut seen_ids = BTreeSet::new();
    for item in raw_strings {
        let s: TuningStringDef = serde_json::from_value(item.clone())
            .map_err(|e| format!("custom tuning '{id}': invalid string entry: {e}"))?;
        validate_string_def(&s, &mut seen_ids)?;
        strings.push(s);
    }
    let paired_courses = obj
        .get("paired_courses")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| strings.iter().any(|s| s.course_id.is_some()));
    let headstock_type = match obj.get("headstock_type").and_then(Value::as_str) {
        Some(hs) if VALID_HEADSTOCK_TYPES.contains(&hs) => hs.to_string(),
        Some(other) => return Err(format!("custom tuning '{id}': invalid headstock_type '{other}'")),
        None => default_headstock_for(instrument, strings.len(), paired_courses).to_string(),
    };
    let accidental_context = match obj.get("accidental_context").and_then(Value::as_str) {
        Some(a) if VALID_ACCIDENTALS.contains(&a) => a.to_string(),
        Some(other) => return Err(format!("custom tuning '{id}': invalid accidental_context '{other}'")),
        None => infer_accidental_from_strings(&strings).to_string(),
    };
    let family = obj
        .get("family")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("custom")
        .to_string();
    let variant = obj
        .get("variant")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}-string", strings.len()));
    let category = obj
        .get("category")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("custom")
        .to_string();
    let created_at_unix_s = obj.get("created_at_unix_s").and_then(Value::as_i64).filter(|&t| t >= 0);
    let updated_at_unix_s = obj.get("updated_at_unix_s").and_then(Value::as_i64).filter(|&t| t >= 0);

    Ok(TuningPresetDef {
        id: id.to_string(),
        instrument: instrument.to_string(),
        family,
        variant,
        category,
        dsp_profile,
        string_count: strings.len(),
        paired_courses,
        accidental_context,
        headstock_type,
        name_key: None,
        name: localized_same(name),
        short_name: build_short_name(name, &strings),
        strings,
        is_custom: Some(true),
        created_at_unix_s,
        updated_at_unix_s,
    })
}

/// Validate persisted `custom_tunings[]` entries one-by-one, quarantining malformed items.
pub fn load_custom_tunings(raw_items: &[Value], builtin_ids: &BTreeSet<String>) -> CatalogLoadReport {
    let mut report = CatalogLoadReport::default();
    let mut seen_custom_ids = BTreeSet::new();
    for (idx, item) in raw_items.iter().enumerate() {
        if report.valid.len() >= MAX_CUSTOM_TUNINGS {
            report.quarantined_count += 1;
            report.quarantined_raw.push(item.clone());
            report.warnings.push(format!("custom_tunings[{idx}] exceeded max {MAX_CUSTOM_TUNINGS}; quarantined"));
            continue;
        }
        match parse_persisted_custom_tuning(item, builtin_ids) {
            Ok(parsed) => {
                if !seen_custom_ids.insert(parsed.id.clone()) {
                    report.quarantined_count += 1;
                    report.quarantined_raw.push(item.clone());
                    report.warnings.push(format!("custom_tunings[{idx}] duplicate id '{}'; quarantined", parsed.id));
                    continue;
                }
                report.valid.push(parsed);
            }
            Err(err) => {
                report.quarantined_count += 1;
                report.quarantined_raw.push(item.clone());
                report.warnings.push(format!("custom_tunings[{idx}] quarantined: {err}"));
            }
        }
    }
    report
}

/// Serialize a custom tuning to strict `contracts/schema_v1.json` shape (`additionalProperties: false`).
pub fn serialize_custom_tuning(preset: &TuningPresetDef) -> Value {
    let strings: Vec<Value> = preset
        .strings
        .iter()
        .map(|s| {
            let mut obj = Map::new();
            obj.insert("id".into(), json!(s.id));
            obj.insert("label".into(), json!(s.label));
            obj.insert("octave".into(), json!(s.octave));
            obj.insert("midi".into(), json!(s.midi));
            obj.insert("side".into(), json!(s.side));
            obj.insert("position".into(), json!(s.position));
            obj.insert("gauge".into(), json!(s.gauge));
            obj.insert("string_number".into(), json!(s.string_number));
            if let Some(cid) = s.course_id {
                obj.insert("course_id".into(), json!(cid));
            }
            if let Some(ref role) = s.course_role {
                obj.insert("course_role".into(), json!(role));
            }
            Value::Object(obj)
        })
        .collect();
    let mut obj = Map::new();
    obj.insert("id".into(), json!(preset.id));
    obj.insert("name".into(), json!(preset.name.en));
    obj.insert("instrument".into(), json!(preset.instrument));
    let dsp = if preset.dsp_profile.is_empty() {
        default_dsp_profile(&preset.instrument)
    } else {
        preset.dsp_profile.as_str()
    };
    obj.insert("dsp_profile".into(), json!(dsp));
    obj.insert("family".into(), json!(if preset.family.is_empty() { "custom" } else { preset.family.as_str() }));
    obj.insert("variant".into(), json!(if preset.variant.is_empty() { format!("{}-string", preset.strings.len()) } else { preset.variant.clone() }));
    obj.insert("category".into(), json!(if preset.category.is_empty() { "custom" } else { preset.category.as_str() }));
    obj.insert("headstock_type".into(), json!(preset.headstock_type));
    obj.insert("accidental_context".into(), json!(preset.accidental_context));
    obj.insert("paired_courses".into(), json!(preset.paired_courses));
    if let Some(ts) = preset.created_at_unix_s {
        obj.insert("created_at_unix_s".into(), json!(ts));
    }
    if let Some(ts) = preset.updated_at_unix_s {
        obj.insert("updated_at_unix_s".into(), json!(ts));
    }
    obj.insert("strings".into(), Value::Array(strings));
    Value::Object(obj)
}

/// Build and validate a custom tuning from a `save_custom_tuning` command payload.
/// Accepts either `strings[]` (full or partial objects) or `midis[]` (integer array).
pub fn build_custom_tuning_from_command(
    payload: &Map<String, Value>,
    builtin_ids: &BTreeSet<String>,
    existing_customs: &[TuningPresetDef],
    fallback_seq: usize,
) -> Result<(TuningPresetDef, bool), String> {
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .ok_or_else(|| "missing name".to_string())?;
    if name.is_empty() || name.chars().count() > MAX_CUSTOM_NAME_LEN {
        return Err(format!("name length must be 1..={MAX_CUSTOM_NAME_LEN}"));
    }

    let raw_id = payload.get("id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let existing_match = raw_id.and_then(|id| existing_customs.iter().find(|c| c.id == id));
    let is_update = existing_match.is_some();

    let id = match raw_id {
        Some(explicit) => {
            if !is_valid_id(explicit) {
                return Err(format!("invalid id '{explicit}'"));
            }
            if builtin_ids.contains(explicit) {
                return Err(format!("id '{explicit}' collides with built-in preset"));
            }
            explicit.to_string()
        }
        None => {
            let existing_ids: BTreeSet<String> = existing_customs.iter().map(|c| c.id.clone()).collect();
            generate_unique_custom_id(name, builtin_ids, &existing_ids, fallback_seq)
        }
    };

    if !is_update && existing_customs.len() >= MAX_CUSTOM_TUNINGS {
        return Err(format!("maximum of {MAX_CUSTOM_TUNINGS} custom tunings reached"));
    }

    let instrument = payload
        .get("instrument")
        .and_then(Value::as_str)
        .unwrap_or("guitar");
    if !VALID_INSTRUMENTS.contains(&instrument) || instrument == "chromatic" {
        return Err(format!("invalid instrument '{instrument}'"));
    }
    let dsp_profile = match payload.get("dsp_profile").and_then(Value::as_str) {
        Some(dp) if VALID_DSP_PROFILES.contains(&dp) => dp.to_string(),
        Some(other) => return Err(format!("invalid dsp_profile '{other}'")),
        None => default_dsp_profile(instrument).to_string(),
    };
    let acc_ctx = match payload.get("accidental_context").and_then(Value::as_str) {
        Some(a) if VALID_ACCIDENTALS.contains(&a) => a.to_string(),
        Some(other) => return Err(format!("invalid accidental_context '{other}'")),
        None => "sharps".to_string(),
    };
    let paired_req = payload.get("paired_courses").and_then(Value::as_bool).unwrap_or(false);

    // Determine raw string count first so headstock default knows it.
    let string_count = if let Some(arr) = payload.get("strings").and_then(Value::as_array) {
        arr.len()
    } else if let Some(arr) = payload.get("midis").and_then(Value::as_array) {
        arr.len()
    } else {
        return Err("missing strings or midis array".to_string());
    };
    if string_count == 0 || string_count > MAX_CUSTOM_STRINGS {
        return Err(format!("string count must be 1..={MAX_CUSTOM_STRINGS}"));
    }

    let paired_courses = paired_req && matches!(string_count, 6 | 8 | 12);
    let headstock_type = match payload.get("headstock_type").and_then(Value::as_str) {
        Some(hs) if VALID_HEADSTOCK_TYPES.contains(&hs) && hs != "none" => hs.to_string(),
        Some(other) => return Err(format!("invalid headstock_type '{other}'")),
        None => default_headstock_for(instrument, string_count, paired_courses).to_string(),
    };

    let mut strings = Vec::with_capacity(string_count);
    let mut seen_ids = BTreeSet::new();
    let assign_pair_meta = |idx: usize, m_cur: i32, m_pair: Option<i32>| -> (Option<u8>, Option<String>) {
        if !paired_courses {
            return (None, None);
        }
        let cid = ((string_count / 2) - (idx / 2)) as u8;
        let role = match m_pair {
            Some(other) if m_cur == other => "unison",
            Some(other) if m_cur - other == 12 => "octave",
            _ => "primary",
        };
        (Some(cid), Some(role.to_string()))
    };

    if let Some(arr) = payload.get("strings").and_then(Value::as_array) {
        let midis_peek: Vec<Option<i32>> = arr
            .iter()
            .map(|v| v.get("midi").and_then(Value::as_i64).map(|x| x as i32))
            .collect();
        for (i, item) in arr.iter().enumerate() {
            let obj = item.as_object().ok_or_else(|| format!("strings[{i}] must be object"))?;
            let midi = obj
                .get("midi")
                .and_then(Value::as_i64)
                .ok_or_else(|| format!("strings[{i}] missing midi"))? as i32;
            if !(MIN_CUSTOM_MIDI..=MAX_CUSTOM_MIDI).contains(&midi) {
                return Err(format!("strings[{i}] midi {midi} out of 12..=108"));
            }
            let label = obj
                .get("label")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| note_label_for_midi(midi, &acc_ctx));
            let octave = obj
                .get("octave")
                .and_then(Value::as_i64)
                .map(|x| x as i32)
                .unwrap_or_else(|| (midi / 12) - 1);
            let sid = obj
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("s{}-{}{}", i + 1, label, octave));
            let (def_side, def_pos) = default_side_and_pos(i, string_count, &headstock_type);
            let side = obj
                .get("side")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .unwrap_or(def_side);
            let position = obj
                .get("position")
                .and_then(Value::as_i64)
                .map(|x| x as i32)
                .unwrap_or(def_pos);
            let gauge = obj
                .get("gauge")
                .and_then(Value::as_i64)
                .map(|x| x as i32)
                .unwrap_or_else(|| default_gauge(i, string_count));
            let string_number = obj
                .get("string_number")
                .and_then(Value::as_i64)
                .map(|x| x as i32)
                .unwrap_or((string_count - i) as i32);
            let partner_midi = if i % 2 == 0 {
                midis_peek.get(i + 1).copied().flatten()
            } else {
                midis_peek.get(i - 1).copied().flatten()
            };
            let (def_cid, def_role) = assign_pair_meta(i, midi, partner_midi);
            let course_id = obj
                .get("course_id")
                .and_then(Value::as_u64)
                .map(|x| x as u8)
                .or(def_cid);
            let course_role = obj
                .get("course_role")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .or(def_role);
            let sd = TuningStringDef {
                id: sid,
                label,
                octave,
                midi,
                side,
                position,
                gauge,
                string_number,
                course_id,
                course_role,
            };
            validate_string_def(&sd, &mut seen_ids)?;
            strings.push(sd);
        }
    } else if let Some(arr) = payload.get("midis").and_then(Value::as_array) {
        let midis: Vec<i32> = arr
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let m = v
                    .as_i64()
                    .ok_or_else(|| format!("midis[{i}] must be integer"))? as i32;
                if !(MIN_CUSTOM_MIDI..=MAX_CUSTOM_MIDI).contains(&m) {
                    return Err(format!("midis[{i}] midi {m} out of 12..=108"));
                }
                Ok(m)
            })
            .collect::<Result<Vec<_>, String>>()?;
        for (i, &midi) in midis.iter().enumerate() {
            let label = note_label_for_midi(midi, &acc_ctx);
            let octave = (midi / 12) - 1;
            let (side, position) = default_side_and_pos(i, string_count, &headstock_type);
            let partner_midi = if i % 2 == 0 {
                midis.get(i + 1).copied()
            } else {
                midis.get(i - 1).copied()
            };
            let (course_id, course_role) = assign_pair_meta(i, midi, partner_midi);
            let sd = TuningStringDef {
                id: format!("s{}-{}{}", i + 1, label, octave),
                label,
                octave,
                midi,
                side,
                position,
                gauge: default_gauge(i, string_count),
                string_number: (string_count - i) as i32,
                course_id,
                course_role,
            };
            validate_string_def(&sd, &mut seen_ids)?;
            strings.push(sd);
        }
    }

    let now_unix_s = payload.get("now_unix_s").and_then(Value::as_i64).filter(|&t| t >= 0);
    let created_at_unix_s = existing_match
        .and_then(|e| e.created_at_unix_s)
        .or(now_unix_s);
    let updated_at_unix_s = now_unix_s.or_else(|| existing_match.and_then(|e| e.updated_at_unix_s));

    let preset = TuningPresetDef {
        id,
        instrument: instrument.to_string(),
        family: "custom".to_string(),
        variant: format!("{string_count}-string"),
        category: "custom".to_string(),
        dsp_profile,
        string_count,
        paired_courses,
        accidental_context: acc_ctx,
        headstock_type,
        name_key: None,
        name: localized_same(name),
        short_name: build_short_name(name, &strings),
        strings,
        is_custom: Some(true),
        created_at_unix_s,
        updated_at_unix_s,
    };
    Ok((preset, is_update))
}

/// Clone any built-in or custom preset into a new editable custom tuning.
pub fn duplicate_preset_to_custom(
    source: &TuningPresetDef,
    builtin_ids: &BTreeSet<String>,
    existing_customs: &[TuningPresetDef],
    custom_name: Option<&str>,
    fallback_seq: usize,
    now_unix_s: Option<i64>,
) -> Result<TuningPresetDef, String> {
    if existing_customs.len() >= MAX_CUSTOM_TUNINGS {
        return Err(format!("maximum of {MAX_CUSTOM_TUNINGS} custom tunings reached"));
    }
    if source.strings.is_empty() || source.strings.len() > MAX_CUSTOM_STRINGS {
        return Err("cannot duplicate preset without 1..=12 strings".to_string());
    }
    let name = match custom_name.map(str::trim).filter(|s| !s.is_empty()) {
        Some(n) => {
            if n.chars().count() > MAX_CUSTOM_NAME_LEN {
                return Err(format!("name length must be 1..={MAX_CUSTOM_NAME_LEN}"));
            }
            n.to_string()
        }
        None => {
            let base = format!("{} (Custom)", source.name.en);
            base.chars().take(MAX_CUSTOM_NAME_LEN).collect()
        }
    };
    let existing_ids: BTreeSet<String> = existing_customs.iter().map(|c| c.id.clone()).collect();
    let id = generate_unique_custom_id(&name, builtin_ids, &existing_ids, fallback_seq);
    let dsp = if source.dsp_profile.is_empty() {
        default_dsp_profile(&source.instrument).to_string()
    } else {
        source.dsp_profile.clone()
    };
    Ok(TuningPresetDef {
        id,
        instrument: source.instrument.clone(),
        family: "custom".to_string(),
        variant: format!("{}-string", source.strings.len()),
        category: "custom".to_string(),
        dsp_profile: dsp,
        string_count: source.strings.len(),
        paired_courses: source.paired_courses,
        accidental_context: source.accidental_context.clone(),
        headstock_type: if source.headstock_type == "none" {
            "custom".to_string()
        } else {
            source.headstock_type.clone()
        },
        name_key: None,
        name: localized_same(&name),
        short_name: build_short_name(&name, &source.strings),
        strings: source.strings.clone(),
        is_custom: Some(true),
        created_at_unix_s: now_unix_s,
        updated_at_unix_s: now_unix_s,
    })
}

/// Filter built-in and custom presets by optional `family`, `variant`, and case-insensitive `query`.
pub fn search_presets<'a>(
    presets: &'a [TuningPresetDef],
    customs: &'a [TuningPresetDef],
    query: &str,
    family: Option<&str>,
    variant: Option<&str>,
) -> Vec<&'a TuningPresetDef> {
    let q = query.trim().to_lowercase();
    let fam_f = family.map(str::trim).filter(|s| !s.is_empty());
    let var_f = variant.map(str::trim).filter(|s| !s.is_empty());

    presets
        .iter()
        .chain(customs.iter())
        .filter(|p| {
            if let Some(f) = fam_f {
                if p.family != f {
                    return false;
                }
            }
            if let Some(v) = var_f {
                if p.variant != v {
                    return false;
                }
            }
            if q.is_empty() {
                return true;
            }
            if p.id.to_ascii_lowercase().contains(&q)
                || p.short_name.to_ascii_lowercase().contains(&q)
                || p.name.en.to_ascii_lowercase().contains(&q)
                || p.name.zh.to_lowercase().contains(&q)
                || p.name.ja.to_lowercase().contains(&q)
                || p.name.es.to_ascii_lowercase().contains(&q)
                || p.instrument.to_ascii_lowercase().contains(&q)
                || p.family.to_ascii_lowercase().contains(&q)
                || p.variant.to_ascii_lowercase().contains(&q)
                || p.category.to_ascii_lowercase().contains(&q)
            {
                return true;
            }
            p.strings.iter().any(|s| {
                let note_oct = format!("{}{}", s.label, s.octave).to_ascii_lowercase();
                note_oct == q || note_oct.contains(&q)
            })
        })
        .collect()
}

/// If `preset.strings[current_idx]` is already tuned and shares an exact MIDI pitch with
/// another untuned string (unison pair: e.g. 12-str B3/B3, E4/E4, mandolin, balalaika),
/// return the index of that untuned partner so Auto mode advances without deadlocking.
pub fn next_unison_partner_index(
    preset: &TuningPresetDef,
    current_idx: usize,
    tuned_strings: &BTreeSet<String>,
) -> Option<usize> {
    let cur = preset.strings.get(current_idx)?;
    if !tuned_strings.contains(&cur.id) {
        return None;
    }
    preset
        .strings
        .iter()
        .enumerate()
        .find(|(idx, s)| *idx != current_idx && s.midi == cur.midi && !tuned_strings.contains(&s.id))
        .map(|(idx, _)| idx)
}
