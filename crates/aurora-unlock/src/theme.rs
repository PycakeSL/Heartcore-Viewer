//! Heartcore's look (docs/BRANDING.md), in the few colours the Unlocker needs:
//! the values of the viewer's default theme (`theme.rs` there).

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, RichText, Stroke, Vec2};
use std::{path::PathBuf, sync::Arc};

pub const PANEL: Color32 = Color32::from_rgb(0x25, 0x28, 0x30);
pub const FIELD: Color32 = Color32::from_rgb(0x18, 0x1B, 0x23);
pub const RAISED: Color32 = Color32::from_rgb(0x36, 0x3B, 0x47);
pub const ACCENT: Color32 = Color32::from_rgb(0xDC, 0x27, 0x42);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(0xA8, 0x16, 0x2F);
/// The accent on a dark face.
pub const ACCENT_LIGHT: Color32 = Color32::from_rgb(0xF5, 0x5A, 0x70);
/// The red of the brand's gradient, which starts at black.
pub const BRAND: Color32 = Color32::from_rgb(0xD8, 0x1E, 0x3A);
pub const INK: Color32 = Color32::from_rgb(0xE8, 0xED, 0xFB);
pub const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA6, 0xC6);
pub const MUTED_DIM: Color32 = Color32::from_rgb(0x6F, 0x7B, 0xA0);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const SUCCESS: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);
pub const WARN: Color32 = Color32::from_rgb(0xFB, 0x92, 0x3C);

/// The viewer's own fonts for Latin, Greek and Cyrillic letters.
static REGULAR: &[u8] = include_bytes!("../../aurora-viewer/assets/fonts/NotoSans-Regular.ttf");
static SEMIBOLD: &[u8] = include_bytes!("../../aurora-viewer/assets/fonts/NotoSans-SemiBold.ttf");

const YU_GOTHIC: &str = "YuGothM.ttc";

/// Windows' fonts for the other scripts, as the viewer uses them. The same
/// character is drawn differently in Japanese and in Chinese, so the font of
/// the window's language comes first.
fn system_fonts(language: &str) -> Vec<&'static str> {
    let mut fonts = vec![YU_GOTHIC, "msyh.ttc", "msjh.ttc", "malgun.ttf", "segoeui.ttf", "seguisym.ttf"];
    let first = match language {
        "zh-Hans" => "msyh.ttc",
        "zh-Hant" => "msjh.ttc",
        _ => YU_GOTHIC,
    };
    fonts.sort_by_key(|font| *font != first);
    fonts
}

fn strong_family() -> FontFamily {
    FontFamily::Name("strong".into())
}

pub fn apply(context: &egui::Context, language: &str) {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, data: FontData, family: FontFamily| {
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        fonts.families.entry(family).or_default().push(name.to_owned());
    };
    add("regular", FontData::from_static(REGULAR), FontFamily::Proportional);
    add("semibold", FontData::from_static(SEMIBOLD), strong_family());
    let windows = std::env::var_os("SystemRoot").map(|root| PathBuf::from(root).join("Fonts"));
    let mut others = Vec::new();
    for name in system_fonts(language) {
        if let Some(bytes) = windows.as_ref().and_then(|folder| std::fs::read(folder.join(name)).ok()) {
            let mut data = FontData::from_owned(bytes);
            if name == YU_GOTHIC {
                // the space it leaves between lines put Japanese a third of
                // its size above the Latin text around it
                data.tweak.y_offset_factor = 0.31;
            }
            fonts.font_data.insert(name.to_owned(), Arc::new(data));
            others.push(name.to_owned());
        }
    }
    for family in [FontFamily::Proportional, strong_family()] {
        fonts.families.entry(family).or_default().extend(others.iter().cloned());
    }
    let same = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.insert(FontFamily::Monospace, same);
    context.set_fonts(fonts);

    context.set_theme(egui::Theme::Dark);
    context.all_styles_mut(|style| {
        style.spacing.button_padding = Vec2::new(12.0, 5.0);
        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.extreme_bg_color = Color32::from_rgb(0x0B, 0x0D, 0x13);
        visuals.override_text_color = None;
        visuals.selection.bg_fill = ACCENT_DEEP;
        visuals.selection.stroke = Stroke::new(1.0, INK);
        let widgets = &mut visuals.widgets;
        let faces = [
            (&mut widgets.noninteractive, PANEL),
            (&mut widgets.inactive, RAISED),
            (&mut widgets.hovered, RAISED.gamma_multiply(1.3)),
            (&mut widgets.active, ACCENT_DEEP),
            (&mut widgets.open, RAISED),
        ];
        for (face, fill) in faces {
            face.bg_fill = fill;
            face.weak_bg_fill = fill;
            face.bg_stroke = Stroke::NONE;
            face.fg_stroke = Stroke::new(1.0, INK);
            face.corner_radius = CornerRadius::same(3);
            face.expansion = 0.0;
        }
    });
}

pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).family(strong_family())
}

pub fn plain(label: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(label).color(INK)).fill(RAISED)
}

/// The one button the window expects next.
pub fn primary(label: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(ACCENT)
}
