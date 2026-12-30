//! A folder window as a whole: what lies behind everything that is painted.
use crate::{links, paint, say, shine, timed, toolbar, under};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The windows made of glass, and their tint.
static GLASS: Mutex<Option<HashMap<isize, usize>>> = Mutex::new(None);

pub fn look(h: HWND) -> Option<usize> {
    GLASS.lock().ok()?.as_ref()?.get(&(h.0 as isize)).copied()
}

#[repr(C)]
struct Attribute {
    which: u32,
    data: *mut c_void,
    size: usize,
}
type Set = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
const ACCENT: u32 = 19;
/// It is not in the documentation, so it is looked for.
unsafe fn composition() -> Option<Set> {
    let f = GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, s!("SetWindowCompositionAttribute"))?;
    Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(f))
}
/// 0 is nothing, and 2 a colour, 0xAABBGGRR.
fn accent(h: HWND, state: u32, colour: u32) {
    // What to do, how, with which colour, and an animation nobody knows. Without the 2 it is the colour chosen in Windows.
    let mut policy = [state, if state == 2 { 2 } else { 0 }, colour, 0];
    let mut a = Attribute { which: ACCENT, data: policy.as_mut_ptr() as _, size: size_of_val(&policy) };
    unsafe {
        if let Some(f) = composition() {
            let _ = f(h, &mut a);
        }
    }
}

thread_local! {
    /// New windows made of glass whose files are not there yet: when they were first seen on the screen.
    static WAIT: RefCell<HashMap<isize, Option<Instant>>> = RefCell::new(HashMap::new());
}
/// What windows that open later are to look like, or 0. Known here, so they are glass before anybody sees them.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// The timer of a new window, and the number under which one is heard that is not there yet.
const READY: usize = 0x6d79;
const EARLY: usize = 3;
/// A window without files in it, like Home, does not tell when it is painted.
const LONGEST: Duration = Duration::from_millis(300);
/// Before this the list of files may not even have been made.
const SHORTEST: Duration = Duration::from_millis(100);

