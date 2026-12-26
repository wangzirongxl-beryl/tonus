#![allow(dead_code)]

use std::collections::HashSet;
use std::env;
use std::ffi::c_void;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tonus_app::spina_kernel_abi_version;
use tonus_dsp::metronome::MetroConfig;
use tonus_dsp::pipeline::TonusPipeline;
use tonus_rt::{FrameMailbox, SampleRing};
use tonus_theory::spelling::spell_note;

pub mod spina_defaults {
    include!("../generated/spina_defaults.rs");
}

pub type PwSampleCb = extern "C" fn(*const f32, usize, u32, *mut c_void);
pub type PwRenderCb = extern "C" fn(*mut f32, usize, u32, *mut c_void);

#[repr(C)]
pub struct TonusPwHandle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct TonusPwOutHandle {
    _private: [u8; 0],
}

extern "C" {
    pub fn tonus_pw_start(cb: PwSampleCb, user_data: *mut c_void) -> *mut TonusPwHandle;
    pub fn tonus_pw_stop(handle: *mut TonusPwHandle);
    pub fn tonus_pw_start_output(cb: PwRenderCb, user_data: *mut c_void) -> *mut TonusPwOutHandle;
    pub fn tonus_pw_stop_output(handle: *mut TonusPwOutHandle);
    pub fn tonus_pw_output_has_error(handle: *mut TonusPwOutHandle) -> i32;
    pub fn tonus_pw_output_render_count(handle: *mut TonusPwOutHandle) -> u64;
}

/// Lock-free atomic state shared between GTK UI thread and PipeWire RT playback callback.
pub struct MetroAudioShared {
    pub running: AtomicBool,
    pub bpm_milli: AtomicU32,
    pub sig_num: AtomicU8,
    pub sig_den: AtomicU8,
    pub compound_6_8: AtomicBool,
    pub voice: AtomicU8,
    pub volume_bits: AtomicU32,
    pub swing_bps: AtomicU16,
    pub trainer_enabled: AtomicBool,
    pub trainer_target_milli: AtomicU32,
    pub config_gen: AtomicU64,
    pub reset_seq: AtomicU64,
    pub live_beat: AtomicU8,
    pub live_bar: AtomicU64,
    pub live_bpm_milli: AtomicU32,
}

impl MetroAudioShared {
    pub fn new(bpm: u32) -> Self {
        Self {
            running: AtomicBool::new(false),
            bpm_milli: AtomicU32::new(bpm.clamp(20, 300) * 1000),
            sig_num: AtomicU8::new(4),
            sig_den: AtomicU8::new(4),
            compound_6_8: AtomicBool::new(false),
            voice: AtomicU8::new(0),
            volume_bits: AtomicU32::new(0.7_f32.to_bits()),
            swing_bps: AtomicU16::new(5000),
            trainer_enabled: AtomicBool::new(false),
            trainer_target_milli: AtomicU32::new(140_000),
            config_gen: AtomicU64::new(1),
            reset_seq: AtomicU64::new(0),
            live_beat: AtomicU8::new(0),
            live_bar: AtomicU64::new(1),
            live_bpm_milli: AtomicU32::new(bpm.clamp(20, 300) * 1000),
        }
    }

    pub fn build_metro_config(&self) -> (MetroConfig, f32) {
        let sig_num = self.sig_num.load(Ordering::Relaxed).clamp(1, 16);
        let sig_den = self.sig_den.load(Ordering::Relaxed);
        let compound = sig_num == 6 && sig_den == 8 && self.compound_6_8.load(Ordering::Relaxed);
        let swing_bps = self.swing_bps.load(Ordering::Relaxed).clamp(5000, 7500);
        let mut accents = [1u8; 16];
        accents[0] = 2;
        if compound {
            accents[3] = 2;
        }
        let cfg = MetroConfig {
            bpm_milli: self.bpm_milli.load(Ordering::Relaxed).clamp(20_000, 300_000),
            time_sig_num: sig_num,
            time_sig_den: sig_den,
            compound_6_8: compound,
            bpm_reference: if compound { 1 } else { 0 },
            subdivision: if swing_bps > 5000 && !compound { 2 } else { 1 },
            voice: self.voice.load(Ordering::Relaxed).min(2),
            swing_bps,
            accents,
            trainer_enabled: self.trainer_enabled.load(Ordering::Relaxed),
            trainer_bars_per_step: 4,
            trainer_target_bpm_milli: self.trainer_target_milli.load(Ordering::Relaxed).clamp(20_000, 300_000),
            trainer_step_bpm_milli: 2_000,
        };
        let vol = f32::from_bits(self.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.5);
        (cfg, vol)
    }
}

pub struct MetroAudioCtx {
    pub pipe: TonusPipeline,
    pub shared: Arc<MetroAudioShared>,
    pub last_gen: u64,
    pub last_reset: u64,
    pub last_running: bool,
}

