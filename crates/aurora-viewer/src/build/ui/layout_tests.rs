use super::*;
use crate::build::layout::{Item, OPTIONS, Panel};

fn settle(inspector: &mut Inspector) {
    for _ in 0..4 {
        inspector.show(vec![]);
    }
}
fn row(inspector: &Inspector, item: Item, panel: Panel) -> egui::Rect {
    inspector
        .tool
        .ui
        .layout
        .targets
        .iter()
        .find(|(key, location, _)| *key == item && *location == panel)
        .unwrap_or_else(|| panic!("{item:?} is not visible in {panel:?}"))
        .2
}
/// The actions' line under the options.
fn actions(inspector: &Inspector) -> egui::Rect {
    inspector
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("build_action_row")))
        .expect("the actions")
}
fn button(inspector: &mut Inspector, point: egui::Pos2, pressed: bool) {
    inspector.show(vec![
        egui::Event::PointerMoved(point),
        egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        },
    ]);
}
fn click(inspector: &mut Inspector, point: egui::Pos2) {
    inspector.show(vec![egui::Event::PointerMoved(point)]);
    button(inspector, point, true);
    button(inspector, point, false);
}

/// The face selector shows its buttons 0 to 8; "Edit linked parts", once
/// on, "Link n" (`number`, empty while it is off).
fn part_shown(item: Item, number: &str, texts: &[(String, egui::Rect)], rect: egui::Rect) -> bool {
    let shown = |label: &str| texts.iter().any(|(text, at)| text == label && rect.contains(at.center()));
    if item == Item::Face {
        (0..crate::build::face_buttons::FACE_BUTTONS).all(|face| shown(&face.to_string()))
    } else if number.is_empty() {
        shown(aurora_i18n::tr!("build-compact-linked"))
    } else {
        shown(&aurora_i18n::tr!("build-compact-link-value", number = number))
    }
}

/// The footer's face selector, or the "Edit linked parts" option row.
fn part_rect(i: &Inspector, item: Item) -> egui::Rect {
    if item == Item::Face {
        i.ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_part_navigation", item))))
            .unwrap()
    } else {
        row(i, item, Panel::Options)
    }
}

#[test]
fn part_selectors_keep_visible_values_in_the_shared_reference_row() {
    let mut i = Inspector::new();
    i.tool.ui.layout.open = true;
    i.tool.edit_mode = EditMode::Move;
    i.settings.edit_linked = false;
    settle(&mut i);
    let (_, texts) = i.show(vec![]);
    for item in [Item::Face, Item::Linked] {
        let rect = part_rect(&i, item);
        assert!(
            part_shown(item, if item == Item::Face { "-" } else { "" }, &texts, rect),
            "Inactive {item:?} must reserve a visible shared value"
        );
    }
    i.tool.edit_mode = EditMode::Face;
    i.settings.edit_linked = true;
    settle(&mut i);
    let (_, texts) = i.show(vec![]);
    let rect = part_rect(&i, Item::Linked);
    let value = i.tool.selected_link_number(&i.world).unwrap().to_string();
    assert!(
        part_shown(Item::Linked, &value, &texts, rect),
        "Active link part must show its value"
    );
    i.tool.deselect_all(&i.world);
    settle(&mut i);
    let (_, texts) = i.show(vec![]);
    for item in [Item::Face, Item::Linked] {
        let rect = part_rect(&i, item);
        assert!(
            part_shown(item, "-", &texts, rect),
            "Unavailable {item:?} must keep its shared placeholder"
        );
    }
}

#[test]
fn a_face_button_click_selects_that_face_and_a_missing_face_stays_greyed() {
    let mut i = Inspector::new();
    let idx = i.tool.sel_prims(&i.world)[0];
    let faces = i.tool.num_faces(&i.world, idx);
    assert!(
        (3..crate::build::face_buttons::FACE_BUTTONS).contains(&faces),
        "a demo prim with 3 to 8 faces"
    );
    i.tool.edit_mode = EditMode::Face;
    settle(&mut i);
    let rects = i
        .ctx
        .data(|d| d.get_temp::<Vec<egui::Rect>>(egui::Id::unique("build_face_buttons")))
        .unwrap();
    assert_eq!(rects.len(), crate::build::face_buttons::FACE_BUTTONS);
    let footer = i
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_part_navigation", Item::Face))))
        .unwrap();
    assert!(rects.iter().all(|rect| footer.contains_rect(*rect) && rect.width() > 4.0));
    click(&mut i, rects[2].center());
    assert_eq!(i.tool.sel_faces(&i.world, idx), [2]);
    click(&mut i, rects[faces].center());
    assert_eq!(i.tool.sel_faces(&i.world, idx), [2]);
    // in Move too, which stays the mode; greyed in Align
    i.tool.edit_mode = EditMode::Move;
    i.tool.faces.clear();
    settle(&mut i);
    click(&mut i, rects[1].center());
    assert_eq!(i.tool.sel_faces(&i.world, idx), [1]);
    assert_eq!(i.tool.edit_mode, EditMode::Move);
    i.tool.edit_mode = EditMode::Align;
    i.tool.faces.clear();
    settle(&mut i);
    click(&mut i, rects[0].center());
    assert!(i.tool.faces.is_empty());
}

