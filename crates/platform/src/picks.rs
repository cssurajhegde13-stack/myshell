//! The list in which Windows asks which of two files with the same name to keep. Read and pressed like the window it
//! belongs to (`works.rs`). It has only some twenty files at a time, those around the place it is scrolled to, so the
//! others are collected bit by bit. As files are lost when something goes wrong here, all ticks are read again before the
//! button to go on is pressed, and if they are not what was shown it is not pressed.
use crate::asks::{at_once, button, class, give, take, visible, Button};
use crate::util::{hwnd, id};
use crate::works::{clean, Eyes, Part};
use crate::Post;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Side {
    pub path: String,
    pub date: String,
    pub size: String,
    pub on: bool,
}
/// The new one, and the one that is there already.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pair {
    pub name: String,
    pub sides: [Side; 2],
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Picks {
    pub window: isize,
    pub title: String,
    pub ask: Vec<String>,
    /// To tick all of one side.
    pub heads: [(String, bool); 2],
    /// `None`: not seen yet.
    pub pairs: Vec<Option<Pair>>,
    /// To leave out those that are the same: what it says, whether there are any, whether it is ticked.
    pub same: Option<(String, bool, bool)>,
    /// The first goes on.
    pub buttons: Vec<Button>,
    pub front: bool,
    /// Its middle on the desktop.
    pub at: (i32, i32),
}
/// A box to tick. The side is 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which {
    All(usize),
    One(usize, usize),
    Same,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Now(Box<Picks>),
    Over(isize),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Look(isize),
    /// Tick it, or not. Said this way it cannot end up the other way round.
    Tick(isize, Which, bool),
    /// This button, and what is ticked as far as the user can see.
    Press(isize, isize, Vec<[bool; 2]>),
    Back(isize),
}

const TURN: Duration = Duration::from_millis(200);
const PATIENCE: Duration = Duration::from_millis(700);
/// With more files than that it is better off in its own window.
const MOST: usize = 300;
const HEADS: [&str; 2] = ["eltGlobalSourceCheckbox", "eltGlobalDestinationCheckbox"];
const TILES: [&str; 2] = ["eltTileSourceCheckbox", "eltTileDestinationCheckbox"];

#[derive(Debug, PartialEq, Default)]
struct Found {
    /// What the button to go on says.
    go: String,
    ask: Vec<String>,
    heads: [(String, bool); 2],
    total: usize,
    pairs: Vec<(usize, Pair)>,
    same: Option<(String, bool, bool)>,
}
/// "Conflict 3 of 60": how many there are.
fn last_number(s: &str) -> Option<usize> {
    s.split(|c: char| !c.is_ascii_digit()).rfind(|n| !n.is_empty())?.parse().ok()
}
/// `None`: there is something in it that is not known.
fn sort_out(parts: &[Part]) -> Option<Found> {
    let mut f = Found::default();
    let mut side = 0;
    for p in parts {
        let name = clean(&p.name);
        let now = |f: &mut Found, side: usize, set: &dyn Fn(&mut Side)| f.pairs.last_mut().map(|q| set(&mut q.1.sides[side]));
        match p.id.as_str() {
            "eltHeader" | "eltHeaderDetails" => f.ask.push(name),
            i if HEADS.contains(&i) => f.heads[(i == HEADS[1]) as usize] = (name, p.on),
            i if i.starts_with("eltConflict") => {
                f.total = last_number(&name)?;
                f.pairs.push((i["eltConflict".len()..].parse().ok()?, Pair::default()));
            }
            "eltTileFileName" => f.pairs.last_mut()?.1.name = name,
            i if TILES.contains(&i) => {
                side = (i == TILES[1]) as usize;
                now(&mut f, side, &|s| s.on = p.on)?;
            }
            "eltItemIcon" => now(&mut f, side, &|s| s.path = name.clone())?,
            "eltItemDate" => now(&mut f, side, &|s| s.date = name.clone())?,
            "eltItemSize" => now(&mut f, side, &|s| s.size = name.clone())?,
            "Continue" => f.go = name,
            "eltSkipCheckbox" => f.same = Some((name, p.enabled, p.on)),
            _ => {
                let kind = UIA_CONTROLTYPE_ID(p.kind);
                if [UIA_CheckBoxControlTypeId, UIA_EditControlTypeId, UIA_ComboBoxControlTypeId, UIA_RadioButtonControlTypeId, UIA_GroupControlTypeId].contains(&kind) {
                    return None;
                }
            }
        }
    }
    let known = !f.go.is_empty() && f.heads.iter().all(|h| !h.0.is_empty()) && !f.ask.is_empty() && !f.pairs.is_empty() && f.pairs.iter().all(|(i, p)| *i < f.total && !p.name.is_empty());
    (known && f.total <= MOST).then_some(f)
}
/// Add what is seen now to what is known. Another number of files is another list.
fn merge(pairs: &mut Vec<Option<Pair>>, f: &Found) {
    if pairs.len() != f.total {
        *pairs = vec![None; f.total];
    }
    for (i, p) in &f.pairs {
        pairs[*i] = Some(p.clone());
    }
}

