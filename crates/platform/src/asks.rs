//! The question boxes of Windows and of other programs: a few words and some buttons. One that is understood completely
//! is made invisible and told on, so that it can be shown in the style of the shell. It stays open, keeps the keyboard, and
//! is answered with its own buttons. Whatever has anything else in it, or belongs to a program with more rights than
//! ours, is left exactly as it is. No program is changed, and none is waited for long.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id};
use crate::Post;
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Button {
    /// Its window.
    pub id: isize,
    pub label: String,
    /// What Enter presses.
    pub main: bool,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Question {
    pub window: isize,
    pub title: String,
    /// Its paragraphs, from top to bottom.
    pub text: Vec<String>,
    /// A sign like the one for a warning.
    pub sign: Option<Pixels>,
    /// A picture of what it is about.
    pub picture: Option<Pixels>,
    pub buttons: Vec<Button>,
    /// Something to tick, like "do not ask again".
    pub ticks: Option<(Button, bool)>,
    /// Which part has the keyboard.
    pub focus: isize,
    /// Its middle on the desktop.
    pub at: (i32, i32),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// It is invisible now. Without an answer that it is shown, it comes back.
    Asked(Question),
    /// Answered, gone, or visible again.
    Over(isize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// This window has come, or has come to the front.
    Look(isize),
    /// Its question is on the screen.
    Shown(isize),
    /// Press this button of it.
    Press(isize, isize),
    /// Let it be seen again.
    Back(isize),
}

const MARK: PCWSTR = w!("MyShellAsks");
/// So often a question that is open is looked at again: it may change, or go.
const TURN: Duration = Duration::from_millis(60);
/// So long it may take to show it.
const PATIENCE: Duration = Duration::from_millis(1200);
/// A box is gone after one of its buttons, or it has more to say.
const ANSWERED: Duration = Duration::from_millis(900);

pub(crate) fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
fn style(h: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(h, GWL_STYLE) as u32 }
}
fn send(h: HWND, m: u32, w: usize, l: isize) -> Option<usize> {
    let mut r = 0;
    unsafe { (SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, 120, Some(&mut r)).0 != 0).then_some(r) }
}
fn words(h: HWND) -> Option<String> {
    let mut b = vec![0u16; 2100];
    let n = send(h, WM_GETTEXT, b.len(), b.as_mut_ptr() as isize)?;
    // Longer than anybody asks something.
    (n < 2000).then(|| String::from_utf16_lossy(&b[..n]).replace("\r\n", "\n").replace('\r', "\n").trim().to_string())
}
fn place(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}
/// `&Yes` is Yes, and `&&` a real one.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut c = s.chars();
    while let Some(x) = c.next() {
        out.extend(if x == '&' { c.next() } else { Some(x) });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Nothing,
    Words,
    Sign,
    Picture,
    Press,
    Tick,
}
/// What a visible part of a box is. `None`: something else, so the box is not ours to show.
fn part(class: &str, style: u32, empty: bool) -> Option<Part> {
    let kind = style & 0x1f;
    Some(match class.to_ascii_lowercase().as_str() {
        // Left, centred, right, simple, and without wrapping.
        "static" if matches!(kind, 0 | 1 | 2 | 0xb | 0xc) => {
            if empty {
                Part::Nothing
            } else {
                Part::Words
            }
        }
        "static" if kind == 3 => Part::Sign,
        "static" if kind == 0xe => Part::Picture,
        // Frames and lines.
        "static" if matches!(kind, 4..=9 | 0x10..=0x12) => Part::Nothing,
        // With a picture instead of words it is something else.
        "button" if style & 0xc0 != 0 || empty => return None,
        "button" if matches!(kind & 0xf, 0 | 1 | 0xe | 0xf) => Part::Press,
        "button" if matches!(kind & 0xf, 2 | 3) => Part::Tick,
        _ => return None,
    })
}
/// Two texts next to each other are a table, and as one list they would make no sense.
fn a_column(r: &[RECT]) -> bool {
    r.iter().enumerate().all(|(i, a)| r[i + 1..].iter().all(|b| a.bottom <= b.top + 2 || b.bottom <= a.top + 2))
}

