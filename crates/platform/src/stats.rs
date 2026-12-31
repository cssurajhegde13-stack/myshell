//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::collections::HashMap;
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Process {
    /// Where it lies, or only its name if Windows keeps that to itself.
    pub exe: String,
    pub cpu: f32,
    pub memory: u64,
    /// Bytes per second that it reads and writes.
    pub moved: f64,
    /// 0–1.
    pub gpu: f32,
    /// Of how many processes it is made, and how many of them are in efficiency mode.
    pub parts: u32,
    pub saving: u32,
    /// They themselves, the largest first. Only if everything was asked for.
    pub each: Vec<Part>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Part {
    pub pid: u32,
    pub cpu: f32,
    pub memory: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Cpu,
    Memory,
    Disk,
    Gpu,
    /// By what they are called, which only the caller knows.
    Name,
}
/// All processes taken together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Whole {
    pub gpu: Option<f32>,
    pub processes: u32,
    pub threads: u32,
    /// Bytes per second.
    pub moved: f64,
    /// Seconds since Windows was started.
    pub up_for: u64,
}
struct Known {
    created: u64,
    used: u64,
    moved: u64,
    exe: String,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// What was known of each process the last time, for `top()`.
    per_process: HashMap<u32, Known>,
    /// `Some(None)` if this PC cannot tell.
    gpu: Option<Option<crate::gpu::Gpu>>,
    process_total: u64,
    top_at: Option<Instant>,
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self, disks: bool, disk_activity: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if disks { self::disks() } else { vec![] };
        if disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        Stats { cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: list, down, up }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.process_total = 0;
        self.top_at = None;
        self.gpu = None;
    }

    /// The hungriest programs, processes of one program added together. `all`: also what belongs to Windows and
    /// cannot be looked into, and how much each works the graphics card.
    pub fn top(&mut self, n: usize, by: Sort, all: bool) -> (Vec<Process>, Whole) {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let secs = self.top_at.map_or(1.0, |t| now.saturating_duration_since(t).as_secs_f64().max(0.1));
        if !all {
            self.gpu = None;
        } else if self.gpu.is_none() {
            self.gpu = Some(crate::gpu::Gpu::new());
        }
        let gpu = self.gpu.as_mut().and_then(Option::as_mut).map(|g| g.load());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let list = running();
        let mut whole = Whole { gpu: gpu.as_ref().map(|g| g.all), processes: list.len() as u32, threads: list.iter().map(|p| p.threads).sum(), moved: 0.0, up_for: unsafe { GetTickCount64() } / 1000 };
        let mut by_exe: HashMap<String, Process> = HashMap::new();
        let mut seen = HashMap::with_capacity(list.len());
        for r in list {
            let old = self.per_process.remove(&r.pid).filter(|o| o.created == r.created);
            let cpu = process_cpu(old.as_ref().map(|o| (o.created, o.used)), r.created, r.used, dt);
            let moved = old.as_ref().map_or(0, |o| r.moved.saturating_sub(o.moved));
            // Where a program lies does not change while it runs.
            let exe = old.map_or_else(|| crate::util::process_path(r.pid).unwrap_or_default(), |o| o.exe);
            let name = if exe.is_empty() { r.name } else { exe.clone() };
            seen.insert(r.pid, Known { created: r.created, used: r.used, moved: r.moved, exe });
            let looked = name.contains('\\');
            if !looked && !all {
                continue;
            }
            let e = by_exe.entry(name).or_default();
            e.cpu += cpu;
            e.memory += r.memory;
            e.moved += moved as f64 / secs;
            e.parts += 1;
            if all {
                e.saving += (looked && crate::saving::on(r.pid) == Some(true)) as u32;
                e.each.push(Part { pid: r.pid, cpu, memory: r.memory });
            }
            e.gpu = (e.gpu + gpu.as_ref().and_then(|g| g.each.get(&r.pid)).copied().unwrap_or(0.0)).min(1.0);
        }
        whole.moved = by_exe.values().map(|p| p.moved).sum();
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        let mut out: Vec<Process> = by_exe.into_iter().map(|(exe, p)| Process { exe, ..p }).collect();
        for p in &mut out {
            p.each.sort_by_key(|x| (std::cmp::Reverse(x.memory), x.pid));
        }
        sort(&mut out, by);
        out.truncate(n);
        (out, whole)
    }
}
pub fn sort(v: &mut [Process], by: Sort) {
    let first = |a: &Process, b: &Process| match by {
        Sort::Cpu => b.cpu.total_cmp(&a.cpu),
        Sort::Memory => b.memory.cmp(&a.memory),
        Sort::Disk => b.moved.total_cmp(&a.moved),
        Sort::Gpu => b.gpu.total_cmp(&a.gpu),
        Sort::Name => std::cmp::Ordering::Equal,
    };
    v.sort_by(|a, b| first(a, b).then(b.memory.cmp(&a.memory)).then_with(|| a.exe.cmp(&b.exe)));
}

