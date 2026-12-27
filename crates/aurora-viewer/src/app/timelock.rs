//! The app's side of Time lock (`timelock.rs`, `ui/timelock.rs`): the network,
//! the encryption and the files, each on a thread of its own; the notification
//! of a lock that is ready; its demo (`AURORA_DEMO_TIMELOCK`).

use super::App;
use crate::timelock::{self, Entry, Note};
use crate::ui::timelock::{Action, Draft, Holder, Shown, TimeLockUi, WINDOW, When};
use crate::world::notifications::{Data, Kind};
use aurora_i18n::tr;
use aurora_timelock::{EXTENSION, Lock, Opened, Rules, keyholder::Secret, net, store::Asker, words};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

/// The computer's clock may be this wrong before the window says so.
const CLOCK_SLACK: u64 = 120;
/// How often the network is asked again whether a lock is ready, when the
/// computer's clock says so and the network did not.
const ASK_AGAIN: Duration = Duration::from_secs(600);
/// The least time between two looks for the key of the same lock.
const LOOK_AGAIN: Duration = Duration::from_secs(10);
/// The largest backup of a keyholder's secret read.
const MAX_BACKUP: u64 = 4 * 1024;

/// What a thread brings back: a change to make on the app's own.
type News = Box<dyn FnOnce(&mut TimeLock, &egui::Context) + Send>;

#[derive(Default)]
pub(super) struct TimeLock {
    ui: TimeLockUi,
    listed: bool,
    was_open: bool,
    jobs: Vec<Receiver<News>>,
    /// The network's time, and when it gave it.
    clock: Option<(Instant, u64)>,
    asked: Option<Instant>,
    /// Looking for the key of a lock.
    looking: bool,
    /// When each lock's key may be looked for again: one that cannot be had
    /// does not hold up the others.
    looks: HashMap<String, Instant>,
    /// What reads the keyholders' answers, once one was asked.
    asker: Option<Asker>,
}

fn system_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// A name of file out of a lock's name.
fn file_name(name: &str, date: u64) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() {
        words::date(date).replace(':', "-")
    } else {
        name.to_owned()
    }
}

fn dialog(title: &str) -> rfd::FileDialog {
    rfd::FileDialog::new().set_title(title)
}

/// Where the user saves a lock.
fn save_place(name: String) -> Option<PathBuf> {
    let dialog = dialog(tr!("timelock-save-dialog")).add_filter("Heartlock", &[EXTENSION]);
    dialog.set_file_name(format!("{name}.{EXTENSION}")).save_file()
}

/// Lock a draft, with the network's time. `place`: also there, the user's own
/// file.
fn make(draft: &Draft, place: Option<PathBuf>) -> Result<Entry, &'static str> {
    let now = net::wait(net::Network::default().now()).map_err(words::no_answer)?;
    let (earliest, opens) = draft.dates(now);
    let rules = Rules {
        name: draft.name.clone(),
        now,
        opens,
        earliest,
        safety_hours: draft.safety_hours,
        keyholder: draft.keyholder,
    };
    let lock = Lock::make(&draft.text, &rules).map_err(words::refusal)?;
    let saved = || {
        if let Some(place) = &place {
            timelock::write(place, &lock)?;
        }
        timelock::keep(&timelock::folder(), &lock, place.clone())
    };
    saved().map_err(|error| {
        log::warn!("time lock: a file was not saved ({error})");
        tr!("timelock-error-not-saved")
    })
}

fn restore() -> Result<Option<Secret>, &'static str> {
    let Some(path) = dialog(tr!("timelock-restore")).pick_file() else {
        return Ok(None);
    };
    let mut line = Zeroizing::new(String::new());
    std::fs::File::open(path)
        .and_then(|file| std::io::Read::read_to_string(&mut std::io::Read::take(file, MAX_BACKUP), &mut line))
        .map_err(|_| tr!("timelock-error-unreadable"))?;
    let secret = Secret::read(&line).ok_or_else(|| tr!("timelock-error-backup"))?;
    if timelock::store_secret(&secret) {
        // the file it came from is its backup; at worst, the window asks again
        let _ = timelock::note_backup(&timelock::folder(), &secret);
        Ok(Some(secret))
    } else {
        Err(tr!("timelock-error-store"))
    }
}

