//! The last moment of a window that is closed with one of our round buttons. Windows lets a closed window fade away, but
//! without what lies above it, so the square buttons would be seen once more. So an exact picture of the window, with ours
//! in it, lies in front of it. The real one goes unseen behind that, and Windows does to the picture what it does to windows.

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::*;

/// It is over: sent to the picture.
pub const OVER: usize = 7;
/// So long the window has to go, in ms. After that it seems to stay.
const WAIT: u32 = 400;
/// Windows is done with it.
const DONE: u32 = 350;
const CLASS: PCWSTR = w!("MyShellLast");

pub struct Last {
    pub of: isize,
    me: HWND,
    /// Nobody sees this one. What belongs to another window is in no list of windows.
    owner: HWND,
    /// An app from the shop: Windows moves it by itself whatever it is told, so it is made clear for that time.
    clear: bool,
    gone: bool,
}
fn set(h: HWND, what: DWMWINDOWATTRIBUTE, v: u32) {
    unsafe { _ = DwmSetWindowAttribute(h, what, &v as *const _ as _, 4) };
}
/// Nothing of a window is seen, or all of it. Only for one that is not see-through by itself.
fn see_through(h: HWND, on: bool) -> bool {
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let has = ex & WS_EX_LAYERED.0 != 0;
        if on == has {
            return false;
        }
        if on {
            SetWindowLongW(h, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as i32);
            if SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).is_ok() {
                return true;
            }
        }
        SetWindowLongW(h, GWL_EXSTYLE, (ex & !WS_EX_LAYERED.0) as i32);
        false
    }
}
/// Whether Windows lets windows fade away.
fn fades() -> bool {
    let mut a = ANIMATIONINFO { cbSize: size_of::<ANIMATIONINFO>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETANIMATION, a.cbSize, Some(&mut a as *mut _ as _), Default::default()) }.is_ok() && a.iMinAnimate != 0
}
/// What is on the screen there.
fn seen(r: &RECT) -> Option<HBITMAP> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let b = CreateCompatibleBitmap(screen, w, h);
        let was = SelectObject(dc, b.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, SRCCOPY).is_ok();
        SelectObject(dc, was);
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        if !ok {
            let _ = DeleteObject(b.into());
        }
        ok.then_some(b)
    }
}
impl Last {
    /// Lies in front of the window at once and looks the same.
    pub fn new(of: isize) -> Option<Last> {
        unsafe {
            let h = HWND(of as _);
            let mut r = RECT::default();
            DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).ok()?;
            // Some do not want to be in any picture: there would be something else in their place.
            let mut hides = 0;
            let _ = GetWindowDisplayAffinity(h, &mut hides);
            if hides != 0 || !fades() || r.right - r.left < 1 || r.bottom - r.top < 1 {
                return None;
            }
            let me = GetModuleHandleW(None).ok()?;
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
            let picture = seen(&r)?;
            let make = |ex, style, r: &RECT, owner, what| CreateWindowExW(ex, CLASS, None, style, r.left, r.top, r.right - r.left, r.bottom - r.top, owner, None, Some(me.into()), what);
            // Windows lets only those fade that look like a window to it, and no small ones for tools. The frame is taken away below.
            let made = make(Default::default(), WS_POPUP, &RECT::default(), None, None).and_then(|owner| {
                let me = make(WS_EX_NOACTIVATE | WS_EX_TOPMOST, WS_POPUP | WS_CAPTION | WS_SYSMENU, &r, Some(owner), Some(picture.0 as _));
                me.map(|me| (owner, me)).inspect_err(|_| _ = DestroyWindow(owner))
            });
            let Ok((owner, me)) = made else {
                let _ = DeleteObject(picture.into());
                return None;
            };
            set(me, DWMWA_TRANSITIONS_FORCEDISABLED, 1);
            set(me, DWMWA_WINDOW_CORNER_PREFERENCE, if IsZoomed(h).as_bool() { DWMWCP_DONOTROUND } else { DWMWCP_ROUND }.0 as u32);
            set(me, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
            // Nobody sees it before it is painted.
            set(me, DWMWA_CLOAK, 1);
            let _ = SetWindowPos(me, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = ShowWindow(me, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(me);
            let _ = DwmFlush();
            set(me, DWMWA_CLOAK, 0);
            let _ = DwmFlush();
            // The real one shall go at once.
            set(h, DWMWA_TRANSITIONS_FORCEDISABLED, 1);
            let clear = crate::asks::class(h) == "ApplicationFrameWindow" && see_through(h, true);
            SetTimer(Some(me), OVER, WAIT, None);
            Some(Last { of, me, owner, clear, gone: false })
        }
    }
    /// Whether the real one is still to go.
    pub fn waits(&self) -> bool {
        !self.gone
    }
    /// With every picture of the screen: what Windows tells about it may come much later.
    pub fn look(&mut self) {
        let h = HWND(self.of as _);
        let mut hidden = 0u32;
        unsafe {
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hidden as *mut _ as _, 4);
            if hidden != 0 || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                self.go();
            }
        }
    }
    /// The real one is gone.
    pub fn go(&mut self) {
        if !std::mem::replace(&mut self.gone, true) {
            set(self.me, DWMWA_TRANSITIONS_FORCEDISABLED, 0);
            unsafe {
                let _ = ShowWindow(self.me, SW_HIDE);
                SetTimer(Some(self.me), OVER, DONE, None);
            }
        }
    }
    /// The window stays for now, as it has another one in front of it that wants an answer.
    pub fn asks(&self) -> bool {
        !self.gone && unsafe { IsWindow(Some(HWND(self.of as _))).as_bool() && !IsWindowEnabled(HWND(self.of as _)).as_bool() }
    }
}
impl Drop for Last {
    fn drop(&mut self) {
        // Some are only hidden, and come again.
        if self.clear {
            see_through(HWND(self.of as _), false);
        }
        set(HWND(self.of as _), DWMWA_TRANSITIONS_FORCEDISABLED, 0);
        set(self.me, DWMWA_TRANSITIONS_FORCEDISABLED, 1);
        unsafe { _ = DestroyWindow(self.owner) };
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let picture = || HBITMAP(GetWindowLongPtrW(h, GWLP_USERDATA) as _);
    match m {
        WM_NCCREATE => {
            SetWindowLongPtrW(h, GWLP_USERDATA, (*(l.0 as *const CREATESTRUCTW)).lpCreateParams as isize);
            return DefWindowProcW(h, m, w, l);
        }
        // All of it is ours, without a frame.
        WM_NCCALCSIZE if w.0 != 0 => {}
        WM_NCACTIVATE => return LRESULT(1),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let to = BeginPaint(h, &mut p);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let dc = CreateCompatibleDC(Some(to));
            let was = SelectObject(dc, picture().into());
            let _ = BitBlt(to, 0, 0, r.right, r.bottom, Some(dc), 0, 0, SRCCOPY);
            SelectObject(dc, was);
            let _ = DeleteDC(dc);
            let _ = EndPaint(h, &p);
        }
        WM_TIMER if w.0 == OVER => {
            let _ = KillTimer(Some(h), OVER);
            crate::buttons::over();
        }
        WM_NCDESTROY => {
            if !picture().is_invalid() {
                let _ = DeleteObject(picture().into());
            }
            return DefWindowProcW(h, m, w, l);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_that_stays_is_as_before() {
        unsafe {
            let h = CreateWindowExW(Default::default(), w!("STATIC"), None, WS_OVERLAPPEDWINDOW, 0, 0, 300, 200, None, None, None, None).unwrap();
            let layered = || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0;
            let l = Last { of: h.0 as isize, me: HWND::default(), owner: HWND::default(), clear: see_through(h, true), gone: false };
            assert!(l.clear && layered() && !l.asks());
            // A question of its own in front of it.
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h, false);
            assert!(l.asks());
            drop(l);
            assert!(!layered());
            // One that is see-through by itself is left alone.
            SetWindowLongW(h, GWL_EXSTYLE, WS_EX_LAYERED.0 as i32);
            assert!(!see_through(h, true) && layered());
            let _ = DestroyWindow(h);
        }
    }
}
