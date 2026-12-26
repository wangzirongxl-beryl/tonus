use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::state::{
    preset_category_of, preset_family_of, preset_variant_of, AppState, TuningPreset,
    CATEGORY_ORDER, CUSTOM_INSTRUMENT_IDS,
};
use crate::views::RefreshCb;

#[derive(Clone)]
struct CustomDraft {
    id: Option<String>,
    name: String,
    instrument: String,
    paired_courses: bool,
    midis: Vec<i32>,
}

fn default_midis_for(instrument: &str) -> Vec<i32> {
    match instrument {
        "bass" => vec![28, 33, 38, 43],
        "ukulele" => vec![67, 60, 64, 69],
        "violin" => vec![55, 62, 69, 76],
        "viola" => vec![48, 55, 62, 69],
        "cello" => vec![36, 43, 50, 57],
        "double_bass" => vec![28, 33, 38, 43],
        "banjo" => vec![67, 50, 55, 59, 62],
        "mandolin" => vec![55, 62, 69, 76],
        "cavaquinho" => vec![62, 67, 71, 74],
        "balalaika" => vec![64, 64, 69],
        _ => vec![40, 45, 50, 55, 59, 64],
    }
}

fn build_note_chips_flow(st: &AppState, preset: &TuningPreset) -> gtk4::FlowBox {
    let flow = gtk4::FlowBox::new();
    flow.set_selection_mode(gtk4::SelectionMode::None);
    flow.set_row_spacing(4);
    flow.set_column_spacing(4);
    flow.set_homogeneous(false);
    flow.set_min_children_per_line(1);
    flow.set_max_children_per_line(12);

    if preset.strings.is_empty() {
        let lbl = gtk4::Label::new(Some("C – B"));
        lbl.add_css_class("caption");
        lbl.add_css_class("dim-label");
        lbl.add_css_class("numeric");
        flow.insert(&lbl, -1);
        return flow;
    }

    if preset.paired_courses && preset.strings.len() >= 6 && preset.strings.len() % 2 == 0 {
        for pair in preset.strings.chunks_exact(2) {
            let a = &pair[0];
            let b = &pair[1];
            let txt = format!(
                "{}{}|{}{}",
                st.spell(a.midi),
                a.midi.div_euclid(12) - 1,
                st.spell(b.midi),
                b.midi.div_euclid(12) - 1
            );
            let badge = gtk4::Label::new(Some(&txt));
            badge.add_css_class("caption");
            badge.add_css_class("numeric");
            badge.add_css_class("tonus-note-badge");
            flow.insert(&badge, -1);
        }
    } else {
        for s in &preset.strings {
            let txt = format!("{}{}", st.spell(s.midi), s.midi.div_euclid(12) - 1);
            let badge = gtk4::Label::new(Some(&txt));
            badge.add_css_class("caption");
            badge.add_css_class("numeric");
            badge.add_css_class("tonus-note-badge");
            flow.insert(&badge, -1);
        }
    }
    flow
}

