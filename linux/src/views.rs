use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::adaptive::{classify, SpinaPosture, SpinaSizeClass};
use crate::canvas::{draw_chord, draw_gauge, draw_headstock, draw_strobe, headstock_bounds, transpose_chord_name};
use crate::state::AppState;

pub type RefreshCb = Rc<RefCell<Option<Box<dyn Fn()>>>>;

const PHOTO_MIN_W: i32 = 152;
const PHOTO_MIN_H: i32 = 204;
const EXT_HS_MIN_W: i32 = 180;
const EXT_HS_MIN_H: i32 = 210;
const GAUGE_MIN_W: i32 = 240;
const GAUGE_MIN_H: i32 = 128;
const STROBE_MIN_H: i32 = 24;
const CHORD_DRAW_W: i32 = 140;
const CHORD_DRAW_H: i32 = 136;
const GAP_XS: i32 = 4;
const GAP_SM: i32 = 8;
const GAP_MD: i32 = 12;
const GAP_LG: i32 = 16;

fn esc_markup(s: &str) -> String {
    glib::markup_escape_text(s).to_string()
}

fn now_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

thread_local! {
    static RHYTHM_STOP: RefCell<Option<Arc<AtomicBool>>> = RefCell::new(None);
    static RHYTHM_STEP_CB: RefCell<Option<Box<dyn Fn()>>> = RefCell::new(None);
    static METRO_STOP: RefCell<Option<Arc<AtomicBool>>> = RefCell::new(None);
    static METRO_TICK_CB: RefCell<Option<Rc<dyn Fn()>>> = RefCell::new(None);
    static METRO_WIDGETS: RefCell<Option<MetroWidgets>> = RefCell::new(None);
}

struct MetroWidgets {
    bar_lbl: gtk4::Label,
    bpm_lbl: gtk4::Label,
    bpm_scale: gtk4::Scale,
    updating_ui: Rc<Cell<bool>>,
    beat_btns: Vec<gtk4::Button>,
}

impl MetroWidgets {
    fn update_from_values(&self, bar_text: &str, bpm: u32, metro_running: bool, metro_beat: usize) {
        self.bar_lbl.set_label(bar_text);
        self.bpm_lbl.set_label(&format!("{bpm}"));
        if (self.bpm_scale.value() - bpm as f64).abs() >= 0.5 {
            self.updating_ui.set(true);
            self.bpm_scale.set_value(bpm as f64);
            self.updating_ui.set(false);
        }
        for (i, b) in self.beat_btns.iter().enumerate() {
            if metro_running && metro_beat == i {
                b.add_css_class("tonus-beat-active");
            } else {
                b.remove_css_class("tonus-beat-active");
            }
        }
    }
}

pub fn stop_rhythm_timer() {
    RHYTHM_STOP.with(|slot| {
        if let Some(flag) = slot.borrow_mut().take() {
            flag.store(true, Ordering::Release);
        }
    });
    RHYTHM_STEP_CB.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

pub fn stop_metro_timer() {
    METRO_STOP.with(|slot| {
        if let Some(flag) = slot.borrow_mut().take() {
            flag.store(true, Ordering::Release);
        }
    });
    METRO_TICK_CB.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

fn direction_label(st: &AppState) -> String {
    let has_pitch = st.signal_state == 5 && st.freq_hz > 0.0;
    if !has_pitch {
        return st.t("tuner", "micOff", "Paused");
    }
    match st.direction {
        3 => st.t("tuner", "inTune", "In Tune"),
        1 => st.t("tuner", "tooLow", "Flat"),
        2 => st.t("tuner", "tooHigh", "Sharp"),
        _ => st.t("tuner", "confirmingInTune", "Confirming"),
    }
}

pub struct TunerWidgets {
    pub status_lbl: gtk4::Label,
    pub note_lbl: gtk4::Label,
    pub cents_lbl: gtk4::Label,
    pub hz_lbl: gtk4::Label,
    pub gauge_area: gtk4::DrawingArea,
    pub strobe_area: gtk4::DrawingArea,
    pub hs_area: gtk4::DrawingArea,
    pub prog_lbl: gtk4::Label,
}

impl TunerWidgets {
    pub fn update_from_state(&self, st: &AppState) {
        let has_pitch = st.signal_state == 5 && st.freq_hz > 0.0;
        self.status_lbl.set_label(&direction_label(st));
        let note_str = if has_pitch {
            format!("{}{}", st.spell(st.detected_midi), st.detected_midi / 12 - 1)
        } else {
            "—".into()
        };
        self.note_lbl.set_label(&note_str);
        self.cents_lbl.set_label(&if has_pitch { format!("{:+.1}¢", st.cents) } else { "— ¢".into() });
        self.hz_lbl.set_label(&if has_pitch { format!("{:.2} Hz", st.freq_hz) } else { "— Hz".into() });
        let total = st.current_preset().map(|p| p.strings.len()).unwrap_or(0);
        self.prog_lbl.set_label(&format!("{} / {} {}", st.tuned.len(), total, st.t("tuner", "tunedProgress", "Tuned")));
        self.gauge_area.queue_draw();
        self.strobe_area.queue_draw();
        self.hs_area.queue_draw();
    }
}

pub fn build_content_page(
    state_rc: &Rc<RefCell<AppState>>,
    refresh_cb: &RefreshCb,
    theme_cb: &RefreshCb,
    tuner_slot: &Rc<RefCell<Option<TunerWidgets>>>,
) -> gtk4::Widget {
    let tab = state_rc.borrow().tab.clone();
    *tuner_slot.borrow_mut() = None;
    if tab != "rhythms" {
        stop_rhythm_timer();
    }
    if tab != "metronome" {
        stop_metro_timer();
        METRO_WIDGETS.with(|slot| *slot.borrow_mut() = None);
        let mut s = state_rc.borrow_mut();
        s.stop_metro_audio();
        if !s.fixture_locked {
            s.metro_running = false;
        }
    }
    match tab.as_str() {
        "metronome" => build_metronome(state_rc, refresh_cb),
        "chords" => build_chords(state_rc, refresh_cb),
        "rhythms" => build_rhythms(state_rc, refresh_cb),
        "settings" => build_settings(state_rc, theme_cb),
        _ => build_tuner(state_rc, refresh_cb, tuner_slot),
    }
}

fn spawn_metro_timer(state_rc: &Rc<RefCell<AppState>>, refresh_cb: &RefreshCb) -> bool {
    stop_metro_timer();
    let ok = {
        let mut s = state_rc.borrow_mut();
        let started = s.ensure_metro_audio();
        if started {
            s.metro_audio_error = None;
            s.metro_running = true;
            s.sync_metro_shared();
        } else {
            s.metro_running = false;
            s.metro_audio_error = Some(s.t("metronome", "audioUnavailable", "Audio output unavailable (PipeWire stream failed to open)"));
        }
        started
    };
    if !ok {
        return false;
    }
    let stop_flag = Arc::new(AtomicBool::new(false));
    let thread_flag = Arc::clone(&stop_flag);
    let (st_tick, rf_tick) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    let initial_render = state_rc.borrow().metro_output_render_count();
    let last_render = Cell::new(initial_render);
    let last_progress = Cell::new(Instant::now());
    METRO_TICK_CB.with(|slot| {
        *slot.borrow_mut() = Some(Rc::new(move || {
            let mut failed = false;
            let mut ui_update: Option<(String, u32, bool, usize)> = None;
            {
                let mut s = st_tick.borrow_mut();
                if !s.metro_running || s.fixture_locked {
                    return;
                }
                let rc = s.metro_output_render_count();
                if rc > last_render.get() {
                    last_render.set(rc);
                    last_progress.set(Instant::now());
                }
                if s.metro_output_has_error() {
                    s.stop_metro_audio();
                    s.metro_running = false;
                    s.metro_audio_error = Some(s.t("metronome", "audioDisconnected", "Audio output stream disconnected"));
                    failed = true;
                } else if last_progress.get().elapsed() > Duration::from_millis(1500) {
                    s.stop_metro_audio();
                    s.metro_running = false;
                    s.metro_audio_error = Some(s.t("metronome", "audioStalled", "Audio output stream stalled"));
                    failed = true;
                } else {
                    let nb = s.metro_shared.live_beat.load(Ordering::Acquire) as usize;
                    let nbar = s.metro_shared.live_bar.load(Ordering::Acquire);
                    let nbpm = (s.metro_shared.live_bpm_milli.load(Ordering::Acquire) / 1000).clamp(20, 300);
                    let changed = nb != s.metro_beat || nbar != s.metro_bar || (s.trainer_enabled && nbpm != s.bpm);
                    s.metro_beat = nb;
                    s.metro_bar = nbar;
                    if s.trainer_enabled && nbpm != s.bpm {
                        s.bpm = nbpm;
                    }
                    if changed {
                        let bar_text = format!("{} {}", s.t("metronome", "bar", "Bar"), s.metro_bar);
                        ui_update = Some((bar_text, s.bpm, s.metro_running, s.metro_beat));
                    }
                }
            }
            if let Some((bar_text, bpm, running, beat)) = ui_update {
                METRO_WIDGETS.with(|ws| {
                    if let Some(w) = ws.borrow().as_ref() {
                        w.update_from_values(&bar_text, bpm, running, beat);
                    }
                });
            }
            if failed {
                stop_metro_timer();
                if let Some(f) = rf_tick.borrow().as_ref() { f(); }
            }
        }));
    });
    METRO_STOP.with(|slot| *slot.borrow_mut() = Some(stop_flag));
    std::thread::spawn(move || {
        while !thread_flag.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(30));
            if thread_flag.load(Ordering::Acquire) { break; }
            let f_flag = Arc::clone(&thread_flag);
            glib::MainContext::default().invoke(move || {
                if f_flag.load(Ordering::Acquire) { return; }
                let cb = METRO_TICK_CB.with(|slot| slot.borrow().clone());
                if let Some(f) = cb { f(); }
            });
        }
    });
    true
}

