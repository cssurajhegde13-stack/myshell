//! Right-click on the desktop, on files and on folders. A library inside Explorer (`crates/pane/src/menu.rs`) asks for the
//! entries and sends them here; this shows them, and tells it what was chosen.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::views::topic;
use crate::win;
use smooth_compose::Bitmap;
use smooth_core::entries::{self, Entry, Plan, Sheet};
use smooth_core::{rect, Rect};
use smooth_platform::pane::{self, Answer};
use smooth_platform::{keys, menus, wins};
use std::rc::Rc;

/// The menu with everything that is not in the first one. No menu of Windows has this number.
pub const MORE: u64 = u64::MAX;

pub type Row = (Entry, Option<Rc<Bitmap>>);
/// What Explorer has told about the menu that is open.
pub struct Called {
    pub turn: u32,
    pub view: isize,
    pub desktop: bool,
    /// It belongs to a background app.
    pub tray: bool,
    pub all: Vec<Row>,
    pub plan: Plan,
    /// Menus behind entries, as far as they were looked into.
    pub under: Vec<(u64, Vec<Row>)>,
    /// Which of them is open, and which before it.
    pub path: Vec<u64>,
    /// Nothing more to say about it.
    pub done: bool,
}
fn rows(all: Vec<Entry>) -> Vec<Row> {
    let pic = |e: &Entry| e.icon.as_ref().map(|i| Bitmap::new(i.w as u32, i.h as u32, i.px.clone()));
    all.into_iter().map(|e| (Entry { icon: None, ..e.clone() }, pic(&e))).collect()
}
impl Called {
    pub fn new(s: Sheet, desktop: bool) -> Called {
        Called { turn: s.turn, view: s.window as isize, desktop, tray: false, plan: entries::arrange(&s), all: rows(s.all), under: vec![], path: vec![], done: false }
    }
    /// The menu of a background app: all its entries, in its own order.
    pub fn tray(s: Sheet) -> Called {
        let main = s.all.iter().enumerate().map(|(i, e)| (!e.line()).then_some(i)).collect();
        Called { turn: s.turn, view: s.window as isize, desktop: false, tray: true, plan: Plan { main, ..Default::default() }, all: rows(s.all), under: vec![], path: vec![], done: false }
    }
    /// The entries of a menu that opens from this one; `None` for a line.
    pub fn behind(&self, sub: u64) -> Vec<Option<&Row>> {
        if sub == MORE {
            return self.plan.more.iter().map(|i| i.map(|i| &self.all[i])).collect();
        }
        let all = self.under.iter().find(|u| u.0 == sub).map_or(&[][..], |u| &u.1);
        all.iter().map(|r| (!r.0.line()).then_some(r)).collect()
    }
    pub fn told(&mut self, s: Sheet) {
        self.under.retain(|u| u.0 != s.sub);
        self.under.push((s.sub, rows(s.all)));
    }
    fn knows(&self, sub: u64) -> bool {
        sub == MORE || self.under.iter().any(|u| u.0 == sub)
    }
}

/// What the pointer rests on, or what was asked for and has not come yet.
#[derive(Default)]
pub struct Wish {
    /// The menu to open next to this row, or to close what is open.
    hover: Option<Option<(u64, Rect)>>,
    asked: Option<(u64, Rect)>,
}

