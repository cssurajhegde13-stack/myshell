//! A folder window as a whole: what lies behind everything that is painted.
use crate::{links, paint, say, shine, toolbar, under};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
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
/// Let Windows blur what is behind the window, or stop it. This goes along with every animation of the window.
pub fn blur(h: HWND, on: bool) {
    accent(h, if on { 3 } else { 0 }, 0);
}
/// 0 is nothing, 3 only blurs, and 4 also takes a colour, 0xAABBGGRR.
fn accent(h: HWND, state: u32, colour: u32) {
    // What to do, how, with which colour, and an animation nobody knows.
    let mut policy = [state, 0, colour, 0];
    let mut a = Attribute { which: ACCENT, data: policy.as_mut_ptr() as _, size: size_of_val(&policy) };
    unsafe {
        if let Some(f) = composition() {
            let _ = f(h, &mut a);
        }
    }
}

thread_local! {
    /// Windows that become glass as soon as something is painted in them: their looks, and since when they wait.
    static WAIT: RefCell<HashMap<isize, (usize, Instant)>> = RefCell::new(HashMap::new());
}
const READY: usize = 0x6d79;
/// A window without files in it, like Home, does not tell when it is painted.
const LONGEST: Duration = Duration::from_millis(300);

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
unsafe extern "system" fn ready(h: HWND, _: u32, _: usize, _: u32) {
    let Some((look, since)) = WAIT.with(|w| w.try_borrow().ok()?.get(&(h.0 as isize)).copied()) else {
        let _ = KillTimer(Some(h), READY);
        return;
    };
    if painted(h) || since.elapsed() >= LONGEST {
        let _ = KillTimer(Some(h), READY);
        WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.remove(&(h.0 as isize))).ok());
        now(h, look);
    }
}
/// A new window opens the way Windows made it, and turns to glass once there is something to see in it.
pub unsafe fn set(h: HWND, look: usize) {
    WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.remove(&(h.0 as isize))).ok());
    if look == 0 || self::look(h).is_some() || painted(h) {
        return now(h, look);
    }
    WAIT.with(|w| w.try_borrow_mut().map(|mut w| w.insert(h.0 as isize, (look, Instant::now()))).ok());
    if SetTimer(Some(h), READY, 15, Some(ready)) == 0 {
        now(h, look);
    }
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
            paint::begin();
        }
        link();
        paint::enter(h);
        // Windows forgets what was painted when the ground is taken away. Without something as dark in its place there
        // would be a hole until all of it is painted again.
        let dark = || accent(h, 4, (look as u32 & 0xff00_0000).max(1 << 24));
        dark();
        glass(h, look);
        dark();
        let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        blur(h, liquid(look) && under::waits(h));
        toolbar::begin();
    } else {
        paint::leave();
        if last {
            links::restore();
        }
        plain(h);
    }
    toolbar::again(look != 0);
    // Explorer paints everything anew, and Windows looks at the frame again.
    let p = WINDOWPOS { hwnd: h, flags: SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE, ..Default::default() };
    SendMessageW(h, WM_WINDOWPOSCHANGED, None, Some(LPARAM(&p as *const _ as isize)));
    let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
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
    // Without this the frame, which now is everywhere, would be seen instead of what is behind the window.
    let r = CreateRectRgn(0, 0, -1, -1);
    let _ = DwmEnableBlurBehindWindow(h, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: TRUE, hRgnBlur: r, ..Default::default() });
    let _ = DeleteObject(r.into());
    let _ = SetWindowSubclass(h, Some(watch), 1, 0);
    let r = shine::put(h, tint, liquid(look));
    if liquid(look) {
        under::put(h);
    } else {
        under::take(h);
    }
    say!("glass {look:x}: {r:?}");
    // Windows shows a plain colour in windows that are not in use, unless it is told that this one is.
    SendMessageW(h, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(-1)));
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
    SendMessageW(h, WM_NCACTIVATE, Some(WPARAM((GetForegroundWindow() == h) as usize)), None);
    SendMessageW(h, WM_DWMCOMPOSITIONCHANGED, None, None);
}
/// Listens to a window made of glass.
unsafe extern "system" fn watch(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_NCACTIVATE => return DefSubclassProc(h, m, WPARAM(1), l),
        WM_NCDESTROY => {
            under::take(h);
            shine::take(h);
            let _ = RemoveWindowSubclass(h, Some(watch), 1);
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
    if (which == DWMWA_SYSTEMBACKDROP_TYPE.0 as u32 || which == DWMWA_USE_HOSTBACKDROPBRUSH.0 as u32) && look(h).is_some() {
        say!("attribute {which} kept");
        return S_OK;
    }
    DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(which as i32), v, n).into()
}
unsafe extern "system" fn extend_frame(h: HWND, m: *const MARGINS) -> HRESULT {
    if look(h).is_some() {
        say!("frame kept");
        return S_OK;
    }
    DwmExtendFrameIntoClientArea(h, m).into()
}
unsafe extern "system" fn set_composition(h: HWND, a: *mut Attribute) -> BOOL {
    if let Some(a) = a.as_ref().filter(|_| look(h).is_some()) {
        say!("composition {} state {:?}", a.which, (a.which == ACCENT && !a.data.is_null()).then(|| *(a.data as *const i32)));
        if a.which == ACCENT {
            return TRUE;
        }
    }
    let Some(f) = composition() else { return FALSE };
    f(h, a)
}

unsafe fn link() {
    let Ok(dwm) = GetModuleHandleW(w!("dwmapi.dll")) else { return };
    let ours = [
        links::Link { name: c"DwmSetWindowAttribute", ours: set_attribute as _, theirs: links::real(dwm, s!("DwmSetWindowAttribute")) },
        links::Link { name: c"DwmExtendFrameIntoClientArea", ours: extend_frame as _, theirs: links::real(dwm, s!("DwmExtendFrameIntoClientArea")) },
        links::Link { name: c"SetWindowCompositionAttribute", ours: set_composition as _, theirs: composition().map_or(std::ptr::null(), |f| f as _) },
    ];
    let me = crate::SELF.load(std::sync::atomic::Ordering::Relaxed);
    for (m, name) in links::loaded() {
        if m.0 as isize == me {
            continue;
        }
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