pub(crate) fn children(h: HWND) -> Vec<HWND> {
    let mut out = vec![];
    let mut last = None;
    while let Ok(c) = unsafe { FindWindowExW(Some(h), last, None, None) } {
        if c.is_invalid() || out.len() > 60 {
            break;
        }
        out.push(c);
        last = Some(c);
    }
    out
}
pub(crate) fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() }
}
fn focus(h: HWND) -> isize {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(h, None), &mut g) };
    id(g.hwndFocus)
}
/// Could it be a question at all? Costs next to nothing.
fn a_box(h: HWND) -> bool {
    let s = style(h);
    class(h) == "#32770" && visible(h) && s & (WS_CHILD | WS_THICKFRAME | WS_MINIMIZE).0 == 0 && s & WS_CAPTION.0 == WS_CAPTION.0
}
/// Newer boxes are drawn in one piece, except for their buttons.
fn newer(h: HWND) -> Option<HWND> {
    children(h).into_iter().find(|c| visible(*c) && class(*c) == "DirectUIHWND")
}

/// What does not change while it is open, and takes longer to find out.
#[derive(Clone, Default)]
struct Known {
    sign: Option<Pixels>,
    picture: Option<Pixels>,
    /// The words of a newer box.
    text: Vec<String>,
}
pub(crate) fn button(h: HWND, main: Option<HWND>) -> Option<Button> {
    let label = plain(&words(h)?);
    (!label.is_empty()).then(|| Button { id: id(h), label, main: main == Some(h), enabled: style(h) & WS_DISABLED.0 == 0 })
}
/// The button Enter presses: the one the box names, unless another one has the keyboard.
fn main_of(h: HWND, all: &[HWND], focus: isize) -> Option<HWND> {
    let has = all.iter().copied().find(|b| id(*b) == focus);
    has.or_else(|| {
        let r = send(h, 0x400, 0, 0)?;
        // DC_HASDEFID
        (r >> 16 == 0x534b).then(|| unsafe { GetDlgItem(Some(h), (r & 0xffff) as i32) }.ok()).flatten().filter(|b| all.contains(b))
    })
}
fn read(h: HWND, known: Option<&Known>) -> Option<(Question, Known)> {
    if !a_box(h) {
        return None;
    }
    let (title, focus, at) = (words(h)?, focus(h), place(h));
    let mut q = Question { window: id(h), title, focus, at: ((at.left + at.right) / 2, (at.top + at.bottom) / 2), ..Default::default() };
    let (mut k, mut press, mut tick) = (known.cloned().unwrap_or_default(), vec![], vec![]);
    if let Some(d) = newer(h) {
        // Every button sits in a holder of its own.
        for holder in children(d).into_iter().filter(|c| visible(*c)) {
            for c in children(holder).into_iter().filter(|c| visible(*c)) {
                match part(&class(c), style(c), false)? {
                    Part::Press => press.push(c),
                    Part::Tick => tick.push(c),
                    _ => return None,
                }
            }
        }
        if known.is_none() {
            (k.text, k.sign) = tell(h, press.len() + tick.len())?;
        }
        q.text.clone_from(&k.text);
    } else {
        let mut texts = vec![];
        for c in children(h).into_iter().filter(|c| visible(*c)) {
            if children(c).iter().any(|c| visible(*c)) {
                return None;
            }
            let (class, style) = (class(c), style(c));
            if class == "SysLink" {
                let t = words(c)?;
                if t.contains('<') {
                    return None;
                }
                texts.push((place(c), t));
                continue;
            }
            let t = words(c)?;
            match part(&class, style, t.is_empty())? {
                Part::Nothing => {}
                Part::Words => texts.push((place(c), if style & 0x80 == 0 { plain(&t) } else { t })),
                Part::Sign if known.is_none() => {
                    let icon = send(c, STM_GETICON, 0, 0)?;
                    if k.sign.is_some() {
                        return None;
                    }
                    k.sign = image::from_hicon(HICON(icon as _));
                    // It has a sign, and it cannot be shown.
                    k.sign.as_ref()?;
                }
                Part::Picture if known.is_none() => {
                    if k.picture.is_some() {
                        return None;
                    }
                    k.picture = Some(crop(h, place(c))?);
                }
                Part::Sign | Part::Picture => {}
                Part::Press => press.push(c),
                Part::Tick => tick.push(c),
            }
        }
        texts.sort_by_key(|t| t.0.top);
        if !a_column(&texts.iter().map(|t| t.0).collect::<Vec<_>>()) {
            return None;
        }
        q.text = texts.into_iter().map(|t| t.1).collect();
    }
    let main = main_of(h, &press, focus);
    press.sort_by_key(|b| (place(*b).top, place(*b).left));
    for b in press {
        q.buttons.push(button(b, main)?);
    }
    if let [t] = tick[..] {
        q.ticks = Some((button(t, None)?, send(t, BM_GETCHECK, 0, 0)? == 1));
    }
    let long: usize = q.text.iter().map(|t| t.chars().count()).sum();
    let labels = q.buttons.iter().all(|b| b.label.chars().count() <= 60 && !b.label.contains('\n'));
    if tick.len() > 1 || !(1..=4).contains(&q.buttons.len()) || long == 0 || long > 1200 || !labels {
        return None;
    }
    (q.sign, q.picture) = (k.sign.clone(), k.picture.clone());
    Some((q, k))
}

