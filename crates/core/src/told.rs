//! What has been told already. Some programs take a notification away and bring the very same one a minute later,
//! perhaps with a new picture. By then its chat counts as read, so it would look like a new message.
use serde::{Deserialize, Serialize};

/// More than these are not remembered.
const MOST: usize = 300;

/// Only marks are kept, from which nobody can tell what was said.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Mark {
    /// The program and the chat.
    chat: u64,
    /// What the notification hands to its program when it is clicked.
    launch: u64,
    words: u64,
    id: u32,
    at: i64,
    /// When it was told for the first time.
    #[serde(default)]
    first: i64,
    /// The chat has a name, so what came before in it belongs to it.
    #[serde(default)]
    named: bool,
    /// The user has cleared it.
    #[serde(default)]
    done: bool,
}
/// What a notification is to somebody who has heard the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tale {
    New,
    /// Heard before, for the first time at this moment.
    Again(i64),
    /// Heard before, and the user is done with it.
    Done,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    marks: Vec<Mark>,
    /// Programs that say which message it is, not only which chat.
    exact: Vec<u64>,
}

impl Told {
    /// Has the program told exactly this before? `chat` is what it calls the chat, empty when it does not say.
    /// `unread` is how many messages it says are waiting there.
    #[allow(clippy::too_many_arguments)]
    pub fn again(&mut self, sender: &str, chat: &str, launch: &str, words: &str, unread: Option<u32>, id: u32, at: i64) -> Tale {
        let who = mark(&[sender]);
        let m = Mark { chat: mark(&[sender, chat]), launch: mark(&[launch]), words: mark(&[words, &unread.unwrap_or(0).to_string()]), id, at, first: at, named: !chat.is_empty(), done: false };
        if let Some(o) = self.marks.iter().find(|o| (o.id, o.at) == (id, at)) {
            return match o {
                o if o.done => Tale::Done,
                o if o.first != 0 && o.first != at => Tale::Again(o.first),
                _ => Tale::New,
            };
        }
        // In one chat, each message leads somewhere else: then the same place is the same message.
        if !chat.is_empty() && !self.exact.contains(&who) && self.marks.iter().any(|o| o.chat == m.chat && o.launch != m.launch) {
            self.exact.push(who);
        }
        // Otherwise somebody may just have said "ok" twice. With several waiting, one more would have changed their number.
        let exact = self.exact.contains(&who);
        let sure = !launch.is_empty() && (exact || unread.is_some_and(|n| n > 1));
        let old = self.marks.iter().filter(|o| sure && o.says(&m));
        let (first, done) = old.fold((None, false), |(f, d), o| (f.or(Some(if o.first == 0 { o.at } else { o.first })), d || o.done));
        // To keep a message from somebody is worse than to list it twice.
        let done = done && exact;
        // One that comes every few minutes must not push the others out. The one before it may still be listed.
        if let Some(last) = self.marks.iter().rposition(|o| sure && o.says(&m)) {
            let mut i = 0;
            self.marks.retain(|o| (i == last || !o.says(&m), i += 1).0);
        }
        self.marks.push(Mark { first: first.unwrap_or(at), done, ..m });
        let over = self.marks.len().saturating_sub(MOST);
        self.marks.drain(..over);
        match first {
            _ if done => Tale::Done,
            Some(f) => Tale::Again(f),
            None => Tale::New,
        }
    }
    /// The user has removed this notification, and with it what was said before in its chat.
    pub fn done(&mut self, id: u32) {
        let Some(m) = self.marks.iter().rev().find(|o| o.id == id).copied() else { return };
        for o in &mut self.marks {
            o.done |= o.says(&m) || m.named && o.chat == m.chat && o.at <= m.at;
        }
    }
    /// The user has cleared everything that came up to this moment.
    pub fn clear(&mut self, latest: i64) {
        self.marks.iter_mut().filter(|o| o.at <= latest).for_each(|o| o.done = true);
    }
}
impl Mark {
    fn says(&self, o: &Mark) -> bool {
        (self.chat, self.launch, self.words) == (o.chat, o.launch, o.words)
    }
}

