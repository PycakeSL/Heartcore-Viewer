// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/skins/default/xui/en/panel_preferences_backup.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//     with changes by Zi Ree (FS:Zi, settings backup)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Preferences › Language and links: the interface's language, whether new
//! versions are told of, whether the `secondlife:` links of web pages open
//! in this viewer, the backup of the settings (`options/backup.rs`), and
//! the removal of Aurora from this computer (`uninstall.rs`).

use super::super::COMBO_W;
use super::super::cx::{Cx, Nothing, field};
use egui::{RichText, Vec2};

fn language_choices() -> &'static [(&'static str, String)] {
    static CHOICES: std::sync::OnceLock<Vec<(&'static str, String)>> = std::sync::OnceLock::new();
    CHOICES.get_or_init(|| {
        let mut languages: Vec<_> = aurora_i18n::available_languages().collect();
        aurora_i18n::language_menu_order(&mut languages, aurora_i18n::system_language());
        languages
            .into_iter()
            .map(|(code, name)| {
                let label = match code {
                    "en" | "en-GB" | "en-AU" => name.to_owned(),
                    _ => format!("{name} ({code})"),
                };
                (code, label)
            })
            .collect()
    })
}

pub fn page(cx: &mut Cx) {
    use aurora_i18n::tr;
    cx.group(tr!("language-choice"), |cx| {
        let choices = language_choices();
        let languages: Vec<_> = choices.iter().map(|(_, label)| label.as_str()).collect();
        cx.keywords(&languages.join(" "))
            .row(tr!("language-choice"), tr!("language-help"), &field!(language), |ui, s| {
                let selected = if s.language == "default" || s.language.is_empty() {
                    tr!("language-system")
                } else {
                    let codes: Vec<_> = choices.iter().map(|(code, _)| *code).collect();
                    let code = aurora_i18n::resolve_language(&s.language, "", &codes);
                    choices
                        .iter()
                        .find(|(key, _)| *key == code)
                        .map_or_else(|| aurora_i18n::text_in("en", "language-name"), |(_, label)| label.as_str())
                };
                let mut changed = false;
                egui::ComboBox::from_id_salt(ui.scope_id().with("ui-language"))
                    .width(COMBO_W)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(&mut s.language, "default".to_owned(), tr!("language-system"))
                            .changed();
                        for (code, label) in choices {
                            changed |= ui.selectable_value(&mut s.language, (*code).to_owned(), label).changed();
                        }
                    });
                changed
            });
    });
    cx.group(tr!("ui-options-new-versions"), |cx| {
        cx.toggle(
            tr!("ui-options-new-version-notice"),
            tr!("ui-options-new-version-notice-help"),
            &field!(new_version_notice),
        );
    });
    // the system's state, not a saved setting, so outside the page's reset;
    // the Legacy Viewer's installer asks it once
    if crate::url_scheme::supported() {
        let p = cx.p;
        cx.group(tr!("ui-options-slurl-links"), |cx| {
            use crate::url_scheme::Handler;
            let handler = crate::url_scheme::handler();
            if let Handler::Other(program) = &handler {
                cx.note(&tr!("ui-options-slurl-links-other", program = program.clone()));
            }
            cx.link_as("system.slurl_links").row(
                tr!("ui-options-slurl-links-open"),
                tr!("ui-options-slurl-links-open-help"),
                &Nothing,
                |ui, _| {
                    let mut on = handler == Handler::This;
                    if super::super::toggle(ui, &p, &mut on) {
                        let done = if on {
                            crate::url_scheme::register()
                        } else {
                            crate::url_scheme::unregister()
                        };
                        if let Err(e) = done {
                            log::warn!("secondlife links: {e}");
                        }
                        crate::url_scheme::refresh();
                    }
                    false
                },
            );
        });
    }
    // Legacy Viewer › Backup (panel_preferences_backup.xml): files, not
    // settings, so outside the page's reset
    let p = cx.p;
    cx.group(tr!("ui-options-backup"), |cx| {
        use crate::ui::widgets::{ActionKind, action_button, action_button_if};
        let size = Vec2::new(0.0, 26.0);
        cx.link_as("system.backup_save").row_with(
            tr!("ui-options-backup-save"),
            tr!("ui-options-backup-save-help"),
            &Nothing,
            |ui, _, st, r| {
                ui.vertical(|ui| {
                    if action_button(
                        ui,
                        &p,
                        "file-download-filled",
                        tr!("ui-options-backup-save-button"),
                        ActionKind::Flat,
                        size,
                    )
                    .clicked()
                    {
                        r.back_up = true;
                    }
                    if !st.backup_status.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&st.backup_status).size(11.5).color(p.muted)).wrap());
                    }
                });
                false
            },
        );
        cx.link_as("system.backup_restore").row_with(
            tr!("ui-options-backup-restore"),
            tr!("ui-options-backup-restore-help"),
            &Nothing,
            |ui, _, st, r| {
                ui.vertical(|ui| {
                    if action_button(
                        ui,
                        &p,
                        "file-upload-filled",
                        tr!("ui-options-backup-restore-button"),
                        ActionKind::Flat,
                        size,
                    )
                    .clicked()
                    {
                        r.pick_backup = true;
                    }
                    if !st.restore_status.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&st.restore_status).size(11.5).color(p.muted)).wrap());
                    }
                });
                false
            },
        );
        cx.link_as("system.legacy_lists").row_with(
            tr!("ui-options-legacy-lists"),
            tr!("ui-options-legacy-lists-help"),
            &Nothing,
            |ui, _, st, r| {
                ui.vertical(|ui| {
                    let ready = st.legacy_lists_ready;
                    if action_button_if(
                        ui,
                        &p,
                        "file-import",
                        tr!("ui-options-legacy-lists-button"),
                        ActionKind::Flat,
                        size,
                        ready,
                    )
                    .clicked()
                    {
                        r.find_legacy_lists = true;
                    }
                    if !ready {
                        ui.label(RichText::new(tr!("ui-options-legacy-lists-no-account")).size(11.5).color(p.muted));
                    }
                    if !st.legacy_lists_status.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&st.legacy_lists_status).size(11.5).color(p.muted)).wrap());
                    }
                });
                false
            },
        );
    });
    // the Legacy Viewer's uninstaller, from the viewer (uninstall.rs): what
    // it registered outside its folders, confirmed first
    cx.group(tr!("ui-options-remove-aurora"), |cx| {
        use crate::ui::widgets::{ActionKind, action_button};
        cx.link_as("system.remove_aurora").row_with(
            tr!("ui-options-remove-aurora"),
            tr!("ui-options-remove-aurora-help"),
            &Nothing,
            |ui, _, _, r| {
                if action_button(
                    ui,
                    &p,
                    "trash-filled",
                    tr!("ui-options-remove-aurora-button"),
                    ActionKind::Danger,
                    Vec2::new(0.0, 26.0),
                )
                .clicked()
                {
                    r.uninstall = true;
                }
                false
            },
        );
    });
}
