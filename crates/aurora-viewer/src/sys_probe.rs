//! What the system knows of the process (AURORA_PROFILE, the crash reports
//! and the viewer statistics; Windows, Linux and macOS):
//! its memory, and the CPU time of each of its threads, gathered by group
//! of threads (the decode pool, the frame workers, the network runtime…).
//! Linux reads it from `/proc` ([`proc_text`] parses it, on every system for
//! the tests), macOS through the Mach calls ([`macos`]).
//! The threads are read by a thread of their own every 10 s, which writes
//! the `cpu summary` line: listing the system's threads takes a few
//! milliseconds that the frame must not pay. Elsewhere nothing is read and
//! no line is written. docs/TESTING.md#profiling lists the fields.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

pub mod cores;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::read_threads;

/// Time covered by one `cpu summary` line.
const PERIOD: Duration = Duration::from_secs(10);

/// The process's memory as the system counts it (bytes).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessMemory {
    pub working_set: u64,
    pub peak_working_set: u64,
    /// Committed memory of the process alone (heap, stacks, mapped copies).
    pub private: u64,
    /// Page faults since the start (soft ones included).
    pub page_faults: u32,
}

/// The calling thread's system id (the main thread's is noted at start).
pub fn current_thread_id() -> u32 {
    #[cfg(windows)]
    {
        // SAFETY: no argument, no state changed.
        unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: no argument, no state changed.
        unsafe { libc::gettid() as u32 }
    }
    #[cfg(target_os = "macos")]
    {
        macos::current_thread_id()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    0
}

/// The process's memory now (None where it is not known).
pub fn process_memory() -> Option<ProcessMemory> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        // SAFETY: plain-old-data structure, all zeroes is a valid value.
        let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        // SAFETY: the pseudo-handle of the current process is always
        // valid; the call writes at most `cb` bytes into `c`, whose
        // extended layout starts with PROCESS_MEMORY_COUNTERS.
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast::<PROCESS_MEMORY_COUNTERS>(), c.cb) };
        (ok != 0).then_some(ProcessMemory {
            working_set: c.WorkingSetSize as u64,
            peak_working_set: c.PeakWorkingSetSize as u64,
            private: c.PrivateUsage as u64,
            page_faults: c.PageFaultCount,
        })
    }
    #[cfg(target_os = "linux")]
    {
        let status = proc_text::parse_status(&std::fs::read_to_string("/proc/self/status").ok()?)?;
        Some(ProcessMemory {
            working_set: status.rss,
            peak_working_set: status.peak_rss,
            // Windows' private bytes count what is committed whether resident
            // or not: here the anonymous memory, resident or swapped out
            private: status.anon + status.swap,
            page_faults: rusage_faults(),
        })
    }
    #[cfg(target_os = "macos")]
    {
        macos::process_memory()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    None
}

/// The process's page faults since the start, soft ones included (the
/// counter wraps as Windows' does: readers take differences).
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rusage_faults() -> u32 {
    // SAFETY: plain-old-data structure, all zeroes is a valid value.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: the call writes one rusage for the calling process.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) } != 0 {
        return 0;
    }
    (usage.ru_minflt as u64).wrapping_add(usage.ru_majflt as u64) as u32
}

/// The CPU time of the whole process (that of finished threads included),
/// in nanoseconds; 0 where unknown.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn process_cpu_ns() -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the call writes one timespec; the process's clock always exists.
    if unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) } != 0 {
        return 0;
    }
    (t.tv_sec as u64).wrapping_mul(1_000_000_000).wrapping_add(t.tv_nsec as u64)
}

/// The machine's memory as the system counts it (bytes). On Windows the
/// commit charge too: what every program has committed, against the limit
/// of the RAM and the page file together. When the charge reaches the
/// limit every allocation fails, in every program, whatever each one holds
/// (crash reports #2927, #2935: out of memory with the viewer at 2 GB while
/// Blender ran). Linux commits lazily: no limit is given there (0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemMemory {
    pub total: u64,
    pub available: u64,
    pub committed: u64,
    pub commit_limit: u64,
}

