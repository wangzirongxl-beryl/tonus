use gtk4::cairo;

use crate::state::{AppState, ChordDef};

pub fn draw_gauge(cr: &cairo::Context, w: f64, h: f64, st: &AppState) {
    let (ar, ag, ab) = st.accent_rgb();
    let has_pitch = st.signal_state == 5 && st.freq_hz > 0.0;
    let is_light = st.theme == "paper";
    let track = if is_light { 0.72 } else { 0.28 };
    let r = (w * 0.40).min(h * 0.80);
    let cx = w * 0.5;
    let cy = r + 26.0;

    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_source_rgba(track, track, track, 0.7);
    cr.set_line_width(10.0);
    cr.arc(cx, cy, r, (-145.0_f64).to_radians(), (-35.0_f64).to_radians());
    let _ = cr.stroke();

    let tol_span = (st.tol_cents / 50.0) * 55.0;
    cr.set_source_rgba(ar, ag, ab, 0.45);
    cr.arc(cx, cy, r, (-90.0 - tol_span).to_radians(), (-90.0 + tol_span).to_radians());
    let _ = cr.stroke();

    for tick in (-50..=50).step_by(5) {
        let rad = (-90.0 + (tick as f64 / 50.0) * 55.0).to_radians();
        let major = tick % 10 == 0;
        let inner = r - if major { 16.0 } else { 8.0 } - 4.0;
        let outer = r - 4.0;
        if tick == 0 {
            cr.set_source_rgb(ar, ag, ab);
            cr.set_line_width(3.0);
        } else {
            cr.set_source_rgba(0.6, 0.6, 0.6, if major { 0.8 } else { 0.45 });
            cr.set_line_width(1.2);
        }
        cr.move_to(cx + rad.cos() * inner, cy + rad.sin() * inner);
        cr.line_to(cx + rad.cos() * outer, cy + rad.sin() * outer);
        let _ = cr.stroke();
        if tick == -50 || tick == -25 || tick == 0 || tick == 25 || tick == 50 {
            let lbl_r = r - 28.0;
            let text = if tick > 0 { format!("+{tick}") } else { format!("{tick}") };
            cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
            cr.set_font_size(10.0);
            if let Ok(ext) = cr.text_extents(&text) {
                let lbl_y = if tick == 0 {
                    // Place '0' cleanly above the arc apex and needle tip dot so the stem never crosses it.
                    cy - r - 18.0 - ext.height() * 0.5 - ext.y_bearing()
                } else {
                    cy + rad.sin() * lbl_r - ext.height() * 0.5 - ext.y_bearing()
                };
                cr.move_to(
                    cx + rad.cos() * lbl_r - ext.width() * 0.5 - ext.x_bearing(),
                    lbl_y,
                );
                let _ = cr.show_text(&text);
            }
        }
    }

    let clamped = if has_pitch { st.cents.clamp(-50.0, 50.0) } else { 0.0 };
    let n_rad = (-90.0 + (clamped / 50.0) * 55.0).to_radians();
    if has_pitch {
        cr.set_source_rgb(ar, ag, ab);
    } else {
        cr.set_source_rgba(0.55, 0.55, 0.55, 0.6);
    }
    cr.set_line_width(3.5);
    cr.move_to(cx, cy - r * 0.24);
    cr.line_to(cx + n_rad.cos() * (r - 6.0), cy + n_rad.sin() * (r - 6.0));
    let _ = cr.stroke();

    cr.arc(cx + n_rad.cos() * r, cy + n_rad.sin() * r, 7.0, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();
}

pub fn draw_strobe(cr: &cairo::Context, w: f64, h: f64, st: &AppState) {
    let (ar, ag, ab) = st.accent_rgb();
    let has_pitch = st.signal_state == 5 && st.freq_hz > 0.0;
    let cols = 16;
    let step_w = w / cols as f64;
    let (sr, sg, sb) = if !has_pitch || st.direction == 3 {
        (ar, ag, ab)
    } else if st.direction == 1 {
        (0.95, 0.64, 0.18) // flat amber
    } else {
        (0.95, 0.38, 0.36) // sharp coral
    };
    let phase = if has_pitch {
        (st.cents.clamp(-50.0, 50.0) / 50.0) * 2.0
    } else {
        0.0
    };
    let _ = cr.save();
    cr.rectangle(0.0, 0.0, w, h);
    cr.clip();
    let frac_shift = phase.rem_euclid(1.0);
    for i in -1..=cols {
        let x = (i as f64 + frac_shift) * step_w + 2.0;
        let bw = (step_w - 4.0).max(4.0);
        let center_dist = ((x + bw * 0.5) - (w * 0.5)).abs() / (w * 0.5).max(1.0);
        let focus = (1.0 - center_dist * 0.72).clamp(0.22, 1.0);
        let alpha = if has_pitch { 0.90 * focus } else { 0.14 };
        cr.set_source_rgba(sr, sg, sb, alpha);
        cr.rectangle(x, 2.0, bw, (h - 4.0).max(2.0));
        let _ = cr.fill();
    }
    let _ = cr.restore();
    if st.theme == "paper" {
        cr.set_source_rgb(0.1, 0.12, 0.11);
    } else {
        cr.set_source_rgb(0.95, 0.96, 0.96);
    }
    cr.set_line_width(2.0);
    cr.move_to(w * 0.5, 0.0);
    cr.line_to(w * 0.5, h);
    let _ = cr.stroke();
}

pub struct HeadstockBounds {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub cx: f64,
    pub body_w: f64,
    pub body_h: f64,
    pub y_min: f64,
    pub y_max: f64,
}

pub fn headstock_bounds(w: f64, h: f64) -> HeadstockBounds {
    let pad = 16.0;
    let body_h = (h - 2.0 * pad).max(1.0);
    let body_w = (w - 2.0 * pad).min(body_h * 0.68).max(1.0);
    let cx = w * 0.5;
    let left = cx - body_w * 0.5;
    let right = cx + body_w * 0.5;
    let top = pad;
    let bottom = h - pad;
    let nut_y = bottom - 16.0;
    HeadstockBounds {
        left,
        right,
        top,
        bottom,
        cx,
        body_w,
        body_h,
        y_min: top + 42.0,
        y_max: (nut_y - 30.0).max(top + 42.0),
    }
}

struct StudioPalette;

impl StudioPalette {
    const PEG_BACKING: (f64, f64, f64) = (0.047, 0.059, 0.078);
    const PEG_IDLE_FILL: (f64, f64, f64) = (0.078, 0.094, 0.122);
    const PEG_IDLE_STROKE: (f64, f64, f64, f64) = (0.886, 0.910, 0.941, 0.36);
    const PEG_IDLE_TEXT: (f64, f64, f64) = (0.945, 0.961, 0.976);
    const PEG_TUNED_FILL: (f64, f64, f64) = (0.051, 0.184, 0.137);
    const PEG_TUNED_TEXT_LIGHT: (f64, f64, f64) = (0.204, 0.827, 0.600);
    const PEG_SELECTED_FILL: (f64, f64, f64) = (0.973, 0.980, 0.988);
    const PEG_SELECTED_TEXT: (f64, f64, f64) = (0.059, 0.090, 0.165);
    const PEG_SOUNDING_FILL: (f64, f64, f64) = (0.961, 0.620, 0.043);
    const PEG_SOUNDING_STROKE: (f64, f64, f64) = (0.992, 0.902, 0.541);
    const PEG_SOUNDING_TEXT: (f64, f64, f64) = (0.122, 0.075, 0.008);

    const STUDIO_CENTER: (f64, f64, f64) = (0.125, 0.137, 0.157);
    const STUDIO_EDGE: (f64, f64, f64) = (0.059, 0.067, 0.078);

    const MAPLE_TOP: (f64, f64, f64) = (0.808, 0.545, 0.212);
    const MAPLE_MID: (f64, f64, f64) = (0.682, 0.424, 0.145);
    const MAPLE_DARK: (f64, f64, f64) = (0.502, 0.294, 0.090);

    const CHROME_LIGHT: (f64, f64, f64) = (0.886, 0.898, 0.914);
    const CHROME_MID: (f64, f64, f64) = (0.580, 0.604, 0.643);
    const CHROME_DARK: (f64, f64, f64) = (0.290, 0.310, 0.345);

    const BONE_TOP: (f64, f64, f64) = (0.945, 0.925, 0.871);
    const BONE_BOT: (f64, f64, f64) = (0.788, 0.753, 0.671);
    const BRONZE_STRING: (f64, f64, f64) = (0.816, 0.616, 0.424);
    const STEEL_STRING: (f64, f64, f64) = (0.847, 0.867, 0.894);
}

pub fn draw_post_halo(
    cr: &cairo::Context,
    px: f64,
    py: f64,
    radius: f64,
    ar: f64,
    ag: f64,
    ab: f64,
    is_matched: bool,
    is_locked: bool,
    is_selected: bool,
) {
    if !is_matched && !is_selected {
        return;
    }
    let (hr, hg, hb) = if is_locked {
        (ar, ag, ab)
    } else if is_matched {
        StudioPalette::PEG_SOUNDING_FILL
    } else {
        StudioPalette::PEG_SELECTED_FILL
    };
    cr.set_source_rgba(hr, hg, hb, 0.28);
    cr.set_line_width(5.5);
    cr.new_path();
    cr.arc(px, py, radius + 1.5, 0.0, std::f64::consts::TAU);
    let _ = cr.stroke();

    cr.set_source_rgba(hr, hg, hb, 0.95);
    cr.set_line_width(2.2);
    cr.new_path();
    cr.arc(px, py, radius, 0.0, std::f64::consts::TAU);
    let _ = cr.stroke();
}

pub fn draw_note_dial(
    cr: &cairo::Context,
    kx: f64,
    ky: f64,
    dial_r: f64,
    note: &str,
    ar: f64,
    ag: f64,
    ab: f64,
    on_accent: (f64, f64, f64),
    is_light: bool,
    is_matched: bool,
    is_locked: bool,
    is_selected: bool,
    is_tuned: bool,
) {
    // Soft drop shadow
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.48);
    cr.new_path();
    cr.arc(kx, ky + 2.0, dial_r + 1.2, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    // Outer backing ring + state stroke
    let (br, bg, bb) = StudioPalette::PEG_BACKING;
    cr.set_source_rgb(br, bg, bb);
    cr.new_path();
    cr.arc(kx, ky, dial_r + 1.2, 0.0, std::f64::consts::TAU);
    let _ = cr.fill_preserve();

    if is_locked || is_tuned {
        if is_light && is_tuned && !is_locked {
            let (tr, tg, tb) = StudioPalette::PEG_TUNED_TEXT_LIGHT;
            cr.set_source_rgb(tr, tg, tb);
        } else {
            cr.set_source_rgb(ar, ag, ab);
        }
        cr.set_line_width(if is_locked { 2.4 } else { 1.8 });
    } else if is_matched {
        let (sr, sg, sb) = StudioPalette::PEG_SOUNDING_STROKE;
        cr.set_source_rgb(sr, sg, sb);
        cr.set_line_width(2.4);
    } else if is_selected {
        let (wr, wg, wb) = StudioPalette::PEG_SELECTED_FILL;
        cr.set_source_rgb(wr, wg, wb);
        cr.set_line_width(2.2);
    } else {
        let (ir, ig, ib, ia) = StudioPalette::PEG_IDLE_STROKE;
        cr.set_source_rgba(ir, ig, ib, ia);
        cr.set_line_width(1.4);
    }
    let _ = cr.stroke();

    // Inner filled disc
    if is_locked {
        cr.set_source_rgb(ar, ag, ab);
    } else if is_matched {
        let (fr, fg, fb) = StudioPalette::PEG_SOUNDING_FILL;
        cr.set_source_rgb(fr, fg, fb);
    } else if is_selected {
        let (fr, fg, fb) = StudioPalette::PEG_SELECTED_FILL;
        cr.set_source_rgb(fr, fg, fb);
    } else if is_tuned {
        let (fr, fg, fb) = StudioPalette::PEG_TUNED_FILL;
        cr.set_source_rgb(fr, fg, fb);
    } else {
        let (fr, fg, fb) = StudioPalette::PEG_IDLE_FILL;
        cr.set_source_rgba(fr, fg, fb, 0.94);
    }
    cr.new_path();
    cr.arc(kx, ky, (dial_r - 0.8).max(2.0), 0.0, std::f64::consts::TAU);
    let _ = cr.fill();

    // Subtle upper specular highlight arc
    cr.set_source_rgba(1.0, 1.0, 1.0, if is_selected { 0.55 } else { 0.26 });
    cr.set_line_width(1.1);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.new_path();
    cr.arc(kx, ky, (dial_r * 0.72).max(2.0), (-145.0_f64).to_radians(), (-35.0_f64).to_radians());
    let _ = cr.stroke();

    // Crisp note label
    if is_locked {
        cr.set_source_rgb(on_accent.0, on_accent.1, on_accent.2);
    } else if is_matched {
        let (tr, tg, tb) = StudioPalette::PEG_SOUNDING_TEXT;
        cr.set_source_rgb(tr, tg, tb);
    } else if is_selected {
        let (tr, tg, tb) = StudioPalette::PEG_SELECTED_TEXT;
        cr.set_source_rgb(tr, tg, tb);
    } else if is_tuned {
        if is_light {
            let (tr, tg, tb) = StudioPalette::PEG_TUNED_TEXT_LIGHT;
            cr.set_source_rgb(tr, tg, tb);
        } else {
            cr.set_source_rgb(ar, ag, ab);
        }
    } else {
        let (tr, tg, tb) = StudioPalette::PEG_IDLE_TEXT;
        cr.set_source_rgb(tr, tg, tb);
    }
    cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    cr.set_font_size(if note.len() >= 3 {
        dial_r * 0.56
    } else if note.len() > 1 {
        dial_r * 0.72
    } else {
        dial_r * 0.88
    });
    if let Ok(ext) = cr.text_extents(note) {
        cr.move_to(kx - ext.width() * 0.5 - ext.x_bearing(), ky - ext.height() * 0.5 - ext.y_bearing());
        let _ = cr.show_text(note);
    }
}

fn build_headstock_path(cr: &cairo::Context, hb: &HeadstockBounds, h: f64, is_inline: bool, is_balalaika: bool, is_scroll: bool) {
    let (cx, left, right, top, bottom) = (hb.cx, hb.left, hb.right, hb.top, hb.bottom);
    cr.new_path();
    if is_balalaika {
        let nut_half = (hb.body_w * 0.36).max(1.0);
        cr.move_to(cx - nut_half, h);
        cr.line_to(cx - nut_half, bottom);
        cr.line_to(left - 4.0, top + 20.0);
        cr.curve_to(cx - hb.body_w * 0.16, top, cx + hb.body_w * 0.16, top, right + 4.0, top + 20.0);
        cr.line_to(cx + nut_half, bottom);
        cr.line_to(cx + nut_half, h);
        cr.close_path();
    } else if is_scroll {
        let nut_half = (hb.body_w * 0.34).max(1.0);
        cr.move_to(cx - nut_half, h);
        cr.line_to(cx - nut_half, bottom);
        cr.line_to(left + hb.body_w * 0.12, top + 44.0);
        cr.curve_to(left + hb.body_w * 0.16, top + 2.0, right - hb.body_w * 0.16, top + 2.0, right - hb.body_w * 0.12, top + 44.0);
        cr.line_to(cx + nut_half, bottom);
        cr.line_to(cx + nut_half, h);
        cr.close_path();
    } else if is_inline {
        let nut_half = hb.body_w * 0.24;
        cr.move_to(cx - nut_half, h);
        cr.line_to(cx - nut_half, bottom - 20.0);
        cr.curve_to(left + hb.body_w * 0.14, bottom - 40.0, left + hb.body_w * 0.06, bottom - 62.0, left + hb.body_w * 0.08, top + 64.0);
        cr.line_to(left + hb.body_w * 0.34, top + 10.0);
        cr.curve_to(cx, top - 2.0, right - hb.body_w * 0.06, top + 4.0, right - hb.body_w * 0.10, top + 28.0);
        cr.curve_to(right - hb.body_w * 0.22, top + 62.0, right - hb.body_w * 0.08, bottom - 70.0, cx + nut_half, bottom - 20.0);
        cr.line_to(cx + nut_half, h);
        cr.close_path();
    } else {
        let nut_half = (hb.body_w * 0.5 - 12.0).max(1.0);
        cr.move_to(cx - nut_half, h);
        cr.line_to(cx - nut_half, bottom);
        cr.line_to(left + 4.0, top + 24.0);
        cr.curve_to(left + hb.body_w * 0.22, top + 4.0, cx - hb.body_w * 0.16, top, cx, top);
        cr.curve_to(cx + hb.body_w * 0.16, top, right - hb.body_w * 0.22, top + 4.0, right - 4.0, top + 24.0);
        cr.line_to(cx + nut_half, bottom);
        cr.line_to(cx + nut_half, h);
        cr.close_path();
    }
}

fn fill_rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let rad = r.min(w * 0.5).min(h * 0.5);
    cr.new_path();
    cr.arc(x + w - rad, y + rad, rad, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - rad, y + h - rad, rad, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + rad, y + h - rad, rad, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + rad, y + rad, rad, std::f64::consts::PI, std::f64::consts::PI * 1.5);
    cr.close_path();
}

