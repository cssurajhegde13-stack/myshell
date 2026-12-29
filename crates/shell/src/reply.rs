//! Answering a notification where it shows up.
use crate::app::App;
use crate::overlay::grows_from;
use crate::state::*;
use crate::views::{tells, topic};
use smooth_core::config::Island;
use smooth_core::edit::TextBox;
use smooth_core::mail::{self, Letter};
use smooth_platform::answer::Outcome;
use smooth_platform::mail::Cmd;
use smooth_platform::notify::Note;
use std::time::{Duration, Instant};

/// What has been answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Note(u32),
    Letter(u32),
}

impl App {
    /// Is a panel open where notifications show up, one that does not show them itself?
    fn pill_taken(&self) -> bool {
        self.panel().is_some_and(|w| grows_from(&self.st, w) == Some(Island::Pill) && !tells(w))
    }
    /// Show it now, or as soon as there is room for it.
    pub fn tell(&mut self, n: Note, to: To) {
        if self.pill_taken() {
            self.untold = Some((n, to));
            return;
        }
        let until = Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        let t = Toast { note: n, until, to, full: String::new() };
        if self.st.cfg.alerts.stay && t.message() {
            self.st.kept = Some(Kept { toast: t.clone(), at: Instant::now() });
        }
        self.st.toast = Some(t);
        self.dirty |= topic::NOTES;
    }
    /// The one that had to wait, unless it was seen elsewhere in the meantime.
    pub fn tell_untold(&mut self) {
        if self.st.toast.is_some() || self.pill_taken() {
            return;
        }
        let Some((n, to)) = self.untold.take() else { return };
        let news = match to {
            To::Mail(uid) => uid == 0 || self.st.post.letter(uid).is_some_and(|l| !l.seen),
            _ => self.st.notes.iter().any(|x| x.id == n.id),
        };
        if news {
            self.tell(n, to);
        }
    }

    /// These no longer have to be told about.
    pub fn untell(&mut self, which: impl Fn(&Toast) -> bool) {
        self.st.toast.take_if(|t| which(t));
        self.st.kept.take_if(|k| which(&k.toast));
        self.dirty |= topic::PILL | topic::NOTES;
    }
    /// The pointer rests on the message in the pill: show all of it.
    pub fn peek(&mut self, monitor: isize, from: smooth_core::Rect) {
        let Some(t) = self.st.told().filter(|t| t.message()).cloned() else { return };
        self.st.peek = Some(self.in_full(t));
        self.open_soft(What::Peek, monitor, from);
    }

    /// With all there is to read of it. The text of a letter may have to be fetched first; it stays unread.
    fn in_full(&mut self, mut t: Toast) -> Toast {
        match t.to {
            To::Mail(0) => t.full = self.st.post.waiting(),
            To::Mail(uid) if t.full.is_empty() => match self.st.post.texts.get(&uid) {
                Some(x) => t.full = x.clone(),
                None => self.mail_ask(Cmd::Read(uid)),
            },
            _ => {}
        }
        t
    }
    /// The message a click on this is about.
    fn message_of(&self, a: &Act) -> Option<Toast> {
        let st = &self.st;
        let told = || st.told().filter(|t| t.message());
        let plain = |note: Note, to: To| Toast { note, until: Instant::now(), to, full: String::new() };
        match a {
            Act::NoteOpen(id) | Act::NoteReply(id) | Act::NoteDismiss(id) => {
                let note = st.notes.iter().find(|n| *id != 0 && n.id == *id).map(|n| plain(n.clone(), To::Sender));
                note.or_else(|| told().filter(|t| t.note.id == *id).cloned())
            }
            // One that is open says everything already.
            Act::MailReply(_) if st.post.open.is_some() => None,
            Act::Do(Do::MailRead(0)) => told().filter(|t| t.to == To::Mail(0)).cloned(),
            Act::Do(Do::MailRead(uid)) | Act::MailReply(uid) => st.post.letter(*uid).map(|l| plain(st.post.note(&st.cfg.tools.mail, l), To::Mail(*uid))),
            _ => None,
        }
    }
    /// The message under the pointer in an open panel, and its row, as wide as the panel.
    pub fn under(&self) -> Option<(Toast, isize, smooth_core::Rect)> {
        let (win, slot, place) = self.hover?;
        let s = self.screens.iter().find(|s| s.input == win)?;
        let panel = s.surface(slot).filter(|p| tells(&p.what) && !self.soft && self.shown.menu.is_none())?;
        let (spot, r) = s.spot(slot, place?)?;
        Some((self.message_of(&spot.act)?, s.m.id, smooth_core::rect(panel.rect.x, r.y, panel.rect.w, r.h)))
    }
    pub fn glancing(&self) -> bool {
        self.shown.tip.as_ref().is_some_and(|t| t.what == What::Glance)
    }
    /// Show all of the message the pointer rests on, next to the panel it is in.
    pub fn glance(&mut self) {
        let Some((t, monitor, from)) = self.under() else { return };
        if !(self.glancing() && self.st.glance.as_ref().is_some_and(|g| g.note == t.note && g.to == t.to)) {
            self.st.glance = Some(self.in_full(t));
        }
        self.shown.tip = Some(crate::overlay::Panel { what: What::Glance, monitor, from });
        self.dirty |= topic::VIEW;
    }
    /// The list has changed, and with it what is under the pointer.
    pub fn glance_again(&mut self) {
        if self.glancing() {
            self.hover = None;
        }
    }

