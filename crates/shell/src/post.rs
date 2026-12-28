//! The user's mailbox: joining it, asking for new mail, reading.
//! The password goes from the field to the vault of Windows and is kept nowhere else.
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Tool;
use smooth_core::edit::TextBox;
use smooth_core::mail::{self, Letter, Trouble};
use smooth_platform::mail::{forget_password, start, Cmd, Event};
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
    fn mail_ask(&mut self, c: Cmd) {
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
                let new = self.st.post.fresh();
                self.mail_tell(&new);
            }
            Event::Text(uid, t) => {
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
        match new.len() {
            1 => self.say(&l.from, if l.subject.is_empty() { "No subject" } else { &l.subject }),
            n => self.say(&format!("{n} new messages"), &format!("The last one from {}", l.from)),
        }
        if let Some(t) = &mut self.st.toast {
            t.to = To::Mail(if new.len() == 1 { l.uid } else { 0 });
        }
    }
    pub fn mail_do(&mut self, d: Do) {
        match d {
            Do::MailJoin => self.mail_join(),
            Do::MailLook => self.mail_look(),
            Do::MailBack => self.st.post.open = None,
            Do::MailRead(uid) => {
                self.st.toast = None;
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
    fn mail_seen(&mut self, uid: u32, seen: bool) {
        if let Some(l) = self.st.post.letters.iter_mut().find(|l| l.uid == uid).filter(|l| l.seen != seen) {
            l.seen = seen;
            self.mail_ask(Cmd::Mark(uid, seen));
            self.st.post.busy = false;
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