/// The Unlocker, next to the viewer: its name in the package, or Cargo's.
fn unlocker() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_owned();
    ["heartcore-unlock", "aurora-unlock"]
        .map(|name| folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
        .into_iter()
        .find(|path| path.is_file())
}

impl TimeLock {
    /// The time: the network's once it answered, the computer's until then.
    /// It only decides what is shown: a lock needs its key.
    fn now(&self) -> u64 {
        self.clock.map_or_else(system_now, |(at, time)| time + at.elapsed().as_secs())
    }

    fn job(&mut self, work: impl FnOnce() -> News + Send + 'static) {
        let (send, receive) = channel();
        let started = std::thread::Builder::new().name("aurora-timelock".into()).spawn(move || {
            let _ = send.send(work());
        });
        match started {
            Ok(_) => self.jobs.push(receive),
            Err(error) => {
                log::warn!("time lock: no thread ({error})");
                self.ui.busy = false;
                self.fail(tr!("timelock-error-system"));
            }
        }
    }

    /// A job the user asked for: the others wait until it is done.
    fn asked(&mut self, work: impl FnOnce() -> News + Send + 'static) {
        self.ui.busy = true;
        self.ui.result = None;
        self.job(move || {
            let news = work();
            Box::new(|st: &mut Self, ctx: &egui::Context| {
                st.ui.busy = false;
                news(st, ctx);
            })
        });
    }

    /// Do something with the secret of this computer's requests, which the
    /// password store gives the first time.
    fn with_asker(&mut self, work: impl FnOnce(&mut Self, &egui::Context, &Asker) + Send + 'static) {
        let known = self.asker.clone();
        self.asked(move || {
            let asker = known.or_else(Asker::of_this_computer);
            Box::new(move |st, ctx| match asker {
                Some(asker) => {
                    work(st, ctx, &asker);
                    st.asker = Some(asker);
                }
                None => st.fail(tr!("timelock-error-system")),
            })
        });
    }

    fn fail(&mut self, problem: &'static str) {
        self.ui.result = Some((false, problem.to_owned()));
    }

    fn tell(&mut self, text: impl Into<String>) {
        self.ui.result = Some((true, text.into()));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let mut news = Vec::new();
        let mut lost = false;
        self.jobs.retain(|job| match job.try_recv() {
            Ok(done) => {
                news.push(done);
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                lost = true;
                false
            }
        });
        if lost {
            self.ui.busy = false;
            self.looking = false;
            self.fail(tr!("timelock-error-system"));
        }
        for apply in news {
            apply(self, ctx);
        }
    }

    fn ask_clock(&mut self) {
        self.asked = Some(Instant::now());
        self.job(|| {
            let answer = net::wait(net::Network::default().now());
            let (at, system) = (Instant::now(), system_now());
            Box::new(move |st, _| match answer {
                Ok(time) => {
                    st.clock = Some((at, time));
                    st.ui.offline = false;
                    st.ui.clock_off = Some(time.abs_diff(system)).filter(|off| *off > CLOCK_SLACK);
                }
                Err(_) => st.ui.offline = true,
            })
        });
    }

    /// The name of a lock that has just become ready, once for each.
    fn just_ready(&mut self) -> Option<String> {
        let (now, system) = (self.now(), system_now());
        let entry = self
            .ui
            .locks
            .iter_mut()
            .find(|entry| !entry.note.told && entry.ready(now.max(system)))?;
        if self.clock.is_some() && entry.ready(now) {
            entry.note.told = true;
            let (number, title) = (entry.number.clone(), entry.title());
            self.remember(number, |note| note.told = true);
            return Some(title);
        }
        self.ask_clock_again();
        None
    }

    fn ask_clock_again(&mut self) {
        if self.asked.is_none_or(|at| at.elapsed() >= ASK_AGAIN) {
            self.ask_clock();
        }
    }