/// Whether the files are painted. Where nothing is painted yet, glass is a hole.
unsafe fn painted(h: HWND) -> bool {
    unsafe extern "system" fn each(c: HWND, l: LPARAM) -> BOOL {
        let mut n = [0u16; 32];
        let k = GetClassNameW(c, &mut n) as usize;
        let files = n.get(..k) == Some(w!("SHELLDLL_DefView").as_wide()) && IsWindowVisible(c).as_bool();
        if files {
            let inner = GetWindow(c, GW_CHILD).unwrap_or(c);
            *(l.0 as *mut bool) = !GetUpdateRect(inner, None, false).as_bool();
        }
        BOOL::from(!files)
    }
    let mut yes = false;
    let _ = EnumChildWindows(Some(h), Some(each), LPARAM(&mut yes as *mut _ as isize));
    yes
}
/// Something this dark lies behind all of the window. Windows sees to it at once, however busy Explorer is.
fn cover(h: HWND, tint: u8) {
    accent(h, 2, (tint as u32) << 24);
}
/// The contents are there, so that goes away, softly. While a window opens its thread has too much to do for that.
fn uncover(h: HWND) {
    let id = h.0 as isize;
    let away = std::thread::Builder::new().spawn(move || {
        let (h, start) = (HWND(id as _), Instant::now());
        while let Some(look) = look(h) {
            let left = left(start.elapsed());
            cover(h, ((look >> 24) as u8 as f32 * left).round() as u8);
            if left == 0.0 || unsafe { DwmFlush() }.is_err() {
                break;
            }
        }
        accent(h, 0, 0);
    });
    if away.is_err() {
        accent(h, 0, 0);
    }
}
/// How much of it is left after this time.
fn left(since: Duration) -> f32 {
    let t = (since.as_secs_f32() / 0.26).min(1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}
/// Whether enough of a new window is there, `since` it is on the screen.
fn enough(painted: bool, since: Duration) -> bool {
    since >= LONGEST || painted && since >= SHORTEST
}
unsafe extern "system" fn ready(h: HWND, _: u32, _: usize, _: u32) {
    let Some(since) = WAIT.with(|w| w.try_borrow().ok()?.get(&(h.0 as isize)).copied()) else {
        let _ = KillTimer(Some(h), READY);
        return;
    };
    let Some(since) = since else {
        if under::visible(h.0 as isize) {
            WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.insert(h.0 as isize, Some(Instant::now()))).ok());
        }
        return;
    };
    if enough(painted(h), since.elapsed()) {
        let _ = KillTimer(Some(h), READY);
        WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.remove(&(h.0 as isize))).ok());
        toolbar::begin();
        let _ = shine::fit(h);
        uncover(h);
    }
}
/// How windows that open from now on look. Everything they need is made ready.
pub unsafe fn next(look: usize) {
    NEXT.store(look, Relaxed);
    letters(look >> 34 & 1 == 1);
    if look != 0 {
        paint::begin();
        link();
    } else if GLASS.lock().is_ok_and(|g| g.as_ref().is_none_or(|g| g.is_empty())) {
        unlink();
    }
}
/// Explorer is making this window.
unsafe fn born(h: HWND) {
    if NEXT.load(Relaxed) != 0 && look(h).is_none() && crate::folder(h) && !IsWindowVisible(h).as_bool() && GetWindowThreadProcessId(h, None) == GetCurrentThreadId() {
        let _ = SetWindowSubclass(h, Some(early), EARLY, 0);
    }
}
unsafe extern "system" fn early(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    let shows = m == WM_WINDOWPOSCHANGING && (l.0 as *const WINDOWPOS).as_ref().is_some_and(|p| p.flags.contains(SWP_SHOWWINDOW));
    if shows || m == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(h, Some(early), EARLY);
    }
    // If MyShell has ended without a word, nothing new is changed.
    if shows && look(h).is_none() && FindWindowW(w!("MyShellHost"), None).is_ok() {
        let look = NEXT.load(Relaxed);
        if look != 0 {
            timed("EARLY", || now(h, look));
        }
    }
    DefSubclassProc(h, m, w, l)
}
/// This window is to look like this from now on.
pub unsafe fn set(h: HWND, look: usize) {
    NEXT.store(look, Relaxed);
    letters(look >> 34 & 1 == 1);
    timed("ALL", || now(h, look));
}
unsafe fn now(h: HWND, look: usize) {
    let (first, last, was) = {
        let Ok(mut g) = GLASS.lock() else { return };
        let g = g.get_or_insert_default();
        // Windows that are gone.
        g.retain(|h, _| IsWindow(Some(HWND(*h as _))).as_bool());
        let none = g.is_empty();
        let was = if look == 0 { g.remove(&(h.0 as isize)) } else { g.insert(h.0 as isize, look) }.unwrap_or(0);
        if was == look {
            return;
        }
        (none, g.is_empty(), was)
    };
    if look != 0 && was != 0 {
        glass(h, look);
        let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        return;
    }
    say!("set {h:?} {look:x} first {first} last {last}");
    if look != 0 {
        if first {
            timed("paint begin", paint::begin);
        }
        timed("link", || link());
        timed("paint enter", || paint::enter(h));
        WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.insert(h.0 as isize, None)).ok());
        // Windows forgets what was painted when the ground is taken away. Without something as dark in its place there
        // would be a hole until all of it is painted again.
        // Where nothing is painted yet, glass is a hole as well.
        let dark = || cover(h, (look >> 24) as u8);
        dark();
        // What an open window shows has colours without depth. On glass they would be added to what is behind, a flash of
        // grey, so they give way to ours before there is any.
        if IsWindowVisible(h).as_bool() {
            let _ = timed("before", || RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW));
        }
        timed("glass", || glass(h, look));
        dark();
        let _ = timed("redraw", || RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW));
        if SetTimer(Some(h), READY, 15, Some(ready)) == 0 {
            accent(h, 0, 0);
        }
        timed("toolbar", || toolbar::begin());
    } else {
        paint::leave();
        WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.remove(&(h.0 as isize))).ok());
        if last {
            unlink();
        }
        plain(h);
    }
    toolbar::again(look != 0);
    if !IsWindowVisible(h).as_bool() {
        return;
    }
    // Explorer paints everything anew, and Windows looks at the frame again.
    let p = WINDOWPOS { hwnd: h, flags: SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE, ..Default::default() };
    timed("place", || SendMessageW(h, WM_WINDOWPOSCHANGED, None, Some(LPARAM(&p as *const _ as isize))));
    let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
}