#[test]
fn shift_click_on_a_section_shows_it_beside_the_active_one_in_a_wider_window() {
    let mut i = Inspector::new();
    i.tool.tab = 6;
    settle(&mut i);
    let width = |i: &Inspector| {
        i.ctx
            .memory(|m| m.area_rect(egui::Id::unique(super::super::super::INSPECTOR_ID)))
            .unwrap()
            .width()
    };
    let column = |i: &Inspector, n: usize| {
        i.ctx
            .data(|d| d.get_temp::<(usize, egui::Rect)>(egui::Id::unique(("build_section_column", n))))
    };
    let single = width(&i);
    let materials = row(&i, Item::Materials, Panel::Sections);
    i.mods.shift = true;
    click(&mut i, materials.center());
    i.mods.shift = false;
    for _ in 0..8 {
        i.show(vec![]);
    }
    assert!(width(&i) >= 2.0 * single - 1.0, "the window holds both: {} for {single}", width(&i));
    assert_eq!(i.tool.tab, 6);
    let (left, right) = (column(&i, 0).unwrap(), column(&i, 1).unwrap());
    assert_eq!((left.0, right.0), (6, 3));
    assert!(left.1.right() <= right.1.left() + 0.5 && right.1.width() > single * 0.8);
    // a click replaces the left one
    let object = row(&i, Item::Shape, Panel::Sections);
    click(&mut i, object.center());
    settle(&mut i);
    assert_eq!((i.tool.tab, i.tool.ui.second.tab), (5, Some(3)));
    // Shift+click on the second closes it, the width given back
    let materials = row(&i, Item::Materials, Panel::Sections);
    i.mods.shift = true;
    click(&mut i, materials.center());
    i.mods.shift = false;
    for _ in 0..8 {
        i.show(vec![]);
    }
    assert_eq!(i.tool.ui.second.tab, None);
    assert!((width(&i) - single).abs() < 1.0, "back to {single}: {}", width(&i));
}

#[test]
fn edit_linked_reads_link_n_with_its_arrows_at_the_same_height() {
    let mut i = Inspector::new();
    // a linkset of several prims
    for event in crate::demo::selection_cycle_events() {
        i.world.apply(event);
    }
    let root = i.world.objects.index_of_uuid(&crate::demo::action_id(99610)).unwrap();
    i.tool.edit_mode = EditMode::Move;
    i.settings.edit_linked = false;
    i.tool.click_select(&mut i.world, &i.settings, Some(root), false);
    settle(&mut i);
    let off = row(&i, Item::Linked, Panel::Options);
    let arrow = |i: &Inspector, next: bool| {
        i.ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_link_arrow", next))))
    };
    let (_, texts) = i.show(vec![]);
    assert!(
        texts
            .iter()
            .any(|(t, r)| *t == aurora_i18n::tr!("build-compact-linked") && off.contains(r.center()))
    );
    click(&mut i, off.left_center() + vec2(8.0, 0.0));
    settle(&mut i);
    assert!(i.settings.edit_linked);
    let on = row(&i, Item::Linked, Panel::Options);
    assert_eq!(on.height(), off.height(), "the row keeps its height");
    let number = i.tool.selected_link_number(&i.world).expect("a link selected");
    let (_, texts) = i.show(vec![]);
    let label = aurora_i18n::tr!("build-compact-link-value", number = number.to_string());
    assert!(texts.iter().any(|(t, r)| t == &label && on.contains(r.center())));
    let (back, next) = (arrow(&i, false).unwrap(), arrow(&i, true).unwrap());
    assert!(on.contains_rect(back) && on.contains_rect(next) && back.right() <= next.left());
    click(&mut i, next.center());
    settle(&mut i);
    let stepped = i.tool.selected_link_number(&i.world);
    assert!(stepped.is_some() && stepped != Some(number), "► steps the link");
    click(&mut i, back.center());
    assert_eq!(i.tool.selected_link_number(&i.world), Some(number), "◄ steps back");
}

