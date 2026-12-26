use super::*;

fn text_position(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos + text.galley.size() * 0.5),
            _ => None,
        })
        .next_back()
        .expect("menu item visible")
}

fn has_text(output: &egui::FullOutput, label: &str) -> bool {
    output
        .shapes
        .iter()
        .any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label))
}

fn click_events(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

/// Build › Import is a submenu of the imports (human request, 2026-11-26):
/// hovering it lists them, and a click on one asks for its import.
#[test]
fn import_menu_is_in_build_and_lists_the_imports_in_its_submenu() {
    let ctx = egui::Context::default();
    let theme = crate::theme::Theme::default();
    theme.apply(&ctx, 1.0);
    let p = theme.palette();
    let mut time = 0.0;
    let mut frame = |events| {
        time += 0.2;
        let mut action = BarAction::None;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 600.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button(aurora_i18n::tr!("common-build"), |ui| {
                        build_menu(ui, &p, &mut action, false, false, Default::default())
                    });
                });
            },
        );
        output.textures_delta.clear();
        (output, action)
    };
    let (output, _) = frame(Vec::new());
    let build = text_position(&output, aurora_i18n::tr!("common-build"));
    for _ in 0..2 {
        for pressed in [true, false] {
            frame(click_events(build, pressed));
        }
        for _ in 0..4 {
            frame(Vec::new());
        }
        let (output, _) = frame(Vec::new());
        let import = text_position(&output, aurora_i18n::tr!("import-menu"));
        let mut output = output;
        for _ in 0..4 {
            let (shown, action) = frame(vec![egui::Event::PointerMoved(import)]);
            assert!(matches!(action, BarAction::None));
            output = shown;
        }
        for label in [
            aurora_i18n::tr!("import-menu-textures"),
            aurora_i18n::tr!("import-menu-animations"),
            aurora_i18n::tr!("import-menu-sounds"),
            aurora_i18n::tr!("import-menu-materials"),
            aurora_i18n::tr!("import-menu-meshes"),
            aurora_i18n::tr!("toolbar-import-advanced"),
            aurora_i18n::tr!("toolbar-import-local"),
            aurora_i18n::tr!("import-menu-options"),
        ] {
            assert!(has_text(&output, label), "{label}");
        }
        let textures = text_position(&output, aurora_i18n::tr!("import-menu-textures"));
        // along the submenu's row first, so the pointer keeps it open
        frame(vec![egui::Event::PointerMoved(egui::pos2(textures.x, import.y))]);
        frame(click_events(textures, true));
        let (_, action) = frame(click_events(textures, false));
        assert!(matches!(action, BarAction::ImportType(crate::imports::Choice::Texture)));
        assert!(!has_text(&frame(Vec::new()).0, aurora_i18n::tr!("import-menu")));
    }
}

/// The toolbar's Import is Build › Import: the import window (the quick
/// import bar it opened is the import floating block now, human request,
/// 2026-11-25).
#[test]
fn menu_toolbar_import_is_a_ready_command_that_opens_the_import_window() {
    let ctx = egui::Context::default();
    let mut panels = Panels::from_settings(&crate::settings::Settings::default());
    assert!(
        super::super::toolbar::COMMANDS
            .iter()
            .any(|command| command.id == "import" && command.ready)
    );
    assert!(matches!(run_command(&ctx, "import", &mut panels), BarAction::Import));
}

/// The toolbar has one button for the imports: a bar saved with one of the
/// former buttons, or with a copy of a Build › Import entry, drops it.
#[test]
fn the_toolbar_has_one_import_button() {
    use crate::ui::toolbar::{COMMANDS, retired};
    let imports: Vec<_> = COMMANDS.iter().map(|c| c.id).filter(|id| id.starts_with("import")).collect();
    assert_eq!(imports, ["import"]);
    assert!(!retired("import"));
    for id in [
        "import_texture",
        "import_sound",
        "import_animation",
        "import_material",
        "import_mesh",
        "import_local",
        "import_advanced",
        "import_settings",
        "menu:common-build/import-types",
        "menu:common-build/import-types/import-menu-textures",
    ] {
        assert!(retired(id), "{id}");
    }
}

#[test]
fn menu_toolbar_first_batch_dispatches_the_existing_actions_and_windows() {
    let ctx = egui::Context::default();
    let mut panels = Panels::from_settings(&crate::settings::Settings::default());
    for (id, expected) in [
        ("build_edit", BarAction::BuildButton(1)),
        ("build_land", BarAction::BuildButton(3)),
        ("edit_particles", BarAction::EditParticles),
        ("import", BarAction::Import),
        ("buy_currency", BarAction::BuyCurrency),
        ("stand_up", BarAction::StandUp),
        ("fly_override", BarAction::ToggleFlyOverride),
        ("movelock_options", BarAction::MoveLockOptions),
        ("quickjump", BarAction::ToggleQuickjump),
    ] {
        assert!(crate::ui::toolbar::command(id).unwrap().ready, "{id}");
        let actual = run_command(&ctx, id, &mut panels);
        assert_eq!(std::mem::discriminant(&actual), std::mem::discriminant(&expected), "{id}");
        if let BarAction::BuildButton(expected_mode) = expected {
            assert!(matches!(actual, BarAction::BuildButton(mode) if mode == expected_mode), "{id}");
        }
    }
    panels.experiences = false;
    assert!(crate::ui::toolbar::command("experiences").unwrap().ready);
    assert!(matches!(run_command(&ctx, "experiences", &mut panels), BarAction::None));
    assert!(panels.experiences);
}
