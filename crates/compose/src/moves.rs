//! Hears of windows that move, for pictures of what is behind (`behind.rs`).
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tells whenever a window may be somewhere else, or over or under another one. Until it is dropped.
pub struct Moves(u32);
impl Drop for Moves {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}
/// Not more often than a screen shows it.
const STEP: Duration = Duration::from_millis(8);

/// `f` runs on a thread of its own, which sleeps while no window moves.
pub fn moves(f: impl Fn() + Send + 'static) -> Option<Moves> {
    thread_local! {
        static TELL: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
        static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
        static PLACES: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    }
    fn now() {
        LAST.set(Some(Instant::now()));
        TELL.with_borrow(|f| {
            if let Some(f) = f {
                f()
            }
        });
    }
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = PLACES.take() {
                let _ = UnhookWinEvent(old);
            }
            let thread = GetWindowThreadProcessId(h, None);
            if thread != 0 {
                let e = EVENT_OBJECT_LOCATIONCHANGE;
                PLACES.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT)));
            }
        }
    }
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() || unsafe { GetAncestor(h, GA_ROOT) } != h {
            return;
        }
        if ev == EVENT_SYSTEM_FOREGROUND {
            follow(h);
        }
        if LAST.get().is_none_or(|t| t.elapsed() >= STEP) {
            now();
        }
        // Once more when it is over: the last step may have been left out, or Windows was not done yet.
        TAIL.set(unsafe { SetTimer(None, TAIL.get(), 90, None) });
    }
    thread_local! {
        static TAIL: Cell<usize> = const { Cell::new(0) };
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let made = std::thread::Builder::new().name("behind".into()).spawn(move || unsafe {
        TELL.set(Some(Box::new(f)));
        let mut m = MSG::default();
        // The thread has to have a queue before anybody can tell it to stop.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let hooks = [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
        ]
        .map(|(a, b)| SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT));
        follow(GetForegroundWindow());
        let _ = tx.send(windows::Win32::System::Threading::GetCurrentThreadId());
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER {
                let _ = KillTimer(None, m.wParam.0);
                TAIL.set(0);
                now();
            }
            DispatchMessageW(&m);
        }
        for h in hooks.into_iter().chain(PLACES.take()) {
            let _ = UnhookWinEvent(h);
        }
    });
    made.ok()?;
    rx.recv().ok().map(Moves)
}