fn build_metronome(state_rc: &Rc<RefCell<AppState>>, refresh_cb: &RefreshCb) -> gtk4::Widget {
    let st = state_rc.borrow();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_LG);
    vbox.add_css_class("tonus-pad-page");

    if let Some(err) = &st.metro_audio_error {
        let banner = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_SM);
        banner.add_css_class("card");
        banner.add_css_class("tonus-card-pad");
        let err_lbl = gtk4::Label::new(Some(err));
        err_lbl.set_wrap(true);
        err_lbl.set_halign(gtk4::Align::Start);
        err_lbl.add_css_class("error");
        banner.append(&err_lbl);
        vbox.append(&banner);
    }

    // Hero card
    let hero_card = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_MD);
    hero_card.add_css_class("card");
    hero_card.add_css_class("tonus-card-pad");

    let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_SM);
    let bar_lbl = gtk4::Label::new(Some(&format!("{} {}", st.t("metronome", "bar", "Bar"), st.metro_bar)));
    bar_lbl.add_css_class("caption");
    bar_lbl.add_css_class("dim-label");
    bar_lbl.add_css_class("numeric");
    bar_lbl.set_halign(gtk4::Align::Start);
    bar_lbl.set_hexpand(true);
    let badge_lbl = gtk4::Label::new(Some(&format!(
        "{}/{}{}",
        st.sig_num,
        st.sig_den,
        if st.compound_6_8 && st.sig_num == 6 { " [3+3]" } else { "" }
    )));
    badge_lbl.add_css_class("caption");
    badge_lbl.add_css_class("heading");
    badge_lbl.add_css_class("numeric");
    top_row.append(&bar_lbl);
    top_row.append(&badge_lbl);
    hero_card.append(&top_row);

    let bpm_row = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_LG);
    bpm_row.set_halign(gtk4::Align::Center);
    let dec_btn = gtk4::Button::with_label("−");
    dec_btn.add_css_class("circular");
    dec_btn.add_css_class("tonus-bpm-stepper");
    dec_btn.set_tooltip_text(Some(&st.t("metronome", "decreaseBpm", "Decrease BPM")));
    dec_btn.update_property(&[gtk4::accessible::Property::Label(&st.t("metronome", "decreaseBpm", "Decrease BPM"))]);
    let (st_dec, rf_dec) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    dec_btn.connect_clicked(move |_| {
        {
            let mut s = st_dec.borrow_mut();
            s.bpm = s.bpm.saturating_sub(1).max(20);
            s.sync_metro_shared();
        }
        if let Some(f) = rf_dec.borrow().as_ref() { f(); }
    });

    let bpm_lbl = gtk4::Label::new(Some(&format!("{}", st.bpm)));
    bpm_lbl.add_css_class("tonus-metro-bpm");
    bpm_lbl.add_css_class("numeric");
    let bpm_unit = gtk4::Label::new(Some("BPM"));
    bpm_unit.add_css_class("caption");
    bpm_unit.add_css_class("dim-label");
    let bpm_stack = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    bpm_stack.set_valign(gtk4::Align::Center);
    bpm_stack.append(&bpm_lbl);
    bpm_stack.append(&bpm_unit);

    let inc_btn = gtk4::Button::with_label("+");
    inc_btn.add_css_class("circular");
    inc_btn.add_css_class("tonus-bpm-stepper");
    inc_btn.set_tooltip_text(Some(&st.t("metronome", "increaseBpm", "Increase BPM")));
    inc_btn.update_property(&[gtk4::accessible::Property::Label(&st.t("metronome", "increaseBpm", "Increase BPM"))]);
    let (st_inc, rf_inc) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    inc_btn.connect_clicked(move |_| {
        {
            let mut s = st_inc.borrow_mut();
            s.bpm = (s.bpm + 1).min(300);
            s.sync_metro_shared();
        }
        if let Some(f) = rf_inc.borrow().as_ref() { f(); }
    });

    bpm_row.append(&dec_btn);
    bpm_row.append(&bpm_stack);
    bpm_row.append(&inc_btn);
    hero_card.append(&bpm_row);

    let bpm_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 20.0, 300.0, 1.0);
    bpm_scale.set_value(st.bpm as f64);
    bpm_scale.set_hexpand(true);
    let updating_ui = Rc::new(Cell::new(false));
    let (st_sc, lbl_sc, upd_sc) = (Rc::clone(state_rc), bpm_lbl.clone(), Rc::clone(&updating_ui));
    bpm_scale.connect_value_changed(move |sc| {
        if upd_sc.get() {
            return;
        }
        let next = sc.value().round().clamp(20.0, 300.0) as u32;
        let mut s = st_sc.borrow_mut();
        s.bpm = next;
        s.sync_metro_shared();
        lbl_sc.set_label(&format!("{next}"));
    });
    hero_card.append(&bpm_scale);

    let transport = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_MD);
    transport.set_halign(gtk4::Align::Center);
    let start_btn = gtk4::Button::with_label(&if st.metro_running {
        st.t("metronome", "stop", "Stop")
    } else {
        st.t("metronome", "start", "Start")
    });
    if st.metro_running {
        start_btn.add_css_class("tonus-accent-pill");
    } else {
        start_btn.add_css_class("suggested-action");
    }
    let (st_go, rf_go) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    start_btn.connect_clicked(move |_| {
        let was_running = st_go.borrow().metro_running;
        if was_running {
            stop_metro_timer();
            let mut s = st_go.borrow_mut();
            s.metro_running = false;
            s.metro_audio_error = None;
            s.sync_metro_shared();
            s.stop_metro_audio();
        } else {
            let _ = spawn_metro_timer(&st_go, &rf_go);
        }
        if let Some(f) = rf_go.borrow().as_ref() { f(); }
    });

    let tap_btn = gtk4::Button::with_label(&st.t("metronome", "tap", "Tap"));
    let (st_tap, rf_tap) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    tap_btn.connect_clicked(move |_| {
        let now = now_secs();
        let mut s = st_tap.borrow_mut();
        if let Some(&last) = s.tap_timestamps.last() {
            if now - last >= 3.0 || now < last {
                s.tap_timestamps.clear();
            }
        }
        s.tap_timestamps.push(now);
        if s.tap_timestamps.len() > 8 {
            let drop_n = s.tap_timestamps.len() - 8;
            s.tap_timestamps.drain(0..drop_n);
        }
        if s.tap_timestamps.len() >= 2 {
            let mut sum = 0.0;
            let mut cnt = 0usize;
            for w in s.tap_timestamps.windows(2) {
                let dt = w[1] - w[0];
                if dt > 0.16 && dt < 3.0 {
                    sum += dt;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                s.bpm = (60.0 / (sum / cnt as f64)).round().clamp(20.0, 300.0) as u32;
                s.sync_metro_shared();
            }
        }
        drop(s);
        if let Some(f) = rf_tap.borrow().as_ref() { f(); }
    });

    let reset_btn = gtk4::Button::with_label(&st.t("metronome", "resetTimer", "Reset"));
    let (st_rst, rf_rst) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    reset_btn.connect_clicked(move |_| {
        stop_metro_timer();
        let mut s = st_rst.borrow_mut();
        s.metro_running = false;
        s.metro_beat = 0;
        s.metro_bar = 1;
        s.metro_shared.live_beat.store(0, Ordering::Release);
        s.metro_shared.live_bar.store(1, Ordering::Release);
        s.metro_shared.reset_seq.fetch_add(1, Ordering::Release);
        s.sync_metro_shared();
        s.stop_metro_audio();
        drop(s);
        if let Some(f) = rf_rst.borrow().as_ref() { f(); }
    });

    transport.append(&start_btn);
    transport.append(&tap_btn);
    transport.append(&reset_btn);
    hero_card.append(&transport);
    vbox.append(&hero_card);

    // Beats card
    let beats_card = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_LG);
    beats_card.add_css_class("card");
    beats_card.add_css_class("tonus-card-pad");
    beats_card.set_halign(gtk4::Align::Fill);
    let beats_inner = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_LG);
    beats_inner.set_halign(gtk4::Align::Center);
    beats_inner.set_hexpand(true);
    let beats = if st.sig_num == 6 && st.sig_den == 8 && st.compound_6_8 { 2 } else { st.sig_num as usize };
    let mut beat_btns = Vec::with_capacity(beats);
    for idx in 0..beats {
        let b = gtk4::Button::with_label(&format!("{}", idx + 1));
        b.add_css_class("circular");
        if st.metro_running && st.metro_beat == idx {
            b.add_css_class("tonus-beat-active");
        }
        b.add_css_class("tonus-beat-btn");
        beat_btns.push(b.clone());
        beats_inner.append(&b);
    }
    METRO_WIDGETS.with(|slot| {
        *slot.borrow_mut() = Some(MetroWidgets {
            bar_lbl: bar_lbl.clone(),
            bpm_lbl: bpm_lbl.clone(),
            bpm_scale: bpm_scale.clone(),
            updating_ui: Rc::clone(&updating_ui),
            beat_btns,
        });
    });
    beats_card.append(&beats_inner);
    vbox.append(&beats_card);

    // Controls boxed list
    let list = gtk4::ListBox::new();
    list.add_css_class("boxed-list");

    let sig_row = adw::ActionRow::new();
    sig_row.set_title(&esc_markup(&st.t("metronome", "signature", "Signature")));
    let sig_box = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_SM);
    sig_box.set_valign(gtk4::Align::Center);
    for (n, d) in [(2u8, 4u8), (3, 4), (4, 4), (6, 8)] {
        let btn = gtk4::Button::with_label(&format!("{n}/{d}"));
        if st.sig_num == n && st.sig_den == d {
            btn.add_css_class("tonus-sig-active");
        }
        let (st_sg, rf_sg) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
        btn.connect_clicked(move |_| {
            let mut s = st_sg.borrow_mut();
            s.sig_num = n;
            s.sig_den = d;
            s.compound_6_8 = n == 6 && d == 8;
            s.metro_beat = 0;
            s.sync_metro_shared();
            drop(s);
            if let Some(f) = rf_sg.borrow().as_ref() { f(); }
        });
        sig_box.append(&btn);
    }
    sig_row.add_suffix(&sig_box);
    list.append(&sig_row);

    if st.sig_num == 6 && st.sig_den == 8 {
        let c68_row = adw::SwitchRow::new();
        c68_row.set_title(&esc_markup(&st.t("metronome", "compound68", "6/8 Compound [3+3]")));
        c68_row.set_active(st.compound_6_8);
        let (st_c68, rf_c68) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
        c68_row.connect_active_notify(move |sw| {
            let mut s = st_c68.borrow_mut();
            s.compound_6_8 = sw.is_active();
            s.metro_beat = 0;
            s.sync_metro_shared();
            drop(s);
            if let Some(f) = rf_c68.borrow().as_ref() { f(); }
        });
        list.append(&c68_row);
    }

    let kit_labels = [
        st.t("metronome", "soundWood", "Wood"),
        st.t("metronome", "soundDigital", "Beep"),
        st.t("metronome", "soundRim", "Rim"),
    ];
    let kit_refs: Vec<&str> = kit_labels.iter().map(|s| s.as_str()).collect();
    let kit_model = gtk4::StringList::new(&kit_refs);
    let kit_row = adw::ComboRow::new();
    kit_row.set_title(&esc_markup(&st.t("metronome", "sound", "Click")));
    kit_row.set_model(Some(&kit_model));
    kit_row.set_selected((st.metro_voice as u32).min(2));
    let st_kit = Rc::clone(state_rc);
    kit_row.connect_selected_notify(move |row| {
        let mut s = st_kit.borrow_mut();
        s.metro_voice = row.selected().min(2) as u8;
        s.sync_metro_shared();
    });
    list.append(&kit_row);

    let vol_row = adw::ActionRow::new();
    vol_row.set_title(&esc_markup(&st.t("practice", "metroVolume", "Click Vol")));
    let vol_pct = gtk4::Label::new(Some(&format!("{}%", (st.metro_volume * 100.0).round() as i32)));
    vol_pct.add_css_class("numeric");
    vol_pct.add_css_class("dim-label");
    let vol_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.0, 100.0, 5.0);
    vol_scale.set_value((st.metro_volume * 100.0).round());
    vol_scale.add_css_class("tonus-slider-min");
    vol_scale.set_valign(gtk4::Align::Center);
    let (st_vol, lbl_vol) = (Rc::clone(state_rc), vol_pct.clone());
    vol_scale.connect_value_changed(move |sc| {
        let p = sc.value().round().clamp(0.0, 100.0);
        let mut s = st_vol.borrow_mut();
        s.metro_volume = p / 100.0;
        s.sync_metro_shared();
        lbl_vol.set_label(&format!("{}%", p as i32));
    });
    vol_row.add_suffix(&vol_scale);
    vol_row.add_suffix(&vol_pct);
    list.append(&vol_row);

    let is_compound_68 = st.sig_num == 6 && st.sig_den == 8 && st.compound_6_8;
    let swing_row = adw::ActionRow::new();
    swing_row.set_title(&esc_markup(&st.t("metronome", "swing", "Swing")));
    let swing_pct_text = if is_compound_68 {
        "N/A (6/8)".to_string()
    } else {
        format!("{}%", st.swing_bps / 100)
    };
    let swing_pct = gtk4::Label::new(Some(&swing_pct_text));
    swing_pct.add_css_class("numeric");
    swing_pct.add_css_class("dim-label");
    swing_pct.set_xalign(1.0);
    let swing_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 50.0, 75.0, 1.0);
    swing_scale.set_value((st.swing_bps / 100) as f64);
    swing_scale.add_css_class("tonus-slider-min");
    swing_scale.set_valign(gtk4::Align::Center);
    swing_scale.set_sensitive(!is_compound_68);
    if is_compound_68 {
        let locked_hint = st.t(
            "metronome",
            "swingLockedCompound",
            "Swing applies to 1/8 and 1/16 subdivisions (inactive in compound dotted-quarter mode).",
        );
        swing_scale.set_tooltip_text(Some(&locked_hint));
        swing_row.set_tooltip_text(Some(&locked_hint));
    }
    let (st_sw, lbl_sw) = (Rc::clone(state_rc), swing_pct.clone());
    swing_scale.connect_value_changed(move |sc| {
        let pct = sc.value().round().clamp(50.0, 75.0) as u16;
        let mut s = st_sw.borrow_mut();
        s.swing_bps = pct * 100;
        s.sync_metro_shared();
        if !(s.sig_num == 6 && s.sig_den == 8 && s.compound_6_8) {
            lbl_sw.set_label(&format!("{pct}%"));
        }
    });
    swing_row.add_suffix(&swing_scale);
    swing_row.add_suffix(&swing_pct);
    list.append(&swing_row);

    let ramp_row = adw::SwitchRow::new();
    ramp_row.set_title(&esc_markup(&st.t("metronome", "trainer", "BPM Ramp")));
    ramp_row.set_subtitle(&esc_markup(&format!("{} {} BPM", st.t("metronome", "target", "Target"), st.trainer_target)));
    ramp_row.set_active(st.trainer_enabled);
    let (st_tr, rf_tr) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    ramp_row.connect_active_notify(move |sw| {
        let mut s = st_tr.borrow_mut();
        s.trainer_enabled = sw.is_active();
        s.sync_metro_shared();
        drop(s);
        if let Some(f) = rf_tr.borrow().as_ref() { f(); }
    });
    list.append(&ramp_row);

    if st.trainer_enabled {
        let target_adj = gtk4::Adjustment::new(st.trainer_target as f64, 40.0, 300.0, 2.0, 10.0, 0.0);
        let target_row = adw::SpinRow::new(Some(&target_adj), 2.0, 0);
        target_row.set_title(&esc_markup(&st.t("metronome", "target", "Target")));
        let st_tgt = Rc::clone(state_rc);
        target_row.connect_value_notify(move |row| {
            let mut s = st_tgt.borrow_mut();
            s.trainer_target = row.value().round().clamp(40.0, 300.0) as u32;
            s.sync_metro_shared();
        });
        list.append(&target_row);
    }

    vbox.append(&list);

    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_child(Some(&vbox));
    scroll.upcast()
}