/// Whether these windows are written in the letters of MyShell, which Windows has to know then.
pub static LETTERS: AtomicBool = AtomicBool::new(false);
pub fn letters(on: bool) {
    LETTERS.store(on, Relaxed);
}
fn frosted(look: usize) -> bool {
    look >> 32 & 1 == 1
}
fn liquid(look: usize) -> bool {
    look >> 33 & 1 == 1
}
unsafe fn glass(h: HWND, look: usize) {
    let tint = (look >> 24) as u8;
    paint::tint(tint);
    toolbar::tint(tint);
    let say = |what: DWMWINDOWATTRIBUTE, v: i32| {
        let _ = DwmSetWindowAttribute(h, what, &v as *const _ as _, 4);
    };
    let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
    // Frosted glass is what Windows puts behind its own menus: blurred, livelier, and never too bright for white letters.
    say(DWMWA_SYSTEMBACKDROP_TYPE, if frosted(look) { DWMSBT_TRANSIENTWINDOW.0 } else { DWMSBT_NONE.0 });
    say(DWMWA_USE_HOSTBACKDROPBRUSH, 1);
    say(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
    // Nor the thin line of Windows around it.
    say(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE as i32);
    // Without this the frame, which now is everywhere, would be seen instead of what is behind the window.
    let r = CreateRectRgn(0, 0, -1, -1);
    let _ = DwmEnableBlurBehindWindow(h, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: TRUE, hRgnBlur: r, ..Default::default() });
    let _ = DeleteObject(r.into());
    let _ = SetWindowSubclass(h, Some(watch), 1, 0);
    let r = timed("shine", || shine::put(h, tint, liquid(look)));
    if liquid(look) {
        timed("under", || under::put(h));
    } else {
        under::take(h);
    }
    say!("glass {look:x}: {r:?}");
    // Windows shows a plain colour in windows that are not in use, unless it is told that this one is.
    if IsWindowVisible(h).as_bool() {
        SendMessageW(h, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(-1)));
    }
}
unsafe fn plain(h: HWND) {
    under::take(h);
    shine::take(h);
    let _ = RemoveWindowSubclass(h, Some(watch), 1);
    let _ = DwmEnableBlurBehindWindow(h, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE, fEnable: FALSE, ..Default::default() });
    let _ = DwmExtendFrameIntoClientArea(h, &MARGINS::default());
    let (tabbed, on, corner) = (DWMSBT_TABBEDWINDOW, TRUE, DWMWCP_DEFAULT);
    let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &tabbed as *const _ as _, 4);
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
    let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
    let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &DWMWA_COLOR_DEFAULT as *const _ as _, 4);
    SendMessageW(h, WM_NCACTIVATE, Some(WPARAM((GetForegroundWindow() == h) as usize)), None);
    SendMessageW(h, WM_DWMCOMPOSITIONCHANGED, None, None);
}
/// Whether no other window of this program is made of glass.
fn last(h: HWND) -> bool {
    GLASS.lock().is_ok_and(|mut g| {
        g.get_or_insert_default().retain(|o, _| *o != h.0 as isize && unsafe { IsWindow(Some(HWND(*o as _))) }.as_bool());
        g.as_ref().is_none_or(|g| g.is_empty())
    })
}
/// Whether this is the Explorer that has the desktop, which never ends.
unsafe fn home() -> bool {
    let mut p = 0;
    FindWindowW(w!("Progman"), None).is_ok_and(|d| GetWindowThreadProcessId(d, Some(&mut p)) != 0) && p == std::process::id()
}
/// Listens to a window made of glass.
unsafe extern "system" fn watch(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_NCACTIVATE => return DefSubclassProc(h, m, WPARAM(1), l),
        WM_NCDESTROY => {
            under::take(h);
            shine::take(h);
            let _ = RemoveWindowSubclass(h, Some(watch), 1);
            let r = DefSubclassProc(h, m, w, l);
            if last(h) && !home() {
                toolbar::end();
            }
            return r;
        }
        _ => {}
    }
    let r = DefSubclassProc(h, m, w, l);
    match m {
        WM_WINDOWPOSCHANGED if (l.0 as *const WINDOWPOS).as_ref().is_some_and(|p| !p.flags.contains(SWP_NOSIZE)) => {
            let _ = shine::fit(h);
        }
        WM_DPICHANGED => {
            if let Some(look) = look(h) {
                let _ = shine::put(h, (look >> 24) as u8, liquid(look));
                if liquid(look) {
                    under::put(h);
                }
            }
        }
        _ => {}
    }
    under::hear(h, m, w, l);
    r
}

