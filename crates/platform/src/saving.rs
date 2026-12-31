//! The efficiency mode of Windows: a program runs on little power and behind all others. Windows forgets it when the
//! program ends, and some programs switch it on themselves for what is not on show.
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

fn with<T>(pid: u32, rights: PROCESS_ACCESS_RIGHTS, f: impl FnOnce(HANDLE) -> T) -> Option<T> {
    unsafe {
        let p = OpenProcess(rights, false, pid).ok()?;
        let r = f(p);
        let _ = CloseHandle(p);
        Some(r)
    }
}
const SIZE: u32 = size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32;

/// `None` if Windows does not say.
pub fn on(pid: u32) -> Option<bool> {
    with(pid, PROCESS_QUERY_LIMITED_INFORMATION, |p| {
        let mut s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
        unsafe { GetProcessInformation(p, ProcessPowerThrottling, &mut s as *mut _ as _, SIZE) }.ok()?;
        Some(s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0)
    })?
}
/// The same two things that the Task Manager of Windows changes.
pub fn set(pid: u32, on: bool) -> bool {
    with(pid, PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, |p| unsafe {
        // Without a mask Windows decides again.
        let mask = if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 };
        let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: mask, StateMask: mask };
        let ok = SetProcessInformation(p, ProcessPowerThrottling, &s as *const _ as _, SIZE).is_ok();
        // One that has chosen another place in the queue keeps it.
        let (from, to) = if on { (NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS) } else { (IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS) };
        if ok && GetPriorityClass(p) == from.0 {
            let _ = SetPriorityClass(p, to);
        }
        ok
    }) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_and_off_again() {
        use std::os::windows::process::CommandExt;
        // A program of our own that only waits.
        let mut c =
            std::process::Command::new("cmd.exe").args(["/c", "pause"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        let pid = c.id();
        let before = on(pid);
        let there = set(pid, true) && on(pid) == Some(true);
        let back = set(pid, false) && on(pid) == Some(false);
        let _ = c.kill();
        let _ = c.wait();
        assert_eq!(before, Some(false));
        assert!(there && back);
        // An administrator may ask about it.
        if !crate::wins::elevated(std::process::id()) {
            assert_eq!(on(4), None, "the core of Windows is not looked into");
        }
    }
}