fn build_chords(state_rc: &Rc<RefCell<AppState>>, refresh_cb: &RefreshCb) -> gtk4::Widget {
    let st = state_rc.borrow();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_LG);
    vbox.add_css_class("tonus-pad-page");

    let hdr = gtk4::Label::new(Some(&format!(
        "{} — {} {}",
        st.selected_chord,
        st.t("chords", "capo", "Capo"),
        st.capo_fret
    )));
    hdr.add_css_class("title-2");
    hdr.set_wrap(true);
    hdr.set_xalign(0.0);
    hdr.set_halign(gtk4::Align::Start);
    vbox.append(&hdr);

    let flow = gtk4::FlowBox::new();
    flow.set_selection_mode(gtk4::SelectionMode::None);
    flow.set_column_spacing(GAP_MD as u32);
    flow.set_row_spacing(GAP_MD as u32);
    flow.set_max_children_per_line(5);
    flow.set_min_children_per_line(2);

    for ch in &st.chords {
        let card = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_SM);
        card.add_css_class("card");
        card.add_css_class("tonus-card-pad");
        if ch.id == st.selected_chord {
            card.add_css_class("tonus-card-active");
        }

        let label_text = if st.capo_fret > 0 {
            format!("{} → {}", ch.name, transpose_chord_name(&ch.name, st.capo_fret))
        } else {
            ch.name.clone()
        };
        let title = gtk4::Label::new(Some(&label_text));
        title.add_css_class("heading");
        title.set_halign(gtk4::Align::Start);
        card.append(&title);

        let area = gtk4::DrawingArea::new();
        area.set_content_width(CHORD_DRAW_W);
        area.set_content_height(CHORD_DRAW_H);
        let ch_clone = ch.clone();
        let st_clone = Rc::clone(state_rc);
        area.set_draw_func(move |_, cr, w, h| {
            draw_chord(cr, w as f64, h as f64, &ch_clone, &st_clone.borrow());
        });
        card.append(&area);

        let tip = gtk4::Label::new(Some(ch.tip.get(&st.lang)));
        tip.add_css_class("caption");
        tip.add_css_class("dim-label");
        tip.set_wrap(true);
        tip.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        tip.set_max_width_chars(18);
        tip.set_xalign(0.0);
        tip.set_halign(gtk4::Align::Start);
        card.append(&tip);

        let click = gtk4::GestureClick::new();
        let (st_click, rf_click, cid) = (Rc::clone(state_rc), Rc::clone(refresh_cb), ch.id.clone());
        click.connect_released(move |_, _, _, _| {
            st_click.borrow_mut().selected_chord = cid.clone();
            if let Some(f) = rf_click.borrow().as_ref() {
                f();
            }
        });
        card.add_controller(click);
        flow.insert(&card, -1);
    }
    vbox.append(&flow);
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_child(Some(&vbox));
    scroll.upcast()
}

