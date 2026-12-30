//! Other programs of Windows in the style of MyShell. They are made with the toolkit of Explorer's toolbar, and at the very
//! bottom of each window lies a part that has no colour, so the wallpaper shines through. That one becomes black.
//! Whoever chose light colours in a program keeps them.
use crate::rooms::BLACK;
use crate::toolbar::{self, Change, Handle};
use std::cell::Cell;
use std::sync::Mutex;
use windows::core::BOOL;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{DefSubclassProc, GetWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Timers of the window: until its toolkit is there, and to see whether its colours are light now.
const AGAIN: usize = 0x6d7b;
const LOOK: usize = 0x6d7c;

const BOLD: &[Change] = &[("FontWeight", "SemiBold")];
const ROUND: &[Change] = &[("CornerRadius", "12")];
pub fn shape(kind: &str, name: &str, up: &str) -> &'static [Change] {
    match (kind, name) {
        ("Grid", "TabContainer") => &[("^CornerRadius", "12")],
        ("Path", "LeftRadiusRenderArc" | "RightRadiusRenderArc" | "LeftRadiusRenderTriangle" | "RightRadiusRenderTriangle") => &[("Opacity", "0")],
        ("Button" | "ToggleButton" | "DropDownButton" | "SplitButton" | "ComboBox", _) => ROUND,
        ("Border", "AppBarButtonInnerBorder") => ROUND,
        ("Border", "Background") if up.starts_with(" < Grid#ContentRoot < MenuBarItem#") => ROUND,
        ("TextBlock", _) if up.contains(" < MenuBarItem#") || up.contains(" < TabViewItem#") => BOLD,
        _ => &[],
    }
}
/// What is behind everything, and bars that would hide it.
pub fn ground(kind: &str, name: &str, up: &str) -> bool {
    match kind {
        // Around the picture in the Snipping Tool.
        "Grid" if name == "CanvasRootGrid" => true,
        "Border" => up == " < ScrollContentPresenter# < RootScrollViewer# < DesktopWindowXamlSource#",
        "Grid" => up.starts_with(" < TitlebarControl#"),
        "TitlebarControl" => true,
        _ => false,
    }
}

thread_local! {
    static TRIES: Cell<u32> = const { Cell::new(0) };
    /// So many more looks follow soon.
    static SOON: Cell<u32> = const { Cell::new(0) };
}
struct Ground {
    of: Handle,
    whole: String,
    thread: u32,
    black: bool,
}
static GROUNDS: Mutex<Vec<Ground>> = Mutex::new(vec![]);

/// Black, as long as the program is dark.
unsafe fn colour(g: &mut Ground) {
    let Some(light) = toolbar::light(g.of) else { return };
    let black = !light;
    // The Terminal gives its bar another colour whenever it comes to the front.
    let ours = || toolbar::now(g.of, "Background").and_then(|b| b.parse().ok()).and_then(|b| toolbar::now(b, "Color")).is_some_and(|c| c.eq_ignore_ascii_case(BLACK));
    if black != g.black || black && !ours() {
        g.black = black;
        if black {
            toolbar::change(g.of, &g.whole, "Background", BLACK, |_| true);
        } else {
            toolbar::forget(g.of, &g.whole, "Background");
        }
    }
}
pub unsafe fn paint(of: Handle, whole: &str) {
    let mut g = Ground { of, whole: whole.to_string(), thread: GetCurrentThreadId(), black: false };
    colour(&mut g);
    if let Ok(mut all) = GROUNDS.try_lock() {
        all.push(g);
    }
}
pub fn gone(h: Handle) {
    if let Ok(mut all) = GROUNDS.try_lock() {
        all.retain(|g| g.of != h);
    }
}

/// MyShell asks for it, on the thread of the window.
pub unsafe fn begin(h: HWND) {
    if GetWindowSubclass(h, Some(watch), 3, None).as_bool() {
        return;
    }
    let _ = SetWindowSubclass(h, Some(watch), 3, 0);
    toolbar::enter();
    // It is asked before its toolkit is there, and some even say yes then and forget it.
    TRIES.set(0);
    SetTimer(Some(h), AGAIN, 5, None);
    soon(h);
    wallpaper(h);
}
/// Windows itself paints the wallpaper behind some of them. Not behind dark ones, but Paint keeps it: around its picture
/// is a hole, and one would look through the whole window.
unsafe fn wallpaper(h: HWND) {
    let mut dark = BOOL(0);
    let _ = DwmGetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &mut dark as *mut _ as _, 4);
    if dark.as_bool() && crate::class(h) != "MSPaintApp" {
        let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_NONE as *const _ as _, 4);
    }
}
unsafe fn soon(h: HWND) {
    SOON.set(50);
    SetTimer(Some(h), LOOK, 25, None);
}
unsafe extern "system" fn watch(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_TIMER if w.0 == AGAIN => {
            let n = TRIES.with(|t| t.replace(t.get() + 1));
            if crate::rooms::begun() || n > 2000 {
                let _ = KillTimer(Some(h), AGAIN);
            } else if toolbar::enter() && n % 100 == 99 {
                // It said yes long ago, and nobody came.
                toolbar::not_yet();
            }
            return LRESULT(0);
        }
        WM_ACTIVATE => soon(h),
        WM_TIMER if w.0 == LOOK => {
            let n = SOON.get();
            SOON.set(n.saturating_sub(1));
            if n == 1 {
                SetTimer(Some(h), LOOK, 1000, None);
            }
            if n > 0 || GetForegroundWindow() == h {
                let me = GetCurrentThreadId();
                // Nothing is asked while it is held, or a part that goes meanwhile would wait.
                let mut mine: Vec<Ground> = match GROUNDS.try_lock() {
                    Ok(mut all) => {
                        let (mine, others) = std::mem::take(&mut *all).into_iter().partition(|g| g.thread == me);
                        *all = others;
                        mine
                    }
                    Err(_) => return LRESULT(0),
                };
                wallpaper(h);
                mine.iter_mut().for_each(|g| colour(g));
                if let Ok(mut all) = GROUNDS.lock() {
                    all.append(&mut mine);
                }
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_bottom_of_a_window_is_painted() {
        assert!(ground("Border", "", " < ScrollContentPresenter# < RootScrollViewer# < DesktopWindowXamlSource#"));
        assert!(!ground("Border", "", " < Grid# < Border# < ScrollContentPresenter# < RootScrollViewer# < DesktopWindowXamlSource#"));
        assert!(!ground("Grid", "RootGrid", " < TermControl# < Border#"));
    }
}
