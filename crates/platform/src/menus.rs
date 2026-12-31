//! The menus of background apps. One that opens after a click on such an icon is made invisible, read and told on, so
//! that it can be shown in the style of the shell. It stays open and keeps the keyboard, and what is chosen is pressed in
//! it. Whatever is not understood completely, or belongs to a program with more rights than ours, is left as it is.
//! Nothing is loaded into another program.
use crate::asks::{at_once, class, visible};
use crate::util::{hwnd, id};
use crate::Post;
use smooth_core::entries::{plain, tidy, Entry, Sheet};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{ClientToScreen, CreateRectRgn, SetWindowRgn};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A menu, or one behind an entry of it. The first one is invisible now; without an answer that it is shown, it
    /// comes back.
    Open(Sheet),
    /// Closed, or visible again.
    Gone(u32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// An icon of this process was clicked, with the right button?
    Watch(u32, bool),
    /// This window has come.
    Look(isize),
    /// It is on the screen.
    Shown(u32),
    Do(u32, u32),
    Under(u32, u64),
    Close(u32),
    /// Let it be seen after all.
    Back(u32),
}

const CLASSIC: &str = "#32768";
/// A program that paints over the menus of Explorer, in windows of its own.
const PAINTER: &str = "Nilesoft.Shell";
/// Marks a menu window that is cut to nothing, and keeps where one was that is moved away.
const CUT: PCWSTR = w!("MyShellMenuCut");
const PLACE: PCWSTR = w!("MyShellMenuPlace");
const MN_GETHMENU: u32 = 0x1E1;
const MN_OPENHIERARCHY: u32 = 0x1E3;
const MN_CLOSEHIERARCHY: u32 = 0x1E4;
const MN_SELECTITEM: u32 = 0x1E5;
/// So long a menu may take to come after the click.
const COMING: Duration = Duration::from_millis(3000);
/// So long it may take to show it.
const PATIENCE: Duration = Duration::from_millis(1200);
/// How often one that is open is looked at: it closes by itself when the user goes elsewhere.
const TURN: Duration = Duration::from_millis(30);
/// Numbers of our own, which none of Explorer's menus has.
const FIRST: u32 = 1 << 31;

