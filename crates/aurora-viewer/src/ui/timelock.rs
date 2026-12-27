//! The Time lock window (Me › Time lock, docs/TIMELOCK.md): a new lock, the
//! locks this viewer knows, and the keyholder's side. It draws and reports;
//! `app/timelock.rs` does the work off the frame.
//!
//! No RLVa restriction concerns it, on purpose: a lock may hold what someone
//! needs to get out of one.

mod looks;

use super::environment::cards::{Head, card, slider_row};
use super::widgets::{self, ActionKind, DialogButton, Floater, NoticeKind, action_button, action_button_if};
use crate::theme::Palette;
use crate::timelock::Entry;
use aurora_i18n::tr;
use aurora_timelock::{
    MAX_TEXT, keyholder,
    puzzle::{self, HOURS},
    words::{self, date, length, span},
};
use egui::{Align, Label, Layout, RichText, Vec2};
use looks::{chips, fact, heading, named_fact, picture, pills, time_bar};
use zeroize::Zeroizing;

/// The window's id.
pub const WINDOW: &str = "time_lock";
const BUTTON: Vec2 = Vec2::new(0.0, 26.0);
/// The choices of "Opens in", in seconds; the last one is the longest.
const WAITS: [u64; 7] = [600, 3_600, 86_400, 7 * 86_400, 30 * 86_400, 90 * 86_400, aurora_timelock::LONGEST];
/// How late a random date can begin, in percent of the time chosen, and the step
/// of that choice.
const NOT_BEFORE: std::ops::RangeInclusive<u32> = 0..=75;
const NOT_BEFORE_STEP: f64 = 5.0;
/// How the date of one's own is written, and read.
const DATE: &str = "%Y-%m-%d %H:%M";

/// When a new lock opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// So many seconds after it is locked.
    After(u64),
    /// At this Unix time.
    At(u64),
}

/// A lock to make, as the user confirmed it.
pub struct Draft {
    pub text: Zeroizing<String>,
    pub name: String,
    pub when: When,
    /// A random date: it begins after this part of the time, in percent.
    pub random: Option<u32>,
    pub safety_hours: u32,
    pub keyholder: Option<keyholder::Card>,
}

impl Draft {
    /// The first moment a random date can open at, and the date.
    pub fn dates(&self, now: u64) -> (Option<u64>, u64) {
        dates(self.when, self.random, now)
    }
}

fn dates(when: When, random: Option<u32>, now: u64) -> (Option<u64>, u64) {
    let opens = match when {
        When::After(wait) => now + wait,
        When::At(at) => at,
    };
    let earliest = random.map(|percent| now + opens.saturating_sub(now) * u64::from(percent) / 100);
    (earliest, opens)
}

/// The keyholder's secret in the system's password store.
#[derive(Default)]
pub enum Holder {
    /// Not asked for yet, or the store did not answer.
    #[default]
    Unknown,
    /// Asked for, or being written.
    Busy,
    /// None there yet.
    None,
    Has(keyholder::Secret),
}

/// A text that was opened, shown until the window closes.
pub struct Shown {
    pub number: String,
    pub text: Zeroizing<String>,
    pub changed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Confirmed: ask where to save, then lock.
    Lock,
    /// A test lock of one minute.
    Try,
    AddFile,
    Open(String),
    /// Copy the request to send the keyholder.
    Ask(String),
    /// Open with the keyholder's answer, typed in the window.
    OpenByAnswer(String),
    ShowInFolder(String),
    SaveCopy(String),
    Unlocker(String),
    /// Look at the user's own file, then ask.
    AskRemove(String),
    Remove(String),
    SaveText,
    MakeCard,
    SaveBackup,
    /// Read the secret back from its backup.
    Restore,
}

pub struct TimeLockUi {
    pub tab: usize,
    // the new lock
    pub text: Zeroizing<String>,
    /// That text, or a part of it, went through the clipboard.
    pub from_clipboard: bool,
    pub name: String,
    /// Its place in `WAITS`; past the end: `own_date`.
    pub wait: usize,
    pub own_date: String,
    pub random: bool,
    /// Where a random date begins, in percent of the time.
    not_before: u32,
    pub safety: usize,
    pub with_keyholder: bool,
    pub card: String,
    /// The summary is open, with its box ticked or not.
    pub confirm: Option<bool>,
    // the list
    pub locks: Vec<Entry>,
    pub selected: Option<String>,
    pub shown: Option<Shown>,
    pub answer: String,
    /// The lock to take out of the list, and whether the user's own file of it
    /// is there and whole.
    pub removing: Option<(String, bool)>,
    // the keyholder
    pub holder: Holder,
    /// A backup of that secret was saved.
    pub backed_up: bool,
    pub request: String,
    /// The answer to that request was copied.
    released: bool,
    /// The confirmation that a backup replaces the card there is.
    replacing: bool,
    // all of it
    /// Something is under way: its buttons wait.
    pub busy: bool,
    /// The last result: whether it went well, and what to say.
    pub result: Option<(bool, String)>,
    /// Seconds the computer's clock is wrong by, when it matters.
    pub clock_off: Option<u64>,
    /// The time network did not answer.
    pub offline: bool,
    /// The steps of a safety unlock this computer does in a second.
    pub speed: Option<u64>,
}

