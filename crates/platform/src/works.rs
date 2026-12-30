//! The window in which Windows copies, moves and deletes files, and asks when it cannot go on. It is all one drawing, so
//! it is read, and its buttons are pressed, the way a screen reader does it. Like the boxes in `asks.rs` it is only
//! invisible while the shell shows it, and what is not understood stays as Windows has it.
use crate::asks::{at_once, crop, give, take};
use crate::image::{trim, Pixels};
use crate::util::{hwnd, id};
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub(crate) const CLASS: &str = "OperationStatusWindow";

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Press {
    /// What Windows calls it.
    pub id: String,
    pub label: String,
    pub focus: bool,
    pub enabled: bool,
}
/// Why it cannot go on by itself.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Halt {
    pub text: Vec<String>,
    pub picture: Option<Pixels>,
    pub buttons: Vec<Press>,
    pub tick: Option<(Press, bool)>,
}
/// One of the things that are going on.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Job {
    pub id: String,
    /// "Deleting 12 items from Pictures".
    pub about: String,
    /// "39% complete", and the same as a number.
    pub summary: String,
    pub done: Option<f32>,
    pub speed: String,
    /// The time and the items that remain, each with what it is called.
    pub rows: Vec<(String, String)>,
    /// What the button to pause it, or to go on, says.
    pub pause: Option<Press>,
    pub cancel: Option<Press>,
    /// The button to pause it says something else than at first.
    pub paused: bool,
    pub halt: Option<Halt>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Work {
    pub window: isize,
    pub title: String,
    pub jobs: Vec<Job>,
    /// Whether it is the window the user is in.
    pub front: bool,
    /// It has opened another window and waits for that one.
    pub waits: bool,
    /// Its middle on the desktop.
    pub at: (i32, i32),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Now(Work),
    Over(isize),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// It has come.
    Look(isize),
    /// Another window is in front.
    Again,
    /// Press this button of this job.
    Press(isize, String, String),
    Back(isize),
}

/// So often it is looked at while something goes on.
const TURN: Duration = Duration::from_millis(200);
/// It is empty for a moment at first, and between a question and what follows.
const PATIENCE: Duration = Duration::from_millis(900);
/// With more of them than that it is better off in its own window.
const JOBS: usize = 3;