    /// Fetch the key of a lock whose date came, and keep it. For a random date,
    /// try the moments that have passed since the last look: only a key that
    /// fits says that it opens.
    fn look(&mut self) {
        if self.looking {
            return;
        }
        let now = self.now();
        let free = |entry: &&Entry| self.looks.get(&entry.number).is_none_or(|look| Instant::now() >= *look);
        let Some(entry) = self.ui.locks.iter().filter(|entry| entry.wants_key(now)).find(free) else {
            return;
        };
        if self.clock.is_none() {
            return self.ask_clock_again();
        }
        let (number, lock, after) = (entry.number.clone(), entry.lock.clone(), entry.note.tried);
        let Some(lock) = lock else { return };
        self.looking = true;
        self.job(move || {
            let asked = net::key_of(&lock, after);
            Box::new(move |st, _| {
                st.looking = false;
                let wait = match asked {
                    Err(net::Error::Offline) => ASK_AGAIN,
                    _ => LOOK_AGAIN,
                };
                st.looks.insert(number.clone(), Instant::now() + wait);
                if let Ok(asked) = asked {
                    st.tried(&number, asked.last, asked.key);
                }
            })
        });
    }

    fn tried(&mut self, number: &str, last: u64, found: Option<net::Found>) {
        let set = move |note: &mut Note| {
            note.tried = note.tried.max(last);
            if let Some(found) = found {
                note.keep_key(found);
            }
        };
        if let Some(entry) = self.ui.locks.iter_mut().find(|entry| entry.number == number) {
            set(&mut entry.note);
            self.remember(number.to_owned(), set);
        }
    }

    fn remember(&mut self, number: String, set: impl FnOnce(&mut Note) + Send + 'static) {
        self.job(move || {
            if let Err(error) = timelock::note(&timelock::folder(), &number, set) {
                log::warn!("time lock: the list was not saved ({error})");
            }
            Box::new(|_, _| {})
        });
    }

    fn entry(&self, number: &str) -> Option<&Entry> {
        self.ui.locks.iter().find(|entry| entry.number == number)
    }

    fn lock(&self, number: &str) -> Option<Lock> {
        self.entry(number)?.lock.clone()
    }

    /// Where a file of a lock is: the user's own, else the copy.
    fn file(&self, number: &str) -> Option<PathBuf> {
        let entry = self.entry(number).filter(|entry| entry.lock.is_some())?;
        let own = entry.note.file.clone().filter(|file| entry.own && file.is_file());
        Some(own.unwrap_or_else(|| timelock::copy_of(&timelock::folder(), number)))
    }

    /// Whether the user's own files are still there and whole.
    fn look_at_own_files(&mut self) {
        let locks = self.ui.locks.clone();
        self.job(move || {
            let own: Vec<_> = locks.iter().map(|entry| (entry.number.clone(), entry.own_is_whole())).collect();
            Box::new(move |st, _| {
                for (number, own) in own {
                    if let Some(entry) = st.ui.locks.iter_mut().find(|entry| entry.number == number) {
                        entry.own = own;
                    }
                }
            })
        });
    }

    /// Put a lock in the list, the next to open first, and show it.
    fn show_entry(&mut self, entry: Entry) {
        let opens = |entry: &Entry| entry.lock.as_ref().map_or(u64::MAX, Lock::opens);
        self.ui.selected = Some(entry.number.clone());
        self.ui.locks.retain(|known| known.number != entry.number);
        self.ui.locks.push(entry);
        self.ui.locks.sort_by_key(opens);
        self.ui.tab = 1;
    }

