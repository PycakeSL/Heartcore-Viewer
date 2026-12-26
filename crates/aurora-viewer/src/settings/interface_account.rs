//! The toolbar of each account (human request, 2026-12-03): each account
//! keeps its own buttons. Until then they were only in settings.json, so the
//! last account to change them changed them for every account.
//!
//! An account's part is a file of its own folder, written only by the viewer
//! logged in to it. Two viewers open on two accounts never write each
//! other's choice.
//!
//! settings.json keeps the buttons last used on the PC, as before: they are
//! what the login screen's demo and an account with no file yet start from,
//! so an account's first login after this change finds the buttons it had.
use super::Settings;
use crate::ui::toolbar::ToolbarSettings;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The file of an account's interface, in its folder.
pub const FILE: &str = "interface.json";

/// The per-account part of the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Account {
    toolbar: ToolbarSettings,
    /// Written since the interface is locked by default: a file without it
    /// locks once (`read`), and the user's own choice stays afterwards.
    #[serde(default)]
    locked_once: bool,
}

impl Account {
    /// Nothing while the bars are not resolved yet (`Settings::migrate_toolbar`).
    fn current(s: &Settings) -> Option<Self> {
        Some(Account {
            toolbar: s.toolbar.clone()?,
            locked_once: true,
        })
    }

    /// The settings hold these very values: nothing to copy nor to write.
    fn held(&self, s: &Settings) -> bool {
        s.toolbar.as_ref() == Some(&self.toolbar)
    }

    fn apply(self, s: &mut Settings) {
        s.toolbar = Some(self.toolbar);
    }
}

/// The account logged in: its file.
#[derive(Debug, Clone)]
pub(crate) struct Binding {
    path: PathBuf,
    /// The values last given to the save thread: a settings save that did
    /// not change them does not write the file again. Emptied by a write
    /// the disk refused, which the next settings save then tries again.
    written: Arc<Mutex<Option<Account>>>,
}