impl App {
    /// Explorer has a menu to show.
    pub fn called(&mut self, s: Sheet) {
        let (turn, view) = (s.turn, s.window as isize);
        if s.sub != 0 {
            return self.called_under(s);
        }
        let place = self.screens.iter().position(|o| {
            let m = &o.m;
            (m.x..m.x + m.w).contains(&s.at.0) && (m.y..m.y + m.h).contains(&s.at.1)
        });
        let (Some(n), Some(desktop), true) = (place, pane::a_view(view), self.st.cfg.look.menus) else {
            return pane::answer(view, turn, Answer::Yours);
        };
        // Whoever has just clicked somewhere else is not to be sent back.
        self.called_end();
        self.close(false);
        self.close_menu();
        let (x, y) = self.screens[n].desktop_point(s.at.0, s.at.1);
        self.st.called = Some(Called::new(s, desktop));
        self.wish = Wish::default();
        self.focus = None;
        let monitor = self.screens[n].m.id;
        self.shown.menu = Some(Panel { what: What::Menu(Menu::Shell(turn)), monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        // Its window may be hidden together with the bar, and a hidden one cannot have the keyboard.
        self.aside();
        if !self.run.hands_off {
            win::focus(self.screens[n].input);
        }
    }
    fn called_under(&mut self, s: Sheet) {
        let Some((sub, row)) = self.wish.asked.take_if(|a| a.0 == s.sub) else { return };
        if let Some(c) = self.st.called.as_mut().filter(|c| c.turn == s.turn && c.view == s.window as isize && !c.done) {
            c.told(s);
            self.show_under(sub, row);
        }
    }
    fn called_end(&mut self) {
        if let Some(c) = self.st.called.as_mut().filter(|c| !c.done) {
            c.done = true;
            let (view, turn, tray) = (c.view, c.turn, c.tray);
            self.reply(view, turn, tray, Answer::Close);
        }
    }
    /// Tell whoever has the real menu.
    fn reply(&self, view: isize, turn: u32, tray: bool, a: Answer) {
        if !tray {
            return pane::answer(view, turn, a);
        }
        self.tray_say(match a {
            Answer::Close => menus::Cmd::Close(turn),
            Answer::Do(id) => menus::Cmd::Do(turn, id),
            Answer::Under(sub) => menus::Cmd::Under(turn, sub),
            Answer::Yours => menus::Cmd::Back(turn),
        });
    }

    /// The menus of background apps. The settings may be new.
    pub fn menus(&mut self) {
        let want = self.st.cfg.look.menus && !self.run.hands_off && !self.run.trial;
        if want && self.to.menus.is_none() {
            self.to.menus = Some(menus::start(self.link.post(Msg::TrayMenu)));
        } else if !want && self.to.menus.take().is_some() {
            menus::stop();
        }
    }
    pub fn tray_say(&self, c: menus::Cmd) {
        if let Some(to) = &self.to.menus {
            let _ = to.send(c);
        }
    }
    /// Is the menu of a background app shown here? Its own is open too, and has the keyboard.
    pub fn tray_called(&self) -> bool {
        self.shown.menu.is_some() && self.st.called.as_ref().is_some_and(|c| c.tray && !c.done)
    }
    pub fn tray_event(&mut self, e: menus::Event) {
        let s = match e {
            menus::Event::Open(s) if s.sub != 0 => return self.called_under(s),
            menus::Event::Open(s) => s,
            menus::Event::Gone(turn) => {
                if let Some(c) = self.st.called.as_mut().filter(|c| c.tray && c.turn == turn && !c.done) {
                    c.done = true;
                    self.close_menu();
                }
                return;
            }
        };
        let (turn, (monitor, x, y)) = (s.turn, self.tray_at);
        if self.screen(monitor).is_none() {
            return self.tray_say(menus::Cmd::Back(turn));
        }
        // The panel its icon is in stays.
        self.called_end();
        self.close_menu();
        self.st.called = Some(Called::tray(s));
        self.wish = Wish::default();
        self.focus = None;
        self.shown.tip = None;
        self.shown.menu = Some(Panel { what: What::Menu(Menu::Shell(turn)), monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        self.aside();
        keys::MENU.store(true, std::sync::atomic::Ordering::Relaxed);
        self.tray_say(menus::Cmd::Shown(turn));
    }

    /// The menu is closed. What was not answered yet is over.
    pub fn called_over(&mut self) {
        self.shown.sub = None;
        self.wish = Wish::default();
        self.cancel(Tick::Under);
        self.called_say(Answer::Close);
        keys::MENU.store(false, std::sync::atomic::Ordering::Relaxed);
        self.aside();
    }
    fn called_say(&mut self, a: Answer) {
        let front = wins::foreground();
        let ours = self.screens.iter().any(|s| s.input == front);
        let Some(c) = self.st.called.as_mut().filter(|c| !c.done) else { return };
        c.done = true;
        let (view, turn, tray) = (c.view, c.turn, c.tray);
        if ours && !tray && !self.run.hands_off {
            pane::back_to(view);
        }
        self.reply(view, turn, tray, a);
    }
    pub fn entry(&mut self, id: u32) {
        self.called_say(if id == 0 { Answer::Yours } else { Answer::Do(id) });
        self.close_menu();
    }
    /// Open the menu behind an entry, whose place is `row`.
    pub fn open_under(&mut self, sub: u64, slot: Slot, row: Rect) {
        self.cancel(Tick::Under);
        let row = match (&self.shown.sub, slot) {
            // One more step in: it stays where it is.
            (Some(p), Slot::Sub) => p.from,
            _ => row,
        };
        let Some(c) = self.st.called.as_mut().filter(|c| !c.done) else { return };
        if slot != Slot::Sub {
            c.path.clear();
        }
        if c.knows(sub) {
            self.show_under(sub, row);
        } else {
            let (view, turn, tray) = (c.view, c.turn, c.tray);
            self.wish.asked = Some((sub, row));
            self.reply(view, turn, tray, Answer::Under(sub));
        }
    }
    fn show_under(&mut self, sub: u64, row: Rect) {
        let (Some(c), Some(m)) = (self.st.called.as_mut(), &self.shown.menu) else { return };
        c.path.push(sub);
        self.shown.sub = Some(Panel { what: What::Menu(Menu::Under(c.turn, sub)), monitor: m.monitor, from: row });
        self.show_focus(None);
        self.dirty |= topic::VIEW;
    }
    /// One step back, or all of them.
    pub fn under_back(&mut self, all: bool) {
        let Some(c) = &mut self.st.called else { return };
        c.path.pop();
        if all {
            c.path.clear();
        }
        let last = c.path.last().map(|s| What::Menu(Menu::Under(c.turn, *s)));
        self.shown.sub = self.shown.sub.take().zip(last).map(|(p, what)| Panel { what, ..p });
        self.show_focus(None);
        self.dirty |= topic::VIEW;
    }
    /// The pointer is on another entry. Menus open by themselves, but not while it only passes.
    pub fn over_entry(&mut self, slot: Slot, act: Option<&Act>, row: Rect) {
        let open = self.st.called.as_ref().and_then(|c| c.path.first().copied());
        match (slot, act) {
            (Slot::Menu, Some(Act::Under(s))) if open != Some(*s) => {
                self.wish.hover = Some(Some((*s, row)));
                self.later(Tick::Under, 170);
            }
            (Slot::Menu, Some(a)) if open.is_some() && !matches!(a, Act::Under(_)) => {
                self.wish.hover = Some(None);
                self.later(Tick::Under, 260);
            }
            _ => {
                self.wish.hover = None;
                self.cancel(Tick::Under);
            }
        }
    }
    pub fn under_tick(&mut self) {
        match self.wish.hover.take() {
            Some(Some((s, row))) => self.open_under(s, Slot::Menu, row),
            Some(None) => self.under_back(true),
            None => {}
        }
    }
    /// The window that hears what Explorer sends, if it is to.
    pub fn menus_to(&self) -> isize {
        if self.st.cfg.look.menus {
            self.host
        } else {
            0
        }
    }
    /// The keyboard in such a menu, beyond what works in all of them.
    pub fn called_key(&mut self, left: bool) -> bool {
        if left && self.shown.sub.is_some() {
            self.under_back(false);
            return true;
        }
        let Some((w, slot, p)) = self.focus.filter(|_| !left) else { return false };
        let Some((Act::Under(s), r)) = self.index(w).and_then(|n| self.screens[n].spot(slot, p)).map(|(s, r)| (s.act.clone(), r)) else { return false };
        self.open_under(s, slot, r);
        true
    }
}