fn ask(h: HWND, m: u32, w: usize) -> Option<usize> {
    let mut r = 0;
    let ok = unsafe { SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(0), SMTO_ABORTIFHUNG, 400, Some(&mut r)) };
    (ok.0 != 0).then_some(r)
}
fn key(h: HWND, k: u32) {
    let _ = unsafe { PostMessageW(Some(h), WM_KEYDOWN, WPARAM(k as usize), LPARAM(0)) };
}
fn until(ms: u64, mut f: impl FnMut() -> bool) -> bool {
    let t = Instant::now();
    loop {
        if f() {
            return true;
        }
        if t.elapsed() > Duration::from_millis(ms) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}
pub(crate) fn windows_of(name: PCWSTR) -> Vec<HWND> {
    let (mut all, mut last) = (vec![], None);
    while let Ok(h) = unsafe { FindWindowExW(None, last, name, None) } {
        if h.is_invalid() || all.len() > 500 {
            break;
        }
        all.push(h);
        last = Some(h);
    }
    all
}

/// Leave nothing of an ordinary menu to be seen. Its place stays, as it opens others next to it. Making it see-through
/// would not last: Windows takes that back at the end of its own fading.
fn veil(h: HWND) -> bool {
    unsafe {
        if !GetPropW(h, CUT).is_invalid() {
            return true;
        }
        if SetPropW(h, CUT, Some(HANDLE(1 as _))).is_err() {
            return false;
        }
        let done = SetWindowRgn(h, Some(CreateRectRgn(0, 0, 0, 0)), true) != 0;
        if !done {
            let _ = RemovePropW(h, CUT);
        }
        done
    }
}
/// Out of the picture. For menus that draw themselves: they would not all bear being made see-through.
fn away(h: HWND) -> bool {
    unsafe {
        if !GetPropW(h, PLACE).is_invalid() {
            return true;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let at = (r.left as u16 as u64) | (r.top as u16 as u64) << 16 | 1 << 40;
        if SetPropW(h, PLACE, Some(HANDLE(at as _))).is_err() {
            return false;
        }
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) + 200;
        let done = SetWindowPos(h, None, x, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER).is_ok();
        if !done {
            let _ = RemovePropW(h, PLACE);
        }
        done
    }
}
/// Back to how and where it was.
fn give(h: HWND) {
    unsafe {
        if RemovePropW(h, CUT).is_ok_and(|p| !p.is_invalid()) {
            SetWindowRgn(h, None, true);
            at_once(h, false);
        }
        if let Some(at) = RemovePropW(h, PLACE).ok().filter(|p| !p.is_invalid()).map(|p| p.0 as u64) {
            let (x, y) = (at as u16 as i16 as i32, (at >> 16) as u16 as i16 as i32);
            let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
    }
}
/// Show every menu that is still out of sight because of us. From any process.
pub(crate) fn restore() {
    // Windows keeps the window of a menu for the next one, so it has to be put right even when it is hidden.
    windows_of(w!("#32768")).into_iter().for_each(give);
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        give(h);
        TRUE
    }
    let _ = unsafe { EnumWindows(Some(each), LPARAM(0)) };
}

/// Whether a window may be a menu that draws itself, going by its class and style.
fn draws_itself(class: &str, style: u32, ex: u32, w: i32, h: i32) -> bool {
    let known = class.starts_with("Qt") && class.contains("Popup") || ["Chrome_WidgetWin_", "WindowsForms10.Window", "HwndWrapper["].iter().any(|c| class.starts_with(c));
    let bare = style & (WS_CHILD | WS_THICKFRAME | WS_MINIMIZEBOX).0 == 0 && style & WS_CAPTION.0 != WS_CAPTION.0;
    known && bare && ex & (WS_EX_TOPMOST | WS_EX_TOOLWINDOW).0 != 0 && (8..700).contains(&w) && (8..1000).contains(&h)
}
fn own_menu(h: HWND) -> bool {
    let mut r = RECT::default();
    let (s, ex) = unsafe {
        let _ = GetWindowRect(h, &mut r);
        (GetWindowLongPtrW(h, GWL_STYLE) as u32, GetWindowLongPtrW(h, GWL_EXSTYLE) as u32)
    };
    visible(h) && draws_itself(&class(h), s, ex, r.right - r.left, r.bottom - r.top)
}

static TO: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);
/// Whose menu is expected, or open.
static WATCHED: AtomicU32 = AtomicU32::new(0);
/// Whether it may be one that draws itself.
static OWN: AtomicBool = AtomicBool::new(false);
/// A window is being made or shown. Called for all of them.
pub(crate) fn seen(h: HWND, made: bool) {
    let who = WATCHED.load(SeqCst);
    if who == 0 || crate::wins::pid(h) != who {
        return;
    }
    if class(h) == CLASSIC {
        // Here and not later: it must not be seen for a moment.
        at_once(h, true);
        veil(h);
    } else if class(h).starts_with(PAINTER) {
        veil(h);
        return;
    } else if made || !OWN.load(SeqCst) || !own_menu(h) {
        return;
    }
    if !made {
        if let Some(to) = TO.lock().unwrap().as_ref() {
            let _ = to.send(Cmd::Look(id(h)));
        }
    }
}
/// No more of this. What is out of sight comes back.
pub fn stop() {
    WATCHED.store(0, SeqCst);
    *TO.lock().unwrap() = None;
    restore();
}

thread_local!(static ASK: Option<IUIAutomation> = unsafe {
    CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_ALL).ok().inspect(|a| {
        if let Ok(a) = a.cast::<IUIAutomation2>() {
            let _ = a.SetConnectionTimeout(500);
            let _ = a.SetTransactionTimeout(500);
        }
    })
});

/// How to press an entry.
#[derive(Clone)]
enum Way {
    /// The menu, and the place in it.
    Classic(isize, u32),
    Own(IUIAutomationElement),
}
struct Level {
    window: isize,
    /// The number of its menu.
    menu: u64,
}
#[derive(Default)]
struct Read {
    /// The entries there are; their number is the place here and one more.
    ways: Vec<(u64, Way)>,
    /// Menus behind entries: their number, the one they open from, and how.
    subs: Vec<(u64, u64, Way)>,
}