    fn opened(&mut self, number: String, result: Result<Opened, &'static str>) {
        match result {
            Ok(opened) => {
                if let Some(entry) = self.ui.locks.iter_mut().find(|entry| entry.number == number) {
                    entry.note.opened = true;
                }
                self.remember(number.clone(), |note| note.opened = true);
                self.ui.answer.clear();
                self.ui.shown = Some(Shown {
                    number,
                    text: opened.text,
                    changed: opened.changed,
                });
            }
            Err(problem) => self.fail(problem),
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Lock => {
                let now = self.now();
                let Some(draft) = self.ui.take_draft(now) else { return };
                self.asked(move || {
                    let Some(place) = save_place(file_name(&draft.name, now)) else {
                        return Box::new(|_, _| {});
                    };
                    let made = make(&draft, Some(place));
                    if made.is_ok() {
                        aurora_timelock::clipboard::forget(&draft.text);
                    }
                    Box::new(move |st, ctx| match made {
                        Ok(entry) => {
                            let copied = st.ui.from_clipboard;
                            st.ui.forget_draft(ctx);
                            st.show_entry(entry);
                            st.tell(if copied {
                                tr!("timelock-locked-copied")
                            } else {
                                tr!("timelock-locked")
                            });
                        }
                        Err(problem) => st.fail(problem),
                    })
                });
            }
            Action::Try => {
                let draft = Draft {
                    text: Zeroizing::new(tr!("timelock-try-text").to_owned()),
                    name: tr!("timelock-try-name").to_owned(),
                    when: When::After(aurora_timelock::SHORTEST),
                    random: None,
                    safety_hours: aurora_timelock::puzzle::HOURS[0],
                    keyholder: None,
                };
                self.asked(move || {
                    let made = make(&draft, None);
                    Box::new(move |st, _| match made {
                        Ok(entry) => {
                            st.show_entry(entry);
                            st.tell(tr!("timelock-try-made"));
                        }
                        Err(problem) => st.fail(problem),
                    })
                });
            }
            Action::AddFile => self.asked(|| {
                let dialog = dialog(tr!("timelock-add-file")).add_filter("Heartlock", &[EXTENSION]);
                let Some(path) = dialog.pick_file() else {
                    return Box::new(|_, _| {});
                };
                let added = timelock::read(&path).and_then(|lock| {
                    let kept = timelock::keep(&timelock::folder(), &lock, Some(path));
                    let entry = kept.map_err(|_| tr!("timelock-error-not-saved"))?;
                    let same = entry.lock.as_ref().is_some_and(|kept| kept.write() == lock.write());
                    Ok((entry, same))
                });
                Box::new(move |st, _| match added {
                    Ok((entry, same)) => {
                        st.show_entry(entry);
                        if !same {
                            st.fail(tr!("timelock-kept-better"));
                        }
                    }
                    Err(problem) => st.fail(problem),
                })
            }),
            Action::Open(number) => {
                let Some(entry) = self.entry(&number) else { return };
                let (kept, after) = (entry.key(), entry.after(self.now()));
                if let Some(lock) = self.lock(&number) {
                    if let Some(key) = kept {
                        return self.opened(number, lock.open_by_date(&key).map_err(words::refusal));
                    }
                    self.asked(move || {
                        let found = words::key(net::key_of(&lock, after));
                        let result = found.and_then(|(_, key)| lock.open_by_date(&key).map_err(words::refusal));
                        Box::new(move |st, _| {
                            if let Ok(found) = found {
                                st.tried(&number, found.0, Some(found));
                            }
                            st.opened(number, result);
                        })
                    });
                }
            }
            Action::Ask(number) => {
                let Some(lock) = self.lock(&number) else { return };
                self.with_asker(move |st, ctx, asker| {
                    if let Some(request) = asker.secret.card().and_then(|card| lock.request(&card)) {
                        ctx.copy_text(request);
                        st.tell(if asker.kept {
                            tr!("timelock-ask-copied")
                        } else {
                            tr!("timelock-ask-not-kept")
                        });
                    }
                });
            }
            Action::OpenByAnswer(number) => {
                let Some(lock) = self.lock(&number) else { return };
                let answer = self.ui.answer.clone();
                self.with_asker(move |st, _, asker| {
                    st.opened(number, lock.open_by_keyholder(&answer, &asker.secret).map_err(words::refusal));
                });
            }
            Action::ShowInFolder(number) => {
                if let Some(path) = self.file(&number)
                    && let Err(error) = crate::open_path::open(path.parent().unwrap_or(&path))
                {
                    log::warn!("time lock: folder not opened ({error})");
                }
            }
            Action::SaveCopy(number) => {
                let Some(entry) = self.entry(&number).cloned() else { return };
                let Some(lock) = entry.lock.clone() else { return };
                let name = file_name(lock.name(), lock.opens());
                self.asked(move || {
                    let Some(place) = save_place(name) else {
                        return Box::new(|_, _| {});
                    };
                    let saved = timelock::write(&place, &lock).and_then(|()| {
                        // the user's own file is gone or damaged: this is the one now
                        timelock::keep(&timelock::folder(), &lock, (!entry.own_is_whole()).then_some(place))
                    });
                    Box::new(move |st, _| match saved {
                        Ok(entry) => {
                            st.show_entry(entry);
                            st.tell(tr!("timelock-copy-saved"));
                        }
                        Err(_) => st.fail(tr!("timelock-error-not-saved")),
                    })
                });
            }
            Action::Unlocker(number) => {
                let Some(path) = self.file(&number) else { return };
                let started = unlocker().is_some_and(|program| {
                    let mut command = std::process::Command::new(program);
                    command.arg(format!("--language={}", aurora_i18n::language())).arg(path);
                    crate::open_path::spawn(&mut command).is_ok()
                });
                if !started {
                    self.fail(tr!("timelock-error-unlocker"));
                }
            }
            Action::AskRemove(number) => {
                let Some(entry) = self.entry(&number).cloned() else { return };
                self.asked(move || {
                    let own = entry.own_is_whole();
                    Box::new(move |st, _| st.ui.removing = Some((number, own)))
                });
            }
            Action::Remove(number) => self.asked(move || {
                let gone = timelock::forget(&timelock::folder(), &number);
                Box::new(move |st, _| match gone {
                    Ok(()) => {
                        st.ui.locks.retain(|entry| entry.number != number);
                        if st.ui.shown.as_ref().is_some_and(|shown| shown.number == number) {
                            st.ui.shown = None;
                        }
                    }
                    Err(error) => {
                        log::warn!("time lock: a lock was not removed ({error})");
                        st.fail(tr!("timelock-error-not-removed"));
                    }
                })
            }),
            Action::SaveText => {
                let Some(text) = self.ui.shown.as_ref().map(|shown| shown.text.clone()) else {
                    return;
                };
                self.asked(move || {
                    let Some(place) = dialog(tr!("timelock-save-text")).set_file_name("text.txt").save_file() else {
                        return Box::new(|_, _| {});
                    };
                    let saved = crate::atomic_file::write(&place, text.as_bytes());
                    Box::new(move |st, _| match saved {
                        Ok(()) => st.tell(tr!("timelock-text-saved")),
                        Err(_) => st.fail(tr!("timelock-error-not-saved")),
                    })
                });
            }
            Action::MakeCard => {
                self.ui.holder = Holder::Busy;
                self.asked(|| {
                    let made = Secret::make().filter(timelock::store_secret);
                    Box::new(move |st, _| match made {
                        Some(secret) => {
                            st.ui.holder = Holder::Has(secret);
                            st.ui.backed_up = false;
                        }
                        None => {
                            st.ui.holder = Holder::None;
                            st.fail(tr!("timelock-error-store"));
                        }
                    })
                });
            }
            Action::SaveBackup => {
                let Holder::Has(secret) = &self.ui.holder else { return };
                let secret = secret.clone();
                self.asked(move || {
                    let dialog = dialog(tr!("timelock-save-backup")).set_file_name("heartcore-keyholder-backup.txt");
                    let Some(place) = dialog.save_file() else {
                        return Box::new(|_, _| {});
                    };
                    let saved = timelock::save_backup(&timelock::folder(), &secret, &place);
                    Box::new(move |st, _| match saved {
                        Ok(()) => {
                            st.ui.backed_up = true;
                            st.tell(tr!("timelock-backup-saved"));
                        }
                        Err(_) => st.fail(tr!("timelock-error-not-saved")),
                    })
                });
            }
            Action::Restore => self.asked(|| {
                let restored = restore();
                Box::new(move |st, _| match restored {
                    Ok(Some(secret)) => {
                        st.ui.holder = Holder::Has(secret);
                        st.ui.backed_up = true;
                        st.tell(tr!("timelock-restored"));
                    }
                    Ok(None) => {}
                    Err(problem) => st.fail(problem),
                })
            }),
        }
    }