thread_local!(static ASK: Option<IUIAutomation> = unsafe {
    CoCreateInstance::<_, IUIAutomation>(&CUIAutomation8, None, CLSCTX_ALL).ok().inspect(|a| {
        // A program that hangs must not keep its box invisible.
        if let Ok(a) = a.cast::<IUIAutomation2>() {
            let _ = a.SetConnectionTimeout(400);
            let _ = a.SetTransactionTimeout(400);
        }
    })
});
/// The words and the sign of a newer box, the way a screen reader gets them. `None` when there is more in it than that.
fn tell(h: HWND, pressable: usize) -> Option<(Vec<String>, Option<Pixels>)> {
    let (mut text, mut sign, mut can) = (vec![], None, 0);
    ASK.with(|a| unsafe {
        let a = a.as_ref()?;
        let want = a.CreateCacheRequest().ok()?;
        for p in [UIA_ControlTypePropertyId, UIA_NamePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsOffscreenPropertyId] {
            want.AddProperty(p).ok()?;
        }
        let all = a.ElementFromHandle(newer(h)?).ok()?.FindAllBuildCache(TreeScope_Descendants, &a.ControlViewCondition().ok()?, &want).ok()?;
        for i in 0..all.Length().ok()?.min(80) {
            let e = all.GetElement(i).ok()?;
            let (kind, name) = (e.CachedControlType().ok()?, e.CachedName().map(|n| n.to_string()).unwrap_or_default());
            if e.CachedIsOffscreen().is_ok_and(|o| o.as_bool()) {
                continue;
            }
            match kind {
                k if k == UIA_TextControlTypeId => text.push(name.trim().replace('\r', "")),
                k if k == UIA_ImageControlTypeId => {
                    if sign.is_some() {
                        return None;
                    }
                    sign = Some(crop(h, e.CachedBoundingRectangle().ok()?)?);
                }
                k if k == UIA_ButtonControlTypeId || k == UIA_CheckBoxControlTypeId => can += 1,
                k if k == UIA_PaneControlTypeId || k == UIA_GroupControlTypeId => {}
                _ => return None,
            }
        }
        Some(())
    })?;
    text.retain(|t| !t.is_empty());
    // One without a window of its own could not be pressed, like the one for more details.
    (can == pressable).then_some((text, sign))
}

