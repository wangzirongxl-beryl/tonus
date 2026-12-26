#![allow(dead_code)]

use gtk4::cairo;
use gtk4::gdk;
use gtk4::glib;

use crate::canvas::{draw_note_dial, draw_post_halo};
use crate::state::{AppState, StringDef, TuningPreset};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HeadstockPhotoKind {
    Acoustic,
    Classical,
    Minimal,
    Electric,
    Bass,
    Ukulele,
}

#[derive(Clone, Copy)]
pub struct PegPoint {
    pub post_x: f64,
    pub post_y: f64,
    pub knob_x: f64,
    pub knob_y: f64,
}

pub struct MappedPeg {
    pub index: usize,
    pub def: StringDef,
    pub point: PegPoint,
}

const JPG_ACOUSTIC: &[u8] = include_bytes!("../assets/headstocks/headstock_acoustic.jpg");
const JPG_CLASSICAL: &[u8] = include_bytes!("../assets/headstocks/headstock_classical.jpg");
const JPG_MINIMAL: &[u8] = include_bytes!("../assets/headstocks/headstock_minimal.jpg");
const JPG_ELECTRIC: &[u8] = include_bytes!("../assets/headstocks/headstock_electric.jpg");
const JPG_BASS: &[u8] = include_bytes!("../assets/headstocks/headstock_bass.jpg");
const JPG_UKULELE: &[u8] = include_bytes!("../assets/headstocks/headstock_ukulele.jpg");

pub fn resolve_photo_kind(preset: &TuningPreset, style: &str) -> Option<HeadstockPhotoKind> {
    if preset.headstock_type == "none" || preset.strings.is_empty() {
        return None;
    }
    if preset.instrument == "bass" && preset.headstock_type == "4inline" && preset.strings.len() == 4 {
        return Some(HeadstockPhotoKind::Bass);
    }
    if preset.instrument == "ukulele" && preset.headstock_type == "2x2" && preset.strings.len() == 4 {
        return Some(HeadstockPhotoKind::Ukulele);
    }
    let is_6_guitar = preset.instrument == "guitar"
        && !preset.paired_courses
        && preset.strings.len() == 6
        && (preset.headstock_type == "3x3" || preset.headstock_type == "6inline");
    if !is_6_guitar {
        return None;
    }
    Some(match style {
        "electric" => HeadstockPhotoKind::Electric,
        "classical" => HeadstockPhotoKind::Classical,
        "minimal" => HeadstockPhotoKind::Minimal,
        _ => HeadstockPhotoKind::Acoustic,
    })
}

pub fn load_texture(kind: HeadstockPhotoKind, left_handed: bool) -> Option<gdk::Texture> {
    use gtk4::gdk::prelude::TextureExtManual;
    use gtk4::prelude::TextureExt;
    let raw: &'static [u8] = match kind {
        HeadstockPhotoKind::Acoustic => JPG_ACOUSTIC,
        HeadstockPhotoKind::Classical => JPG_CLASSICAL,
        HeadstockPhotoKind::Minimal => JPG_MINIMAL,
        HeadstockPhotoKind::Electric => JPG_ELECTRIC,
        HeadstockPhotoKind::Bass => JPG_BASS,
        HeadstockPhotoKind::Ukulele => JPG_UKULELE,
    };
    let tex = gdk::Texture::from_bytes(&glib::Bytes::from_static(raw)).ok()?;
    if !left_handed {
        return Some(tex);
    }
    let w = tex.width() as usize;
    let h = tex.height() as usize;
    if w == 0 || h == 0 {
        return Some(tex);
    }
    let stride = w * 4;
    let mut src = vec![0u8; stride * h];
    tex.download(&mut src, stride);
    let mut dst = vec![0u8; stride * h];
    for y in 0..h {
        let row_off = y * stride;
        for x in 0..w {
            let s = row_off + x * 4;
            let d = row_off + (w - 1 - x) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    let flipped = gdk::MemoryTexture::new(
        w as i32,
        h as i32,
        gdk::MemoryFormat::B8g8r8a8Premultiplied,
        &glib::Bytes::from_owned(dst),
        stride,
    );
    Some(flipped.into())
}

fn left_points(kind: HeadstockPhotoKind) -> &'static [PegPoint] {
    const ACOUSTIC: &[PegPoint] = &[
        PegPoint { post_x: 37.8, post_y: 25.0, knob_x: 20.5, knob_y: 25.0 },
        PegPoint { post_x: 39.0, post_y: 43.3, knob_x: 21.5, knob_y: 43.3 },
        PegPoint { post_x: 39.2, post_y: 61.5, knob_x: 22.5, knob_y: 61.5 },
    ];
    const CLASSICAL: &[PegPoint] = &[
        PegPoint { post_x: 40.5, post_y: 33.8, knob_x: 19.5, knob_y: 33.8 },
        PegPoint { post_x: 40.5, post_y: 48.2, knob_x: 19.9, knob_y: 48.2 },
        PegPoint { post_x: 41.2, post_y: 62.8, knob_x: 20.5, knob_y: 62.8 },
    ];
    const MINIMAL: &[PegPoint] = &[
        PegPoint { post_x: 38.0, post_y: 27.0, knob_x: 20.0, knob_y: 27.0 },
        PegPoint { post_x: 38.4, post_y: 43.6, knob_x: 20.6, knob_y: 43.6 },
        PegPoint { post_x: 38.0, post_y: 60.3, knob_x: 20.0, knob_y: 60.3 },
    ];
    const ELECTRIC: &[PegPoint] = &[
        PegPoint { post_x: 56.5, post_y: 15.2, knob_x: 40.0, knob_y: 15.2 },
        PegPoint { post_x: 53.0, post_y: 25.0, knob_x: 35.6, knob_y: 25.0 },
        PegPoint { post_x: 49.2, post_y: 35.2, knob_x: 32.0, knob_y: 35.2 },
        PegPoint { post_x: 45.2, post_y: 45.4, knob_x: 28.5, knob_y: 45.4 },
        PegPoint { post_x: 41.2, post_y: 55.5, knob_x: 25.0, knob_y: 55.5 },
        PegPoint { post_x: 37.2, post_y: 65.5, knob_x: 21.4, knob_y: 65.5 },
    ];
    const BASS: &[PegPoint] = &[
        PegPoint { post_x: 54.4, post_y: 20.6, knob_x: 31.9, knob_y: 20.6 },
        PegPoint { post_x: 49.4, post_y: 36.2, knob_x: 27.2, knob_y: 36.2 },
        PegPoint { post_x: 44.5, post_y: 51.8, knob_x: 22.6, knob_y: 51.8 },
        PegPoint { post_x: 39.5, post_y: 67.5, knob_x: 17.4, knob_y: 67.5 },
    ];
    const UKULELE: &[PegPoint] = &[
        PegPoint { post_x: 37.2, post_y: 28.5, knob_x: 17.8, knob_y: 28.5 },
        PegPoint { post_x: 38.2, post_y: 57.0, knob_x: 18.8, knob_y: 57.0 },
    ];
    match kind {
        HeadstockPhotoKind::Acoustic => ACOUSTIC,
        HeadstockPhotoKind::Classical => CLASSICAL,
        HeadstockPhotoKind::Minimal => MINIMAL,
        HeadstockPhotoKind::Electric => ELECTRIC,
        HeadstockPhotoKind::Bass => BASS,
        HeadstockPhotoKind::Ukulele => UKULELE,
    }
}