fn build_preset_action_row(
    preset: &TuningPreset,
    state_rc: &Rc<RefCell<AppState>>,
    refresh_cb: &RefreshCb,
    dialog: &adw::Dialog,
    nav: &adw::NavigationView,
) -> adw::ActionRow {
    let st = state_rc.borrow();
    let is_active = preset.id == st.preset_id;
    let is_custom = preset.is_custom == Some(true);
    let chips = build_note_chips_flow(&st, preset);

    let row = adw::ActionRow::builder().activatable(true).build();
    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
    content.set_margin_top(6);
    content.set_margin_bottom(6);
    let title_lbl = gtk4::Label::new(Some(&st.localized_preset_name(preset)));
    title_lbl.set_halign(gtk4::Align::Start);
    title_lbl.add_css_class(if is_active { "heading" } else { "body" });
    content.append(&title_lbl);
    content.append(&chips);
    row.set_child(Some(&content));

    if is_active {
        let check = gtk4::Image::from_icon_name("object-select-symbolic");
        check.add_css_class("accent");
        row.add_suffix(&check);
    }

    if preset.instrument != "chromatic" {
        let edit_btn = gtk4::Button::from_icon_name(if is_custom {
            "document-edit-symbolic"
        } else {
            "edit-copy-symbolic"
        });
        edit_btn.add_css_class("flat");
        edit_btn.set_valign(gtk4::Align::Center);
        edit_btn.set_tooltip_text(Some(&st.t("tuningPicker", "customize", "Customize…")));

        let preset_clone = preset.clone();
        let (st_e, rf_e, dlg_e, nav_e) = (
            Rc::clone(state_rc),
            Rc::clone(refresh_cb),
            dialog.clone(),
            nav.clone(),
        );
        edit_btn.connect_clicked(move |_| {
            let draft = {
                let s = st_e.borrow();
                if preset_clone.is_custom == Some(true) {
                    CustomDraft {
                        id: Some(preset_clone.id.clone()),
                        name: if preset_clone.name.en.is_empty() {
                            preset_clone.short_name.clone()
                        } else {
                            preset_clone.name.en.clone()
                        },
                        instrument: preset_clone.instrument.clone(),
                        paired_courses: preset_clone.paired_courses,
                        midis: preset_clone.strings.iter().map(|x| x.midi).collect(),
                    }
                } else {
                    let base = s.localized_preset_name(&preset_clone);
                    let inst = if CUSTOM_INSTRUMENT_IDS.contains(&preset_clone.instrument.as_str()) {
                        preset_clone.instrument.clone()
                    } else {
                        "guitar".to_string()
                    };
                    let midis: Vec<i32> = preset_clone.strings.iter().map(|x| x.midi).collect();
                    let paired = preset_clone.paired_courses && matches!(midis.len(), 6 | 8 | 12);
                    CustomDraft {
                        id: None,
                        name: format!("{base} (Custom)").chars().take(80).collect(),
                        instrument: inst,
                        paired_courses: paired,
                        midis,
                    }
                }
            };
            let page = build_custom_editor_page(draft, &st_e, &rf_e, &dlg_e, &nav_e);
            nav_e.push(&page);
        });
        row.add_suffix(&edit_btn);
    }

    let pid = preset.id.clone();
    let (st_s, rf_s, dlg_s) = (Rc::clone(state_rc), Rc::clone(refresh_cb), dialog.clone());
    row.connect_activated(move |_| {
        st_s.borrow_mut().select_preset(&pid);
        dlg_s.close();
        if let Some(f) = rf_s.borrow().as_ref() {
            f();
        }
    });

    row
}

