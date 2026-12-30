//! The only part of the project that runs inside another program: File Explorer has no setting for a clear background,
//! so its windows have to be painted differently. MyShell brings this library into Explorer when the user has switched it on.
//!
//! How text and backgrounds get their transparency, and how the toolbar is reached, was learnt from the Windows 11 File
//! Explorer Styler by m417z and Translucent Windows by Undisputed00x (github.com/ramensoftware/windhawk-mods; the first is GPL-3.0).
//!
//! Rules here: never panic, never wait for anybody, and hand everything that is not understood to Windows unchanged.
#![allow(clippy::missing_safety_doc, non_snake_case)]
mod apps;
mod classic;
mod frame;
mod letters;
mod links;
mod menu;
mod notepad;
mod paint;
mod rooms;
mod shine;
mod toolbar;
mod under;

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static SELF: AtomicIsize = AtomicIsize::new(0);

#[macro_export]
macro_rules! say {
    ($($t:tt)*) => { if cfg!(feature = "log") { $crate::write(&format!($($t)*)) } };
}
/// How long this takes, for development.
pub fn timed<T>(what: &str, f: impl FnOnce() -> T) -> T {
    if !cfg!(feature = "times") {
        return f();
    }
    use std::io::Write;
    static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let (zero, t) = (*FIRST.get_or_init(std::time::Instant::now), std::time::Instant::now());
    let r = f();
    let took = t.elapsed();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("myshell-pane-times.log")) {
        let _ = writeln!(f, "{} {:?} at {} took {:.3} {what}", std::process::id(), std::thread::current().id(), (t - zero).as_millis(), took.as_secs_f32() * 1000.0);
    }
    r
}
pub fn write(s: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("myshell-pane.log")) {
        let _ = writeln!(f, "{} {s}", std::process::id());
    }
}

#[no_mangle]
extern "system" fn DllMain(module: HMODULE, reason: u32, _: *mut c_void) -> BOOL {
    if reason == 1 {
        SELF.store(module.0 as isize, Relaxed);
        unsafe {
            let _ = DisableThreadLibraryCalls(module);
        }
    }
    TRUE
}

/// Windows calls this on the thread of the folder window. MyShell then sends the message that says what to do.
#[no_mangle]
unsafe extern "system" fn pane_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        if let Some(m) = (l.0 as *const CWPSTRUCT).as_ref() {
            if m.message >= 0xc000 && m.message == RegisterWindowMessageW(w!("MyShellPane")) {
                order(m.hwnd, m.wParam.0);
            }
            if cfg!(any(feature = "log", feature = "times")) && m.message >= 0xc000 && m.message == RegisterWindowMessageW(w!("MyShellParts")) && stay() {
                frame::letters(m.wParam.0 >> 34 & 1 == 1);
                toolbar::begin();
            }
            if m.message >= 0xc000 && m.message == RegisterWindowMessageW(w!("MyShellRoom")) && stay() {
                match rooms::which() {
                    Some(rooms::Room::Notepad) => notepad::begin(m.hwnd),
                    Some(rooms::Room::App) => apps::begin(m.hwnd),
                    _ if classic::here() => classic::begin(m.hwnd),
                    _ => {}
                }
            }
            if m.message >= 0xc000 && m.message == RegisterWindowMessageW(w!("MyShellMenus")) && stay() {
                menu::listen(m.hwnd, m.wParam.0 as isize);
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}

/// `look`: 0 takes the glass away; else the tint as 0xAABBGGRR, whose alpha is at least 1, bit 32 for frosted, bit 33 for liquid glass, and bit 34 for the letters
/// of MyShell.
unsafe fn order(h: HWND, look: usize) {
    if look != 0 && !stay() {
        return;
    }
    if folder(h) {
        frame::set(h, look);
    } else if desktop(h) {
        frame::next(look);
    }
}
pub fn class(h: HWND) -> String {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    String::from_utf16_lossy(name.get(..n).unwrap_or(&[]))
}
/// A folder window.
pub fn folder(h: HWND) -> bool {
    class(h) == if cfg!(feature = "log") { "MyShellPaneTest" } else { "CabinetWClass" }
}
/// The desktop never becomes glass, but the folders that are opened from it belong to the same Explorer.
fn desktop(h: HWND) -> bool {
    matches!(class(h).as_str(), "Progman" | "WorkerW")
}
/// From now on it stays loaded: its functions may be on the way at any time.
unsafe fn stay() -> bool {
    let mut me = HMODULE::default();
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, PCWSTR(order as *const () as *const u16), &mut me).is_ok()
}
