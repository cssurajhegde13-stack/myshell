//! The question boxes of Windows and of other programs, shown in the style of the shell. The real box is still there,
//! only invisible (`crates/platform/src/asks.rs`): it has the keyboard, and a click here presses its button.
use crate::app::App;
use crate::jobs::Msg;
use crate::overlay::Panel;
use crate::state::*;
use crate::views::topic;
use smooth_compose::Bitmap;
use smooth_core::rect;
use smooth_platform::asks::{self, Cmd, Event, Question};
use smooth_platform::image::Pixels;
use std::rc::Rc;

pub struct Asked {
    pub q: Question,
    pub sign: Option<Rc<Bitmap>>,
    pub picture: Option<Rc<Bitmap>>,
}
impl Asked {
    pub fn new(q: Question) -> Asked {
        let pic = |p: &Option<Pixels>| p.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
        Asked { sign: pic(&q.sign), picture: pic(&q.picture), q }
    }
}

impl App {
    /// The settings may be new.
    pub fn asks(&mut self) {
        let want = self.st.cfg.look.asks && !self.run.hands_off && !self.run.trial;
        if want && self.to.asks.is_none() {
            self.to.asks = Some(asks::start(self.link.post(Msg::Asked)));
        } else if !want && self.to.asks.take().is_some() {
            asks::stop();
            self.ask_over();
        }
    }
    fn ask_say(&self, c: Cmd) {
        if let Some(to) = &self.to.asks {
            let _ = to.send(c);
        }
    }
    fn ask_over(&mut self) {
        self.st.ask = None;
        if self.shown.ask.take().is_some() {
            self.dirty |= topic::VIEW;
            self.aside();
        }
    }
    pub fn ask_event(&mut self, e: Event) {
        let q = match e {
            Event::Asked(q) => q,
            Event::Over(w) => {
                if self.st.ask.as_ref().is_some_and(|a| a.q.window == w) {
                    self.ask_over();
                }
                return;
            }
        };
        let (window, at) = (q.window, q.at);
        let place = self.screens.iter().find(|o| (o.m.x..o.m.x + o.m.w).contains(&at.0) && (o.m.y..o.m.y + o.m.h).contains(&at.1));
        let Some(s) = place.filter(|_| !self.game && self.to.asks.is_some()) else {
            return self.ask_say(Cmd::Back(window));
        };
        let (x, y) = s.desktop_point(at.0, at.1);
        let monitor = s.m.id;
        // One that is open already stays where it is.
        let from = self.shown.ask.as_ref().filter(|_| self.st.ask.as_ref().is_some_and(|a| a.q.window == window)).map_or(rect(x, y, 0.0, 0.0), |p| p.from);
        self.st.ask = Some(Asked::new(q));
        self.shown.ask = Some(Panel { what: What::Ask, monitor, from });
        self.hide_tip();
        self.dirty |= topic::VIEW;
        self.aside();
        self.ask_say(Cmd::Shown(window));
    }
    pub fn ask_press(&mut self, button: isize) {
        if let Some(a) = &self.st.ask {
            self.ask_say(Cmd::Press(a.q.window, button));
        }
    }
}
