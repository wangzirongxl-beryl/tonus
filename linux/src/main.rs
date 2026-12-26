mod adaptive;
mod canvas;
mod headstock;
mod state;
mod tuning_picker;
mod views;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use tonus_dsp::pipeline::{RuntimeConfig, TonusPipeline};
use tonus_rt::{SampleRing, TonusRtFrameSnapshot};

use crate::adaptive::{apply_size_class_css, attach_adaptive_breakpoints, tier_spec, SpinaSizeClass, SPINA_ADAPTIVE_CSS, SPINA_TOKENS_CSS};
use crate::state::{load_state, tonus_pw_start, tonus_pw_stop, AppState, RING_CAP};
use crate::views::{build_content_page, RefreshCb, TunerWidgets};

static UI_FRAME_PENDING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static UI_FRAME_CB: RefCell<Option<Box<dyn Fn()>>> = RefCell::new(None);
    static UI_SNAPSHOT_CB: RefCell<Option<Box<dyn FnOnce()>>> = RefCell::new(None);
}

extern "C" fn on_pw_samples(samples: *const f32, n_frames: usize, sr: u32, user_data: *mut c_void) {
    if samples.is_null() || user_data.is_null() || n_frames == 0 {
        return;
    }
    let ring = unsafe { &*(user_data as *const SampleRing<RING_CAP>) };
    ring.set_sample_rate_hz(sr);
    let slice = unsafe { std::slice::from_raw_parts(samples, n_frames) };
    for &s in slice {
        let _ = ring.push(s);
    }
}

fn mic_label(st: &AppState) -> String {
    if st.mic_active {
        st.t("nav", "stopListening", "Stop")
    } else {
        st.t("nav", "startListening", "Listen")
    }
}

const NAV_ROW_GAP: i32 = 10;
const DEFAULT_SIDEBAR_FRAC: f64 = 0.22;
const GTK_TOKENS_CSS: &str = include_str!("../assets/Generated/gtk-tokens.css");
const APP_THEMES_CSS: &str = include_str!("../assets/themes.css");

fn sync_mic_btn_style(btn: &gtk4::Button, is_active: bool) {
    if is_active {
        btn.remove_css_class("suggested-action");
        btn.add_css_class("destructive-action");
    } else {
        btn.remove_css_class("destructive-action");
        btn.add_css_class("suggested-action");
    }
}

fn expand_css_vars(css: &str) -> String {
    let mut vars: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut in_root = false;
    for line in css.lines() {
        let t = line.trim();
        if t.starts_with(":root") && t.contains('{') {
            in_root = true;
            continue;
        }
        if in_root {
            if t.starts_with('}') {
                in_root = false;
                continue;
            }
            if let Some(rest) = t.strip_prefix("--") {
                if let Some((k, v)) = rest.split_once(':') {
                    let key = format!("--{}", k.trim());
                    let val = v.trim().trim_end_matches(';').trim().to_string();
                    if !val.contains("var(") {
                        vars.insert(key, val);
                    }
                }
            }
        }
    }
    let mut out = css.to_string();
    for _ in 0..6 {
        let mut changed = false;
        let mut next = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(idx) = rest.find("var(") {
            next.push_str(&rest[..idx]);
            let after = &rest[idx + 4..];
            let mut depth = 1usize;
            let mut end_pos = None;
            for (i, ch) in after.char_indices() {
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end_pos = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(end) = end_pos {
                let inner = &after[..end];
                let (name, fallback) = match inner.split_once(',') {
                    Some((n, fb)) => (n.trim(), Some(fb.trim())),
                    None => (inner.trim(), None),
                };
                if let Some(resolved) = vars.get(name) {
                    next.push_str(resolved);
                    changed = true;
                } else if let Some(fb) = fallback {
                    next.push_str(fb);
                    changed = true;
                } else {
                    next.push_str(&rest[idx..idx + 4 + end + 1]);
                }
                rest = &after[end + 1..];
            } else {
                next.push_str(&rest[idx..]);
                rest = "";
            }
        }
        next.push_str(rest);
        out = next;
        if !changed {
            break;
        }
    }
    out
}

fn theme_class(theme: &str) -> &'static str {
    match theme {
        "amber" => "tonus-theme-amber",
        "paper" => "tonus-theme-paper",
        "cobalt" => "tonus-theme-cobalt",
        _ => "tonus-theme-emerald",
    }
}