/// The same in every version of the program, so that it can be kept.
fn mark(parts: &[&str]) -> u64 {
    let bytes = parts.iter().flat_map(|p| p.bytes().chain([0xff]));
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;
    impl Told {
        #[allow(clippy::too_many_arguments)]
        fn heard(&mut self, sender: &str, chat: &str, launch: &str, words: &str, unread: Option<u32>, id: u32, at: i64) -> bool {
            self.again(sender, chat, launch, words, unread, id, at) != Tale::New
        }
    }
    #[test]
    fn one_that_was_taken_away_and_comes_back_is_no_news() {
        let mut t = Told::default();
        assert!(!t.heard("wa", "family", "key=1", "Hello", Some(11), 5, 100));
        // Looking twice at the same one.
        assert!(!t.heard("wa", "family", "key=1", "Hello", Some(11), 5, 100));
        assert!(t.heard("wa", "family", "key=1", "Hello", Some(11), 6, 900));
        // Also after the program was started again.
        let mut t: Told = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert!(t.heard("wa", "family", "key=1", "Hello", Some(11), 7, 5000));
        assert!(!t.heard("wa", "family", "key=2", "Hello", Some(12), 8, 5100), "the same words, but one more is waiting");
        // Now it is known that this program names its messages, so it needs no number.
        assert!(!t.heard("wa", "olek", "key=3", "Hi", None, 9, 5200));
        assert!(t.heard("wa", "olek", "key=3", "Hi", None, 10, 5300));
        assert!(!t.heard("wa", "olek", "key=4", "Hi", None, 11, 5400));
    }
    #[test]
    fn what_was_cleared_stays_away_however_often_it_is_told() {
        let mut t = Told::default();
        // Two messages of one chat lead to different places: this program names each of them.
        t.again("wa", "other", "a", "Hi", None, 100, 1);
        t.again("wa", "other", "b", "Hi", None, 101, 2);
        let say = |t: &mut Told, key: &str, n: u32, id: u32| t.again("wa", "group", key, "Please answer", Some(n), id, id as i64 * 10);
        assert_eq!([say(&mut t, "1", 3, 1), say(&mut t, "1", 3, 2), say(&mut t, "1", 3, 2)], [Tale::New, Tale::Again(10), Tale::Again(10)]);
        t.clear(20);
        // Again and again, and looked at more than once.
        for id in [2, 3, 3, 4] {
            assert_eq!(say(&mut t, "1", 3, id), Tale::Done);
        }
        let mut t: Told = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(say(&mut t, "1", 3, 5), Tale::Done);
        // The next message is a new one, although it says the same.
        assert_eq!(say(&mut t, "2", 4, 6), Tale::New);
        assert_eq!(say(&mut t, "3", 5, 7), Tale::New);
        // Removing the last one removes what came before it in this chat, and nothing else.
        assert_eq!(t.again("wa", "olek", "9", "Hi", None, 8, 75), Tale::New);
        t.done(7);
        assert_eq!([say(&mut t, "2", 4, 9), say(&mut t, "3", 5, 10)], [Tale::Done; 2]);
        assert_eq!(t.again("wa", "olek", "9", "Hi", None, 11, 110), Tale::Again(75));
        t.done(999);
    }
    #[test]
    fn nothing_new_is_hidden_when_it_is_not_sure() {
        let mut t = Told::default();
        // One place for the whole chat and no number: somebody says "ok" twice.
        assert_eq!(t.again("x", "a", "a", "ok", None, 1, 1), Tale::New);
        t.clear(1);
        assert_eq!(t.again("x", "a", "a", "ok", None, 2, 2), Tale::New);
        // The program only counts. Three may be waiting once more, and the last one says the same.
        t.again("z", "a", "a", "ok", Some(3), 10, 10);
        t.clear(10);
        assert_eq!(t.again("z", "a", "a", "ok", Some(3), 11, 11), Tale::Again(10));
        // Without a name for the chat, only the one that was removed is done.
        t.again("y", "b", "8", "a", None, 20, 1);
        t.again("y", "b", "9", "b", None, 21, 2);
        t.again("y", "", "1", "a", Some(2), 3, 3);
        t.again("y", "", "2", "b", Some(2), 4, 4);
        t.done(4);
        assert_eq!(t.again("y", "", "1", "a", Some(2), 5, 5), Tale::Again(3));
        assert_eq!(t.again("y", "", "2", "b", Some(2), 6, 6), Tale::Done);
    }
    #[test]
    fn reads_what_older_versions_wrote() {
        let old = r#"{"marks":[{"chat":1,"launch":2,"words":3,"id":4,"at":5}],"exact":[]}"#;
        let t: Told = serde_json::from_str(old).unwrap();
        assert!(t.marks.len() == 1 && !t.marks[0].done);
    }
    #[test]
    fn who_only_names_the_chat_may_say_it_twice() {
        let mut t = Told::default();
        for (i, chat) in ["a", "b", "a", "a"].into_iter().enumerate() {
            assert!(!t.heard("x", chat, chat, "ok", None, i as u32, i as i64));
        }
        // Nothing to go by at all.
        assert!(!t.heard("y", "", "", "ok", None, 20, 20) && !t.heard("y", "", "", "ok", None, 21, 21));
        // Without a name for the chat, different places may be different chats.
        assert!(!t.heard("z", "", "1", "ok", None, 30, 30) && !t.heard("z", "", "2", "ok", None, 31, 31) && !t.heard("z", "", "2", "ok", None, 32, 32));
    }
    #[test]
    fn one_that_comes_all_day_does_not_make_us_forget_the_others() {
        let mut t = Told::default();
        t.again("wa", "olek", "a", "Hi", Some(2), 1, 1);
        t.again("wa", "olek", "b", "Hello", Some(3), 2, 2);
        for i in 10..1000 {
            let n = t.again("wa", "group", "c", "Please answer", Some(3), i, i as i64);
            assert_eq!(n, if i == 10 { Tale::New } else { Tale::Again(10) });
            // The one before it is still there for a moment.
            assert!(i == 10 || t.again("wa", "group", "c", "Please answer", Some(3), i - 1, i as i64 - 1) == if i == 11 { Tale::New } else { Tale::Again(10) });
        }
        assert_eq!((t.marks.len(), t.again("wa", "olek", "b", "Hello", Some(3), 1001, 1001)), (4, Tale::Again(2)));
    }
    #[test]
    fn does_not_grow_without_end() {
        let mut t = Told::default();
        let again = (0..1000).filter(|i| t.heard("x", "a", &i.to_string(), "ok", None, *i, *i as i64)).count();
        assert_eq!((again, t.marks.len(), t.exact.len()), (0, MOST, 1));
    }
}
