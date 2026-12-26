#![allow(dead_code)]

use std::collections::HashSet;
use std::env;
use std::ffi::c_void;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use serde::Deserialize;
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

#[derive(Clone, Deserialize, Default)]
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

#[derive(Clone, Deserialize)]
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
}

#[derive(Clone, Deserialize)]
pub struct TuningPreset {
    pub id: String,
    pub instrument: String,
    pub accidental_context: String,
    #[serde(default)]
    pub headstock_type: String,
    pub name: LocalizedText,
    pub short_name: String,
    pub strings: Vec<StringDef>,
}

#[derive(Deserialize)]
struct TuningsDoc {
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
    pub presets: Vec<TuningPreset>,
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
            .find(|p| p.id == self.preset_id)
            .or_else(|| self.presets.first())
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
    let presets = match fs::read_to_string(root.join("tunings_seed.json")) {
        Ok(s) => match serde_json::from_str::<TuningsDoc>(&s) {
            Ok(d) => d.presets,
            Err(e) => {
                eprintln!("ERROR: failed to parse tunings_seed.json: {e}");
                Vec::new()
            }
        },
        Err(e) => {
            eprintln!("ERROR: failed to read tunings_seed.json: {e}");
            Vec::new()
        }
    };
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
        presets,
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
        dsp_thread: None,
        metro_shared: Arc::new(MetroAudioShared::new(spina_defaults::DEFAULT_METRONOME_BPM as u32)),
        metro_pw_out: std::ptr::null_mut(),
        metro_ctx_ptr: std::ptr::null_mut(),
        metro_audio_error: None,
    };

    apply_cli_args(&mut st, &env::args().collect::<Vec<_>>());
    st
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
        if !st.presets.iter().any(|p| p.id == pid) {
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
