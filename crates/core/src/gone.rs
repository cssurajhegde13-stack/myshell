//! Notifications the user is done with. Windows does not always let go of them: it can give back an empty list right
//! after they were cleared, and all of them again as soon as the next one comes. So it is remembered when they came.
use serde::{Deserialize, Serialize};

/// More than these are not remembered one by one.
const MOST: usize = 200;

/// Moments are as Windows writes them down, whatever their unit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gone {
    /// Everything up to this moment was cleared.
    before: i64,
    /// And these were removed one by one: number and moment.
    single: Vec<(u32, i64)>,
}
impl Gone {
    /// The user cleared what was there. The latest of it came at this moment.
    pub fn clear(&mut self, latest: i64) {
        self.before = self.before.max(latest);
        self.single.retain(|s| s.1 > latest);
    }
    pub fn remove(&mut self, id: u32, at: i64) {
        if !self.has(id, at) {
            self.single.push((id, at));
            let over = self.single.len().saturating_sub(MOST);
            self.single.drain(..over);
        }
    }
    /// The moment up to which everything was cleared.
    pub fn before(&self) -> i64 {
        self.before
    }
    /// A chat may put its next message under the same number: that one is new.
    pub fn has(&self, id: u32, at: i64) -> bool {
        at <= self.before || self.single.iter().any(|s| s.0 == id && at <= s.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleared_ones_stay_away_when_the_next_one_comes() {
        let mut g = Gone::default();
        assert!(!g.has(1, 10));
        g.clear(12);
        // Windows lists nothing for a while, and then all of them again together with a new one.
        let shown: Vec<_> = [(1, 10), (2, 11), (3, 12), (4, 13)].into_iter().filter(|n| !g.has(n.0, n.1)).collect();
        assert_eq!(shown, [(4, 13)]);
        // Clearing when nothing is there changes nothing.
        g.clear(0);
        assert!(g.has(3, 12) && !g.has(4, 13));
    }
    #[test]
    fn a_removed_one_stays_away_but_not_the_next_message_of_its_chat() {
        let mut g = Gone::default();
        g.remove(7, 20);
        assert!(g.has(7, 20) && !g.has(8, 19));
        assert!(!g.has(7, 21), "the same number, but a new message");
        g.remove(7, 21);
        assert!(g.has(7, 21));
    }
    #[test]
    fn does_not_grow_without_end() {
        let mut g = Gone::default();
        (0..500).for_each(|i| g.remove(i, 100 + i as i64));
        assert_eq!(g.single.len(), MOST);
        g.clear(1000);
        assert!(g.single.is_empty() && g.has(3, 103));
    }
}