fn classic(menu: u64, r: &mut Read) -> Option<Vec<Entry>> {
    let m = HMENU(menu as _);
    let n = unsafe { GetMenuItemCount(Some(m)) };
    let mut all = vec![];
    for i in 0..u32::try_from(n).ok()?.min(300) {
        let mut b = [0u16; 300];
        let mut x = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING,
            dwTypeData: PWSTR(b.as_mut_ptr()),
            cch: b.len() as u32 - 1,
            ..Default::default()
        };
        unsafe { GetMenuItemInfoW(m, i, true, &mut x) }.ok()?;
        if x.fType.contains(MFT_SEPARATOR) {
            all.push(Entry::default());
            continue;
        }
        let label = plain(&crate::util::text(&b));
        // One that is only a picture cannot be told.
        if label.is_empty() {
            return None;
        }
        let (way, sub) = (Way::Classic(menu as isize, i), x.hSubMenu.0 as u64);
        let mut e = Entry { label, off: x.fState.0 & MFS_DISABLED.0 != 0, ticked: x.fState.contains(MFS_CHECKED), ..Default::default() };
        if sub != 0 {
            e.sub = sub;
            r.subs.retain(|s| s.0 != sub);
            r.subs.push((sub, menu, way));
        } else {
            r.ways.push((menu, way));
            e.id = r.ways.len() as u32;
        }
        all.push(e);
    }
    Some(all)
}

/// What is in a menu that draws itself, the way a screen reader gets it. `None` when it is no menu, or has more in it.
/// `early` when there is nothing in it yet.
fn own(h: HWND, menu: u64, r: &mut Read, early: &mut bool) -> Option<Vec<Entry>> {
    ASK.with(|a| unsafe {
        let a = a.as_ref()?;
        let want = a.CreateCacheRequest().ok()?;
        for p in [
            UIA_ControlTypePropertyId,
            UIA_NamePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsInvokePatternAvailablePropertyId,
            UIA_ExpandCollapseExpandCollapseStatePropertyId,
            UIA_IsExpandCollapsePatternAvailablePropertyId,
            UIA_ToggleToggleStatePropertyId,
            UIA_IsTogglePatternAvailablePropertyId,
        ] {
            want.AddProperty(p).ok()?;
        }
        let all = a.ElementFromHandle(h).ok()?.FindAllBuildCache(TreeScope_Descendants, &a.ControlViewCondition().ok()?, &want).ok()?;
        *early = all.Length().ok()? == 0;
        let yes = |e: &IUIAutomationElement, p| e.GetCachedPropertyValue(p).ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false);
        let number = |e: &IUIAutomationElement, p| e.GetCachedPropertyValue(p).ok().and_then(|v| i32::try_from(&v).ok()).unwrap_or(-1);
        let (mut out, mut end, mut lines, mut fresh) = (vec![], None, false, Read::default());
        for i in 0..all.Length().ok()?.min(200) {
            let e = all.GetElement(i).ok()?;
            match e.CachedControlType().ok()? {
                k if k == UIA_MenuItemControlTypeId => {
                    let label = plain(&e.CachedName().ok()?.to_string());
                    let at = e.CachedBoundingRectangle().ok()?;
                    if label.is_empty() {
                        return None;
                    }
                    // A gap between two of them is a line that nobody mentions.
                    if !lines && end.is_some_and(|y| at.top - y >= 4) {
                        out.push(Entry::default());
                    }
                    end = Some(at.bottom);
                    // 3: it could open something, but has nothing.
                    let more = yes(&e, UIA_IsExpandCollapsePatternAvailablePropertyId) && number(&e, UIA_ExpandCollapseExpandCollapseStatePropertyId) != 3;
                    let mut x = Entry {
                        label,
                        off: !e.CachedIsEnabled().is_ok_and(|b| b.as_bool()),
                        ticked: yes(&e, UIA_IsTogglePatternAvailablePropertyId) && number(&e, UIA_ToggleToggleStatePropertyId) == 1,
                        ..Default::default()
                    };
                    if more {
                        x.sub = menu * 1000 + fresh.subs.len() as u64 + 1;
                        fresh.subs.push((x.sub, menu, Way::Own(e)));
                    } else {
                        if !x.off && !yes(&e, UIA_IsInvokePatternAvailablePropertyId) {
                            return None;
                        }
                        fresh.ways.push((menu, Way::Own(e)));
                        x.id = (r.ways.len() + fresh.ways.len()) as u32;
                    }
                    out.push(x);
                }
                k if k == UIA_SeparatorControlTypeId => {
                    lines = true;
                    out.push(Entry::default());
                }
                k if [UIA_EditControlTypeId, UIA_DocumentControlTypeId, UIA_ListControlTypeId, UIA_SliderControlTypeId, UIA_ButtonControlTypeId, UIA_TabControlTypeId, UIA_TreeControlTypeId]
                    .contains(&k) =>
                {
                    return None
                }
                _ => {}
            }
        }
        if out.iter().all(Entry::line) {
            return None;
        }
        r.ways.extend(fresh.ways);
        r.subs.retain(|s| !fresh.subs.iter().any(|f| f.0 == s.0));
        r.subs.extend(fresh.subs);
        Some(out)
    })
}