#[test]
fn the_face_row_holds_invert_all_and_the_references() {
    let mut i = Inspector::new();
    let idx = i.tool.sel_prims(&i.world)[0];
    let faces = i.tool.num_faces(&i.world, idx);
    i.tool.edit_mode = EditMode::Move;
    settle(&mut i);
    let navigation = |i: &Inspector, item: Item| {
        i.ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_part_navigation", item))))
            .unwrap()
    };
    let action = |i: &Inspector, invert: bool| {
        i.ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_face_action", invert))))
            .unwrap()
    };
    let face = navigation(&i, Item::Face);
    let (invert, all) = (action(&i, true), action(&i, false));
    assert!(invert.left() >= face.right() && all.left() >= invert.right());
    // Global / Local / Reference after them, on the same row
    let global = i
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_grid_mode", 0usize))))
        .unwrap();
    assert!(global.left() >= all.right());
    for rect in [invert, all, global] {
        assert!(
            (rect.center().y - face.center().y).abs() < 1.0,
            "{rect:?} off the face row {face:?}"
        );
    }
    click(&mut i, all.center());
    assert_eq!(i.tool.sel_faces(&i.world, idx).len(), faces);
    assert!(i.tool.picks_faces(), "All shows every face");
    click(&mut i, invert.center());
    assert!(i.tool.sel_faces(&i.world, idx).is_empty());
    click(&mut i, invert.center());
    assert_eq!(i.tool.sel_faces(&i.world, idx).len(), faces);
    assert_eq!(i.tool.edit_mode, EditMode::Move, "the mode stays");
}

#[test]
fn manipulation_choices_use_individual_columns_and_keep_the_text_size() {
    let mut i = Inspector::new();
    settle(&mut i);
    let move_rect = row(&i, Item::MoveMode, Panel::Options);
    let rotate_rect = row(&i, Item::RotateMode, Panel::Options);
    let stretch_rect = row(&i, Item::StretchMode, Panel::Options);
    let align_rect = row(&i, Item::AlignMode, Panel::Options);
    assert!(move_rect.bottom() < rotate_rect.top());
    assert!(stretch_rect.bottom() < align_rect.top());
    assert!(move_rect.bottom() < stretch_rect.top());
    assert_eq!(move_rect.width(), row(&i, Item::RootAxis, Panel::Options).width());
    assert_eq!(move_rect.height(), row(&i, Item::RootAxis, Panel::Options).height());
    for (item, mode) in [
        (Item::RotateMode, EditMode::Rotate),
        (Item::StretchMode, EditMode::Stretch),
        (Item::AlignMode, EditMode::Align),
        (Item::MoveMode, EditMode::Move),
    ] {
        let point = row(&i, item, Panel::Options).left_center() + vec2(8.0, 0.0);
        click(&mut i, point);
        settle(&mut i);
        assert_eq!(i.tool.edit_mode, mode);
        click(&mut i, point);
        assert_eq!(i.tool.edit_mode, mode, "Clicking the selected mode must not clear it");
        assert!(
            i.text_fonts
                .iter()
                .any(|(text, size)| text == super::super::super::layout::title(item) && (*size - common::BODY).abs() < 0.01)
        );
    }
}

#[test]
fn snap_checkbox_and_inline_choices_fit_one_column_without_changing_row_height() {
    use crate::build::SnapMode;
    let mut i = Inspector::new();
    settle(&mut i);
    let size = row(&i, Item::Snap, Panel::Options).size();
    assert_eq!(size, row(&i, Item::RootAxis, Panel::Options).size());
    let choice = |i: &Inspector, index: usize| {
        i.ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_snap_choice", index))))
            .unwrap()
            .center()
    };
    for (index, mode) in [(1, SnapMode::Objects), (0, SnapMode::Grid)] {
        let point = choice(&i, index);
        click(&mut i, point);
        assert_eq!(i.settings.snap_mode(), mode);
        settle(&mut i);
        assert_eq!(row(&i, Item::Snap, Panel::Options).size(), size);
        let point = row(&i, Item::Snap, Panel::Options).left_center() + vec2(8.0, 0.0);
        click(&mut i, point);
        assert_eq!(i.settings.snap_mode(), SnapMode::Off);
        assert_eq!(i.settings.snap_choice(), mode);
        assert_eq!(row(&i, Item::Snap, Panel::Options).size(), size);
        click(&mut i, point);
        assert_eq!(i.settings.snap_mode(), mode);
    }
}