pub extern "C" fn on_pw_metro_render(out: *mut f32, n_frames: usize, _sr: u32, user_data: *mut c_void) {
    if out.is_null() || user_data.is_null() || n_frames == 0 {
        return;
    }
    let ctx = unsafe { &mut *(user_data as *mut MetroAudioCtx) };
    let buf = unsafe { std::slice::from_raw_parts_mut(out, n_frames) };
    let reset_seq = ctx.shared.reset_seq.load(Ordering::Acquire);
    if reset_seq != ctx.last_reset {
        ctx.pipe.metro_transport(2);
        ctx.last_reset = reset_seq;
        ctx.last_running = false;
    }
    let cur_gen = ctx.shared.config_gen.load(Ordering::Acquire);
    if cur_gen != ctx.last_gen {
        let (cfg, vol) = ctx.shared.build_metro_config();
        ctx.pipe.configure_metro(cfg);
        ctx.pipe.set_mix(1.0, vol, 1.0);
        ctx.last_gen = cur_gen;
    }
    let want_running = ctx.shared.running.load(Ordering::Acquire);
    if want_running != ctx.last_running {
        ctx.pipe.metro_transport(if want_running { 0 } else { 1 });
        ctx.last_running = want_running;
    }
    let frame = ctx.pipe.process_synth_only(n_frames, Some(buf));
    if want_running {
        ctx.shared.live_beat.store(frame.metro_beat_index, Ordering::Release);
        ctx.shared.live_bar.store(frame.metro_bar_count.saturating_add(1), Ordering::Release);
        if frame.metro_bpm_milli >= 20_000 {
            ctx.shared.live_bpm_milli.store(frame.metro_bpm_milli, Ordering::Release);
        }
    }
}