fn right_points(kind: HeadstockPhotoKind) -> &'static [PegPoint] {
    const ACOUSTIC: &[PegPoint] = &[
        PegPoint { post_x: 63.5, post_y: 25.0, knob_x: 81.5, knob_y: 25.0 },
        PegPoint { post_x: 62.4, post_y: 43.3, knob_x: 80.5, knob_y: 43.3 },
        PegPoint { post_x: 62.2, post_y: 61.5, knob_x: 79.5, knob_y: 61.5 },
    ];
    const CLASSICAL: &[PegPoint] = &[
        PegPoint { post_x: 60.5, post_y: 33.8, knob_x: 82.6, knob_y: 33.8 },
        PegPoint { post_x: 60.5, post_y: 48.2, knob_x: 81.9, knob_y: 48.2 },
        PegPoint { post_x: 60.2, post_y: 62.8, knob_x: 81.2, knob_y: 62.8 },
    ];
    const MINIMAL: &[PegPoint] = &[
        PegPoint { post_x: 63.0, post_y: 27.0, knob_x: 80.9, knob_y: 27.0 },
        PegPoint { post_x: 62.4, post_y: 43.6, knob_x: 80.4, knob_y: 43.6 },
        PegPoint { post_x: 62.8, post_y: 60.3, knob_x: 80.6, knob_y: 60.3 },
    ];
    const UKULELE: &[PegPoint] = &[
        PegPoint { post_x: 63.0, post_y: 28.5, knob_x: 82.2, knob_y: 28.5 },
        PegPoint { post_x: 62.0, post_y: 57.0, knob_x: 81.2, knob_y: 57.0 },
    ];
    match kind {
        HeadstockPhotoKind::Acoustic => ACOUSTIC,
        HeadstockPhotoKind::Classical => CLASSICAL,
        HeadstockPhotoKind::Minimal => MINIMAL,
        HeadstockPhotoKind::Ukulele => UKULELE,
        HeadstockPhotoKind::Electric | HeadstockPhotoKind::Bass => &[],
    }
}

