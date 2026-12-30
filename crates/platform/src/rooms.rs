//! Brings the library of `crates/pane` into the Settings of Windows, the way developer tools reach the parts of a window.
use crate::util;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The same as in `crates/pane/src/toolbar.rs`.
const ID: GUID = GUID::from_u128(0x5d3c1f0a_7b52_4c1e_9a44_2f8e6b1d9c37);

/// Programs whose windows lie in a frame of Windows, and whether there is a frame that is still waiting for one.
pub fn framed() -> (Vec<u32>, bool) {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let mut n = [0u16; 32];
        let c = GetClassNameW(h, &mut n) as usize;
        if n.get(..c) == Some(w!("ApplicationFrameWindow").as_wide()) && IsWindowVisible(h).as_bool() {
            let out = &mut *(l.0 as *mut (Vec<u32>, bool));
            // Explorer keeps one that nobody ever sees.
            let (mut p, mut shell) = (0, 0);
            GetWindowThreadProcessId(h, Some(&mut p));
            GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell));
            if p == shell {
                return TRUE;
            }
            match FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                Ok(k) => {
                    let mut p = 0;
                    GetWindowThreadProcessId(k, Some(&mut p));
                    if p != 0 && !out.0.contains(&p) {
                        out.0.push(p);
                    }
                }
                Err(_) => out.1 = true,
            }
        }
        TRUE
    }
    let mut out = (vec![], false);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out
}
/// The Settings of Windows, also if they have no window yet.
pub fn running() -> Vec<u32> {
    let mut out = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("SystemSettings.exe") {
                out.push(e.th32ProcessID);
            }
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}
/// Whether this program is the Settings of Windows.
pub fn is(pid: u32) -> bool {
    util::process_path(pid).is_some_and(|p| util::file_stem(&p).eq_ignore_ascii_case("SystemSettings"))
}
/// Ask the Settings to load the library. They cannot be asked before their window is made, so this waits a little.
pub fn dress(pid: u32, dll: &Path) -> Result<()> {
    type Start = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;
    unsafe {
        let lib = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let r = (|| {
            let f: Start = std::mem::transmute(GetProcAddress(lib, s!("InitializeXamlDiagnosticsEx")).ok_or_else(Error::from_thread)?);
            let dll = HSTRING::from(dll.as_os_str());
            let since = Instant::now();
            loop {
                // Which of the doors is open is not known; other tools may have taken the first ones.
                for i in 1..=8 {
                    let door = HSTRING::from(format!("VisualDiagConnection{i}"));
                    let r = f(PCWSTR(door.as_ptr()), pid, w!(""), PCWSTR(dll.as_ptr()), ID, PCWSTR::null());
                    if r != ERROR_NOT_FOUND.to_hresult() {
                        return r.ok();
                    }
                }
                if since.elapsed() > Duration::from_secs(8) {
                    return Err(ERROR_NOT_FOUND.to_hresult().into());
                }
                std::thread::sleep(Duration::from_millis(4));
            }
        })();
        let _ = FreeLibrary(lib);
        r
    }
}
