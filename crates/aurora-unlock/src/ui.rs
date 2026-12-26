//! The Unlocker's window: the lock on top, then each way to open it, then its
//! text. It draws and reports; `main.rs` acts.

use crate::theme::{self, *};
use aurora_i18n::tr;
use aurora_timelock::{Lock, words};
use egui::{RichText, Vec2};
use std::path::PathBuf;
use zeroize::Zeroizing;

/// The safety unlock, as the window shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Safety {
    #[default]
    Stopped,
    /// Seconds left, once the speed is known.
    Working(Option<u64>),
    /// The computer runs on its battery.
    Waiting,
}

#[derive(Default)]
pub struct Model {
    pub path: PathBuf,
    pub lock: Option<Lock>,
    /// Unix time, by the computer's clock: for the display only.
    pub now: u64,
    /// Fetching the key of the date.
    pub asking: bool,
    pub safety: Safety,
    /// How much of the safety unlock is done, from 0 to 1.
    pub part: f64,
    pub unsaved: bool,
    pub on_battery: bool,
    pub answer: String,
    pub text: Option<Zeroizing<String>>,
    /// Something readable in the file was changed.
    pub changed: bool,
    pub problem: Option<&'static str>,
    pub copied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Choose,
    OpenByDate,
    OpenByKeyholder,
    Start,
    Pause,
    OnBattery(bool),
    Copy,
    SaveText,
}

pub fn show(ui: &mut egui::Ui, model: &mut Model) -> Option<Action> {
    let mut action = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(PANEL).inner_margin(20.0))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                file(ui, model, &mut action);
                if let Some(problem) = model.problem {
                    ui.label(RichText::new(problem).color(DANGER));
                }
                if model.text.is_some() {
                    opened(ui, model, &mut action);
                } else if let Some(lock) = &model.lock {
                    let (hours, held) = (lock.safety_hours(), lock.keyholder().is_some());
                    date(ui, model, lock, &mut action);
                    if held {
                        keyholder(ui, model, &mut action);
                    }
                    safety(ui, model, hours, &mut action);
                }
            });
        });
    action
}

fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(MUTED)).wrap());
}

/// One way to open the lock.
fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(FIELD).inner_margin(12.0).corner_radius(3.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(theme::strong(title).size(14.0).color(INK));
        body(ui);
    });
}

fn file(ui: &mut egui::Ui, model: &Model, action: &mut Option<Action>) {
    ui.horizontal(|ui| {
        let name = match &model.lock {
            Some(lock) if !lock.name().is_empty() => lock.name().to_owned(),
            Some(_) => model
                .path
                .file_stem()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            None => tr!("unlock-title").to_owned(),
        };
        let button = theme::plain(tr!("unlock-choose"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(model.safety == Safety::Stopped, button).clicked() {
                *action = Some(Action::Choose);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(theme::strong(name).size(19.0).color(INK)).truncate());
            });
        });
    });
    match &model.lock {
        None => note(ui, tr!("unlock-drop")),
        Some(_) => note(ui, model.path.display().to_string()),
    }
}

fn date(ui: &mut egui::Ui, model: &Model, lock: &Lock, action: &mut Option<Action>) {
    section(ui, tr!("unlock-date"), |ui| {
        let date = words::date(lock.opens());
        let left = lock.opens().saturating_sub(model.now);
        match lock.earliest() {
            _ if left == 0 => {
                ui.label(RichText::new(tr!("unlock-date-passed", date = date)).color(SUCCESS));
            }
            Some(earliest) => {
                ui.label(words::between(earliest, lock.opens()));
                note(ui, tr!("timelock-random-note"));
            }
            None => {
                ui.label(tr!("unlock-opens-on", date = date, left = words::span(left)));
            }
        }
        ui.horizontal(|ui| {
            let label = tr!("common-open");
            let button = if left > 0 { theme::plain(label) } else { theme::primary(label) };
            if ui.add_enabled(!model.asking, button).clicked() {
                *action = Some(Action::OpenByDate);
            }
            if model.asking {
                ui.spinner();
            }
            note(ui, tr!("unlock-date-note"));
        });
    });
}

fn keyholder(ui: &mut egui::Ui, model: &mut Model, action: &mut Option<Action>) {
    section(ui, tr!("timelock-tab-keyholder"), |ui| {
        note(ui, tr!("unlock-keyholder-note"));
        ui.horizontal(|ui| {
            let button = theme::plain(tr!("common-open"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!model.answer.trim().is_empty(), button).clicked() {
                    *action = Some(Action::OpenByKeyholder);
                }
                let hint = RichText::new("heartkey1-…").color(MUTED_DIM);
                ui.add(
                    egui::TextEdit::singleline(&mut model.answer)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                );
            });
        });
    });
}