fn build_custom_editor_page(
    initial: CustomDraft,
    state_rc: &Rc<RefCell<AppState>>,
    refresh_cb: &RefreshCb,
    dialog: &adw::Dialog,
    nav: &adw::NavigationView,
) -> adw::NavigationPage {
    let draft_rc = Rc::new(RefCell::new(initial));
    let st = state_rc.borrow();
    let is_edit = draft_rc.borrow().id.is_some();
    let title = if is_edit {
        st.t("customTuning", "editTitle", "Edit Custom Tuning")
    } else {
        st.t("customTuning", "newTitle", "New Custom Tuning")
    };

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_top(12);
    outer.set_margin_bottom(16);
    outer.set_margin_start(16);
    outer.set_margin_end(16);

    let err_lbl = gtk4::Label::new(None);
    err_lbl.add_css_class("error");
    err_lbl.set_visible(false);
    err_lbl.set_halign(gtk4::Align::Start);
    outer.append(&err_lbl);

    let meta_list = gtk4::ListBox::new();
    meta_list.set_selection_mode(gtk4::SelectionMode::None);
    meta_list.add_css_class("boxed-list");

    let name_row = adw::EntryRow::builder()
        .title(st.t("customTuning", "nameLabel", "Name"))
        .text(&draft_rc.borrow().name)
        .build();
    let dr_name = Rc::clone(&draft_rc);
    let err_ref = err_lbl.clone();
    name_row.connect_changed(move |r| {
        dr_name.borrow_mut().name = r.text().to_string();
        err_ref.set_visible(false);
    });
    meta_list.append(&name_row);

    let inst_names: Vec<String> = CUSTOM_INSTRUMENT_IDS
        .iter()
        .map(|id| st.localized_instrument_name(id))
        .collect();
    let inst_strs: Vec<&str> = inst_names.iter().map(|s| s.as_str()).collect();
    let inst_model = gtk4::StringList::new(&inst_strs);
    let inst_row = adw::ComboRow::builder()
        .title(st.t("customTuning", "instrumentLabel", "Instrument"))
        .model(&inst_model)
        .build();
    let cur_inst_idx = CUSTOM_INSTRUMENT_IDS
        .iter()
        .position(|&x| x == draft_rc.borrow().instrument)
        .unwrap_or(0) as u32;
    inst_row.set_selected(cur_inst_idx);
    let dr_inst = Rc::clone(&draft_rc);
    inst_row.connect_selected_notify(move |r| {
        let idx = r.selected() as usize;
        if let Some(&id) = CUSTOM_INSTRUMENT_IDS.get(idx) {
            dr_inst.borrow_mut().instrument = id.to_string();
        }
    });
    meta_list.append(&inst_row);

    let str_count_row = adw::ActionRow::builder()
        .title(st.t("customTuning", "stringsLabel", "Strings"))
        .build();
    let count_lbl = gtk4::Label::new(Some(&format!("{}", draft_rc.borrow().midis.len())));
    count_lbl.add_css_class("heading");
    count_lbl.add_css_class("numeric");
    let dec_str_btn = gtk4::Button::from_icon_name("list-remove-symbolic");
    let inc_str_btn = gtk4::Button::from_icon_name("list-add-symbolic");
    let step_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    step_box.set_valign(gtk4::Align::Center);
    step_box.append(&dec_str_btn);
    step_box.append(&count_lbl);
    step_box.append(&inc_str_btn);
    str_count_row.add_suffix(&step_box);
    meta_list.append(&str_count_row);

    let paired_row = adw::SwitchRow::builder()
        .title(st.t("customTuning", "pairedCourses", "Paired Courses"))
        .subtitle(st.t("customTuning", "pairedCoursesDesc", "Group adjacent strings into 2-string courses"))
        .active(draft_rc.borrow().paired_courses)
        .build();
    let dr_pair = Rc::clone(&draft_rc);
    paired_row.connect_active_notify(move |r| {
        dr_pair.borrow_mut().paired_courses = r.is_active();
    });
    meta_list.append(&paired_row);
    outer.append(&meta_list);

    let strings_list = gtk4::ListBox::new();
    strings_list.set_selection_mode(gtk4::SelectionMode::None);
    strings_list.add_css_class("boxed-list");
    outer.append(&strings_list);

    let rebuild_strings: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let (dr_reb, sl_reb, cl_reb, pr_reb, st_reb, rb_ref) = (
        Rc::clone(&draft_rc),
        strings_list.clone(),
        count_lbl.clone(),
        paired_row.clone(),
        Rc::clone(state_rc),
        Rc::clone(&rebuild_strings),
    );
    *rebuild_strings.borrow_mut() = Some(Box::new(move || {
        while let Some(child) = sl_reb.first_child() {
            sl_reb.remove(&child);
        }
        let d = dr_reb.borrow().clone();
        cl_reb.set_label(&format!("{}", d.midis.len()));
        let even = matches!(d.midis.len(), 6 | 8 | 12);
        pr_reb.set_visible(even);

        let s = st_reb.borrow();
        for (idx, &midi) in d.midis.iter().enumerate() {
            let note_str = format!("{}{}", s.spell(midi), midi.div_euclid(12) - 1);
            let row = adw::ActionRow::builder()
                .title(format!("#{}  {}", d.midis.len() - idx, note_str))
                .build();
            let dn = gtk4::Button::from_icon_name("list-remove-symbolic");
            dn.set_sensitive(midi > 12);
            let (dr_d, rb_d) = (Rc::clone(&dr_reb), Rc::clone(&rb_ref));
            dn.connect_clicked(move |_| {
                {
                    let mut m = dr_d.borrow_mut();
                    if let Some(slot) = m.midis.get_mut(idx) {
                        *slot = (*slot - 1).max(12);
                    }
                }
                if let Some(f) = rb_d.borrow().as_ref() { f(); }
            });
            let up = gtk4::Button::from_icon_name("list-add-symbolic");
            up.set_sensitive(midi < 108);
            let (dr_u, rb_u) = (Rc::clone(&dr_reb), Rc::clone(&rb_ref));
            up.connect_clicked(move |_| {
                {
                    let mut m = dr_u.borrow_mut();
                    if let Some(slot) = m.midis.get_mut(idx) {
                        *slot = (*slot + 1).min(108);
                    }
                }
                if let Some(f) = rb_u.borrow().as_ref() { f(); }
            });
            let ctl = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
            ctl.set_valign(gtk4::Align::Center);
            ctl.append(&dn);
            ctl.append(&up);
            row.add_suffix(&ctl);
            sl_reb.append(&row);
        }
    }));

    if let Some(f) = rebuild_strings.borrow().as_ref() {
        f();
    }

    let (dr_dec, rb_dec) = (Rc::clone(&draft_rc), Rc::clone(&rebuild_strings));
    dec_str_btn.connect_clicked(move |_| {
        {
            let mut m = dr_dec.borrow_mut();
            if m.midis.len() > 1 {
                m.midis.pop();
                if !matches!(m.midis.len(), 6 | 8 | 12) {
                    m.paired_courses = false;
                }
            }
        }
        if let Some(f) = rb_dec.borrow().as_ref() { f(); }
    });
    let (dr_inc, rb_inc) = (Rc::clone(&draft_rc), Rc::clone(&rebuild_strings));
    inc_str_btn.connect_clicked(move |_| {
        {
            let mut m = dr_inc.borrow_mut();
            if m.midis.len() < 12 {
                let next_m = m.midis.last().copied().unwrap_or(60) + 4;
                m.midis.push(next_m.min(108));
            }
        }
        if let Some(f) = rb_inc.borrow().as_ref() { f(); }
    });

    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let save_btn = gtk4::Button::with_label(&st.t("customTuning", "saveAndTune", "Save & Tune"));
    save_btn.add_css_class("suggested-action");
    save_btn.set_hexpand(true);
    let (dr_sv, st_sv, rf_sv, dlg_sv, err_sv) = (
        Rc::clone(&draft_rc),
        Rc::clone(state_rc),
        Rc::clone(refresh_cb),
        dialog.clone(),
        err_lbl.clone(),
    );
    save_btn.connect_clicked(move |_| {
        let d = dr_sv.borrow().clone();
        let res = st_sv.borrow_mut().build_and_save_custom_tuning(
            d.id.as_deref(),
            &d.name,
            &d.instrument,
            d.paired_courses,
            &d.midis,
        );
        match res {
            Ok(_) => {
                dlg_sv.close();
                if let Some(f) = rf_sv.borrow().as_ref() { f(); }
            }
            Err(e) => {
                err_sv.set_label(&e);
                err_sv.set_visible(true);
            }
        }
    });
    btn_row.append(&save_btn);

    if let Some(del_id) = draft_rc.borrow().id.clone() {
        let del_btn = gtk4::Button::with_label(&st.t("customTuning", "delete", "Delete"));
        del_btn.add_css_class("destructive-action");
        let (st_dl, rf_dl, nav_dl, dlg_dl, d_name) = (
            Rc::clone(state_rc),
            Rc::clone(refresh_cb),
            nav.clone(),
            dialog.clone(),
            draft_rc.borrow().name.clone(),
        );
        del_btn.connect_clicked(move |_| {
            let s = st_dl.borrow();
            let alert = adw::AlertDialog::builder()
                .heading(s.t("customTuning", "deleteConfirmTitle", "Delete Custom Tuning?"))
                .body(s.t("customTuning", "deleteConfirmMessage", "Remove \"%@\" from your custom tunings?").replace("%@", &d_name))
                .build();
            alert.add_response("cancel", &s.t("customTuning", "cancel", "Cancel"));
            alert.add_response("delete", &s.t("customTuning", "delete", "Delete"));
            alert.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            alert.set_default_response(Some("cancel"));
            alert.set_close_response("cancel");
            drop(s);

            let (st_c, rf_c, nav_c, id_c) = (Rc::clone(&st_dl), Rc::clone(&rf_dl), nav_dl.clone(), del_id.clone());
            alert.connect_response(None, move |_, resp| {
                if resp == "delete" {
                    st_c.borrow_mut().delete_custom_tuning(&id_c);
                    nav_c.pop();
                    if let Some(f) = rf_c.borrow().as_ref() { f(); }
                }
            });
            alert.present(Some(&dlg_dl));
        });
        btn_row.append(&del_btn);
    }

    outer.append(&btn_row);

    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_child(Some(&outer));
    toolbar.set_content(Some(&scroll));

    adw::NavigationPage::builder()
        .title(title)
        .child(&toolbar)
        .build()
}

