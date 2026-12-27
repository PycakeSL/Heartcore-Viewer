//! The Unlocker's window: the lock on top, then each way to open it, then its
//! text. It draws and reports; `main.rs` acts.

use crate::look::{self, Icon, titled};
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
    /// The saved progress is there and cannot be used.
    pub lost: bool,
    /// Windows opens the window again after a restart, and the work goes on.
    pub again: bool,
    pub on_battery: bool,
    /// The request was copied, and what to say of it.
    pub asked: Option<&'static str>,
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
    /// Copy the request to send the keyholder.
    AskKeyholder,
    OpenByKeyholder,
    Start,
    /// Leave the saved progress that cannot be used, and start from nothing.
    StartOver,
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
                match &model.lock {
                    Some(lock) => file(ui, model, lock, &mut action),
                    None => welcome(ui, &mut action),
                }
                if let Some(problem) = model.problem {
                    look::notice(ui, problem, DANGER);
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

/// No lock yet.
fn welcome(ui: &mut egui::Ui, action: &mut Option<Action>) {
    ui.vertical_centered(|ui| {
        ui.add_space(70.0);
        look::picture(ui, Icon::Lock, 96.0, ACCENT_LIGHT);
        ui.add_space(10.0);
        ui.label(theme::strong(tr!("unlock-title")).size(22.0).color(INK));
        ui.scope(|ui| {
            ui.set_max_width(400.0);
            ui.add(egui::Label::new(RichText::new(tr!("unlock-drop")).color(MUTED)).wrap());
        });
        ui.add_space(10.0);
        if ui.add(theme::primary(tr!("unlock-choose"))).clicked() {
            *action = Some(Action::Choose);
        }
    });
}

/// The lock: its name, where it is, and the time that has passed.
fn file(ui: &mut egui::Ui, model: &Model, lock: &Lock, action: &mut Option<Action>) {
    let (opens, earliest) = (lock.opens(), lock.earliest());
    let open = model.text.is_some() || opens <= model.now;
    look::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (icon, color) = match earliest {
                _ if open => (Icon::Open, SUCCESS),
                Some(_) => (Icon::Random, ACCENT_LIGHT),
                None => (Icon::Lock, ACCENT_LIGHT),
            };
            look::picture(ui, icon, 56.0, color);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = theme::plain(tr!("unlock-choose"));
                if ui.add_enabled(model.safety == Safety::Stopped, button).clicked() {
                    *action = Some(Action::Choose);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add_space(5.0);
                    let name = match lock.name() {
                        "" => model.path.file_stem().map(|name| name.to_string_lossy().into_owned()),
                        name => Some(name.to_owned()),
                    };
                    ui.add(egui::Label::new(theme::strong(name.unwrap_or_default()).size(19.0).color(INK)).truncate());
                    let path = RichText::new(model.path.display().to_string()).size(12.0).color(MUTED);
                    ui.add(egui::Label::new(path).truncate());
                });
            });
        });
        if !open {
            let made = lock.created();
            let part = |at: u64| at.saturating_sub(made) as f32 / opens.saturating_sub(made).max(1) as f32;
            look::bar(ui, 6.0, part(model.now), earliest.map(part));
        }
    });
}