#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Part {
    pub kind: i32,
    pub id: String,
    pub name: String,
    pub focus: bool,
    pub enabled: bool,
    pub on: bool,
    pub r: RECT,
}
/// Dates have marks in them that say which way they are read.
pub(crate) fn clean(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\r')).collect()
}
fn percent(s: &str) -> Option<f32> {
    let before = &s[..s.find('%')?].trim_end();
    let from = before.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
    before[from..].parse::<f32>().ok().map(|p| (p / 100.0).clamp(0.0, 1.0))
}
/// Where the picture of the file is: it has no name. Left of its name, and as high as what is said about it.
fn picture_at(parts: &[Part], job: &str) -> Option<RECT> {
    let from = parts.iter().position(|p| p.id == job)?;
    let mine = || parts[from + 1..].iter().take_while(|p| p.kind != UIA_GroupControlTypeId.0);
    let (name, props) = (mine().find(|p| p.id == "eltItemName")?, mine().find(|p| p.id == "eltItemProps")?);
    let left = mine().find(|p| p.id.ends_with("InterruptDescription"))?.r.left;
    (name.r.left - left > 20).then_some(RECT { left, top: name.r.top, right: name.r.left - 2, bottom: props.r.bottom.max(name.r.top + 62) })
}
/// What is going on. `None`: there is something in it that is not known, so it is not ours to show.
fn sort_out(parts: &[Part]) -> Option<Vec<Job>> {
    let mut jobs: Vec<Job> = vec![];
    let (mut label, mut halt) = (None::<String>, Halt::default());
    let end = |jobs: &mut Vec<Job>, halt: &mut Halt| {
        let mut h = std::mem::take(halt);
        if let Some(j) = jobs.last_mut().filter(|_| !h.buttons.is_empty()) {
            if !j.about.is_empty() {
                h.text.push(j.about.clone());
            }
            j.halt = Some(h);
        }
    };
    for p in parts {
        let press = || Press { id: p.id.clone(), label: clean(&p.name), focus: p.focus, enabled: p.enabled };
        let kind = UIA_CONTROLTYPE_ID(p.kind);
        if kind == UIA_GroupControlTypeId {
            end(&mut jobs, &mut halt);
            label = None;
            jobs.push(Job { id: p.id.clone(), ..Default::default() });
            continue;
        }
        // More or fewer details: ours has one size.
        if p.id == "eltDisplayModeBtn" {
            continue;
        }
        let j = jobs.last_mut()?;
        let name = clean(&p.name);
        match p.id.as_str() {
            "eltStartText" | "eltFirstLocation" | "eltMiddleText" | "eltSecondLocation" => j.about += &name,
            "eltPauseButton" => j.pause = Some(press()),
            "eltCancelButton" => j.cancel = Some(press()),
            "eltSummary" => (j.done, j.summary) = (percent(&name), name),
            _ if kind == UIA_PaneControlTypeId || kind == UIA_ProgressBarControlTypeId => {
                if let Some((_, s)) = name.split_once("; ") {
                    j.speed = s.split_once(": ").map_or(s, |s| s.1).to_string();
                }
            }
            _ if kind == UIA_TextControlTypeId && p.id.ends_with("Label") => label = Some(name),
            _ if kind == UIA_TextControlTypeId || kind == UIA_HyperlinkControlTypeId => match label.take() {
                Some(l) => j.rows.push((l, name)),
                None if name.trim().is_empty() => {}
                None => halt.text.push(name.trim().to_string()),
            },
            _ if kind == UIA_CheckBoxControlTypeId && halt.tick.is_none() => halt.tick = Some((press(), p.on)),
            _ if kind == UIA_ButtonControlTypeId && !name.trim().is_empty() && !p.id.is_empty() => halt.buttons.push(press()),
            _ => return None,
        }
    }
    end(&mut jobs, &mut halt);
    let known = |j: &Job| match &j.halt {
        Some(h) => !h.text.is_empty() && h.buttons.len() <= 5 && h.text.iter().map(|t| t.chars().count()).sum::<usize>() < 1200,
        None => !j.about.trim().is_empty() && !j.summary.is_empty(),
    };
    ((1..=JOBS).contains(&jobs.len()) && jobs.iter().all(known)).then_some(jobs)
}