    /// The window opened: the time, and the keyholder's secret if there is one.
    fn window_opened(&mut self) {
        self.ask_clock();
        self.look_at_own_files();
        if self.ui.speed.is_none() {
            self.job(|| {
                let speed = aurora_timelock::puzzle::measure();
                Box::new(move |st, _| st.ui.speed = speed)
            });
        }
        if matches!(self.ui.holder, Holder::Unknown) {
            self.ui.holder = Holder::Busy;
            self.job(|| {
                let secret = timelock::load_secret();
                let backed_up = matches!(&secret, Ok(Some(secret)) if timelock::backed_up(&timelock::folder(), secret));
                Box::new(move |st, _| {
                    st.ui.backed_up = backed_up;
                    st.ui.holder = match secret {
                        Ok(Some(secret)) => Holder::Has(secret),
                        Ok(None) => Holder::None,
                        Err(_) => Holder::Unknown,
                    }
                })
            });
        }
    }

    /// `AURORA_DEMO_TIMELOCK=new|random|summary|locks|opened|keyholder`: the window
    /// with locks made for the picture, without the network nor a file.
    fn demo(&mut self, mode: &str) {
        let now = system_now();
        self.clock = Some((Instant::now(), now));
        let mine = Secret::make();
        let theirs = Secret::make().and_then(|secret| secret.card());
        // made a while ago, to open in `wait`; a random date: from `early` before
        let demo_lock = |name: &str, (ago, wait): (u64, i64), early: Option<u64>, keyholder| -> Option<Lock> {
            let opens = now.saturating_add_signed(wait);
            let rules = Rules {
                name: name.to_owned(),
                now: now - ago,
                opens,
                earliest: early.map(|early| opens - early),
                safety_hours: 48,
                keyholder,
            };
            Lock::make("text", &rules).ok()
        };
        let own = mine.as_ref().and_then(Secret::card);
        let locks = [
            demo_lock("Diary", (5 * 86_400, 9 * 86_400 + 7_200), None, theirs),
            demo_lock("Console code", (86_400, -600), None, None),
            demo_lock("", (6 * 3_600, 5_400), None, own),
            demo_lock("Letter", (3 * 86_400, 7 * 86_400), Some(6 * 86_400), None),
            demo_lock("Recipe", (3 * 86_400, 4 * 86_400), Some(5 * 86_400), None),
        ];
        // nothing is looked for: no question to the network
        self.looking = true;
        self.ui.speed = Some(1_200_000);
        self.ui.locks = locks
            .into_iter()
            .flatten()
            .map(|lock| Entry {
                number: lock.number(),
                note: Note {
                    name: lock.name().to_owned(),
                    file: Some(PathBuf::from("D:/Locks/mine.heartlock")),
                    told: true,
                    ..Default::default()
                },
                lock: Some(lock),
                own: true,
            })
            .collect();
        self.ui.locks.sort_by_key(|entry| entry.lock.as_ref().map(Lock::opens));
        match mode {
            "locks" => self.ui.selected = self.ui.locks.last().map(|entry| entry.number.clone()),
            "opened" => {
                self.ui.selected = self.ui.locks.first().map(|entry| entry.number.clone());
                self.ui.shown = self.ui.selected.clone().map(|number| Shown {
                    number,
                    text: Zeroizing::new("7 2 9 4\nAsk for the spare one at the desk.".to_owned()),
                    changed: false,
                });
            }
            "keyholder" => {
                let request = |asker| self.ui.locks.iter().find_map(|entry| entry.lock.as_ref()?.request(&asker));
                self.ui.request = theirs.and_then(request).unwrap_or_default();
            }
            _ => {
                self.ui.text = Zeroizing::new("Do not open before the holidays.".to_owned());
                self.ui.name = "Holidays".to_owned();
                self.ui.with_keyholder = true;
                self.ui.card = theirs.map(|card| card.line()).unwrap_or_default();
                self.ui.random = mode != "new";
                self.ui.confirm = (mode == "summary").then_some(false);
            }
        }
        self.ui.tab = match mode {
            "locks" | "opened" => 1,
            "keyholder" => 2,
            _ => 0,
        };
        self.ui.holder = mine.map_or(Holder::None, Holder::Has);
    }
}

