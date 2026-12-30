//! Round buttons to minimise, maximise and close windows of other programs. Windows paints its own, and there is no way to
//! give those another shape. So a small window lies exactly above them. It takes the clicks itself, or the square light of
//! the real ones would be seen when the window goes. Only to the one in the middle the mouse goes through, as Windows offers
//! places for the window there, but not where the title bar is glass and would show it. Programs that paint their own title bar are asked where their buttons are, as Windows
//! asks them when the mouse is above, and the small window has the colour of their bar.
use crate::last::Last;
use crate::util;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the title bar is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bar {
    Black,
    Glass,
    /// Painted by the program itself.
    Own,
}
/// The colour of a black one.
const BLACK: [f32; 3] = [11.0, 12.0, 16.0];
/// Behind the signs on glass.
const DARK: [f32; 3] = [20.0, 21.0, 25.0];
/// The line around such a window.
const EDGE: [f32; 3] = [40.0, 42.0, 48.0];
/// Windows moves a window that is made large or small for so long; the buttons come after that.
const SETTLE: Duration = Duration::from_millis(230);

pub struct Buttons {
    thread: u32,
    want: Arc<Mutex<Vec<(isize, Bar)>>>,
}
impl Buttons {
    pub fn new() -> Buttons {
        let want: Arc<Mutex<Vec<(isize, Bar)>>> = Arc::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let list = want.clone();
        util::thread("buttons", move || run(list, tx));
        Buttons { thread: rx.recv_timeout(Duration::from_secs(2)).unwrap_or(0), want }
    }
    /// These windows have round buttons, and no others.
    pub fn set(&self, all: Vec<(isize, Bar)>) {
        let Ok(mut w) = self.want.lock() else { return };
        *w = all;
        // Also when they are the same: it looks again whether all of them are in their place.
        unsafe { drop(PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0))) }
    }
}
impl Default for Buttons {
    fn default() -> Self {
        Buttons::new()
    }
}
impl Drop for Buttons {
    fn drop(&mut self) {
        unsafe { drop(PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0))) }
    }
}

/// Whether Windows paints the title bar of this window: then what belongs to the program begins below it.
pub fn plain(h: isize) -> bool {
    unsafe {
        let (h, mut r, mut p) = (HWND(h as _), RECT::default(), POINT::default());
        let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
        let k = GetDpiForWindow(h).max(96) as i32;
        style.contains(WS_CAPTION | WS_SYSMENU) && GetWindowRect(h, &mut r).is_ok() && ClientToScreen(h, &mut p).as_bool() && (p.y - r.top) * 96 / k >= 26
    }
}

