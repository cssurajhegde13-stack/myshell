//! What was said in a chat since it was last read. Many programs keep one notification for each chat and
//! replace it with every message, so Windows only ever knows the latest one.
use std::time::{Duration, Instant};

/// More than these nobody reads in a notification.
const MOST: usize = 40;
/// The old notification may go a moment before the new one comes.
const GAP: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
struct Said {
    id: u32,
    at: i64,
    who: String,
    text: String,
}
struct Chat {
    key: String,
    last: Said,
    earlier: Vec<Said>,
    gone: Option<Instant>,
}
/// All chats that have something unread.
#[derive(Default)]
pub struct Chats(Vec<Chat>);

impl Chats {
    /// The notification of this chat as it is now. Gives back what was said before it, oldest first.
    /// `chat` when it can be answered: then every word counts. Others also replace theirs to say how far they are.
    pub fn look(&mut self, key: &str, id: u32, at: i64, who: &str, text: &str, chat: bool) -> Vec<String> {
        let now = Said { id, at, who: who.into(), text: text.into() };
        let i = self.0.iter().position(|c| c.key == key).unwrap_or_else(|| {
            self.0.push(Chat { key: key.into(), last: now.clone(), earlier: vec![], gone: None });
            self.0.len() - 1
        });
        let c = &mut self.0[i];
        c.gone = None;
        if (c.last.id, c.last.at) != (id, at) {
            let old = std::mem::replace(&mut c.last, now);
            // Told again, perhaps with a new picture: not said twice.
            let same = old.at == at && old.text == text || !chat && old.who == who && counts(&old.text, text);
            if !old.text.is_empty() && !same {
                c.earlier.push(old);
                let over = c.earlier.len().saturating_sub(MOST);
                c.earlier.drain(..over);
            }
        } else {
            c.last = now;
        }
        // In a group somebody else may have said it.
        c.earlier.iter().map(|s| if s.who == who { s.text.clone() } else { format!("{}: {}", s.who, s.text) }).collect()
    }
    /// After each look: chats without a notification have been read, unless a new one is just on its way.
    pub fn tidy(&mut self, there: &[&str], now: Instant) {
        self.0.retain_mut(|c| {
            if there.contains(&c.key.as_str()) {
                return true;
            }
            now.duration_since(*c.gone.get_or_insert(now)) < GAP
        });
    }
    /// The user is done with this notification, and with what came before it.
    pub fn done(&mut self, id: u32) {
        self.0.retain(|c| c.last.id != id);
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Is this the same but for its numbers, like 30 % and then 40 %?
fn counts(a: &str, b: &str) -> bool {
    let words = |s: &str| s.chars().filter(|c| !c.is_numeric() && !matches!(c, '.' | ',' | ':')).collect::<String>();
    words(a) == words(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn messages_that_were_replaced_are_still_there() {
        let mut c = Chats::default();
        assert!(c.look("a", 1, 10, "Olek", "Hi", true).is_empty());
        // Looking again is no new message.
        assert!(c.look("a", 1, 10, "Olek", "Hi", true).is_empty());
        assert_eq!(c.look("a", 2, 11, "Olek", "Are you there?", true), ["Hi"]);
        assert!(c.look("b", 3, 12, "Ada", "Other chat", true).is_empty());
        // The same words again are a message of their own, also if the number stays.
        assert_eq!(c.look("a", 2, 13, "Olek", "Are you there?", true), ["Hi", "Are you there?"]);
        // Someone else in the group.
        assert_eq!(c.look("a", 4, 14, "Zoe", "No", true), ["Olek: Hi", "Olek: Are you there?", "Olek: Are you there?"]);
    }
    #[test]
    fn what_was_read_is_forgotten() {
        let (mut c, now) = (Chats::default(), Instant::now());
        c.look("a", 1, 10, "Olek", "Hi", true);
        // Gone for a moment, because the next one replaces it.
        c.tidy(&[], now);
        c.tidy(&[], now + Duration::from_secs(2));
        assert_eq!(c.look("a", 2, 11, "Olek", "There", true), ["Hi"]);
        c.tidy(&["a"], now + Duration::from_secs(20));
        c.tidy(&[], now + Duration::from_secs(21));
        c.tidy(&[], now + Duration::from_secs(27));
        assert!(c.look("a", 3, 12, "Olek", "New", true).is_empty());
        c.look("a", 4, 13, "Olek", "Newer", true);
        c.done(4);
        assert!(c.look("a", 5, 14, "Olek", "Newest", true).is_empty());
    }
    #[test]
    fn progress_is_not_a_message() {
        let mut c = Chats::default();
        c.look("d", 1, 10, "Download", "30 % of 1.5 GB", false);
        assert!(c.look("d", 1, 11, "Download", "40 % of 1.5 GB", false).is_empty());
        assert_eq!(c.look("d", 1, 12, "Download", "Finished", false), ["40 % of 1.5 GB"]);
        // Somebody who writes numbers means them.
        c.look("a", 2, 10, "Olek", "At 5", true);
        assert_eq!(c.look("a", 3, 11, "Olek", "At 6", true), ["At 5"]);
    }
    #[test]
    fn does_not_grow_without_end() {
        let mut c = Chats::default();
        let n = (0..200).map(|i| c.look("a", i, i as i64, "O", &i.to_string(), true)).last().unwrap();
        assert_eq!((n.len(), n.last().unwrap().as_str()), (MOST, "198"));
    }
}