fn apply_window_theme_class(window: &adw::ApplicationWindow, theme: &str) {
    for cls in [
        "tonus-theme-emerald",
        "tonus-theme-amber",
        "tonus-theme-paper",
        "tonus-theme-cobalt",
    ] {
        window.remove_css_class(cls);
    }
    window.add_css_class(theme_class(theme));
}

fn load_app_css() {
    let raw = format!("{SPINA_TOKENS_CSS}\n{SPINA_ADAPTIVE_CSS}\n{GTK_TOKENS_CSS}\n{APP_THEMES_CSS}");
    let css = expand_css_vars(&raw);
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(&css);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
    }
}

fn wire_mic_button(mic_btn: &gtk4::Button, state_rc: &Rc<RefCell<AppState>>) {
    let st_mic = Rc::clone(state_rc);
    mic_btn.connect_clicked(move |btn| {
        let mut s = st_mic.borrow_mut();
        if s.mic_active {
            s.dsp_stop.store(true, Ordering::Release);
            if let Some(jh) = s.dsp_thread.take() {
                let _ = jh.join();
            }
            if !s.pw_handle.is_null() {
                unsafe { tonus_pw_stop(s.pw_handle) };
                s.pw_handle = std::ptr::null_mut();
            }
            s.mic_active = false;
            btn.set_label(&mic_label(&s));
            sync_mic_btn_style(btn, false);
            return;
        }
        let ptr = Arc::as_ptr(&s.pw_ring) as *mut c_void;
        let h = unsafe { tonus_pw_start(on_pw_samples, ptr) };
        if h.is_null() {
            return;
        }
        s.pw_handle = h;
        s.mic_active = true;
        btn.set_label(&mic_label(&s));
        s.dsp_a4_milli_hz.store(s.a4_hz * 1000, Ordering::Relaxed);
        s.dsp_tol_cc.store((s.tol_cents * 100.0) as u32, Ordering::Relaxed);
        s.dsp_temperament.store(if s.sweetened { 4 } else { 0 }, Ordering::Relaxed);
        s.dsp_stop.store(false, Ordering::Release);
        let (ring, mb, stop) = (Arc::clone(&s.pw_ring), Arc::clone(&s.frame_mailbox), Arc::clone(&s.dsp_stop));
        let (a4, tol, temp, psync) = (
            Arc::clone(&s.dsp_a4_milli_hz),
            Arc::clone(&s.dsp_tol_cc),
            Arc::clone(&s.dsp_temperament),
            Arc::clone(&s.dsp_preset_sync),
        );
        s.dsp_thread = Some(std::thread::spawn(move || {
            let Ok(mut pipe) = TonusPipeline::new(48_000) else { return };
            let mut tmp = [0.0f32; 1024];
            let (mut last_a4, mut last_tol, mut last_temp, mut last_pgen) = (0u32, 0u32, u8::MAX, 0u64);
            let mut last_notify = Instant::now();
            while !stop.load(Ordering::Acquire) {
                let n = ring.drain_into(&mut tmp);
                if n > 0 {
                    let (cur_a4, cur_tol, cur_temp) = (
                        a4.load(Ordering::Relaxed),
                        tol.load(Ordering::Relaxed),
                        temp.load(Ordering::Relaxed),
                    );
                    let preset_snap = psync.lock().ok().and_then(|g| {
                        if g.gen != last_pgen {
                            Some((g.gen, g.instrument, g.manual_string_index, g.string_midis.clone()))
                        } else {
                            None
                        }
                    });
                    if cur_a4 != last_a4 || cur_tol != last_tol || cur_temp != last_temp || preset_snap.is_some() {
                        let mut cfg = RuntimeConfig::default();
                        cfg.a4_milli_hz = cur_a4;
                        cfg.tolerance_centi_cents = cur_tol;
                        cfg.temperament = cur_temp;
                        if let Some((pgen, inst, man_idx, midis)) = preset_snap {
                            cfg.instrument = inst;
                            cfg.manual_string_index = man_idx;
                            let count = midis.len().min(cfg.string_midis.len());
                            cfg.num_strings = count as u8;
                            for (i, &m) in midis.iter().take(count).enumerate() {
                                cfg.string_midis[i] = m;
                            }
                            last_pgen = pgen;
                        } else if let Ok(g) = psync.lock() {
                            cfg.instrument = g.instrument;
                            cfg.manual_string_index = g.manual_string_index;
                            let count = g.string_midis.len().min(cfg.string_midis.len());
                            cfg.num_strings = count as u8;
                            for (i, &m) in g.string_midis.iter().take(count).enumerate() {
                                cfg.string_midis[i] = m;
                            }
                        }
                        pipe.set_config(cfg);
                        last_a4 = cur_a4;
                        last_tol = cur_tol;
                        last_temp = cur_temp;
                    }
                    let frame = pipe.process_block(&tmp[..n], None);
                    mb.store(TonusRtFrameSnapshot {
                        frame_index: frame.frame_index,
                        frequency_hz: frame.frequency_hz,
                        target_frequency_hz: frame.target_frequency_hz,
                        cents: frame.cents,
                        confidence: frame.confidence,
                        rms: frame.rms,
                        db: frame.db,
                        detected_midi: frame.detected_midi,
                        matched_string_index: frame.matched_string_index,
                        signal_state: frame.signal_state,
                        direction: frame.direction,
                        in_tune: frame.in_tune as u8,
                        mic_blank_active: frame.mic_blank_active as u8,
                    });
                    if last_notify.elapsed() >= Duration::from_millis(16)
                        && UI_FRAME_PENDING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok()
                    {
                        last_notify = Instant::now();
                        glib::MainContext::default().invoke(|| {
                            UI_FRAME_PENDING.store(false, Ordering::Release);
                            UI_FRAME_CB.with(|slot| {
                                if let Some(f) = slot.borrow().as_ref() { f(); }
                            });
                        });
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(6));
                }
            }
        }));
        sync_mic_btn_style(btn, true);
    });
}