/// Sees what a window shows that is one drawing.
pub(crate) struct Eyes {
    pub ui: IUIAutomation,
    want: IUIAutomationCacheRequest,
}
impl Eyes {
    /// When several threads begin with this at the same time, Windows fails for all but the first. So one after another,
    /// and again if it was somebody else's turn.
    pub fn new() -> Option<Eyes> {
        static TURN: Mutex<()> = Mutex::new(());
        let _mine = TURN.lock().unwrap_or_else(|e| e.into_inner());
        (0..20).find_map(|n| {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(25));
            }
            Self::once()
        })
    }
    fn once() -> Option<Eyes> {
        unsafe {
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL).ok()?;
            if let Ok(a) = ui.cast::<IUIAutomation2>() {
                let _ = a.SetConnectionTimeout(700);
                let _ = a.SetTransactionTimeout(700);
            }
            let want = ui.CreateCacheRequest().ok()?;
            for p in [
                UIA_ControlTypePropertyId,
                UIA_AutomationIdPropertyId,
                UIA_NamePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsOffscreenPropertyId,
                UIA_IsEnabledPropertyId,
                UIA_HasKeyboardFocusPropertyId,
                UIA_ToggleToggleStatePropertyId,
            ] {
                want.AddProperty(p).ok()?;
            }
            Some(Eyes { ui, want })
        }
    }
    /// The drawing, without the title bar and what is in it.
    pub fn inside(&self, h: HWND) -> Option<IUIAutomationElement> {
        unsafe { self.ui.ElementFromHandle(FindWindowExW(Some(h), None, w!("DirectUIHWND"), None).ok()?).ok() }
    }
    pub fn named(&self, inside: &IUIAutomationElement, id: &str) -> Option<IUIAutomationElement> {
        unsafe { inside.FindFirst(TreeScope_Descendants, &self.ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))).ok()?).ok() }
    }
    /// `all`: also what is scrolled out of sight.
    pub fn parts(&self, h: HWND, all: bool, most: i32) -> Option<Vec<Part>> {
        unsafe {
            let found = self.inside(h)?.FindAllBuildCache(TreeScope_Descendants, &self.ui.ControlViewCondition().ok()?, &self.want).ok()?;
            let n = found.Length().ok()?;
            if n > most {
                return None;
            }
            let mut out = vec![];
            for i in 0..n {
                let e = found.GetElement(i).ok()?;
                if !all && e.CachedIsOffscreen().is_ok_and(|o| o.as_bool()) {
                    continue;
                }
                out.push(Part {
                    kind: e.CachedControlType().ok()?.0,
                    id: e.CachedAutomationId().map(|s| s.to_string()).unwrap_or_default(),
                    name: e.CachedName().map(|s| s.to_string()).unwrap_or_default(),
                    focus: e.CachedHasKeyboardFocus().is_ok_and(|b| b.as_bool()),
                    enabled: e.CachedIsEnabled().is_ok_and(|b| b.as_bool()),
                    on: e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()) == Some(1),
                    r: e.CachedBoundingRectangle().unwrap_or_default(),
                });
            }
            Some(out)
        }
    }
}

struct Reader {
    eyes: Eyes,
    /// The picture that belongs to a question, so that it is taken only once.
    picture: Option<(String, Option<Pixels>)>,
    /// What the button to pause a job said at first.
    pause: Vec<(String, String)>,
}
impl Reader {
    fn new() -> Option<Reader> {
        Some(Reader { eyes: Eyes::new()?, picture: None, pause: vec![] })
    }
    fn read(&mut self, h: HWND) -> Option<Work> {
        let parts = self.eyes.parts(h, false, 200)?;
        let mut jobs = sort_out(&parts)?;
        let mut kept = None;
        for j in &mut jobs {
            if let Some(p) = &j.pause {
                match self.pause.iter().find(|k| k.0 == j.id) {
                    Some(k) => j.paused = k.1 != p.label,
                    None => self.pause.push((j.id.clone(), p.label.clone())),
                }
            }
        }
        for j in &mut jobs {
            if let Some(halt) = &mut j.halt {
                let key = format!("{}{:?}", j.id, halt.text);
                let old = self.picture.take().filter(|p| p.0 == key).map(|p| p.1);
                halt.picture = old.unwrap_or_else(|| picture_at(&parts, &j.id).and_then(|r| crop(h, r)).map(trim).filter(|p| p.w > 8 && p.h > 8));
                kept = Some((key, halt.picture.clone()));
                break;
            }
        }
        self.picture = kept;
        let mut r = RECT::default();
        let mut title = [0u16; 200];
        let n = unsafe {
            let _ = GetWindowRect(h, &mut r);
            GetWindowTextW(h, &mut title) as usize
        };
        let front = unsafe { GetForegroundWindow() } == h;
        let waits = unsafe {
            let last = GetLastActivePopup(h);
            last != h && IsWindowVisible(last).as_bool()
        };
        Some(Work { window: id(h), title: clean(&String::from_utf16_lossy(&title[..n])), jobs, front, waits, at: ((r.left + r.right) / 2, (r.top + r.bottom) / 2) })
    }
    fn press(&self, h: HWND, job: &str, button: &str) -> Option<()> {
        unsafe {
            let job = self.eyes.named(&self.eyes.inside(h)?, job)?;
            let b = self.eyes.named(&job, button)?;
            if let Ok(t) = b.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                return t.Toggle().ok();
            }
            b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?.Invoke().ok()
        }
    }
}

