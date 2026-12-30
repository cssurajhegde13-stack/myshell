//! Liquid glass for a folder window. Within one window a lens cannot be below the files: what the older parts of Explorer
//! paint is cut out of everything that is put there. So it lies in a sheet of its own right under the window, which
//! lets every click through and goes wherever the window goes.
use crate::{say, shine};
use smooth_compose::behind::{Ask, Behind};
use smooth_compose::{liquid, moves};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

const CLASS: PCWSTR = w!("MyShellUnder");
/// The timer of a sheet, and what the watcher tells it.
const BACK: usize = 1;
const LOOK: u32 = WM_APP + 1;
/// Windows needs about this long for its own animations. The sheet would stick out meanwhile.
const REST: u32 = 200;
/// It does not appear from one picture to the next, but comes up this softly.
const FADE: Duration = Duration::from_millis(240);
/// How strongly the middle is blurred, so that names are not read together with what is behind them.
const SOFT: f32 = 9.0;

struct Sheet {
    win: HWND,
    behind: Behind,
    shape: CompositionPropertySet,
    dpi: u32,
    /// Being dragged by hand; and if so, at an edge.
    held: bool,
    pulled: bool,
    /// It is to be seen. It may still be on its way.
    out: bool,
    at: Option<(i32, i32, i32, i32)>,
    /// Where it was really put, and how round its corners are.
    laid: Option<((i32, i32, i32, i32), f32)>,
    root: ContainerVisual,
    _target: DesktopWindowTarget,
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.win);
        }
    }
}
thread_local! {
    static COMPOSITOR: RefCell<Option<Compositor>> = const { RefCell::new(None) };
    static SHEETS: RefCell<HashMap<isize, Sheet>> = RefCell::new(HashMap::new());
}

/// For all threads: which pictures have to be looked at again when a window moves.
struct Seen {
    over: isize,
    sheet: isize,
    ask: Ask,
    shown: AtomicBool,
}
static ALL: Mutex<Vec<Arc<Seen>>> = Mutex::new(vec![]);
static WATCH: Mutex<Option<moves::Moves>> = Mutex::new(None);

/// Whether the window itself is to be seen now.
pub fn visible(h: isize) -> bool {
    let h = HWND(h as _);
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && cloaked == 0
    }
}
fn again() {
    let all = ALL.lock().map(|a| a.clone()).unwrap_or_default();
    for s in all {
        let now = visible(s.over);
        if s.shown.swap(now, Relaxed) != now {
            unsafe {
                let _ = PostMessageW(Some(HWND(s.sheet as _)), LOOK, WPARAM(0), LPARAM(0));
            }
        }
        if now {
            s.ask.again();
        }
    }
}
fn list(change: impl FnOnce(&mut Vec<Arc<Seen>>)) {
    let none = {
        let Ok(mut a) = ALL.lock() else { return };
        change(&mut a);
        a.is_empty()
    };
    if let Ok(mut w) = WATCH.lock() {
        if none {
            *w = None;
        } else if w.is_none() {
            *w = moves::moves(again);
        }
    }
}

#[derive(Debug, PartialEq)]
enum Way {
    Stay,
    /// Along with the window.
    Along,
    /// Windows moves it with an animation, so out of the way until that is over.
    Aside,
}
/// `held` by the mouse, `pulled` at an edge of the window.
fn way(moved: bool, sized: bool, held: bool, pulled: bool) -> Way {
    match (moved, sized) {
        (false, false) => Way::Stay,
        (_, true) if held && pulled => Way::Along,
        (true, false) if held => Way::Along,
        _ => Way::Aside,
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER if w.0 == BACK => {
            let _ = KillTimer(Some(h), BACK);
            crate::timed("sheet show", || each(h, |over, s| s.show(over)));
        }
        LOOK => each(h, |over, s| if visible(over.0 as isize) { s.aside() } else { s.hide() }),
        WM_DISPLAYCHANGE => each(h, |over, s| {
            s.hide();
            // The picture is as large as the screen was.
            let _ = PostMessageW(Some(over), RegisterWindowMessageW(w!("MyShellPaneAgain")), WPARAM(0), LPARAM(0));
        }),
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}
fn each(sheet: HWND, f: impl FnOnce(HWND, &mut Sheet)) {
    SHEETS.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return };
        if let Some((h, s)) = s.iter_mut().find(|s| s.1.win == sheet) {
            f(HWND(*h as _), s)
        }
    })
}
fn with(h: HWND, f: impl FnOnce(&mut Sheet)) {
    SHEETS.with(|s| {
        if let Some(s) = s.try_borrow_mut().ok().as_mut().and_then(|s| s.get_mut(&(h.0 as isize))) {
            f(s)
        }
    })
}