fn build_rhythms(state_rc: &Rc<RefCell<AppState>>, refresh_cb: &RefreshCb) -> gtk4::Widget {
    let st = state_rc.borrow();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_MD);
    vbox.add_css_class("tonus-pad-page");

    for p in &st.rhythms {
        let playing = st.rhythm_playing && st.selected_rhythm == p.id;
        let card = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_SM);
        card.add_css_class("card");
        card.add_css_class("tonus-card-pad");
        if playing {
            card.add_css_class("tonus-card-active");
        }

        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_MD);
        let titles = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let nm = gtk4::Label::new(Some(p.name.get(&st.lang)));
        nm.add_css_class("heading");
        nm.set_wrap(true);
        nm.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        nm.set_xalign(0.0);
        nm.set_halign(gtk4::Align::Start);
        let sub = gtk4::Label::new(Some(p.subtitle.get(&st.lang)));
        sub.add_css_class("caption");
        sub.add_css_class("dim-label");
        sub.set_wrap(true);
        sub.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        sub.set_xalign(0.0);
        sub.set_halign(gtk4::Align::Start);
        titles.append(&nm);
        titles.append(&sub);
        titles.set_hexpand(true);
        row.append(&titles);

        let meta = gtk4::Label::new(Some(&format!("{}/{} · {} BPM", p.time_sig_num, p.time_sig_den, p.bpm as i32)));
        meta.add_css_class("caption");
        meta.add_css_class("numeric");
        meta.add_css_class("dim-label");
        meta.set_valign(gtk4::Align::Center);
        row.append(&meta);

        let play_btn = gtk4::Button::from_icon_name(if playing {
            "media-playback-stop-symbolic"
        } else {
            "media-playback-start-symbolic"
        });
        let btn_tip = if playing {
            st.t("practice", "stop", "Stop")
        } else {
            st.t("practice", "play", "Play")
        };
        let a11y_label = format!("{} {}", btn_tip, p.name.get(&st.lang));
        play_btn.set_tooltip_text(Some(&a11y_label));
        play_btn.update_property(&[gtk4::accessible::Property::Label(&a11y_label)]);
        if playing {
            play_btn.add_css_class("suggested-action");
        }
        let step_count = p.steps.len().max(1);
        let step_ms = ((60_000.0 / p.bpm.max(20.0)) * (p.time_sig_num.max(1) as f64 / step_count as f64)).round().max(120.0) as u64;
        let (st_btn, rf_btn, pid) = (Rc::clone(state_rc), Rc::clone(refresh_cb), p.id.clone());
        play_btn.connect_clicked(move |_| {
            stop_rhythm_timer();
            let start = {
                let mut s = st_btn.borrow_mut();
                if s.rhythm_playing && s.selected_rhythm == pid {
                    s.rhythm_playing = false;
                    s.rhythm_step = -1;
                    false
                } else {
                    s.selected_rhythm = pid.clone();
                    s.rhythm_playing = true;
                    s.rhythm_step = 0;
                    true
                }
            };
            if start {
                let stop_flag = Arc::new(AtomicBool::new(false));
                let thread_flag = Arc::clone(&stop_flag);
                let (st_tick, rf_tick) = (Rc::clone(&st_btn), Rc::clone(&rf_btn));
                RHYTHM_STEP_CB.with(|slot| {
                    *slot.borrow_mut() = Some(Box::new(move || {
                        let active = {
                            let mut s = st_tick.borrow_mut();
                            if !s.rhythm_playing {
                                false
                            } else {
                                s.rhythm_step = ((s.rhythm_step + 1) as usize % step_count) as i32;
                                true
                            }
                        };
                        if active {
                            if let Some(f) = rf_tick.borrow().as_ref() { f(); }
                        }
                    }));
                });
                RHYTHM_STOP.with(|slot| *slot.borrow_mut() = Some(stop_flag));
                std::thread::spawn(move || {
                    while !thread_flag.load(Ordering::Acquire) {
                        std::thread::sleep(Duration::from_millis(step_ms));
                        if thread_flag.load(Ordering::Acquire) { break; }
                        let f_flag = Arc::clone(&thread_flag);
                        glib::MainContext::default().invoke(move || {
                            if f_flag.load(Ordering::Acquire) { return; }
                            RHYTHM_STEP_CB.with(|slot| {
                                if let Some(f) = slot.borrow().as_ref() { f(); }
                            });
                        });
                    }
                });
            }
            if let Some(f) = rf_btn.borrow().as_ref() {
                f();
            }
        });
        row.append(&play_btn);
        card.append(&row);

        let steps_box = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_XS);
        steps_box.set_homogeneous(true);
        for (idx, step) in p.steps.iter().enumerate() {
            let slot = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
            slot.add_css_class("card");
            slot.add_css_class("tonus-step-slot");
            if playing && st.rhythm_step == idx as i32 {
                slot.add_css_class("tonus-step-active");
            }
            let l1 = gtk4::Label::new(Some(&step.label));
            l1.add_css_class("caption");
            l1.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            let kind_disp = if step.kind == "P" { "p" } else { step.kind.as_str() };
            let l2 = gtk4::Label::new(Some(kind_disp));
            l2.add_css_class(if step.accent { "heading" } else { "body" });
            l2.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            slot.append(&l1);
            slot.append(&l2);
            steps_box.append(&slot);
        }
        card.append(&steps_box);
        vbox.append(&card);
    }
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_child(Some(&vbox));
    scroll.upcast()
}

