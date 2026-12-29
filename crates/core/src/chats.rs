//! What was said in a chat since it was last read. Many programs keep one notification for each chat and
//! replace it with every message, so Windows only ever knows the latest one.
use std::collections::HashSet;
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
    /// How many are unread, when the program says so.
    unread: Option<u32>,
}
struct Chat {
    key: String,
    last: Said,
    earlier: Vec<Said>,
    gone: Option<Instant>,
}
/// All chats that have something unread.
#[derive(Default)]
pub struct Chats {
    all: Vec<Chat>,
    /// Programs that say how many are unread. They leave it out when it is only one.
    counting: HashSet<String>,
}
/// What a notification means for its chat.
#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    /// What was said before it, oldest first.
    pub earlier: Vec<String>,
    /// It is only told again and nothing new.
    pub again: bool,
}

impl Chats {
    /// The notification of this chat as it is now. The key begins with who sent it, up to the first space.
    /// `chat` when it can be answered: then every word counts. Others also replace theirs to say how far they are.
    pub fn look(&mut self, key: &str, id: u32, at: i64, who: &str, text: &str, chat: bool) -> Heard {
        let (text, unread) = if chat { count(text) } else { (text, None) };
        let now = Said { id, at, who: who.into(), text: text.into(), unread };
        let sender = key.split(' ').next().unwrap_or_default();
        if unread.is_some() && !self.counting.contains(sender) {
            self.counting.insert(sender.into());
        }
        // The same words are a message of their own, unless the program counts and the number has not grown.
        let counting = chat && self.counting.contains(sender);
        let told = |s: &Said| counting && s.who == who && s.text == text && unread.unwrap_or(1) <= s.unread.unwrap_or(1);
        let mut again = false;
        let i = self.all.iter().position(|c| c.key == key).unwrap_or_else(|| {
            self.all.push(Chat { key: key.into(), last: now.clone(), earlier: vec![], gone: None });
            self.all.len() - 1
        });
        let c = &mut self.all[i];
        c.gone = None;
        if (c.last.id, c.last.at) != (id, at) {
            let old = std::mem::replace(&mut c.last, now);
            // Told again, perhaps with a new picture: not said twice.
            again = told(&old) || c.earlier.iter().any(told);
            let same = told(&old) || old.at == at && old.text == text || !chat && old.who == who && counts(&old.text, text);
            // One that was taken back brings the one before it to the front.
            c.earlier.retain(|s| !told(s));
            if !old.text.is_empty() && !same {
                c.earlier.push(old);
                let over = c.earlier.len().saturating_sub(MOST);
                c.earlier.drain(..over);
            }
        } else {
            c.last = now;
        }
        // In a group somebody else may have said it.
        let earlier = c.earlier.iter().map(|s| if s.who == who { s.text.clone() } else { format!("{}: {}", s.who, s.text) }).collect();
        Heard { earlier, again }
    }
    /// After each look: chats without a notification have been read, unless a new one is just on its way.
    pub fn tidy(&mut self, there: &[&str], now: Instant) {
        self.all.retain_mut(|c| {
            if there.contains(&c.key.as_str()) {
                return true;
            }
            now.duration_since(*c.gone.get_or_insert(now)) < GAP
        });
    }
    /// The user is done with this notification, and with what came before it.
    pub fn done(&mut self, id: u32) {
        self.all.retain(|c| c.last.id != id);
    }
    pub fn clear(&mut self) {
        self.all.clear();
    }
}

