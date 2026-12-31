//! The search box of Windows. Win+S never gets as far as Windows, but three fingers on the touchpad or the button of a
//! keyboard do, and then it opens over everything in a look of its own. Its window is only made invisible, and ours
//! opens in its place. No setting of Windows changes.
use crate::popups::{veil, CLASS};
use crate::util::{file_stem, id, process_path};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Whether ours opens instead.
static WANTED: AtomicBool = AtomicBool::new(false);
/// The one that opened last.
static BOX: AtomicIsize = AtomicIsize::new(0);

/// Whether this program is the one with the search box.
fn is_finder(exe: &str) -> bool {
    ["SearchHost", "SearchApp", "SearchUI"].iter().any(|n| file_stem(exe).eq_ignore_ascii_case(n))
}
fn its(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    process_path(pid).is_some_and(|p| is_finder(&p))
}
fn windows() -> Vec<HWND> {
    let (mut all, mut last) = (vec![], None);
    while let Some(h) = unsafe { FindWindowExW(None, last, w!("Windows.UI.Core.CoreWindow"), None) }.ok().filter(|h| !h.is_invalid()) {
        if its(h) {
            all.push(h);
        }
        last = Some(h);
    }
    all
}

/// Another program owns the window, and it may hang, so nobody waits for it but a thread of its own.
fn look() {
    static ASKER: OnceLock<Sender<()>> = OnceLock::new();
    let asker = ASKER.get_or_init(|| {
        let (tx, rx) = channel();
        crate::util::thread("search box", move || {
            for () in rx {
                windows().into_iter().for_each(|h| veil(h, WANTED.load(SeqCst)));
            }
        });
        tx
    });
    let _ = asker.send(());
}
/// Open ours instead, or no longer.
pub fn replace(on: bool) {
    if WANTED.swap(on, SeqCst) != on {
        look();
    }
}
/// A window like its came. It may be a new one, after that program was started again.
pub(crate) fn changed() {
    if WANTED.load(SeqCst) {
        look();
    }
}
/// This window has the keyboard now. If it is the search box and ours is to open instead: the window that had it before.
pub(crate) fn front(h: HWND, class: &str) -> Option<isize> {
    thread_local!(static BEFORE: Cell<isize> = const { Cell::new(0) });
    if class == CLASS && WANTED.load(SeqCst) && its(h) {
        BOX.store(id(h), SeqCst);
        return Some(BEFORE.get());
    }
    BEFORE.set(id(h));
    None
}
/// Send it away, if it has the keyboard. As long as it has, Windows lets nobody else have it. It does not hear this before
/// it is quite there, so it may have to be told more than once.
pub fn dismiss() {
    let h = BOX.load(SeqCst);
    if h != 0 && crate::wins::foreground() == h {
        let _ = unsafe { PostMessageW(Some(crate::util::hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}
/// Safe to call at any time, from any process.
pub(crate) fn restore() {
    WANTED.store(false, SeqCst);
    windows().into_iter().for_each(|h| veil(h, false));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_search_box() {
        assert!(is_finder(r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
        assert!(!is_finder(r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
        assert!(!is_finder(r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe"));
        assert!(!is_finder(r"C:\Windows\System32\SearchIndexer.exe") && !is_finder(""));
    }
    #[test]
    fn nobody_is_told_unless_ours_is_to_open() {
        let h = HWND(0x1234 as _);
        assert_eq!(front(h, CLASS), None);
        assert_eq!(front(h, "Notepad"), None);
    }
}
