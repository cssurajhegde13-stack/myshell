//! Since when things have been going on, so that the pill can show whatever came last.
use std::time::{Duration, Instant};

/// A song that follows another stops for a moment. That does not make the music news.
const PAUSE: Duration = Duration::from_secs(8);

#[derive(Clone, Debug)]
pub struct Since<K> {
    /// What, since when, and since when no longer.
    all: Vec<(K, Instant, Option<Instant>)>,
}
impl<K> Default for Since<K> {
    fn default() -> Self {
        Self { all: vec![] }
    }
}
impl<K: PartialEq> Since<K> {
    /// These are going on now, and nothing else.
    pub fn look(&mut self, on: impl IntoIterator<Item = K>, now: Instant) {
        let on: Vec<K> = on.into_iter().collect();
        self.all.retain_mut(|(k, _, gone)| {
            // Whatever has been away for longer begins anew.
            let short = gone.is_none_or(|t| now - t < PAUSE);
            *gone = if on.contains(k) { None } else { Some(gone.unwrap_or(now)) };
            short
        });
        for k in on {
            if !self.all.iter().any(|a| a.0 == k) {
                self.all.push((k, now, None));
            }
        }
    }
    /// Has it begun later than that?
    pub fn after(&self, k: &K, then: Instant) -> bool {
        self.all.iter().any(|a| a.0 == *k && a.1 > then)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_came_last() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let mut s = Since::default();
        s.look(["music"], at(0));
        // A message comes at 10, then a timer is started.
        assert!(!s.after(&"music", at(10)) && !s.after(&"timer", at(10)));
        s.look(["music", "timer"], at(20));
        assert!(!s.after(&"music", at(10)) && s.after(&"timer", at(10)));
        // It ends. The music has been there all along.
        s.look(["music"], at(30));
        assert!(!s.after(&"music", at(10)));
        // The next song.
        s.look([], at(40));
        s.look(["music"], at(42));
        assert!(!s.after(&"music", at(10)));
        // Stopped, and begun again much later.
        s.look([], at(50));
        s.look(["music"], at(100));
        assert!(s.after(&"music", at(10)) && !s.after(&"music", at(100)));
    }
}