/// The machine's memory now (None where it is not known).
pub fn system_memory() -> Option<SystemMemory> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        // SAFETY: plain-old-data structure, all zeroes is a valid value.
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: `m` is a MEMORYSTATUSEX whose `dwLength` is set, as the
        // call requires; it writes that structure only.
        let ok = unsafe { GlobalMemoryStatusEx(&mut m) };
        (ok != 0).then_some(SystemMemory {
            total: m.ullTotalPhys,
            available: m.ullAvailPhys,
            // (the "page file" figures of this call are the commit charge
            // and its limit, RAM included)
            committed: m.ullTotalPageFile.saturating_sub(m.ullAvailPageFile),
            commit_limit: m.ullTotalPageFile,
        })
    }
    #[cfg(target_os = "linux")]
    {
        proc_text::parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }
    #[cfg(target_os = "macos")]
    {
        macos::system_memory()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    None
}

/// One thread of the process: its name (empty when it has none) and the
/// processor cycles it has run (nanoseconds on Linux and macOS, as
/// `thread_cpu::cycles`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadTime {
    pub id: u32,
    pub name: String,
    pub cycles: u64,
}

/// Every thread of the process now, and the cycles of the whole process
/// (those of finished threads included); nothing where unknown.
#[cfg(windows)]
fn read_threads() -> (Vec<ThreadTime>, u64) {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, LocalFree};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetThreadDescription, OpenThread, THREAD_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::System::WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime};
    let mut out = Vec::new();
    let mut process = 0u64;
    // SAFETY: every handle opened here is checked and closed before the
    // function returns; the structures handed to the calls are sized as
    // they expect; the description string the system allocates is read up
    // to its terminating zero and then freed with LocalFree, as
    // GetThreadDescription asks.
    unsafe {
        QueryProcessCycleTime(GetCurrentProcess(), &mut process);
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return (out, process);
        }
        let pid = GetCurrentProcessId();
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snapshot, &mut entry) != 0;
        while more {
            if entry.th32OwnerProcessID == pid {
                let handle = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, entry.th32ThreadID);
                if !handle.is_null() {
                    let mut cycles = 0u64;
                    QueryThreadCycleTime(handle, &mut cycles);
                    let mut text: windows_sys::core::PWSTR = std::ptr::null_mut();
                    let mut name = String::new();
                    if GetThreadDescription(handle, &mut text) >= 0 && !text.is_null() {
                        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
                        name = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
                        LocalFree(text.cast());
                    }
                    CloseHandle(handle);
                    out.push(ThreadTime {
                        id: entry.th32ThreadID,
                        name,
                        cycles,
                    });
                }
            }
            more = Thread32Next(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    (out, process)
}

/// Cheap aggregate CPU counters, shared with the mesh scheduler.
/// The per-thread probe is only needed for profiling.
pub(crate) fn machine_times() -> Option<(u64, u64)> {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        system_times()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// The share of the machine's cores busy (all processes), from two
/// readings of the system times: (idle, total) in 100 ns.
#[cfg(windows)]
fn system_times() -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: the call writes three FILETIME values.
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    // (kernel time includes idle time)
    (ok != 0).then(|| (t(idle), t(kernel) + t(user)))
}

/// Every thread of the process now, and the CPU time of the whole process
/// (that of finished threads included), in nanoseconds; nothing where
/// unknown. One thread's files gone between the listing and the read means
/// it ended: it is left out.
#[cfg(target_os = "linux")]
fn read_threads() -> (Vec<ThreadTime>, u64) {
    let process = process_cpu_ns();
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return (out, process);
    };
    let ns_per_tick = 1e9 / clock_ticks();
    // a thread nobody named carries the name of the thread that started it:
    // the process's when that was the main thread (the driver's threads, the
    // system's), then unnamed, as on Windows; one started by a named thread
    // counts in that thread's group
    let process_name = std::fs::read_to_string("/proc/self/comm").unwrap_or_default();
    for entry in dir.flatten() {
        let Some(id) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else {
            continue;
        };
        let path = entry.path();
        let Some(stat) = std::fs::read_to_string(path.join("stat"))
            .ok()
            .and_then(|t| proc_text::parse_stat(&t))
        else {
            continue;
        };
        // the scheduler's own count is in nanoseconds; the ticks of `stat`
        // (10 ms) are coarser, and only a fallback
        let cycles = std::fs::read_to_string(path.join("schedstat"))
            .ok()
            .and_then(|t| proc_text::parse_schedstat(&t))
            .unwrap_or(((stat.utime + stat.stime) as f64 * ns_per_tick) as u64);
        let name = if stat.comm == process_name.trim_end() {
            String::new()
        } else {
            proc_text::full_thread_name(&stat.comm).to_string()
        };
        out.push(ThreadTime { id, name, cycles });
    }
    (out, process)
}