/// Where the real buttons are on the screen, and what they are like.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Real {
    at: [i32; 4],
    /// The window without what belongs to its shadow.
    size: (i32, i32),
    look: Look,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Look {
    w: i32,
    h: i32,
    dpi: u32,
    /// Three, or only the one to close it.
    n: usize,
    off: [bool; 3],
    large: bool,
    active: bool,
    bar: Bar,
    /// Counts how often the colour of its own bar was another one.
    tone: u32,
    /// As much more is covered at the left: the light of some real ones reaches a little further.
    pad: i32,
}
/// Where a program has its own buttons: how far their right side is from that of the window, their top from its top, how wide each is, how high, and how many.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    right: i32,
    top: i32,
    each: i32,
    h: i32,
    n: usize,
}
/// What lies on each place of a line, seen from the right: 0 nothing, 1 to 3 the buttons as Windows has them, from the left,
/// 4 where the window is made larger.
fn spots(line: &[u8]) -> Option<(i32, i32, usize)> {
    let run = |b: u8| {
        let a = line.iter().position(|v| *v == b)?;
        let e = line.iter().rposition(|v| *v == b)?;
        Some((a as i32, e as i32 + 1))
    };
    let close = run(3)?;
    // The button is painted up to the edge, also where the mouse would pull at the window. Otherwise there is a gap.
    let start = if close.0 <= 4 || line[..close.0 as usize].iter().all(|v| *v == 4) { 0 } else { close.0 };
    match (run(2), run(1)) {
        (Some(large), Some(small)) => {
            // All next to each other and about as wide.
            let each = (small.1 - start) / 3;
            let mid = |r: (i32, i32)| (r.0 + r.1) / 2;
            let fits = |r: (i32, i32), i: i32| (mid(r) - (start + each * i + each / 2)).abs() <= each / 5;
            (fits(large, 1) && fits(small, 2) && fits((start, close.1), 0)).then_some((start, each, 3))
        }
        (None, None) => Some((start, close.1 - start, 1)),
        _ => None,
    }
}
/// A line of places, with as few questions as possible: wide steps, and small ones only where something else begins.
fn probe(n: usize, ask: impl Fn(usize) -> Option<u8>) -> Option<Vec<u8>> {
    const WIDE: usize = 8;
    let mut line = vec![ask(0)?];
    while line.len() < n {
        let (at, last) = (line.len(), line[line.len() - 1]);
        let far = ask(at + WIDE - 1)?;
        if far == last {
            line.extend([last; WIDE]);
            continue;
        }
        for i in (0..WIDE).step_by(2) {
            let v = ask(at + i)?;
            line.extend([v, v]);
        }
    }
    Some(line)
}
/// So long a program may take for all answers together.
const PATIENCE: Duration = Duration::from_millis(150);
/// Windows needs so long to let one fade away.
const HAZE: Duration = Duration::from_millis(300);
/// The windows within this one at that place.
fn inside(h: HWND, at: POINT) -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let (at, all) = &mut *(l.0 as *mut (POINT, Vec<HWND>));
        let mut r = RECT::default();
        if IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && PtInRect(&r, *at).as_bool() {
            all.push(h);
        }
        BOOL((all.len() < 12) as i32)
    }
    let mut out = (at, vec![]);
    unsafe { _ = EnumChildWindows(Some(h), Some(each), LPARAM(&mut out as *mut _ as isize)) };
    out.1
}
/// Ask the program. One that does not answer at once is not asked any further.
fn ask(h: HWND, seen: &RECT, dpi: u32) -> Option<Spot> {
    let px = |v: i32| v * dpi as i32 / 96;
    let until = Instant::now() + PATIENCE;
    unsafe {
        let hit = |to: HWND, x: i32, y: i32| -> Option<u8> {
            // All other buttons wait as well.
            if Instant::now() > until {
                return None;
            }
            let mut v = 0usize;
            let at = LPARAM(((y as u32 & 0xffff) << 16 | (x as u32 & 0xffff)) as isize);
            if SendMessageTimeoutW(to, WM_NCHITTEST, WPARAM(0), at, SMTO_ABORTIFHUNG | SMTO_BLOCK, 40, Some(&mut v)).0 == 0 {
                return None;
            }
            Some(match v as u32 {
                HTMINBUTTON => 1,
                HTMAXBUTTON => 2,
                HTCLOSE => 3,
                HTRIGHT | HTTOPRIGHT => 4,
                _ => 0,
            })
        };
        // Some have a window of its own there, just for this.
        let mid = POINT { x: seen.right - px(20), y: seen.top + px(14) };
        let to = std::iter::once(h).chain(inside(h, mid)).find(|w| hit(*w, mid.x, mid.y) == Some(3))?;
        let line = probe(px(200) as usize, |i| hit(to, seen.right - 1 - i as i32, mid.y))?;
        let (right, each, n) = spots(&line)?;
        let x = seen.right - right - each / 2;
        // Some answer by how far it is from the right alone.
        let mut whole = RECT::default();
        let _ = GetWindowRect(to, &mut whole);
        let ends = |from: i32, step: i32| (0..px(40)).find(|i| !(whole.top..whole.bottom).contains(&(from + i * step)) || hit(to, x, from + i * step) != Some(3));
        let (up, down) = (ends(mid.y, -1).unwrap_or(px(14)), ends(mid.y, 1)?);
        // The edge at the top belongs to the size of the window.
        let top = if mid.y - up - seen.top <= px(10) { 0 } else { mid.y - up + 1 - seen.top };
        let h = mid.y + down - seen.top - top;
        (each >= px(24) && each <= px(70) && (px(20)..=px(60)).contains(&h)).then_some(Spot { right, top, each, h, n })
    }
}
/// The colour of each row of the bar, right beside the buttons. `None` if something else lies there.
fn ground(of: isize, at: &[i32; 4], px: i32) -> Option<Vec<[u8; 3]>> {
    let (w, h, x) = (8 * px / 96, at[3] - at[1], at[0] - 10 * px / 96);
    unsafe {
        for y in [at[1] + h / 3, at[3] - 2] {
            let there = WindowFromPoint(POINT { x: x + w / 2, y });
            if GetAncestor(there, GA_ROOT).0 as isize != of {
                return None;
            }
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let mut rows = None;
        if let Ok(b) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let was = SelectObject(dc, b.into());
            if BitBlt(dc, 0, 0, w, h, Some(screen), x, at[1], SRCCOPY).is_ok() {
                let all = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
                rows = Some(all.chunks(w as usize).map(usual).collect());
            }
            SelectObject(dc, was);
            let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        rows.map(calm)
    }
}
/// The colour in the middle of all, so that a sign that reaches into it does not count.
fn usual(row: &[u32]) -> [u8; 3] {
    let of = |shift: u32| {
        let mut v: Vec<u8> = row.iter().map(|c| (c >> shift) as u8).collect();
        v.sort_unstable();
        v.get(v.len() / 2).copied().unwrap_or(0)
    };
    [of(16), of(8), of(0)]
}
/// Rows that are far from most others belong to something that lies there, except at the edges.
fn calm(mut rows: Vec<[u8; 3]>) -> Vec<[u8; 3]> {
    let all: Vec<u32> = rows.iter().map(|c| u32::from_be_bytes([0, c[0], c[1], c[2]])).collect();
    let most = usual(&all);
    let n = rows.len();
    for (i, c) in rows.iter_mut().enumerate() {
        if i > 1 && i + 2 < n && (0..3).any(|k| c[k].abs_diff(most[k]) > 28) {
            *c = most;
        }
    }
    rows
}
/// What was found out about a program with its own bar, and for which size of its window.
#[derive(Default)]
struct Known {
    key: Option<((i32, i32), bool, u32)>,
    spot: Option<Spot>,
    rows: Vec<[u8; 3]>,
    tone: u32,
    /// The window has another size since it was asked, and whether it shall be asked now.
    late: bool,
    now: bool,
    /// How often it took too long to answer, and until when it is left alone.
    slow: u32,
    rest: Option<Instant>,
}
impl Known {
    fn ask(&mut self, h: HWND, seen: &RECT, dpi: u32) -> Option<Spot> {
        if self.rest.is_some_and(|r| Instant::now() < r) {
            return None;
        }
        let from = Instant::now();
        let spot = ask(h, seen, dpi);
        self.answered(spot.is_some(), from.elapsed());
        spot
    }
    /// All others wait while one is asked. So a slow one has its peace, each time for longer.
    fn answered(&mut self, well: bool, took: Duration) {
        self.slow = if well || took < PATIENCE / 2 { 0 } else { self.slow + 1 };
        self.rest = (self.slow > 0).then(|| Instant::now() + Duration::from_millis(500 << self.slow.min(5)));
    }
}
/// Whether the button to close this window is grey. Its menu must not be asked for: it would be made for us, and when we
/// quit, Windows takes it away from the window, which then cannot be closed any more.
fn stays(h: HWND) -> bool {
    let mut i = TITLEBARINFO { cbSize: size_of::<TITLEBARINFO>() as u32, ..Default::default() };
    unsafe { GetTitleBarInfo(h, &mut i) }.is_ok() && i.rgstate[5] & 1 != 0
}
fn real(h: isize, bar: Bar, known: &mut Known, pulled: bool) -> Option<Real> {
    unsafe {
        let h = HWND(h as _);
        let (mut hidden, mut q, mut w, mut seen) = (0u32, RECT::default(), RECT::default(), RECT::default());
        let get = |what: DWMWINDOWATTRIBUTE, to: *mut core::ffi::c_void, n: usize| DwmGetWindowAttribute(h, what, to, n as u32).is_ok();
        get(DWMWA_CLOAKED, &mut hidden as *mut _ as _, 4);
        let (style, ex) = (WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32), WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32));
        if hidden != 0 || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || bar != Bar::Own && !style.contains(WS_CAPTION | WS_SYSMENU) {
            return None;
        }
        // Tool windows have a small one, some dialogs a question mark, and in some languages they are at the left.
        if ex.0 & (WS_EX_TOOLWINDOW | WS_EX_CONTEXTHELP | WS_EX_LAYOUTRTL).0 != 0 {
            return None;
        }
        GetWindowRect(h, &mut w).ok()?;
        if !get(DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of::<RECT>()) {
            seen = w;
        }
        let dpi = GetDpiForWindow(h).max(96);
        let px = |v: i32| v * dpi as i32 / 96;
        let (size, large) = ((seen.right - seen.left, seen.bottom - seen.top), IsZoomed(h).as_bool());
        if bar == Bar::Own {
            let key = Some((size, large, dpi));
            // It is not asked again and again while somebody makes it larger: they stay at the right. With only another
            // size it is asked a little later, as it is busy right now, and its own would be seen until it answers.
            let fresh = known.key != key && !pulled;
            let other = known.key.is_none_or(|k| (k.1, k.2) != (large, dpi));
            if known.spot.is_none() || fresh && (other || known.now) {
                (known.key, known.spot, known.late) = (key, known.ask(h, &seen, dpi), false);
            } else if fresh {
                known.late = true;
            }
            known.now = false;
            let s = known.spot?;
            let right = seen.right - s.right;
            let pad = px(2);
            let at = [right - s.each * s.n as i32 - pad, seen.top + s.top, right, seen.top + s.top + s.h];
            let look = Look { w: at[2] - at[0], h: s.h, dpi, n: s.n, off: [false; 3], large, active: GetForegroundWindow() == h, bar, tone: known.tone, pad };
            return Some(Real { at, size, look });
        }
        let n = if style.0 & (WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0 != 0 { 3 } else { 1 };
        get(DWMWA_CAPTION_BUTTON_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>());
        let mut at = [w.left + q.left, w.top + q.top, w.left + q.right, w.top + q.bottom];
        let framed = at[2] - at[0] < px(30) * n as i32;
        if framed {
            // The frame of an app from the shop paints them itself, in the same place, whatever its menu says.
            at = [seen.right, seen.top, seen.right, seen.top + px(33)];
        }
        // A window that fills the screen reaches beyond it.
        (at[1], at[2]) = (at[1].max(seen.top), at[2].min(seen.right));
        // On a full screen the last dots belong to it too: that is where the mouse ends up.
        if large && seen.right - at[2] <= px(4) {
            at[2] = seen.right;
        }
        if large {
            // What Windows says of the height is without the part beyond the screen, though a folder window has all of it.
            let key = Some((size, large, dpi));
            if known.key != key || known.now {
                (known.key, known.spot) = (key, known.ask(h, &seen, dpi));
                // It may be busy with its new size.
                known.late = known.spot.is_none();
            }
            known.now = false;
            if let Some(s) = known.spot.filter(|s| s.top == 0) {
                at[3] = at[3].max(at[1] + s.h);
            }
        }
        at[0] = at[2] - px(46) * n as i32;
        let off = [!style.contains(WS_MINIMIZEBOX), !style.contains(WS_MAXIMIZEBOX), !framed && stays(h)];
        let look = Look { w: at[2] - at[0], h: at[3] - at[1], dpi, n, off, large, active: GetForegroundWindow() == h, bar, tone: 0, pad: 0 };
        ((1..=600).contains(&look.w) && (1..=200).contains(&look.h)).then_some(Real { at, size, look })
    }
}

