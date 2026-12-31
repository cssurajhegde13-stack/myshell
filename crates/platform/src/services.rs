//! What runs in the background for Windows and for programs. Only read: to start or stop one takes an administrator.
use windows::core::*;
use windows::Win32::System::Services::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub name: String,
    pub title: String,
    pub runs: bool,
    /// 0 if it does not run.
    pub pid: u32,
}
/// All of them, those that run first, each half by title.
pub fn list() -> Vec<Service> {
    let mut out = vec![];
    unsafe {
        let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return out };
        let (mut need, mut n, mut next) = (0, 0, 0);
        // The first call only asks how much room it takes.
        let _ = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, None, &mut need, &mut n, Some(&mut next), None);
        // As words of eight bytes, so that everything in it lies where it has to, and some more in case one is added.
        let mut b = vec![0u64; need as usize / 8 + 1024];
        next = 0;
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<u8>(), b.len() * 8);
        if EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut need, &mut n, Some(&mut next), None).is_ok() {
            let text = |p: PWSTR| p.to_string().unwrap_or_default();
            out = std::slice::from_raw_parts(b.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), n as usize)
                .iter()
                .map(|s| {
                    let is = &s.ServiceStatusProcess;
                    Service { name: text(s.lpServiceName), title: text(s.lpDisplayName), runs: is.dwCurrentState == SERVICE_RUNNING, pid: is.dwProcessId }
                })
                .collect();
        }
        let _ = CloseServiceHandle(m);
    }
    out.sort_by_cached_key(|s| (!s.runs, s.title.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn there_are_some() {
        let all = super::list();
        assert!(all.len() > 20);
        assert!(all[0].runs && all[0].pid != 0 && !all[0].title.is_empty());
        let first_off = all.iter().position(|s| !s.runs).unwrap();
        assert!(all[first_off..].iter().all(|s| !s.runs), "those that run come first");
    }
}