fn date(ui: &mut egui::Ui, model: &Model, lock: &Lock, action: &mut Option<Action>) {
    titled(ui, Icon::Calendar, tr!("unlock-date"), |ui| {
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
    titled(ui, Icon::Key, tr!("timelock-tab-keyholder"), |ui| {
        note(ui, tr!("timelock-ask-note"));
        ui.horizontal(|ui| {
            if ui.add_enabled(!model.asking, theme::plain(tr!("timelock-ask"))).clicked() {
                *action = Some(Action::AskKeyholder);
            }
            let button = theme::plain(tr!("common-open"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!model.asking && !model.answer.trim().is_empty(), button).clicked() {
                    *action = Some(Action::OpenByKeyholder);
                }
                let hint = RichText::new("heartkey2-…").color(MUTED_DIM);
                ui.add(
                    egui::TextEdit::singleline(&mut model.answer)
                        .hint_text(hint)
                        .desired_width(f32::INFINITY),
                );
            });
        });
        if let Some(said) = model.asked {
            ui.add(egui::Label::new(RichText::new(said).size(12.0).color(SUCCESS)).wrap());
        }
    });
}

fn safety(ui: &mut egui::Ui, model: &Model, hours: u32, action: &mut Option<Action>) {
    titled(ui, Icon::Shield, tr!("timelock-safety"), |ui| {
        note(ui, tr!("unlock-safety-note", time = words::hours(hours)));
        if model.part > 0.0 || model.safety != Safety::Stopped {
            look::bar(ui, 8.0, model.part as f32, None);
            ui.horizontal(|ui| {
                let shown = format!("{:.3} %", (model.part * 100_000.0).floor() / 1000.0);
                ui.label(theme::strong(shown).color(INK));
                let (text, color) = match model.safety {
                    Safety::Stopped => return,
                    Safety::Working(None) => (tr!("unlock-measuring").to_owned(), MUTED),
                    Safety::Working(Some(left)) => (tr!("unlock-left", left = words::span(left)), MUTED),
                    Safety::Waiting => (tr!("unlock-waiting").to_owned(), WARN),
                };
                ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).truncate());
            });
        }
        ui.horizontal(|ui| {
            if model.safety == Safety::Stopped {
                let label = if model.lost {
                    tr!("unlock-try-again")
                } else if model.part > 0.0 {
                    tr!("unlock-resume")
                } else {
                    tr!("unlock-start")
                };
                if ui.add(theme::plain(label)).clicked() {
                    *action = Some(Action::Start);
                }
                if model.lost && ui.add(theme::plain(tr!("unlock-start-over"))).clicked() {
                    *action = Some(Action::StartOver);
                }
            } else if ui.add(theme::plain(tr!("unlock-pause"))).clicked() {
                *action = Some(Action::Pause);
            }
            let mut on = model.on_battery;
            if ui.checkbox(&mut on, tr!("unlock-on-battery")).changed() {
                *action = Some(Action::OnBattery(on));
            }
        });
        if model.lost {
            look::notice(ui, tr!("unlock-lost"), DANGER);
        } else if model.unsaved {
            look::notice(ui, tr!("unlock-not-saved"), DANGER);
        } else if model.part > 0.0 {
            let file = crate::work::progress_file(&model.path);
            let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            note(ui, tr!("unlock-saved-in", file = name));
        }
        if model.again {
            note(ui, tr!("unlock-again"));
        }
    });
}

fn opened(ui: &mut egui::Ui, model: &Model, action: &mut Option<Action>) {
    let Some(text) = &model.text else { return };
    if model.changed {
        look::notice(ui, tr!("timelock-changed"), WARN);
    }
    look::card(ui, |ui| {
        ui.horizontal(|ui| {
            if ui.add(theme::primary(tr!("common-copy"))).clicked() {
                *action = Some(Action::Copy);
            }
            if ui.add(theme::plain(tr!("timelock-save-text"))).clicked() {
                *action = Some(Action::SaveText);
            }
            let said = if model.copied {
                tr!("timelock-copied")
            } else {
                tr!("unlock-opened")
            };
            ui.label(RichText::new(said).color(SUCCESS));
        });
        let mut shown: &str = text;
        ui.add_sized(
            Vec2::new(ui.available_width(), ui.available_height().max(160.0)),
            egui::TextEdit::multiline(&mut shown).frame(egui::Frame::NONE),
        );
    });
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
                        again: true,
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
                        asked: Some(tr!("timelock-ask-not-kept")),
                        ..model(Some(&lock))
                    },
                ),
                (
                    "lost",
                    Model {
                        lost: true,
                        ..model(Some(&random))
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
