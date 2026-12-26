#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

pub mod spina_adaptive {
    include!("../generated/spina_adaptive.rs");
}

pub use spina_adaptive::{classify, tier_spec, SpinaAdaptiveLayout, SpinaPosture, SpinaSizeClass};

pub const SPINA_TOKENS_CSS: &str = include_str!("../generated/spina-tokens.generated.css");
pub const SPINA_ADAPTIVE_CSS: &str = include_str!("../generated/spina-adaptive.generated.css");

const ALL_SIZE_CLASSES: [&str; 5] = [
    "spina-size-cover",
    "spina-size-compact",
    "spina-size-medium-fold",
    "spina-size-expanded",
    "spina-size-wide",
];

pub fn size_class_css_name(sc: SpinaSizeClass) -> &'static str {
    match sc {
        SpinaSizeClass::Cover => "spina-size-cover",
        SpinaSizeClass::Compact => "spina-size-compact",
        SpinaSizeClass::MediumFold => "spina-size-medium-fold",
        SpinaSizeClass::Expanded => "spina-size-expanded",
        SpinaSizeClass::Wide => "spina-size-wide",
    }
}

pub fn apply_size_class_css(window: &adw::ApplicationWindow, width_px: f64, height_px: f64) -> SpinaAdaptiveLayout {
    let layout = classify(width_px, height_px, SpinaPosture::Flat);
    for cls in ALL_SIZE_CLASSES {
        window.remove_css_class(cls);
    }
    window.add_css_class(size_class_css_name(layout.size_class));
    window.add_css_class("spina-posture-flat");
    layout
}

fn current_dims(window: &adw::ApplicationWindow) -> (f64, f64) {
    let w = if window.width() > 0 {
        window.width()
    } else {
        window.default_width().max(1)
    };
    let h = if window.height() > 0 {
        window.height()
    } else {
        window.default_height().max(1)
    };
    (w as f64, h as f64)
}

pub fn attach_adaptive_breakpoints(
    window: &adw::ApplicationWindow,
    nav_split: &adw::NavigationSplitView,
    on_layout_change: Rc<RefCell<Box<dyn Fn(SpinaAdaptiveLayout, i32, i32)>>>,
) {
    let expanded_min = tier_spec(SpinaSizeClass::Expanded).min_width_px as f64;
    let initial_w = current_dims(window).0;
    nav_split.set_collapsed(initial_w < expanded_min);

    // Attach breakpoints for every adaptive tier boundary (375, 600, 840, 1200px).
    let tiers = [
        SpinaSizeClass::Compact,
        SpinaSizeClass::MediumFold,
        SpinaSizeClass::Expanded,
        SpinaSizeClass::Wide,
    ];
    for tier in tiers {
        let min_px = tier_spec(tier).min_width_px as f64;
        let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MinWidth,
            min_px,
            adw::LengthUnit::Px,
        ));
        let (win_on, split_on, cb_on) = (window.clone(), nav_split.clone(), Rc::clone(&on_layout_change));
        bp.connect_apply(move |_| {
            let (w, h) = current_dims(&win_on);
            split_on.set_collapsed(w < expanded_min);
            let layout = apply_size_class_css(&win_on, w, h);
            (cb_on.borrow())(layout, w as i32, h as i32);
        });
        let (win_off, split_off, cb_off) = (window.clone(), nav_split.clone(), Rc::clone(&on_layout_change));
        bp.connect_unapply(move |_| {
            let (w, h) = current_dims(&win_off);
            split_off.set_collapsed(w < expanded_min);
            let layout = apply_size_class_css(&win_off, w, h);
            (cb_off.borrow())(layout, w as i32, h as i32);
        });
        window.add_breakpoint(bp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spina_adaptive_css_has_zero_media_queries() {
        assert!(!SPINA_ADAPTIVE_CSS.contains("@media"));
        assert!(SPINA_ADAPTIVE_CSS.contains("window.spina-size-cover"));
        assert!(SPINA_ADAPTIVE_CSS.contains("window.spina-size-wide"));
    }

    #[test]
    fn spina_adaptive_tiers_match_contract() {
        assert_eq!(classify(360.0, 780.0, SpinaPosture::Flat).size_class, SpinaSizeClass::Cover);
        assert_eq!(classify(393.0, 852.0, SpinaPosture::Flat).size_class, SpinaSizeClass::Compact);
        assert_eq!(classify(640.0, 480.0, SpinaPosture::Flat).size_class, SpinaSizeClass::MediumFold);
        assert_eq!(classify(1140.0, 740.0, SpinaPosture::Flat).size_class, SpinaSizeClass::Expanded);
        assert_eq!(classify(1440.0, 900.0, SpinaPosture::Flat).size_class, SpinaSizeClass::Wide);
        assert_eq!(classify(f64::NAN, -10.0, SpinaPosture::Flat).size_class, SpinaSizeClass::Cover);
        assert_eq!(size_class_css_name(SpinaSizeClass::MediumFold), "spina-size-medium-fold");
    }
}