impl Default for TimeLockUi {
    fn default() -> Self {
        Self {
            tab: 0,
            text: Zeroizing::default(),
            from_clipboard: false,
            name: String::new(),
            wait: 2,
            own_date: String::new(),
            random: false,
            not_before: 50,
            safety: 0,
            with_keyholder: false,
            card: String::new(),
            confirm: None,
            locks: Vec::new(),
            selected: None,
            shown: None,
            answer: String::new(),
            removing: None,
            holder: Holder::Unknown,
            backed_up: false,
            request: String::new(),
            released: false,
            replacing: false,
            busy: false,
            result: None,
            clock_off: None,
            offline: false,
            speed: None,
        }
    }
}

fn text_field_id() -> egui::Id {
    egui::Id::unique("time_lock_text")
}

/// The same moment in Second Life's time.
fn grid_date(unix: u64) -> String {
    let unix = i64::try_from(unix).unwrap_or(0);
    let offset = crate::world::chat_log::format::pacific_offset_hours(unix) * 3_600;
    chrono::DateTime::from_timestamp(unix + offset, 0).map_or_else(String::new, |time| time.format(DATE).to_string())
}

/// A date of one's own, in the computer's time. In the hour that comes twice
/// a year, the later one: never before what the user may have meant.
fn read_date(text: &str) -> Option<u64> {
    let date = chrono::NaiveDateTime::parse_from_str(text.trim(), DATE).ok()?;
    u64::try_from(date.and_local_timezone(chrono::Local).latest()?.timestamp()).ok()
}

impl TimeLockUi {
    /// When it opens, as chosen; `None`: the date typed is not one.
    fn when(&self) -> Option<When> {
        match WAITS.get(self.wait) {
            Some(wait) => Some(When::After(*wait)),
            None => read_date(&self.own_date).map(When::At),
        }
    }

    fn random_after(&self) -> Option<u32> {
        self.random.then_some(self.not_before)
    }

