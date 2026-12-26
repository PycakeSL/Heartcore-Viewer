//! What the work asks of the system: a low priority at full speed, a computer
//! that stays awake, and whether it runs on its battery.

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

/// Elsewhere the work runs like any other program.
#[cfg(not(windows))]
pub fn gentle_thread() {}
#[cfg(not(windows))]
pub fn stay_awake(_on: bool) {}
#[cfg(not(windows))]
pub fn on_battery() -> bool {
    false
}