pub fn map_photo_pegs(preset: &TuningPreset, kind: HeadstockPhotoKind, left_handed: bool) -> Vec<MappedPeg> {
    let mirror = |pt: PegPoint| {
        if left_handed {
            PegPoint { post_x: 100.0 - pt.post_x, post_y: pt.post_y, knob_x: 100.0 - pt.knob_x, knob_y: pt.knob_y }
        } else {
            pt
        }
    };
    let indexed: Vec<(usize, &StringDef)> = preset.strings.iter().enumerate().collect();
    let lpts = left_points(kind);
    let rpts = right_points(kind);
    let (left_strs, right_strs): (Vec<_>, Vec<_>) = if matches!(kind, HeadstockPhotoKind::Electric | HeadstockPhotoKind::Bass) {
        let mut s = indexed;
        s.sort_by_key(|(i, d)| if d.string_number > 0 { d.string_number } else { preset.strings.len() as i32 - *i as i32 });
        (s, vec![])
    } else {
        let mut by_l: Vec<_> = indexed.iter().copied().filter(|(_, d)| d.side == "left").collect();
        by_l.sort_by(|a, b| b.1.position.cmp(&a.1.position));
        let mut by_r: Vec<_> = indexed.iter().copied().filter(|(_, d)| d.side != "left").collect();
        by_r.sort_by(|a, b| b.1.position.cmp(&a.1.position));
        if by_l.len() == lpts.len() && by_r.len() == rpts.len() {
            (by_l, by_r)
        } else {
            let mut desc = indexed;
            desc.sort_by(|a, b| b.1.string_number.cmp(&a.1.string_number));
            let split = lpts.len().min(desc.len());
            let mut l: Vec<_> = desc[..split].to_vec();
            l.reverse();
            (l, desc[split..].to_vec())
        }
    };
    let mut out = Vec::new();
    for (i, (idx, def)) in left_strs.into_iter().enumerate() {
        if i < lpts.len() {
            out.push(MappedPeg { index: idx, def: def.clone(), point: mirror(lpts[i]) });
        }
    }
    for (i, (idx, def)) in right_strs.into_iter().enumerate() {
        if i < rpts.len() {
            out.push(MappedPeg { index: idx, def: def.clone(), point: mirror(rpts[i]) });
        }
    }
    out
}

pub fn draw_photo_overlay(cr: &cairo::Context, w: f64, h: f64, st: &AppState, kind: HeadstockPhotoKind) {
    let Some(preset) = st.current_preset() else { return; };
    let (ar, ag, ab) = st.accent_rgb();
    let on_accent = st.on_accent_rgb();
    let is_light = st.theme == "paper";
    let has_pitch = st.signal_state == 5 && st.freq_hz > 0.0;
    let pegs = map_photo_pegs(preset, kind, st.left_handed);
    let dial_r = match kind {
        HeadstockPhotoKind::Electric => (w * 0.056).clamp(11.0, 17.0),
        HeadstockPhotoKind::Bass => (w * 0.068).clamp(13.0, 21.0),
        _ => (w * 0.066).clamp(13.0, 20.0),
    };

    // Subtle studio edge vignette so the photo blends seamlessly into the dark frame
    let vignette = cairo::RadialGradient::new(
        w * 0.5,
        h * 0.48,
        (w.max(h) * 0.34).max(1.0),
        w * 0.5,
        h * 0.48,
        (w.max(h) * 0.72).max(1.0),
    );
    vignette.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
    vignette.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.42);
    let _ = cr.set_source(&vignette);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();

    let post_halo_r = (w * 0.048).clamp(10.0, 16.0);
    for peg in pegs {
        let is_selected = !st.auto_mode && st.matched_idx == peg.index as i32;
        let is_matched = has_pitch && st.matched_idx == peg.index as i32;
        let is_locked = is_matched && st.direction == 3;
        let is_tuned = st.tuned.contains(&peg.def.id);
        let px = w * peg.point.post_x / 100.0;
        let py = h * peg.point.post_y / 100.0;
        let kx = w * peg.point.knob_x / 100.0;
        let ky = h * peg.point.knob_y / 100.0;

        draw_post_halo(cr, px, py, post_halo_r, ar, ag, ab, is_matched, is_locked, is_selected);

        let mut note = st.spell(peg.def.midi);
        if preset.paired_courses || preset.strings.len() >= 7 {
            note = format!("{}{}", note, peg.def.midi.div_euclid(12) - 1);
        } else if preset.instrument == "guitar" && peg.def.string_number == 1 && note == "E" {
            note = "e".into();
        }
        draw_note_dial(cr, kx, ky, dial_r, &note, ar, ag, ab, on_accent, is_light, is_matched, is_locked, is_selected, is_tuned);
    }
}

pub fn hit_test_photo_peg(preset: &TuningPreset, kind: HeadstockPhotoKind, left_handed: bool, w: f64, h: f64, x: f64, y: f64) -> Option<i32> {
    let pegs = map_photo_pegs(preset, kind, left_handed);
    let max_dist = (w * 0.11).max(24.0);
    let mut best: Option<(i32, f64)> = None;
    for peg in pegs {
        let dk = (x - w * peg.point.knob_x / 100.0).hypot(y - h * peg.point.knob_y / 100.0);
        let dp = (x - w * peg.point.post_x / 100.0).hypot(y - h * peg.point.post_y / 100.0);
        let dist = dk.min(dp);
        if dist <= max_dist && best.map(|(_, b)| dist < b).unwrap_or(true) {
            best = Some((peg.index as i32, dist));
        }
    }
    best.map(|(idx, _)| idx)
}