    /// The lock the fields describe, or what is wrong with them; `Ok(None)`
    /// while there is no text yet.
    fn draft(&self, now: u64) -> Result<Option<Draft>, &'static str> {
        let when = self.when().ok_or_else(|| tr!("timelock-error-date"))?;
        let (earliest, opens) = dates(when, self.random_after(), now);
        aurora_timelock::check_dates(now, earliest, opens).map_err(words::refusal)?;
        if self.text.len() > MAX_TEXT {
            return Err(tr!("timelock-error-too-long"));
        }
        let keyholder = match self.with_keyholder {
            true if self.card.trim().is_empty() => return Ok(None),
            true => Some(keyholder::Card::read(&self.card).ok_or_else(|| tr!("timelock-error-card"))?),
            false => None,
        };
        Ok((!self.text.is_empty()).then(|| Draft {
            text: self.text.clone(),
            name: self.name.clone(),
            when,
            random: self.random_after(),
            safety_hours: self.hours(),
            keyholder,
        }))
    }

    /// The confirmed lock.
    pub fn take_draft(&mut self, now: u64) -> Option<Draft> {
        self.confirm = None;
        self.draft(now).ok().flatten()
    }

    /// It is locked and saved: nothing of it stays here, the text field's
    /// undo included.
    pub fn forget_draft(&mut self, ctx: &egui::Context) {
        if let Some(mut state) = egui::TextEdit::load_state(ctx, text_field_id()) {
            state.clear_undoer();
            state.store(ctx, text_field_id());
        }
        self.text = Zeroizing::default();
        self.from_clipboard = false;
        self.name.clear();
    }

    /// The window closed: what was opened goes, what is being written stays.
    pub fn closed(&mut self) {
        self.shown = None;
        self.answer = String::new();
        self.request = String::new();
        self.released = false;
        self.result = None;
    }

    fn own_card(&self) -> Option<keyholder::Card> {
        match &self.holder {
            Holder::Has(secret) => secret.card(),
            _ => None,
        }
    }

    /// `now`: the time, from the network once it answered.
    pub fn show(&mut self, ctx: &egui::Context, p: &Palette, open: &mut bool, now: u64) -> Option<Action> {
        if !*open {
            return None;
        }
        let mut action = None;
        let screen = ctx.content_rect();
        let size = Vec2::new(560.0, 700.0)
            .min(screen.size() - Vec2::new(40.0, 80.0))
            .max(Vec2::new(420.0, 320.0));
        let at = egui::pos2(screen.center().x - size.x / 2.0, (screen.center().y - size.y / 2.0).max(40.0));
        Floater::new(WINDOW, tr!("timelock-title"), at, size)
            .icon("clock-filled")
            .steady_size()
            .show(ctx, p, open, |ui| {
                let labels = [tr!("timelock-tab-new"), tr!("timelock-tab-locks"), tr!("timelock-tab-keyholder")];
                if widgets::tabs(ui, p, &mut self.tab, &labels.map(|label| (label, true))) {
                    self.result = None;
                }
                ui.add_space(6.0);
                let (mut page, footer) = widgets::above_footer(ui);
                crate::ui::scroll_area::ScrollArea::vertical()
                    .id_salt(self.tab)
                    .auto_shrink([false, false])
                    .show(&mut page, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        self.result_line(ui, p);
                        match self.tab {
                            0 => self.new_lock(ui, p, now),
                            1 => self.my_locks(ui, p, now, &mut action),
                            _ => self.keyholder(ui, p, &mut action),
                        }
                    });
                footer.show(ui, |ui| match self.tab {
                    0 => self.new_lock_buttons(ui, p, now, &mut action),
                    1 if action_button_if(ui, p, "plus", tr!("timelock-add-file"), ActionKind::Flat, BUTTON, !self.busy).clicked() => {
                        action = Some(Action::AddFile);
                    }
                    _ => {}
                });
            });
        self.dialogs(ctx, p, now, &mut action);
        action
    }

    fn result_line(&self, ui: &mut egui::Ui, p: &Palette) {
        if let Some((good, text)) = &self.result {
            let color = if *good { p.success } else { p.danger };
            ui.add(Label::new(RichText::new(text).color(color)).wrap().selectable(true));
        }
    }

    fn new_lock(&mut self, ui: &mut egui::Ui, p: &Palette, now: u64) {
        if let Some(off) = self.clock_off {
            widgets::notice(ui, p, NoticeKind::Warning, |ui| {
                ui.add(Label::new(tr!("timelock-clock-off", time = span(off))).wrap());
            });
        }
        if self.offline {
            widgets::notice(ui, p, NoticeKind::Warning, |ui| {
                ui.add(Label::new(tr!("timelock-offline")).wrap());
            });
        }
        self.preview(ui, p, now);
        card(ui, p, "file-text-filled", tr!("timelock-text"), None, |ui, _| {
            note(ui, p, tr!("timelock-intro"));
            let edit = egui::TextEdit::multiline(&mut *self.text)
                .id(text_field_id())
                .hint_text(tr!("timelock-text-hint"))
                .desired_rows(5)
                .desired_width(f32::INFINITY);
            // the text being locked goes from here once it is: nothing is added
            // to it meanwhile
            let field = ui.add_enabled_ui(!self.busy, |ui| widgets::text_edit(ui, edit)).inner;
            let used = |event: &egui::Event| matches!(event, egui::Event::Paste(_) | egui::Event::Copy | egui::Event::Cut);
            self.from_clipboard |= field.has_focus() && ui.input(|input| input.events.iter().any(used));
            let name = line(&mut self.name).hint_text(tr!("timelock-name"));
            ui.add(name.char_limit(aurora_timelock::file::MAX_NAME));
            note(ui, p, tr!("timelock-name-note"));
        });
        card(ui, p, "calendar-filled", tr!("timelock-opens-in"), None, |ui, _| {
            self.date_choice(ui, p, now);
        });
        self.random_choice(ui, p, now);
        card(ui, p, "shield-filled", tr!("timelock-safety"), None, |ui, _| {
            pills(ui, p, &mut self.safety, HOURS.map(words::hours));
            note(ui, p, tr!("timelock-safety-note", time = words::hours(self.hours())));
            if let Some(time) = self.hours_here(self.hours()) {
                note(ui, p, tr!("timelock-safety-here", time = time));
            }
        });
        self.keyholder_choice(ui, p);
    }

    /// The lock as it stands, on top of its choices.
    fn preview(&self, ui: &mut egui::Ui, p: &Palette, now: u64) {
        widgets::surface(ui, p, |ui| {
            ui.set_width(ui.available_width());
            let Some(when) = self.when() else {
                let words = (tr!("timelock-opens"), "…", tr!("timelock-error-date"));
                return heading(ui, p, ("calendar-filled", p.muted), words, |_| {});
            };
            let (earliest, opens) = dates(when, self.random_after(), now);
            let wait = match when {
                When::After(wait) => length(wait),
                When::At(at) => span(at.saturating_sub(now)),
            };
            let wait = match earliest {
                Some(_) => tr!("timelock-at-most", time = wait),
                None => tr!("timelock-in", time = wait),
            };
            let mut about = vec![("hourglass-filled", wait), ("shield-filled", words::hours(self.hours()))];
            if self.with_keyholder {
                about.push(("key-filled", tr!("timelock-tab-keyholder").to_owned()));
            }
            opening_heading(ui, p, now, (earliest, opens), |ui| chips(ui, p, &about));
        });
    }

    fn hours(&self) -> u32 {
        HOURS.get(self.safety).copied().unwrap_or(HOURS[0])
    }

    /// How long a safety unlock of so many hours would take on this computer.
    fn hours_here(&self, hours: u32) -> Option<String> {
        puzzle::steps(hours).checked_div(self.speed?).map(span)
    }

    fn date_choice(&mut self, ui: &mut egui::Ui, p: &Palette, now: u64) {
        let before = self.wait;
        let labels = WAITS.iter().map(|wait| length(*wait));
        pills(ui, p, &mut self.wait, labels.chain([tr!("timelock-own-date").to_owned()]));
        if self.wait == WAITS.len() {
            // starts from the date the last choice gave
            if let Some(wait) = WAITS.get(before) {
                self.own_date = date(now + wait);
            }
            ui.add(line(&mut self.own_date).desired_width(150.0));
            note(ui, p, tr!("timelock-own-date-tip"));
        }
    }

    fn random_choice(&mut self, ui: &mut egui::Ui, p: &Palette, now: u64) {
        let when = self.when();
        let head = Head {
            on: &mut self.random,
            tip: tr!("timelock-random-note"),
        };
        card(ui, p, "arrows-shuffle", tr!("timelock-random"), Some(head), |ui, on| {
            note(ui, p, tr!("timelock-random-note"));
            let earliest = when.and_then(|when| dates(when, Some(self.not_before), now).0);
            if let Some(earliest) = earliest.filter(|_| on) {
                slider_row(
                    ui,
                    p,
                    (tr!("timelock-not-before"), tr!("timelock-not-before-tip")),
                    &date(earliest),
                    Some((tr!("timelock-right-away"), tr!("timelock-last-quarter"))),
                    egui::Slider::new(&mut self.not_before, NOT_BEFORE).step_by(NOT_BEFORE_STEP),
                );
            }
        });
    }

    fn keyholder_choice(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let own = self.own_card();
        let head = Head {
            on: &mut self.with_keyholder,
            tip: tr!("timelock-with-keyholder"),
        };
        card(ui, p, "key-filled", tr!("timelock-tab-keyholder"), Some(head), |ui, on| {
            if !on {
                return note(ui, p, tr!("timelock-with-keyholder"));
            }
            note(ui, p, tr!("timelock-with-keyholder-note"));
            ui.add(line(&mut self.card).hint_text("heartcard1-…"));
            match keyholder::Card::read(&self.card) {
                Some(card) if own == Some(card) => {
                    ui.add(Label::new(RichText::new(tr!("timelock-own-card")).size(11.5).color(p.warn)).wrap());
                }
                Some(card) => note(ui, p, tr!("timelock-compare", number = card.check_number())),
                None => {}
            }
        });
    }

    fn new_lock_buttons(&mut self, ui: &mut egui::Ui, p: &Palette, now: u64, action: &mut Option<Action>) {
        let draft = self.draft(now);
        if let Err(problem) = draft {
            ui.add(Label::new(RichText::new(problem).size(11.5).color(p.danger)).wrap());
        }
        ui.horizontal(|ui| {
            if self.busy {
                widgets::busy_button(ui, p, tr!("timelock-locking"));
                return;
            }
            let ready = matches!(draft, Ok(Some(_)));
            if action_button_if(ui, p, "lock-filled", tr!("timelock-lock"), ActionKind::Primary, BUTTON, ready).clicked() {
                self.confirm = Some(false);
            }
            if action_button(ui, p, "clock-filled", tr!("timelock-try"), ActionKind::Flat, BUTTON)
                .on_hover_text(tr!("timelock-try-tip"))
                .clicked()
            {
                *action = Some(Action::Try);
            }
        });
    }

    fn my_locks(&mut self, ui: &mut egui::Ui, p: &Palette, now: u64, action: &mut Option<Action>) {
        if self.locks.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                picture(ui, "lock-filled", p.muted_dim, looks::PICTURE);
                ui.add_space(4.0);
                ui.label(RichText::new(tr!("timelock-none")).size(14.0).strong().color(p.ink));
                note(ui, p, tr!("timelock-none-note"));
            });
        }
        for entry in std::mem::take(&mut self.locks) {
            let chosen = self.selected.as_ref() == Some(&entry.number);
            let clicked = widgets::surface(ui, p, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                let clicked = lock_row(ui, p, &entry, now, chosen);
                if chosen {
                    self.details(ui, p, &entry, now, action);
                }
                clicked
            });
            if clicked {
                self.selected = (!chosen).then(|| entry.number.clone());
                self.answer.clear();
            }
            self.locks.push(entry);
        }
    }

    /// What can be done with the lock chosen in the list.
    fn details(&mut self, ui: &mut egui::Ui, p: &Palette, entry: &Entry, now: u64, action: &mut Option<Action>) {
        let number = || entry.number.clone();
        let Some(lock) = &entry.lock else {
            note(ui, p, tr!("timelock-missing-note"));
            if action_button(ui, p, "trash-filled", tr!("timelock-remove"), ActionKind::FlatDanger, BUTTON).clicked() {
                *action = Some(Action::AskRemove(number()));
            }
            return;
        };
        let opens = match lock.earliest() {
            Some(earliest) => words::between(earliest, lock.opens()),
            None => tr!("timelock-opens-on", date = date(lock.opens()), grid = grid_date(lock.opens())),
        };
        ui.add_space(2.0);
        fact(ui, p, "calendar-filled", opens);
        let safety = tr!("timelock-safety-is", time = words::hours(lock.safety_hours()));
        fact(ui, p, "shield-filled", safety);
        if let Some(file) = &entry.note.file {
            fact(ui, p, "file-info-filled", file.display().to_string());
        }
        let warn = |ui: &mut egui::Ui, text: &str| {
            ui.add(Label::new(RichText::new(text).color(p.warn)).wrap());
        };
        if !lock.intact() {
            warn(ui, tr!("timelock-not-intact"));
        }
        if entry.note.file.is_some() && !entry.own {
            warn(ui, tr!("timelock-own-lost"));
        }
        let (ready, may_open) = (entry.opens_now(now), entry.may_open(now));
        let shown = self.shown.as_ref().is_some_and(|shown| shown.number == entry.number);
        ui.horizontal(|ui| {
            if shown {
                self.text_buttons(ui, p, action);
            }
            let kind = if ready { ActionKind::Primary } else { ActionKind::Flat };
            if !shown && action_button_if(ui, p, "lock-open", tr!("common-open"), kind, BUTTON, may_open && !self.busy).clicked() {
                *action = Some(Action::Open(number()));
            }
            // on its date too: the time network may be gone by then
            if !shown
                && action_button(ui, p, "shield-filled", tr!("timelock-unlocker"), ActionKind::Flat, BUTTON)
                    .on_hover_text(tr!("timelock-unlocker-tip"))
                    .clicked()
            {
                *action = Some(Action::Unlocker(number()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button_sized(ui, p, "trash-filled", tr!("timelock-remove"), true, BUTTON.y) {
                    *action = Some(Action::AskRemove(number()));
                }
                if widgets::icon_button_sized(ui, p, "device-floppy-filled", tr!("timelock-save-copy"), true, BUTTON.y) {
                    *action = Some(Action::SaveCopy(number()));
                }
                if widgets::icon_button_sized(ui, p, "folder-open-filled", tr!("timelock-show-in-folder"), true, BUTTON.y) {
                    *action = Some(Action::ShowInFolder(number()));
                }
            });
        });
        if shown {
            self.opened_text(ui, p);
        } else if (!ready || self.offline) && lock.keyholder().is_some() {
            self.ask_keyholder(ui, p, entry, action);
        }
    }

    fn ask_keyholder(&mut self, ui: &mut egui::Ui, p: &Palette, entry: &Entry, action: &mut Option<Action>) {
        note(ui, p, tr!("timelock-ask-note"));
        ui.horizontal(|ui| {
            if action_button_if(ui, p, "copy-filled", tr!("timelock-ask"), ActionKind::Flat, BUTTON, !self.busy).clicked() {
                *action = Some(Action::Ask(entry.number.clone()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let typed = !self.answer.trim().is_empty() && !self.busy;
                if action_button_if(ui, p, "lock-open", tr!("common-open"), ActionKind::Flat, BUTTON, typed).clicked() {
                    *action = Some(Action::OpenByAnswer(entry.number.clone()));
                }
                ui.add(line(&mut self.answer).hint_text("heartkey2-…"));
            });
        });
    }

    fn text_buttons(&mut self, ui: &mut egui::Ui, p: &Palette, action: &mut Option<Action>) {
        let Some(shown) = &self.shown else { return };
        if action_button(ui, p, "copy-filled", tr!("common-copy"), ActionKind::Primary, BUTTON).clicked() {
            copy_opened(ui.ctx(), &shown.text);
            self.result = Some((true, tr!("timelock-copied").to_owned()));
        }
        if action_button(ui, p, "device-floppy-filled", tr!("timelock-save-text"), ActionKind::Flat, BUTTON).clicked() {
            *action = Some(Action::SaveText);
        }
    }

    fn opened_text(&self, ui: &mut egui::Ui, p: &Palette) {
        let Some(shown) = &self.shown else { return };
        if shown.changed {
            ui.add(Label::new(RichText::new(tr!("timelock-changed")).color(p.warn)).wrap());
        }
        let mut text: &str = &shown.text;
        let edit = egui::TextEdit::multiline(&mut text).desired_rows(8).desired_width(f32::INFINITY);
        let before = ui.output(|output| output.commands.len());
        widgets::text_edit(ui, edit);
        // what is selected and copied with the keyboard, like the button's
        let copied = ui.output_mut(|output| output.commands.split_off(before));
        for command in copied {
            match command {
                egui::OutputCommand::CopyText(text) => copy_opened(ui.ctx(), &text),
                other => ui.output_mut(|output| output.commands.push(other)),
            }
        }
    }

    fn keyholder(&mut self, ui: &mut egui::Ui, p: &Palette, action: &mut Option<Action>) {
        note(ui, p, tr!("timelock-keyholder-intro"));
        let card_there = self.own_card();
        widgets::surface(ui, p, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            let Some(card) = card_there else {
                return self.no_card(ui, p, action);
            };
            let number = card.check_number();
            let words = (tr!("timelock-my-card"), number.as_str(), tr!("timelock-check-number-note"));
            heading(ui, p, ("key-filled", p.violet_light), words, |_| {});
            let whole = card.line();
            // shown, not written in
            let mut shown = whole.as_str();
            ui.add(egui::TextEdit::singleline(&mut shown).margin(FIELD).desired_width(f32::INFINITY));
            if !self.backed_up {
                widgets::notice(ui, p, NoticeKind::Warning, |ui| {
                    ui.add(Label::new(tr!("timelock-no-backup")).wrap());
                });
            }
            ui.horizontal_wrapped(|ui| {
                if action_button(ui, p, "copy-filled", tr!("timelock-copy-card"), ActionKind::Primary, BUTTON).clicked() {
                    ui.ctx().copy_text(whole.clone());
                    self.result = Some((true, tr!("timelock-card-copied").to_owned()));
                }
                let save = action_button(ui, p, "device-floppy-filled", tr!("timelock-save-backup"), ActionKind::Flat, BUTTON);
                if save.on_hover_text(tr!("timelock-save-backup-tip")).clicked() {
                    *action = Some(Action::SaveBackup);
                }
                if action_button(ui, p, "folder-open-filled", tr!("timelock-restore"), ActionKind::Flat, BUTTON).clicked() {
                    self.replacing = true;
                }
            });
        });
        if card_there.is_some() {
            card(ui, p, "message-filled", tr!("timelock-answer"), None, |ui, _| {
                self.answer_request(ui, p);
            });
        }
    }

    fn no_card(&self, ui: &mut egui::Ui, p: &Palette, action: &mut Option<Action>) {
        if matches!(self.holder, Holder::Unknown) {
            ui.add(Label::new(RichText::new(tr!("timelock-error-store-read")).color(p.danger)).wrap());
            return;
        }
        let words = (
            tr!("timelock-my-card"),
            tr!("timelock-summary-no-keyholder"),
            tr!("timelock-no-card"),
        );
        heading(ui, p, ("key-filled", p.muted_dim), words, |_| {});
        ui.horizontal(|ui| {
            let free = matches!(self.holder, Holder::None);
            if action_button_if(ui, p, "key-filled", tr!("timelock-make-card"), ActionKind::Primary, BUTTON, free).clicked() {
                *action = Some(Action::MakeCard);
            }
            if action_button_if(ui, p, "folder-open-filled", tr!("timelock-restore"), ActionKind::Flat, BUTTON, free).clicked() {
                *action = Some(Action::Restore);
            }
        });
    }

    fn answer_request(&mut self, ui: &mut egui::Ui, p: &Palette) {
        note(ui, p, tr!("timelock-answer-note"));
        let field = egui::TextEdit::multiline(&mut self.request)
            .hint_text("heartask2-…")
            .desired_rows(2);
        if widgets::text_edit(ui, field.desired_width(f32::INFINITY)).changed() {
            self.released = false;
        }
        let Holder::Has(secret) = &self.holder else { return };
        if self.request.trim().is_empty() {
            return;
        }
        let refused = |ui: &mut egui::Ui, text: &str| {
            ui.add(Label::new(RichText::new(text).color(p.danger)).wrap());
        };
        let Some(request) = keyholder::Request::read(&self.request) else {
            return refused(ui, tr!("timelock-error-request"));
        };
        if !secret.is_for(&request) {
            return refused(ui, tr!("timelock-error-other-card"));
        }
        // the date is the lock's real one only when the answer can be made
        if !secret.can_answer(&request) {
            return refused(ui, tr!("timelock-error-request"));
        }
        ui.label(tr!("timelock-request-opens", date = date(request.opens)));
        ui.horizontal(|ui| {
            if action_button_if(
                ui,
                p,
                "lock-open",
                tr!("timelock-release"),
                ActionKind::Primary,
                BUTTON,
                !self.released,
            )
            .clicked()
                && let Some(answer) = secret.answer(&request)
            {
                ui.ctx().copy_text(answer);
                self.released = true;
            }
            if action_button(ui, p, "x", tr!("common-close"), ActionKind::Flat, BUTTON).clicked() {
                self.request.clear();
            }
        });
        if self.released {
            ui.add(Label::new(RichText::new(tr!("timelock-released")).color(p.success)).wrap());
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context, p: &Palette, now: u64, action: &mut Option<Action>) {
        if let Some(mut understood) = self.confirm {
            match self.draft(now) {
                Ok(Some(draft)) => match summary(ctx, p, &draft, now, self, &mut understood) {
                    Some(true) => *action = Some(Action::Lock),
                    Some(false) => self.confirm = None,
                    None => self.confirm = Some(understood),
                },
                _ => self.confirm = None,
            }
        }
        if let Some((number, own)) = self.removing.clone() {
            let title = self.locks.iter().find(|entry| entry.number == number).map(Entry::title);
            let name = title.unwrap_or_default();
            let question = if own {
                tr!("timelock-remove-question", name = name)
            } else {
                tr!("timelock-remove-last", name = name)
            };
            match ask(ctx, p, "time_lock_remove", &question, "trash-filled", tr!("timelock-remove")) {
                Some(true) => *action = Some(Action::Remove(number)),
                None => return,
                Some(false) => {}
            }
            self.removing = None;
        }
        if self.replacing {
            let question = tr!("timelock-restore-question");
            match ask(ctx, p, "time_lock_restore", question, "folder-open-filled", tr!("timelock-restore")) {
                Some(true) => *action = Some(Action::Restore),
                None => return,
                Some(false) => {}
            }
            self.replacing = false;
        }
    }
}

fn note(ui: &mut egui::Ui, p: &Palette, text: impl Into<String>) {
    ui.add(Label::new(RichText::new(text).size(11.5).color(p.muted)).wrap());
}

/// The room around the text of a field as high as the buttons beside it.
const FIELD: egui::Margin = egui::Margin::symmetric(6, 4);

fn line(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).margin(FIELD).desired_width(f32::INFINITY)
}