#[test]
fn settings_follow_the_free_side_and_bottom_of_the_inspector() {
    let mut i = Inspector::new();
    i.tool.ui.layout.open = true;
    // Floating bars use a smaller work area for initial placement while the
    // editor can move across the whole screen.
    crate::ui::layout::set_work_area(&i.ctx, egui::Rect::from_min_max(egui::pos2(8.0, 60.0), egui::pos2(1272.0, 800.0)));
    crate::ui::layout::set_move_area(&i.ctx, egui::Rect::from_min_size(egui::Pos2::ZERO, i.screen));
    for x in [12.0, 880.0] {
        crate::ui::widgets::place_floater(&i.ctx, super::super::super::INSPECTOR_ID, egui::pos2(x, 40.0), vec2(350.0, 820.0));
        settle(&mut i);
        let main = i.show(vec![]).0;
        let settings = i.ctx.memory(|m| m.area_rect(egui::Id::unique("construction-settings"))).unwrap();
        assert!((settings.bottom() - main.bottom()).abs() < 1.5, "{main:?} {settings:?}");
        if x < 500.0 {
            assert!(settings.left() >= main.right());
        } else {
            assert!(settings.right() <= main.left());
        }
    }
    let (_, texts) = i.show(vec![]);
    let settings = i.ctx.memory(|m| m.area_rect(egui::Id::unique("construction-settings"))).unwrap();
    for key in ["build-wheel-on-hover", "build-layout-ruler"] {
        let rect = texts.iter().find(|(text, _)| text == aurora_i18n::text(key)).unwrap().1;
        assert!(settings.contains_rect(rect), "The settings must use the available height: {key}");
    }
}

#[test]
fn references_stay_horizontal_below_actions_and_do_not_open_the_values() {
    let mut i = Inspector::new();
    for expanded in [true, false] {
        i.settings.transform_expanded = expanded;
        settle(&mut i);
        let references: Vec<_> = (0u8..3)
            .map(|mode| {
                i.ctx
                    .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("build_grid_mode", mode))))
                    .unwrap()
            })
            .collect();
        assert!((references[0].center().y - references[2].center().y).abs() < 1.0);
        assert!(references[0].right() < references[1].left());
        assert!(actions(&i).bottom() < references[0].top());
        click(&mut i, references[1].center());
        assert_eq!(i.settings.grid_mode, 1);
        assert_eq!(i.settings.transform_expanded, expanded);
    }
}

#[test]
fn complete_controls_and_numeric_panels_are_never_cut() {
    for width in [344.0, 560.0] {
        let mut i = Inspector::new();
        i.screen = vec2(1280.0, 1400.0);
        i.settings.transform_expanded = true;
        resize_inspector(&mut i, vec2(width, 1160.0));
        let controls = i
            .ctx
            .data(|data| data.get_temp::<egui::Rect>(egui::Id::unique("build-controls-viewport")))
            .unwrap();
        let vectors = i
            .ctx
            .data(|data| data.get_temp::<egui::Rect>(egui::Id::unique("build-transform-viewport")))
            .unwrap();
        assert!(controls.contains_rect(actions(&i)));
        for item in OPTIONS.into_iter().flatten() {
            let control = row(&i, item, Panel::Options);
            assert!(controls.contains_rect(control), "{item:?} outside its complete controls container");
            assert!(
                control.height() >= crate::ui::widgets::TEXT_BUTTON_HEIGHT - 0.1,
                "{item:?} was clipped"
            );
        }
        let part = i
            .ctx
            .data(|data| data.get_temp::<egui::Rect>(egui::Id::unique(("build_part_navigation", Item::Face))))
            .unwrap();
        assert!(
            controls.contains_rect(part),
            "Shared part navigation outside the controls container"
        );
        for which in 0usize..3 {
            let fields = i
                .ctx
                .data(|data| data.get_temp::<egui::Rect>(egui::Id::unique(("build-vector-fields", which))))
                .unwrap();
            assert!(
                vectors.contains_rect(fields),
                "Vector {which} clipped at width {width}: {vectors:?}, {fields:?}"
            );
        }
    }
}

#[test]
fn build_status_is_temporary_below_the_window_without_resizing_its_contents() {
    let mut i = Inspector::new();
    settle(&mut i);
    let (before, _) = i.show(vec![]);
    let height = i.tool.ui.layout.footer_height;
    let message = "Synthetic build status notice";
    i.tool.status = message.into();
    settle(&mut i);
    let (window, texts) = i.show(vec![]);
    assert!(i.tool.status.is_empty());
    assert_eq!(window, before);
    assert_eq!(i.tool.ui.layout.footer_height, height);
    let notice = i
        .ctx
        .memory(|memory| memory.area_rect(egui::Id::unique("construction-status-notice")))
        .unwrap();
    let text = texts.iter().find(|(text, _)| text == message).unwrap().1;
    assert!(
        notice.top() > window.bottom(),
        "Notice must appear below the editor: {notice:?}, {window:?}"
    );
    assert!(notice.contains_rect(text));
    i.frame += 7 * 60;
    let (_, texts) = i.show(vec![]);
    assert!(i.tool.ui.status_notice.is_none());
    assert!(!texts.iter().any(|(text, _)| text == message));
}
