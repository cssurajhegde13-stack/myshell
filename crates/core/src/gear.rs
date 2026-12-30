//! What Windows says about Bluetooth and other devices. One with a bad connection comes and goes all the time, and each
//! time there is another notification. Of each device only the newest is listed, and it is told once.
use std::collections::{HashMap, HashSet};

/// A device that was quiet for so many seconds is told about again.
const QUIET: i64 = 10 * 60;
/// Offers to connect something nearby. They come back for as long as it is near.
const OFFER: &str = "Windows.SystemToast.BthQuickPair";
const SENDERS: [&str; 4] = [OFFER, "Windows.SystemToast.Bthprops", "Windows.SystemToast.Devices", "Windows.SystemToast.DevicesFlow"];

pub fn about(sender: &str) -> bool {
    SENDERS.contains(&sender)
}

pub struct Notice<'a> {
    pub id: u32,
    pub sender: &'a str,
    pub words: &'a str,
    /// Only Windows can deal with it.
    pub asks: bool,
    /// Seconds.
    pub at: i64,
}

/// What to do with the notices of one look.
#[derive(Debug, Default, PartialEq)]
pub struct Fold {
    /// Not listed, as there is a newer one about the same device: the older ones of each that is.
    pub under: HashMap<u32, Vec<u32>>,
    /// Not told.
    pub quiet: HashSet<u32>,
}

#[derive(Debug, Default)]
pub struct Gear {
    /// What was told about which device, and when.
    heard: HashMap<String, i64>,
    /// Which notices that was, with the answer.
    seen: HashMap<(u32, i64), bool>,
}
impl Gear {
    /// `names` are those of the devices that are paired.
    pub fn look(&mut self, all: &[Notice], names: &[String]) -> Fold {
        let mut mine: Vec<(&Notice, String)> = all.iter().filter_map(|n| Some((n, key(n, names)?))).collect();
        mine.sort_by_key(|(n, _)| (n.at, n.id));
        self.seen.retain(|k, _| mine.iter().any(|(n, _)| (n.id, n.at) == *k));
        let mut out = Fold::default();
        let mut newest: HashMap<&str, u32> = HashMap::new();
        for (n, k) in &mine {
            let heard = &mut self.heard;
            let quiet = *self.seen.entry((n.id, n.at)).or_insert_with(|| heard.insert(k.clone(), n.at).is_some_and(|t| n.at - t < QUIET));
            if quiet {
                out.quiet.insert(n.id);
            }
            let mut below = vec![];
            if let Some(old) = newest.insert(k, n.id) {
                below = out.under.remove(&old).unwrap_or_default();
                below.push(old);
            }
            if !below.is_empty() {
                out.under.insert(n.id, below);
            }
        }
        out
    }
}

/// The device it is about, or its words when it names none that is known.
fn key(n: &Notice, names: &[String]) -> Option<String> {
    // A question is never kept from anybody, or nothing new could be paired.
    if !about(n.sender) || n.asks && n.sender != OFFER {
        return None;
    }
    let words = n.words.to_lowercase();
    let named = names.iter().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty() && words.contains(s.as_str())).max_by_key(String::len);
    Some(named.unwrap_or(words))
}

#[cfg(test)]
mod tests {
    use super::*;
    const DEVICES: &str = "Windows.SystemToast.Devices";
    const PAIR: &str = "Windows.SystemToast.Bthprops";
    fn n(id: u32, sender: &'static str, words: &'static str, at: i64) -> Notice<'static> {
        Notice { id, sender, words, asks: false, at }
    }
    fn names() -> Vec<String> {
        ["Buds", "Buds Pro", " "].map(String::from).to_vec()
    }
    fn sorted(f: &Fold) -> Vec<u32> {
        let mut v: Vec<u32> = f.quiet.iter().copied().collect();
        v.sort();
        v
    }
    #[test]
    fn a_device_that_comes_and_goes_is_told_once() {
        let mut g = Gear::default();
        let mut all = vec![n(1, DEVICES, "Buds\nConnected", 0)];
        assert_eq!(g.look(&all, &names()), Fold::default());
        all.push(n(2, PAIR, "Disconnected\nBUDS", 60));
        all.push(n(3, DEVICES, "Buds\nConnected", 90));
        for _ in 0..2 {
            let f = g.look(&all, &names());
            assert_eq!((sorted(&f), f.under.len(), &f.under[&3]), (vec![2, 3], 1, &vec![1, 2]), "the same answer at every look");
        }
        // Gone from the list, but still remembered.
        assert_eq!(sorted(&g.look(&[n(4, DEVICES, "Buds\nConnected", 600)], &names())), [4]);
        assert!(sorted(&g.look(&[n(5, DEVICES, "Buds\nConnected", 600 + QUIET)], &names())).is_empty(), "after a while it is news again");
    }
    #[test]
    fn two_devices_are_two() {
        let all = [n(1, DEVICES, "Connected\nBuds", 0), n(2, DEVICES, "Connected\nBuds Pro", 1), n(3, DEVICES, "Connected\nMouse", 2), n(4, DEVICES, "Connected\nKeyboard", 3)];
        assert_eq!(Gear::default().look(&all, &names()), Fold::default());
    }
    #[test]
    fn an_offer_is_made_once_and_a_question_always_asked() {
        let ask = |id, sender, at| Notice { asks: true, ..n(id, sender, "Add a device\nMouse", at) };
        assert_eq!(sorted(&Gear::default().look(&[ask(1, OFFER, 0), ask(2, OFFER, 30)], &[])), [2]);
        assert_eq!(Gear::default().look(&[ask(1, PAIR, 0), ask(2, PAIR, 30)], &[]), Fold::default());
    }
    #[test]
    fn nothing_else_is_touched() {
        assert_eq!(Gear::default().look(&[n(1, "chat", "Buds\nHi", 0), n(2, "chat", "Buds\nHi", 1)], &names()), Fold::default());
    }
}