/// One small window.
struct Cover {
    me: HWND,
    bar: Bar,
    real: Option<Real>,
    /// When it may be seen, and how much of it is.
    from: Instant,
    much: f32,
    /// Something about its window is new, and whether somebody pulls at it. There may be a thousand such messages in a second.
    stale: Option<bool>,
    haze: Option<Instant>,
    /// The mouse goes through, and whether its program takes a message from us.
    open: bool,
    near: bool,
    /// The mouse is above, and which button it holds.
    inside: bool,
    held: Option<usize>,
    hot: [f32; 3],
    drawn: Option<(Look, [u8; 3], u8)>,
    known: Known,
    /// How often it was looked at in vain.
    tries: u32,
}
struct State {
    all: HashMap<isize, Cover>,
    /// Somebody pulls at this window.
    pulled: isize,
    /// A window is fading away until then, and would be in the colours that are taken from the screen.
    haze: Option<Instant>,
    /// The picture of one that is being closed.
    last: Option<Last>,
    /// Threads whose windows are followed.
    threads: HashMap<u32, HWINEVENTHOOK>,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State { all: HashMap::new(), pulled: 0, haze: None, last: None, threads: HashMap::new() });
}
thread_local! {
    /// What was heard since the last time.
    static NEWS: RefCell<Vec<(u32, isize)>> = const { RefCell::new(vec![]) };
}
/// A program with its own bar is looked at now and then, as nobody tells when it has another colour. At first more often: it may not be ready yet.
const LOOK: usize = 1;
const SOON: u32 = 120;
const SELDOM: u32 = 1000;
const CLASS: PCWSTR = w!("MyShellButtons");