static TO: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);
static OPEN: AtomicIsize = AtomicIsize::new(0);
pub(crate) fn has(h: HWND) -> bool {
    OPEN.load(Relaxed) == id(h)
}
/// Whether it is one of ours. It is invisible already, and we show it again if it is not understood.
pub(crate) fn hand_over(h: HWND) -> bool {
    let owned = unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| class(o) == crate::works::CLASS);
    let to = TO.lock().unwrap();
    let Some(to) = to.as_ref().filter(|_| owned && OPEN.load(Relaxed) == 0) else { return false };
    OPEN.store(id(h), Relaxed);
    if to.send(Cmd::Look(id(h))).is_err() {
        OPEN.store(0, Relaxed);
        return false;
    }
    true
}
pub fn stop() {
    *TO.lock().unwrap() = None;
    crate::asks::restore();
}

/// All windows in it that are seen, those within others too.
fn within(h: HWND, kind: &str) -> Vec<HWND> {
    unsafe extern "system" fn each(c: HWND, l: LPARAM) -> windows::core::BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(c) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    let _ = unsafe { EnumChildWindows(Some(h), Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all.retain(|c| visible(*c) && class(*c) == kind);
    all
}

struct Open {
    h: HWND,
    /// Its first line, which is not among the others.
    head: Option<String>,
    pairs: Vec<Option<Pair>>,
    now: Option<Picks>,
    good: Instant,
    /// Tell what is there even if it is what was told before: the shell has gone ahead.
    again: bool,
    /// See `on_to`.
    was: usize,
}
/// What is ticked, once all of it is known.
pub fn ticked(pairs: &[Option<Pair>]) -> Option<Vec<[bool; 2]>> {
    pairs.iter().map(|p| p.as_ref().map(|p| [p.sides[0].on, p.sides[1].on])).collect()
}
/// Scroll by so many pages; back with less than none.
fn scroll(h: HWND, pages: i32) {
    let Some(bar) = within(h, "ScrollBar").first().copied() else { return };
    let way = if pages < 0 { SB_PAGEUP } else { SB_PAGEDOWN };
    unsafe {
        let Ok(to) = GetParent(bar) else { return };
        for _ in 0..pages.abs() {
            let _ = PostMessageW(Some(to), WM_VSCROLL, WPARAM(way.0 as usize), LPARAM(bar.0 as isize));
        }
        // It answers when it has done all of that.
        let _ = SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None);
    }
}
fn found(eyes: &Eyes, h: HWND) -> Option<Found> {
    sort_out(&eyes.parts(h, true, 900)?)
}
/// Scroll until this file is there.
fn reach(eyes: &Eyes, h: HWND, i: usize) -> Option<()> {
    for _ in 0..60 {
        let f = found(eyes, h)?;
        if i >= f.total {
            return None;
        }
        if f.pairs.iter().any(|p| p.0 == i) {
            return Some(());
        }
        // The first one is always there. Three and a half files are a page.
        let last = f.pairs.last()?.0;
        let first = f.pairs.iter().find(|p| p.0 > 0)?.0;
        scroll(h, if i > last { ((i - last) as i32 / 4).clamp(1, 5) } else { -((first - i) as i32 / 4).clamp(1, 5) });
    }
    None
}
/// Read all of it, from the first to the last.
/// Go to files that are not known yet, the nearest ones first. `was` is where it wanted to go before.
/// About twenty files are there at a time, and a page is three and a half of them.
fn on_to(h: HWND, pairs: &[Option<Pair>], there: &[(usize, Pair)], was: &mut usize) -> Option<()> {
    // The first one is always there.
    let last = there.last()?.0;
    let first = there.iter().find(|p| p.0 > 0).map_or(0, |p| p.0);
    let far = |i: usize| if i > last { i - last } else { first.saturating_sub(i) };
    let to = pairs.iter().enumerate().filter(|(_, p)| p.is_none()).map(|(i, _)| i).min_by_key(|i| far(*i))?;
    // One that was jumped over is gone to in small steps.
    let pages = if to == *was { 1 } else { (far(to) as i32 - 1) / 4 + 5 };
    *was = to;
    scroll(h, if to > last { pages } else { -pages });
    Some(())
}
fn all(eyes: &Eyes, h: HWND) -> Option<Vec<Option<Pair>>> {
    let (mut pairs, mut was) = (vec![], usize::MAX);
    let t = Instant::now();
    loop {
        let f = found(eyes, h)?;
        merge(&mut pairs, &f);
        if pairs.iter().all(|p| p.is_some()) {
            return Some(pairs);
        }
        if t.elapsed() > Duration::from_secs(15) {
            return None;
        }
        on_to(h, &pairs, &f.pairs, &mut was)?;
    }
}
fn tick(eyes: &Eyes, h: HWND, w: Which, on: bool) -> Option<()> {
    if let Which::One(i, _) = w {
        reach(eyes, h, i)?;
    }
    let mut e = eyes.inside(h)?;
    if let Which::One(i, _) = w {
        e = eyes.named(&e, &format!("eltConflict{i}"))?;
    }
    let b = eyes.named(
        &e,
        match w {
            Which::All(s) => HEADS[s],
            Which::One(_, s) => TILES[s],
            Which::Same => "eltSkipCheckbox",
        },
    )?;
    unsafe {
        let t = b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).ok()?;
        if (t.CurrentToggleState().ok()? == ToggleState_On) != on {
            t.Toggle().ok()?;
        }
    }
    Some(())
}
fn head(eyes: &Eyes, h: HWND) -> Option<String> {
    let all = unsafe { eyes.ui.ElementFromHandle(h) }.ok()?;
    let name = unsafe { eyes.named(&all, "eltHeader")?.CurrentName() }.ok()?.to_string();
    Some(clean(&name)).filter(|n| !n.is_empty())
}
fn look(eyes: &Eyes, o: &mut Open) -> Option<(Picks, Vec<(usize, Pair)>)> {
    let f = found(eyes, o.h)?;
    merge(&mut o.pairs, &f);
    let mut buttons: Vec<Button> = within(o.h, "Button").into_iter().filter_map(|c| button(c, None)).collect();
    buttons.sort_by_key(|b| b.label != f.go);
    // One that cannot be read must not look as if it could be answered.
    if buttons.len() != 2 || buttons[0].label != f.go || buttons[1].label == f.go {
        return None;
    }
    let mut r = RECT::default();
    let mut title = [0u16; 200];
    let n = unsafe {
        let _ = GetWindowRect(o.h, &mut r);
        GetWindowTextW(o.h, &mut title) as usize
    };
    let now = Picks {
        window: id(o.h),
        title: clean(&String::from_utf16_lossy(&title[..n])),
        ask: o.head.iter().filter(|h| !f.ask.contains(h)).chain(&f.ask).cloned().collect(),
        heads: f.heads,
        pairs: o.pairs.clone(),
        same: f.same,
        buttons,
        front: unsafe { GetForegroundWindow() } == o.h,
        at: ((r.left + r.right) / 2, (r.top + r.bottom) / 2),
    };
    Some((now, f.pairs))
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    *TO.lock().unwrap() = Some(tx.clone());
    crate::util::thread("file choices", move || {
        let eyes = Eyes::new();
        let mut open: Option<Open> = None;
        let over = |o: &mut Option<Open>, back: bool| {
            if let Some(o) = o.take() {
                give(o.h);
                if back {
                    at_once(o.h, false);
                }
                post(Event::Over(id(o.h)));
            }
            OPEN.store(0, Relaxed);
        };
        loop {
            let more = open.as_ref().is_some_and(|o| o.now.is_none() || o.pairs.iter().any(|p| p.is_none()));
            let wait = match &open {
                Some(_) => rx.recv_timeout(if more { Duration::from_millis(15) } else { TURN }),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match (wait, &eyes) {
                (Ok(Cmd::Look(w)), Some(eyes)) if open.is_none() && take(hwnd(w)) => {
                    open = Some(Open { h: hwnd(w), head: head(eyes, hwnd(w)), pairs: vec![], now: None, good: Instant::now(), again: false, was: usize::MAX });
                }
                (Ok(Cmd::Look(w)), _) if open.as_ref().is_none_or(|o| id(o.h) != w) => {
                    give(hwnd(w));
                    at_once(hwnd(w), false);
                    if open.is_none() {
                        OPEN.store(0, Relaxed);
                    }
                }
                (Ok(Cmd::Tick(w, which, on)), Some(eyes)) => {
                    if let Some(o) = open.as_mut().filter(|o| id(o.h) == w) {
                        o.again = true;
                        if tick(eyes, o.h, which, on).is_some() {
                            match which {
                                Which::All(s) => o.pairs.iter_mut().flatten().for_each(|p| p.sides[s].on = on),
                                // There may be fewer now.
                                Which::Same => o.pairs.clear(),
                                Which::One(..) => {}
                            }
                        }
                    }
                }
                (Ok(Cmd::Press(w, b, ticks)), Some(eyes)) => {
                    if let Some(o) = open.as_mut().filter(|o| id(o.h) == w) {
                        o.again = true;
                        let there = o.now.as_ref().filter(|n| n.buttons.iter().any(|x| x.id == b && x.enabled));
                        let goes_on = there.is_some_and(|n| n.buttons[0].id == b);
                        // What goes on has to be what the user sees.
                        let sure = !goes_on
                            || all(eyes, o.h).is_some_and(|now| {
                                let same = ticked(&now).is_some_and(|t| t == ticks);
                                o.pairs = now;
                                o.good = Instant::now();
                                same
                            });
                        if there.is_some() && sure {
                            let _ = unsafe { PostMessageW(Some(hwnd(b)), BM_CLICK, WPARAM(0), LPARAM(0)) };
                        }
                    }
                }
                (Ok(Cmd::Back(w)), _) if open.as_ref().is_some_and(|o| id(o.h) == w) => over(&mut open, true),
                (Err(RecvTimeoutError::Disconnected), _) => {
                    over(&mut open, true);
                    break;
                }
                _ => {}
            }
            let (Some(o), Some(eyes)) = (open.as_mut(), &eyes) else { continue };
            if !visible(o.h) {
                over(&mut open, false);
                continue;
            }
            match look(eyes, o) {
                Some((p, there)) => {
                    o.good = Instant::now();
                    if std::mem::take(&mut o.again) || o.now.as_ref() != Some(&p) {
                        o.now = Some(p.clone());
                        post(Event::Now(Box::new(p)));
                    }
                    if o.pairs.iter().any(|p| p.is_none()) {
                        on_to(o.h, &o.pairs, &there, &mut o.was);
                    }
                }
                None if o.good.elapsed() > PATIENCE => over(&mut open, true),
                None => {}
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    fn list(first: usize, total: usize) -> Vec<Part> {
        let part = |kind: UIA_CONTROLTYPE_ID, id: &str, name: &str, on| Part { kind: kind.0, id: id.into(), name: name.into(), enabled: true, on, ..Default::default() };
        let (text, tick) = (UIA_TextControlTypeId, UIA_CheckBoxControlTypeId);
        let mut all =
            vec![part(text, "eltHeader", "Which?", false), part(tick, HEADS[0], "Files from a", false), part(text, "eltSourceLabel", "Files from ", false), part(tick, HEADS[1], "Files in b", true)];
        for i in first..first + 2 {
            all.push(part(UIA_GroupControlTypeId, &format!("eltConflict{i}"), &format!("Conflict {} of {total}", i + 1), false));
            all.push(part(text, "eltTileFileName", &format!("{i}.txt"), false));
            for s in [0, 1] {
                all.push(part(tick, TILES[s], "", s == 1));
                all.push(part(UIA_ImageControlTypeId, "eltItemIcon", ["a", "b"][s], false));
                all.push(part(text, "eltItemSize", ["7 bytes", "3 bytes"][s], false));
            }
        }
        all.push(part(UIA_ButtonControlTypeId, "Continue", "Go on", false));
        all.push(part(tick, "eltSkipCheckbox", "Skip 0 files", false));
        all
    }
    #[test]
    fn a_list_is_put_together() {
        let f = sort_out(&list(0, 5)).unwrap();
        assert_eq!((f.total, f.pairs.len(), f.heads[1].1), (5, 2, true));
        let p = &f.pairs[1].1;
        assert_eq!((p.name.as_str(), p.sides[0].path.as_str(), p.sides[0].on, p.sides[1].size.as_str(), p.sides[1].on), ("1.txt", "a", false, "3 bytes", true));
        let mut pairs = vec![];
        merge(&mut pairs, &f);
        merge(&mut pairs, &sort_out(&list(3, 5)).unwrap());
        assert_eq!(pairs.iter().map(|p| p.is_some()).collect::<Vec<_>>(), [true, true, false, true, true]);
        // Another number of files is another list.
        merge(&mut pairs, &sort_out(&list(0, 4)).unwrap());
        assert_eq!(pairs.iter().flatten().count(), 2);
    }
    #[test]
    fn what_is_not_known_stays_as_it_is() {
        let mut odd = list(0, 2);
        odd.push(Part { kind: UIA_EditControlTypeId.0, ..Default::default() });
        assert!(sort_out(&odd).is_none() && sort_out(&list(0, MOST + 1)).is_none() && sort_out(&list(0, 1)).is_none() && sort_out(&[]).is_none());
    }
}
