//! A folder window as a whole: what lies behind everything that is painted.
use crate::{links, paint, say, toolbar};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The windows made of glass, and their tint.
static GLASS: Mutex<Option<HashMap<isize, usize>>> = Mutex::new(None);

pub fn look(h: HWND) -> Option<usize> {
    GLASS.lock().ok()?.as_ref()?.get(&(h.0 as isize)).copied()
}

#[repr(C)]
struct Accent {
    state: i32,
    flags: i32,
    color: u32,
    animation: i32,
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
unsafe fn accent(h: HWND, state: i32, color: u32) {
    let Some(f) = composition() else { return };
    // Clear glass needs the 2, for "this very colour", or Windows takes its accent colour as soon as the window has been left
    // once. Frosted glass always has the colour, and is nearly black with it.
    let mut a = Accent { state, flags: if state == 2 { 2 } else { 0 }, color, animation: 0 };
    let _ = f(h, &mut Attribute { which: ACCENT, data: &mut a as *mut _ as _, size: size_of::<Accent>() });
}

pub unsafe fn set(h: HWND, look: usize) {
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
    // The same glass with another tint. Nothing has to be painted for that.
    if look != 0 && was != 0 && was >> 32 == look >> 32 {
        return tint(h, look);
    }
    say!("set {h:?} {look:x} first {first} last {last}");
    if look != 0 {
        if first {
            paint::begin();
        }
        link();
        paint::enter(h);
        glass(h, look);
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

unsafe fn glass(h: HWND, look: usize) {
    let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
    let none = DWMSBT_NONE;
    let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &none as *const _ as _, 4);
    // Without this the frame, which now is everywhere, would be seen instead of what is behind the window.
    let r = CreateRectRgn(0, 0, -1, -1);
    let _ = DwmEnableBlurBehindWindow(h, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: TRUE, hRgnBlur: r, ..Default::default() });
    let _ = DeleteObject(r.into());
    tint(h, look);
}
unsafe fn tint(h: HWND, look: usize) {
    // 2: a colour that lets everything through as it is. 4: the same, but what is behind is blurred.
    accent(h, if look >> 32 & 1 == 1 { 4 } else { 2 }, look as u32);
}
unsafe fn plain(h: HWND) {
    let _ = DwmEnableBlurBehindWindow(h, &DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE, fEnable: FALSE, ..Default::default() });
    accent(h, 0, 0);
    let _ = DwmExtendFrameIntoClientArea(h, &MARGINS::default());
    let (tabbed, on) = (DWMSBT_TABBEDWINDOW, TRUE);
    let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &tabbed as *const _ as _, 4);
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
    SendMessageW(h, WM_DWMCOMPOSITIONCHANGED, None, None);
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