pub const SUPPORTED_LANGS: &[(&str, &str)] = &[
    ("en", "English"),
    ("zh", "简体中文"),
    ("zh-Hant", "繁體中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("es", "Español"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("it", "Italiano"),
    ("pt-BR", "Português (Brasil)"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("pl", "Polski"),
    ("nl", "Nederlands"),
    ("sv", "Svenska"),
    ("tr", "Türkçe"),
    ("ar", "العربية"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("id", "Bahasa Indonesia"),
    ("th", "ไทย"),
    ("vi", "Tiếng Việt"),
];

pub fn normalize_lang(raw: &str) -> &'static str {
    let lower = raw.trim().replace('_', "-").to_ascii_lowercase();
    match lower.as_str() {
        "zh-hans" | "zh-cn" | "zh-sg" | "zh-hans-cn" | "zh-hans-sg" => "zh",
        "zh-hant" | "zh-tw" | "zh-hk" | "zh-mo" | "zh-hant-tw" | "zh-hant-hk" | "zh-hant-mo" => "zh-Hant",
        "pt" | "pt-br" => "pt-BR",
        "iw" => "he",
        "in" => "id",
        _ => SUPPORTED_LANGS
            .iter()
            .find(|(code, _)| code.eq_ignore_ascii_case(&lower))
            .map(|(code, _)| *code)
            .unwrap_or("en"),
    }
}

pub fn is_rtl_lang(lang: &str) -> bool {
    matches!(lang, "ar" | "he")
}

pub const RING_CAP: usize = 16_384;

#[derive(Clone, Deserialize, Serialize, Default)]
pub struct LocalizedText {
    #[serde(default)]
    pub zh: String,
    #[serde(default)]
    pub en: String,
    #[serde(default)]
    pub ja: String,
    #[serde(default)]
    pub es: String,
}

impl LocalizedText {
    pub fn get(&self, lang: &str) -> &str {
        match lang {
            "zh" if !self.zh.is_empty() => &self.zh,
            "ja" if !self.ja.is_empty() => &self.ja,
            "es" if !self.es.is_empty() => &self.es,
            _ if !self.en.is_empty() => &self.en,
            _ => &self.zh,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct TuningFamilyDef {
    pub id: String,
    #[serde(default)]
    pub name_key: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub sort_order: u32,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct StringDef {
    pub id: String,
    pub label: String,
    pub octave: i32,
    pub midi: i32,
    pub side: String,
    pub position: i32,
    pub gauge: i32,
    #[serde(default)]
    pub string_number: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course_id: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course_role: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct TuningPreset {
    pub id: String,
    pub instrument: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub variant: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub dsp_profile: String,
    #[serde(default)]
    pub string_count: usize,
    #[serde(default)]
    pub paired_courses: bool,
    #[serde(default = "default_sharp_acc")]
    pub accidental_context: String,
    #[serde(default)]
    pub headstock_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    pub name: LocalizedText,
    #[serde(default)]
    pub short_name: String,
    pub strings: Vec<StringDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_custom: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at_unix_s: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at_unix_s: Option<i64>,
}

fn default_sharp_acc() -> String {
    "sharps".to_string()
}

#[derive(Deserialize)]
struct TuningsDoc {
    #[serde(default)]
    families: Vec<TuningFamilyDef>,
    presets: Vec<TuningPreset>,
}

#[derive(Clone, Deserialize)]
pub struct ChordBarre {
    pub fret: i32,
    pub from_string: i32,
    pub to_string: i32,
}

#[derive(Clone, Deserialize)]
pub struct ChordDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub frets: Vec<i32>,
    pub base_fret: i32,
    pub barre: Option<ChordBarre>,
    pub tip: LocalizedText,
}

#[derive(Deserialize)]
struct ChordsDoc {
    chords: Vec<ChordDef>,
}

#[derive(Clone, Deserialize)]
pub struct RhythmStep {
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub accent: bool,
}

#[derive(Clone, Deserialize)]
pub struct RhythmPattern {
    pub id: String,
    pub category: String,
    pub name: LocalizedText,
    pub subtitle: LocalizedText,
    pub time_sig_num: i32,
    pub time_sig_den: i32,
    pub bpm: f64,
    pub steps: Vec<RhythmStep>,
}

#[derive(Deserialize)]
struct RhythmsDoc {
    patterns: Vec<RhythmPattern>,
}

pub struct DspPresetSync {
    pub gen: u64,
    pub instrument: u8,
    pub manual_string_index: i32,
    pub string_midis: Vec<i32>,
}

pub struct AppState {
    pub tab: String,
    pub lang: String,
    pub theme: String,
    pub headstock: String,
    pub left_handed: bool,
    pub preset_id: String,
    pub auto_mode: bool,
    pub tuned: HashSet<String>,
    pub a4_hz: u32,
    pub tol_cents: f64,
    pub signal_state: u8,
    pub direction: u8,
    pub freq_hz: f64,
    pub target_hz: f64,
    pub cents: f64,
    pub detected_midi: i32,
    pub matched_idx: i32,
    pub trail: Vec<f64>,
    pub bpm: u32,
    pub sig_num: u8,
    pub sig_den: u8,
    pub compound_6_8: bool,
    pub metro_voice: u8,
    pub metro_volume: f64,
    pub tap_timestamps: Vec<f64>,
    pub swing_bps: u16,
    pub trainer_enabled: bool,
    pub trainer_target: u32,
    pub metro_running: bool,
    pub metro_beat: usize,
    pub metro_bar: u64,
    pub capo_fret: i32,
    pub selected_chord: String,
    pub selected_rhythm: String,
    pub rhythm_playing: bool,
    pub rhythm_step: i32,
    pub sound_enabled: bool,
    pub haptics_enabled: bool,
    pub sweetened: bool,
    pub mic_active: bool,
    pub fixture_locked: bool,
    pub win_width: i32,
    pub win_height: i32,
    pub snapshot_path: Option<String>,
    pub families: Vec<TuningFamilyDef>,
    pub presets: Vec<TuningPreset>,
    pub custom_tunings: Vec<TuningPreset>,
    pub chords: Vec<ChordDef>,
    pub rhythms: Vec<RhythmPattern>,
    pub i18n: serde_json::Value,
    pub pw_ring: Arc<SampleRing<RING_CAP>>,
    pub frame_mailbox: Arc<FrameMailbox>,
    pub pw_handle: *mut TonusPwHandle,
    pub dsp_stop: Arc<AtomicBool>,
    pub dsp_a4_milli_hz: Arc<AtomicU32>,
    pub dsp_tol_cc: Arc<AtomicU32>,
    pub dsp_temperament: Arc<AtomicU8>,
    pub dsp_preset_sync: Arc<Mutex<DspPresetSync>>,
    pub dsp_thread: Option<std::thread::JoinHandle<()>>,
    pub metro_shared: Arc<MetroAudioShared>,
    pub metro_pw_out: *mut TonusPwOutHandle,
    pub metro_ctx_ptr: *mut MetroAudioCtx,
    pub metro_audio_error: Option<String>,
}

impl AppState {
    pub fn sync_metro_shared(&self) {
        let m = &self.metro_shared;
        m.bpm_milli.store(self.bpm.clamp(20, 300) * 1000, Ordering::Relaxed);
        m.sig_num.store(self.sig_num.clamp(1, 16), Ordering::Relaxed);
        m.sig_den.store(self.sig_den, Ordering::Relaxed);
        m.compound_6_8.store(self.compound_6_8, Ordering::Relaxed);
        m.voice.store(self.metro_voice.min(2), Ordering::Relaxed);
        m.volume_bits.store((self.metro_volume as f32).clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
        m.swing_bps.store(self.swing_bps.clamp(5000, 7500), Ordering::Relaxed);
        m.trainer_enabled.store(self.trainer_enabled, Ordering::Relaxed);
        m.trainer_target_milli.store(self.trainer_target.clamp(20, 300) * 1000, Ordering::Relaxed);
        m.running.store(self.metro_running && !self.fixture_locked, Ordering::Release);
        m.config_gen.fetch_add(1, Ordering::Release);
    }

    pub fn ensure_metro_audio(&mut self) -> bool {
        self.sync_metro_shared();
        if !self.metro_pw_out.is_null() {
            return true;
        }
        let Ok(mut pipe) = TonusPipeline::new(48_000) else {
            return false;
        };
        let (cfg, vol) = self.metro_shared.build_metro_config();
        pipe.configure_metro(cfg);
        pipe.set_mix(1.0, vol, 1.0);
        pipe.metro_transport(0);
        let cur_gen = self.metro_shared.config_gen.load(Ordering::Acquire);
        let cur_rst = self.metro_shared.reset_seq.load(Ordering::Acquire);
        let ctx = Box::new(MetroAudioCtx {
            pipe,
            shared: Arc::clone(&self.metro_shared),
            last_gen: cur_gen,
            last_reset: cur_rst,
            last_running: true,
        });
        let raw_ctx = Box::into_raw(ctx);
        let handle = unsafe { tonus_pw_start_output(on_pw_metro_render, raw_ctx as *mut c_void) };
        if handle.is_null() {
            unsafe { drop(Box::from_raw(raw_ctx)); }
            return false;
        }
        self.metro_pw_out = handle;
        self.metro_ctx_ptr = raw_ctx;
        true
    }

    pub fn metro_output_has_error(&self) -> bool {
        if self.metro_pw_out.is_null() {
            return true;
        }
        unsafe { tonus_pw_output_has_error(self.metro_pw_out) != 0 }
    }

    pub fn metro_output_render_count(&self) -> u64 {
        if self.metro_pw_out.is_null() {
            return 0;
        }
        unsafe { tonus_pw_output_render_count(self.metro_pw_out) }
    }

    pub fn stop_metro_audio(&mut self) {
        self.metro_shared.running.store(false, Ordering::Release);
        if !self.metro_pw_out.is_null() {
            unsafe { tonus_pw_stop_output(self.metro_pw_out); }
            self.metro_pw_out = std::ptr::null_mut();
        }
        if !self.metro_ctx_ptr.is_null() {
            unsafe { drop(Box::from_raw(self.metro_ctx_ptr)); }
            self.metro_ctx_ptr = std::ptr::null_mut();
        }
    }

    pub fn t(&self, section: &str, key: &str, fallback: &str) -> String {
        self.i18n
            .get(&self.lang)
            .or_else(|| self.i18n.get("en"))
            .and_then(|d| d.get(section))
            .and_then(|s| s.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or(fallback)
            .to_string()
    }

    pub fn current_preset(&self) -> Option<&TuningPreset> {
        self.presets
            .iter()
            .chain(self.custom_tunings.iter())
            .find(|p| p.id == self.preset_id)
            .or_else(|| self.presets.first())
    }

    pub fn resolve_name_key(&self, name_key: Option<&str>, fallback: &str) -> String {
        if let Some(nk) = name_key {
            if let Some((sec, k)) = nk.split_once('.') {
                return self.t(sec, k, fallback);
            }
        }
        fallback.to_string()
    }

    pub fn localized_preset_name(&self, p: &TuningPreset) -> String {
        let fb = {
            let v = p.name.get(&self.lang);
            if !v.is_empty() {
                v
            } else if !p.short_name.is_empty() {
                &p.short_name
            } else {
                &p.id
            }
        };
        if p.is_custom == Some(true) {
            return if !p.name.en.is_empty() { p.name.en.clone() } else { fb.to_string() };
        }
        let fallback_key = format!("tuningPresets.{}", p.id);
        let key = p.name_key.as_deref().unwrap_or(&fallback_key);
        self.resolve_name_key(Some(key), fb)
    }

    pub fn localized_family_name(&self, fam: &TuningFamilyDef) -> String {
        self.resolve_name_key(Some(&fam.name_key), &fam.id)
    }

    pub fn localized_instrument_name(&self, inst_id: &str) -> String {
        let k = if inst_id == "double_bass" { "doubleBass" } else { inst_id };
        self.t("instruments", k, inst_id)
    }

    pub fn localized_variant_name(&self, v: &str) -> String {
        self.t("tuningVariants", v, v)
    }

    pub fn localized_category_name(&self, c: &str) -> String {
        self.t("tuningCategories", c, c)
    }

    pub fn compact_preset_badge(&self, p: &TuningPreset) -> String {
        if p.is_custom == Some(true) {
            return self.t("tuningCategories", "custom", "Custom");
        }
        if p.instrument == "chromatic" {
            return self.t("instruments", "chromatic", "Chromatic");
        }
        if p.paired_courses && p.strings.len() == 12 {
            return self.t("tuningVariants", "12-string", "12-String");
        }
        if p.paired_courses && p.strings.len() == 8 {
            return self.t("tuningPicker", "pairedBadge", "Paired");
        }
        if p.id == "ukulele-low-g" {
            return self.t("instruments", "ukeLowG", "Low G");
        }
        if p.id == "ukulele-standard" {
            return self.t("instruments", "ukeHighG", "High G");
        }
        self.localized_variant_name(preset_variant_of(p))
    }

    pub fn dsp_instrument_code(&self, p: &TuningPreset) -> u8 {
        let key = if p.dsp_profile.is_empty() { p.instrument.as_str() } else { p.dsp_profile.as_str() };
        match key {
            "bass" | "double_bass" => 1,
            "ukulele" | "violin" | "banjo" | "mandolin" | "cavaquinho" | "balalaika" => 2,
            "chromatic" => 3,
            _ => 0,
        }
    }

    pub fn sync_dsp_preset(&self) {
        if let Ok(mut guard) = self.dsp_preset_sync.lock() {
            let (inst, midis) = if let Some(p) = self.current_preset() {
                (self.dsp_instrument_code(p), p.strings.iter().map(|s| s.midi).collect())
            } else {
                (0, Vec::new())
            };
            guard.instrument = inst;
            guard.manual_string_index = if self.auto_mode { -1 } else { self.matched_idx };
            guard.string_midis = midis;
            guard.gen = guard.gen.saturating_add(1);
        }
    }

    pub fn select_preset(&mut self, preset_id: &str) {
        if self.presets.iter().chain(self.custom_tunings.iter()).any(|p| p.id == preset_id) {
            self.preset_id = preset_id.to_string();
            self.tuned.clear();
            self.matched_idx = 0;
            self.sync_dsp_preset();
        }
    }

    pub fn variants_for_family(&self, family_id: &str) -> Vec<String> {
        let mut out = Vec::new();
        for p in &self.presets {
            if preset_family_of(p) == family_id {
                let v = preset_variant_of(p).to_string();
                if !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        out
    }

    pub fn search_presets(&self, query: &str) -> Vec<TuningPreset> {
        let q = query.trim().to_ascii_lowercase();
        let all = self.presets.iter().chain(self.custom_tunings.iter());
        if q.is_empty() {
            return all.cloned().collect();
        }
        all.filter(|p| {
            let disp = self.localized_preset_name(p).to_ascii_lowercase();
            p.id.to_ascii_lowercase().contains(&q)
                || p.short_name.to_ascii_lowercase().contains(&q)
                || disp.contains(&q)
                || p.name.en.to_ascii_lowercase().contains(&q)
                || p.name.zh.to_lowercase().contains(&q)
                || p.instrument.to_ascii_lowercase().contains(&q)
                || preset_family_of(p).to_ascii_lowercase().contains(&q)
                || preset_variant_of(p).to_ascii_lowercase().contains(&q)
                || preset_category_of(p).to_ascii_lowercase().contains(&q)
                || p.strings.iter().any(|s| format!("{}{}", s.label, s.octave).to_ascii_lowercase().contains(&q))
        })
        .cloned()
        .collect()
    }

    pub fn save_custom_tunings_to_disk(&self) -> Result<(), String> {
        let Some(path) = custom_tunings_path() else {
            return Err("Config directory unavailable.".into());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config directory: {e}"))?;
        }
        let json_str = serde_json::to_string_pretty(&self.custom_tunings)
            .map_err(|e| format!("Failed to serialize custom tunings: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json_str).map_err(|e| format!("Failed to write custom tunings: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Failed to replace custom tunings file: {e}")
        })?;
        Ok(())
    }

    pub fn build_and_save_custom_tuning(
        &mut self,
        existing_id: Option<&str>,
        raw_name: &str,
        instrument: &str,
        paired_req: bool,
        midis: &[i32],
    ) -> Result<TuningPreset, String> {
        let name = raw_name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err("Name must be 1–80 characters.".into());
        }
        if !CUSTOM_INSTRUMENT_IDS.contains(&instrument) {
            return Err(format!("Unsupported instrument '{instrument}'."));
        }
        if midis.is_empty() || midis.len() > 12 {
            return Err("String count must be 1–12.".into());
        }
        let prev_snapshot = self.custom_tunings.clone();
        self.custom_tunings = try_load_custom_tunings_from_disk(&self.presets)?;
        let is_update = existing_id.map(|eid| self.custom_tunings.iter().any(|c| c.id == eid)).unwrap_or(false);
        if !is_update && self.custom_tunings.len() >= 64 {
            self.custom_tunings = prev_snapshot;
            return Err("Maximum of 64 custom tunings reached.".into());
        }
        let id = if is_update {
            existing_id.unwrap().to_string()
        } else {
            let slug: String = name
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
                .chars()
                .take(36)
                .collect();
            let slug = if slug.is_empty() { "tuning".to_string() } else { slug };
            let mut candidate = format!("custom-{slug}");
            let mut seq = 2usize;
            while self.presets.iter().chain(self.custom_tunings.iter()).any(|p| p.id == candidate) {
                candidate = format!("custom-{slug}-{seq}");
                seq += 1;
            }
            candidate
        };
        let paired = paired_req && matches!(midis.len(), 6 | 8 | 12);
        let hs = default_headstock_for(instrument, midis.len(), paired).to_string();
        let sharps = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        let count = midis.len();
        let left_n = count.div_ceil(2);
        let mut strings = Vec::with_capacity(count);
        for (i, &midi) in midis.iter().enumerate() {
            if !(12..=108).contains(&midi) {
                return Err(format!("String {} MIDI {midi} out of 12..108 range.", i + 1));
            }
            let lbl = sharps[(midi.rem_euclid(12)) as usize].to_string();
            let oct = midi.div_euclid(12) - 1;
            let (side, pos) = if hs == "4inline" || hs == "5inline" {
                ("left".to_string(), i as i32)
            } else if hs == "2x1" && count == 3 {
                if i < 2 { ("left".to_string(), i as i32) } else { ("right".to_string(), 0) }
            } else if hs == "4x1" && count == 5 {
                match i {
                    0 => ("left".to_string(), 2),
                    1 => ("left".to_string(), 0),
                    2 => ("left".to_string(), 1),
                    3 => ("right".to_string(), 1),
                    _ => ("right".to_string(), 0),
                }
            } else if i < left_n {
                ("left".to_string(), i as i32)
            } else {
                ("right".to_string(), (count - left_n).saturating_sub(1).saturating_sub(i - left_n) as i32)
            };
            let course_id = if paired { Some(((count / 2) - (i / 2)) as u8) } else { None };
            let course_role = if paired {
                let partner = if i % 2 == 0 { midis.get(i + 1).copied() } else { midis.get(i - 1).copied() };
                Some(match partner {
                    Some(pm) if pm == midi => "unison".to_string(),
                    Some(pm) if midi - pm == 12 => "octave".to_string(),
                    _ => "primary".to_string(),
                })
            } else {
                None
            };
            strings.push(StringDef {
                id: format!("s{}-{}{}", i + 1, lbl, oct),
                label: lbl,
                octave: oct,
                midi,
                side,
                position: pos,
                gauge: (count - i).clamp(1, 8) as i32,
                string_number: (count - i) as i32,
                course_id,
                course_role,
            });
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .ok();
        let prev_created = self.custom_tunings.iter().find(|c| c.id == id).and_then(|c| c.created_at_unix_s);
        let built = TuningPreset {
            id: id.clone(),
            instrument: instrument.to_string(),
            family: "custom".to_string(),
            variant: format!("{count}-string"),
            category: "custom".to_string(),
            dsp_profile: match instrument {
                "guitar" | "viola" | "cello" => "guitar",
                "bass" | "double_bass" => "bass",
                _ => "ukulele",
            }
            .to_string(),
            string_count: count,
            paired_courses: paired,
            accidental_context: "sharps".to_string(),
            headstock_type: hs,
            name_key: None,
            name: LocalizedText {
                zh: name.to_string(),
                en: name.to_string(),
                ja: name.to_string(),
                es: name.to_string(),
            },
            short_name: name.chars().take(16).collect(),
            strings,
            is_custom: Some(true),
            created_at_unix_s: prev_created.or(now),
            updated_at_unix_s: now,
        };
        if let Some(pos) = self.custom_tunings.iter().position(|c| c.id == id) {
            self.custom_tunings[pos] = built.clone();
        } else {
            self.custom_tunings.push(built.clone());
        }
        if let Err(err) = self.save_custom_tunings_to_disk() {
            self.custom_tunings = prev_snapshot;
            return Err(err);
        }
        self.select_preset(&id);
        Ok(built)
    }

    pub fn delete_custom_tuning(&mut self, id: &str) {
        let prev_snapshot = self.custom_tunings.clone();
        let Ok(mut latest) = try_load_custom_tunings_from_disk(&self.presets) else {
            return;
        };
        latest.retain(|c| c.id != id);
        self.custom_tunings = latest;
        if self.save_custom_tunings_to_disk().is_err() {
            self.custom_tunings = prev_snapshot;
            return;
        }
        if self.preset_id == id {
            let fb = self.presets.first().map(|p| p.id.clone()).unwrap_or_else(|| "guitar-standard".to_string());
            self.select_preset(&fb);
        }
    }

    pub fn spell(&self, midi: i32) -> String {
        let is_flat = self
            .current_preset()
            .map(|p| p.accidental_context == "flats")
            .unwrap_or(false);
        spell_note(midi, 0, if is_flat { -3 } else { 0 }, is_flat).to_string()
    }

    pub fn accent_rgb(&self) -> (f64, f64, f64) {
        match self.theme.as_str() {
            "amber" => (0.96, 0.74, 0.34),
            "paper" => (0.02, 0.52, 0.36),
            "cobalt" => (0.36, 0.80, 0.99),
            _ => (0.24, 0.90, 0.68),
        }
    }

    pub fn on_accent_rgb(&self) -> (f64, f64, f64) {
        match self.theme.as_str() {
            "paper" => (1.0, 1.0, 1.0),
            "amber" => (0.169, 0.090, 0.0),
            "cobalt" => (0.0, 0.125, 0.212),
            _ => (0.024, 0.094, 0.071),
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.dsp_stop.store(true, Ordering::Release);
        if let Some(jh) = self.dsp_thread.take() {
            let _ = jh.join();
        }
        if !self.pw_handle.is_null() {
            unsafe { tonus_pw_stop(self.pw_handle) };
            self.pw_handle = std::ptr::null_mut();
        }
        self.stop_metro_audio();
    }
}

pub fn contracts_root() -> std::path::PathBuf {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    for cand in [
        std::path::PathBuf::from("contracts"),
        std::path::PathBuf::from("../contracts"),
        exe_dir.clone().unwrap_or_default().join("contracts"),
        exe_dir.unwrap_or_default().join("../../contracts"),
        std::path::PathBuf::from("/usr/share/tonus/contracts"),
    ] {
        if cand.join("tunings_seed.json").exists()
            && cand.join("chords_seed.json").exists()
            && cand.join("rhythms_seed.json").exists()
        {
            return cand;
        }
    }
    eprintln!("ERROR: unable to locate complete contracts/ directory (tunings, chords, rhythms seeds)");
    std::path::PathBuf::from("contracts")
}

pub fn load_state() -> AppState {
    debug_assert_eq!(spina_kernel_abi_version(), 1);
    let root = contracts_root();
    let (families, presets) = match fs::read_to_string(root.join("tunings_seed.json")) {
        Ok(s) => match serde_json::from_str::<TuningsDoc>(&s) {
            Ok(d) => (
                if d.families.is_empty() { default_families() } else { d.families },
                d.presets,
            ),
            Err(e) => {
                eprintln!("ERROR: failed to parse tunings_seed.json: {e}");
                (default_families(), Vec::new())
            }
        },
        Err(e) => {
            eprintln!("ERROR: failed to read tunings_seed.json: {e}");
            (default_families(), Vec::new())
        }
    };
    let custom_tunings = load_custom_tunings_from_disk(&presets);
    let chords = match fs::read_to_string(root.join("chords_seed.json")) {
        Ok(s) => match serde_json::from_str::<ChordsDoc>(&s) {
            Ok(d) => d.chords,
            Err(e) => {
                eprintln!("ERROR: failed to parse chords_seed.json: {e}");
                Vec::new()
            }
        },
        Err(e) => {
            eprintln!("ERROR: failed to read chords_seed.json: {e}");
            Vec::new()
        }
    };
    let rhythms = match fs::read_to_string(root.join("rhythms_seed.json")) {
        Ok(s) => match serde_json::from_str::<RhythmsDoc>(&s) {
            Ok(d) => d.patterns,
            Err(e) => {
                eprintln!("ERROR: failed to parse rhythms_seed.json: {e}");
                Vec::new()
            }
        },
        Err(e) => {
            eprintln!("ERROR: failed to read rhythms_seed.json: {e}");
            Vec::new()
        }
    };

    let mut i18n_map = serde_json::Map::new();
    for &(lg, _) in SUPPORTED_LANGS {
        if let Ok(raw) = fs::read_to_string(root.join("i18n").join(format!("{lg}.json"))) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                i18n_map.insert(lg.to_string(), val);
            }
        }
    }

    let mut st = AppState {
        tab: "tuner".into(),
        lang: spina_defaults::DEFAULT_LANGUAGE.into(),
        theme: spina_defaults::DEFAULT_THEME.into(),
        headstock: spina_defaults::DEFAULT_HEADSTOCK_STYLE.into(),
        left_handed: spina_defaults::DEFAULT_LEFT_HANDED,
        preset_id: spina_defaults::DEFAULT_PRESET_ID.into(),
        auto_mode: spina_defaults::DEFAULT_TUNER_AUTO_MODE,
        tuned: HashSet::new(),
        a4_hz: spina_defaults::DEFAULT_TUNER_A4_HZ as u32,
        tol_cents: spina_defaults::DEFAULT_TUNER_TOLERANCE_CENTS,
        signal_state: 0,
        direction: 0,
        freq_hz: 0.0,
        target_hz: 0.0,
        cents: 0.0,
        detected_midi: 0,
        matched_idx: -1,
        trail: Vec::new(),
        bpm: spina_defaults::DEFAULT_METRONOME_BPM as u32,
        sig_num: 4,
        sig_den: 4,
        compound_6_8: false,
        metro_voice: 0,
        metro_volume: 0.7,
        tap_timestamps: Vec::new(),
        swing_bps: 5000,
        trainer_enabled: false,
        trainer_target: 140,
        metro_running: false,
        metro_beat: 0,
        metro_bar: 1,
        capo_fret: spina_defaults::DEFAULT_TUNER_CAPO_FRET as i32,
        selected_chord: "C".into(),
        selected_rhythm: "folk-island".into(),
        rhythm_playing: false,
        rhythm_step: -1,
        sound_enabled: spina_defaults::DEFAULT_TUNER_SOUND_ENABLED,
        haptics_enabled: spina_defaults::DEFAULT_TUNER_HAPTICS_ENABLED,
        sweetened: spina_defaults::DEFAULT_TUNER_TEMPERAMENT == "sweetened",
        mic_active: false,
        fixture_locked: false,
        win_width: 1140,
        win_height: 740,
        snapshot_path: None,
        families,
        presets,
        custom_tunings,
        chords,
        rhythms,
        i18n: serde_json::Value::Object(i18n_map),
        pw_ring: Arc::new(SampleRing::new(48_000)),
        frame_mailbox: Arc::new(FrameMailbox::new()),
        pw_handle: std::ptr::null_mut(),
        dsp_stop: Arc::new(AtomicBool::new(true)),
        dsp_a4_milli_hz: Arc::new(AtomicU32::new(440_000)),
        dsp_tol_cc: Arc::new(AtomicU32::new(400)),
        dsp_temperament: Arc::new(AtomicU8::new(if spina_defaults::DEFAULT_TUNER_TEMPERAMENT == "sweetened" { 4 } else { 0 })),
        dsp_preset_sync: Arc::new(Mutex::new(DspPresetSync {
            gen: 1,
            instrument: 0,
            manual_string_index: -1,
            string_midis: Vec::new(),
        })),
        dsp_thread: None,
        metro_shared: Arc::new(MetroAudioShared::new(spina_defaults::DEFAULT_METRONOME_BPM as u32)),
        metro_pw_out: std::ptr::null_mut(),
        metro_ctx_ptr: std::ptr::null_mut(),
        metro_audio_error: None,
    };

    apply_cli_args(&mut st, &env::args().collect::<Vec<_>>());
    st.sync_dsp_preset();
    st
}

pub const CUSTOM_INSTRUMENT_IDS: &[&str] = &[
    "guitar", "bass", "ukulele", "violin", "viola", "cello",
    "double_bass", "banjo", "mandolin", "cavaquinho", "balalaika",
];

pub const CATEGORY_ORDER: &[&str] = &["standard", "power", "open", "extras", "custom"];

pub fn preset_family_of(p: &TuningPreset) -> &str {
    if p.is_custom == Some(true) {
        return "custom";
    }
    if !p.family.is_empty() {
        return &p.family;
    }
    match p.instrument.as_str() {
        "violin" | "viola" | "cello" | "double_bass" => "violin-family",
        other if !other.is_empty() => other,
        _ => "guitar",
    }
}

pub fn preset_variant_of(p: &TuningPreset) -> &str {
    if !p.variant.is_empty() {
        return &p.variant;
    }
    if p.instrument == "chromatic" {
        return "chromatic";
    }
    "6-string"
}

pub fn preset_category_of(p: &TuningPreset) -> &str {
    if p.is_custom == Some(true) {
        return "custom";
    }
    if p.category.is_empty() { "standard" } else { &p.category }
}

pub fn default_headstock_for(instrument: &str, count: usize, paired: bool) -> &'static str {
    match (instrument, count, paired) {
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

fn default_families() -> Vec<TuningFamilyDef> {
    vec![
        TuningFamilyDef { id: "guitar".into(), name_key: "instruments.guitar".into(), icon: "guitar".into(), sort_order: 0 },
        TuningFamilyDef { id: "bass".into(), name_key: "instruments.bass".into(), icon: "bass".into(), sort_order: 1 },
        TuningFamilyDef { id: "ukulele".into(), name_key: "instruments.ukulele".into(), icon: "ukulele".into(), sort_order: 2 },
        TuningFamilyDef { id: "violin-family".into(), name_key: "instruments.violinFamily".into(), icon: "violin".into(), sort_order: 3 },
        TuningFamilyDef { id: "banjo".into(), name_key: "instruments.banjo".into(), icon: "banjo".into(), sort_order: 4 },
        TuningFamilyDef { id: "mandolin".into(), name_key: "instruments.mandolin".into(), icon: "mandolin".into(), sort_order: 5 },
        TuningFamilyDef { id: "cavaquinho".into(), name_key: "instruments.cavaquinho".into(), icon: "cavaquinho".into(), sort_order: 6 },
        TuningFamilyDef { id: "balalaika".into(), name_key: "instruments.balalaika".into(), icon: "balalaika".into(), sort_order: 7 },
        TuningFamilyDef { id: "custom".into(), name_key: "instruments.custom".into(), icon: "sliders".into(), sort_order: 8 },
        TuningFamilyDef { id: "chromatic".into(), name_key: "instruments.chromatic".into(), icon: "chromatic".into(), sort_order: 9 },
    ]
}

fn custom_tunings_path() -> Option<std::path::PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("tonus").join("custom_tunings_v1.json"))
}

fn try_load_custom_tunings_from_disk(builtins: &[TuningPreset]) -> Result<Vec<TuningPreset>, String> {
    let Some(path) = custom_tunings_path() else {
        return Err("Config directory unavailable.".into());
    };
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read existing custom tunings: {e}"))?;
    let raw_items: Vec<serde_json::Value> = serde_json::from_str(&raw)
        .map_err(|e| format!("Existing custom tunings file is invalid JSON: {e}"))?;
    let builtin_ids: HashSet<&str> = builtins.iter().map(|p| p.id.as_str()).collect();
    let mut seen = HashSet::new();
    Ok(raw_items
        .into_iter()
        .filter_map(|v| serde_json::from_value::<TuningPreset>(v).ok())
        .filter(|c| {
            !c.id.is_empty()
                && c.id.len() <= 64
                && !builtin_ids.contains(c.id.as_str())
                && !c.name.en.trim().is_empty()
                && c.name.en.chars().count() <= 80
                && CUSTOM_INSTRUMENT_IDS.contains(&c.instrument.as_str())
                && (1..=12).contains(&c.strings.len())
                && c.strings.iter().all(|s| (12..=108).contains(&s.midi))
                && seen.insert(c.id.clone())
        })
        .take(64)
        .collect())
}

fn load_custom_tunings_from_disk(builtins: &[TuningPreset]) -> Vec<TuningPreset> {
    try_load_custom_tunings_from_disk(builtins).unwrap_or_default()
}

fn apply_cli_args(st: &mut AppState, args: &[String]) {
    let mut i = 1;
    let mut preset_override: Option<String> = None;
    let mut fixture_name: Option<String> = None;
    while i < args.len() {
        let key = args[i].as_str();
        let val = args.get(i + 1).map(|s| s.as_str()).unwrap_or("");
        match key {
            "--tab" => st.tab = val.to_string(),
            "--theme" => st.theme = val.to_string(),
            "--lang" => st.lang = normalize_lang(val).to_string(),
            "--headstock" => st.headstock = val.to_string(),
            "--preset" => {
                if val.is_empty() {
                    eprintln!("ERROR: missing value for --preset");
                    std::process::exit(2);
                }
                preset_override = Some(val.to_string());
            }
            "--left-handed" => {
                st.left_handed = true;
                i += 1;
                continue;
            }
            "--snapshot" => {
                if !val.is_empty() {
                    st.snapshot_path = Some(val.to_string());
                }
            }
            "--win-size" => {
                if let Some((ws, hs)) = val.split_once('x') {
                    st.win_width = ws.parse().unwrap_or(1140);
                    st.win_height = hs.parse().unwrap_or(740);
                }
            }
            "--fixture" => fixture_name = Some(val.to_string()),
            _ => {
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    if let Some(pid) = preset_override {
        if st.snapshot_path.is_none() {
            eprintln!("ERROR: --preset requires --snapshot (live DSP targets are not reconfigured)");
            std::process::exit(2);
        }
        if !st.presets.iter().chain(st.custom_tunings.iter()).any(|p| p.id == pid) {
            eprintln!("ERROR: unknown --preset '{pid}'");
            std::process::exit(2);
        }
        st.preset_id = pid;
    }
    if let Some(fx) = fixture_name {
        apply_fixture(st, &fx);
    }
}

fn apply_fixture(st: &mut AppState, val: &str) {
    match val {
        "active_pitch_lock" => {
            st.fixture_locked = true;
            st.mic_active = true;
            st.tab = "tuner".into();
            st.tuned.clear();
            let (target_idx, midi, tuned_ids) = if let Some(preset) = st.current_preset() {
                if !preset.strings.is_empty() {
                    let ti = 2usize.min(preset.strings.len() - 1);
                    let ids: Vec<String> = preset.strings[..ti].iter().map(|s| s.id.clone()).collect();
                    (ti, preset.strings[ti].midi, ids)
                } else {
                    (0, 50, vec![])
                }
            } else {
                (0, 50, vec![])
            };
            for id in tuned_ids {
                st.tuned.insert(id);
            }
            let freq = 440.0 * 2.0_f64.powf((midi - 69) as f64 / 12.0);
            st.signal_state = 5;
            st.direction = 3;
            st.freq_hz = freq;
            st.target_hz = freq;
            st.cents = 0.4;
            st.detected_midi = midi;
            st.matched_idx = target_idx as i32;
            st.trail = (-28..0)
                .map(|k| {
                    if k > -8 {
                        0.3
                    } else {
                        (-k as f64) * 0.55 * (k as f64 * 0.4).sin()
                    }
                })
                .collect();
        }
        "bass_b0_lock" => {
            st.fixture_locked = true;
            st.mic_active = true;
            st.tab = "tuner".into();
            st.preset_id = "bass-5-standard".into();
            st.headstock = "electric".into();
            st.signal_state = 5;
            st.direction = 3;
            st.freq_hz = 30.868;
            st.target_hz = 30.868;
            st.cents = -0.3;
            st.detected_midi = 23;
            st.matched_idx = 0;
            st.trail = (-24..0)
                .map(|k| if k > -6 { -0.3 } else { k as f64 * 0.4 })
                .collect();
        }
        "metronome_mid_beat_trainer_on" => {
            st.fixture_locked = true;
            st.tab = "metronome".into();
            st.sig_num = 6;
            st.sig_den = 8;
            st.compound_6_8 = true;
            st.bpm = 72;
            st.swing_bps = 5800;
            st.trainer_enabled = true;
            st.trainer_target = 112;
            st.metro_running = true;
            st.metro_beat = 1;
            st.metro_bar = 7;
        }
        "chord_capo_base_fret" => {
            st.fixture_locked = true;
            st.tab = "chords".into();
            st.capo_fret = 2;
            st.selected_chord = "Bm".into();
        }
        "rhythm_playback" => {
            st.fixture_locked = true;
            st.tab = "rhythms".into();
            st.selected_rhythm = "folk-island".into();
            st.rhythm_playing = true;
            st.rhythm_step = 3;
        }
        "settings_toggles_on" => {
            st.fixture_locked = true;
            st.tab = "settings".into();
            st.theme = "amber".into();
            st.headstock = "classical".into();
            st.left_handed = true;
            st.sound_enabled = true;
            st.haptics_enabled = true;
            st.trainer_enabled = true;
            st.sweetened = true;
        }
        unknown => {
            eprintln!("ERROR: unknown --fixture '{unknown}'");
            std::process::exit(2);
        }
    }
}
