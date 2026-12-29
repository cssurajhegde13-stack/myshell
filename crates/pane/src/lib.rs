//! The only part of the project that runs inside another program: File Explorer has no setting for a clear background,
//! so its windows have to be painted differently. MyShell brings this library into Explorer when the user has switched it on.
//!
//! How text and backgrounds get their transparency, and how the toolbar is reached, was learnt from the Windows 11 File
//! Explorer Styler by m417z and Translucent Windows by Undisputed00x (github.com/ramensoftware/windhawk-mods; the first is GPL-3.0).
//!
//! Rules here: never panic, never wait for anybody, and hand everything that is not understood to Windows unchanged.
#![allow(clippy::missing_safety_doc, non_snake_case)]
mod frame;
mod links;
mod paint;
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
        }
    }
    CallNextHookEx(None, code, w, l)
}

/// `look`: 0 takes the glass away; else the tint as 0xAABBGGRR, whose alpha is at least 1, bit 32 for frosted and bit 33 for liquid glass.
unsafe fn order(h: HWND, look: usize) {
    let mut name = [0u16; 32];
    let n = GetClassNameW(h, &mut name) as usize;
    let class = if cfg!(feature = "log") { w!("MyShellPaneTest") } else { w!("CabinetWClass") };
    if name.get(..n) != Some(class.as_wide()) {
        return;
    }
    if look != 0 {
        // From now on it stays loaded: its functions may be on the way at any time.
        let mut me = HMODULE::default();
        if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN, PCWSTR(order as *const () as *const u16), &mut me).is_err() {
            return;
        }
    }
    frame::set(h, look);
}