/// One process, as Windows tells it to everybody.
struct Running {
    pid: u32,
    name: String,
    created: u64,
    /// Processor time.
    used: u64,
    /// Read and written, in bytes.
    moved: u64,
    memory: u64,
    threads: u32,
}
/// SYSTEM_PROCESS_INFORMATION. The published one leaves out most of what Task Manager shows as well.
#[repr(C)]
struct Info {
    next: u32,
    threads: u32,
    private: i64,
    _faults: [u32; 2],
    _cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    _priority: i32,
    pid: usize,
    _parent: usize,
    _handles: [u32; 2],
    _key: usize,
    _memory: [usize; 12],
    _counts: [i64; 3],
    read: i64,
    written: i64,
    _other: i64,
}
/// All processes at once, also those of Windows, without opening any of them.
fn running() -> Vec<Running> {
    type Ask = unsafe extern "system" fn(u32, *mut c_void, u32, *mut u32) -> i32;
    const PROCESSES: u32 = 5;
    const TOO_SMALL: i32 = 0xC000_0004u32 as i32;
    let ask = unsafe { GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("NtQuerySystemInformation"))) };
    let Some(ask) = ask.map(|f| unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Ask>(f) }) else { return vec![] };
    // As words of eight bytes, so that everything in it lies where it has to.
    let mut b: Vec<u64> = vec![0; 128 * 1024];
    let mut n = 0u32;
    loop {
        match unsafe { ask(PROCESSES, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut n) } {
            0 => break,
            TOO_SMALL if b.len() < 4 << 20 => b = vec![0; (n as usize / 8 + 16 * 1024).max(b.len() * 2)],
            _ => return vec![],
        }
    }
    let end = (n as usize).min(b.len() * 8);
    let (mut out, mut at) = (vec![], 0usize);
    while at + size_of::<Info>() <= end && at % 8 == 0 {
        let i = unsafe { &*b.as_ptr().cast::<u8>().add(at).cast::<Info>() };
        // The first is not a process but the time in which there is nothing to do.
        if i.pid != 0 {
            let name = if i.name.Buffer.is_null() { String::new() } else { unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(i.name.Buffer.0, i.name.Length as usize / 2)) } };
            out.push(Running {
                pid: i.pid as u32,
                name: if name.is_empty() { "System".into() } else { name },
                created: i.created as u64,
                used: (i.user + i.kernel) as u64,
                moved: (i.read + i.written) as u64,
                memory: i.private as u64,
                threads: i.threads,
            });
        }
        if i.next == 0 {
            break;
        }
        at += i.next as usize;
    }
    out
}
/// The name of the processor.
pub fn processor() -> String {
    let s = crate::util::reg_text(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn everything_that_runs_is_listed() {
        let me = std::process::id();
        let v = running();
        let mine = v.iter().find(|p| p.pid == me).expect("this one runs");
        assert!(mine.memory > 100_000 && mine.memory < 4 << 30 && mine.threads > 0 && mine.created > 0);
        assert!(v.iter().any(|p| p.pid == 4) && v.len() > 20);
        let mut s = Sampler::default();
        s.top(500, Sort::Cpu, true);
        std::thread::sleep(Duration::from_millis(120));
        let (all, whole) = s.top(500, Sort::Memory, true);
        assert!(all.is_sorted_by(|a, b| a.memory >= b.memory) && whole.processes as usize >= all.len() && whole.up_for > 0);
        assert!(all.iter().map(|p| p.cpu).sum::<f32>() < 1.3 && all.iter().any(|p| !p.exe.contains('\\')));
        // The small panel shows only what can be named and drawn.
        assert!(s.top(6, Sort::Cpu, false).0.iter().all(|p| p.exe.contains('\\')));
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, Known { created: 10, used: 20, moved: 0, exe: String::new() });
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