fn build_family_detail_page(
    family_id: &str,
    state_rc: &Rc<RefCell<AppState>>,
    refresh_cb: &RefreshCb,
    dialog: &adw::Dialog,
    nav: &adw::NavigationView,
) -> adw::NavigationPage {
    let st = state_rc.borrow();
    let fam_title = st
        .families
        .iter()
        .find(|f| f.id == family_id)
        .map(|f| st.localized_family_name(f))
        .unwrap_or_else(|| family_id.to_string());

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_top(12);
    outer.set_margin_bottom(16);
    outer.set_margin_start(16);
    outer.set_margin_end(16);

    if family_id == "custom" {
        let new_btn = gtk4::Button::with_label(&format!("+ {}", st.t("customTuning", "newButton", "New Custom Tuning")));
        new_btn.add_css_class("suggested-action");
        let (st_n, rf_n, dlg_n, nav_n) = (Rc::clone(state_rc), Rc::clone(refresh_cb), dialog.clone(), nav.clone());
        new_btn.connect_clicked(move |_| {
            let draft = CustomDraft {
                id: None,
                name: String::new(),
                instrument: "guitar".into(),
                paired_courses: false,
                midis: default_midis_for("guitar"),
            };
            let page = build_custom_editor_page(draft, &st_n, &rf_n, &dlg_n, &nav_n);
            nav_n.push(&page);
        });
        outer.append(&new_btn);

        if st.custom_tunings.is_empty() {
            let empty = adw::StatusPage::builder()
                .title(st.t("customTuning", "emptyTitle", "No Custom Tunings Yet"))
                .description(st.t("customTuning", "emptyDesc", "Create a custom tuning with 1–12 strings, or customize any built-in preset."))
                .build();
            outer.append(&empty);
        } else {
            let list = gtk4::ListBox::new();
            list.set_selection_mode(gtk4::SelectionMode::None);
            list.add_css_class("boxed-list");
            for c in &st.custom_tunings {
                list.append(&build_preset_action_row(c, state_rc, refresh_cb, dialog, nav));
            }
            outer.append(&list);
        }
    } else {
        let variants = st.variants_for_family(family_id);
        let initial_var = st
            .current_preset()
            .filter(|p| preset_family_of(p) == family_id)
            .map(|p| preset_variant_of(p).to_string())
            .filter(|v| variants.contains(v))
            .or_else(|| variants.first().cloned())
            .unwrap_or_default();
        let active_var = Rc::new(RefCell::new(initial_var));
        let sections_box = gtk4::Box::new(gtk4::Orientation::Vertical, 12);

        let rebuild_sections: Rc<RefCell<Option<Box<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let fam_owned = family_id.to_string();
        let (st_r, rf_r, dlg_r, nav_r, av_r, sb_r) = (
            Rc::clone(state_rc),
            Rc::clone(refresh_cb),
            dialog.clone(),
            nav.clone(),
            Rc::clone(&active_var),
            sections_box.clone(),
        );
        *rebuild_sections.borrow_mut() = Some(Box::new(move || {
            while let Some(ch) = sb_r.first_child() {
                sb_r.remove(&ch);
            }
            let (active_cat, matching, cat_labels) = {
                let s = st_r.borrow();
                let cur_var = av_r.borrow().clone();
                let active_cat = s
                    .current_preset()
                    .filter(|p| preset_family_of(p) == fam_owned && (cur_var.is_empty() || preset_variant_of(p) == cur_var))
                    .map(|p| preset_category_of(p).to_string());
                let matching: Vec<TuningPreset> = s
                    .presets
                    .iter()
                    .filter(|p| preset_family_of(p) == fam_owned && (cur_var.is_empty() || preset_variant_of(p) == cur_var))
                    .cloned()
                    .collect();
                let labels: Vec<(&'static str, String)> = CATEGORY_ORDER
                    .iter()
                    .map(|&c| (c, s.localized_category_name(c)))
                    .collect();
                (active_cat, matching, labels)
            };

            for (cat, cat_label) in cat_labels {
                let rows: Vec<&TuningPreset> = matching.iter().filter(|p| preset_category_of(p) == cat).collect();
                if rows.is_empty() {
                    continue;
                }
                if cat == "standard" {
                    let hdr = gtk4::Label::new(Some(&cat_label));
                    hdr.add_css_class("heading");
                    hdr.set_halign(gtk4::Align::Start);
                    sb_r.append(&hdr);
                    let lb = gtk4::ListBox::new();
                    lb.set_selection_mode(gtk4::SelectionMode::None);
                    lb.add_css_class("boxed-list");
                    for p in &rows {
                        lb.append(&build_preset_action_row(p, &st_r, &rf_r, &dlg_r, &nav_r));
                    }
                    sb_r.append(&lb);
                } else {
                    let title_txt = format!("{cat_label} · {}", rows.len());
                    let exp = adw::ExpanderRow::builder()
                        .title(title_txt)
                        .expanded(active_cat.as_deref() == Some(cat))
                        .build();
                    for p in &rows {
                        exp.add_row(&build_preset_action_row(p, &st_r, &rf_r, &dlg_r, &nav_r));
                    }
                    let wrap = gtk4::ListBox::new();
                    wrap.set_selection_mode(gtk4::SelectionMode::None);
                    wrap.add_css_class("boxed-list");
                    wrap.append(&exp);
                    sb_r.append(&wrap);
                }
            }
        }));

        if variants.len() > 1 {
            let var_flow = gtk4::FlowBox::new();
            var_flow.set_selection_mode(gtk4::SelectionMode::None);
            var_flow.set_row_spacing(6);
            var_flow.set_column_spacing(6);
            let var_btns: Rc<RefCell<Vec<(String, gtk4::ToggleButton)>>> = Rc::new(RefCell::new(Vec::new()));
            for v in &variants {
                let btn = gtk4::ToggleButton::with_label(&st.localized_variant_name(v));
                btn.set_active(v == &*active_var.borrow());
                var_btns.borrow_mut().push((v.clone(), btn.clone()));
                var_flow.insert(&btn, -1);
            }
            for (v_name, btn) in var_btns.borrow().iter() {
                let (v_owned, av_b, rb_b, all_btns) = (
                    v_name.clone(),
                    Rc::clone(&active_var),
                    Rc::clone(&rebuild_sections),
                    Rc::clone(&var_btns),
                );
                btn.connect_clicked(move |me| {
                    if !me.is_active() {
                        if *av_b.borrow() == v_owned {
                            me.set_active(true);
                        }
                        return;
                    }
                    *av_b.borrow_mut() = v_owned.clone();
                    for (other_v, other_b) in all_btns.borrow().iter() {
                        if other_v != &v_owned && other_b.is_active() {
                            other_b.set_active(false);
                        }
                    }
                    if let Some(f) = rb_b.borrow().as_ref() {
                        f();
                    }
                });
            }
            outer.append(&var_flow);
        }

        drop(st);
        if let Some(f) = rebuild_sections.borrow().as_ref() {
            f();
        }
        outer.append(&sections_box);
    }

    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_child(Some(&outer));
    toolbar.set_content(Some(&scroll));

    adw::NavigationPage::builder()
        .title(fam_title)
        .child(&toolbar)
        .build()
}

pub fn show_tuning_picker_dialog(
    parent: &gtk4::Widget,
    state_rc: &Rc<RefCell<AppState>>,
    refresh_cb: &RefreshCb,
) {
    let dialog = adw::Dialog::builder()
        .content_width(480)
        .content_height(620)
        .build();
    let nav = adw::NavigationView::new();
    dialog.set_child(Some(&nav));

    let st = state_rc.borrow();
    let all_title = st.t("tuningPicker", "allInstruments", "All Instruments");
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    outer.set_margin_top(12);
    outer.set_margin_bottom(16);
    outer.set_margin_start(16);
    outer.set_margin_end(16);

    let search_entry = gtk4::SearchEntry::new();
    search_entry.set_placeholder_text(Some(&st.t("tuningPicker", "searchPlaceholder", "Search instruments, tunings, or notes…")));
    outer.append(&search_entry);

    let list_box = gtk4::ListBox::new();
    list_box.set_selection_mode(gtk4::SelectionMode::None);
    list_box.add_css_class("boxed-list");
    outer.append(&list_box);

    let footer = gtk4::Label::new(Some(&st.t("tuningPicker", "allIncludedFooter", "All instruments & tunings included")));
    footer.add_css_class("caption");
    footer.add_css_class("dim-label");
    outer.append(&footer);

    let rebuild_home: Rc<RefCell<Option<Box<dyn Fn(&str)>>>> = Rc::new(RefCell::new(None));
    let (st_h, rf_h, dlg_h, nav_h, lb_h, ft_h) = (
        Rc::clone(state_rc),
        Rc::clone(refresh_cb),
        dialog.clone(),
        nav.clone(),
        list_box.clone(),
        footer.clone(),
    );
    *rebuild_home.borrow_mut() = Some(Box::new(move |query: &str| {
        while let Some(ch) = lb_h.first_child() {
            lb_h.remove(&ch);
        }
        let q = query.trim();
        if q.is_empty() {
            ft_h.set_visible(true);
            let s = st_h.borrow();
            let active_fam = s
                .current_preset()
                .map(|p| preset_family_of(p).to_string())
                .unwrap_or_else(|| "guitar".to_string());
            let mut fams = s.families.clone();
            fams.sort_by_key(|f| f.sort_order);
            for fam in &fams {
                let count = if fam.id == "custom" {
                    s.custom_tunings.len()
                } else {
                    s.presets.iter().filter(|p| preset_family_of(p) == fam.id).count()
                };
                let sub = if fam.id == "custom" && count == 0 {
                    s.t("tuningPicker", "customCountEmpty", "Create your own")
                } else {
                    s.t("tuningPicker", "presetsCount", "%d tunings").replace("%d", &count.to_string())
                };
                let row = adw::ActionRow::builder()
                    .title(s.localized_family_name(fam))
                    .subtitle(sub)
                    .activatable(true)
                    .build();
                if fam.id == active_fam {
                    let check = gtk4::Image::from_icon_name("object-select-symbolic");
                    check.add_css_class("accent");
                    row.add_suffix(&check);
                }
                row.add_suffix(&gtk4::Image::from_icon_name("go-next-symbolic"));
                let fam_id = fam.id.clone();
                let (st_f, rf_f, dlg_f, nav_f) = (Rc::clone(&st_h), Rc::clone(&rf_h), dlg_h.clone(), nav_h.clone());
                row.connect_activated(move |_| {
                    if fam_id == "chromatic" {
                        let chr_id = st_f
                            .borrow()
                            .presets
                            .iter()
                            .find(|p| p.instrument == "chromatic" || p.id == "chromatic")
                            .map(|p| p.id.clone());
                        if let Some(cid) = chr_id {
                            st_f.borrow_mut().select_preset(&cid);
                            dlg_f.close();
                            if let Some(f) = rf_f.borrow().as_ref() {
                                f();
                            }
                            return;
                        }
                    }
                    let page = build_family_detail_page(&fam_id, &st_f, &rf_f, &dlg_f, &nav_f);
                    nav_f.push(&page);
                });
                lb_h.append(&row);
            }
        } else {
            ft_h.set_visible(false);
            let matched = st_h.borrow().search_presets(q);
            if matched.is_empty() {
                let empty_row = adw::ActionRow::builder()
                    .title(st_h.borrow().t("tuningPicker", "noResults", "No matching tunings"))
                    .build();
                lb_h.append(&empty_row);
            } else {
                for p in &matched {
                    lb_h.append(&build_preset_action_row(p, &st_h, &rf_h, &dlg_h, &nav_h));
                }
            }
        }
    }));

    drop(st);
    if let Some(f) = rebuild_home.borrow().as_ref() {
        f("");
    }

    let rb_search = Rc::clone(&rebuild_home);
    search_entry.connect_search_changed(move |entry| {
        if let Some(f) = rb_search.borrow().as_ref() {
            f(&entry.text());
        }
    });

    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_child(Some(&outer));
    toolbar.set_content(Some(&scroll));

    let root_page = adw::NavigationPage::builder()
        .title(all_title)
        .child(&toolbar)
        .build();
    nav.add(&root_page);
    dialog.present(Some(parent));
}