/// Copy an opened text, out of the system's clipboard history where it can be.
fn copy_opened(ctx: &egui::Context, text: &str) {
    if !aurora_timelock::clipboard::copy(text) {
        ctx.copy_text(text.to_owned());
    }
}

/// When a lock opens, in large, with its bar of time for a random date.
fn opening_heading(ui: &mut egui::Ui, p: &Palette, now: u64, (earliest, opens): (Option<u64>, u64), more: impl FnOnce(&mut egui::Ui)) {
    let title = date(opens);
    match earliest {
        Some(earliest) => {
            let under = tr!("timelock-not-before-date", date = date(earliest));
            let words = (tr!("timelock-latest"), title.as_str(), under.as_str());
            heading(ui, p, ("arrows-shuffle", p.violet_light), words, more);
            ui.add_space(8.0);
            time_bar(ui, p, 0.0, Some(part(now, earliest, opens)));
        }
        None => {
            let under = tr!("timelock-in-second-life", date = grid_date(opens));
            let words = (tr!("timelock-opens"), title.as_str(), under.as_str());
            heading(ui, p, ("lock-filled", p.violet_light), words, more);
        }
    }
}

/// Where `at` is between two times, from 0 to 1.
fn part(from: u64, at: u64, to: u64) -> f32 {
    at.saturating_sub(from) as f32 / to.saturating_sub(from).max(1) as f32
}