fn run(want: Arc<Mutex<Vec<(isize, Bar)>>>, ready: std::sync::mpsc::Sender<u32>) {
    unsafe {
        let mut m = MSG::default();
        // This makes the queue, or the first message would be lost.
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let me = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        let hooks: Vec<_> = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ]
        .into_iter()
        .map(|(a, b)| SetWinEventHook(a, b, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS))
        .collect();
        let _ = ready.send(GetCurrentThreadId());
        'all: loop {
            let busy = STATE.with(|s| s.try_borrow().is_ok_and(|s| s.last.as_ref().is_some_and(Last::waits) || s.all.values().any(Cover::busy)));
            if !busy && !GetMessageW(&mut m, None, 0, 0).as_bool() {
                break;
            }
            let mut have = !busy;
            // Not for as long as there are any, or it would never come to the rest.
            for _ in 0..200 {
                if !std::mem::take(&mut have) && !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
                match m.message {
                    WM_QUIT => break 'all,
                    WM_APP if m.hwnd.is_invalid() => {
                        let all = want.lock().map(|w| w.clone()).unwrap_or_default();
                        with(|s| s.sync(&all));
                    }
                    _ => {
                        DispatchMessageW(&m);
                    }
                }
            }
            let news = NEWS.with(|n| n.try_borrow_mut().map(|mut n| std::mem::take(&mut *n)).unwrap_or_default());
            with(|s| {
                news.into_iter().for_each(|(ev, h)| s.hear(ev, h));
                let waits = s.waits();
                for (h, c) in &mut s.all {
                    // Not in between, as it may have to wait for an answer.
                    if let Some(pulled) = c.stale.take_if(|_| !waits) {
                        c.place(*h, pulled);
                    }
                    c.step(*h);
                }
            });
            if busy && DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        with(|s| s.sync(&[]));
        hooks.into_iter().for_each(|h| _ = UnhookWinEvent(h));
    }
}
fn with(f: impl FnOnce(&mut State)) {
    STATE.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            f(&mut s)
        }
    })
}
/// Only writes it down: it may come in the middle of something.
unsafe extern "system" fn event(_: HWINEVENTHOOK, ev: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    let order = matches!(ev, EVENT_SYSTEM_FOREGROUND | EVENT_OBJECT_REORDER);
    if order && (ev == EVENT_SYSTEM_FOREGROUND || h == GetDesktopWindow()) || !order && object == OBJID_WINDOW.0 {
        NEWS.with(|n| {
            if let Ok(mut n) = n.try_borrow_mut() {
                let one = (if order { EVENT_OBJECT_REORDER } else { ev }, h.0 as isize);
                // It comes while the thread waits for a message, and does not end that by itself.
                if n.is_empty() {
                    drop(PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)));
                }
                if n.last() != Some(&one) {
                    n.push(one);
                }
            }
        });
    }
}
impl State {
    /// Whether a window that is being closed is still there. When it goes, all that belongs to it goes in the same moment.
    fn waits(&mut self) -> bool {
        let Some(l) = self.last.as_mut().filter(|l| l.waits()) else { return false };
        l.look();
        let (waits, of) = (l.waits(), l.of);
        if !waits {
            self.hazy();
            if let Some(c) = self.all.get_mut(&of) {
                c.away();
            }
        }
        waits
    }
    fn hazy(&mut self) {
        self.haze = Some(Instant::now() + HAZE);
        self.all.values_mut().for_each(|c| c.haze = self.haze);
    }
    fn hear(&mut self, ev: u32, id: isize) {
        if let Some(l) = &mut self.last {
            match ev {
                EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_CLOAKED | EVENT_SYSTEM_MINIMIZESTART if l.of == id => l.go(),
                // It has a question first.
                _ if l.asks() => self.last = None,
                _ => {}
            }
        }
        match ev {
            // Another window came to the front, or the order of the windows is new.
            EVENT_OBJECT_REORDER => return self.all.values_mut().for_each(|c| _ = c.stale.get_or_insert(false)),
            EVENT_SYSTEM_MOVESIZESTART => self.pulled = id,
            EVENT_SYSTEM_MOVESIZEEND => self.pulled = 0,
            _ => {}
        }
        if matches!(ev, EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_CLOAKED | EVENT_SYSTEM_MINIMIZESTART) && self.all.contains_key(&id) {
            self.hazy();
        }
        let pulled = self.pulled == id;
        let Some(c) = self.all.get_mut(&id) else { return };
        match ev {
            // They fly away; what lies above has to go first.
            EVENT_SYSTEM_MINIMIZESTART | EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_CLOAKED => c.away(),
            _ => c.stale = Some(pulled),
        }
    }
    fn sync(&mut self, all: &[(isize, Bar)]) {
        self.all.retain(|h, c| {
            let stay = all.contains(&(*h, c.bar));
            if !stay {
                unsafe { drop(DestroyWindow(c.me)) };
            }
            stay
        });
        for (h, bar) in all {
            if !self.all.contains_key(h) {
                let Ok(me) = make() else { continue };
                self.all.insert(
                    *h,
                    Cover {
                        me,
                        bar: *bar,
                        real: None,
                        from: Instant::now(),
                        much: 0.0,
                        stale: None,
                        haze: self.haze,

                        open: false,
                        near: near(*h),
                        inside: false,
                        held: None,
                        hot: [0.0; 3],
                        drawn: None,
                        known: Known::default(),
                        tries: 0,
                    },
                );
                if *bar == Bar::Own {
                    unsafe { SetTimer(Some(me), LOOK, SOON, None) };
                }
            }
        }
        let now: Vec<u32> = self.all.keys().map(|h| unsafe { GetWindowThreadProcessId(HWND(*h as _), None) }).filter(|t| *t != 0).collect();
        self.threads.retain(|t, k| {
            let stay = now.contains(t);
            if !stay {
                unsafe { _ = UnhookWinEvent(*k) };
            }
            stay
        });
        for t in now {
            // Places are told for everything that moves, the pointer included, so only these are listened to.
            let e = EVENT_OBJECT_LOCATIONCHANGE;
            self.threads.entry(t).or_insert_with(|| unsafe { SetWinEventHook(e, e, None, Some(event), 0, t, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) });
        }
        self.all.iter_mut().for_each(|(h, c)| c.place(*h, false));
    }
}
/// Whether we may send something to this window. Programs with the rights of an administrator hear nothing from us.
fn near(h: isize) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut pid)) };
    !crate::wins::elevated(pid)
}
/// The picture of a closed window has done its work, or that window stays.
pub(crate) fn over() {
    with(|s| s.last = None);
}
fn make() -> Result<HWND> {
    unsafe {
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(ex, CLASS, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None)
    }
}
impl Cover {
    /// Something moves, or soon will.
    fn busy(&self) -> bool {
        self.real.is_some() && (self.inside || self.much < 1.0 || self.hot.iter().any(|h| *h > 0.0))
    }
    fn away(&mut self) {
        if self.real.take().is_some() {
            unsafe { _ = ShowWindow(self.me, SW_HIDE) };
        }
        // Also when the mouse is above right now: it would never be noticed again.
        self.through(false);
        (self.much, self.inside, self.held, self.hot) = (0.0, false, None, [0.0; 3]);
        self.from = Instant::now() + SETTLE;
    }
    /// The window has moved, or what lies above it has.
    fn place(&mut self, of: isize, pulled: bool) {
        let was = self.known.late;
        let Some(mut r) = real(of, self.bar, &mut self.known, pulled) else { return self.away() };
        if self.known.late && !was {
            self.soon();
        }
        if self.bar == Bar::Own && !self.tone(of, &mut r) {
            return self.away();
        }
        // Windows shows its own picture of it for a moment when it fills the screen or stops that. With any other size it is just there.
        if self.real.is_some_and(|was| was.look.large != r.look.large) && !pulled {
            self.away();
        }
        let moved = self.real.is_none_or(|was| was.at != r.at);
        self.real = Some(r);
        if self.much == 0.0 {
            return;
        }
        unsafe {
            // Right above its window, and below everything that is above that.
            let above = GetWindow(HWND(of as _), GW_HWNDPREV).unwrap_or_default();
            let mut how = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
            let mut after = above;
            if above == self.me {
                how |= SWP_NOZORDER;
            } else {
                let top = |h: HWND| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
                let mine = top(HWND(of as _));
                if above.is_invalid() || top(above) != mine {
                    after = if mine { HWND_TOPMOST } else { HWND_TOP };
                }
            }
            if moved || above != self.me {
                let _ = SetWindowPos(self.me, Some(after), r.at[0], r.at[1], 0, 0, how);
            }
        }
        self.draw();
    }
    fn soon(&mut self) {
        if self.tries >= 12 || self.bar != Bar::Own {
            unsafe { SetTimer(Some(self.me), LOOK, SOON, None) };
        }
        self.tries = 0;
    }
    /// The colour of its bar, if it can be seen now. Without any there is nothing to show.
    fn tone(&mut self, of: isize, r: &mut Real) -> bool {
        let known = self.known.rows.len() == r.look.h as usize;
        if known && self.haze.is_some_and(|h| Instant::now() < h) {
            // It looks again soon after.
            self.soon();
        } else if let Some(rows) = ground(of, &r.at, r.look.dpi as i32) {
            if rows != self.known.rows {
                self.known.rows = rows;
                self.known.tone += 1;
            }
        }
        r.look.tone = self.known.tone;
        self.known.rows.len() == r.look.h as usize
    }
    /// Now and then.
    fn look(&mut self, of: isize) {
        self.tries += 1;
        if self.tries == 12 {
            unsafe { SetTimer(Some(self.me), LOOK, SELDOM, None) };
        }
        if self.known.late && !self.haze.is_some_and(|h| Instant::now() < h) {
            self.known.now = true;
            self.place(of, false);
        }
        if self.bar != Bar::Own {
            // Its colour is known. It is only asked for as long as there is no answer.
            if !self.known.late || self.tries >= 12 {
                unsafe { _ = KillTimer(Some(self.me), LOOK) };
            }
            return;
        }
        let Some(mut r) = self.real else {
            if self.tries < 40 {
                self.stale = Some(false);
            }
            return;
        };
        if self.much == 1.0 && (self.tries < 12 || r.look.active) && self.tone(of, &mut r) {
            self.real = Some(r);
            self.draw();
        }
    }
    /// One picture of the screen later.
    fn step(&mut self, of: isize) {
        let Some(r) = self.real else { return };
        if self.much < 1.0 {
            if Instant::now() < self.from {
                return;
            }
            let first = self.much == 0.0;
            self.much = (self.much + 0.09).min(1.0);
            if first {
                self.place(of, true);
                unsafe { _ = ShowWindow(self.me, SW_SHOWNOACTIVATE) };
            }
        }
        let mut on = None;
        if self.inside {
            let mut p = POINT::default();
            let over = unsafe {
                let _ = GetCursorPos(&mut p);
                let w = WindowFromPoint(p);
                w == self.me || GetAncestor(w, GA_ROOT).0 as isize == of
            };
            on = slot(&r, (p.x, p.y)).filter(|_| over);
            if self.held.is_none() {
                self.inside = on.is_some();
                self.through(on.is_some_and(|i| self.passes(&r, i, (p.x, p.y))));
            }
        }
        for (i, h) in self.hot.iter_mut().enumerate() {
            let to = if on == Some(i) && !r.look.off[i] { 1.0 } else { 0.0 };
            *h += (to - *h).clamp(-0.09, 0.13);
        }
        self.draw();
    }
    /// Whether the real button gets the mouse. Only the one in the middle does, as Windows offers places for the window
    /// there. The others would light up below ours, and be seen when the window goes.
    fn passes(&self, r: &Real, on: usize, p: (i32, i32)) -> bool {
        let px = |v: i32| v * r.look.dpi as i32 / 96;
        // At the corner of a window its size is changed.
        let edge = !r.look.large && (p.1 - r.at[1] < px(5) || r.at[2] - p.0 <= px(6));
        self.bar != Bar::Glass && (on == 1 || !self.near || r.look.off[on] || edge)
    }
    fn through(&mut self, on: bool) {
        if std::mem::replace(&mut self.open, on) != on {
            unsafe {
                let ex = GetWindowLongW(self.me, GWL_EXSTYLE) as u32;
                SetWindowLongW(self.me, GWL_EXSTYLE, (if on { ex | WS_EX_TRANSPARENT.0 } else { ex & !WS_EX_TRANSPARENT.0 }) as i32);
            }
        }
    }
    fn draw(&mut self) {
        let Some(r) = self.real else { return };
        let down = self.inside && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
        let hot = self.hot.map(|h| (h * if down { 160.0 } else { 255.0 }).round() as u8);
        let much = (self.much * 255.0).round() as u8;
        if self.drawn == Some((r.look, hot, much)) {
            return;
        }
        if show(self.me, &r, &picture(&r.look, hot.map(|h| h as f32 / 255.0), &self.known.rows), much).is_ok() {
            self.drawn = Some((r.look, hot, much));
        }
    }
}
/// The button below this place on the screen, from the left.
fn slot(r: &Real, p: (i32, i32)) -> Option<usize> {
    let [l, t, rr, b] = r.at;
    if !(l..rr).contains(&p.0) || !(t..b).contains(&p.1) {
        return None;
    }
    let l = l + r.look.pad;
    let i = ((p.0 - l).max(0) * r.look.n as i32 / (rr - l).max(1)) as usize;
    Some(if r.look.n == 1 { 2 } else { i.min(2) })
}
fn show(me: HWND, r: &Real, px: &[u32], much: u8) -> Result<()> {
    unsafe {
        let (w, h) = (r.look.w, r.look.h);
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let b = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).inspect_err(|_| _ = DeleteDC(dc))?;
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len().min((w * h) as usize));
        let was = SelectObject(dc, b.into());
        let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: much, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let (at, size, zero) = (POINT { x: r.at[0], y: r.at[1] }, SIZE { cx: w, cy: h }, POINT::default());
        let done = UpdateLayeredWindow(me, None, Some(&at), Some(&size), Some(dc), Some(&zero), COLORREF(0), Some(&how), ULW_ALPHA);
        SelectObject(dc, was);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        done
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        (p.x, p.y)
    };
    let mine = |f: &mut dyn FnMut(isize, &mut Cover)| {
        with(|s| {
            if let Some((of, c)) = s.all.iter_mut().find(|(_, c)| c.me == h) {
                f(*of, c)
            }
        })
    };
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => mine(&mut |_, c| {
            if !std::mem::replace(&mut c.inside, true) {
                let to = c.real.is_some_and(|r| slot(&r, at()).is_some_and(|i| c.passes(&r, i, at())));
                c.through(to);
            }
        }),
        // Where the mouse goes through, only a click comes here that was faster than that.
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            mine(&mut |_, c| (c.inside, c.held) = (true, c.real.and_then(|r| slot(&r, at()).filter(|i| !r.look.off[*i]))));
            SetCapture(h);
        }
        WM_LBUTTONUP => {
            let mut act = None;
            mine(&mut |of, c| {
                let held = c.held.take();
                act = c.real.filter(|r| held.is_some() && slot(r, at()) == held).and_then(|r| Some((of, held?, r.look.large)));
            });
            let _ = ReleaseCapture();
            if let Some((of, i, large)) = act {
                let what = [SC_MINIMIZE, if large { SC_RESTORE } else { SC_MAXIMIZE }, SC_CLOSE][i];
                if i == 2 {
                    // First the picture: one that was not active comes in front of our buttons with the next line.
                    let last = Last::new(of);
                    with(|s| s.last = last);
                    // As a click on it does: it may have a question first.
                    let _ = SetForegroundWindow(HWND(of as _));
                }
                let _ = PostMessageW(Some(HWND(of as _)), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0));
            }
        }
        WM_TIMER if w.0 == LOOK => mine(&mut |of, c| c.look(of)),
        WM_CAPTURECHANGED => mine(&mut |_, c| c.held = None),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// How far a place is from a line, in dots.