fn build_settings(state_rc: &Rc<RefCell<AppState>>, theme_cb: &RefreshCb) -> gtk4::Widget {
    let st = state_rc.borrow();
    let page = adw::PreferencesPage::new();
    let g1 = adw::PreferencesGroup::new();
    g1.set_title(&esc_markup(&st.t("settings", "appearanceSection", "Appearance")));

    let lang_labels: Vec<&str> = crate::state::SUPPORTED_LANGS.iter().map(|(_, lbl)| *lbl).collect();
    let lang_model = gtk4::StringList::new(&lang_labels);
    let lang_row = adw::ComboRow::new();
    lang_row.set_title(&esc_markup(&st.t("settings", "language", "Language")));
    lang_row.set_model(Some(&lang_model));
    let cur_lang = crate::state::normalize_lang(&st.lang);
    lang_row.set_selected(
        crate::state::SUPPORTED_LANGS
            .iter()
            .position(|(code, _)| *code == cur_lang)
            .unwrap_or(0) as u32,
    );
    let (st_l, th_l) = (Rc::clone(state_rc), Rc::clone(theme_cb));
    lang_row.connect_selected_notify(move |row| {
        if let Some(&(code, _)) = crate::state::SUPPORTED_LANGS.get(row.selected() as usize) {
            if st_l.borrow().lang != code {
                st_l.borrow_mut().lang = code.into();
                if let Some(f) = th_l.borrow().as_ref() { f(); }
            }
        }
    });
    g1.add(&lang_row);

    let themes = ["emerald", "amber", "paper", "cobalt"];
    let theme_labels: Vec<String> = themes.iter().map(|t| st.t("themes", t, t)).collect();
    let theme_refs: Vec<&str> = theme_labels.iter().map(|s| s.as_str()).collect();
    let theme_model = gtk4::StringList::new(&theme_refs);
    let theme_row = adw::ComboRow::new();
    theme_row.set_title(&esc_markup(&st.t("settings", "theme", "Theme")));
    theme_row.set_model(Some(&theme_model));
    theme_row.set_selected(themes.iter().position(|&t| t == st.theme).unwrap_or(0) as u32);
    let (st_t, th_t) = (Rc::clone(state_rc), Rc::clone(theme_cb));
    theme_row.connect_selected_notify(move |row| {
        if let Some(&th) = themes.get(row.selected() as usize) {
            if st_t.borrow().theme != th {
                st_t.borrow_mut().theme = th.into();
                if let Some(f) = th_t.borrow().as_ref() { f(); }
            }
        }
    });
    g1.add(&theme_row);

    let headstocks = ["acoustic", "electric", "classical", "minimal"];
    let hs_labels: Vec<String> = headstocks.iter().map(|h| st.t("headstock", h, h)).collect();
    let hs_refs: Vec<&str> = hs_labels.iter().map(|s| s.as_str()).collect();
    let hs_model = gtk4::StringList::new(&hs_refs);
    let hs_row = adw::ComboRow::new();
    hs_row.set_title(&esc_markup(&st.t("settings", "headstockStyle", "Headstock Style")));
    hs_row.set_model(Some(&hs_model));
    hs_row.set_selected(headstocks.iter().position(|&h| h == st.headstock).unwrap_or(0) as u32);
    let st_hs = Rc::clone(state_rc);
    hs_row.connect_selected_notify(move |row| {
        if let Some(&hs) = headstocks.get(row.selected() as usize) {
            st_hs.borrow_mut().headstock = hs.into();
        }
    });
    g1.add(&hs_row);

    let lh_row = adw::SwitchRow::new();
    lh_row.set_title(&esc_markup(&st.t("settings", "leftHandedTitle", "Left-Handed Mirror")));
    lh_row.set_active(st.left_handed);
    let st_lh = Rc::clone(state_rc);
    lh_row.connect_active_notify(move |sw| st_lh.borrow_mut().left_handed = sw.is_active());
    g1.add(&lh_row);
    page.add(&g1);

    let g2 = adw::PreferencesGroup::new();
    g2.set_title(&esc_markup(&st.t("settings", "feedbackSection", "Detection & Feedback")));
    let a4_adj = gtk4::Adjustment::new(st.a4_hz as f64, 415.0, 466.0, 1.0, 5.0, 0.0);
    let a4_row = adw::SpinRow::new(Some(&a4_adj), 1.0, 0);
    a4_row.set_title(&esc_markup(&st.t("settings", "a4Title", "A4 Reference")));
    let temp_sub = if st.sweetened {
        st.t("settings", "tempSweetened", "Sweetened")
    } else {
        st.t("settings", "tempEqual", "Equal")
    };
    a4_row.set_subtitle(&esc_markup(&format!("{temp_sub} · 415–466 Hz")));
    let st_a4 = Rc::clone(state_rc);
    a4_row.connect_value_notify(move |row| {
        let hz = row.value().round().clamp(415.0, 466.0) as u32;
        let mut s = st_a4.borrow_mut();
        s.a4_hz = hz;
        s.dsp_a4_milli_hz.store(hz * 1000, std::sync::atomic::Ordering::Relaxed);
    });
    g2.add(&a4_row);

    let temp_labels = [
        st.t("settings", "tempEqual", "Equal"),
        st.t("settings", "tempSweetened", "Sweetened"),
    ];
    let temp_refs: Vec<&str> = temp_labels.iter().map(|s| s.as_str()).collect();
    let temp_model = gtk4::StringList::new(&temp_refs);
    let temp_row = adw::ComboRow::new();
    temp_row.set_title(&esc_markup(&st.t("settings", "temperamentTitle", "Temperament")));
    temp_row.set_model(Some(&temp_model));
    temp_row.set_selected(if st.sweetened { 1 } else { 0 });
    let (st_tp, a4_ref) = (Rc::clone(state_rc), a4_row.clone());
    temp_row.connect_selected_notify(move |row| {
        let is_sw = row.selected() == 1;
        let mut s = st_tp.borrow_mut();
        s.sweetened = is_sw;
        s.dsp_temperament.store(if is_sw { 4 } else { 0 }, Ordering::Relaxed);
        let label = if is_sw {
            s.t("settings", "tempSweetened", "Sweetened")
        } else {
            s.t("settings", "tempEqual", "Equal")
        };
        a4_ref.set_subtitle(&esc_markup(&format!("{label} · 415–466 Hz")));
    });
    g2.add(&temp_row);

    let chime_row = adw::SwitchRow::new();
    chime_row.set_title(&esc_markup(&st.t("settings", "chimeTitle", "In-Tune Chime")));
    chime_row.set_active(st.sound_enabled);
    let st_ch = Rc::clone(state_rc);
    chime_row.connect_active_notify(move |sw| st_ch.borrow_mut().sound_enabled = sw.is_active());
    g2.add(&chime_row);

    let tr_row = adw::SwitchRow::new();
    tr_row.set_title(&esc_markup(&st.t("metronome", "trainer", "BPM Ramp")));
    tr_row.set_active(st.trainer_enabled);
    let st_tr = Rc::clone(state_rc);
    tr_row.connect_active_notify(move |sw| st_tr.borrow_mut().trainer_enabled = sw.is_active());
    g2.add(&tr_row);
    page.add(&g2);
    page.upcast()
}

