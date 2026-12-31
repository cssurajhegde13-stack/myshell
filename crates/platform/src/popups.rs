//! The pop-ups of Windows for new notifications. The pill tells the same, so they need not be seen as well.
//! Their window is only made invisible. No setting of Windows changes, and the messages still reach its list.
use crate::util::{id, process_path};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub(crate) const CLASS: &str = "Windows.UI.Core.CoreWindow";
/// What tells it from the other windows of the same program. In another language Windows calls it something
/// else. Then it is not found, and stays as it is.
const TITLE: PCWSTR = w!("New notification");

/// Whether they are to be out of sight.
static WANTED: AtomicBool = AtomicBool::new(false);
/// One that has to be answered is there. Until it is gone they are seen.
static NEEDED: AtomicBool = AtomicBool::new(false);

fn window() -> Option<HWND> {
    let mut last = None;
    loop {
        let h = unsafe { FindWindowExW(None, last, w!("Windows.UI.Core.CoreWindow"), TITLE) }.ok().filter(|h| !h.is_invalid())?;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if process_path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\shellexperiencehost.exe")) {
            return Some(h);
        }
        last = Some(h);
    }
}
/// Invisible, and nothing a click could end up in.
const VEIL: WINDOW_EX_STYLE = WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0);

fn style(h: HWND) -> WINDOW_EX_STYLE {
    WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32)
}
pub(crate) fn veiled(h: HWND) -> bool {
    let (mut alpha, mut how) = (255, Default::default());
    style(h).contains(VEIL) && unsafe { GetLayeredWindowAttributes(h, None, Some(&mut alpha), Some(&mut how)) }.is_ok() && how.contains(LWA_ALPHA) && alpha == 0
}
pub(crate) fn veil(h: HWND, on: bool) {
    if veiled(h) == on {
        return;
    }
    unsafe {
        let ex = style(h);
        if on {
            SetWindowLongPtrW(h, GWL_EXSTYLE, (ex | VEIL).0 as isize);
            if SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).is_err() {
                SetWindowLongPtrW(h, GWL_EXSTYLE, ex.0 as isize);
            }
        } else {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(h, GWL_EXSTYLE, (ex & !VEIL).0 as isize);
        }
    }
}

/// Another program owns the window, and it may hang, so nobody waits for it but a thread of its own.
fn look() {
    static ASKER: OnceLock<Sender<()>> = OnceLock::new();
    let asker = ASKER.get_or_init(|| {
        let (tx, rx) = channel();
        crate::util::thread("pop-ups", move || {
            for () in rx {
                if let Some(h) = window() {
                    veil(h, WANTED.load(SeqCst) && !NEEDED.load(SeqCst));
                }
            }
        });
        tx
    });
    let _ = asker.send(());
}
/// Whether they are out of sight, so that all there is to see and hear of one is up to us.
pub(crate) fn hidden() -> bool {
    WANTED.load(SeqCst)
}
/// Keep them out of sight, or no longer.
pub fn hide(on: bool) {
    if WANTED.swap(on, SeqCst) != on {
        // Nobody knows what one says that is there already. It may be a call.
        NEEDED.store(on && window().is_some_and(|h| !crate::wins::is_cloaked(id(h))), SeqCst);
        look();
    }
}
/// One has come that only Windows can answer.
pub(crate) fn needed() {
    NEEDED.store(true, SeqCst);
    look();
}
/// The window of a program like theirs came or went. It may be a new one, after that program was started again.
pub(crate) fn changed(gone: bool, h: HWND) {
    if WANTED.load(SeqCst) && window() == Some(h) {
        if gone {
            NEEDED.store(false, SeqCst);
        } else {
            // Its sound comes a second later. By then it should be known whether it is worth one.
            crate::notify::look();
        }
        look();
    }
}
/// Put it back as it was, and the bubbles, sounds and question boxes as well. Safe to call at any time, from any process.
pub fn restore() {
    WANTED.store(false, SeqCst);
    let (tx, rx) = channel();
    crate::util::thread("pop-ups back", move || {
        if let Some(h) = window() {
            veil(h, false);
        }
        crate::bubbles::restore();
        crate::finder::restore();
        crate::hush::restore();
        crate::asks::restore();
        crate::menus::restore();
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_secs(2));
}
