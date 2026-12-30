//! Notepad in the style of MyShell. Its upper and lower part are made with the toolkit of Explorer's toolbar, and in
//! between lies an older field for the text, which has a colour of its own. Whoever chose light colours in Notepad keeps them.
use crate::rooms::BLACK;
use crate::toolbar::{self, Change, Handle};
use crate::{class, say};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{DefSubclassProc, GetWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

const GONE: &[Change] = &[("Opacity", "0")];
const BOLD: &[Change] = &[("FontWeight", "SemiBold")];
pub fn shape(kind: &str, name: &str, up: &str) -> &'static [Change] {
    match (kind, name) {
        // As in File Explorer the tab that is open floats.
        ("Grid", "TabContainer") => &[("^CornerRadius", "12")],
        ("Path", "LeftRadiusRenderArc" | "RightRadiusRenderArc" | "LeftRadiusRenderTriangle" | "RightRadiusRenderTriangle") => GONE,
        ("Border", "BottomBorderLine" | "LeftBottomBorderLine" | "RightBottomBorderLine" | "TabSeparator") => GONE,
        ("Rectangle", "") if up.starts_with(" < Grid#RootContainer < MainMenuBar#") => GONE,
        ("Rectangle", "SeparatorRect") => &[("Opacity", "0.4")],
        ("Button" | "ToggleButton" | "DropDownButton", _) => &[("CornerRadius", "12")],
        ("Border", "Background") if up.starts_with(" < Grid#ContentRoot < MenuBarItem#") => &[("CornerRadius", "12")],
        ("TextBlock", "") if up.contains(" < TabsBarItem#") || up.contains(" < MenuBarItem#") => BOLD,
        _ => &[],
    }
}
/// The parts that paint what is behind everything.
pub fn ground(kind: &str, name: &str, up: &str) -> bool {
    let within = |s: &str| up.starts_with(s);
    kind == "Grid"
        && match name {
            "RootContainer" => within(" < MainMenuBar#"),
            "TabContainerGrid" => true,
            "RootGrid" => within(" < Grid# < StatusBar#"),
            _ => within(" < StatusBar#"),
        }
}

/// With their threads: every window of Notepad may have its own.
static GROUNDS: Mutex<Vec<(Handle, String, u32)>> = Mutex::new(vec![]);
static LIGHT: AtomicBool = AtomicBool::new(false);
/// The colour of the field for the text, 0x00BBGGRR, the same as `BLACK`.
const FIELD: isize = 0x0010_0c0b;
const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
const TURNED: u32 = WM_APP + 0x3d79;
const AGAIN: usize = 0x6d7a;

/// One of those is there. It is painted at once, or the old colour would be seen.
pub unsafe fn paint(of: Handle, whole: &str) {
    if toolbar::light(of) == Some(true) {
        LIGHT.store(true, Relaxed);
    }
    if let Ok(mut g) = GROUNDS.try_lock() {
        g.push((of, whole.to_string(), GetCurrentThreadId()));
    }
    if !LIGHT.load(Relaxed) {
        toolbar::change(of, whole, "Background", BLACK, |_| true);
    }
}
pub fn gone(h: Handle) {
    if let Ok(mut g) = GROUNDS.try_lock() {
        g.retain(|g| g.0 != h);
    }
}
/// MyShell asks for it, on the thread of the window.
pub unsafe fn begin(h: HWND) {
    if class(h) != "Notepad" || GetWindowSubclass(h, Some(watch), 2, None).as_bool() {
        return;
    }
    let mut dark = TRUE;
    let _ = DwmGetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &mut dark as *mut _ as _, 4);
    LIGHT.store(!dark.as_bool(), Relaxed);
    let _ = SetWindowSubclass(h, Some(watch), 2, 0);
    ground_of(h);
    if !toolbar::enter() {
        // It is asked before its toolkit is there.
        SetTimer(Some(h), AGAIN, 5, None);
    }
    static LISTENS: AtomicBool = AtomicBool::new(false);
    let (first, id) = (!LISTENS.swap(true, Relaxed), h.0 as isize);
    let _ = std::thread::Builder::new().spawn(move || {
        if first {
            listen();
        } else {
            fields(HWND(id as _));
        }
    });
}
/// What is behind the tabs is painted by Windows, in the colours of the wallpaper.
unsafe fn ground_of(h: HWND) {
    let light = LIGHT.load(Relaxed);
    let v = if light { DWMSBT_AUTO } else { DWMSBT_NONE };
    let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &v as *const _ as _, 4);
}
unsafe extern "system" fn watch(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_TIMER if w.0 == AGAIN => {
            if toolbar::enter() {
                let _ = KillTimer(Some(h), AGAIN);
            }
            return LRESULT(0);
        }
        TURNED => {
            let light = w.0 == 1;
            if LIGHT.swap(light, Relaxed) != light {
                say!("light {light}");
                ground_of(h);
                let all = GROUNDS.try_lock().map(|g| g.clone()).unwrap_or_default();
                for (g, whole, _) in all.into_iter().filter(|g| g.2 == GetCurrentThreadId()) {
                    if light {
                        toolbar::forget(g, &whole, "Background");
                    } else {
                        toolbar::change(g, &whole, "Background", BLACK, |_| true);
                    }
                }
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}

/// Fields for the text come and go with the tabs, on other threads.
fn listen() {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
        if object == OBJID_WINDOW.0 {
            fields(h);
        }
    }
    unsafe {
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(hook), std::process::id(), 0, WINEVENT_OUTOFCONTEXT);
        unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
            let mut p = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            if p == std::process::id() && class(h) == "Notepad" {
                fields(h);
            }
            TRUE
        }
        let _ = EnumWindows(Some(each), LPARAM(0));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
}
unsafe fn fields(h: HWND) {
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        field(h);
        TRUE
    }
    field(h);
    let _ = EnumChildWindows(Some(h), Some(each), LPARAM(0));
}
/// Black, unless it is light: then its letters are dark.
unsafe fn field(h: HWND) {
    if class(h) != "RichEditD2DPT" {
        return;
    }
    let set = |v: isize| {
        let mut was = 0;
        let ok = SendMessageTimeoutW(h, EM_SETBKGNDCOLOR, WPARAM(0), LPARAM(v), SMTO_ABORTIFHUNG, 500, Some(&mut was));
        (ok.0 != 0).then_some(was as isize)
    };
    let Some(was) = set(FIELD) else { return };
    let light = bright(was);
    if light {
        set(was);
    }
    say!("field {h:?} was {was:x}");
    let _ = PostMessageW(Some(GetAncestor(h, GA_ROOT)), TURNED, WPARAM(light as usize), LPARAM(0));
}
fn bright(c: isize) -> bool {
    (c & 0xff) + (c >> 8 & 0xff) + (c >> 16 & 0xff) > 384
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_colours_are_told_from_dark_ones() {
        assert!(bright(0x00ff_ffff) && bright(0x00f3_f3f3));
        assert!(!bright(0x0027_2727) && !bright(FIELD));
        assert_eq!(format!("#FF{:02X}{:02X}{:02X}", FIELD & 0xff, FIELD >> 8 & 0xff, FIELD >> 16 & 0xff), BLACK);
        assert!(ground("Grid", "RootGrid", " < Grid# < StatusBar# < Border#") && !ground("Grid", "RootGrid", " < DropDownButton#"));
    }
}
