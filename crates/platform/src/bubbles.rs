//! The bubble in which Windows tells how loud it is or how bright. The pill does that, and the keys for the volume never
//! reach Windows, but the ones for the brightness are no keys to anybody: Windows only says what has become of them. To
//! hide its bubble once it is there would be a flicker, so it is invisible all along. It tells other things too, that
//! aeroplane mode is on for example. Then it is let through.
use crate::asks::{give, take};
use crate::popups::veiled;
use crate::util::{hwnd, id};
use crate::wins::Change;
use crate::Post;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What Explorer puts its own surfaces in: the bubbles, but also Alt+Tab and Task View.
pub(crate) const CLASS: &str = "XamlExplorerHostIslandWindow";

/// Whether it is to be out of sight.
static WANTED: AtomicBool = AtomicBool::new(false);
/// The one that has something else to tell, for as long as it does.
static THROUGH: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum About {
    Light,
    Volume,
    Other,
}

/// Small enough for a bubble. The others cover the screen, or most of it.
fn bubble_size(r: RECT, screen: RECT) -> bool {
    let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
    let ((w, h), (sw, sh)) = (size(r), size(screen));
    w > 0 && h > 0 && w * 3 < sw && h * 6 < sh
}
pub(crate) fn small(h: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && bubble_size(r, m.rcMonitor)
    }
}
/// All windows of this kind, seen or not.
fn windows() -> Vec<HWND> {
    crate::menus::windows_of(w!("XamlExplorerHostIslandWindow"))
}

/// Keep it out of sight, or no longer. Explorer owns it and may hang, so nobody waits for it but a thread of its own.
pub fn keep(on: bool) {
    if WANTED.swap(on, SeqCst) != on {
        crate::util::thread("bubbles", move || {
            for h in windows() {
                match on {
                    true if small(h) => _ = take(h),
                    true => {}
                    false => give(h),
                }
            }
        });
    }
}
/// Such a window is being made: after Windows has started, with the first bubble. It gets its size before it is shown.
pub(crate) fn made(h: HWND) {
    const SOON: Duration = Duration::from_secs(2);
    if WANTED.load(SeqCst) {
        let (h, start) = (id(h), Instant::now());
        crate::util::thread("bubble made", move || unsafe {
            let h = hwnd(h);
            while IsWindow(Some(h)).as_bool() && start.elapsed() < SOON {
                if small(h) {
                    if WANTED.load(SeqCst) {
                        take(h);
                    }
                    return;
                }
                if IsWindowVisible(h).as_bool() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        });
    }
}
/// It is shown. From now on at the latest it is out of sight.
pub(crate) fn seen(h: HWND) {
    if WANTED.load(SeqCst) && THROUGH.load(SeqCst) != id(h) && !veiled(h) {
        let h = id(h);
        crate::util::thread("bubble seen", move || _ = take(hwnd(h)));
    }
}
/// It tells something that we do not, so it is to be seen. Out of sight again once it is gone.
pub fn through(h: isize) {
    if THROUGH.swap(h, SeqCst) == h {
        return;
    }
    crate::util::thread("bubble through", move || {
        give(hwnd(h));
        while there(h) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = THROUGH.compare_exchange(h, 0, SeqCst, SeqCst);
        if WANTED.load(SeqCst) {
            take(hwnd(h));
        }
    });
}
/// Put it back as it was. From any process.
pub(crate) fn restore() {
    WANTED.store(false, SeqCst);
    windows().into_iter().for_each(give);
}

/// Whether Windows shows it, in sight or not, and it is still what it was.
pub fn there(h: isize) -> bool {
    let h = hwnd(h);
    unsafe { IsWindowVisible(h).as_bool() && crate::wins::class(h) == CLASS && small(h) }
}
/// Away with it, if it is still what it was. Explorer shows it again by itself the next time, whether we are there or not.
pub fn hide(h: isize) {
    if there(h) {
        // Not waiting: if Explorer hangs, the bar must not hang with it.
        let _ = unsafe { ShowWindowAsync(hwnd(h), SW_HIDE) };
    }
}

/// By the names Windows gives its parts. The light under the keys has a slider with another name, and is not ours.
fn about(parts: &[String]) -> Option<About> {
    let has = |n: &str| parts.iter().any(|p| p.eq_ignore_ascii_case(n));
    // A window that has nothing in it yet is two parts all the same.
    match () {
        _ if has("brightnessSlider") => Some(About::Light),
        _ if has("volumeSlider") => Some(About::Volume),
        _ => (parts.len() > 2).then_some(About::Other),
    }
}
/// Find out what it is about. It tells what is in it the way it tells a screen reader, a moment after it came. What
/// cannot be found out is something else.
pub fn ask(h: isize, post: Post<Change>) {
    unsafe fn parts(ui: &IUIAutomation, h: HWND) -> Result<Vec<String>> {
        unsafe {
            // Its content is in a window inside a window inside it, and only that one tells.
            let inside = |w, class| FindWindowExW(Some(w), None, class, None);
            let inner = inside(inside(h, w!("Windows.UI.Composition.DesktopWindowContentBridge"))?, w!("Windows.UI.Input.InputSite.WindowClass"))?;
            let want = ui.CreateCacheRequest()?;
            want.AddProperty(UIA_AutomationIdPropertyId)?;
            let all = ui.ElementFromHandle(inner)?.FindAllBuildCache(TreeScope_Subtree, &ui.CreateTrueCondition()?, &want)?;
            Ok((0..all.Length()?.min(40)).filter_map(|i| all.GetElement(i).ok()?.CachedAutomationId().ok()).map(|n| n.to_string()).collect())
        }
    }
    crate::util::thread("bubble", move || {
        let find = || -> Option<About> {
            let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL) }.ok()?;
            if let Ok(a) = ui.cast::<IUIAutomation2>() {
                let _ = unsafe { a.SetConnectionTimeout(400) };
                let _ = unsafe { a.SetTransactionTimeout(400) };
            }
            let (start, mut last) = (Instant::now(), None);
            while start.elapsed() < Duration::from_millis(400) {
                let now = unsafe { parts(&ui, hwnd(h)) }.ok().and_then(|p| about(&p));
                // Something else may only be what was there before, so it has to say so twice.
                if now.is_some() && (now != Some(About::Other) || last == now) {
                    return now;
                }
                last = now;
                std::thread::sleep(Duration::from_millis(12));
            }
            None
        };
        let what = find().unwrap_or(About::Other);
        if there(h) {
            post(Change::About(h, what));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_it_tells() {
        let of = |p: &[&str]| about(&p.iter().map(|p| p.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["", "", "", "brightnessSlider"]), Some(About::Light));
        assert_eq!(of(&["", "", "", "volumeSlider"]), Some(About::Volume));
        assert_eq!(of(&["", "", "", "KeyboardBrightnessSlider"]), Some(About::Other), "the light under the keys");
        assert_eq!(of(&["", "", ""]), Some(About::Other), "aeroplane mode");
        assert_eq!((of(&[]), of(&["", ""])), (None, None), "nothing in it yet");
    }
    #[test]
    fn a_bubble_is_small() {
        let screen = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(bubble_size(RECT { left: 2734, top: 960, right: 3026, bottom: 1037 }, screen));
        assert!(!bubble_size(screen, screen), "Task View");
        assert!(!bubble_size(RECT { left: 2200, top: 300, right: 3500, bottom: 700 }, screen), "Alt+Tab");
        assert!(!bubble_size(RECT::default(), screen));
    }
}