impl App {
    /// Each frame, with the other windows.
    pub(super) fn time_lock_window(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        let st = &mut self.time_lock;
        if self.demo
            && self.frame_count == 600
            && let Ok(mode) = std::env::var("AURORA_DEMO_TIMELOCK")
        {
            st.demo(&mode);
            (st.listed, st.was_open) = (true, true);
            crate::ui::widgets::open_floater(ctx, WINDOW, &mut self.panels.time_lock);
        }
        if !st.listed {
            st.listed = true;
            st.job(|| {
                let locks = timelock::list(&timelock::folder());
                Box::new(|st, _| st.ui.locks = locks)
            });
        }
        st.poll(ctx);
        st.look();
        if let Some(name) = st.just_ready() {
            let title = tr!("timelock-ready", name = name);
            self.world
                .notifications
                .push(Kind::Info, title, tr!("timelock-ready-text"), Data::None);
        }
        let open = self.panels.time_lock;
        if open && !st.was_open {
            st.window_opened();
        } else if !open && st.was_open {
            st.ui.closed();
        }
        st.was_open = open;
        let now = st.now();
        if let Some(action) = st.ui.show(ctx, p, &mut self.panels.time_lock, now) {
            st.act(action);
        }
    }

    /// Logged out: an opened text does not wait for the next login.
    pub(super) fn time_lock_session_ended(&mut self) {
        self.time_lock.ui.closed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locks_name_makes_a_file_name() {
        assert_eq!(file_name("Diary: \"May/June\"?", 0), "Diary_ _May_June__");
        assert_eq!(file_name(" .. ", 1_800_000_000).len(), 16);
        assert!(!file_name("", 1_800_000_000).contains(':'));
    }

    #[test]
    fn a_lock_is_told_ready_once_and_only_by_the_networks_time() {
        let rules = Rules {
            name: "a".to_owned(),
            now: 1_700_000_000,
            opens: 1_700_000_100,
            earliest: None,
            safety_hours: 24,
            keyholder: None,
        };
        let lock = Lock::make("text", &rules).unwrap();
        let entry = Entry {
            number: lock.number(),
            lock: Some(lock),
            note: Note {
                name: "a".to_owned(),
                ..Default::default()
            },
            own: false,
        };
        let mut st = TimeLock {
            // the network was just asked: it is not asked again in this test
            asked: Some(Instant::now()),
            ..Default::default()
        };
        st.ui.locks.push(entry);
        // the computer's clock is past the date, and nothing confirms it
        assert_eq!(st.just_ready(), None);
        // the network says it is earlier than the date
        st.clock = Some((Instant::now(), 1_700_000_000));
        assert_eq!(st.just_ready(), None);
        st.clock = Some((Instant::now(), 1_700_000_200));
        assert_eq!(st.just_ready(), Some("a".to_owned()));
        assert_eq!(st.just_ready(), None);
    }

    #[test]
    fn a_random_date_is_told_ready_when_its_key_is_found() {
        let now = 1_700_000_000;
        let rules = Rules {
            name: "a".to_owned(),
            now,
            opens: now + 3_600,
            earliest: Some(now + 60),
            safety_hours: 24,
            keyholder: None,
        };
        let lock = Lock::make("text", &rules).unwrap();
        let (number, first) = (lock.number(), lock.round_after(0).unwrap());
        let note = Note {
            name: "a".to_owned(),
            ..Default::default()
        };
        let mut st = TimeLock {
            clock: Some((Instant::now(), now + 1_800)),
            // this test asks no network
            looking: true,
            ..Default::default()
        };
        st.ui.locks.push(Entry {
            number: number.clone(),
            lock: Some(lock),
            note,
            own: false,
        });
        st.look();
        assert!(st.jobs.is_empty());
        // what a look brings: these moments were not the one
        st.tried(&number, first, None);
        assert_eq!(st.just_ready(), None, "nobody knows yet");
        st.tried(&number, first + 10, Some((first + 10, [7; 48])));
        let note = &st.ui.locks[0].note;
        assert_eq!((note.tried, note.found), (first + 10, Some(first + 10)));
        assert!(
            note.key.is_some() && st.ui.locks[0].key().is_none(),
            "a key that does not fit is not used"
        );
        assert_eq!(st.just_ready(), Some("a".to_owned()));
        assert_eq!(st.just_ready(), None);
    }
}
