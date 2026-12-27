//! What the work asks of the system: a low priority at full speed, a computer
//! that stays awake, whether it runs on its battery, and to be opened again
//! when Windows restarts in the middle of it.

use std::path::Path;

/// The calling thread gives way to every other program, and Windows does not
/// slow it down or keep it on the small cores while its window is behind.
#[cfg(windows)]
pub fn gentle_thread() {
    use windows_sys::Win32::System::Threading::*;
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    // SAFETY: the handle is the calling thread's own; the last call reads
    // `state`, alive here, with its size. A refusal changes nothing.
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            (&raw const state).cast(),
            size_of_val(&state) as u32,
        );
    }
}

/// Hold off sleep while the calling thread works, or stop holding it off.
#[cfg(windows)]
pub fn stay_awake(on: bool) {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    // SAFETY: takes flags only; it concerns the calling thread.
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
}

#[cfg(windows)]
pub fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: the call writes `status`, alive here.
    unsafe { GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 0 }
}

/// The longest command Windows opens this way.
const LONGEST_COMMAND: usize = 260;

/// The command that opens the Unlocker again and goes on with a lock's work.
/// `None`: too long for Windows, or not a path it can read back.
fn command(program: &Path, language: &str, on_battery: bool, lock: &Path) -> Option<String> {
    let (program, lock) = (program.to_str()?, std::path::absolute(lock).ok()?);
    let battery = if on_battery { " --on-battery" } else { "" };
    let command = format!(r#""{program}" --resume --language={language}{battery} "{}""#, lock.to_str()?);
    (command.encode_utf16().count() <= LONGEST_COMMAND).then_some(command)
}

/// While it lives, Windows opens the Unlocker again at the next sign-in: only
/// a restart, a power cut or a crash leaves it behind, since the work's end, a
/// pause and closing the window all drop it. Windows runs it once and forgets
/// it (the user's own `RunOnce` list).
pub struct OpenAgain {
    /// Its name in that list, one for each lock.
    name: String,
}

impl OpenAgain {
    pub fn new(number: &str, on_battery: bool, lock: &Path) -> Option<Self> {
        let command = command(&std::env::current_exe().ok()?, aurora_i18n::language(), on_battery, lock)?;
        let name = format!("Heartcore Unlocker {number}");
        run_once(&name, Some(&command)).then_some(Self { name })
    }
}

impl Drop for OpenAgain {
    fn drop(&mut self) {
        run_once(&self.name, None);
    }
}

/// Write or delete one entry of the user's `RunOnce` list.
#[cfg(windows)]
fn run_once(name: &str, command: Option<&str>) -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\RunOnce"), wide(name));
    let done = match command.map(wide) {
        // SAFETY: the texts end with a zero and are alive during the call; the
        // length is the command's own, in bytes, its zero included.
        Some(command) => unsafe {
            let bytes = size_of_val(command.as_slice()) as u32;
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                bytes,
            )
        },
        // SAFETY: the texts end with a zero and are alive during the call.
        None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) },
    };
    done == 0
}

/// Elsewhere the work runs like any other program.
#[cfg(not(windows))]
fn run_once(_name: &str, _command: Option<&str>) -> bool {
    false
}

#[cfg(not(windows))]
pub fn gentle_thread() {}
#[cfg(not(windows))]
pub fn stay_awake(_on: bool) {}
#[cfg(not(windows))]
pub fn on_battery() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_that_goes_on_names_the_lock_and_fits() {
        let (program, lock) = (
            Path::new("C:/Heartcore/heartcore-unlock.exe"),
            std::env::temp_dir().join("my lock.heartlock"),
        );
        let lock = lock.as_path();
        let of = |on_battery, lock| command(program, "fr", on_battery, lock);
        let end = format!(r#" "{}""#, lock.display());
        assert_eq!(
            of(false, lock).unwrap(),
            format!(r#""{}" --resume --language=fr{end}"#, program.display())
        );
        assert!(of(true, lock).unwrap().contains(" --on-battery "));
        assert_eq!(of(false, &lock.with_file_name("a".repeat(LONGEST_COMMAND))), None);
    }
}
