//! What is on the desk: notes, the calculator, alarms, and being told about one's own entries.
//! What they mean is decided in `core/notes.rs`, `core/alarm.rs` and `core/store.rs`.
use crate::app::{file, App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::alarm::{self, Alarm};
use smooth_core::config::Tool;
use smooth_core::date::{clock, minutes, stamp, Date};
use smooth_core::edit::TextBox;
use smooth_core::lyrics::{self, Lyrics, Version};
use smooth_core::notes::{self, Note};
use smooth_core::{calc, store};
use smooth_platform::{audio, files, util};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How many results the calculator remembers.
const TAPE: usize = 100;
/// So many songs keep their words, for whoever goes back and forth.
const HEARD: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Search {
    #[default]
    Done,
    /// Nobody has been asked yet.
    Waiting,
    Asking,
    /// The other side does not answer.
    Failed,
}
/// The words of a song.
#[derive(Default)]
pub struct Words {
    /// The title and artist they belong to.
    pub song: (String, String),
    pub long: f64,
    versions: Vec<Version>,
    pub now: Lyrics,
    pub search: Search,
}

#[derive(Default)]
pub struct Desk {
    pub notes: Vec<Note>,
    pub books: Vec<String>,
    /// The folder on show; none for all.
    pub book: Option<String>,
    /// The folder and file of the note that is open.
    pub open: Option<(String, String)>,
    /// A new folder is being named.
    pub naming: bool,
    past: Vec<(String, usize)>,
    future: Vec<(String, usize)>,
    pushed: Option<Instant>,

    /// What was calculated, the latest last.
    pub tape: Vec<(String, String)>,

    pub alarms: Vec<Alarm>,
    /// What rings now: its time and name.
    pub ringing: Option<(i64, String)>,
    /// What rings again in a few minutes.
    pub snooze: Option<(i64, String)>,
    /// Up to when alarms and entries have been looked at.
    looked: i64,
    pub watch: Watch,
    /// Downloads are being watched.
    watching: bool,
}

#[derive(Default)]
pub struct Watch {
    pub since: Option<Instant>,
    before: Duration,
    pub laps: Vec<Duration>,
}
impl Watch {
    pub fn time(&self) -> Duration {
        self.before + self.since.map_or(Duration::ZERO, |s| s.elapsed())
    }
}

impl Desk {
    pub fn current(&self) -> Option<&Note> {
        let o = self.open.as_ref()?;
        self.notes.iter().find(|n| (&n.book, &n.file) == (&o.0, &o.1))
    }
    fn current_mut(&mut self) -> Option<&mut Note> {
        let o = self.open.clone()?;
        self.notes.iter_mut().find(|n| n.book == o.0 && n.file == o.1)
    }
    /// The notes the list shows.
    pub fn shown(&self, query: &str) -> Vec<&Note> {
        self.notes.iter().filter(|n| self.book.as_ref().is_none_or(|b| *b == n.book) && notes::matches(n, query)).collect()
    }
}

fn note_path(book: &str, name: &str) -> PathBuf {
    let dir = file("notes");
    if book.is_empty() { dir } else { dir.join(book) }.join(name)
}

impl App {
    pub fn desk_load(&mut self) {
        self.st.desk.tape = store::load(&file("tape.json"));
        self.st.desk.alarms = store::load(&file("alarms.json"));
        self.st.desk.looked = self.st.now;
        self.more_load();
    }
    pub fn desk_open(&mut self, t: Tool) {
        match t {
            Tool::Notes => {
                self.notes_read();
                self.st.desk.naming = false;
                self.st.drafts.insert(Field::NoteFind, TextBox::default());
                if self.st.desk.current().is_some() {
                    self.note_edit();
                } else {
                    self.st.desk.open = None;
                }
            }
            Tool::Calendar => self.st.day = self.st.today(),
            Tool::Music => {
                // It may answer by now.
                if self.st.lyrics.search == Search::Failed {
                    self.st.lyrics = Words::default();
                }
                self.lyrics_wanted();
            }
            Tool::Downloads => crate::jobs::finished(&self.link),
            Tool::Mail => {
                self.st.post.open = None;
                self.mail_look();
            }
            t => self.more_open(t),
        }
        self.set_field(self.home_field());
    }

    // Music and downloads.

    /// Ask for the words of what plays, if they are to be shown and are not known yet.
    pub fn lyrics_wanted(&mut self) {
        let open = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Tool(Tool::Music));
        let cfg = &self.st.cfg.tools;
        let Some(t) = self.st.track.as_ref().filter(|t| cfg.lyrics && (open || cfg.lyrics_pill && t.playing)) else { return };
        let (song, long) = ((t.title.clone(), t.artist.clone()), t.duration);
        if song.0.is_empty() {
            return;
        }
        let w = &mut self.st.lyrics;
        if song != w.song {
            let was = std::mem::take(w);
            let heard = &mut self.st.heard;
            if was.search == Search::Done && !was.versions.is_empty() {
                heard.retain(|x| x.song != was.song);
                heard.insert(0, was);
                heard.truncate(HEARD);
            }
            *w = match heard.iter().position(|x| x.song == song) {
                Some(i) => heard.remove(i),
                None => Words { song, long, search: Search::Waiting, ..Default::default() },
            };
            self.reveal = true;
            self.dirty |= topic::TOOLS;
        }
        // A player says how long it is a moment after it has said what it is, or corrects itself.
        if long > 0.0 && (long - w.long).abs() > 1.0 {
            w.long = long;
            w.now = lyrics::choose(&w.versions, long);
            if w.search == Search::Done && w.now == Lyrics::Unknown {
                w.search = Search::Waiting;
            }
            self.reveal = true;
            self.dirty |= topic::TOOLS;
        }
        if w.search == Search::Waiting {
            if w.long > 0.0 {
                self.lyrics_ask();
            } else {
                self.after(Tick::Lyrics, 1500);
            }
        }
    }
    /// Whether or not anybody knows how long it is.
    pub fn lyrics_ask(&mut self) {
        let w = &mut self.st.lyrics;
        if w.search == Search::Waiting && !w.song.0.is_empty() {
            w.search = Search::Asking;
            crate::songs::look(&self.link, w.song.clone(), w.long);
        }
    }
    pub fn lyrics_came(&mut self, song: (String, String), found: Vec<Version>, end: Option<bool>) {
        let w = &mut self.st.lyrics;
        // By now it may be another song.
        if song != w.song {
            return;
        }
        w.versions.extend(found);
        let now = lyrics::choose(&w.versions, w.long);
        if now != w.now {
            w.now = now;
            self.reveal = true;
        }
        match end {
            Some(false) if w.now == Lyrics::Unknown => w.search = Search::Failed,
            Some(_) => w.search = Search::Done,
            None => {}
        }
        self.dirty |= topic::TOOLS | topic::MEDIA;
    }
    /// Milliseconds until the next line.
    pub fn verse_step(&self) -> Option<u64> {
        self.st.verse_left().map(|s| (s * 1000.0) as u64 + 5)
    }
    /// How long until the panel looks different: the next line, or the next second.
    pub fn music_step(&self) -> u64 {
        self.verse_step().map_or(1000, |ms| ms.min(1000))
    }
    pub fn downloads_came(&mut self, e: smooth_platform::downloads::Event) {
        self.st.downloads = e.now;
        self.dirty |= topic::PILL | topic::TOOLS;
        if let Some(p) = e.done {
            let name = std::path::Path::new(&p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            self.say(&name, "Downloaded. Click to show it");
            if let Some(t) = &mut self.st.toast {
                t.to = To::File(p);
            }
            if self.panel() == Some(&What::Tool(Tool::Downloads)) {
                crate::jobs::finished(&self.link);
            }
        }
    }
    /// Start watching for downloads, or stop.
    pub fn downloads_watch(&mut self) {
        let on = self.st.cfg.tools.on(Tool::Downloads);
        smooth_platform::downloads::ON.store(on, std::sync::atomic::Ordering::Relaxed);
        if on && !self.st.desk.watching {
            self.st.desk.watching = true;
            smooth_platform::downloads::watch(self.link.post(crate::jobs::Msg::Downloads));
        } else if !on {
            self.st.downloads.clear();
        }
    }

    // Calls.

    /// Has a call begun or ended?
    pub fn call_look(&mut self) {
        use smooth_core::calls;
        let st = &mut self.st;
        let now = calls::on_call(&st.in_use.microphone, st.call.as_ref().map(|c| c.exe.as_str())).filter(|_| st.cfg.tools.calls).cloned();
        if now.as_ref() == st.call.as_ref().map(|c| &c.exe) {
            return;
        }
        // The next call is not to begin with what was switched off for this one.
        if let Some(old) = st.call.take() {
            if old.quiet {
                let _ = self.to.audio.send(audio::Cmd::MicMute(false));
            }
            if old.deaf {
                let _ = self.to.audio.send(audio::Cmd::SessionMute(old.exe, false));
            }
        }
        self.st.call = now.and_then(|exe| Some(Call { name: calls::caller(&exe)?.name, exe, since: Instant::now(), deaf: false, quiet: false }));
        self.dirty |= topic::PILL | topic::SOUND;
        if self.st.call.is_none() && self.panel() == Some(&What::Quick(Quick::Call)) {
            self.close(false);
        }
    }
    fn call_do(&mut self, d: Do) {
        let muted = self.st.sound.mic_muted.unwrap_or(false);
        let Some(call) = &mut self.st.call else { return };
        let exe = call.exe.clone();
        let own: Vec<isize> = self.st.wins.iter().filter(|w| w.exe.eq_ignore_ascii_case(&exe)).map(|w| w.hwnd).collect();
        match d {
            Do::CallMic => {
                call.quiet = !muted;
                self.st.sound.mic_muted = self.st.sound.mic_muted.map(|m| !m);
                let _ = self.to.audio.send(audio::Cmd::MicMute(!muted));
            }
            Do::CallSound => {
                call.deaf = !call.deaf;
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, call.deaf));
            }
            Do::CallGo => {
                self.close(false);
                match own.first() {
                    Some(h) => smooth_platform::wins::activate(*h),
                    // It has no window now; starting it again shows the one that runs.
                    None => drop(util::open(&exe)),
                }
            }
            Do::CallEnd => {
                let link = self.link.clone();
                util::thread("hang up", move || {
                    let names = smooth_core::calls::caller(&exe).map_or(&[][..], |c| c.hang_up);
                    if !smooth_platform::calls::press(&own, names) {
                        link.send(crate::jobs::Msg::NoHangUp);
                    }
                });
            }
            _ => {}
        }
        self.dirty |= topic::PILL | topic::SOUND;
    }

    // Notes.

    /// Look at the files, which may have been changed by something else. What is not written yet stays as it is.
    fn notes_read(&mut self) {
        self.notes_save();
        let (mut all, books) = notes::load(&file("notes"));
        let d = &mut self.st.desk;
        for n in d.notes.drain(..).filter(|n| n.changed) {
            all.retain(|x| (&x.book, &x.file) != (&n.book, &n.file));
            all.insert(0, n);
        }
        (d.notes, d.books) = (all, books);
        if d.book.as_ref().is_some_and(|b| !d.books.contains(b)) {
            d.book = None;
        }
    }
    /// Write down what is different. True if all of it could be written.
    pub fn notes_save(&mut self) -> bool {
        let mut ok = true;
        for n in self.st.desk.notes.iter_mut().filter(|n| n.changed) {
            let done = store::write_atomic(&note_path(&n.book, &n.file), n.text.as_bytes()).is_ok();
            n.changed = !done;
            ok &= done;
        }
        ok
    }
    fn note_edit(&mut self) {
        let Some(n) = self.st.desk.current() else { return };
        let t = TextBox { lines: true, ..TextBox::new(&n.text) };
        self.st.drafts.insert(Field::Note, t);
        let d = &mut self.st.desk;
        (d.past, d.future, d.pushed) = (vec![], vec![], None);
        self.reveal = true;
    }
    pub fn note_new(&mut self) {
        self.notes_save();
        let d = &mut self.st.desk;
        let book = d.book.clone().unwrap_or_default();
        // Two in one second must not end up in one file.
        let base = stamp(util::local_now());
        let file =
            (0..).map(|n| if n == 0 { format!("{base}.txt") } else { format!("{base} {n}.txt") }).find(|f| !d.notes.iter().any(|x| x.file == *f && x.book == book) && !note_path(&book, f).exists());
        let file = file.unwrap_or_default();
        d.open = Some((book.clone(), file.clone()));
        d.notes.insert(0, Note { book, file, at: util::now(), ..Default::default() });
        self.note_edit();
        self.set_field(Some(Field::Note));
    }
    /// Leave the note that is open. One without a word in it is gone.
    pub fn note_leave(&mut self) {
        let empty = self.st.desk.current().is_some_and(|n| n.text.trim().is_empty());
        if empty {
            self.note_gone();
        }
        if !self.notes_save() {
            self.say("A note could not be saved", "It is kept here and tried again");
            self.after(Tick::Save, 5000);
        }
    }
    fn note_gone(&mut self) {
        let Some((book, name)) = self.st.desk.open.take() else { return };
        self.st.desk.notes.retain(|n| (&n.book, &n.file) != (&book, &name));
        let p = note_path(&book, &name);
        if p.exists() && !self.run.hands_off {
            files::recycle(&p);
        }
    }
    /// The text in the editor is different.
    pub fn note_edited(&mut self) {
        let Some(t) = self.st.drafts.get(&Field::Note).map(|t| t.text.clone()) else { return };
        let d = &mut self.st.desk;
        let Some(n) = d.current_mut() else { return };
        let old = std::mem::replace(&mut n.text, t);
        if old == n.text {
            return;
        }
        (n.changed, n.at) = (true, util::now());
        // One step back is what was typed in one go.
        let big = old.len().abs_diff(n.text.len()) > 4;
        if big || d.pushed.is_none_or(|p| p.elapsed() > Duration::from_millis(900)) {
            let at = old.chars().count();
            d.past.push((old, at));
            if d.past.len() > 200 {
                d.past.remove(0);
            }
        }
        d.pushed = Some(Instant::now());
        d.future.clear();
        self.reveal = true;
        self.unsaved.notes = true;
        self.later(Tick::Save, 900);
        self.dirty |= topic::TOOLS;
    }
    fn note_undo(&mut self, back: bool) {
        let Some(now) = self.st.drafts.get(&Field::Note).map(|t| (t.text.clone(), t.caret)) else { return };
        let d = &mut self.st.desk;
        let (from, to) = if back { (&mut d.past, &mut d.future) } else { (&mut d.future, &mut d.past) };
        let Some((text, at)) = from.pop() else { return };
        to.push(now);
        d.pushed = None;
        let mut t = TextBox { lines: true, ..TextBox::new(&text) };
        t.place(at, false);
        self.st.drafts.insert(Field::Note, t);
        if let Some(n) = self.st.desk.current_mut() {
            (n.text, n.changed, n.at) = (text, true, util::now());
        }
        self.reveal = true;
        self.unsaved.notes = true;
        self.later(Tick::Save, 900);
        self.dirty |= topic::EDIT | topic::TOOLS;
    }
    pub fn note_book(&mut self, name: &str) {
        if name.is_empty() {
            self.st.desk.naming = false;
            return;
        }
        let Some(f) = notes::folder(name) else { return self.say("Windows does not allow this name", "Try another one") };
        if std::fs::create_dir_all(note_path(&f, "")).is_err() {
            return self.say("The notebook could not be made", "");
        }
        self.notes_read();
        self.st.desk.book = Some(f);
        self.st.desk.naming = false;
        self.st.drafts.insert(Field::NoteBook, TextBox::default());
        self.set_field(Some(Field::NoteFind));
        self.dirty |= topic::TOOLS | topic::EDIT;
    }
    /// Put the open note into the next notebook.
    fn note_move(&mut self) {
        if !self.notes_save() {
            return;
        }
        let Some((book, name)) = self.st.desk.open.clone() else { return };
        let mut all = vec![String::new()];
        all.extend(self.st.desk.books.iter().cloned());
        let i = all.iter().position(|b| *b == book).unwrap_or(0);
        let next = all[(i + 1) % all.len()].clone();
        let (from, to) = (note_path(&book, &name), note_path(&next, &name));
        if next == book || to.exists() || from.exists() && std::fs::rename(&from, &to).is_err() {
            return;
        }
        if let Some(n) = self.st.desk.current_mut() {
            n.book = next.clone();
        }
        self.st.desk.open = Some((next, name));
    }

    // The calculator.

    pub fn calc_edited(&mut self) {
        self.rates_wanted(Field::Calc);
        let Some(last) = self.st.desk.tape.last().map(|t| t.1.clone()) else { return };
        let t = self.st.drafts.entry(Field::Calc).or_default();
        // A sign alone goes on from the last result.
        if t.text.chars().count() == 1 && "+-*/×÷^%".contains(t.text.as_str()) {
            let s = last + &t.text;
            t.set(&s);
        }
    }
    pub fn calc_done(&mut self) {
        let text = self.st.draft(Field::Calc).trim().to_string();
        let Some((s, _)) = crate::more::answer(&self.st, &text) else { return };
        let d = &mut self.st.desk;
        d.tape.push((text, s));
        let n = d.tape.len();
        d.tape.drain(..n.saturating_sub(TAPE));
        self.st.drafts.insert(Field::Calc, TextBox::default());
        self.tape_save();
    }
    fn tape_save(&mut self) {
        let _ = store::save(&file("tape.json"), &self.st.desk.tape);
        self.dirty |= topic::TOOLS | topic::EDIT;
    }
    fn calc_key(&mut self, k: char) {
        self.set_field(Some(Field::Calc));
        let t = self.st.drafts.entry(Field::Calc).or_default();
        match k {
            '=' => return self.calc_done(),
            'C' => t.set(""),
            '<' => t.delete(smooth_core::edit::Move::Left),
            // The one that is missing.
            '(' => {
                let b = t.before(t.caret);
                let open = b.matches('(').count() > b.matches(')').count();
                let after = b.ends_with(|c: char| c.is_ascii_digit() || matches!(c, ')' | '%' | '.' | ','));
                t.insert(if open && after { ")" } else { "(" })
            }
            k => t.insert(k.encode_utf8(&mut [0; 4])),
        }
        self.calc_edited();
        self.dirty |= topic::EDIT;
    }

    // Alarms and entries.

    fn alarms_changed(&mut self) {
        if store::save(&file("alarms.json"), &self.st.desk.alarms).is_err() {
            self.say("The alarms could not be saved", "");
        }
        self.dirty |= topic::TOOLS;
    }
    pub fn alarm_add(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let Some(a) = alarm::parse(text, util::local_now()) else { return self.say("When should it ring?", "Something like 7:30 wake up, or 18:00 weekdays") };
        self.st.desk.alarms.push(a);
        self.st.desk.alarms.sort_by_key(|a| a.at);
        self.st.drafts.insert(Field::Alarm, TextBox::default());
        self.dirty |= topic::EDIT;
        self.alarms_changed();
    }
    /// Has anything come due since the last look? Once a minute.
    pub fn desk_look(&mut self) {
        let now = self.st.now;
        // The clock may have been set back; and what a long absence has missed is no use now.
        let was = self.st.desk.looked.min(now).max(now - 12 * 3600);
        self.st.desk.looked = now;
        if was == now {
            return;
        }
        let mut due: Vec<(i64, String)> = vec![];
        if self.st.cfg.tools.on(Tool::Clock) {
            due.extend(self.st.desk.alarms.iter().filter_map(|a| Some((a.due(was, now)?, a.title.clone()))));
        }
        if self.st.desk.snooze.as_ref().is_some_and(|s| s.0 <= now) {
            due.extend(self.st.desk.snooze.take());
        }
        let mut off = false;
        for a in self.st.desk.alarms.iter_mut().filter(|a| a.on && a.days == 0 && a.once <= now) {
            a.on = false;
            off = true;
        }
        if off {
            self.alarms_changed();
        }
        if let Some((t, title)) = due.into_iter().max_by_key(|d| d.0) {
            if now - t > 600 {
                self.say(&format!("Missed alarm: {}", clock(minutes(t), self.st.h24())), &title);
            } else {
                self.ring(t, title);
            }
            return;
        }
        if self.st.cfg.tools.remind {
            let entry = self.st.own.iter().filter_map(|e| Some((e.due(was, now)?, e))).max_by_key(|x| x.0);
            if let Some((_, e)) = entry {
                let about = match &e.cost {
                    Some((s, v)) => format!("{} · due today", store::money(s, *v)),
                    None if minutes(e.start) == 0 => "Today".into(),
                    None => "Now".into(),
                };
                let title = e.title.clone();
                self.say(&title, &about);
                if !self.st.cfg.alerts.do_not_disturb && !self.run.hands_off {
                    util::beep();
                }
            }
        }
    }
    fn ring(&mut self, t: i64, title: String) {
        let name = if title.is_empty() { "Alarm".to_string() } else { title.clone() };
        self.say(&format!("{}  {name}", clock(minutes(t), self.st.h24())), "Click here to stop it");
        if let Some(x) = &mut self.st.toast {
            (x.to, x.until) = (To::Alarm, Instant::now() + Duration::from_secs(60));
        }
        self.st.desk.ringing = Some((t, title));
        if !self.run.hands_off {
            audio::ring(true);
        }
        self.later(Tick::Hush, 60_000);
        self.dirty |= topic::TOOLS;
    }
    /// Stop ringing, and ring again in five minutes if wanted.
    pub fn hush(&mut self, again: bool) {
        audio::ring(false);
        self.cancel(Tick::Hush);
        let was = self.st.desk.ringing.take();
        if let Some((_, title)) = was.filter(|_| again) {
            self.st.desk.snooze = Some((self.st.now - self.st.now.rem_euclid(60) + 300, title));
        }
        if self.st.toast.as_ref().is_some_and(|t| t.to == To::Alarm) {
            self.st.toast = None;
        }
        self.dirty |= topic::TOOLS | topic::NOTES | topic::PILL;
    }

    // Clicks and keys.

    pub fn desk_do(&mut self, d: Do) {
        match d {
            Do::NoteNew => self.note_new(),
            Do::NoteShow(book, name) => {
                self.st.desk.open = Some((book, name));
                self.note_edit();
                self.set_field(Some(Field::Note));
            }
            Do::NoteList => {
                self.note_leave();
                self.st.desk.open = None;
                self.notes_read();
                self.set_field(Some(Field::NoteFind));
            }
            Do::NoteBook(b) => self.st.desk.book = b,
            Do::NoteName => {
                self.st.desk.naming ^= true;
                self.set_field(Some(if self.st.desk.naming { Field::NoteBook } else { Field::NoteFind }));
            }
            Do::NoteMove => self.note_move(),
            Do::NoteDelete => {
                self.note_gone();
                self.set_field(Some(Field::NoteFind));
                self.say("Note deleted", "It is in the Recycle Bin");
            }
            Do::NoteTick(at) => {
                if let Some(t) = self.st.drafts.get_mut(&Field::Note) {
                    if let Some(s) = notes::tick(&t.text, at) {
                        // As long as before, so the caret stays where it is.
                        t.text = s;
                    }
                }
                self.dirty |= topic::EDIT;
                self.note_edited();
            }
            Do::NoteBox => {
                if let Some(t) = self.st.drafts.get_mut(&Field::Note) {
                    notes::boxed(t);
                }
                self.set_field(Some(Field::Note));
                self.note_edited();
            }
            Do::Calc(k) => self.calc_key(k),
            Do::CalcUse(s) => {
                self.set_field(Some(Field::Calc));
                self.st.drafts.entry(Field::Calc).or_default().insert(&s);
                self.dirty |= topic::EDIT;
            }
            Do::CalcClear => {
                self.st.desk.tape.clear();
                self.tape_save();
            }
            Do::AlarmOn(i) => {
                let now = util::local_now();
                if let Some(a) = self.st.desk.alarms.get_mut(i) {
                    let on = !a.on;
                    a.switch(on, now);
                }
                self.alarms_changed();
            }
            Do::AlarmDay(i, day) => {
                let now = util::local_now();
                if let Some(a) = self.st.desk.alarms.get_mut(i) {
                    a.flip_day(day, now);
                }
                self.alarms_changed();
            }
            Do::AlarmDelete(i) => {
                if i < self.st.desk.alarms.len() {
                    self.st.desk.alarms.remove(i);
                }
                self.alarms_changed();
            }
            Do::AlarmStop(again) => self.hush(again),
            Do::CallMic | Do::CallSound | Do::CallGo | Do::CallEnd => self.call_do(d),
            Do::MailJoin | Do::MailLook | Do::MailRead(_) | Do::MailBack | Do::MailSeen(..) | Do::MailLeave => self.mail_do(d),
            Do::Words => {
                self.st.lyrics = Words::default();
                self.lyrics_wanted();
            }
            Do::WordsShow => {
                self.st.words ^= true;
                self.reveal = true;
                self.dirty |= topic::TOOLS;
            }
            Do::Picture => crate::jobs::choose_picture(&self.link),
            Do::Watch => {
                let w = &mut self.st.desk.watch;
                match w.since.take() {
                    Some(s) => w.before += s.elapsed(),
                    None => w.since = Some(Instant::now()),
                }
                self.cancel(Tick::Second);
            }
            Do::WatchLap => {
                let w = &mut self.st.desk.watch;
                if w.since.is_some() {
                    let t = w.time();
                    w.laps.push(t);
                } else {
                    *w = Watch::default();
                }
            }
            d => self.more_do(d),
        }
        // The pill shows the stopwatch.
        self.dirty |= topic::TOOLS | topic::TIMER;
    }
    /// The keys of the panels behind Win+Alt. True if it was one.
    pub fn desk_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if k == VK_F1 {
            self.open(What::Settings(Page::Keys), None, None);
            return true;
        }
        let Some(What::Tool(t)) = self.panel().cloned() else { return false };
        match (t, k) {
            (Tool::Notes, VK_N) if ctrl => {
                self.note_leave();
                self.note_new();
            }
            (Tool::Notes, VK_F) if ctrl => self.desk_do(Do::NoteList),
            (Tool::Terminal, k) => return self.term_key(k, ctrl, shift),
            _ if self.st.field == Some(Field::Note) => return self.note_key(k, ctrl, shift),
            (Tool::Calculator, VK_ESCAPE) if !self.st.draft(Field::Calc).is_empty() => self.calc_key('C'),
            _ => return false,
        }
        self.dirty |= topic::TOOLS;
        true
    }
    fn note_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let page = match k {
            VK_UP => -1,
            VK_DOWN => 1,
            VK_PRIOR => -14,
            VK_NEXT => 14,
            _ => 0,
        };
        if page != 0 && !ctrl {
            self.note_rows(page, shift);
            return true;
        }
        match k {
            VK_Z | VK_Y if ctrl => {
                self.note_undo(k == VK_Z && !shift);
                return true;
            }
            VK_HOME | VK_END if ctrl => {
                if let Some(t) = self.st.drafts.get_mut(&Field::Note) {
                    let at = if k == VK_HOME { 0 } else { t.len() };
                    t.place(at, shift);
                }
                self.reveal = true;
                self.dirty |= topic::EDIT;
                return true;
            }
            VK_RETURN if self.focus.is_none() => {}
            // Moving about in the text brings the caret into view.
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END => {
                self.reveal = true;
                return false;
            }
            _ => return false,
        }
        if let Some(t) = self.st.drafts.get_mut(&Field::Note) {
            notes::enter(t);
        }
        self.dirty |= topic::EDIT;
        self.note_edited();
        true
    }
    /// Go up or down some rows, as they are on the screen.
    fn note_rows(&mut self, by: i32, select: bool) {
        let Some((n, slot)) = self.front() else { return };
        let Some((r, _)) = self.screens[n].surface(slot).and_then(|s| s.page.edit(Field::Note)) else { return };
        let sh = self.gfx.shared.clone();
        if let Some(t) = self.st.drafts.get_mut(&Field::Note) {
            let at = crate::views::notes::beside(&sh, &t.text, r.w, t.caret, by);
            t.place(at, select);
        }
        self.reveal = true;
        self.dirty |= topic::EDIT;
    }
}

/// A result the way the user writes numbers.
pub fn shown(v: f64) -> String {
    let s = calc::show(v);
    if util::decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
/// What is said about an entry of one's own: its price, and how often it comes.
pub fn about(e: &store::OwnEvent) -> String {
    use store::Every;
    let every = match e.every {
        Every::Once => "",
        Every::Day => "every day",
        Every::Week => "every week",
        Every::Month => "every month",
        Every::Year => "every year",
    };
    let cost = e.cost.as_ref().map(|(s, v)| store::money(s, *v)).unwrap_or_default();
    [cost.as_str(), every].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}
/// When an alarm rings: `in 7 h 20 min`.
pub fn until(a: &Alarm, now: i64) -> String {
    match a.next(now) {
        None => "Off".into(),
        Some(t) if t - now < 86400 => format!("In {}", smooth_core::date::span(t - now)),
        Some(t) => smooth_core::i18n::long_date(Date::of(t)),
    }
}
