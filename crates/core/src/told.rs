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
    pub fn again(&mut self, sender: &str, chat: &str, launch: &str, words: &str, unread: Option<u32>, id: u32, at: i64) -> bool {
        let who = mark(&[sender]);
        let m = Mark { chat: mark(&[sender, chat]), launch: mark(&[launch]), words: mark(&[words, &unread.unwrap_or(0).to_string()]), id, at };
        if self.marks.iter().any(|o| (o.id, o.at) == (id, at)) {
            return false;
        }
        // In one chat, each message leads somewhere else: then the same place is the same message.
        if !chat.is_empty() && !self.exact.contains(&who) && self.marks.iter().any(|o| o.chat == m.chat && o.launch != m.launch) {
            self.exact.push(who);
        }
        let same = !launch.is_empty() && self.marks.iter().any(|o| (o.chat, o.launch, o.words) == (m.chat, m.launch, m.words));
        self.marks.push(m);
        let over = self.marks.len().saturating_sub(MOST);
        self.marks.drain(..over);
        // Otherwise somebody may just have said "ok" twice. With several waiting, one more would have changed their number.
        same && (self.exact.contains(&who) || unread.is_some_and(|n| n > 1))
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
    #[test]
    fn one_that_was_taken_away_and_comes_back_is_no_news() {
        let mut t = Told::default();
        assert!(!t.again("wa", "family", "key=1", "Hello", Some(11), 5, 100));
        // Looking twice at the same one.
        assert!(!t.again("wa", "family", "key=1", "Hello", Some(11), 5, 100));
        assert!(t.again("wa", "family", "key=1", "Hello", Some(11), 6, 900));
        // Also after the program was started again.
        let mut t: Told = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert!(t.again("wa", "family", "key=1", "Hello", Some(11), 7, 5000));
        assert!(!t.again("wa", "family", "key=2", "Hello", Some(12), 8, 5100), "the same words, but one more is waiting");
        // Now it is known that this program names its messages, so it needs no number.
        assert!(!t.again("wa", "olek", "key=3", "Hi", None, 9, 5200));
        assert!(t.again("wa", "olek", "key=3", "Hi", None, 10, 5300));
        assert!(!t.again("wa", "olek", "key=4", "Hi", None, 11, 5400));
    }
    #[test]
    fn who_only_names_the_chat_may_say_it_twice() {
        let mut t = Told::default();
        for (i, chat) in ["a", "b", "a", "a"].into_iter().enumerate() {
            assert!(!t.again("x", chat, chat, "ok", None, i as u32, i as i64));
        }
        // Nothing to go by at all.
        assert!(!t.again("y", "", "", "ok", None, 20, 20) && !t.again("y", "", "", "ok", None, 21, 21));
        // Without a name for the chat, different places may be different chats.
        assert!(!t.again("z", "", "1", "ok", None, 30, 30) && !t.again("z", "", "2", "ok", None, 31, 31) && !t.again("z", "", "2", "ok", None, 32, 32));
    }
    #[test]
    fn does_not_grow_without_end() {
        let mut t = Told::default();
        let again = (0..1000).filter(|i| t.again("x", "a", &i.to_string(), "ok", None, *i, *i as i64)).count();
        assert_eq!((again, t.marks.len(), t.exact.len()), (0, MOST, 1));
    }
}
