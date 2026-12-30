//! What goes on with files: copying, moving, deleting, and the questions on the way. The window of Windows is still there,
//! only invisible (`crates/platform/src/works.rs`), and a click here presses its button.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::overlay::Panel;
use crate::state::*;
use crate::views::topic;
use smooth_compose::Bitmap;
use smooth_core::rect;
use smooth_platform::image::Pixels;
use smooth_platform::picks::{self, Which};
use smooth_platform::wins;
use smooth_platform::works::{self, Cmd, Event, Halt, Work};
use std::rc::Rc;

pub struct Worked {
    pub w: Work,
    /// How long the bar of each job is now. It glides to where it belongs.
    pub bars: Vec<f32>,
    pub picture: Option<Rc<Bitmap>>,
    /// Its list of files waits behind another window.
    pub tucked: bool,
    pub at: (i32, i32),
}
impl Worked {
    pub fn new(w: Work, before: Option<Worked>) -> Worked {
        let pic = |p: &Option<Pixels>| p.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
        let halt = |w: &Work| w.jobs.iter().find_map(|j| j.halt.as_ref()).and_then(|h: &Halt| h.picture.clone());
        let was = |id: &str| before.as_ref().and_then(|b| b.w.jobs.iter().position(|j| j.id == id).map(|i| b.bars[i]));
        // One that has just come starts where it is.
        let bars = w.jobs.iter().map(|j| was(&j.id).unwrap_or(j.done.unwrap_or(0.0))).collect();
        let picture = match &before {
            Some(b) if halt(&b.w) == halt(&w) => b.picture.clone(),
            _ => pic(&halt(&w)),
        };
        Worked { at: w.at, w, bars, picture, tucked: false }
    }
    /// While the user does something else it is only a small card, unless it needs an answer.
    pub fn small(&self) -> bool {
        self.tucked || !self.w.front && !self.halted()
    }
    pub fn halted(&self) -> bool {
        self.w.jobs.iter().any(|j| j.halt.is_some())
    }
    /// What changes its page, not only the numbers on it.
    pub fn kind(&self) -> String {
        let halts: String = self.w.jobs.iter().map(|j| j.halt.as_ref().map_or(String::from("-"), |h| h.text.concat())).collect();
        format!("work{}{halts}", self.small())
    }
    /// One step of the bars. Whether there are more to come.
    fn step(&mut self) -> bool {
        let mut more = false;
        for (at, j) in self.bars.iter_mut().zip(&self.w.jobs) {
            let to = j.done.unwrap_or(*at);
            *at = if (to - *at).abs() < 0.002 { to } else { *at + (to - *at) * 0.14 };
            more |= *at != to;
        }
        more
    }
}