/// The machine's (idle, total) times, in clock ticks.
#[cfg(target_os = "linux")]
fn system_times() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/stat").ok()?;
    proc_text::parse_proc_stat(&text)
}

/// The machine's (idle, total) times, in clock ticks.
#[cfg(target_os = "macos")]
fn system_times() -> Option<(u64, u64)> {
    macos::cpu_ticks()
}

/// Clock ticks of a second, the unit of `/proc`'s CPU times.
#[cfg(target_os = "linux")]
fn clock_ticks() -> f64 {
    // SAFETY: no pointer, no state changed.
    let n = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if n > 0 { n as f64 } else { 100.0 }
}

/// The group of a thread: its name without the number of its pool
/// (`aurora-jobs-3` → `aurora-jobs`), `main` for the main thread, `unnamed`
/// for threads without a name (the driver's, the system's).
pub fn group_of(name: &str, id: u32, main: u32) -> String {
    if id == main {
        return "main".to_string();
    }
    if name.is_empty() {
        return "unnamed".to_string();
    }
    let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit());
    match trimmed.strip_suffix('-') {
        Some(base) if trimmed.len() < name.len() && !base.is_empty() => base.to_string(),
        _ => name.to_string(),
    }
}

/// One group of threads over a period: its CPU time, its threads, and the
/// CPU time of its busiest thread (ms).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupTime {
    pub group: String,
    pub ms: f64,
    pub threads: usize,
    pub busiest_ms: f64,
}

/// CPU time of each group between two readings of the threads, the
/// busiest group first. A thread that started in between counts all its
/// cycles; one that ended is missing (its last cycles are in the process
/// total).
pub fn group_times(before: &HashMap<u32, u64>, now: &[ThreadTime], main: u32, cycles_per_ms: f64) -> Vec<GroupTime> {
    let mut groups: Vec<GroupTime> = Vec::new();
    for t in now {
        let ran = t.cycles.saturating_sub(before.get(&t.id).copied().unwrap_or(0));
        let ms = ran as f64 / cycles_per_ms.max(1.0);
        let group = group_of(&t.name, t.id, main);
        match groups.iter_mut().find(|g| g.group == group) {
            Some(g) => {
                g.ms += ms;
                g.threads += 1;
                g.busiest_ms = g.busiest_ms.max(ms);
            }
            None => groups.push(GroupTime {
                group,
                ms,
                threads: 1,
                busiest_ms: ms,
            }),
        }
    }
    groups.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    groups
}

/// The `cpu summary` line: the process's CPU time as a share of one core
/// and of the machine, the machine's whole load when known, then each
/// group as a share of one core (`threads`, and the busiest thread's share
/// for a pool).
pub fn cpu_line(groups: &[GroupTime], process_ms: f64, elapsed_ms: f64, cores: usize, system_busy: Option<f64>) -> String {
    let pct = |ms: f64| ms / elapsed_ms.max(1.0) * 100.0;
    let mut out = format!(
        "process={:.0}% of one core, {:.1}% of {cores} cores",
        pct(process_ms),
        pct(process_ms) / cores.max(1) as f64
    );
    if let Some(busy) = system_busy {
        let _ = write!(out, " | machine={busy:.1}%");
    }
    out.push_str(" |");
    // (the groups that stayed idle are only counted: the line stays short)
    let mut quiet = 0;
    for g in groups {
        if pct(g.ms) < QUIET_PERCENT && g.group != "main" {
            quiet += 1;
            continue;
        }
        let _ = write!(out, " {}={:.1}%", g.group, pct(g.ms));
        if g.threads > 1 {
            let _ = write!(out, "({}t max={:.1}%)", g.threads, pct(g.busiest_ms));
        }
    }
    if quiet > 0 {
        let _ = write!(out, " | quiet_groups={quiet}");
    }
    out
}

/// Groups below this share of one core are only counted (`quiet_groups`).
const QUIET_PERCENT: f64 = 0.1;