/// A part of what a window shows. What has the colour of its background there becomes clear.
pub(crate) fn crop(h: HWND, r: RECT) -> Option<Pixels> {
    let all = place(h);
    let (w, t) = (all.right - all.left, all.bottom - all.top);
    if w <= 0 || t <= 0 || w > 4000 || t > 4000 {
        return None;
    }
    let p = unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let b = CreateCompatibleBitmap(screen, w, t);
        let old = SelectObject(dc, b.into());
        // PW_RENDERFULLCONTENT
        let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        SelectObject(dc, old);
        let p = ok.then(|| image::from_hbitmap(b)).flatten();
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        p?
    };
    let (x0, y0, x1, y1) = ((r.left - all.left).max(0), (r.top - all.top).max(0), (r.right - all.left).min(w), (r.bottom - all.top).min(t));
    if x1 - x0 < 4 || y1 - y0 < 4 {
        return None;
    }
    let part: Vec<u8> = (y0..y1).flat_map(|y| p.bgra[(y * w + x0) as usize * 4..(y * w + x1) as usize * 4].iter().copied()).collect();
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    Some(Pixels { w: w as u32, h: h as u32, bgra: cut_out(part, w, h) })
}
/// Clear what has the colour of the corner and is connected with the edge. The same colour further in belongs to the picture.
fn cut_out(mut p: Vec<u8>, w: usize, h: usize) -> Vec<u8> {
    let back = [p[0], p[1], p[2]];
    let mut next: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
    p.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
    while let Some(i) = next.pop() {
        let q = &mut p[i * 4..][..4];
        if q[3] == 0 || q.iter().zip(back).any(|(a, b)| a.abs_diff(b) > 2) {
            continue;
        }
        q.fill(0);
        let x = i % w;
        next.extend([(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), i.checked_sub(w), (i + w < w * h).then_some(i + w)].into_iter().flatten());
    }
    p
}

/// While Windows opens a box with its animation, it goes on showing it, invisible or not. So one that is only being made
/// is told to appear at once; one that is not ours to show moves as usual afterwards.
pub(crate) fn at_once(h: HWND, on: bool) {
    let on = BOOL::from(on);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, size_of::<BOOL>() as u32) };
}
/// Whether all its parts are of a kind that can be shown. Asks nobody, so it takes no time.
fn may_be(h: HWND) -> bool {
    a_box(h) && (newer(h).is_some() || children(h).into_iter().filter(|c| visible(*c)).all(|c| class(c) == "SysLink" || part(&class(c), style(c), false).is_some()))
}
/// Make it invisible, if it lets us. One that is see-through in a way of its own is left alone.
pub(crate) fn take(h: HWND) -> bool {
    // It may come from another of our readers, hidden already.
    if crate::popups::veiled(h) && !unsafe { GetPropW(h, MARK) }.is_invalid() {
        return true;
    }
    let layered = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_LAYERED.0 != 0;
    if layered || unsafe { SetPropW(h, MARK, Some(HANDLE(1 as _))) }.is_err() {
        return false;
    }
    crate::popups::veil(h, true);
    let gone = crate::popups::veiled(h);
    if !gone {
        give(h);
    }
    gone
}
pub(crate) fn give(h: HWND) {
    unsafe {
        if GetPropW(h, MARK).is_invalid() {
            return;
        }
        crate::popups::veil(h, false);
        let _ = RemovePropW(h, MARK);
        let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}
/// Show every box that is still invisible because of us. From any process.
pub(crate) fn restore() {
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        if matches!(class(h).as_str(), "#32770" | crate::works::CLASS) {
            give(h);
        }
        TRUE
    }
    let _ = unsafe { EnumWindows(Some(each), LPARAM(0)) };
}