impl App {
    /// The settings may be new.
    pub fn works(&mut self) {
        let want = self.st.cfg.look.asks && !self.run.hands_off && !self.run.trial;
        if want && self.to.works.is_none() {
            self.to.works = Some(works::start(self.link.post(Msg::Works)));
            self.to.picks = Some(picks::start(self.link.post(Msg::Picks)));
        } else if !want && self.to.works.take().is_some() {
            works::stop();
            picks::stop();
            self.to.picks = None;
            self.st.picks = None;
            self.work_over();
        }
    }
    fn work_say(&self, c: Cmd) {
        if let Some(to) = &self.to.works {
            let _ = to.send(c);
        }
    }
    fn work_over(&mut self) {
        self.st.work = None;
        self.cancel(Tick::Work);
        self.work_show();
    }
    pub fn work_event(&mut self, e: Event) {
        let w = match e {
            Event::Now(w) => w,
            Event::Over(h) => {
                if self.st.work.as_ref().is_some_and(|a| a.w.window == h) {
                    self.work_over();
                }
                return;
            }
        };
        if self.game || self.to.works.is_none() {
            self.work_over();
            return self.work_say(Cmd::Back(w.window));
        }
        let before = self.st.work.take().filter(|b| b.w.window == w.window);
        self.st.work = Some(Worked::new(w, before));
        self.work_show();
        self.after(Tick::Work, 1);
    }
    pub fn picks_event(&mut self, e: picks::Event) {
        match e {
            picks::Event::Now(p) if self.game || self.to.picks.is_none() => {
                self.st.picks = None;
                self.picks_say(picks::Cmd::Back(p.window));
            }
            picks::Event::Now(p) => self.st.picks = Some(*p),
            picks::Event::Over(h) => {
                if self.st.picks.as_ref().is_some_and(|p| p.window == h) {
                    self.st.picks = None;
                }
            }
        }
        self.work_show();
    }
    fn picks_say(&self, c: picks::Cmd) {
        if let Some(to) = &self.to.picks {
            let _ = to.send(c);
        }
    }
    pub fn pick(&mut self, which: Which, on: bool) {
        let Some(p) = self.st.picks.as_mut() else { return };
        let window = p.window;
        // It is seen at once. What Windows has made of it follows.
        match which {
            Which::All(s) => {
                p.heads[s].1 = on;
                p.pairs.iter_mut().flatten().for_each(|p| p.sides[s].on = on);
            }
            Which::One(i, s) => {
                if let Some(Some(p)) = p.pairs.get_mut(i) {
                    p.sides[s].on = on;
                }
            }
            Which::Same => {}
        }
        self.dirty |= topic::WORK;
        self.picks_say(picks::Cmd::Tick(window, which, on));
    }
    pub fn pick_press(&mut self, button: isize) {
        let Some(p) = self.st.picks.as_mut() else { return };
        // All files are looked at once more before, which takes a moment. Windows tells what there is after that.
        p.buttons.iter_mut().for_each(|b| b.enabled = false);
        let (window, ticks) = (p.window, picks::ticked(&p.pairs).unwrap_or_default());
        self.dirty |= topic::WORK;
        self.picks_say(picks::Cmd::Press(window, button, ticks));
    }
    /// Show what there is now: the list of files, what it belongs to, or neither.
    fn work_show(&mut self) {
        let list = self.st.picks.as_ref().filter(|p| p.front).map(|p| p.at);
        let waits = self.st.picks.is_some() && list.is_none();
        if let Some(w) = self.st.work.as_mut() {
            w.tucked = waits;
        }
        // The user watches something full screen: only a question may come in between. And a window it has opened itself,
        // which is not ours to show, is not covered.
        let work = self.st.work.as_ref().filter(|w| list.is_none() && (waits || !w.w.waits));
        let at = list.or(work.map(|w| w.at));
        let was = self.shown.work.take();
        self.shown.work = at.and_then(|at| {
            let on = |o: &&crate::overlay::Overlay| (o.m.x..o.m.x + o.m.w).contains(&at.0) && (o.m.y..o.m.y + o.m.h).contains(&at.1);
            let s = self.screens.iter().find(on).or(self.screens.first())?;
            let needed = list.is_some() || work.is_some_and(|w| w.halted() && !w.tucked);
            if !needed && self.covered.contains(&s.m.id) {
                return None;
            }
            let (x, y) = s.desktop_point(at.0, at.1);
            // What is open already stays where it is.
            let from = was.as_ref().filter(|p| p.monitor == s.m.id).map_or(rect(x, y, 0.0, 0.0), |p| p.from);
            Some(Panel { what: if list.is_some() { What::Picks } else { What::Work }, monitor: s.m.id, from })
        });
        if was.is_some() || self.shown.work.is_some() {
            self.dirty |= topic::WORK;
        }
        if was.is_some() != self.shown.work.is_some() {
            self.hide_tip();
            self.aside();
        }
    }
    pub fn work_step(&mut self) {
        let glide = self.st.look.animations;
        let Some(w) = self.st.work.as_mut() else { return };
        let mut more = w.step();
        while more && !glide {
            more = w.step();
        }
        if self.shown.work.is_some() {
            self.dirty |= topic::WORK;
        }
        if more {
            self.after(Tick::Work, 16);
        }
    }
    pub fn work_press(&mut self, job: String, button: String) {
        if let Some(w) = &self.st.work {
            self.work_say(Cmd::Press(w.w.window, job, button));
        }
    }
    pub fn work_front(&mut self) {
        if let Some(w) = &self.st.work {
            wins::front(w.w.window);
        }
    }
    /// The cross of its window.
    pub fn work_stop(&mut self) {
        if let Some(w) = &self.st.work {
            wins::close(w.w.window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::works::Job;
    #[test]
    fn a_bar_glides_and_a_question_is_never_small() {
        let work =
            |done, halt: bool, front| Work { window: 1, jobs: vec![Job { id: "a".into(), done: Some(done), halt: halt.then(Halt::default), ..Default::default() }], front, ..Default::default() };
        let mut w = Worked::new(work(0.2, false, false), Some(Worked::new(work(0.1, false, true), None)));
        assert!(w.small() && w.bars == [0.1] && w.step() && w.bars[0] > 0.1 && w.bars[0] < 0.2);
        assert!((0..100).any(|_| !w.step()) && w.bars == [0.2]);
        assert!(!Worked::new(work(0.2, true, false), Some(w)).small());
    }
}