/// The state of a lock: its icon and that colour, one word.
fn state(p: &Palette, entry: &Entry, now: u64) -> (&'static str, egui::Color32, &'static str) {
    let random = entry.lock.as_ref().is_some_and(|lock| lock.earliest().is_some());
    if entry.lock.is_none() {
        ("alert-triangle-filled", p.danger, tr!("timelock-state-missing"))
    } else if entry.note.opened {
        ("lock-open", p.muted, tr!("timelock-state-opened"))
    } else if entry.ready(now) {
        ("lock-open", p.success, tr!("timelock-state-ready"))
    } else if entry.may_open(now) {
        ("arrows-shuffle", p.amber, tr!("timelock-state-any-time"))
    } else {
        let icon = if random { "arrows-shuffle" } else { "lock-filled" };
        (icon, p.violet_light, tr!("timelock-state-waiting"))
    }
}

/// The time left, the longest it can be for a random date; or the date.
fn left(entry: &Entry, now: u64) -> Option<String> {
    let lock = entry.lock.as_ref()?;
    let left = span(lock.opens().saturating_sub(now));
    match (entry.opens_now(now) || entry.note.opened, lock.earliest()) {
        (true, None) => Some(date(lock.opens())),
        // its last date says nothing any more
        (true, Some(_)) => None,
        (false, None) => Some(tr!("timelock-in", time = left)),
        (false, Some(_)) => Some(tr!("timelock-at-most", time = left)),
    }
}

