//! The user's mailbox: joining it, asking for new mail, reading.
//! The password goes from the field to the vault of Windows and is kept nowhere else.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Tool;
use smooth_core::edit::TextBox;
use smooth_core::mail::{self, Letter, Sent, Trouble};
use smooth_platform::answer::Outcome;
use smooth_platform::mail::{forget_password, start, Cmd, Event};
use smooth_platform::notify::Note;
use std::sync::mpsc::Sender;

const EVERY: u64 = 5 * 60_000;

#[derive(Default)]
pub struct Post {
    ask: Option<Sender<Cmd>>,
    /// Whose mailbox the thread looks after.
    whose: String,
    pub joining: bool,
    pub busy: bool,
    pub letters: Vec<Letter>,
    pub trouble: Option<Trouble>,
    /// The letter that is read, and its text once it is there.
    pub open: Option<(u32, Option<String>)>,
    /// What the letters say that were read or pointed at.
    pub texts: std::collections::BTreeMap<u32, String>,
    /// The newest one that has been told about.
    told: Option<u32>,
}
impl Post {
    pub fn unread(&self) -> usize {
        self.letters.iter().filter(|l| !l.seen).count()
    }
    pub fn letter(&self, uid: u32) -> Option<&Letter> {
        self.letters.iter().find(|l| l.uid == uid)
    }
    /// The unread ones, a line each.
    pub fn waiting(&self) -> String {
        self.letters.iter().filter(|l| !l.seen).take(12).map(|l| format!("{}: {}", l.from, if l.subject.is_empty() { "No subject" } else { &l.subject })).collect::<Vec<_>>().join("\n")
    }
    /// A letter as something that can be told about.
    pub fn note(&self, own: &str, l: &Letter) -> Note {
        let subject = if l.subject.is_empty() { "No subject" } else { &l.subject };
        Note {
            id: 0,
            app: mail::provider(own).map_or("Mail", |p| p.name).into(),
            aumid: String::new(),
            title: l.from.clone(),
            body: subject.into(),
            earlier: vec![],
            unread: 0,
            at: l.at,
            face: None,
            link: None,
            reply: None,
        }
    }
    /// Unread letters that have come since the last look.
    fn fresh(&mut self) -> Vec<Letter> {
        let newest = self.letters.iter().map(|l| l.uid).max().unwrap_or(0);
        let told = self.told.replace(newest.max(self.told.unwrap_or(0)));
        told.map_or(vec![], |t| self.letters.iter().filter(|l| l.uid > t && !l.seen).cloned().collect())
    }
}