/// The inside of the window on the screen.
fn place(h: HWND) -> Option<(i32, i32, i32, i32)> {
    let (mut r, mut p) = (RECT::default(), POINT::default());
    unsafe {
        GetClientRect(h, &mut r).ok()?;
        ClientToScreen(h, &mut p).as_bool().then_some((p.x, p.y, r.right, r.bottom))
    }
}

impl Sheet {
    fn put(&mut self, h: HWND, at: (i32, i32, i32, i32)) {
        let (x, y, w, hh) = at;
        // A window that fills the screen has no corners.
        let r = if unsafe { IsZoomed(h) }.as_bool() { 0.0 } else { 8.0 * self.dpi as f32 / 96.0 };
        self.at = Some(at);
        // Every touch makes Windows draw the lens again, so there is none if it is right where it should be.
        let same = self.laid == Some((at, r));
        if same && unsafe { GetWindow(h, GW_HWNDNEXT) }.is_ok_and(|n| n == self.win) {
            return;
        }
        self.laid = Some((at, r));
        for (n, v) in [(h!("px"), x as f32 - self.left()), (h!("py"), y as f32 - self.top()), (h!("w"), w as f32), (h!("h"), hh as f32), (h!("r"), r)] {
            if !same {
                let _ = self.shape.InsertScalar(n, v);
            }
        }
        unsafe {
            let _ = SetWindowPos(self.win, Some(h), x, y, w, hh, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING);
        }
    }
    fn left(&self) -> f32 {
        unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) as f32 }
    }
    fn top(&self) -> f32 {
        unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) as f32 }
    }
    fn hide(&mut self) {
        self.out = false;
        unsafe {
            let _ = KillTimer(Some(self.win), BACK);
            let _ = ShowWindow(self.win, SW_HIDE);
        }
    }
    fn aside(&mut self) {
        self.hide();
        self.out = true;
        unsafe {
            SetTimer(Some(self.win), BACK, REST, None);
        }
    }
    fn show(&mut self, h: HWND) {
        if !visible(h.0 as isize) {
            return self.hide();
        }
        let Some(at) = place(h) else { return };
        self.put(h, at);
        if !unsafe { IsWindowVisible(self.win) }.as_bool() {
            let _ = self.rise();
        }
        self.behind.ask().again();
        unsafe {
            let _ = ShowWindow(self.win, SW_SHOWNOACTIVATE);
        }
        self.put(h, at);
        self.out = true;
    }
    fn rise(&self) -> Result<()> {
        let c = self.root.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, 0.0)?;
        let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.4, Y: 1.0 })?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &ease)?;
        a.SetDuration(FADE.into())?;
        self.root.StartAnimation(h!("Opacity"), &a)
    }
}

/// Give this window a sheet, if it has none. Without what it needs from Windows there is none: the glass is clear then.
pub fn put(h: HWND) {
    let dpi = unsafe { GetDpiForWindow(h) }.max(96);
    let fine = SHEETS.with(|s| s.try_borrow().map_or(true, |s| s.get(&(h.0 as isize)).is_some_and(|s| s.dpi == dpi && s.behind.holds())));
    if fine {
        return;
    }
    take(h);
    match make(h, dpi) {
        Ok(mut s) => {
            let seen = Seen { over: h.0 as isize, sheet: s.win.0 as isize, ask: s.behind.ask(), shown: AtomicBool::new(visible(h.0 as isize)) };
            s.aside();
            SHEETS.with(|all| {
                if let Ok(mut all) = all.try_borrow_mut() {
                    all.insert(h.0 as isize, s);
                }
            });
            list(|a| a.push(Arc::new(seen)));
        }
        Err(e) => say!("no lens: {e:?}"),
    }
}
pub fn take(h: HWND) {
    let was = SHEETS.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.remove(&(h.0 as isize))));
    if was.is_some() {
        list(|a| a.retain(|s| s.over != h.0 as isize));
    }
    drop(was);
}
/// What the window hears, so that the sheet can follow.
pub fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) {
    match m {
        WM_ENTERSIZEMOVE => with(h, |s| (s.held, s.pulled) = (true, false)),
        WM_SIZING => with(h, |s| s.pulled = true),
        WM_EXITSIZEMOVE => with(h, |s| (s.held, s.pulled) = (false, false)),
        WM_WINDOWPOSCHANGED => {
            let Some(p) = (unsafe { (l.0 as *const WINDOWPOS).as_ref() }) else { return };
            with(h, |s| {
                if !visible(h.0 as isize) {
                    return s.hide();
                }
                let Some(at) = place(h) else { return };
                let (moved, sized) = s.at.map_or((true, true), |o| ((o.0, o.1) != (at.0, at.1), (o.2, o.3) != (at.2, at.3)));
                match way(moved, sized, s.held, s.pulled) {
                    Way::Aside => {
                        // Only another move makes it wait anew, not every click.
                        s.at = Some(at);
                        s.aside();
                    }
                    Way::Along => s.put(h, at),
                    // Perhaps it is above other windows now.
                    Way::Stay if !p.flags.contains(SWP_NOZORDER) => s.put(h, at),
                    Way::Stay => {}
                }
                if !s.out {
                    s.aside();
                }
            });
        }
        _ if m >= 0xc000 && m == unsafe { RegisterWindowMessageW(w!("MyShellPaneAgain")) } => {
            take(h);
            put(h);
        }
        _ => {}
    }
    let _ = w;
}

