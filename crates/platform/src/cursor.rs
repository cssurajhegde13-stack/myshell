//! The mouse pointer in all programs. Windows lets its pointers be replaced until it is told to read its own settings
//! again, so nothing of the user's is written over, and signing out is enough to have the usual ones back.
use crate::util::{data_dir, reg_u32};
use smooth_core::color::Color;
use smooth_core::config::Cursor;
use smooth_core::cursors::{self, Role};
use std::path::PathBuf;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;

/// There while pointers are replaced, for whoever has to clean up after a crash.
fn note() -> PathBuf {
    data_dir().join("cursor.txt")
}
fn id(r: Role) -> SYSTEM_CURSOR_ID {
    match r {
        Role::Arrow => OCR_NORMAL,
        Role::Hand => OCR_HAND,
        Role::Text => OCR_IBEAM,
        Role::Wait => OCR_WAIT,
        Role::Starting => OCR_APPSTARTING,
        Role::Cross => OCR_CROSS,
        Role::Up => OCR_UP,
        // OCR_HELP has no name here.
        Role::Help => SYSTEM_CURSOR_ID(32651),
        Role::No => OCR_NO,
        Role::SizeAll => OCR_SIZEALL,
        Role::SizeWe => OCR_SIZEWE,
        Role::SizeNs => OCR_SIZENS,
        Role::SizeNwse => OCR_SIZENWSE,
        Role::SizeNesw => OCR_SIZENESW,
    }
}
/// As large as the user has made the pointer in Windows.
pub fn size() -> u32 {
    let base = reg_u32(HKEY_CURRENT_USER, r"Control Panel\Cursors", "CursorBaseSize").filter(|n| (16..=256).contains(n)).unwrap_or(32);
    (base * unsafe { GetDpiForSystem() }.max(96) / 96).min(256)
}

/// One at a time, and what was asked for last wins.
static TURN: Mutex<()> = Mutex::new(());

/// Replace the pointers. Takes a moment, so not on the thread of the interface.
pub fn set(style: Cursor, accent: Color, size: u32) -> std::result::Result<(), String> {
    if style == Cursor::Windows {
        restore();
        return Ok(());
    }
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    smooth_core::store::write_atomic(&note(), b"").map_err(|e| e.to_string())?;
    for r in cursors::ROLES {
        let (kind, bytes) = cursors::file(style, r, accent, size);
        // Only from a file does Windows read one that moves.
        let f = data_dir().join(format!("cursor.{kind}"));
        std::fs::write(&f, bytes).map_err(|e| e.to_string())?;
        let done = unsafe { LoadImageW(None, &HSTRING::from(f.as_os_str()), IMAGE_CURSOR, size as i32, size as i32, LR_LOADFROMFILE).and_then(|h| SetSystemCursor(HCURSOR(h.0), id(r))) };
        let _ = std::fs::remove_file(&f);
        done.map_err(|e| format!("{r:?}: {}", e.message()))?;
    }
    Ok(())
}
/// The user's own pointers again, if they were replaced.
pub fn restore() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    if note().exists() && unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, None, Default::default()) }.is_ok() {
        let _ = std::fs::remove_file(note());
    }
}
