//! Brings the library of `crates/pane` into the Settings of Windows, the way developer tools reach the parts of a window.
use crate::util;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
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
/// Whether the Settings of Windows are in this frame.
pub fn framed_in(h: isize) -> bool {
    unsafe {
        let Ok(c) = FindWindowExW(Some(HWND(h as _)), None, w!("Windows.UI.Core.CoreWindow"), None) else { return false };
        let mut p = 0;
        GetWindowThreadProcessId(c, Some(&mut p));
        is(p)
    }
}
/// The classes of their windows, and the programs these belong to. Other programs use some of these classes as well. The
/// same list is in `crates/pane/src/rooms.rs`.
const APPS: &[(&str, &str)] =
    &[("Notepad", "Notepad"), ("MSPaintApp", "mspaint"), ("XamlWindow", "SnippingTool"), ("CASCADIA_HOSTING_WINDOW_CLASS", "WindowsTerminal"), ("WinUIDesktopWin32WindowClass", "Photos")];
/// Whether this program with a window of this class is one of them, and comes from the Store of Windows.
fn among(class: &str, path: &str) -> bool {
    let stem = util::file_stem(path);
    path.to_ascii_lowercase().contains("\\windowsapps\\microsoft.") && APPS.iter().any(|(c, p)| *c == class && stem.eq_ignore_ascii_case(p))
}
/// Old programs of Windows that know only light colours. The same list is in `crates/pane/src/classic.rs`. Explorer and
/// the program for small tools have many windows; only their boxes with tabs are meant.
const OLD: &[&str] = &["charmap", "winver", "dxdiag"];
const BOXES: &[&str] = &["explorer", "rundll32"];
fn old(path: &str, windows: &str, tabs: bool) -> bool {
    let (path, windows) = (path.to_ascii_lowercase(), windows.to_ascii_lowercase());
    let Some(rest) = path.strip_prefix(&windows).filter(|_| !windows.is_empty()) else { return false };
    let stem = util::file_stem(&path).to_ascii_lowercase();
    matches!(rest.rfind('\\'), Some(0 | 9)) && (OLD.contains(&stem.as_str()) || tabs && BOXES.contains(&stem.as_str()))
}
/// Their windows.
pub fn olds() -> Vec<isize> {
    let windows = std::env::var("SystemRoot").unwrap_or_default();
    let (mut all, mut last) = (vec![], None);
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("#32770"), None) } {
        last = Some(h);
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        let tabs = unsafe { FindWindowExW(Some(h), None, w!("SysTabControl32"), None) }.is_ok();
        if util::process_path(p).is_some_and(|p| old(&p, &windows, tabs)) {
            all.push(h.0 as isize);
        }
    }
    all
}
/// All windows of Notepad, Paint and the like, also those that are not seen yet.
pub fn apps() -> Vec<isize> {
    let mut all = vec![];
    for (c, _) in APPS {
        let (name, mut last) = (HSTRING::from(*c), None);
        while let Ok(h) = unsafe { FindWindowExW(None, last, &name, None) } {
            let mut p = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
            if util::process_path(p).is_some_and(|p| among(c, &p)) {
                all.push(h.0 as isize);
            }
            last = Some(h);
        }
    }
    all
}
/// Whether this is one, and whether it is dark. It tells Windows, which has to paint a shadow around it.
pub fn notepad(h: isize) -> Option<bool> {
    unsafe {
        let mut n = [0u16; 16];
        let c = GetClassNameW(HWND(h as _), &mut n) as usize;
        if n.get(..c) != Some(w!("Notepad").as_wide()) {
            return None;
        }
        let mut dark = BOOL(0);
        let _ = DwmGetWindowAttribute(HWND(h as _), DWMWA_USE_IMMERSIVE_DARK_MODE, &mut dark as *mut _ as _, 4);
        Some(dark.as_bool())
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_programs_of_windows_are_dressed() {
        let store = r"C:\Program Files\WindowsApps\Microsoft.Windows.Photos_2026.1_x64__8wekyb3d8bbwe\Photos.exe";
        assert!(among("WinUIDesktopWin32WindowClass", store));
        // Another program with the same toolkit, one that only has the name, and another window of a right one.
        assert!(!among("WinUIDesktopWin32WindowClass", r"C:\Program Files\WindowsApps\Else.Bank_1.0_x64__abc\Bank.exe"));
        assert!(!among("WinUIDesktopWin32WindowClass", r"C:\Games\Photos.exe"));
        assert!(!among("Notepad", store));
    }
    #[test]
    fn of_explorer_only_boxes_with_tabs_are_meant() {
        let w = r"C:\Windows";
        assert!(old(r"C:\WINDOWS\explorer.exe", w, true) && !old(r"C:\WINDOWS\explorer.exe", w, false));
        assert!(old(r"C:\Windows\System32\charmap.exe", w, false) && old(r"C:\Windows\System32\rundll32.exe", w, true));
        assert!(!old(r"C:\Windows\System32\CredentialUIBroker.exe", w, true) && !old(r"C:\Tools\charmap.exe", w, false));
        assert!(!old(r"C:\Windows\Temp\x\charmap.exe", w, false) && !old(r"C:\x\charmap.exe", "", false));
    }
    /// Wants the number of a program in `MYSHELL_PID` and the library in `MYSHELL_DLL`.
    #[test]
    #[ignore]
    fn dress_a_program() {
        let dll = std::env::var("MYSHELL_DLL").unwrap();
        println!("dressed: {:?}", dress(std::env::var("MYSHELL_PID").unwrap().parse().unwrap(), Path::new(&dll)));
    }
}