impl App {
    /// Look after the mailbox of the settings, if there is one.
    pub fn mail_begin(&mut self) {
        let who = self.st.cfg.tools.mail.clone();
        let on = !who.is_empty() && self.st.cfg.tools.on(Tool::Mail);
        if on && self.st.post.whose == who {
            return;
        }
        if !self.st.post.joining {
            self.st.post = Post::default();
            self.mail_known();
        }
        if on {
            self.mail_thread(&who);
            self.after(Tick::Mail, 0);
        }
        self.dirty |= topic::TOOLS;
    }
    fn mail_thread(&mut self, who: &str) {
        let (link, w) = (self.link.clone(), who.to_string());
        let host = mail::host(who);
        self.st.post.ask = Some(start(who.into(), host, std::sync::Arc::new(move |e| link.send(Msg::Mail(w.clone(), e)))));
        self.st.post.whose = who.into();
    }
    pub fn mail_ask(&mut self, c: Cmd) {
        if let Some(a) = &self.st.post.ask {
            self.st.post.busy = true;
            let _ = a.send(c);
        }
        self.dirty |= topic::TOOLS;
    }
    /// Every few minutes, and when somebody opens the panel.
    pub fn mail_look(&mut self) {
        if !self.st.post.whose.is_empty() && !self.st.post.joining {
            self.mail_ask(Cmd::Look);
            self.after(Tick::Mail, EVERY);
        }
    }
    pub fn mail_join(&mut self) {
        let who = self.st.draft(Field::Mail).trim().to_string();
        let key = self.st.draft(Field::MailKey).trim().to_string();
        if !mail::address(&who) || mail::closed(&who).is_some() || key.is_empty() || self.st.post.joining {
            return;
        }
        // Google and Apple show it in groups of four.
        let key = if mail::provider(&who).is_some() { key.split_whitespace().collect() } else { key };
        self.st.drafts.insert(Field::MailKey, TextBox::default());
        self.st.post = Post { joining: true, ..Default::default() };
        self.mail_thread(&who);
        self.mail_ask(Cmd::Join(key));
        self.dirty |= topic::EDIT;
    }
    pub fn mail_event(&mut self, who: String, e: Event) {
        // The answer of a mailbox that has been left since.
        if who != self.st.post.whose {
            return;
        }
        self.dirty |= topic::TOOLS;
        self.st.post.busy = false;
        if let Event::Text(uid, t) = &e {
            let t = if t.is_empty() { "Only pictures or attachments" } else { t };
            let st = &mut self.st;
            if st.post.texts.len() >= 40 {
                st.post.texts.clear();
            }
            st.post.texts.insert(*uid, t.into());
            for x in st.peek.iter_mut().chain(&mut st.glance).chain(&mut st.toast).chain(st.kept.as_mut().map(|k| &mut k.toast)).filter(|x| x.to == To::Mail(*uid)) {
                x.full = t.into();
            }
            self.dirty |= topic::VIEW;
        }
        match e {
            Event::Joined => {
                self.st.post.trouble = None;
                self.st.drafts.remove(&Field::Mail);
                self.set(move |c| c.tools.mail = who);
                self.st.post.joining = false;
                self.set_field(None);
                self.after(Tick::Mail, EVERY);
            }
            Event::Letters(l) => {
                self.st.post.letters = l;
                self.st.post.trouble = None;
                self.mail_known();
                self.glance_again();
                let new = self.st.post.fresh();
                self.mail_tell(&new);
            }
            Event::News => self.mail_look(),
            Event::Sent(uid, s) => {
                let (o, why) = match s {
                    Sent::Yes => (Outcome::Taken, String::new()),
                    Sent::No(why) => (Outcome::Refused, why),
                    Sent::Unknown => (Outcome::Unknown, String::new()),
                };
                self.answered(crate::reply::Whose::Letter(uid), o, why);
            }
            Event::Text(uid, t) => {
                if let Some(a) = self.st.answering.as_mut().filter(|a| !t.is_empty() && a.letter.as_ref().is_some_and(|l| l.uid == uid)) {
                    a.note.body = t.clone();
                    self.dirty |= topic::VIEW;
                }
                if let Some(o) = self.st.post.open.as_mut().filter(|o| o.0 == uid) {
                    o.1 = Some(t);
                }
            }
            Event::Trouble(t) => {
                if self.st.post.joining {
                    self.st.post = Post::default();
                }
                self.st.post.trouble = Some(t);
            }
        }
    }
    fn mail_tell(&mut self, new: &[Letter]) {
        let looking = self.panel() == Some(&What::Tool(Tool::Mail));
        let Some(l) = new.first().filter(|_| self.st.cfg.tools.mail_tell && !looking && !self.quiet()) else { return };
        let mut n = self.st.post.note(&self.st.cfg.tools.mail, l);
        if new.len() > 1 {
            (n.title, n.body) = (format!("{} new messages", new.len()), format!("The last one from {}", l.from));
        }
        crate::uia::announce(self, &format!("{} {}", n.title, n.body));
        self.tell(n, To::Mail(if new.len() == 1 { l.uid } else { 0 }));
    }
    pub fn mail_do(&mut self, d: Do) {
        match d {
            Do::MailJoin => self.mail_join(),
            Do::MailLook => self.mail_look(),
            Do::MailBack => self.st.post.open = None,
            Do::MailRead(uid) => {
                self.untell(|t| matches!(t.to, To::Mail(_)));
                if self.panel() != Some(&What::Tool(Tool::Mail)) {
                    self.open(What::Tool(Tool::Mail), None, None);
                }
                if self.st.post.letter(uid).is_some() {
                    self.st.post.open = Some((uid, None));
                    self.mail_ask(Cmd::Read(uid));
                    self.mail_seen(uid, true);
                }
            }
            Do::MailSeen(uid, seen) => {
                self.mail_seen(uid, seen);
                if !seen {
                    self.st.post.open = None;
                }
            }
            Do::MailLeave => {
                forget_password(&self.st.cfg.tools.mail);
                self.set(|c| c.tools.mail.clear());
            }
            _ => {}
        }
        self.dirty |= topic::TOOLS | topic::PILL;
    }
    pub fn mail_seen(&mut self, uid: u32, seen: bool) {
        if let Some(l) = self.st.post.letters.iter_mut().find(|l| l.uid == uid).filter(|l| l.seen != seen) {
            l.seen = seen;
            self.mail_ask(Cmd::Mark(uid, seen));
            self.st.post.busy = false;
        }
        self.mail_known();
    }
    /// A letter that has been read, here or elsewhere, does not stay in the pill.
    fn mail_known(&mut self) {
        let p = &self.st.post;
        let old = |t: &Toast| match t.to {
            To::Mail(0) => p.unread() == 0,
            To::Mail(uid) => p.letter(uid).is_none_or(|l| l.seen),
            _ => false,
        };
        if self.st.kept.as_ref().is_some_and(|k| old(&k.toast)) {
            self.st.kept = None;
            self.dirty |= topic::PILL;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_has_come_since_is_told() {
        let l = |uid, seen| Letter { uid, seen, ..Default::default() };
        let mut p = Post { letters: vec![l(9, false), l(8, true)], ..Default::default() };
        assert!(p.fresh().is_empty(), "what was there at the start is not news");
        p.letters = vec![l(12, true), l(11, false), l(9, false)];
        assert_eq!(p.fresh().iter().map(|l| l.uid).collect::<Vec<_>>(), [11]);
        // The newest was deleted: the rest is not new again.
        p.letters = vec![l(9, false)];
        assert!(p.fresh().is_empty());
        p.letters = vec![l(11, false), l(9, false)];
        assert!(p.fresh().is_empty());
    }
}