fn make(h: HWND, dpi: u32) -> Result<Sheet> {
    let none = || Error::from(E_NOTIMPL);
    shine::queue()?;
    let c = COMPOSITOR.with(|c| {
        let Ok(mut c) = c.try_borrow_mut() else { return None };
        if c.is_none() {
            *c = crate::timed("under: compositor", smooth_compose::behind::compositor);
        }
        c.clone()
    });
    let c = c.ok_or_else(none)?;
    let k = dpi as f32 / 96.0;
    unsafe {
        let me = HINSTANCE(crate::SELF.load(Relaxed) as *mut c_void);
        // Again and again is no harm: it is there then.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: CLASS, ..Default::default() });
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let win = CreateWindowExW(ex, CLASS, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(me), None)?;
        let made = (|| {
            SetLayeredWindowAttributes(win, COLORREF(0), 255, LWA_ALPHA)?;
            // It does not fly in and out by itself.
            let _ = DwmSetWindowAttribute(win, DWMWA_TRANSITIONS_FORCEDISABLED, &TRUE as *const _ as _, 4);
            let m = |i| GetSystemMetrics(i);
            let screen = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN));
            let behind = crate::timed("under: behind", || Behind::under(&c, win.0 as isize, h.0 as isize, screen)).ok_or_else(none)?;
            let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(win, false)?;
            let shape = c.CreatePropertySet()?;
            for n in [h!("px"), h!("py"), h!("w"), h!("h"), h!("ax"), h!("ay"), h!("r")] {
                shape.InsertScalar(n, 0.0)?;
            }
            let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
                let x = c.CreateExpressionAnimationWithExpression(e)?;
                x.SetReferenceParameter(h!("g"), &shape)?;
                Ok(x)
            };
            let root = c.CreateContainerVisual()?;
            root.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
            let (lens, _) = crate::timed("under: lens", || liquid::lens(&c, &expr, &behind, k, Some(SOFT)))?;
            lens.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            root.Children()?.InsertAtTop(&lens)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
            geo.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(g.r, g.r)"))?)?;
            root.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
            target.SetRoot(&root)?;
            Ok((behind, shape, target, root))
        })();
        match made {
            Ok((behind, shape, _target, root)) => {
                say!("a sheet under {h:?} at {dpi}");
                Ok(Sheet { win, behind, shape, dpi, held: false, pulled: false, out: false, at: None, laid: None, root, _target })
            }
            Err(e) => {
                let _ = DestroyWindow(win);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_sheet_follows_a_hand_but_not_an_animation() {
        assert_eq!(way(false, false, true, false), Way::Stay);
        // Dragged, and made larger at an edge.
        assert_eq!(way(true, false, true, false), Way::Along);
        assert_eq!(way(false, true, true, true), Way::Along);
        assert_eq!(way(true, true, true, true), Way::Along);
        // Dragged to the edge of the screen it jumps there; so it does with the keyboard, or to the whole screen.
        assert_eq!(way(true, true, true, false), Way::Aside);
        assert_eq!(way(true, true, false, false), Way::Aside);
        assert_eq!(way(true, false, false, false), Way::Aside);
    }
}