/// A lock's card while it is folded; whether it was clicked.
fn lock_row(ui: &mut egui::Ui, p: &Palette, entry: &Entry, now: u64, chosen: bool) -> bool {
    let (icon, color, word) = state(p, entry, now);
    // waiting is the usual state: its word stays quiet
    let quiet = !(entry.lock.is_none() || entry.may_open(now));
    let row = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            picture(ui, icon, color, looks::SMALL_PICTURE);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::glyph(ui, if chosen { "chevron-up" } else { "chevron-down" }, p.muted, 14.0);
                looks::state_chip(ui, word, if quiet { p.muted } else { color });
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let font = widgets::control_font(ui, 14.0);
                    ui.add(Label::new(RichText::new(entry.title()).font(font).strong().color(p.ink)).truncate());
                    if let Some(left) = left(entry, now) {
                        ui.add(Label::new(RichText::new(left).size(12.0).color(p.muted)).truncate());
                    }
                });
            });
        });
        let waiting = entry.lock.as_ref().filter(|_| !entry.note.opened && !entry.opens_now(now));
        if let Some(lock) = waiting {
            let at = |time| part(lock.created(), time, lock.opens());
            time_bar(ui, p, at(now), lock.earliest().map(at));
        }
    });
    let id = ui.scope_id().with(("time_lock_row", &entry.number));
    let row = ui.interact(row.response.rect, id, egui::Sense::click());
    row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, entry.title()));
    row.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The last look before locking: `Some(true)` to lock, `Some(false)` to stop.