/// Some programs add a line like "📧 10 unread messages". The words without it, and the number.
pub fn count(text: &str) -> (&str, Option<u32>) {
    let Some((words, last)) = text.trim_end().rsplit_once('\n') else { return (text, None) };
    let rest = last.trim_start_matches(|c: char| !c.is_alphanumeric());
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    // In other languages only the envelope tells.
    let letter = last.trim_start().starts_with(['✉', '📧', '📨', '📩', '📬', '📪', '📫', '📭', '💌']);
    let short = rest.split_whitespace().count() <= 5;
    match rest[..digits].parse() {
        Ok(n) if short && (letter || rest[digits..].trim_start().to_lowercase().starts_with("unread message")) => (words.trim_end(), Some(n)),
        _ => (text, None),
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
        assert!(c.look("a", 1, 10, "Olek", "Hi", true).earlier.is_empty());
        // Looking again is no new message.
        assert!(c.look("a", 1, 10, "Olek", "Hi", true).earlier.is_empty());
        assert_eq!(c.look("a", 2, 11, "Olek", "Are you there?", true).earlier, ["Hi"]);
        assert!(c.look("b", 3, 12, "Ada", "Other chat", true).earlier.is_empty());
        // The same words again are a message of their own, also if the number stays.
        assert_eq!(c.look("a", 2, 13, "Olek", "Are you there?", true).earlier, ["Hi", "Are you there?"]);
        // Someone else in the group.
        assert_eq!(c.look("a", 4, 14, "Zoe", "No", true).earlier, ["Olek: Hi", "Olek: Are you there?", "Olek: Are you there?"]);
    }
    #[test]
    fn what_was_read_is_forgotten() {
        let (mut c, now) = (Chats::default(), Instant::now());
        c.look("a", 1, 10, "Olek", "Hi", true);
        // Gone for a moment, because the next one replaces it.
        c.tidy(&[], now);
        c.tidy(&[], now + Duration::from_secs(2));
        assert_eq!(c.look("a", 2, 11, "Olek", "There", true).earlier, ["Hi"]);
        c.tidy(&["a"], now + Duration::from_secs(20));
        c.tidy(&[], now + Duration::from_secs(21));
        c.tidy(&[], now + Duration::from_secs(27));
        assert!(c.look("a", 3, 12, "Olek", "New", true).earlier.is_empty());
        c.look("a", 4, 13, "Olek", "Newer", true);
        c.done(4);
        assert!(c.look("a", 5, 14, "Olek", "Newest", true).earlier.is_empty());
    }
    #[test]
    fn progress_is_not_a_message() {
        let mut c = Chats::default();
        c.look("d", 1, 10, "Download", "30 % of 1.5 GB", false);
        assert!(c.look("d", 1, 11, "Download", "40 % of 1.5 GB", false).earlier.is_empty());
        assert_eq!(c.look("d", 1, 12, "Download", "Finished", false).earlier, ["40 % of 1.5 GB"]);
        // Somebody who writes numbers means them.
        c.look("a", 2, 10, "Olek", "At 5", true);
        assert_eq!(c.look("a", 3, 11, "Olek", "At 6", true).earlier, ["At 5"]);
    }
    #[test]
    fn the_same_message_told_again_is_not_said_twice() {
        let mut c = Chats::default();
        let ten = "Ada : Hello\n📧 10 unread messages";
        assert_eq!(c.look("w a", 1, 10, "Family", ten, true), Heard::default());
        for i in 2..12 {
            // Looking twice at the same one says it only once.
            assert_eq!(c.look("w a", i, 10 + i as i64, "Family", ten, true), Heard { earlier: vec![], again: true });
            assert!(!c.look("w a", i, 10 + i as i64, "Family", ten, true).again);
        }
        // One more is unread, so these words were really said again.
        assert_eq!(c.look("w a", 20, 30, "Family", "Ada : Hello\n📧 11 unread messages", true), Heard { earlier: vec!["Ada : Hello".into()], again: false });
        assert_eq!(c.look("w a", 21, 31, "Family", "Ada : Bye\n📧 12 unread messages", true).earlier.len(), 2);
        // The last one is taken back.
        let back = c.look("w a", 22, 32, "Family", "Ada : Hello\n📧 11 unread messages", true);
        assert!(back.again && back.earlier == ["Ada : Hello", "Ada : Bye"], "{back:?}");
        // A program that counts leaves the number out when there is only one.
        c.look("w b", 30, 40, "Olek", "Hi", true);
        assert!(c.look("w b", 31, 41, "Olek", "Hi", true).again);
        assert_eq!(c.look("w b", 32, 42, "Olek", "Hi\n📧 2 unread messages", true), Heard { earlier: vec!["Hi".into()], again: false });
    }
    #[test]
    fn finds_how_many_are_unread() {
        assert_eq!(count("Ada : Hello\n📧 10 unread messages"), ("Ada : Hello", Some(10)));
        assert_eq!(count("Hello\n✉️ 3 ungelesene Nachrichten"), ("Hello", Some(3)));
        assert_eq!(count("a\nb\n2 unread messages"), ("a\nb", Some(2)));
        for t in ["Hello", "", "10 unread messages", "Meet me\n10 minutes", "Look\n📷 10 photos", "I have\n10 things that are unread messages for me"] {
            assert_eq!(count(t), (t, None));
        }
    }
    #[test]
    fn does_not_grow_without_end() {
        let mut c = Chats::default();
        let n = (0..200).map(|i| c.look("a", i, i as i64, "O", &i.to_string(), true).earlier).last().unwrap();
        assert_eq!((n.len(), n.last().unwrap().as_str()), (MOST, "198"));
    }
}