static TO: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);
/// A window with this class is being made.
pub(crate) fn made(h: HWND) {
    if TO.lock().unwrap().is_some() {
        at_once(h, true);
    }
}
/// It is there.
pub(crate) fn seen(h: HWND) {
    if let Some(to) = TO.lock().unwrap().as_ref() {
        let _ = to.send(Cmd::Look(id(h)));
    }
}
pub(crate) fn front() {
    if let Some(to) = TO.lock().unwrap().as_ref() {
        let _ = to.send(Cmd::Again);
    }
}
pub fn stop() {
    *TO.lock().unwrap() = None;
    crate::asks::restore();
}

struct Open {
    window: HWND,
    now: Option<Work>,
    /// The last time it was understood.
    good: Instant,
}
pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    *TO.lock().unwrap() = Some(tx.clone());
    crate::util::thread("file work", move || {
        let mut reader = Reader::new();
        let mut open: Option<Open> = None;
        let over = |o: &mut Option<Open>, back: bool| {
            if let Some(o) = o.take() {
                give(o.window);
                if back {
                    at_once(o.window, false);
                }
                post(Event::Over(id(o.window)));
            }
        };
        loop {
            let wait = match &open {
                // Until there is something to show it is not seen at all, so that must not take long.
                Some(o) if o.now.is_none() => rx.recv_timeout(Duration::from_millis(15)),
                Some(_) => rx.recv_timeout(TURN),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match wait {
                Ok(Cmd::Look(w)) => {
                    let h = hwnd(w);
                    if open.is_none() && reader.is_some() && unsafe { IsWindowVisible(h) }.as_bool() && take(h) {
                        reader.iter_mut().for_each(|r| r.pause.clear());
                        open = Some(Open { window: h, now: None, good: Instant::now() });
                    } else if open.as_ref().is_none_or(|o| o.window != h) {
                        at_once(h, false);
                    }
                }
                Ok(Cmd::Press(w, job, button)) => {
                    // Only what is on the screen now.
                    let there = |j: &&Job| {
                        let halt = j.halt.iter().flat_map(|h| h.buttons.iter().chain(h.tick.iter().map(|t| &t.0)));
                        j.id == job && halt.chain(&j.pause).chain(&j.cancel).any(|b| b.id == button && b.enabled)
                    };
                    let now = open.as_ref().and_then(|o| o.now.as_ref()).filter(|n| n.window == w);
                    if let (Some(r), Some(_)) = (&reader, now.and_then(|n| n.jobs.iter().find(there))) {
                        r.press(hwnd(w), &job, &button);
                    }
                }
                Ok(Cmd::Back(w)) if open.as_ref().is_some_and(|o| id(o.window) == w) => over(&mut open, true),
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    over(&mut open, true);
                    break;
                }
            }
            let (Some(o), Some(r)) = (open.as_mut(), reader.as_mut()) else { continue };
            if !unsafe { IsWindowVisible(o.window) }.as_bool() {
                over(&mut open, false);
                continue;
            }
            match r.read(o.window) {
                Some(w) => {
                    o.good = Instant::now();
                    if o.now.as_ref() != Some(&w) {
                        o.now = Some(w.clone());
                        post(Event::Now(w));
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
    /// As a screen reader hears it: kind, id, name.
    fn parts(all: &[(&str, &str, &str)]) -> Vec<Part> {
        let kind = |k: &str| match k {
            "g" => UIA_GroupControlTypeId,
            "b" => UIA_ButtonControlTypeId,
            "c" => UIA_CheckBoxControlTypeId,
            "l" => UIA_HyperlinkControlTypeId,
            "p" => UIA_PaneControlTypeId,
            "t" => UIA_TextControlTypeId,
            _ => UIA_EditControlTypeId,
        };
        all.iter().map(|(k, id, name)| Part { kind: kind(k).0, id: id.to_string(), name: name.to_string(), enabled: true, ..Default::default() }).collect()
    }
    const GOES: &[(&str, &str, &str)] = &[
        ("b", "eltDisplayModeBtn", "Fewer details"),
        ("g", "eltTile1", "Copying 5,001 items from mine to to - 10% complete"),
        ("t", "eltStartText", "Copying 5,001 items from "),
        ("l", "eltFirstLocation", "mine"),
        ("t", "eltMiddleText", " to "),
        ("l", "eltSecondLocation", "to"),
        ("b", "eltPauseButton", "Pause the operation"),
        ("b", "eltCancelButton", "Cancel tile"),
        ("t", "eltSummary", "10% complete"),
        ("p", "eltRateChart_New", "Operation progress: 2%; Speed: 252 bytes per second"),
        ("p", "", ""),
        ("t", "eltItemNameLabel", "Name:"),
        ("t", "eltItemName", "1490"),
        ("t", "eltTimeRemainingLabel", "Time remaining:"),
        ("t", "eltTimeRemaining", "Calculating..."),
    ];
    const HALTS: &[(&str, &str, &str)] = &[
        ("g", "eltTile1", "Deleting 3 items from mine - Interrupted - 0% complete"),
        ("t", "eltInterruptDescription", "The file is open in Notes\r\n\r\nClose the file and try again."),
        ("t", "eltItemName", "busy"),
        ("t", "eltItemProps", "Type: Text Document\nDate modified: \u{200e}30-\u{200e}12"),
        ("c", "eltInterruptDoForAll", "Do this for all current items"),
        ("b", "eltInterruptRetryBtn", "Try Again"),
        ("b", "eltInterruptSkipBtn", "Skip"),
        ("b", "eltInterruptCancelBtn", "Cancel"),
    ];
    #[test]
    fn all_get_their_eyes() {
        let all: Vec<_> = (0..6)
            .map(|_| {
                std::thread::spawn(|| {
                    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                    Eyes::new().is_some()
                })
            })
            .collect();
        assert!(all.into_iter().all(|t| t.join().unwrap()));
    }
    #[test]
    fn what_goes_on_and_what_does_not() {
        let j = &sort_out(&parts(GOES)).unwrap()[0];
        assert_eq!((j.about.as_str(), j.done, j.speed.as_str()), ("Copying 5,001 items from mine to to", Some(0.1), "252 bytes per second"));
        assert_eq!(j.rows, [("Name:".into(), "1490".into()), ("Time remaining:".into(), "Calculating...".to_string())]);
        assert!(j.halt.is_none() && j.pause.is_some() && j.cancel.is_some());
        let all = sort_out(&parts(&[GOES, HALTS].concat())).unwrap();
        let h = all[1].halt.as_ref().unwrap();
        assert!(all.len() == 2 && all[0].halt.is_none());
        assert_eq!(h.text, ["The file is open in Notes\n\nClose the file and try again.", "busy", "Type: Text Document\nDate modified: 30-12"]);
        assert_eq!((h.buttons.len(), h.buttons[1].id.as_str(), h.tick.is_some()), (3, "eltInterruptSkipBtn", true));
    }
    #[test]
    fn what_is_not_known_stays_as_it_is() {
        for more in [("e", "eltNewName", "Name"), ("b", "eltOther", " "), ("c", "eltSecond", "And this")] {
            assert!(sort_out(&parts(&[HALTS, &[more]].concat())).is_none(), "{more:?}");
        }
        assert!(sort_out(&[]).is_none() && sort_out(&parts(&GOES[..3])).is_none());
        assert!(sort_out(&parts(&[GOES, GOES, GOES, GOES].concat())).is_none());
        assert_eq!((percent("Paused - 11% complete"), percent("100%"), percent("Calculating...")), (Some(0.11), Some(1.0), None));
    }
}