pub fn draw_headstock(cr: &cairo::Context, w: f64, h: f64, st: &AppState) {
    let Some(preset) = st.current_preset() else {
        return;
    };
    let strings = &preset.strings;
    if strings.is_empty() {
        return;
    }
    let (ar, ag, ab) = st.accent_rgb();
    let on_accent = st.on_accent_rgb();
    let is_light = st.theme == "paper";
    let is_scroll = matches!(preset.instrument.as_str(), "violin" | "viola" | "cello" | "double_bass");
    let is_balalaika = preset.headstock_type == "2x1";
    let is_banjo5 = preset.headstock_type == "4x1" && strings.len() == 5;
    let is_maple = preset.instrument == "bass" || is_scroll;
    let is_guitar = preset.instrument == "guitar";
    let (br, bg, bb) = if is_maple {
        StudioPalette::MAPLE_MID
    } else {
        match st.theme.as_str() {
            "amber" => (0.29, 0.17, 0.10),
            "paper" => (0.28, 0.17, 0.11),
            "cobalt" => (0.14, 0.19, 0.28),
            _ => (0.20, 0.13, 0.09),
        }
    };
    let (tr, tg, tb) = if is_maple {
        StudioPalette::MAPLE_DARK
    } else {
        (0.92, 0.87, 0.74)
    };

    let hb = headstock_bounds(w, h);
    let (cx, left, right, top, bottom) = (hb.cx, hb.left, hb.right, hb.top, hb.bottom);
    let is_inline = matches!(preset.headstock_type.as_str(), "4inline" | "5inline" | "6inline")
        || (st.headstock == "electric" && strings.len() <= 8 && !preset.paired_courses && !is_scroll && !is_balalaika && !is_banjo5)
        || (strings.len() == 5 && !is_banjo5 && preset.headstock_type != "3x2")
        || strings.iter().all(|s| s.side == "left");

    // Studio-lit radial spotlight backdrop
    let bg_grad = cairo::RadialGradient::new(cx, h * 0.44, (w.min(h) * 0.08).max(1.0), cx, h * 0.50, (w.max(h) * 0.72).max(1.0));
    let (sc_r, sc_g, sc_b) = StudioPalette::STUDIO_CENTER;
    let (se_r, se_g, se_b) = StudioPalette::STUDIO_EDGE;
    bg_grad.add_color_stop_rgb(0.0, sc_r, sc_g, sc_b);
    bg_grad.add_color_stop_rgb(1.0, se_r, se_g, se_b);
    let _ = cr.set_source(&bg_grad);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    // Soft drop shadow beneath the headstock silhouette
    let _ = cr.save();
    cr.translate(2.5, 6.0);
    build_headstock_path(cr, &hb, h, is_inline, is_balalaika, is_scroll);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.42);
    let _ = cr.fill();
    let _ = cr.restore();

    // Rich woodgrain gradient fill
    build_headstock_path(cr, &hb, h, is_inline, is_balalaika, is_scroll);
    let wood_grad = cairo::LinearGradient::new(left, top, right, bottom);
    if is_maple {
        let (mt_r, mt_g, mt_b) = StudioPalette::MAPLE_TOP;
        let (mm_r, mm_g, mm_b) = StudioPalette::MAPLE_MID;
        let (md_r, md_g, md_b) = StudioPalette::MAPLE_DARK;
        wood_grad.add_color_stop_rgb(0.0, mt_r, mt_g, mt_b);
        wood_grad.add_color_stop_rgb(0.55, mm_r, mm_g, mm_b);
        wood_grad.add_color_stop_rgb(1.0, md_r, md_g, md_b);
    } else {
        wood_grad.add_color_stop_rgb(0.0, (br * 1.18_f64).min(1.0), (bg * 1.14_f64).min(1.0), (bb * 1.10_f64).min(1.0));
        wood_grad.add_color_stop_rgb(0.55, br, bg, bb);
        wood_grad.add_color_stop_rgb(1.0, br * 0.64, bg * 0.62, bb * 0.60);
    }
    let _ = cr.set_source(&wood_grad);
    let _ = cr.fill();

    // Clipped woodgrain striations + studio specular lighting + inner bevel
    let _ = cr.save();
    build_headstock_path(cr, &hb, h, is_inline, is_balalaika, is_scroll);
    cr.clip();

    let grain_cols = 28;
    for idx in 0..grain_cols {
        let gx = left + (idx as f64 / grain_cols as f64) * hb.body_w;
        let sway = (idx as f64 * 0.7).sin() * 3.8;
        if is_maple {
            cr.set_source_rgba(0.0, 0.0, 0.0, if idx % 3 == 0 { 0.09 } else { 0.045 });
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, if idx % 3 == 0 { 0.042 } else { 0.022 });
        }
        cr.set_line_width(if idx % 3 == 0 { 1.3 } else { 0.7 });
        cr.new_path();
        cr.move_to(gx, top);
        cr.curve_to(gx - 3.0, top + hb.body_h * 0.35, gx + 3.0, top + hb.body_h * 0.70, gx + sway, h);
        let _ = cr.stroke();
    }

    // Diagonal studio key-light sheen
    let sheen = cairo::LinearGradient::new(left, top, right, bottom * 0.75);
    sheen.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.14);
    sheen.add_color_stop_rgba(0.38, 1.0, 1.0, 1.0, 0.04);
    sheen.add_color_stop_rgba(0.68, 0.0, 0.0, 0.0, 0.02);
    sheen.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.18);
    let _ = cr.set_source(&sheen);
    cr.rectangle(left, top, hb.body_w, h - top);
    let _ = cr.fill();

    // Inner bevel highlight along silhouette
    build_headstock_path(cr, &hb, h, is_inline, is_balalaika, is_scroll);
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.18);
    cr.set_line_width(3.0);
    let _ = cr.stroke();
    let _ = cr.restore();

    // Crisp outer edge binding
    build_headstock_path(cr, &hb, h, is_inline, is_balalaika, is_scroll);
    cr.set_source_rgba(tr, tg, tb, if is_maple { 0.78 } else { 0.86 });
    cr.set_line_width(2.0);
    let _ = cr.stroke();

    if st.headstock == "classical" && !is_inline && !is_scroll && !is_balalaika {
        let sw = hb.body_w * 0.17;
        let sh = hb.body_h * 0.44;
        let sy = top + hb.body_h * 0.20;
        for sx in [cx - sw - 8.0, cx + 8.0] {
            fill_rounded_rect(cr, sx, sy, sw, sh, 4.0);
            cr.set_source_rgba(0.0, 0.0, 0.0, if is_light { 0.34 } else { 0.62 });
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.12);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        }
    }

    let nut_y = bottom - 16.0;
    let (nut_start, nut_span) = if is_inline {
        let nut_half = hb.body_w * 0.24;
        (cx - nut_half + 5.0, (nut_half * 2.0 - 10.0).max(1.0))
    } else {
        (left + 18.0, (hb.body_w - 36.0).max(1.0))
    };
    let (y_min, y_max) = (hb.y_min, hb.y_max);
    let count = strings.len();

    let mut left_idx: Vec<usize> = (0..count).filter(|&i| is_inline || strings[i].side == "left").collect();
    if is_inline {
        left_idx.sort();
    } else {
        left_idx.sort_by_key(|&i| strings[i].position);
    }
    let mut right_idx: Vec<usize> = if is_inline {
        vec![]
    } else {
        (0..count).filter(|&i| strings[i].side != "left").collect()
    };
    right_idx.sort_by_key(|&i| strings[i].position);

    // Draw crisp bone nut first so strings rest in its slots cleanly
    let nut_w = if is_inline { hb.body_w * 0.50 } else { hb.body_w - 22.0 };
    let nut_x = cx - nut_w * 0.5;
    let nut_h = 9.0;
    let nut_top = nut_y - 4.0;
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.42);
    fill_rounded_rect(cr, nut_x, nut_top + 2.0, nut_w, nut_h, 2.5);
    let _ = cr.fill();

    let nut_grad = cairo::LinearGradient::new(0.0, nut_top, 0.0, nut_top + nut_h);
    let (bt_r, bt_g, bt_b) = StudioPalette::BONE_TOP;
    let (bb_r, bb_g, bb_b) = StudioPalette::BONE_BOT;
    nut_grad.add_color_stop_rgb(0.0, bt_r, bt_g, bt_b);
    nut_grad.add_color_stop_rgb(1.0, bb_r, bb_g, bb_b);
    fill_rounded_rect(cr, nut_x, nut_top, nut_w, nut_h, 2.5);
    let _ = cr.set_source(&nut_grad);
    let _ = cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.45);
    cr.set_line_width(1.0);
    cr.move_to(nut_x + 2.0, nut_top + 1.0);
    cr.line_to(nut_x + nut_w - 2.0, nut_top + 1.0);
    let _ = cr.stroke();

    let dial_r = if count >= 10 {
        (w * 0.048).clamp(10.0, 13.5)
    } else if count >= 7 {
        (w * 0.056).clamp(11.0, 15.0)
    } else {
        (w * 0.068).clamp(12.0, 17.0)
    };
    let mut peg_coords: Vec<(f64, f64)> = Vec::with_capacity(count);
    for (i, sdef) in strings.iter().enumerate() {
        let frac = if count <= 1 {
            0.5
        } else {
            let k = if st.left_handed { count - 1 - i } else { i };
            k as f64 / (count - 1) as f64
        };
        let x_nut = nut_start + frac * nut_span;
        let (t, x_post, x_knob) = if is_banjo5 && i == 0 {
            let px = cx + (right - left) * if st.left_handed { 0.22 } else { -0.22 };
            let kx = if st.left_handed { px + w * 0.16 } else { px - w * 0.16 };
            (0.0, px, kx.clamp(dial_r + 6.0, w - dial_r - 6.0))
        } else if is_inline {
            let li = left_idx.iter().position(|&k| k == i).unwrap_or(i);
            let tf = if count <= 1 { 0.5 } else { li as f64 / (count - 1) as f64 };
            let xbase = left + hb.body_w * (0.23 + tf * 0.08);
            let px = if st.left_handed { w - xbase } else { xbase };
            let kx = if st.left_handed { px + hb.body_w * 0.24 } else { px - hb.body_w * 0.24 };
            (tf, px, kx.clamp(dial_r + 6.0, w - dial_r - 6.0))
        } else if sdef.side == "left" {
            let li = left_idx.iter().position(|&k| k == i).unwrap_or(0);
            let tf = if left_idx.len() <= 1 { 0.5 } else { li as f64 / (left_idx.len() - 1) as f64 };
            let px = cx + (right - left) * if st.left_handed { 0.22 } else { -0.22 };
            let kx = if st.left_handed { px + w * 0.16 } else { px - w * 0.16 };
            (tf, px, kx.clamp(dial_r + 6.0, w - dial_r - 6.0))
        } else {
            let ri = right_idx.iter().position(|&k| k == i).unwrap_or(0);
            let tf = if right_idx.len() <= 1 { 0.5 } else { ri as f64 / (right_idx.len() - 1) as f64 };
            let px = cx + (right - left) * if st.left_handed { -0.22 } else { 0.22 };
            let kx = if st.left_handed { px - w * 0.16 } else { px + w * 0.16 };
            (tf, px, kx.clamp(dial_r + 6.0, w - dial_r - 6.0))
        };
        let y_post = if is_banjo5 && i == 0 {
            y_max + 8.0
        } else {
            y_max - t * (y_max - y_min)
        };
        peg_coords.push((x_knob, y_post));
        let active = st.matched_idx == i as i32 && st.signal_state == 5;
        let is_locked = active && st.direction == 3;
        let selected = !st.auto_mode && st.matched_idx == i as i32;
        let tuned = st.tuned.contains(&sdef.id);
        let line_w = (sdef.gauge as f64 * 0.42).max(1.2) + if active { 0.9 } else { 0.0 };

        // String drop shadow + metallic string continuing from neck bottom through bone nut to post
        cr.set_line_cap(cairo::LineCap::Round);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.42);
        cr.set_line_width(line_w + 0.8);
        cr.move_to(x_nut + 1.2, h);
        cr.line_to(x_nut + 1.2, nut_y);
        cr.line_to(x_post + 1.2, y_post + 1.0);
        let _ = cr.stroke();

        if active {
            cr.set_source_rgb(ar, ag, ab);
        } else if tuned {
            cr.set_source_rgba(ar, ag, ab, 0.88);
        } else if sdef.gauge >= 3 {
            let (sr, sg, sb) = StudioPalette::BRONZE_STRING;
            cr.set_source_rgba(sr, sg, sb, 0.94);
        } else {
            let (sr, sg, sb) = StudioPalette::STEEL_STRING;
            cr.set_source_rgba(sr, sg, sb, 0.94);
        }
        cr.set_line_width(line_w);
        cr.move_to(x_nut, h);
        cr.line_to(x_nut, nut_y);
        cr.line_to(x_post, y_post);
        let _ = cr.stroke();

        // Brushed chrome tuning post (shadow -> outer bushing -> recessed collar -> center cap)
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
        cr.new_path();
        cr.arc(x_post, y_post + 1.6, 9.2, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();

        let (cl_r, cl_g, cl_b) = StudioPalette::CHROME_LIGHT;
        let (cm_r, cm_g, cm_b) = StudioPalette::CHROME_MID;
        let (cd_r, cd_g, cd_b) = StudioPalette::CHROME_DARK;
        let post_grad = cairo::LinearGradient::new(x_post - 9.0, y_post - 9.0, x_post + 9.0, y_post + 9.0);
        post_grad.add_color_stop_rgb(0.0, cl_r, cl_g, cl_b);
        post_grad.add_color_stop_rgb(0.5, cm_r, cm_g, cm_b);
        post_grad.add_color_stop_rgb(1.0, cd_r, cd_g, cd_b);
        cr.new_path();
        cr.arc(x_post, y_post, 9.0, 0.0, std::f64::consts::TAU);
        let _ = cr.set_source(&post_grad);
        let _ = cr.fill_preserve();
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.25);
        cr.set_line_width(0.8);
        let _ = cr.stroke();

        let (pb_r, pb_g, pb_b) = StudioPalette::PEG_BACKING;
        cr.set_source_rgb(pb_r, pb_g, pb_b);
        cr.new_path();
        cr.arc(x_post, y_post, 5.4, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();

        let cap_grad = cairo::LinearGradient::new(x_post - 3.4, y_post - 3.4, x_post + 3.4, y_post + 3.4);
        cap_grad.add_color_stop_rgb(0.0, cl_r, cl_g, cl_b);
        cap_grad.add_color_stop_rgb(1.0, cd_r, cd_g, cd_b);
        cr.new_path();
        cr.arc(x_post, y_post, 3.4, 0.0, std::f64::consts::TAU);
        let _ = cr.set_source(&cap_grad);
        let _ = cr.fill();

        draw_post_halo(cr, x_post, y_post, 11.8, ar, ag, ab, active, is_locked, selected);

        let mut note = st.spell(sdef.midi);
        if preset.paired_courses || strings.len() >= 7 {
            note = format!("{}{}", note, sdef.midi.div_euclid(12) - 1);
        } else if is_guitar && sdef.string_number == 1 && note == "E" {
            note = "e".into();
        }
        draw_note_dial(cr, x_knob, y_post, dial_r, &note, ar, ag, ab, on_accent, is_light, active, is_locked, selected, tuned);
    }

    if preset.paired_courses && peg_coords.len() >= 6 {
        cr.set_source_rgba(ar, ag, ab, 0.45);
        cr.set_line_width(1.6);
        for pair in peg_coords.chunks_exact(2) {
            cr.move_to(pair[0].0, pair[0].1);
            cr.line_to(pair[1].0, pair[1].1);
            let _ = cr.stroke();
        }
    }
}