fn safety(ui: &mut egui::Ui, model: &Model, hours: u32, action: &mut Option<Action>) {
    section(ui, tr!("timelock-safety"), |ui| {
        note(ui, tr!("unlock-safety-note", time = words::hours(hours)));
        let shown = format!("{:.3} %", (model.part * 100_000.0).floor() / 1000.0);
        ui.add(
            egui::ProgressBar::new(model.part as f32)
                .fill(ACCENT)
                .corner_radius(3.0)
                .desired_height(18.0)
                .text(RichText::new(shown).size(12.0).color(INK)),
        );
        match model.safety {
            Safety::Stopped => {}
            Safety::Working(None) => note(ui, tr!("unlock-measuring")),
            Safety::Working(Some(left)) => note(ui, tr!("unlock-left", left = words::span(left))),
            Safety::Waiting => {
                ui.label(RichText::new(tr!("unlock-waiting")).color(WARN));
            }
        }
        ui.horizontal(|ui| {
            if model.safety == Safety::Stopped {
                let label = if model.part > 0.0 {
                    tr!("unlock-resume")
                } else {
                    tr!("unlock-start")
                };
                if ui.add(theme::plain(label)).clicked() {
                    *action = Some(Action::Start);
                }
            } else if ui.add(theme::plain(tr!("unlock-pause"))).clicked() {
                *action = Some(Action::Pause);
            }
            let mut on = model.on_battery;
            if ui.checkbox(&mut on, tr!("unlock-on-battery")).changed() {
                *action = Some(Action::OnBattery(on));
            }
        });
        if model.unsaved {
            ui.add(egui::Label::new(RichText::new(tr!("unlock-not-saved")).color(DANGER)).wrap());
        } else if model.part > 0.0 {
            let file = crate::work::progress_file(&model.path);
            let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            note(ui, tr!("unlock-saved-in", file = name));
        }
    });
}

fn opened(ui: &mut egui::Ui, model: &Model, action: &mut Option<Action>) {
    let Some(text) = &model.text else { return };
    ui.label(RichText::new(tr!("unlock-opened")).color(SUCCESS));
    if model.changed {
        ui.add(egui::Label::new(RichText::new(tr!("timelock-changed")).color(WARN)).wrap());
    }
    ui.horizontal(|ui| {
        if ui.add(theme::primary(tr!("common-copy"))).clicked() {
            *action = Some(Action::Copy);
        }
        if ui.add(theme::plain(tr!("timelock-save-text"))).clicked() {
            *action = Some(Action::SaveText);
        }
        if model.copied {
            note(ui, tr!("timelock-copied"));
        }
    });
    let mut shown: &str = text;
    ui.add_sized(
        Vec2::new(ui.available_width(), ui.available_height().max(160.0)),
        egui::TextEdit::multiline(&mut shown).margin(10.0),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{painter::Painter, theme};
    use aurora_timelock::{Rules, keyholder::Secret};

    /// Each state of the window draws, in the languages it has texts for;
    /// `AURORA_CAPTURE` names a folder to look at the pictures in.
    #[test]
    fn every_state_of_the_window_draws() {
        let rules = Rules {
            name: "New year".to_owned(),
            now: 1_800_000_000,
            opens: 1_800_400_000,
            earliest: None,
            safety_hours: 72,
            keyholder: Secret::make().unwrap().card(),
        };
        let lock = Lock::make("text", &rules).unwrap();
        let random = Rules {
            earliest: Some(1_800_200_000),
            keyholder: None,
            ..rules
        };
        let random = Lock::make("text", &random).unwrap();
        let model = |lock: Option<&Lock>| Model {
            path: "C:/Locks/New year.heartlock".into(),
            lock: lock.cloned(),
            now: 1_800_000_000,
            ..Default::default()
        };
        let states = || {
            vec![
                ("empty", model(None)),
                ("closed", model(Some(&lock))),
                ("random", model(Some(&random))),
                (
                    "working",
                    Model {
                        now: 1_800_400_003,
                        safety: Safety::Working(Some(200_000)),
                        part: 0.123_456,
                        problem: Some(tr!("timelock-error-offline")),
                        ..model(Some(&lock))
                    },
                ),
                (
                    "waiting",
                    Model {
                        safety: Safety::Waiting,
                        part: 0.5,
                        unsaved: true,
                        asking: true,
                        ..model(Some(&lock))
                    },
                ),
                (
                    "opened",
                    Model {
                        text: Some(Zeroizing::new("First line\nSecond line".to_owned())),
                        changed: true,
                        copied: true,
                        ..model(Some(&lock))
                    },
                ),
            ]
        };
        let folder = std::env::var_os("AURORA_CAPTURE").map(PathBuf::from);
        for language in ["en", "fr", "ja"] {
            aurora_i18n::select(language, None);
            for (name, mut model) in states() {
                let (context, mut painter) = (egui::Context::default(), Painter::default());
                theme::apply(&context, language);
                let size = [620, 640];
                let input = || egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(620.0, 640.0))),
                    ..Default::default()
                };
                let mut pixels = vec![0; size[0] * size[1]];
                for _ in 0..2 {
                    let output = context.run_ui(input(), |ui| assert_eq!(show(ui, &mut model), None));
                    let shapes = context.tessellate(output.shapes, 1.0);
                    painter.paint(&mut pixels, size, &shapes, &output.textures_delta, 1.0, PANEL);
                }
                let first = pixels[0];
                assert!(pixels.iter().any(|pixel| *pixel != first), "{language} {name} is empty");
                if let Some(folder) = &folder {
                    let rgb: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
                    let file = folder.join(format!("unlock-{name}-{language}.png"));
                    image::save_buffer(file, &rgb, 620, 640, image::ColorType::Rgb8).unwrap();
                }
            }
        }
    }
}
