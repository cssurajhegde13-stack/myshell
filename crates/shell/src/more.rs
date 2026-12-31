//! The newer panels of the dock: programs, asking an assistant, the news and a terminal. Also exchange rates,
//! the batteries of wireless devices, and what is put away during focus time.
//! What things mean is decided in `core`: `startup`, `ask`, `rss`, `term`, `units`, `focus`.
use crate::app::{file, App, Tick};
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Asker, Tool};
use smooth_core::edit::TextBox;
use smooth_core::rss::Story;
use smooth_core::term::{self, Term};
use smooth_core::tidy::Tidy;
use smooth_core::units::Rates;
use smooth_core::{ask, calc, focus, startup, store, units};
use smooth_platform as os;
use smooth_platform::console::{self, Console, Heard, News, Talk};
use smooth_platform::{clipboard, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Lines on the screen of the terminal, and how large its signs are.
pub const LINES: usize = 26;
pub const SIGN: f32 = 12.0;
/// How long the news stay fresh, in seconds.
const FRESH: i64 = 600;
const TEN_MINUTES: u64 = 10 * 60_000;
/// When a device is nearly empty, and when it has been charged since.
const LOW: u8 = 20;
const CHARGED: u8 = 35;

#[derive(Default)]
pub struct More {
    /// Programs: whether what starts with Windows is on show, and by what the others are sorted.
    pub page: TaskPage,
    pub by: os::stats::Sort,
    /// The one that more is shown of.
    pub open: Option<String>,
    pub processor: String,
    /// The one that is about to be ended.
    pub ending: Option<String>,
    /// The same for one process of the program that is open.
    pub ending_part: Option<u32>,
    pub entries: Vec<os::startup::Entry>,
    pub services: Vec<os::services::Service>,
    /// Whether something to run is being typed.
    pub typing: bool,

    pub chat: Vec<Said>,
    /// What the answer is up to: nothing if none is awaited.
    pub asking: Option<Asking>,
    session: Option<String>,
    talk: Option<Talk>,
    /// Answers to a question that nobody waits for any more are not heard.
    turn: u64,

    pub news: Vec<Story>,
    pub subject: usize,
    pub news_state: Fetch,
    news_at: (usize, i64),

    pub term: Option<Term>,
    console: Option<Console>,
    /// What an earlier terminal still has to say is of no interest.
    round: u64,

    pub rates: Rates,
    rates_asked: Option<Instant>,

    /// Devices that have been called nearly empty.
    warned: HashMap<String, ()>,
    /// What was put away last, so that this is not said twice in a row.
    away: Option<(String, Instant)>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fetch {
    #[default]
    Idle,
    Busy,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asking {
    Thinking,
    Looking,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Me(String),
    It(String),
    Wrong(String),
}

pub fn asker(a: Asker) -> &'static str {
    match a {
        Asker::Claude => "Claude",
        Asker::Codex => "Codex",
    }
}
fn program(a: Asker) -> Option<PathBuf> {
    console::find(match a {
        Asker::Claude => "claude",
        Asker::Codex => "codex",
    })
}
/// Is it a part of Windows or of this program?
pub fn vital(exe: &str) -> bool {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into());
    let own = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    startup::vital(exe, &windows, &own)
}

/// What a sum, a conversion or an amount of money comes to: as it is shown, and a word about it.
pub fn answer(st: &State, text: &str) -> Option<(String, String)> {
    let comma = util::decimal_comma();
    if let Some(v) = calc::eval(text, comma) {
        return Some((crate::desk::shown(v), String::new()));
    }
    let a = units::convert(text, comma, Some(&st.more.rates).filter(|r| !r.of.is_empty()))?;
    let about = if a.money() { format!("European Central Bank, {}", st.more.rates.day) } else { String::new() };
    let s = a.show()?;
    Some((if comma { s.replace('.', ",") } else { s }, about))
}

impl App {
    pub fn more_load(&mut self) {
        self.st.more.rates = store::load(&file("rates.json"));
        self.after(Tick::Devices, 20_000);
    }
    /// One of these panels opens.
    pub fn more_open(&mut self, t: Tool) {
        match t {
            Tool::Tasks => {
                self.st.top.clear();
                let m = &mut self.st.more;
                (m.ending, m.ending_part, m.open, m.page, m.typing) = (None, None, None, TaskPage::Running, false);
                if m.processor.is_empty() {
                    m.processor = os::stats::processor();
                }
                self.st.loads.clear();
                self.st.drafts.remove(&Field::Program);
                self.st.drafts.remove(&Field::Launch);
                self.later(Tick::Stats, 0);
            }
            Tool::News => self.news_fetch(false),
            Tool::Terminal => {
                self.term_start();
                self.reveal = true;
            }
            Tool::Ask => self.reveal = true,
            _ => {}
        }
    }
    pub fn more_do(&mut self, d: Do) {
        match d {
            Do::GroupLeave(_) | Do::GroupEnd(_) | Do::GroupName(_) | Do::GroupOpen(_) => self.group_do(d),
            Do::TasksPage(p) => {
                let m = &mut self.st.more;
                (m.page, m.ending, m.ending_part, m.open, m.typing) = (p, None, None, None, false);
                // What was looked for on one page is not meant for another.
                self.st.drafts.remove(&Field::Program);
                self.set_field(self.home_field());
                match p {
                    TaskPage::Starts => self.starts_read(),
                    TaskPage::Services => self.st.more.services = os::services::list(),
                    _ => self.later(Tick::Stats, 0),
                }
            }
            Do::TaskOpen(exe) => {
                let m = &mut self.st.more;
                m.open = Some(exe).filter(|e| m.open.as_ref() != Some(e));
                (m.ending, m.ending_part) = (None, None);
            }
            Do::TaskWindow(exe) => {
                if let Some(w) = self.st.window_of(&exe) {
                    self.close(false);
                    wins::activate(w);
                }
            }
            Do::TasksBy(by) => {
                let m = &mut self.st.more;
                (m.by, m.ending, m.ending_part, m.open) = (by, None, None, None);
                self.later(Tick::Stats, 0);
            }
            Do::TaskEnd(exe) => self.st.more.ending = exe,
            Do::TaskEndNow(exe) => self.program_end(&exe),
            Do::TaskEndPart(pid) => self.st.more.ending_part = pid,
            Do::TaskEndPartNow(exe, pid) => {
                self.st.more.ending_part = None;
                if !vital(&exe) && !self.run.hands_off && !wins::end_part(&exe, pid) {
                    self.say("The process could not be ended", "It has ended already, or runs with more rights than MyShell");
                }
                self.later(Tick::Stats, 300);
            }
            Do::TaskSaving(exe, on) => self.program_saves(&exe, on),
            Do::TaskNew(on) => {
                self.st.more.typing = on;
                self.st.drafts.remove(&Field::Launch);
                self.set_field(self.home_field());
                self.dirty |= topic::EDIT;
            }
            Do::TaskRun(admin) => self.task_run(admin),
            Do::StartOn(i) => {
                let Some(e) = self.st.more.entries.get(i).cloned() else { return };
                if !self.run.hands_off && !os::startup::set(&e, !e.on) {
                    self.say("That did not work", "Windows did not allow the change");
                }
                self.starts_read();
            }
            Do::Asker(a) => {
                if a != self.st.cfg.tools.asker {
                    self.ask_new();
                    self.set(|c| c.tools.asker = a);
                }
            }
            Do::AskNew => self.ask_new(),
            Do::AskStop => {
                self.st.more.asking = None;
                self.st.more.talk = None;
                self.st.more.turn += 1;
            }
            Do::AskThis(q) => {
                self.ask_new();
                self.open(What::Tool(Tool::Ask), None, None);
                self.ask(q);
            }
            Do::Try(q) => {
                self.st.drafts.insert(Field::Search, TextBox::new(q));
                self.set_field(Some(Field::Search));
                self.dirty |= topic::EDIT;
                self.edited(Field::Search);
            }
            Do::Show(aumid) => {
                let id = self.st.handed.iter().find(|t| t.note.aumid == aumid).map_or(aumid, |t| self.st.sender(&t.note));
                self.show(&id);
            }
            Do::HandedDrop(i) => {
                if i < self.st.handed.len() {
                    self.st.handed.remove(i);
                }
                self.all_read();
                self.dirty |= topic::NOTES | topic::VIEW;
            }
            Do::AskCopy(t) => {
                if self.copy(&t) {
                    self.say("Copied", "The text");
                }
            }
            Do::NewsAbout(i) => {
                self.st.more.subject = i;
                self.news_fetch(false);
            }
            Do::NewsAgain => self.news_fetch(true),
            Do::TermNew => {
                (self.st.more.term, self.st.more.console) = (None, None);
                self.term_start();
            }
            Do::TermCopy => {
                if let Some(t) = &self.st.more.term {
                    let all: Vec<String> = (0..t.count()).map(|i| t.text(i)).collect();
                    let all = all.join("\r\n").trim_end().to_string();
                    if self.copy(&all) {
                        self.say("Copied", "All that the terminal shows");
                    }
                }
            }
            Do::TermPaste => self.term_paste(),
            Do::Tidy(id, how) => self.tidy_text(id, how),
            Do::CityDrop(i) => self.set(|c| {
                if i < c.tools.cities.len() {
                    c.tools.cities.remove(i);
                }
            }),
            Do::AwayDrop(i) => self.set(|c| {
                if i < c.tools.distractions.len() {
                    c.tools.distractions.remove(i);
                }
            }),
            _ => {}
        }
        self.dirty |= topic::TOOLS;
    }

    // Programs.

    fn starts_read(&mut self) {
        self.st.more.entries = os::startup::list();
        self.dirty |= topic::TOOLS;
    }
    fn program_end(&mut self, exe: &str) {
        self.st.more.ending = None;
        if vital(exe) || self.run.hands_off {
            return;
        }
        let name = self.st.app_name(exe);
        let (all, gone) = wins::end_program(exe);
        if gone == 0 {
            self.say(&format!("{name} could not be ended"), if all > 0 { "It runs with more rights than MyShell" } else { "It is not running any more" });
        } else if gone < all {
            self.say(&format!("A part of {name} is still running"), "It runs with more rights than MyShell");
        } else {
            self.say(&format!("{name} has ended"), "");
        }
        self.st.top.retain(|p| p.exe != exe);
        self.later(Tick::Stats, 300);
    }

    fn program_saves(&mut self, exe: &str, on: bool) {
        if vital(exe) || self.run.hands_off {
            return;
        }
        let Some(p) = self.st.top.iter_mut().find(|p| p.exe == exe) else { return };
        // The number may mean another program by now.
        let same = |pid: u32| util::process_path(pid).is_some_and(|x| x.eq_ignore_ascii_case(exe));
        let done = p.each.iter().filter(|x| same(x.pid) && os::saving::set(x.pid, on)).count() as u32;
        if done > 0 {
            p.saving = if on { done } else { 0 };
        } else {
            let name = self.st.app_name(exe);
            self.say(&format!("{name} stays as it is"), "It runs with more rights than MyShell");
        }
        self.later(Tick::Stats, 300);
    }
    /// Run what was typed.
    pub fn task_run(&mut self, admin: bool) {
        let text = util::expand(self.st.draft(Field::Launch));
        let Some((what, words)) = smooth_core::typed::command(&text, |p| std::path::Path::new(p).exists()) else { return };
        if !self.run.hands_off {
            let link = self.link.clone();
            util::thread("run", move || {
                let ok = util::run(&what, &words, admin);
                link.send(Msg::Ran(what, ok || admin));
            });
        }
        self.close(false);
    }

    // Asking.

    pub fn ask_new(&mut self) {
        let m = &mut self.st.more;
        (m.chat, m.asking, m.session, m.talk) = (vec![], None, None, None);
        m.turn += 1;
        self.dirty |= topic::TOOLS;
    }
    pub fn ask(&mut self, text: String) {
        if text.is_empty() || self.st.more.asking.is_some() {
            return;
        }
        let who = self.st.cfg.tools.asker;
        let Some(exe) = program(who) else {
            let how = if who == Asker::Claude { "Claude Code" } else { "Codex" };
            return self.say(&format!("{how} is not installed"), "The Ask panel needs it, signed in with your account");
        };
        self.st.drafts.insert(Field::Ask, TextBox::default());
        let m = &mut self.st.more;
        m.turn += 1;
        let turn = m.turn;
        m.chat.push(Said::Me(text.clone()));
        m.asking = Some(Asking::Thinking);
        // A folder of its own with nothing in it: there is nothing of the user's to read by accident.
        let dir = util::data_dir().join("ask");
        let link = std::sync::Mutex::new(self.link.clone());
        let post = std::sync::Arc::new(move |h| link.lock().unwrap().send(Msg::Heard(turn, h)));
        let args = ask::args(who, m.session.as_deref());
        let started = std::fs::create_dir_all(&dir).and_then(|_| console::talk(&exe, &args, &dir, text, post));
        match started {
            Ok(t) => m.talk = Some(t),
            Err(e) => {
                m.asking = None;
                m.chat.push(Said::Wrong(e.to_string()));
            }
        }
        self.reveal = true;
        self.dirty |= topic::TOOLS | topic::EDIT;
    }
    pub fn heard(&mut self, turn: u64, h: Heard) {
        let who = self.st.cfg.tools.asker;
        let m = &mut self.st.more;
        if turn != m.turn || m.asking.is_none() {
            return;
        }
        match h {
            Heard::Line(l) => {
                let begun = matches!(m.chat.last(), Some(Said::It(_)));
                for s in ask::read(who, &l, begun) {
                    match s {
                        ask::Said::Session(id) => m.session = Some(id),
                        ask::Said::Looking => m.asking = Some(Asking::Looking),
                        ask::Said::Wrong(w) => m.chat.push(Said::Wrong(w)),
                        ask::Said::More(t) => {
                            m.asking = Some(Asking::Thinking);
                            match m.chat.last_mut() {
                                Some(Said::It(s)) => s.push_str(&t),
                                _ => m.chat.push(Said::It(t)),
                            }
                        }
                    }
                }
            }
            Heard::Ended(ok, last) => {
                (m.asking, m.talk) = (None, None);
                // It has said nothing at all, or stopped in the middle.
                let silent = matches!(m.chat.last(), Some(Said::Me(_)));
                if silent || !ok && !matches!(m.chat.last(), Some(Said::Wrong(_))) {
                    let why = last.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("It ended without an answer");
                    m.chat.push(Said::Wrong(why.chars().take(400).collect()));
                }
                if self.panel() != Some(&What::Tool(Tool::Ask)) {
                    self.say(&format!("{} has answered", asker(who)), "It is in the Ask panel");
                }
            }
        }
        self.reveal = true;
        self.dirty |= topic::TOOLS;
    }

    // The news.

    fn news_fetch(&mut self, again: bool) {
        let m = &mut self.st.more;
        let fresh = m.news_at.0 == m.subject && util::now() - m.news_at.1 < FRESH && !m.news.is_empty();
        if fresh && !again {
            return;
        }
        if m.news_at.0 != m.subject {
            m.news.clear();
        }
        m.news_state = Fetch::Busy;
        jobs::news(&self.link, m.subject);
        self.dirty |= topic::TOOLS;
    }
    pub fn news_came(&mut self, subject: usize, found: Option<Vec<Story>>) {
        let m = &mut self.st.more;
        if subject != m.subject {
            return;
        }
        match found.filter(|v| !v.is_empty()) {
            Some(v) => (m.news, m.news_state, m.news_at) = (v, Fetch::Idle, (subject, util::now())),
            None => m.news_state = Fetch::Failed,
        }
        self.dirty |= topic::TOOLS;
    }

    // The terminal.

    fn term_start(&mut self) {
        if self.st.more.console.is_some() {
            return;
        }
        let wide = crate::views::home::W - 2.0 * crate::views::tools::PAD - 2.0 * crate::views::more::EDGE;
        let w = (wide / self.gfx.shared.mono_width(SIGN)) as usize;
        let shell = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()) + "\\System32\\WindowsPowerShell\\v1.0\\powershell.exe";
        let dir = std::env::var_os("USERPROFILE").map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or("C:\\".into());
        self.st.more.round += 1;
        let round = self.st.more.round;
        let link = std::sync::Mutex::new(self.link.clone());
        let post = std::sync::Arc::new(move |n| link.lock().unwrap().send(Msg::Terminal(round, n)));
        match Console::start(&format!("\"{shell}\" -NoLogo"), &dir, w, LINES, post) {
            Ok(c) => (self.st.more.console, self.st.more.term) = (Some(c), Some(Term::new(w, LINES))),
            Err(e) => self.say("The terminal could not start", &e.message()),
        }
        self.dirty |= topic::TOOLS;
    }
    pub fn term_news(&mut self, round: u64, n: News) {
        if round != self.st.more.round {
            return;
        }
        let shown = self.panel() == Some(&What::Tool(Tool::Terminal));
        let m = &mut self.st.more;
        let (Some(c), Some(t)) = (&m.console, &mut m.term) else { return };
        t.write(&c.take());
        c.write(&std::mem::take(&mut t.reply));
        if n == News::Ended {
            (m.console, m.term) = (None, None);
            if shown {
                self.close(true);
            }
        }
        self.reveal |= shown;
        if shown {
            self.dirty |= topic::TOOLS;
        }
    }
    pub fn term_write(&mut self, s: &str) {
        if let Some(c) = &self.st.more.console {
            c.write(s);
            self.reveal = true;
        }
    }
    fn term_paste(&mut self) {
        let Some(clipboard::Clip::Text(s)) = clipboard::read(self.link_host()) else { return };
        let marks = self.st.more.term.as_ref().is_some_and(|t| t.paste_marks);
        // The last line waits for the Enter key, so that nothing is done before it has been seen.
        let s = term::paste(s.trim_end_matches(['\r', '\n']), marks);
        self.term_write(&s);
    }
    /// Every key belongs to the terminal while it is open. Escape only does when a program has the screen for itself.
    pub fn term_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let Some(t) = &self.st.more.term else { return false };
        let alt = crate::win::held(VK_MENU);
        let (app, own) = (t.app_keys, t.own_screen());
        if ctrl && !alt {
            match k {
                VK_V => {
                    self.term_paste();
                    return true;
                }
                k if (VK_A.0..=VK_Z.0).contains(&k.0) => {
                    self.term_write(&((k.0 - VK_A.0 + 1) as u8 as char).to_string());
                    return true;
                }
                _ => {}
            }
        }
        let key = match k {
            VK_ESCAPE if own && !shift => {
                self.term_write("\x1b");
                return true;
            }
            VK_RETURN => {
                self.term_write("\r");
                return true;
            }
            VK_BACK => {
                self.term_write(if ctrl { "\x08" } else { "\x7f" });
                return true;
            }
            VK_TAB => {
                self.term_write(if shift { "\x1b[Z" } else { "\t" });
                return true;
            }
            VK_UP => term::Key::Up,
            VK_DOWN => term::Key::Down,
            VK_LEFT => term::Key::Left,
            VK_RIGHT => term::Key::Right,
            VK_HOME => term::Key::Home,
            VK_END => term::Key::End,
            VK_PRIOR => term::Key::PageUp,
            VK_NEXT => term::Key::PageDown,
            VK_INSERT => term::Key::Insert,
            VK_DELETE => term::Key::Delete,
            k if (VK_F2.0..=VK_F12.0).contains(&k.0) => term::Key::F((k.0 - VK_F1.0 + 1) as u8),
            _ => return false,
        };
        self.term_write(&term::key(key, (shift, alt, ctrl), app));
        true
    }

    // Exchange rates.

    /// Fetch them if this is about money and what is known is old.
    pub fn rates_wanted(&mut self, f: Field) {
        let m = &self.st.more;
        // Without a network it is not tried with every letter.
        if !self.st.cfg.tools.rates || m.rates_asked.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) || !m.rates.old(util::now()) {
            return;
        }
        if units::convert(self.st.draft(f), util::decimal_comma(), None).is_some_and(|a| a.money()) {
            self.st.more.rates_asked = Some(Instant::now());
            jobs::rates(&self.link);
        }
    }
    pub fn rates_came(&mut self, r: Rates) {
        let _ = store::save(&file("rates.json"), &r);
        self.st.more.rates = r;
        if self.finds() {
            self.edited(Field::Search);
        }
        self.dirty |= topic::TOOLS | topic::EDIT;
    }

    // Copied text.

    fn tidy_text(&mut self, id: u64, how: Tidy) {
        let Some(smooth_core::stash::StashKind::Text(t)) = self.st.stash.get(id).map(|i| i.kind.clone()) else { return };
        let new = how.apply(&t);
        // The one it was made from stays.
        if new != t && !new.trim().is_empty() {
            let kind = smooth_core::stash::StashKind::Text(new);
            self.keep_as(kind.clone(), None);
            let made = self.st.stash.items.iter().find(|i| i.kind == kind).map(|i| i.id);
            if let Some(n) = self.st.clips.iter().position(|c| Some(*c) == made) {
                self.st.selected = n;
                self.reveal = true;
            }
            self.dirty |= topic::LISTS | topic::VIEW;
        }
    }

    // Wireless devices.

    pub fn devices_look(&mut self) {
        if self.st.cfg.tools.low_battery && self.st.net.bluetooth == Some(true) {
            let _ = self.to.net.send(os::net::Cmd::Devices);
        }
        self.after(Tick::Devices, TEN_MINUTES);
    }
    pub fn devices_came(&mut self) {
        if !self.st.cfg.tools.low_battery {
            return;
        }
        let mut tell = None;
        for d in self.st.net.devices.iter().filter(|d| d.connected) {
            match d.battery {
                Some(b) if b <= LOW => {
                    if self.st.more.warned.insert(d.name.clone(), ()).is_none() {
                        tell = Some((d.name.clone(), b));
                    }
                }
                Some(b) if b >= CHARGED => drop(self.st.more.warned.remove(&d.name)),
                _ => {}
            }
        }
        if let Some((name, b)) = tell {
            self.say(&format!("{name} is nearly empty"), &format!("{} left", smooth_core::i18n::percent(b)));
        }
    }

    // Focus.

    /// While the focus timer runs: is the window in front one of those that distract?
    pub fn focus_guard(&mut self) {
        let st = &self.st;
        if !st.cfg.tools.focus_away || !st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none() && !t.left().is_zero()) {
            return;
        }
        let front = wins::root_owner(wins::foreground());
        let Some(w) = st.wins.iter().find(|w| w.hwnd == front && !w.minimized) else { return };
        let app = st.owner.get(&w.hwnd).map(|id| st.app_name(id)).unwrap_or_default();
        // The title may be newer than the list of windows.
        let title = wins::title(w.hwnd);
        let Some(word) = focus::distracts(&st.cfg.tools.distractions, &app, &w.exe, &title).map(String::from) else { return };
        if self.run.hands_off {
            return;
        }
        wins::minimize(front);
        let again = self.st.more.away.as_ref().is_some_and(|(w, t)| *w == word && t.elapsed() < Duration::from_secs(8));
        self.st.more.away = Some((word.clone(), Instant::now()));
        if !again {
            let left = self.st.timer.as_ref().map_or(0, |t| t.left().as_secs() as i64);
            self.say(&format!("{word} can wait"), &format!("Focus for another {}", smooth_core::i18n::span(left.max(60))));
        }
    }

    // Fields.

    pub fn city_add(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match smooth_core::zones::find(text) {
            Some(c) => {
                self.set(|cfg| {
                    if !cfg.tools.cities.iter().any(|x| x == c) {
                        cfg.tools.cities.push(c.into());
                    }
                });
                self.st.drafts.insert(Field::City, TextBox::default());
                self.dirty |= topic::EDIT | topic::TOOLS;
            }
            None => self.say("This city is not on the list", "Try the largest one nearby"),
        }
    }
    pub fn away_add(&mut self, text: &str) {
        let Some(w) = focus::word(text) else { return };
        self.set(|c| {
            if !c.tools.distractions.iter().any(|x| x.eq_ignore_ascii_case(&w)) {
                c.tools.distractions.push(w);
            }
        });
        self.st.drafts.insert(Field::Away, TextBox::default());
        self.dirty |= topic::EDIT | topic::TOOLS;
    }
}