    pub fn reply_to(&mut self, id: u32, monitor: isize) {
        let shown = self.st.peek.iter().chain(&self.st.toast).chain(self.st.kept.as_ref().map(|k| &k.toast)).map(|t| &t.note);
        let Some(note) = self.st.notes.iter().chain(shown).find(|n| n.id == id && n.reply.is_some()).cloned() else { return };
        self.reply_begin(note, None, monitor);
    }
    pub fn reply_to_letter(&mut self, uid: u32, monitor: isize) {
        let Some(l) = self.st.post.letter(uid).filter(|l| mail::post(&self.st.cfg.tools.mail, l).is_some()).cloned() else { return };
        let read = self.st.post.open.as_ref().filter(|o| o.0 == uid).and_then(|o| o.1.clone());
        let mut note = self.st.post.note(&self.st.cfg.tools.mail, &l);
        match read {
            Some(t) => note.body = t,
            None => self.mail_ask(Cmd::Read(uid)),
        }
        self.reply_begin(note, Some(l), monitor);
    }
    fn reply_begin(&mut self, note: Note, letter: Option<Letter>, monitor: isize) {
        // What was begun for somebody must not end up with somebody else.
        let same = self.st.answering.as_ref().is_some_and(|a| {
            let one = match (&a.letter, &letter) {
                (Some(a), Some(b)) => a.uid == b.uid,
                (None, None) => a.note.aumid == note.aumid && a.note.title == note.title,
                _ => false,
            };
            one && a.stage != Handing::Sending
        });
        if !same {
            self.st.drafts.insert(Field::Reply, TextBox::default());
        }
        self.st.answering = Some(Answering { note, stage: Handing::Writing, letter, why: String::new(), late: false });
        self.st.toast = None;
        self.dirty |= topic::NOTES | topic::EDIT;
        self.open(What::Reply, Some(monitor), None);
    }
    pub fn reply_send(&mut self, text: String) {
        let Some(a) = self.st.answering.as_mut().filter(|a| a.stage != Handing::Sending && !text.is_empty()) else { return };
        a.stage = Handing::Sending;
        a.late = a.letter.is_none() && !self.st.notes.iter().any(|n| n.id == a.note.id);
        match a.letter.clone() {
            Some(l) => self.mail_ask(Cmd::Answer(l, text)),
            None => crate::jobs::answer(&self.link, &a.note, text),
        }
        self.dirty |= topic::VIEW;
    }
    pub fn answered(&mut self, whose: Whose, o: Outcome, why: String) {
        // Another one may have been begun since.
        let current = self.st.answering.as_ref().is_some_and(|a| {
            let it = match whose {
                Whose::Note(id) => a.letter.is_none() && a.note.id == id,
                Whose::Letter(uid) => a.letter.as_ref().is_some_and(|l| l.uid == uid),
            };
            it && a.stage == Handing::Sending
        });
        let open = current && self.panel() == Some(&What::Reply);
        if o == Outcome::Taken {
            let (app, late) = self.st.answering.as_ref().filter(|_| current).map_or_else(Default::default, |a| (a.note.app.clone(), a.late));
            match whose {
                Whose::Note(id) => self.dismiss(id),
                Whose::Letter(uid) => self.mail_seen(uid, true),
            }
            if current {
                self.st.answering = None;
                self.st.drafts.insert(Field::Reply, TextBox::default());
            }
            let untold = self.untold.take();
            if open {
                self.close(true);
            }
            self.untold = untold;
            if late {
                self.say("Did your reply go out?", &format!("The message was read elsewhere. Look in {}", if app.is_empty() { "the app" } else { &app }));
            } else {
                self.say("Reply sent", &if app.is_empty() { app } else { format!("Handed to {app}") });
            }
        } else {
            if current {
                if let Some(a) = &mut self.st.answering {
                    a.stage = Handing::Failed(o);
                    a.why = why;
                }
            }
            if !open && o == Outcome::Refused {
                self.say("Your reply was not sent", "Press Reply again; the text is still there");
            } else if !open {
                self.say("A reply may not have been sent", "Look in the app before you send it again");
            }
        }
        self.dirty |= topic::VIEW;
    }
}
