//! The font of MyShell for other programs. File Explorer can only write in fonts that Windows knows, so Windows is lent
//! ours while the program runs. Nothing is written into its list of fonts: it is gone when the user signs out at the latest.
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const FILE: &str = "Inter.ttf";

/// Lend Windows this font.
pub fn lend(dir: &Path, font: &[u8]) -> std::result::Result<(), String> {
    let f = dir.join(FILE);
    // It may be in use, so it is only written when it has to be.
    if std::fs::metadata(&f).map_or(0, |m| m.len()) != font.len() as u64 {
        smooth_core::store::write_atomic(&f, font).map_err(|e| e.to_string())?;
    }
    let name = HSTRING::from(f.as_os_str());
    // Still there if the program ended without taking it back.
    back(&name);
    if unsafe { AddFontResourceW(&name) } == 0 {
        return Err("Windows did not take the font".into());
    }
    tell();
    Ok(())
}
/// Take it back, if Windows has it.
pub fn take_back(dir: &Path) {
    let f = dir.join(FILE);
    if f.exists() && back(&HSTRING::from(f.as_os_str())) {
        tell();
    }
}
/// As often as it was lent.
fn back(name: &HSTRING) -> bool {
    (0..20).take_while(|_| unsafe { RemoveFontResourceW(name) }.as_bool()).count() > 0
}
fn tell() {
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), WM_FONTCHANGE, WPARAM(0), LPARAM(0)) };
}