fn summary(ctx: &egui::Context, p: &Palette, draft: &Draft, now: u64, st: &TimeLockUi, understood: &mut bool) -> Option<bool> {
    let mut answer = None;
    let modal = widgets::Modal::new(egui::Id::unique("time_lock_summary")).show(ctx, |ui| {
        ui.set_width(460.0);
        ui.label(RichText::new(tr!("timelock-summary")).size(15.0).strong().color(p.ink));
        ui.add_space(8.0);
        let safety = words::hours(draft.safety_hours);
        let holder = match draft.keyholder {
            None => tr!("timelock-summary-no-keyholder").to_owned(),
            Some(card) if st.own_card() == Some(card) => tr!("timelock-own-card").to_owned(),
            Some(card) => card.check_number(),
        };
        opening_heading(ui, p, now, draft.dates(now), |_| {});
        ui.add_space(10.0);
        named_fact(ui, p, "shield-filled", tr!("timelock-safety"), &safety);
        named_fact(ui, p, "key-filled", tr!("timelock-tab-keyholder"), &holder);
        ui.add_space(8.0);
        widgets::notice(ui, p, NoticeKind::Warning, |ui| {
            let here = st.hours_here(draft.safety_hours);
            let warnings = [
                tr!("timelock-warning-nobody").to_owned(),
                tr!("timelock-warning-never").to_owned(),
                tr!("timelock-warning-file").to_owned(),
                tr!("timelock-safety-note", time = safety),
            ];
            for warning in warnings
                .into_iter()
                .chain(here.map(|time| tr!("timelock-safety-here", time = time)))
            {
                ui.add(Label::new(RichText::new(warning).size(12.0)).wrap());
            }
        });
        ui.add_space(8.0);
        widgets::checkbox(ui, p, understood, tr!("timelock-understood"));
        ui.add_space(10.0);
        let buttons = [
            DialogButton {
                icon: "x",
                label: tr!("common-cancel"),
                kind: ActionKind::Flat,
                enabled: true,
            },
            DialogButton {
                icon: "lock-filled",
                label: tr!("timelock-lock"),
                kind: ActionKind::Primary,
                enabled: *understood,
            },
        ];
        answer = widgets::dialog_buttons(ui, p, &buttons, BUTTON.y).map(|index| index == 1);
    });
    if answer.is_none() && modal.should_close() {
        return Some(false);
    }
    answer
}