pub fn transpose_chord_name(name: &str, semitones: i32) -> String {
    if semitones == 0 {
        return name.to_string();
    }
    if let Some((main, bass)) = name.split_once('/') {
        return format!("{}/{}", transpose_single(main, semitones), transpose_single(bass, semitones));
    }
    transpose_single(name, semitones)
}

fn transpose_single(symbol: &str, semitones: i32) -> String {
    const SHARPS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    const FLATS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
    let bytes = symbol.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return symbol.to_string();
    }
    let root_len = if bytes.len() >= 2 && (bytes[1] == b'#' || bytes[1] == b'b') { 2 } else { 1 };
    let root = &symbol[..root_len];
    let suffix = &symbol[root_len..];
    let pc = SHARPS.iter().position(|&r| r == root).or_else(|| FLATS.iter().position(|&r| r == root));
    let Some(base_pc) = pc else {
        return symbol.to_string();
    };
    let next = ((base_pc as i32 + semitones).rem_euclid(12)) as usize;
    let use_flat = root.ends_with('b');
    format!("{}{}", if use_flat { FLATS[next] } else { SHARPS[next] }, suffix)
}

pub fn draw_chord(cr: &cairo::Context, w: f64, h: f64, ch: &ChordDef, st: &AppState) {
    let (ar, ag, ab) = st.accent_rgb();
    let is_light = st.theme == "paper";
    let s_count = ch.frets.len().max(4);
    let left = 26.0;
    let top = 18.0;
    let gw = w - left - 12.0;
    let gh = h - top - 12.0;
    let sdx = gw / (s_count - 1).max(1) as f64;
    let pos_frets = ch
        .frets
        .iter()
        .copied()
        .filter(|&f| f > 0)
        .chain(ch.barre.iter().map(|b| b.fret));
    let min_fret = pos_frets.clone().min().unwrap_or(ch.base_fret);
    let max_fret = pos_frets.max().unwrap_or(ch.base_fret);
    let effective_base = if ch.base_fret > 1 {
        min_fret.min(ch.base_fret)
    } else {
        1
    };
    let fret_span = (max_fret - effective_base + 1).max(4);
    let fdy = gh / fret_span as f64;

    if is_light {
        cr.set_source_rgb(0.15, 0.16, 0.16);
    } else {
        cr.set_source_rgb(0.9, 0.92, 0.92);
    }
    cr.set_line_width(if effective_base <= 1 { 3.5 } else { 1.2 });
    cr.move_to(left, top);
    cr.line_to(left + gw, top);
    let _ = cr.stroke();

    if effective_base > 1 {
        cr.set_font_size(10.0);
        cr.move_to(2.0, top + fdy * 0.6);
        let _ = cr.show_text(&format!("{}fr", effective_base));
    }

    cr.set_source_rgba(0.55, 0.58, 0.58, 0.65);
    cr.set_line_width(1.0);
    for f in 1..=fret_span {
        let y = top + f as f64 * fdy;
        cr.move_to(left, y);
        cr.line_to(left + gw, y);
    }
    for s in 0..s_count {
        let x = left + s as f64 * sdx;
        cr.move_to(x, top);
        cr.line_to(x, top + gh);
    }
    let _ = cr.stroke();

    if let Some(barre) = &ch.barre {
        let rel = (barre.fret - effective_base + 1).clamp(1, fret_span) as f64;
        let bx = left + barre.from_string as f64 * sdx - 4.0;
        let bw = (barre.to_string - barre.from_string) as f64 * sdx + 8.0;
        let by = top + (rel - 0.5) * fdy - 7.0;
        cr.set_source_rgba(ar, ag, ab, 0.42);
        cr.rectangle(bx, by, bw, 14.0);
        let _ = cr.fill();
    }

    for (s, &fret) in ch.frets.iter().enumerate() {
        let x = left + s as f64 * sdx;
        if fret < 0 {
            cr.set_source_rgba(0.6, 0.6, 0.6, 0.85);
            cr.set_font_size(11.0);
            cr.move_to(x - 3.0, 12.0);
            let _ = cr.show_text("x");
        } else if fret == 0 {
            cr.set_source_rgb(ar, ag, ab);
            cr.set_line_width(1.5);
            cr.new_sub_path();
            cr.arc(x, 9.0, 4.0, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
        } else {
            let rel = (fret - effective_base + 1).clamp(1, fret_span) as f64;
            cr.set_source_rgb(ar, ag, ab);
            cr.new_sub_path();
            cr.arc(x, top + (rel - 0.5) * fdy, 7.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transpose_handles_non_ascii_safely() {
        assert_eq!(transpose_chord_name("—", 1), "—");
        assert_eq!(transpose_chord_name("C", 2), "D");
        assert_eq!(transpose_chord_name("Bb/D", 2), "C/E");
    }
}