/// The saved interface of an account; `Ok(None)` when it has none yet. A
/// save of the file still under way (a logout followed at once by a login)
/// is waited for, as for the other files read back (saves.rs).
fn read(path: &Path) -> Result<Option<Account>, String> {
    crate::saves::wait_for(path, crate::saves::BEFORE_READ);
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<Account>(&bytes)
            .map(|mut account| {
                account.toolbar.sanitize();
                account.toolbar.locked |= !account.locked_once;
                account.locked_once = true;
                Some(account)
            })
            .map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Writes the account's file, on the disk before it replaces the older one
/// (`atomic_file::write`, as for settings.json).
fn write(path: &Path, account: &Account) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(account).map_err(|e| format!("cannot encode the interface: {e}"))?;
    crate::atomic_file::write(path, &bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

impl Binding {
    /// Hands the account's interface to the save thread, when it changed
    /// since the last time.
    fn save(&self, s: &Settings) {
        let account = {
            let mut written = self.written.lock().unwrap_or_else(|e| e.into_inner());
            if written.as_ref().is_some_and(|written| written.held(s)) {
                return;
            }
            let Some(account) = Account::current(s) else { return };
            *written = Some(account.clone());
            // (released before the save is queued: the save takes the lock
            // on a refusal, wherever it runs, saves.rs)
            account
        };
        let (path, written) = (self.path.clone(), Arc::clone(&self.written));
        crate::saves::replace(path.clone(), move || {
            let Err(e) = write(&path, &account) else {
                return;
            };
            log::warn!("interface: {e}");
            // not on the disk: unless a newer interface was asked since, the
            // next settings save writes this one again
            let mut written = written.lock().unwrap_or_else(|e| e.into_inner());
            if written.as_ref() == Some(&account) {
                *written = None;
            }
        });
    }
}

impl Settings {
    /// Gives the account whose toolbar is kept in `file` its own buttons,
    /// before the first world frame. Called at each login.
    pub(crate) fn select_interface_account(&mut self, file: PathBuf) {
        self.release_interface_account();
        let mut written = None;
        match read(&file) {
            Ok(Some(saved)) => {
                written = Some(saved.clone());
                saved.apply(self);
            }
            // its first login with an interface of its own: the bars in
            // place, which the next settings save writes to its file
            Ok(None) => {}
            // the bars in place stay; the file is replaced by the next save
            Err(e) => log::warn!("interface: {} cannot be read ({e}), the bars in place are kept", file.display()),
        }
        self.interface_account = Some(Binding {
            path: file,
            written: Arc::new(Mutex::new(written)),
        });
    }

    /// At logout: writes the account's interface. The bars stay in place
    /// for the login screen and for an account that has none yet.
    pub(crate) fn release_interface_account(&mut self) {
        if let Some(binding) = self.interface_account.take() {
            binding.save(&self.own());
        }
    }

    /// Every settings save writes the account's file too (when it changed).
    pub(super) fn save_interface_account(&self) {
        if let Some(binding) = &self.interface_account {
            binding.save(self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aurora-interface-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn flush() {
        assert!(crate::saves::wait(std::time::Duration::from_secs(10)));
    }

    /// settings.json written and read back, as at a restart.
    fn restart(settings: &Settings) -> Settings {
        serde_json::from_slice(&serde_json::to_vec(&settings.to_saved()).unwrap()).unwrap()
    }

    /// The user leaves only `command` on the bar.
    fn choose(settings: &mut Settings, command: &str) {
        let known = crate::ui::toolbar::command(command).unwrap();
        let button = crate::ui::skin::ToolButton {
            icon: known.icon.into(),
            command: command.into(),
            tooltip: String::new(),
        };
        settings.toolbar.get_or_insert_with(ToolbarSettings::first).buttons = Some(vec![button]);
    }

    fn chosen(settings: &Settings) -> Option<String> {
        let buttons = settings.toolbar.as_ref()?.buttons.as_ref()?;
        Some(buttons.first()?.command.clone())
    }

    #[test]
    fn each_account_keeps_its_buttons_through_logins_and_restarts() {
        let dir = scratch();
        let (first, second) = (dir.join("first").join(FILE), dir.join("second").join(FILE));
        let mut s = Settings {
            toolbar: Some(ToolbarSettings::first()),
            ..Default::default()
        };
        // the first account's first login: the buttons in place stay
        s.select_interface_account(first.clone());
        assert_eq!(s.toolbar, Some(ToolbarSettings::first()));
        choose(&mut s, "worldmap");
        s.save_interface_account();
        s.release_interface_account();
        flush();
        // the second account starts from the buttons in place, then chooses
        s.select_interface_account(second.clone());
        assert_eq!(chosen(&s).as_deref(), Some("worldmap"));
        choose(&mut s, "people");
        s.release_interface_account();
        flush();
        // each login gives the account its own back, whoever was last
        let mut s = restart(&s);
        assert_eq!(chosen(&s).as_deref(), Some("people"), "settings.json keeps the buttons last used");
        s.select_interface_account(first);
        assert_eq!(chosen(&s).as_deref(), Some("worldmap"));
        s.release_interface_account();
        flush();
        s.select_interface_account(second);
        assert_eq!(chosen(&s).as_deref(), Some("people"));
    }

    #[test]
    fn two_viewers_on_two_accounts_never_write_each_others_toolbar() {
        let dir = scratch();
        let (first_file, second_file) = (dir.join("first").join(FILE), dir.join("second").join(FILE));
        let (mut first, mut second) = (Settings::default(), Settings::default());
        first.select_interface_account(first_file.clone());
        second.select_interface_account(second_file.clone());
        choose(&mut first, "worldmap");
        choose(&mut second, "people");
        first.save_interface_account();
        second.save_interface_account();
        first.save_interface_account();
        flush();
        let mut s = Settings::default();
        s.select_interface_account(first_file);
        assert_eq!(chosen(&s).as_deref(), Some("worldmap"));
        s.select_interface_account(second_file);
        assert_eq!(chosen(&s).as_deref(), Some("people"));
    }

    /// The toolbar is locked by default: the file of an account from before
    /// that locks once, and unlocking it stays.
    #[test]
    fn an_earlier_account_locks_its_toolbar_once() {
        let file = scratch().join(FILE);
        let mut s = Settings::default();
        choose(&mut s, "worldmap");
        s.toolbar.as_mut().unwrap().locked = false;
        let mut old = serde_json::to_value(Account::current(&s).unwrap()).unwrap();
        old.as_object_mut().unwrap().remove("locked_once");
        std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();
        s.select_interface_account(file.clone());
        assert!(s.toolbar.as_ref().unwrap().locked, "locked once");
        s.toolbar.as_mut().unwrap().locked = false;
        s.release_interface_account();
        flush();
        s.toolbar.as_mut().unwrap().locked = true;
        s.select_interface_account(file);
        assert!(!s.toolbar.as_ref().unwrap().locked, "the user's choice stays");
    }

    /// The file of an account that had bars of its own arrangement and a
    /// saved interface selected: its buttons stay, the rest is not read.
    #[test]
    fn an_account_saved_with_the_former_customizable_interface_keeps_its_buttons() {
        let file = scratch().join(FILE);
        std::fs::write(
            &file,
            r#"{"toolbar":{"buttons":[{"command":"bar_chat","icon":"messages","tooltip":""},{"command":"separator:a","icon":"minus","tooltip":""},
                {"command":"worldmap","icon":"world","tooltip":""}],"left":[{"command":"people","icon":"users","tooltip":""}],"locked":true},
                "locked_once":true,"selection":{"source":{"Preset":"Light"},"revision":0}}"#,
        )
        .unwrap();
        let mut s = Settings::default();
        s.select_interface_account(file);
        assert_eq!(chosen(&s).as_deref(), Some("worldmap"));
        assert_eq!(s.toolbar.as_ref().unwrap().buttons.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn a_file_that_cannot_be_read_leaves_the_buttons_in_place() {
        let file = scratch().join(FILE);
        std::fs::write(&file, b"{ not an interface").unwrap();
        let mut s = Settings::default();
        choose(&mut s, "worldmap");
        s.select_interface_account(file);
        assert_eq!(chosen(&s).as_deref(), Some("worldmap"));
        // and before the toolbar is resolved nothing is written
        let mut unresolved = Settings {
            toolbar: None,
            ..Default::default()
        };
        let untouched = scratch().join(FILE);
        unresolved.select_interface_account(untouched.clone());
        unresolved.save_interface_account();
        unresolved.release_interface_account();
        flush();
        assert!(!untouched.exists());
    }

    #[test]
    fn a_settings_save_that_changes_no_button_does_not_write_the_file_again() {
        let file = scratch().join(FILE);
        let mut s = Settings::default();
        choose(&mut s, "worldmap");
        s.select_interface_account(file.clone());
        s.save_interface_account();
        flush();
        std::fs::remove_file(&file).unwrap();
        s.draw_distance += 1.0;
        s.save_interface_account();
        flush();
        assert!(!file.exists(), "written once");
        choose(&mut s, "people");
        s.save_interface_account();
        flush();
        assert!(file.exists());
    }
}