/// A question about something that cannot be undone.
fn ask(ctx: &egui::Context, p: &Palette, id: &str, question: &str, icon: &str, label: &str) -> Option<bool> {
    let mut answer = None;
    let modal = widgets::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.set_width(400.0);
        widgets::dialog_text(ui, question);
        ui.add_space(10.0);
        let buttons = [
            DialogButton {
                icon: "x",
                label: tr!("common-cancel"),
                kind: ActionKind::Flat,
                enabled: true,
            },
            DialogButton {
                icon,
                label,
                kind: ActionKind::Danger,
                enabled: true,
            },
        ];
        answer = widgets::dialog_buttons(ui, p, &buttons, BUTTON.y).map(|index| index == 1);
    });
    if answer.is_none() && modal.should_close() {
        return Some(false);
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000;

    fn ui(text: &str) -> TimeLockUi {
        TimeLockUi {
            text: Zeroizing::new(text.to_owned()),
            ..Default::default()
        }
    }

    #[test]
    fn the_fields_become_a_lock_only_when_they_are_right() {
        assert!(ui("").draft(NOW).unwrap().is_none());
        let draft = ui("text").draft(NOW).unwrap().unwrap();
        assert_eq!((draft.when, draft.safety_hours), (When::After(86_400), 24));
        assert!(draft.keyholder.is_none());
        assert!(ui(&"x".repeat(MAX_TEXT + 1)).draft(NOW).is_err());
        let own = |date: String| TimeLockUi {
            wait: WAITS.len(),
            own_date: date,
            ..ui("text")
        };
        assert_eq!(own(date(NOW + 600)).draft(NOW).unwrap().unwrap().when, When::At(NOW + 600));
        for wrong in [String::new(), "tomorrow".to_owned(), date(NOW - 600), date(NOW + 366 * 86_400)] {
            assert!(own(wrong).draft(NOW).is_err());
        }
    }

    #[test]
    fn a_random_date_begins_after_a_part_of_the_time() {
        let with = |wait, not_before| TimeLockUi {
            wait,
            random: true,
            not_before,
            ..ui("text")
        };
        let dates = |st: &TimeLockUi| st.draft(NOW).unwrap().unwrap().dates(NOW);
        assert_eq!(dates(&with(2, 50)), (Some(NOW + 43_200), NOW + 86_400));
        assert_eq!(dates(&with(2, 0)).0, Some(NOW));
        // every choice of the window makes a lock
        for wait in 0..WAITS.len() {
            assert!(with(wait, *NOT_BEFORE.end()).draft(NOW).is_ok());
        }
        let own = TimeLockUi {
            own_date: date(NOW + 180),
            ..with(WAITS.len(), 50)
        };
        assert!(own.draft(NOW).is_err(), "too little time for a random date");
    }

    #[test]
    fn a_keyholder_needs_a_whole_card() {
        let card = keyholder::Secret::make().unwrap().card().unwrap();
        let with = |card: &str| TimeLockUi {
            with_keyholder: true,
            card: card.to_owned(),
            ..ui("text")
        };
        assert_eq!(with(&card.line()).draft(NOW).unwrap().unwrap().keyholder, Some(card));
        assert!(with(" ").draft(NOW).unwrap().is_none(), "nothing pasted yet");
        assert!(with(&card.line()[..20]).draft(NOW).is_err());
    }

    #[test]
    fn a_locked_text_leaves_nothing_in_the_window() {
        let ctx = egui::Context::default();
        let mut st = ui("very secret");
        st.name = "name".to_owned();
        st.forget_draft(&ctx);
        assert!(st.text.is_empty() && st.name.is_empty());
        st.shown = Some(Shown {
            number: String::new(),
            text: Zeroizing::new("text".to_owned()),
            changed: false,
        });
        st.closed();
        assert!(st.shown.is_none());
    }

    #[test]
    fn second_life_time_follows_its_daylight_saving() {
        assert_eq!(grid_date(1_798_300_800), "2026-12-26 08:00");
        assert_eq!(grid_date(1_782_921_600), "2026-07-01 09:00");
    }

    #[test]
    fn the_window_keeps_its_size_on_every_tab() {
        for (tab, random) in [(0, false), (0, true), (1, false), (2, false)] {
            crate::ui::widgets::steady_tests::assert_window_steady(
                WINDOW,
                &[Vec2::new(560.0, 700.0), Vec2::new(420.0, 320.0)],
                tr!("timelock-tab-new"),
                || TimeLockUi { tab, random, ..ui("text") },
                |st, ctx, p| {
                    let mut open = true;
                    assert_eq!(st.show(ctx, p, &mut open, NOW), None);
                },
            );
        }
    }
}
