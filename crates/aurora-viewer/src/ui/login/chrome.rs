//! Shared login information, the footer with the version and Quit, and the
//! preferences buttons.
use super::{LoginAction, LoginForm};
use crate::theme::Palette;
use crate::ui::{
    icons::Icons,
    widgets::{self, ActionKind},
};
use egui::{Color32, Context, Id, Sense, Vec2};

const ACTION_TOP: f32 = 20.0;
const ACTION_SIZE: f32 = 30.0;

/// Height of the footer's buttons, and of its texts, which line up with them.
const FOOTER_ROW: f32 = 30.0;

/// A text of the footer's row, as tall as the buttons and placed like their
/// labels (`row_text_origin`), so the whole row lines up.
fn row_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), widgets::control_font(ui, 12.5), color);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x, FOOTER_ROW), Sense::hover());
    let at = widgets::row_text_origin(ui.painter(), &galley, rect.left(), rect.center().y);
    ui.painter().galley(at, galley, color);
}

pub fn footer(ctx: &Context, p: &Palette, icons: &Icons, form: &mut LoginForm) -> LoginAction {
    let mut action = LoginAction::None;
    if form.safe_graphics.is_some()
        || form.photo_quality_off
        || form.camera_limits_restored
        || form.driver_notice.is_some()
        || form.software_notice.is_some()
    {
        super::driver_notice::column(ctx, |ui, width| {
            // first: nothing else on this screen matters as much while the
            // processor draws every image
            if let Some(s) = &form.software_notice
                && super::software_notice::card(ui, p, icons, s, width)
            {
                action = LoginAction::DismissSoftwareNotice;
            }
            if let Some(state) = form.safe_graphics
                && let Some(choice) = super::safe_graphics_notice::card(ui, p, icons, state, width)
            {
                action = LoginAction::SafeGraphics(choice);
            }
            if form.photo_quality_off
                && let Some(back_on) = super::photo_quality_notice::card(ui, p, icons, width)
            {
                action = LoginAction::PhotoQualityOff(back_on);
            }
            if form.camera_limits_restored
                && let Some(open) = super::camera_limits_notice::card(ui, p, icons, width)
            {
                action = LoginAction::CameraLimits(open);
            }
            if let Some(notice) = &form.driver_notice
                && super::driver_notice::card(ui, p, icons, notice, width)
            {
                action = LoginAction::DismissDriverNotice;
            }
        });
    }
    // The preferences before login (Firestorm opens them from the menu bar of
    // its login screen, menu_login.xml): one cogwheel in the top right corner.
    egui::Area::new(Id::unique("login_settings"))
        .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-25.0, ACTION_TOP))
        .show(ctx, |ui| {
            if widgets::action_button(ui, p, "settings-filled", "", ActionKind::Flat, Vec2::splat(ACTION_SIZE))
                .on_hover_text(aurora_i18n::tr!("common-preferences"))
                .clicked()
            {
                action = LoginAction::Preferences;
            }
        });
    // Left of it, the way to a larger, more readable interface before the
    // first login: Preferences › Accessibility.
    egui::Area::new(Id::unique("login_accessibility"))
        .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-63.0, ACTION_TOP))
        .show(ctx, |ui| {
            if widgets::action_button(ui, p, "accessible-filled", "", ActionKind::Flat, Vec2::splat(ACTION_SIZE))
                .on_hover_text(aurora_i18n::tr!("login-accessibility"))
                .clicked()
            {
                action = LoginAction::Accessibility;
            }
        });
    egui::Area::new(Id::unique("login_quit"))
        .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-25.0, -20.0))
        .show(ctx, |ui| {
            let size = Vec2::new(0.0, FOOTER_ROW);
            if widgets::action_button(ui, p, "power", aurora_i18n::tr!("common-quit"), ActionKind::FlatDanger, size).clicked() {
                action = LoginAction::Quit;
            }
        });
    egui::Area::new(Id::unique("login_footer_version"))
        .anchor(egui::Align2::LEFT_BOTTOM, Vec2::new(25.0, -20.0))
        .show(ctx, |ui| {
            let label = aurora_i18n::tr!("ui-login-aurora-viewer-v", value0 = aurora_version::version().to_string());
            row_text(ui, &label, p.muted);
        });
    action
}