/// The thread that takes the clicks.
static CLICKS: AtomicU32 = AtomicU32::new(0);
/// An ordinary menu closes as soon as a button goes down anywhere else, also over ours. So while one is open, clicks on
/// our windows are kept from Windows and brought there by hand.
fn clicks(on: bool) {
    thread_local!(static KEPT: Cell<Option<(u32, isize)>> = const { Cell::new(None) });
    unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            let m = w.0 as u32;
            if code == HC_ACTION as i32 && matches!(m, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP) {
                let at = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
                let to = match m {
                    WM_LBUTTONDOWN | WM_RBUTTONDOWN => Some(WindowFromPoint(at)).filter(|h| crate::wins::pid(*h) == std::process::id()),
                    // A release goes where the press went.
                    _ => KEPT.take().filter(|k| k.0 == m - 1).map(|k| hwnd(k.1)),
                };
                if let Some(h) = to {
                    if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                        KEPT.set(Some((m, id(h))));
                    }
                    let mut o = POINT::default();
                    let _ = ClientToScreen(h, &mut o);
                    let (x, y) = ((at.x - o.x) as u16 as u32, (at.y - o.y) as u16 as u32);
                    let _ = PostMessageW(Some(h), m, WPARAM(0), LPARAM((y << 16 | x) as i32 as isize));
                    return LRESULT(1);
                }
            }
            CallNextHookEx(None, code, w, l)
        }
    }
    let old = CLICKS.swap(0, SeqCst);
    if old != 0 {
        let _ = unsafe { PostThreadMessageW(old, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
    if !on {
        return;
    }
    let (tx, rx) = channel();
    crate::util::thread("menu clicks", move || unsafe {
        let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0);
        CLICKS.store(GetCurrentThreadId(), SeqCst);
        let _ = tx.send(());
        let mut m = MSG::default();
        while h.is_ok() && GetMessageW(&mut m, None, 0, 0).as_bool() {}
        if let Ok(h) = h {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let _ = rx.recv_timeout(Duration::from_millis(500));
}

struct Open {
    turn: u32,
    pid: u32,
    classic: bool,
    levels: Vec<Level>,
    read: Read,
    since: Instant,
    shown: bool,
}
impl Open {
    fn root(&self) -> HWND {
        hwnd(self.levels[0].window)
    }
    fn there(&self) -> bool {
        let h = self.root();
        visible(h) && crate::wins::pid(h) == self.pid
    }
    /// Have this menu open, and none behind it. Its window.
    fn level(&mut self, menu: u64) -> Option<HWND> {
        if let Some(n) = self.levels.iter().position(|l| l.menu == menu) {
            if n + 1 < self.levels.len() {
                let first = &self.levels[n + 1];
                if self.classic {
                    ask(hwnd(self.levels[n].window), MN_CLOSEHIERARCHY, 0)?;
                } else if let Some((_, _, Way::Own(e))) = self.read.subs.iter().find(|s| s.0 == first.menu) {
                    let _ = unsafe { e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).and_then(|p| p.Collapse()) };
                }
                self.levels.truncate(n + 1);
            }
            return Some(hwnd(self.levels[n].window));
        }
        let (_, from, way) = self.read.subs.iter().find(|s| s.0 == menu).cloned()?;
        let before = self.level(from)?;
        let mut found = None;
        match way {
            Way::Classic(m, pos) => {
                self.select(before, m, pos)?;
                ask(before, MN_OPENHIERARCHY, 0)?;
                until(600, || {
                    found = windows_of(w!("#32768")).into_iter().find(|h| visible(*h) && crate::wins::pid(*h) == self.pid && ask(*h, MN_GETHMENU, 0) == Some(menu as usize));
                    found.is_some()
                });
                veil(found?);
            }
            Way::Own(e) => {
                let _ = unsafe { e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).and_then(|p| p.Expand()) };
                until(600, || {
                    found = all_of(self.pid).into_iter().find(|h| own_menu(*h) && !self.levels.iter().any(|l| l.window == id(*h)));
                    found.is_some()
                });
                away(found?);
            }
        }
        self.levels.push(Level { window: id(found?), menu });
        found
    }
    /// Mark an entry, and make sure that it is the one.
    fn select(&self, h: HWND, menu: isize, pos: u32) -> Option<()> {
        ask(h, MN_SELECTITEM, pos as usize)?;
        let marked = || unsafe { GetMenuState(HMENU(menu as _), pos, MF_BYPOSITION) };
        (marked() != u32::MAX && marked() & MFS_HILITE.0 != 0).then_some(())
    }
    fn press(&mut self, n: u32) -> Option<()> {
        let (menu, way) = self.read.ways.get((n as usize).checked_sub(1)?).cloned()?;
        let h = self.level(menu)?;
        match way {
            Way::Classic(m, pos) => {
                self.select(h, m, pos)?;
                key(h, 13);
            }
            Way::Own(e) => {
                unsafe { e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) }.ok()?;
                // Some do it and stay open.
                if !until(250, || !self.there()) {
                    self.close();
                }
            }
        }
        Some(())
    }
    /// As if Esc was pressed, once for every menu that is open.
    fn close(&self) {
        for l in self.levels.iter().rev() {
            key(hwnd(l.window), 27);
        }
        if !until(300, || !self.there()) {
            let _ = unsafe { PostMessageW(Some(self.root()), if self.classic { WM_CANCELMODE } else { WM_CLOSE }, WPARAM(0), LPARAM(0)) };
        }
    }
    fn read(&mut self, menu: u64, h: HWND) -> Option<Vec<Entry>> {
        if self.classic {
            return classic(menu, &mut self.read);
        }
        let mut all = None;
        // One that has only just come may not know its entries yet.
        until(350, || {
            let mut early = false;
            all = own(h, menu, &mut self.read, &mut early);
            all.is_some() || !early
        });
        all
    }
}
fn all_of(pid: u32) -> Vec<HWND> {
    let mut to: (u32, Vec<HWND>) = (pid, vec![]);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let to = unsafe { &mut *(l.0 as *mut (u32, Vec<HWND>)) };
        if visible(h) && crate::wins::pid(h) == to.0 {
            to.1.push(h);
        }
        TRUE
    }
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut to as *mut _ as isize)) };
    to.1
}