fn schedule_snapshot(window: &adw::ApplicationWindow, nav_split: &adw::NavigationSplitView, out_png: String, win_w: i32, win_h: i32) {
    let (win_ref, split_ref) = (window.clone(), nav_split.clone());
    UI_SNAPSHOT_CB.with(|slot| {
        *slot.borrow_mut() = Some(Box::new(move || {
            let actual_w = win_ref.width();
            let actual_h = win_ref.height();
            let iw = if actual_w > 0 { actual_w } else { win_w };
            let ih = if actual_h > 0 { actual_h } else { win_h };
            let collapsed = iw < tier_spec(SpinaSizeClass::Expanded).min_width_px as i32;
            split_ref.set_collapsed(collapsed);
            split_ref.allocate(iw, ih, -1, None);
            let snap = gtk4::Snapshot::new();
            if let Some(parent) = split_ref.parent() {
                parent.snapshot_child(&split_ref, &snap);
            }
            let Some(node) = snap.to_node() else {
                eprintln!("SNAP ERROR: empty render node ({iw}x{ih})");
                std::process::exit(1);
            };
            let renderer = gtk4::gsk::CairoRenderer::new();
            if let Err(e) = renderer.realize(win_ref.surface().as_ref()) {
                eprintln!("SNAP ERROR: realize failed: {e}");
                std::process::exit(1);
            }
            let rect = gtk4::graphene::Rect::new(0.0, 0.0, iw as f32, ih as f32);
            let tex = renderer.render_texture(&node, Some(&rect));
            let res = tex.save_to_png(&out_png);
            renderer.unrealize();
            if let Err(e) = res {
                eprintln!("SNAP ERROR: save failed: {e}");
                std::process::exit(1);
            }
            eprintln!("SNAP saved {iw}x{ih} -> {out_png}");
            std::process::exit(0);
        }));
    });
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(650));
        glib::MainContext::default().invoke(|| {
            UI_SNAPSHOT_CB.with(|slot| {
                if let Some(f) = slot.borrow_mut().take() { f(); }
            });
        });
    });
}