fn line(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (d, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0);
    (q.0 - d.0 * t).hypot(q.1 - d.1 * t)
}
/// How far it is from the edge of a box with round corners around the middle; less than 0 inside.
fn round_box(p: (f32, f32), half: f32, r: f32) -> f32 {
    let q = (p.0.abs() - half + r, p.1.abs() - half + r);
    q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - r
}
/// The buttons, 0xAARRGGBB with the colours already as light as their part of it.
fn picture(k: &Look, hot: [f32; 3], rows: &[[u8; 3]]) -> Vec<u32> {
    let s = k.dpi as f32 / 96.0;
    let (w, h) = (k.w as f32, k.h as f32);
    let pad = k.pad as f32;
    let each = (w - pad) / k.n as f32;
    // The corner of the window. A little sharper on the bar of a program, and while the real button is lit, or its red
    // light looks out there.
    let corner = match k.bar {
        _ if hot[2] > 0.0 => 3.0,
        Bar::Own => 5.0,
        _ => 8.0,
    } * s;
    let radius = (12.0 * s).min(h / 2.0 - 1.0);
    let sharp = |d: f32| (0.5 - d).clamp(0.0, 1.0);
    let row = |y: i32| rows.get(y as usize).map_or(BLACK, |c| c.map(f32::from));
    // On a light bar the signs are dark.
    let m = row(k.h / 2);
    let light = k.bar == Bar::Own && m[0] * 0.3 + m[1] * 0.59 + m[2] * 0.11 > 140.0;
    let ink = if light { [0.0; 3] } else { [255.0; 3] };
    let mut out = Vec::with_capacity((k.w * k.h) as usize);
    for y in 0..k.h {
        for x in 0..k.w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = [0.0f32; 4];
            let mut over = |rgb: [f32; 3], a: f32| {
                (0..3).for_each(|i| c[i] = rgb[i] * a + c[i] * (1.0 - a));
                c[3] = a + c[3] * (1.0 - a);
            };
            let (edge, black) = if k.bar == Bar::Own { (row(0), row(y)) } else { (EDGE, BLACK) };
            if k.bar != Bar::Glass {
                // With the round corner of the window and the line around it: the light of the real buttons reaches there.
                let mut fill = |rgb: [f32; 3], e: f32, r: f32| {
                    let (dx, dy) = (px - (w - e - r), (e + r) - py);
                    over(rgb, sharp(if dx > 0.0 && dy > 0.0 { dx.hypot(dy) - r } else { (px - (w - e)).max(e - py) }));
                };
                if k.large {
                    fill(black, 0.0, 0.0);
                } else {
                    let e = s.floor().max(1.0);
                    fill(edge, 0.0, corner);
                    fill(black, e, corner - e);
                }
            }
            let i = (((px - pad).max(0.0) / each) as usize).min(k.n - 1);
            let which = if k.n == 1 { 2 } else { i };
            let q = (px - pad - (i as f32 + 0.5) * each, py - h / 2.0);
            let (on, off) = (hot[which], k.off[which]);
            let disc = sharp(q.0.hypot(q.1) - radius);
            if disc > 0.0 {
                if k.bar == Bar::Glass {
                    // Below the glass lie the real signs, dim and square.
                    over(DARK, disc * 0.86);
                }
                over(ink, disc * if off { 0.05 } else { 0.11 + 0.15 * on });
                if which == 2 {
                    over([232.0, 65.0, 60.0], disc * on);
                }
                let g = 4.5 * s;
                let thick = 0.65 * s;
                let d = match which {
                    0 => line(q, (-g, 0.0), (g, 0.0)) - thick,
                    1 if k.large => {
                        let (a, b) = ((q.0 + 1.2 * s, q.1 - 1.2 * s), (q.0 - 1.2 * s, q.1 + 1.2 * s));
                        let front = round_box(a, g - 1.2 * s, 1.5 * s).abs() - thick;
                        // Only what looks out behind the one in front.
                        let back = if round_box(a, g - 1.2 * s, 1.5 * s) < 1.2 * s { 9.0 } else { round_box(b, g - 1.2 * s, 1.5 * s).abs() - thick };
                        front.min(back)
                    }
                    1 => round_box(q, g, 2.0 * s).abs() - thick,
                    _ => line(q, (-g * 0.9, -g * 0.9), (g * 0.9, g * 0.9)).min(line(q, (-g * 0.9, g * 0.9), (g * 0.9, -g * 0.9))) - thick,
                };
                let strong = if off {
                    0.3
                } else if k.active {
                    1.0
                } else {
                    0.6 + 0.4 * on
                };
                over(if which == 2 && on > 0.5 { [255.0; 3] } else { ink }, sharp(d) * strong);
            }
            let b = |v: f32| v.round().clamp(0.0, 255.0) as u32;
            // The mouse falls through a place with nothing in it, and around the round buttons the square ones would light up.
            let least = if k.bar == Bar::Glass { 1 } else { 0 };
            out.push(b(c[3] * 255.0).max(least) << 24 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn look(bar: Bar) -> Look {
        Look { w: 138, h: 30, dpi: 96, n: 3, off: [false; 3], large: false, active: true, bar, tone: 0, pad: 0 }
    }
    #[test]
    fn the_menu_of_a_window_is_left_alone() {
        unsafe {
            let new = |style| CreateWindowExW(Default::default(), w!("STATIC"), None, style, 0, 0, 300, 200, None, None, None, None).unwrap();
            let h = new(WS_OVERLAPPEDWINDOW);
            assert!(!stays(h));
            // Here it is our own window, so its menu may be asked for.
            let _ = EnableMenuItem(GetSystemMenu(h, false), SC_CLOSE, MF_BYCOMMAND | MF_GRAYED);
            assert!(stays(h));
            let _ = DestroyWindow(h);
        }
        let own = include_str!("buttons.rs").split("mod tests").next().unwrap_or("");
        assert!(!own.contains("GetSystemMenu"));
    }
    #[test]
    fn a_black_bar_is_covered_and_its_corner_is_not() {
        let k = look(Bar::Black);
        let p = picture(&k, [0.0; 3], &[]);
        let at = |x: i32, y: i32| p[(y * k.w + x) as usize];
        assert_eq!(p.len(), 138 * 30);
        assert_eq!(at(0, 29), 0xff0b_0c10);
        assert_eq!((at(137, 0), at(60, 0)), (0, 0xff28_2a30));
        // All of the real signs, ten dots wide around the middle, are gone.
        assert!((15..32).all(|x| (8..23).all(|y| at(x, y) >> 24 == 255)));
    }
    #[test]
    fn glass_is_seen_through_and_only_closing_is_red() {
        let k = look(Bar::Glass);
        let p = picture(&k, [1.0; 3], &[]);
        let at = |x: i32, y: i32| p[(y * k.w + x) as usize];
        // Around the round ones there is nothing to see, but enough for the mouse.
        assert_eq!((at(0, 15), at(46, 15), at(92, 4)), (0x0100_0000, 0x0100_0000, 0x0100_0000));
        let c = at(115, 6);
        assert!(c >> 24 == 255 && (c >> 16 & 255) > 200 && (c & 255) < 90);
        // Never lighter than their part allows, or Windows paints nonsense.
        assert!(p.iter().all(|c| (c >> 16 & 255).max(c >> 8 & 255).max(c & 255) <= (c >> 24) + 1));
    }
    #[test]
    fn a_place_belongs_to_a_button() {
        let r = Real { at: [100, 50, 238, 80], size: (400, 300), look: look(Bar::Black) };
        assert_eq!([slot(&r, (101, 60)), slot(&r, (160, 60)), slot(&r, (237, 79)), slot(&r, (238, 60)), slot(&r, (120, 80))], [Some(0), Some(1), Some(2), None, None]);
        let one = Real { look: Look { n: 1, ..r.look }, ..r };
        assert_eq!(slot(&one, (101, 60)), Some(2));
    }
    fn cover(bar: Bar) -> (HWND, Cover) {
        let of = unsafe { CreateWindowExW(Default::default(), w!("STATIC"), None, WS_OVERLAPPEDWINDOW, 0, 0, 300, 200, None, None, None, None) }.unwrap();
        let me = unsafe { CreateWindowExW(WS_EX_LAYERED, w!("STATIC"), None, WS_POPUP, 0, 0, 1, 1, None, None, None, None) }.unwrap();
        let real = Real { at: [100, 50, 238, 80], size: (238, 300), look: look(bar) };
        let c = Cover {
            me,
            bar,
            real: Some(real),
            from: Instant::now(),
            much: 1.0,
            stale: None,
            haze: None,

            open: false,
            near: true,
            inside: true,
            held: None,
            hot: [0.0; 3],
            drawn: None,
            known: Known::default(),
            tries: 0,
        };
        (of, c)
    }
    fn open(c: &Cover) -> bool {
        unsafe { GetWindowLongW(c.me, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 }
    }
    #[test]
    fn the_mouse_is_noticed_again_after_another_size() {
        let (_, mut c) = cover(Bar::Own);
        c.through(true);
        assert!(open(&c));
        // As after a click on the button that makes the window large, with the mouse still above.
        c.away();
        assert!(!open(&c) && !c.inside && c.real.is_none());
    }
    #[test]
    fn only_the_real_button_in_the_middle_gets_the_mouse() {
        let (_, mut c) = cover(Bar::Own);
        let r = c.real.unwrap();
        assert!(!c.passes(&r, 0, (110, 65)) && c.passes(&r, 1, (160, 65)) && !c.passes(&r, 2, (215, 65)));
        // The corner is for the size of the window, unless it fills the screen.
        assert!(c.passes(&r, 2, (237, 65)) && c.passes(&r, 2, (215, 51)));
        let large = Real { look: Look { large: true, ..r.look }, ..r };
        assert!(!c.passes(&large, 2, (237, 50)));
        // A program that hears nothing from us, and a grey button.
        c.near = false;
        assert!(c.passes(&r, 2, (215, 65)));
        c.near = true;
        assert!(c.passes(&Real { look: Look { off: [false, false, true], ..r.look }, ..r }, 2, (215, 65)));
        assert!(!cover(Bar::Glass).1.passes(&r, 0, (110, 65)));
    }
    #[test]
    fn all_is_covered_on_every_screen() {
        for dpi in [96u32, 120, 144, 168, 192, 240, 288] {
            let px = |v: i32| v * dpi as i32 / 96;
            for (bar, w, h) in [(Bar::Own, px(140), px(32)), (Bar::Own, px(110), px(24)), (Bar::Black, px(138), px(30)), (Bar::Black, px(138), px(22)), (Bar::Own, px(140), px(44))] {
                for large in [false, true] {
                    let k = Look { w, h, dpi, large, pad: if bar == Bar::Own { px(2) } else { 0 }, ..look(bar) };
                    let rows = vec![[30u8, 30, 30]; h as usize];
                    let p = picture(&k, [0.0, 0.0, 1.0], &rows);
                    assert_eq!(p.len(), (w * h) as usize);
                    // Of the real button, which may be lit in red, only the outermost corner of the window is left.
                    let open = p.iter().enumerate().filter(|(_, c)| **c >> 24 < 255).map(|(i, _)| (w - 1 - i as i32 % w, i as i32 / w));
                    let far = open.map(|(x, y)| x.max(y)).max();
                    assert!(if large { far.is_none() } else { far.is_none_or(|f| f <= px(3)) }, "{dpi} {bar:?} {large} {far:?}");
                    // The round one is whole: its colour does not touch the edge of the picture.
                    let red = |c: u32| (c >> 16 & 255) > 200 && (c >> 8 & 255) < 90;
                    assert!(p[..w as usize].iter().chain(&p[(w * (h - 1)) as usize..]).all(|c| !red(*c)), "{dpi} {bar:?}");
                    assert!(p.iter().any(|c| red(*c)));
                }
            }
        }
    }
    #[test]
    fn a_slow_program_has_its_peace() {
        let mut k = Known::default();
        let mut waits = vec![];
        for _ in 0..8 {
            k.answered(false, PATIENCE);
            waits.push(k.rest.unwrap().duration_since(Instant::now()).as_millis());
        }
        assert!(waits[0] > 900 && waits[1] > 1900 && waits[7] < 17_000 && waits.is_sorted_by(|a, b| *a <= *b + 5), "{waits:?}");
        // Nothing is asked meanwhile, and one that is quick again starts anew. One without buttons is no slow one.
        assert_eq!(k.ask(HWND::default(), &RECT::default(), 96), None);
        assert_eq!(k.slow, 8);
        k.answered(true, PATIENCE);
        assert!(k.rest.is_none() && k.slow == 0);
        k.answered(false, Duration::from_millis(3));
        assert!(k.rest.is_none());
    }
    #[test]
    fn a_program_is_not_asked_too_often() {
        for bar in [vec![(4u8, 6usize), (3, 42), (2, 46), (1, 46), (0, 80)], vec![(3, 36), (2, 36), (1, 36), (0, 100)], vec![(0, 10), (3, 24), (2, 24), (1, 24), (0, 130)]] {
            let real: Vec<u8> = bar.iter().flat_map(|(v, n)| vec![*v; *n]).collect();
            let n = std::cell::Cell::new(0);
            let seen = probe(200, |i| {
                n.set(n.get() + 1);
                real.get(i).copied().or(Some(0))
            })
            .unwrap();
            assert!(n.get() < 50, "{}", n.get());
            assert_eq!(spots(&seen).unwrap().2, 3);
            // Not further off than one dot, as with questions about every second place.
            assert!(real.iter().zip(&seen).filter(|(a, b)| a != b).count() <= bar.len());
        }
        assert_eq!(probe(200, |i| (i < 90).then_some(0)), None);
    }
    #[test]
    fn own_buttons_are_found_from_the_right() {
        let line = |a: &[(u8, usize)]| a.iter().flat_map(|(v, n)| vec![*v; *n]).collect::<Vec<u8>>();
        // Chrome, Telegram, and a window that can only be closed.
        assert_eq!(spots(&line(&[(0, 2), (3, 44), (2, 46), (1, 46), (0, 60)])), Some((0, 46, 3)));
        assert_eq!(spots(&line(&[(3, 36), (2, 36), (1, 36), (0, 60)])), Some((0, 36, 3)));
        assert_eq!(spots(&line(&[(3, 46), (0, 100)])), Some((0, 46, 1)));
        // WhatsApp: the button goes on below the edge of the window. A real gap stays one.
        assert_eq!(spots(&line(&[(4, 6), (3, 42), (2, 46), (1, 46), (0, 60)])), Some((0, 46, 3)));
        assert_eq!(spots(&line(&[(4, 4), (0, 6), (3, 36), (2, 36), (1, 36), (0, 60)])), Some((10, 36, 3)));
        // In another order, one missing, or none at all: those stay as they are.
        assert_eq!(spots(&line(&[(3, 46), (1, 46), (2, 46)])), None);
        assert_eq!(spots(&line(&[(3, 46), (2, 46), (0, 90)])), None);
        assert_eq!(spots(&line(&[(0, 200)])), None);
    }
    #[test]
    fn a_bar_of_its_own_keeps_its_colour() {
        let k = look(Bar::Own);
        let light = vec![[240u8, 240, 240]; 30];
        let p = picture(&k, [0.0; 3], &light);
        let at = |x: i32, y: i32| p[(y * k.w + x) as usize];
        assert_eq!(at(0, 15), 0xfff0_f0f0);
        // Dark signs on it.
        assert!(at(23, 15) & 255 < 110);
        // Closing is red on every bar, light or dark, with a light sign.
        for rows in [light.clone(), vec![[30u8, 30, 30]; 30]] {
            let p = picture(&k, [0.0, 0.0, 1.0], &rows);
            let (disc, sign) = (p[(6 * k.w + 115) as usize], p[(15 * k.w + 115) as usize]);
            assert!((disc >> 16 & 255) > 200 && (disc & 255) < 90 && (sign & 255) > 200, "{disc:x} {sign:x}");
        }
        // What lies on a few rows does not count.
        let mut rows = light.clone();
        rows[10] = [20, 90, 200];
        assert_eq!(calm(rows), light);
    }
    /// Wants the numbers of windows in `MYSHELL_WINDOWS`, each with `b` or `g` before it, and for how many seconds.
    #[test]
    #[ignore]
    fn round_buttons_on_windows() {
        let all = std::env::var("MYSHELL_WINDOWS")
            .unwrap()
            .split(',')
            .map(|w| {
                (
                    w[1..].parse().unwrap(),
                    if w.starts_with('g') {
                        Bar::Glass
                    } else if w.starts_with('o') {
                        Bar::Own
                    } else {
                        Bar::Black
                    },
                )
            })
            .collect::<Vec<(isize, Bar)>>();
        all.iter().for_each(|w| println!("{w:?} plain {} {:?}", plain(w.0), real(w.0, w.1, &mut Known::default(), false)));
        let b = Buttons::new();
        b.set(all);
        std::thread::sleep(Duration::from_secs(std::env::var("MYSHELL_SECONDS").unwrap().parse().unwrap()));
    }
}