/// Starts the thread that writes `cpu summary` every 10 s; `main` is the
/// main thread's id. Nothing where threads cannot be read.
pub fn start(main: u32) {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        let spawned = std::thread::Builder::new().name("aurora-probe".into()).spawn(move || {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            let rate = aurora_render::thread_cpu::cycles_per_ms();
            let (threads, mut process) = read_threads();
            let mut before: HashMap<u32, u64> = threads.iter().map(|t| (t.id, t.cycles)).collect();
            let mut system = system_times();
            let mut at = Instant::now();
            loop {
                std::thread::sleep(PERIOD);
                let (threads, process_now) = read_threads();
                let system_now = system_times();
                let now = Instant::now();
                let elapsed_ms = now.duration_since(at).as_secs_f64() * 1000.0;
                let groups = group_times(&before, &threads, main, rate);
                let busy = match (system, system_now) {
                    (Some((idle0, total0)), Some((idle1, total1))) if total1 > total0 => {
                        let total = (total1 - total0) as f64;
                        Some((1.0 - (idle1.saturating_sub(idle0)) as f64 / total) * 100.0)
                    }
                    _ => None,
                };
                let process_ms = process_now.saturating_sub(process) as f64 / rate.max(1.0);
                log::info!("cpu summary: {}", cpu_line(&groups, process_ms, elapsed_ms, cores, busy));
                before = threads.iter().map(|t| (t.id, t.cycles)).collect();
                process = process_now;
                system = system_now;
                at = now;
            }
        });
        if let Err(e) = spawned {
            log::warn!("cpu probe not started: {e}");
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let _ = main;
}

/// The text of Linux's `/proc` files, parsed. Pure, so that the tests run
/// on every system; nothing here trusts the text: a line missing or
/// malformed gives None, never a panic.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod proc_text {
    /// The fields of `/proc/<pid>/stat` (or of a thread's,
    /// `/proc/<pid>/task/<tid>/stat`) the probes read.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Stat {
        /// The name, cut to 15 bytes by the kernel.
        pub comm: String,
        /// CPU time in user and system mode, in clock ticks.
        pub utime: u64,
        pub stime: u64,
    }

    /// `pid (comm) state ppid …`: the name may hold spaces and brackets,
    /// so the fields are counted from the last `)`.
    pub fn parse_stat(text: &str) -> Option<Stat> {
        let open = text.find('(')?;
        let close = text.rfind(')')?;
        let comm = text.get(open + 1..close)?.to_string();
        // fields from the 3rd (state) on: utime is the 14th, stime the 15th
        // (proc_pid_stat(5))
        let f: Vec<&str> = text.get(close + 1..)?.split_whitespace().collect();
        let field = |n: usize| f.get(n - 3).copied();
        Some(Stat {
            comm,
            utime: field(14)?.parse().ok()?,
            stime: field(15)?.parse().ok()?,
        })
    }

    /// `schedstat`: the time on the processor in nanoseconds, its first
    /// field (absent from a kernel built without schedstats).
    pub fn parse_schedstat(text: &str) -> Option<u64> {
        text.split_whitespace().next()?.parse().ok()
    }

    /// The memory lines of `/proc/self/status`, in bytes.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct Status {
        pub rss: u64,
        pub peak_rss: u64,
        pub anon: u64,
        pub swap: u64,
    }

    /// `VmRSS`, `VmHWM`, `RssAnon` and `VmSwap` (in kB); None without
    /// `VmRSS`. A kernel thread or an old kernel may lack the others: 0.
    pub fn parse_status(text: &str) -> Option<Status> {
        let mut out = Status::default();
        let mut rss = None;
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let Some(kb) = value.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) else {
                continue;
            };
            let bytes = kb.saturating_mul(1024);
            match key {
                "VmRSS" => rss = Some(bytes),
                "VmHWM" => out.peak_rss = bytes,
                "RssAnon" => out.anon = bytes,
                "VmSwap" => out.swap = bytes,
                _ => {}
            }
        }
        out.rss = rss?;
        out.peak_rss = out.peak_rss.max(out.rss);
        Some(out)
    }

    /// `/proc/meminfo`: `MemTotal` and `MemAvailable` (in kB); None
    /// without both (kernels before 3.14 have no `MemAvailable`).
    pub fn parse_meminfo(text: &str) -> Option<super::SystemMemory> {
        let (mut total, mut available) = (None, None);
        for line in text.lines() {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let kb = value.split_whitespace().next().and_then(|v| v.parse::<u64>().ok());
            match key {
                "MemTotal" => total = kb,
                "MemAvailable" => available = kb,
                _ => {}
            }
        }
        Some(super::SystemMemory {
            total: total?.saturating_mul(1024),
            available: available?.saturating_mul(1024),
            ..Default::default()
        })
    }

    /// `/proc/stat`: the whole machine's (idle, total) ticks. Idle counts
    /// the wait for the disk (`iowait`), as Windows' idle time does; `guest`
    /// is already inside `user`.
    pub fn parse_proc_stat(text: &str) -> Option<(u64, u64)> {
        let rest = text.lines().find_map(|line| line.strip_prefix("cpu "))?;
        let v: Vec<u64> = rest.split_whitespace().take(8).map(|x| x.parse().ok()).collect::<Option<_>>()?;
        // user nice system idle iowait irq softirq steal
        (v.len() >= 5).then(|| (v[3] + v[4], v.iter().sum()))
    }

    /// The names the viewer gives its threads that the kernel cuts to 15
    /// bytes.
    const LONG_NAMES: &[&str] = &[
        "aurora-render-finish",
        "aurora-audio-out",
        "aurora-audio-stream",
        "aurora-inventory-cache",
        "aurora-notification-history",
        "aurora-experience-log",
        "aurora-transcript",
        "aurora-favorites",
        "aurora-web-profile",
        "aurora-web-cache",
        "aurora-web-misplaced",
        "aurora-hud-scales",
        "aurora-local-previews",
        "aurora-photo-save",
        "aurora-open-wait",
        "aurora-geometry-needs",
        "aurora-hover-height",
    ];

    /// A thread's whole name from the cut one, when the cut one starts
    /// exactly one of [`LONG_NAMES`]. A pool's numbered name cut short
    /// (`aurora-worker-1` for `aurora-worker-12`) keeps its group anyway.
    pub fn full_thread_name(comm: &str) -> &str {
        if comm.len() != 15 {
            return comm;
        }
        let mut found = LONG_NAMES.iter().filter(|n| n.starts_with(comm));
        match (found.next(), found.next()) {
            (Some(n), None) => n,
            _ => comm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_stat_files_are_read_from_their_last_bracket() {
        // captured on Linux 7.2 (a viewer thread, then a name with a space
        // and a bracket in it)
        let line = "4242 (aurora-jobs-3) S 4100 4100 4000 0 -1 4194368 120 0 0 0 731 52 0 0 30 10 61 0 9001 \
                    10485760 2560 18446744073709551615 1 1 0 0 0 0 0 4096 0 0 0 0 -1 7 0 0 0 0 0\n";
        let s = proc_text::parse_stat(line).expect("parsed");
        assert_eq!((s.comm.as_str(), s.utime, s.stime), ("aurora-jobs-3", 731, 52));
        let odd = "17 (a) b (c) R 1 17 17 0 -1 0 0 0 0 0 5 6 0 0 20 -3 1 0 0 0 99 0";
        let s = proc_text::parse_stat(odd).expect("parsed");
        assert_eq!((s.comm.as_str(), s.utime, s.stime), ("a) b (c", 5, 6));
        assert_eq!(proc_text::parse_stat("17 (cut"), None);
        assert_eq!(proc_text::parse_stat("17 (short) R 1 2"), None);
        assert_eq!(proc_text::parse_schedstat("97843117 1593 2\n"), Some(97_843_117));
        assert_eq!(proc_text::parse_schedstat(""), None);
    }

    #[test]
    fn proc_status_gives_the_process_memory() {
        let text = "Name:\taurora-viewer\nVmPeak:\t 9000000 kB\nVmHWM:\t  812340 kB\nVmRSS:\t  700000 kB\n\
                    RssAnon:\t  500000 kB\nRssFile:\t  190000 kB\nVmSwap:\t    1000 kB\nThreads:\t112\n";
        let s = proc_text::parse_status(text).expect("parsed");
        assert_eq!(
            (s.rss, s.peak_rss, s.anon, s.swap),
            (700_000 << 10, 812_340 << 10, 500_000 << 10, 1000 << 10)
        );
        assert_eq!(proc_text::parse_status("Name:\tx\nThreads:\t1\n"), None);
    }

    #[test]
    fn proc_meminfo_gives_the_machine_memory() {
        let text = "MemTotal:       32768000 kB\nMemFree:         1000000 kB\nMemAvailable:    8192000 kB\n\
                    Committed_AS:   40000000 kB\nCommitLimit:    20000000 kB\n";
        let m = proc_text::parse_meminfo(text).expect("parsed");
        assert_eq!((m.total, m.available), (32_768_000 << 10, 8_192_000 << 10));
        // Linux commits lazily: no limit is reported
        assert_eq!((m.committed, m.commit_limit), (0, 0));
        assert_eq!(proc_text::parse_meminfo("MemTotal: 1000 kB\nMemFree: 10 kB\n"), None);
    }

    #[test]
    fn proc_stat_gives_the_machine() {
        let text = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu1 60 0 20 400 20 0 0 0 0 0\ncpu0 40 0 30 400 30 0 0 0 0 0\n\
                    intr 1 2 3\nctxt 99\n";
        assert_eq!(proc_text::parse_proc_stat(text), Some((850, 1000)));
        assert_eq!(proc_text::parse_proc_stat("intr 1\n"), None);
    }

    #[test]
    fn thread_names_cut_by_the_kernel_are_made_whole() {
        assert_eq!(proc_text::full_thread_name("aurora-render-f"), "aurora-render-finish");
        assert_eq!(proc_text::full_thread_name("aurora-audio-ou"), "aurora-audio-out");
        assert_eq!(proc_text::full_thread_name("aurora-audio-st"), "aurora-audio-stream");
        assert_eq!(proc_text::full_thread_name("aurora-render"), "aurora-render");
        assert_eq!(group_of(proc_text::full_thread_name("aurora-worker-1"), 9, 1), "aurora-worker");
    }

    #[test]
    fn threads_are_grouped_by_pool() {
        assert_eq!(group_of("aurora-jobs-12", 5, 1), "aurora-jobs");
        assert_eq!(group_of("aurora-worker-0", 5, 1), "aurora-worker");
        assert_eq!(group_of("aurora-render", 5, 1), "aurora-render");
        assert_eq!(group_of("", 1, 1), "main");
        assert_eq!(group_of("", 5, 1), "unnamed");
        // a name that is only digits, or without a dash, stays whole
        assert_eq!(group_of("123", 5, 1), "123");
        assert_eq!(group_of("worker7", 5, 1), "worker7");
    }

    #[test]
    fn the_cpu_line_gives_each_group_as_a_share_of_one_core() {
        let t = |id, name: &str, cycles| ThreadTime {
            id,
            name: name.to_string(),
            cycles,
        };
        let before: HashMap<u32, u64> = [(1, 1000), (2, 0), (3, 0)].into_iter().collect();
        // 1 cycle a millisecond: main ran 9 s of 10, two jobs threads 5 s
        // and 2 s, a new thread 1 s
        let now = [
            t(1, "", 10_000),
            t(2, "aurora-jobs-0", 5000),
            t(3, "aurora-jobs-1", 2000),
            t(4, "aurora-net", 1000),
            t(5, "aurora-trash", 5),
        ];
        let groups = group_times(&before, &now, 1, 1.0);
        assert_eq!(
            groups.iter().map(|g| g.group.as_str()).collect::<Vec<_>>(),
            ["main", "aurora-jobs", "aurora-net", "aurora-trash"]
        );
        assert_eq!((groups[1].threads, groups[1].ms, groups[1].busiest_ms), (2, 7000.0, 5000.0));
        let line = cpu_line(&groups, 17_000.0, 10_000.0, 8, Some(40.0));
        assert_eq!(
            line,
            "process=170% of one core, 21.2% of 8 cores | machine=40.0% | main=90.0% aurora-jobs=70.0%(2t max=50.0%) aurora-net=10.0% \
             | quiet_groups=1"
        );
    }

    #[test]
    fn the_process_and_machine_memory_are_known_on_windows_linux_and_macos() {
        let m = process_memory();
        let pc = system_memory();
        if cfg!(any(windows, target_os = "linux", target_os = "macos")) {
            let m = m.expect("read");
            assert!(m.working_set > 0 && m.private > 0 && m.peak_working_set >= m.working_set);
            let pc = pc.expect("read");
            assert!(pc.total > 0 && pc.available > 0 && pc.available <= pc.total, "{pc:?}");
        }
    }
}
