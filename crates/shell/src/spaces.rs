//! Remembers which apps are open, and brings them back after the next sign-in when the user says so.
//! What belongs where is decided in `core/workspace.rs`.
//!
//! The texts are English for now: whoever adds them to the languages can use `tr` here.
use crate::app::{file, App, Tick};
use crate::state::To;
use smooth_core::store;
use smooth_core::workspace::{names, returns, Reopening, Session, Shape, Spot};
use smooth_platform::{apps, util, wins};
use std::time::{Duration, Instant};

/// How long the windows have to be known before they are written down, in milliseconds. When the computer shuts down they
/// close one by one, and that is not what should be remembered.
const SETTLE: u64 = 12_000;
/// After the session was told to end, nothing is written down for so long. Then somebody has changed their mind.
const ENDING: Duration = Duration::from_secs(120);
/// Between two apps, so that they do not all fight for the disk at once.
const NEXT: u64 = 900;
/// A program may put its window where it thinks it belongs, right after showing it.
const AGAIN: u64 = 1500;
/// Windows that come later than this after the last start were opened by the user.
const PATIENCE: u64 = 45_000;
/// How long the question stays.
const ASK: Duration = Duration::from_secs(25);

#[derive(Default)]
pub struct Spaces {
    session: Session,
    ending: Option<Instant>,
    reopening: Option<Reopening>,
    fresh: Vec<(isize, Spot)>,
    /// Web pages to open, with the browser and its program.
    pages: Option<((String, String), Vec<String>)>,
    /// How many windows there were at the last look.
    count: usize,
}

impl App {
    /// Once at the start.
    pub fn spaces_begin(&mut self) {
        if !self.st.cfg.general.remember_apps {
            return;
        }
        self.spaces.session = store::load(&file("session.json"));
        if self.spaces.session.begin(util::signed_in()) {
            self.write_session();
            if !self.spaces.session.last.is_empty() {
                self.after(Tick::Offer, 5000);
            }
        }
        self.after(Tick::Note, SETTLE);
    }
    fn write_session(&self) {
        // Not worth a word if it fails: the next change writes it again.
        let _ = store::save(&file("session.json"), &self.spaces.session);
    }
    /// The setting was changed.
    pub fn spaces_switched(&mut self, on: bool) {
        self.spaces = Spaces::default();
        self.st.away.clear();
        if on {
            self.spaces.session.begin(util::signed_in());
            self.after(Tick::Note, 0);
        } else {
            let _ = std::fs::remove_file(file("session.json"));
        }
    }
    /// The computer is about to shut down, or the user to sign out.
    pub fn spaces_ending(&mut self) {
        self.spaces.ending = Some(Instant::now());
    }