// What Explorer says about its own background is not passed on while the window is glass.
unsafe extern "system" fn set_attribute(h: HWND, which: u32, v: *const c_void, n: u32) -> HRESULT {
    born(h);
    if (which == DWMWA_SYSTEMBACKDROP_TYPE.0 as u32 || which == DWMWA_USE_HOSTBACKDROPBRUSH.0 as u32) && look(h).is_some() {
        say!("attribute {which} kept");
        return S_OK;
    }
    DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(which as i32), v, n).into()
}
unsafe extern "system" fn extend_frame(h: HWND, m: *const MARGINS) -> HRESULT {
    born(h);
    if look(h).is_some() {
        say!("frame kept");
        return S_OK;
    }
    DwmExtendFrameIntoClientArea(h, m).into()
}
unsafe extern "system" fn set_composition(h: HWND, a: *mut Attribute) -> BOOL {
    born(h);
    if let Some(a) = a.as_ref().filter(|_| look(h).is_some()) {
        say!("composition {} state {:?}", a.which, (a.which == ACCENT && !a.data.is_null()).then(|| *(a.data as *const i32)));
        if a.which == ACCENT {
            return TRUE;
        }
    }
    let Some(f) = composition() else { return FALSE };
    f(h, a)
}

/// The libraries whose links are changed already.
static LINKED: Mutex<Vec<isize>> = Mutex::new(vec![]);
unsafe fn unlink() {
    links::restore();
    if let Ok(mut l) = LINKED.lock() {
        l.clear();
    }
}
unsafe fn link() {
    let Ok(mut linked) = LINKED.lock() else { return };
    let Ok(dwm) = GetModuleHandleW(w!("dwmapi.dll")) else { return };
    let ours = [
        links::Link { name: c"DwmSetWindowAttribute", ours: set_attribute as _, theirs: links::real(dwm, s!("DwmSetWindowAttribute")) },
        links::Link { name: c"DwmExtendFrameIntoClientArea", ours: extend_frame as _, theirs: links::real(dwm, s!("DwmExtendFrameIntoClientArea")) },
        links::Link { name: c"SetWindowCompositionAttribute", ours: set_composition as _, theirs: composition().map_or(std::ptr::null(), |f| f as _) },
    ];
    let me = crate::SELF.load(Relaxed);
    // Going through all of them takes as long as several pictures of the screen, so it is only done with new ones.
    let all = links::loaded();
    let new: Vec<_> = all.iter().filter(|m| m.0 as isize != me && !linked.contains(&(m.0 as isize))).copied().collect();
    *linked = all.iter().map(|m| m.0 as isize).collect();
    for m in new {
        let name = links::name(m);
        let mut n = 0;
        if matches!(name.as_str(), "explorerframe.dll" | "shell32.dll" | "uxtheme.dll" | "comctl32.dll")
            || name.starts_with("microsoft.")
            || name.starts_with("fileexplorerextensions")
            || name == "explorer.exe"
        {
            n += links::change(m, &ours);
        }
        n += paint::link(m, &name);
        if n > 0 {
            say!("{name}: {n} links");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_new_window_is_covered_until_its_files_are_there() {
        let ms = Duration::from_millis;
        // An empty window has nothing left to paint, either.
        assert!(!enough(true, ms(0)) && !enough(true, ms(90)) && enough(true, ms(100)));
        assert!(!enough(false, ms(200)) && enough(false, ms(300)));
        // Then the cover goes, and all of it.
        assert!(left(ms(0)) == 1.0 && left(ms(130)) > 0.4 && left(ms(130)) < 0.6 && left(ms(260)) == 0.0 && left(ms(900)) == 0.0);
    }
}