fn build_tuner(
    state_rc: &Rc<RefCell<AppState>>,
    refresh_cb: &RefreshCb,
    tuner_slot: &Rc<RefCell<Option<TunerWidgets>>>,
) -> gtk4::Widget {
    let st = state_rc.borrow();
    let layout = classify(st.win_width as f64, st.win_height as f64, SpinaPosture::Flat);
    let orientation = if layout.size_class >= SpinaSizeClass::Expanded {
        gtk4::Orientation::Horizontal
    } else {
        gtk4::Orientation::Vertical
    };
    let pane_box = gtk4::Box::new(orientation, layout.gutter_px as i32);
    let pad = layout.gutter_px as i32;
    pane_box.set_margin_top(pad);
    pane_box.set_margin_bottom(pad);
    pane_box.set_margin_start(pad);
    pane_box.set_margin_end(pad);
    pane_box.set_homogeneous(orientation == gtk4::Orientation::Horizontal);

    let gauge_card = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_MD);
    gauge_card.add_css_class("card");
    gauge_card.add_css_class("tonus-card-pad");
    let has_pitch = st.signal_state == 5 && st.freq_hz > 0.0;
    let status_lbl = gtk4::Label::new(Some(&direction_label(&st)));
    status_lbl.add_css_class("heading");
    status_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    status_lbl.set_halign(gtk4::Align::Start);
    status_lbl.set_hexpand(true);
    let s_row = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_SM);
    let ref_lbl = gtk4::Label::new(Some(&format!("A4 {} Hz · ±{}¢", st.a4_hz, st.tol_cents as i32)));
    ref_lbl.add_css_class("caption");
    ref_lbl.add_css_class("dim-label");
    ref_lbl.add_css_class("numeric");
    s_row.append(&status_lbl);
    s_row.append(&ref_lbl);
    gauge_card.append(&s_row);

    let gauge_area = gtk4::DrawingArea::new();
    gauge_area.set_content_width(GAUGE_MIN_W);
    gauge_area.set_content_height(GAUGE_MIN_H);
    let st_g = Rc::clone(state_rc);
    gauge_area.set_draw_func(move |_, cr, w, h| draw_gauge(cr, w as f64, h as f64, &st_g.borrow()));
    gauge_card.append(&gauge_area);

    let strobe_area = gtk4::DrawingArea::new();
    strobe_area.set_content_width(GAUGE_MIN_W);
    strobe_area.set_content_height(STROBE_MIN_H);
    let st_s = Rc::clone(state_rc);
    strobe_area.set_draw_func(move |_, cr, w, h| draw_strobe(cr, w as f64, h as f64, &st_s.borrow()));
    gauge_card.append(&strobe_area);

    let readout = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_LG);
    let note_str = if has_pitch {
        format!("{}{}", st.spell(st.detected_midi), st.detected_midi / 12 - 1)
    } else {
        "—".into()
    };
    let note_lbl = gtk4::Label::new(Some(&note_str));
    note_lbl.add_css_class("title-1");
    note_lbl.set_halign(gtk4::Align::Start);
    note_lbl.set_hexpand(true);
    let hz_box = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    let cents_lbl = gtk4::Label::new(Some(&if has_pitch { format!("{:+.1}¢", st.cents) } else { "— ¢".into() }));
    cents_lbl.add_css_class("title-2");
    cents_lbl.add_css_class("numeric");
    cents_lbl.set_halign(gtk4::Align::End);
    let hz_lbl = gtk4::Label::new(Some(&if has_pitch { format!("{:.2} Hz", st.freq_hz) } else { "— Hz".into() }));
    hz_lbl.add_css_class("dim-label");
    hz_lbl.add_css_class("numeric");
    hz_lbl.set_halign(gtk4::Align::End);
    hz_box.append(&cents_lbl);
    hz_box.append(&hz_lbl);
    readout.append(&note_lbl);
    readout.append(&hz_box);
    gauge_card.append(&readout);
    pane_box.append(&gauge_card);

    let hs_card = gtk4::Box::new(gtk4::Orientation::Vertical, GAP_MD);
    hs_card.add_css_class("card");
    hs_card.add_css_class("tonus-card-pad");
    let hs_hdr = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_SM);
    let picker_btn_box = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_XS);
    let picker_name = st
        .current_preset()
        .map(|p| st.localized_preset_name(p))
        .unwrap_or_else(|| "Standard".into());
    let picker_badge = st
        .current_preset()
        .map(|p| st.compact_preset_badge(p))
        .unwrap_or_default();
    let picker_name_lbl = gtk4::Label::new(Some(&picker_name));
    picker_name_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    picker_btn_box.append(&picker_name_lbl);
    if !picker_badge.is_empty() {
        let badge_lbl = gtk4::Label::new(Some(&picker_badge));
        badge_lbl.add_css_class("caption");
        badge_lbl.add_css_class("dim-label");
        picker_btn_box.append(&badge_lbl);
    }
    picker_btn_box.append(&gtk4::Image::from_icon_name("pan-down-symbolic"));
    let picker_btn = gtk4::Button::builder()
        .child(&picker_btn_box)
        .hexpand(true)
        .halign(gtk4::Align::Start)
        .build();
    let (st_pk, rf_pk) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    picker_btn.connect_clicked(move |btn| {
        crate::tuning_picker::show_tuning_picker_dialog(btn.upcast_ref::<gtk4::Widget>(), &st_pk, &rf_pk);
    });
    let mode_btn = gtk4::Button::with_label(&if st.auto_mode {
        st.t("tuner", "autoMode", "Auto")
    } else {
        st.t("tuner", "manualMode", "Manual")
    });
    let (st_m, rf_m) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
    mode_btn.connect_clicked(move |_| {
        {
            let mut s = st_m.borrow_mut();
            s.auto_mode = !s.auto_mode;
            s.sync_dsp_preset();
        }
        if let Some(f) = rf_m.borrow().as_ref() { f(); }
    });
    hs_hdr.append(&picker_btn);
    hs_hdr.append(&mode_btn);
    hs_card.append(&hs_hdr);

    let hs_area = gtk4::DrawingArea::new();
    hs_area.set_vexpand(true);
    let is_chromatic = st
        .current_preset()
        .map(|p| p.headstock_type == "none" || p.strings.is_empty())
        .unwrap_or(false);
    let photo_kind = st.current_preset().and_then(|p| crate::headstock::resolve_photo_kind(p, &st.headstock));

    let photo_with_tex = photo_kind
        .and_then(|kind| crate::headstock::load_texture(kind, st.left_handed).map(|tex| (kind, tex)));
    if is_chromatic {
        let chr = adw::StatusPage::builder()
            .title(st.t("instruments", "chromatic", "Chromatic"))
            .description(format!("C – B · A4 = {} Hz", st.a4_hz))
            .vexpand(true)
            .build();
        hs_card.append(&chr);
    } else if let Some((kind, tex)) = photo_with_tex {
        let aspect = gtk4::AspectFrame::new(0.5, 0.5, 896.0 / 1200.0, false);
        aspect.set_vexpand(true);
        aspect.set_hexpand(true);
        let overlay = gtk4::Overlay::new();
        overlay.add_css_class("tonus-hs-photo-frame");
        overlay.add_css_class(match kind {
            crate::headstock::HeadstockPhotoKind::Acoustic => "tonus-hs-bg-acoustic",
            crate::headstock::HeadstockPhotoKind::Classical => "tonus-hs-bg-classical",
            crate::headstock::HeadstockPhotoKind::Minimal => "tonus-hs-bg-minimal",
            crate::headstock::HeadstockPhotoKind::Electric => "tonus-hs-bg-electric",
            crate::headstock::HeadstockPhotoKind::Bass => "tonus-hs-bg-bass",
            crate::headstock::HeadstockPhotoKind::Ukulele => "tonus-hs-bg-ukulele",
        });
        overlay.set_overflow(gtk4::Overflow::Hidden);
        let pic = gtk4::Picture::for_paintable(&tex);
        pic.set_content_fit(gtk4::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.add_css_class("tonus-photo-min");
        overlay.set_child(Some(&pic));
        hs_area.set_content_width(PHOTO_MIN_W);
        hs_area.set_content_height(PHOTO_MIN_H);
        let st_h = Rc::clone(state_rc);
        hs_area.set_draw_func(move |_, cr, w, h| {
            crate::headstock::draw_photo_overlay(cr, w as f64, h as f64, &st_h.borrow(), kind);
        });
        let click = gtk4::GestureClick::new();
        let (st_peg, rf_peg, hs_ref) = (Rc::clone(state_rc), Rc::clone(refresh_cb), hs_area.clone());
        click.connect_released(move |_, _, x, y| {
            let (w, h) = (hs_ref.width().max(1) as f64, hs_ref.height().max(1) as f64);
            let picked = {
                let s = st_peg.borrow();
                let Some(preset) = s.current_preset() else { return; };
                crate::headstock::hit_test_photo_peg(preset, kind, s.left_handed, w, h, x, y)
            };
            if let Some(idx) = picked {
                let mut s = st_peg.borrow_mut();
                s.auto_mode = false;
                s.matched_idx = idx;
                s.signal_state = 0;
                s.freq_hz = 0.0;
                s.cents = 0.0;
                s.detected_midi = 0;
                s.direction = 0;
                s.sync_dsp_preset();
                drop(s);
                if let Some(f) = rf_peg.borrow().as_ref() { f(); }
            }
        });
        hs_area.add_controller(click);
        overlay.add_overlay(&hs_area);
        aspect.set_child(Some(&overlay));
        hs_card.append(&aspect);
    } else {
        hs_area.set_content_width(EXT_HS_MIN_W);
        hs_area.set_content_height(EXT_HS_MIN_H);
        let st_h = Rc::clone(state_rc);
        hs_area.set_draw_func(move |_, cr, w, h| draw_headstock(cr, w as f64, h as f64, &st_h.borrow()));
        let click = gtk4::GestureClick::new();
        let (st_peg, rf_peg, hs_ref) = (Rc::clone(state_rc), Rc::clone(refresh_cb), hs_area.clone());
        click.connect_released(move |_, _, x, y| {
            let w = hs_ref.width().max(1) as f64;
            let h = hs_ref.height().max(1) as f64;
            let picked = {
                let s = st_peg.borrow();
                let Some(preset) = s.current_preset() else { return; };
                let strings = &preset.strings;
                if strings.is_empty() { return; }
                let is_banjo5 = preset.headstock_type == "4x1" && strings.len() == 5;
                let is_scroll = matches!(preset.instrument.as_str(), "violin" | "viola" | "cello" | "double_bass");
                let is_balalaika = preset.headstock_type == "2x1";
                let is_inline = matches!(preset.headstock_type.as_str(), "4inline" | "5inline" | "6inline")
                    || (s.headstock == "electric" && strings.len() <= 8 && !preset.paired_courses && !is_scroll && !is_balalaika && !is_banjo5)
                    || (strings.len() == 5 && !is_banjo5 && preset.headstock_type != "3x2")
                    || strings.iter().all(|st| st.side == "left");
                let hb = headstock_bounds(w, h);
                let mut left_idx: Vec<usize> = (0..strings.len()).filter(|&i| is_inline || strings[i].side == "left").collect();
                if is_inline { left_idx.sort(); } else { left_idx.sort_by_key(|&i| strings[i].position); }
                let mut right_idx: Vec<usize> = if is_inline { vec![] } else { (0..strings.len()).filter(|&i| strings[i].side != "left").collect() };
                right_idx.sort_by_key(|&i| strings[i].position);
                let mut best = (0usize, f64::MAX);
                for i in 0..strings.len() {
                    let (t, px) = if is_banjo5 && i == 0 {
                        (0.0, hb.cx + hb.body_w * if s.left_handed { 0.22 } else { -0.22 })
                    } else if is_inline {
                        let li = left_idx.iter().position(|&k| k == i).unwrap_or(i);
                        let tf = if strings.len() <= 1 { 0.5 } else { li as f64 / (strings.len() - 1) as f64 };
                        let xb = hb.left + hb.body_w * (0.23 + tf * 0.08);
                        (tf, if s.left_handed { w - xb } else { xb })
                    } else if strings[i].side == "left" {
                        let li = left_idx.iter().position(|&k| k == i).unwrap_or(0);
                        let tf = if left_idx.len() <= 1 { 0.5 } else { li as f64 / (left_idx.len() - 1) as f64 };
                        (tf, hb.cx + hb.body_w * if s.left_handed { 0.22 } else { -0.22 })
                    } else {
                        let ri = right_idx.iter().position(|&k| k == i).unwrap_or(0);
                        let tf = if right_idx.len() <= 1 { 0.5 } else { ri as f64 / (right_idx.len() - 1) as f64 };
                        (tf, hb.cx + hb.body_w * if s.left_handed { -0.22 } else { 0.22 })
                    };
                    let py = if is_banjo5 && i == 0 { hb.y_max + 8.0 } else { hb.y_max - t * (hb.y_max - hb.y_min) };
                    let dist = (x - px).hypot(y - py);
                    if dist < best.1 { best = (i, dist); }
                }
                best.0 as i32
            };
            {
                let mut s = st_peg.borrow_mut();
                s.auto_mode = false;
                s.matched_idx = picked;
                s.signal_state = 0;
                s.freq_hz = 0.0;
                s.cents = 0.0;
                s.detected_midi = 0;
                s.direction = 0;
                s.sync_dsp_preset();
            }
            if let Some(f) = rf_peg.borrow().as_ref() { f(); }
        });
        hs_area.add_controller(click);
        hs_card.append(&hs_area);
    }

    if let Some(preset) = st.current_preset() {
        if preset.paired_courses && preset.strings.len() >= 6 && preset.strings.len() % 2 == 0 {
            let strip = gtk4::FlowBox::new();
            strip.set_selection_mode(gtk4::SelectionMode::None);
            strip.set_row_spacing(4);
            strip.set_column_spacing(6);
            strip.set_halign(gtk4::Align::Center);
            for (course_idx, pair) in preset.strings.chunks_exact(2).enumerate() {
                let card = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
                card.add_css_class("linked");
                for sub in 0..2 {
                    let sdef = &pair[sub];
                    let peg_idx = course_idx * 2 + sub;
                    let lbl = format!("{}{}", st.spell(sdef.midi), sdef.midi.div_euclid(12) - 1);
                    let btn = gtk4::Button::with_label(&lbl);
                    if !st.auto_mode && st.matched_idx == peg_idx as i32 {
                        btn.add_css_class("suggested-action");
                    }
                    let (st_c, rf_c) = (Rc::clone(state_rc), Rc::clone(refresh_cb));
                    btn.connect_clicked(move |_| {
                        {
                            let mut s = st_c.borrow_mut();
                            s.auto_mode = false;
                            s.matched_idx = peg_idx as i32;
                            s.signal_state = 0;
                            s.sync_dsp_preset();
                        }
                        if let Some(f) = rf_c.borrow().as_ref() { f(); }
                    });
                    card.append(&btn);
                }
                strip.insert(&card, -1);
            }
            hs_card.append(&strip);
        }
    }

    let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, GAP_SM);
    footer.add_css_class("tonus-pad-foot");
    let hint = gtk4::Label::new(Some(&st.t("tuner", "autoModeHelp", "Toggle automatic string detection or manual string lock")));
    hint.add_css_class("caption");
    hint.add_css_class("dim-label");
    hint.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    hint.set_halign(gtk4::Align::Start);
    hint.set_hexpand(true);
    let total = st.current_preset().map(|p| p.strings.len()).unwrap_or(0);
    let prog_lbl = gtk4::Label::new(Some(&format!("{}/{} {}", st.tuned.len(), total, st.t("tuner", "tunedProgress", "Tuned"))));
    prog_lbl.add_css_class("caption");
    prog_lbl.add_css_class("numeric");
    footer.append(&hint);
    footer.append(&prog_lbl);
    hs_card.append(&footer);
    pane_box.append(&hs_card);

    *tuner_slot.borrow_mut() = Some(TunerWidgets {
        status_lbl,
        note_lbl,
        cents_lbl,
        hz_lbl,
        gauge_area,
        strobe_area,
        hs_area,
        prog_lbl,
    });

    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_child(Some(&pane_box));
    scroll.upcast()
}