fn look(h: HWND, pid: u32, turn: u32) -> Option<(Open, Sheet)> {
    let is = class(h) == CLASSIC;
    let mut at = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut at) };
    if !visible(h) || !(if is { veil(h) } else { own_menu(h) && away(h) }) {
        return None;
    }
    let menu = if is { ask(h, MN_GETHMENU, 0).filter(|m| *m != 0).map(|m| m as u64) } else { Some(1) };
    let mut o = Open { turn, pid, classic: is, levels: vec![Level { window: id(h), menu: menu.unwrap_or(0) }], read: Read::default(), since: Instant::now(), shown: false };
    let all = menu.and_then(|m| o.read(m, h)).map(tidy).filter(|a| !a.is_empty());
    let Some(all) = all else {
        give(h);
        return None;
    };
    Some((o, Sheet { turn, window: id(h) as u64, at: (at.left, at.top), all, ..Default::default() }))
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    *TO.lock().unwrap() = Some(tx.clone());
    crate::util::thread("menus", move || run(rx, post));
    tx
}
fn run(rx: Receiver<Cmd>, post: Post<Event>) {
    let mut open: Option<Open> = None;
    let mut wait: Option<(u32, Instant)> = None;
    let mut turn = FIRST;
    let over = |o: &mut Option<Open>| {
        if let Some(o) = o.take() {
            WATCHED.store(0, SeqCst);
            // Also when it is closed: Windows may use the same window for the next one.
            clicks(false);
            restore();
            post(Event::Gone(o.turn));
        }
    };
    loop {
        let cmd = match (&open, wait) {
            (Some(_), _) => rx.recv_timeout(TURN),
            (_, Some((_, t))) => rx.recv_timeout((t + COMING).saturating_duration_since(Instant::now())),
            _ => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mine = |o: &&mut Open, t: u32| o.turn == t;
        match cmd {
            Ok(Cmd::Watch(pid, right)) => {
                over(&mut open);
                if pid != 0 && pid != std::process::id() {
                    wait = Some((pid, Instant::now()));
                    // A window that comes after the left button is hardly ever a menu.
                    OWN.store(right, SeqCst);
                    WATCHED.store(pid, SeqCst);
                }
            }
            Ok(Cmd::Look(w)) => {
                if let (None, Some((pid, _))) = (&open, wait) {
                    if let Some((o, sheet)) = look(hwnd(w), pid, turn + 1) {
                        turn += 1;
                        wait = None;
                        clicks(o.classic);
                        post(Event::Open(sheet));
                        open = Some(o);
                    } else {
                        give(hwnd(w));
                    }
                }
            }
            Ok(Cmd::Shown(t)) => {
                if let Some(o) = open.as_mut().filter(|o| mine(o, t)) {
                    o.shown = true;
                }
            }
            Ok(Cmd::Under(t, sub)) => {
                if let Some(o) = open.as_mut().filter(|o| mine(o, t)) {
                    let all = o.level(sub).and_then(|h| o.read(sub, h)).map(tidy);
                    match all {
                        Some(all) => post(Event::Open(Sheet { turn: t, sub, window: o.levels[0].window as u64, all, ..Default::default() })),
                        None => over(&mut open),
                    }
                }
            }
            Ok(Cmd::Do(t, n)) => {
                if let Some(o) = open.as_mut().filter(|o| mine(o, t)) {
                    if o.press(n).is_none() {
                        // It is seen again, and can be used as it is.
                        over(&mut open);
                    }
                }
            }
            Ok(Cmd::Close(t)) => {
                if let Some(o) = open.as_mut().filter(|o| mine(o, t)) {
                    o.close();
                    over(&mut open);
                }
            }
            Ok(Cmd::Back(t)) => {
                if open.as_mut().filter(|o| mine(o, t)).is_some() {
                    over(&mut open);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                over(&mut open);
                break;
            }
        }
        if wait.is_some_and(|w| w.1.elapsed() >= COMING) {
            wait = None;
            if open.is_none() {
                WATCHED.store(0, SeqCst);
                restore();
            }
        }
        if open.as_ref().is_some_and(|o| !o.there() || !o.shown && o.since.elapsed() > PATIENCE) {
            over(&mut open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_small_windows_without_a_frame_may_be_menus() {
        let (popup, top) = (WS_POPUP.0 | WS_VISIBLE.0, WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0);
        for c in ["Qt6121QWindowPopupSaveBits", "Chrome_WidgetWin_1", "WindowsForms10.Window.20808.app.0.1", "HwndWrapper[a;;b]"] {
            assert!(draws_itself(c, popup, top, 200, 300), "{c}");
            assert!(!draws_itself(c, popup, 0, 200, 300), "an ordinary window of the app");
            assert!(!draws_itself(c, popup | WS_CAPTION.0, top, 200, 300));
            assert!(!draws_itself(c, popup, top, 1200, 800));
        }
        assert!(!draws_itself("Qt6121QWindowIcon", popup, top, 200, 300));
        assert!(!draws_itself("OneDriveReactNativeWin32WindowClass", popup, top, 360, 640));
    }
}