fn main() {
    let app = adw::Application::builder()
        .application_id("com.lixiaolai.tonus")
        .flags(gtk4::gio::ApplicationFlags::HANDLES_OPEN | gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let state_rc = Rc::new(RefCell::new(load_state()));
        let is_light = state_rc.borrow().theme == "paper";
        adw::StyleManager::default().set_color_scheme(if is_light {
            adw::ColorScheme::ForceLight
        } else {
            adw::ColorScheme::ForceDark
        });
        load_app_css();
        gtk4::Widget::set_default_direction(if crate::state::is_rtl_lang(&state_rc.borrow().lang) {
            gtk4::TextDirection::Rtl
        } else {
            gtk4::TextDirection::Ltr
        });
        if let Some(settings) = gtk4::Settings::default() {
            let cur = settings.gtk_icon_theme_name();
            if cur.as_deref().map(str::is_empty).unwrap_or(true) {
                settings.set_gtk_icon_theme_name(Some("Adwaita"));
            }
        }
        let icon_theme = gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));

        let nav_split = adw::NavigationSplitView::new();
        nav_split.add_css_class("tonus-pane");
        nav_split.set_show_content(true);
        let sidebar_toolbar = adw::ToolbarView::new();
        let sidebar_header = adw::HeaderBar::new();
        sidebar_header.set_title_widget(Some(&adw::WindowTitle::new("Tonus", "")));
        sidebar_toolbar.add_top_bar(&sidebar_header);

        let nav_list = gtk4::ListBox::new();
        nav_list.add_css_class("navigation-sidebar");
        let tabs = [
            ("tuner", "Tuner", "audio-input-microphone-symbolic", "audio-volume-high-symbolic"),
            ("metronome", "Tempo", "alarm-symbolic", "media-playlist-repeat-symbolic"),
            ("chords", "Chords", "view-grid-symbolic", "view-grid-symbolic"),
            ("rhythms", "Strums", "media-playback-start-symbolic", "media-playback-start-symbolic"),
            ("settings", "Settings", "emblem-system-symbolic", "emblem-system-symbolic"),
        ];
        let mut nav_labels: Vec<(&'static str, &'static str, gtk4::Label)> = Vec::new();
        for (id, fallback, primary_icon, fallback_icon) in tabs {
            let row = gtk4::ListBoxRow::new();
            let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, NAV_ROW_GAP);
            row_box.add_css_class("tonus-pad-nav");
            let chosen_icon = match icon_theme.as_ref() {
                Some(theme) if theme.has_icon(primary_icon) => primary_icon,
                _ => fallback_icon,
            };
            row_box.append(&gtk4::Image::from_icon_name(chosen_icon));
            let lbl = gtk4::Label::new(Some(&state_rc.borrow().t("nav", id, fallback)));
            lbl.set_halign(gtk4::Align::Start);
            lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            row_box.append(&lbl);
            nav_labels.push((id, fallback, lbl));
            row.set_child(Some(&row_box));
            row.set_widget_name(id);
            nav_list.append(&row);
        }
        sidebar_toolbar.set_content(Some(&nav_list));
        nav_split.set_sidebar(Some(&adw::NavigationPage::new(&sidebar_toolbar, "Tonus")));

        let content_toolbar = adw::ToolbarView::new();
        let content_header = adw::HeaderBar::new();
        let sidebar_btn = gtk4::Button::from_icon_name("open-menu-symbolic");
        sidebar_btn.set_tooltip_text(Some("Toggle Sidebar"));
        sidebar_btn.update_property(&[gtk4::accessible::Property::Label("Toggle Sidebar")]);
        let ns_sb = nav_split.clone();
        sidebar_btn.connect_clicked(move |_| {
            let showing = ns_sb.shows_content();
            ns_sb.set_show_content(!showing);
        });
        content_header.pack_start(&sidebar_btn);

        let initial_tab = state_rc.borrow().tab.clone();
        let mic_btn = gtk4::Button::with_label(&mic_label(&state_rc.borrow()));
        mic_btn.set_tooltip_text(Some("Toggle Microphone (PipeWire RT)"));
        sync_mic_btn_style(&mic_btn, state_rc.borrow().mic_active);
        mic_btn.set_visible(initial_tab == "tuner");
        content_header.pack_end(&mic_btn);
        content_toolbar.add_top_bar(&content_header);

        let content_page = adw::NavigationPage::new(&content_toolbar, &state_rc.borrow().t("nav", &initial_tab, "Tuner"));
        let refresh_cb: RefreshCb = Rc::new(RefCell::new(None));
        let theme_cb: RefreshCb = Rc::new(RefCell::new(None));
        let tuner_slot: Rc<RefCell<Option<TunerWidgets>>> = Rc::new(RefCell::new(None));

        {
            let (st_r, ct_r, cp_r, mb_r, rf_r, th_r, ts_r) = (
                Rc::clone(&state_rc),
                content_toolbar.clone(),
                content_page.clone(),
                mic_btn.clone(),
                Rc::clone(&refresh_cb),
                Rc::clone(&theme_cb),
                Rc::clone(&tuner_slot),
            );
            *refresh_cb.borrow_mut() = Some(Box::new(move || {
                let (title, is_tuner, is_mic_on) = {
                    let s = st_r.borrow();
                    (s.t("nav", &s.tab, &s.tab), s.tab == "tuner", s.mic_active)
                };
                cp_r.set_title(&title);
                mb_r.set_visible(is_tuner || is_mic_on);
                mb_r.set_label(&mic_label(&st_r.borrow()));
                sync_mic_btn_style(&mb_r, is_mic_on);
                ct_r.set_content(Some(&build_content_page(&st_r, &rf_r, &th_r, &ts_r)));
            }));
        }

        let (win_w, win_h, snap_path) = {
            let s = state_rc.borrow();
            (s.win_width, s.win_height, s.snapshot_path.clone())
        };
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Tonus")
            .default_width(win_w)
            .default_height(win_h)
            .content(&nav_split)
            .build();
        apply_window_theme_class(&window, &state_rc.borrow().theme);
        if !is_light {
            window.add_css_class("tonus-dark");
        }

        {
            let (st_t, win_t, btn_t, rf_t) = (Rc::clone(&state_rc), window.clone(), mic_btn.clone(), Rc::clone(&refresh_cb));
            *theme_cb.borrow_mut() = Some(Box::new(move || {
                let (th, lg, lbl) = {
                    let s = st_t.borrow();
                    for (id, fallback, nav_lbl) in &nav_labels {
                        nav_lbl.set_label(&s.t("nav", id, fallback));
                    }
                    (s.theme.clone(), s.lang.clone(), mic_label(&s))
                };
                gtk4::Widget::set_default_direction(if crate::state::is_rtl_lang(&lg) {
                    gtk4::TextDirection::Rtl
                } else {
                    gtk4::TextDirection::Ltr
                });
                let light = th == "paper";
                adw::StyleManager::default().set_color_scheme(if light { adw::ColorScheme::ForceLight } else { adw::ColorScheme::ForceDark });
                if light { win_t.remove_css_class("tonus-dark"); } else { win_t.add_css_class("tonus-dark"); }
                apply_window_theme_class(&win_t, &th);
                btn_t.set_label(&lbl);
                if let Some(f) = rf_t.borrow().as_ref() { f(); }
            }));
        }

        content_toolbar.set_content(Some(&build_content_page(&state_rc, &refresh_cb, &theme_cb, &tuner_slot)));
        nav_split.set_content(Some(&content_page));

        if let Some(idx) = tabs.iter().position(|(id, _, _, _)| *id == initial_tab) {
            if let Some(row) = nav_list.row_at_index(idx as i32) {
                nav_list.select_row(Some(&row));
            }
        }

        let (st_sel, ns_sel, rf_sel) = (Rc::clone(&state_rc), nav_split.clone(), Rc::clone(&refresh_cb));
        nav_list.connect_row_selected(move |_, row| {
            if let Some(r) = row {
                st_sel.borrow_mut().tab = r.widget_name().to_string();
                if let Some(f) = rf_sel.borrow().as_ref() { f(); }
                ns_sel.set_show_content(true);
            }
        });
        let ns_act = nav_split.clone();
        nav_list.connect_row_activated(move |_, _| ns_act.set_show_content(true));

        let (st_poll, ts_poll) = (Rc::clone(&state_rc), Rc::clone(&tuner_slot));
        UI_FRAME_CB.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move || {
                let mut s = st_poll.borrow_mut();
                if !s.mic_active || s.fixture_locked { return; }
                if let Some(snap) = s.frame_mailbox.load() {
                    s.signal_state = snap.signal_state;
                    s.direction = snap.direction;
                    s.freq_hz = snap.frequency_hz as f64;
                    s.target_hz = snap.target_frequency_hz as f64;
                    s.cents = snap.cents as f64;
                    s.detected_midi = snap.detected_midi;
                    if s.auto_mode {
                        s.matched_idx = snap.matched_string_index;
                    }
                    // Update tuner widgets in place so ScrolledWindow position is preserved.
                    if let Some(w) = ts_poll.borrow().as_ref() {
                        w.update_from_state(&s);
                    }
                }
            }));
        });
        wire_mic_button(&mic_btn, &state_rc);

        apply_size_class_css(&window, win_w as f64, win_h as f64);
        let (st_bp, rf_bp) = (Rc::clone(&state_rc), Rc::clone(&refresh_cb));
        let last_tier = Rc::new(RefCell::new(adaptive::classify(win_w as f64, win_h as f64, adaptive::SpinaPosture::Flat).size_class));
        let sb_vis = sidebar_btn.clone();
        let on_layout = Rc::new(RefCell::new(Box::new(move |layout: adaptive::SpinaAdaptiveLayout, w: i32, h: i32| {
            let mut s = st_bp.borrow_mut();
            s.win_width = w;
            s.win_height = h;
            let on_tuner = s.tab == "tuner";
            drop(s);
            sb_vis.set_visible(layout.size_class < SpinaSizeClass::Expanded);
            let mut prev = last_tier.borrow_mut();
            if *prev != layout.size_class {
                *prev = layout.size_class;
                if on_tuner {
                    if let Some(f) = rf_bp.borrow().as_ref() { f(); }
                }
            }
        }) as Box<dyn Fn(adaptive::SpinaAdaptiveLayout, i32, i32)>));
        attach_adaptive_breakpoints(&window, &nav_split, on_layout);
        let collapsed = win_w < tier_spec(SpinaSizeClass::Expanded).min_width_px as i32;
        nav_split.set_collapsed(collapsed);
        sidebar_btn.set_visible(collapsed);
        nav_split.set_min_sidebar_width(196.0);
        nav_split.set_sidebar_width_fraction(DEFAULT_SIDEBAR_FRAC);
        let st_close = Rc::clone(&state_rc);
        window.connect_close_request(move |_| {
            crate::views::stop_rhythm_timer();
            crate::views::stop_metro_timer();
            st_close.borrow_mut().stop_metro_audio();
            glib::Propagation::Proceed
        });
        window.present();

        if let Some(out_png) = snap_path {
            schedule_snapshot(&window, &nav_split, out_png, win_w, win_h);
        }
    });

    app.run_with_args::<&str>(&[]);
}