    /// The list of windows is new.
    pub fn spaces_windows(&mut self) {
        if !self.st.cfg.general.remember_apps {
            return;
        }
        // While they close, wait until that is over: it may be the computer shutting down.
        let fewer = self.st.wins.len() < std::mem::replace(&mut self.spaces.count, self.st.wins.len());
        if fewer {
            self.later(Tick::Note, SETTLE);
        } else {
            self.after(Tick::Note, SETTLE);
        }
        self.st.away = self.away();
        let Some(r) = &mut self.spaces.reopening else { return };
        let list: Vec<(isize, &str)> = self.st.wins.iter().filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.as_str()))).collect();
        let new = r.seen(&list);
        if !new.is_empty() {
            // Where windows share the screen, that decides who stands where.
            for (h, s) in new.iter().filter(|x| !self.tiles.on || x.1.shape == Shape::Minimized) {
                wins::put(*h, s.place, s.shape);
            }
            self.spaces.fresh.extend(new);
            self.later(Tick::Settle, AGAIN);
        }
    }
    /// The apps that were open last time and are not now.
    fn away(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for s in self.spaces.session.missing(|app| self.st.owner.values().any(|o| o == app)) {
            if !out.contains(&s.app) {
                out.push(s.app.clone());
            }
        }
        out
    }

    /// Write down what is open.
    pub fn spaces_note(&mut self) {
        if !self.st.cfg.general.remember_apps || self.spaces.ending.is_some_and(|t| t.elapsed() < ENDING) {
            return;
        }
        // Without the list of apps nobody knows whose windows they are.
        if self.st.apps.is_empty() || self.spaces.reopening.is_some() {
            return self.after(Tick::Note, SETTLE);
        }
        let now = self.spots_now();
        if now != self.spaces.session.now {
            self.spaces.session.now = now;
            self.write_session();
        }
    }
    /// The windows there are, and their places.
    pub fn spots_now(&self) -> Vec<Spot> {
        let st = &self.st;
        st.wins
            .iter()
            .filter_map(|w| {
                let app = st.owner.get(&w.hwnd)?;
                // One that runs as administrator would ask for permission, and does not let us move it.
                if !returns(app, &w.exe, st.app(app).is_some()) || wins::elevated(w.pid) {
                    return None;
                }
                let (place, shape) = wins::stands(w.hwnd)?;
                Some(Spot { app: app.clone(), place, shape })
            })
            .collect()
    }

    /// Ask whether the apps of last time should come back.
    pub fn spaces_offer(&mut self) {
        if self.st.apps.is_empty() {
            return self.after(Tick::Offer, 2000);
        }
        let away = self.away();
        if away.is_empty() {
            return;
        }
        let list: Vec<String> = away.iter().map(|a| self.st.app_name(a)).collect();
        self.say("Bring back your apps?", &format!("Click to open {}", names(&list)));
        if let Some(t) = &mut self.st.toast {
            t.to = To::Reopen;
            t.until = Instant::now() + ASK;
        }
    }
    /// Bring them back.
    pub fn spaces_reopen(&mut self) {
        if self.st.toast.as_ref().is_some_and(|t| t.to == To::Reopen) {
            self.st.toast = None;
            self.dirty |= crate::views::topic::NOTES;
        }
        self.close(false);
        if self.spaces.reopening.is_some() || self.run.hands_off {
            return;
        }
        let spots: Vec<Spot> = self.spaces.session.missing(|app| self.st.owner.values().any(|o| o == app)).cloned().collect();
        if spots.is_empty() {
            return self.say("Everything is open already", "There is nothing to bring back");
        }
        self.spaces_start(spots, None);
    }
    /// Start these one after the other, each window in its place. A browser opens the pages.
    pub fn spaces_start(&mut self, spots: Vec<Spot>, pages: Option<((String, String), Vec<String>)>) {
        // Whether or not it has a place: it is started like the others.
        self.spaces.pages = pages;
        if spots.is_empty() && self.spaces.pages.is_none() {
            return;
        }
        self.spaces.reopening = Some(Reopening::new(spots, self.st.wins.iter().map(|w| w.hwnd).collect()));
        self.cancel(Tick::Reopened);
        self.later(Tick::Reopen, 0);
    }
    pub fn spaces_next(&mut self) {
        let Some(r) = &mut self.spaces.reopening else { return };
        match r.start_next() {
            Some(id) if self.spaces.pages.as_ref().is_some_and(|p| p.0 .0 == id) => {
                self.open_pages();
                self.later(Tick::Reopen, NEXT);
            }
            Some(id) => {
                self.starts(&id);
                self.on_its_way(&id);
                util::thread("launch", move || {
                    apps::launch(&id, false);
                });
                self.later(Tick::Reopen, NEXT);
            }
            None => {
                self.open_pages();
                self.later(Tick::Reopened, PATIENCE)
            }
        }
    }
    fn open_pages(&mut self) {
        let Some(((id, exe), pages)) = self.spaces.pages.take() else { return };
        self.starts(&id);
        util::thread("pages", move || {
            let name = util::file_stem(&exe).to_lowercase();
            let own = match name.as_str() {
                "firefox" | "zen" | "librewolf" | "waterfox" => "-new-window",
                "chrome" | "msedge" | "brave" | "vivaldi" | "opera" | "chromium" | "thorium" => "--new-window",
                _ => "",
            };
            // The addresses were checked when they were added: no spaces, no quotes.
            let pages: Vec<String> = pages.iter().filter_map(|p| smooth_core::sets::page(p)).collect();
            if own.is_empty() {
                for p in &pages {
                    util::open(p);
                }
            } else {
                util::run(&exe, &format!("{own} {}", pages.iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join(" ")), false);
            }
        });
    }
    /// Once more, for programs that have moved their window themselves.
    pub fn spaces_settle(&mut self) {
        for (h, s) in std::mem::take(&mut self.spaces.fresh) {
            if !self.tiles.on && wins::exists(h) && wins::stands(h) != Some((s.place, s.shape)) {
                wins::put(h, s.place, s.shape);
            }
        }
    }
    pub fn spaces_done(&mut self) {
        self.spaces.reopening = None;
        self.after(Tick::Note, 0);
    }
}