static TO: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);
/// A window is being made. Called for all of them, and for their parts.
pub(crate) fn made(h: HWND) {
    if class(h) == "#32770" && style(h) & WS_CHILD.0 == 0 && TO.lock().unwrap().is_some() {
        at_once(h, true);
    }
}
/// A window has come or come to the front. Called for all of them.
pub(crate) fn seen(h: HWND) {
    if let Some(to) = TO.lock().unwrap().as_ref().filter(|_| class(h) == "#32770") {
        let _ = to.send(Cmd::Look(id(h)));
    }
}
/// No more of this. What is invisible comes back.
pub fn stop() {
    *TO.lock().unwrap() = None;
    restore();
}

struct Open {
    q: Question,
    known: Known,
    since: Instant,
    shown: bool,
    pressed: Option<Instant>,
}
pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    *TO.lock().unwrap() = Some(tx.clone());
    crate::util::thread("questions", move || {
        let mine = std::process::id();
        let mut open: Option<Open> = None;
        // Those nobody wants to see from us, until they come to the front again.
        let mut left: HashMap<isize, Instant> = HashMap::new();
        loop {
            let cmd = if open.is_some() { rx.recv_timeout(TURN) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let over = |o: &mut Option<Open>| {
                if let Some(o) = o.take() {
                    give(hwnd(o.q.window));
                    post(Event::Over(o.q.window));
                }
            };
            match cmd {
                Ok(Cmd::Look(w)) => {
                    let h = hwnd(w);
                    left.retain(|_, t| t.elapsed() < Duration::from_millis(300));
                    let other = open.as_ref().is_none_or(|o| o.q.window != w);
                    let mut pid = 0;
                    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
                    // Only the one in front, so that nothing covers what the user is doing.
                    if other && pid != mine && !left.contains_key(&w) && a_box(h) && !crate::picks::has(h) && unsafe { GetForegroundWindow() } == h {
                        // Hidden first and read then: its program may be slow to answer.
                        let taken = may_be(h) && take(h);
                        match taken.then(|| read(h, None)).flatten() {
                            Some((q, known)) => {
                                over(&mut open);
                                post(Event::Asked(q.clone()));
                                open = Some(Open { q, known, since: Instant::now(), shown: false, pressed: None });
                            }
                            // The list of files with the same names is read elsewhere, and stays hidden for that.
                            None if crate::picks::hand_over(h) => {}
                            None => {
                                give(h);
                                at_once(h, false);
                            }
                        }
                    }
                }
                Ok(Cmd::Shown(w)) => {
                    if let Some(o) = open.as_mut().filter(|o| o.q.window == w) {
                        o.shown = true;
                    }
                }
                Ok(Cmd::Press(w, b)) => {
                    if let Some(o) = open.as_mut().filter(|o| o.q.window == w && o.pressed.is_none()) {
                        // Only what it had when it was read, and still has.
                        let there = o.q.buttons.iter().any(|x| x.id == b && x.enabled);
                        let tick = o.q.ticks.as_ref().is_some_and(|t| t.0.id == b);
                        if (there || tick) && unsafe { IsChild(hwnd(w), hwnd(b)) }.as_bool() {
                            let _ = unsafe { PostMessageW(Some(hwnd(b)), BM_CLICK, WPARAM(0), LPARAM(0)) };
                            o.pressed = there.then(Instant::now);
                        }
                    }
                }
                Ok(Cmd::Back(w)) => {
                    if open.as_ref().is_some_and(|o| o.q.window == w) {
                        left.insert(w, Instant::now());
                        over(&mut open);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    over(&mut open);
                    break;
                }
            }
            let Some(o) = open.as_mut() else { continue };
            let h = hwnd(o.q.window);
            let late = !o.shown && o.since.elapsed() > PATIENCE || o.pressed.is_some_and(|t| t.elapsed() > ANSWERED);
            if late || unsafe { GetForegroundWindow() } != h {
                over(&mut open);
                continue;
            }
            match read(h, Some(&o.known)) {
                Some((q, _)) => {
                    if q != o.q {
                        o.q = q.clone();
                        post(Event::Asked(q));
                    }
                }
                None => over(&mut open),
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::StationsAndDesktops::*;

    #[test]
    fn only_boxes_that_are_understood() {
        assert_eq!((part("Static", 0x5002_2080, false), part("Static", 0x5000_0243, true)), (Some(Part::Words), Some(Part::Sign)));
        assert_eq!((part("Button", 0x5001_0001, false), part("Button", 0x5001_0003, false)), (Some(Part::Press), Some(Part::Tick)));
        // Somewhere to type, a choice, a part a program paints itself, a button with a picture.
        for (c, s) in [("Edit", 0), ("ComboBox", 3), ("Static", 0xd), ("Button", 9), ("Button", 0xb), ("Button", 0x40), ("SysListView32", 0)] {
            assert_eq!(part(c, s, false), None, "{c} {s:x}");
        }
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        assert!(a_column(&[r(0, 0, 90, 15), r(60, 15, 90, 30), r(60, 30, 90, 60)]) && !a_column(&[r(0, 0, 40, 15), r(60, 5, 90, 20)]));
        assert_eq!((plain("&Yes"), plain("Save && close")), ("Yes".into(), "Save & close".into()));
    }

    #[test]
    fn a_picture_keeps_what_is_inside_of_it() {
        let (o, x) = ([240, 240, 240, 0], [9, 9, 9, 0]);
        let ring = [o, o, o, o, o, o, x, x, x, o, o, x, o, x, o, o, x, x, x, o, o, o, o, o, o].concat();
        let clear: Vec<bool> = cut_out(ring, 5, 5).chunks(4).map(|q| q[3] == 0).collect();
        assert!(clear.iter().enumerate().all(|(i, c)| *c != ((1..4).contains(&(i % 5)) && (1..4).contains(&(i / 5)))));
    }

    /// On a desktop nobody sees, so it disturbs nobody.
    #[test]
    fn a_box_is_read_hidden_and_answered() {
        unsafe {
            let d = CreateDesktopW(w!("MyShellAsksTest"), None, None, Default::default(), 0x1000_0000, None).unwrap();
            let on = d.0 as isize;
            let answer = std::thread::spawn(move || {
                SetThreadDesktop(HDESK(on as _)).unwrap();
                MessageBoxW(None, w!("Some words && more\nand a second line"), w!("A title"), MB_YESNOCANCEL | MB_ICONWARNING | MB_DEFBUTTON2)
            });
            std::thread::spawn(move || {
                SetThreadDesktop(HDESK(on as _)).unwrap();
                let t = Instant::now();
                let h = loop {
                    if let Ok(h) = FindWindowW(w!("#32770"), w!("A title")) {
                        if visible(h) {
                            break h;
                        }
                    }
                    assert!(t.elapsed() < Duration::from_secs(5), "no box");
                    std::thread::sleep(Duration::from_millis(5));
                };
                std::thread::sleep(Duration::from_millis(100));
                let t = Instant::now();
                let (q, known) = read(h, None).unwrap();
                println!("read in {:?}", t.elapsed());
                assert_eq!((q.title.as_str(), q.text.join("|").as_str()), ("A title", "Some words && more\nand a second line"));
                assert_eq!(q.buttons.iter().map(|b| (b.main, b.enabled)).collect::<Vec<_>>(), [(false, true), (true, true), (false, true)]);
                assert!(q.sign.is_some() && q.picture.is_none() && q.ticks.is_none());
                assert_eq!(read(h, Some(&known)).unwrap().0, q);
                assert!(take(h) && take(h) && crate::popups::veiled(h));
                // What the guard does when the program is gone.
                restore();
                assert!(!crate::popups::veiled(h) && GetPropW(h, MARK).is_invalid());
                PostMessageW(Some(hwnd(q.buttons[1].id)), BM_CLICK, WPARAM(0), LPARAM(0)).unwrap();
            })
            .join()
            .unwrap();
            assert_eq!(answer.join().unwrap(), IDNO);
            CloseDesktop(d).unwrap();
        }
    }
}
