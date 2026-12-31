//! The bubble Windows shows when the volume changes. Keys never get as far as Windows, but a gesture on the touchpad
//! or a button on a headset does, and then both the bubble and the pill would have something to say.
use std::time::{Duration, Instant};

/// Windows uses the same window for the volume, the brightness and more. It is about whatever changed at the same time.
const TOGETHER: Duration = Duration::from_millis(400);
/// A gesture goes on for a while, and at its end, all the way up or down, nothing changes any more.
const GOES_ON: Duration = Duration::from_millis(1500);

/// Which of the two comes first is up to chance, so both are remembered.
#[derive(Debug, Default)]
pub struct Bubble {
    change: Option<Instant>,
    window: Option<Instant>,
    /// When the pill last took over.
    taken: Option<Instant>,
}
impl Bubble {
    /// What it is about has changed: the volume, or the brightness. `true` when the pill should say so, and not Windows.
    pub fn changed(&mut self, now: Instant) -> bool {
        self.change = Some(now);
        self.take(now)
    }
    /// Windows has shown its window. `true` when that is about the same thing.
    pub fn window(&mut self, now: Instant) -> bool {
        self.window = Some(now);
        self.take(now)
    }
    /// It is on the screen while what it is about changes. Windows shows it once and leaves it there for as long as the
    /// key is pressed again and again, so it may have come long before: at a hundred per cent, for example, where the key
    /// for more has nothing left to change.
    pub fn still_there(&mut self, now: Instant) {
        (self.window, self.taken) = (Some(now), Some(now));
    }
    fn take(&mut self, now: Instant) -> bool {
        let within = |t: Option<Instant>, d| t.is_some_and(|t| now.saturating_duration_since(t) <= d);
        let ours = within(self.change, TOGETHER) && within(self.window, TOGETHER) || within(self.taken, GOES_ON);
        if ours {
            self.taken = Some(now);
        }
        ours
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn whichever_comes_first() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.changed(t) && b.window(at(t, 40)));
        let mut b = Bubble::default();
        assert!(!b.window(t) && b.changed(at(t, 40)));
    }
    /// A program that sets the volume by itself has no bubble, and the brightness has no volume.
    #[test]
    fn one_without_the_other() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.changed(t) && !b.changed(at(t, 100)));
        assert!(!b.window(at(t, 2000)) && !b.window(at(t, 2100)));
    }
    /// Brighter at a hundred per cent, and then darker.
    #[test]
    fn it_came_when_there_was_nothing_to_change() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.window(t));
        assert!(!b.changed(at(t, 1500)), "too long ago to be sure");
        b.still_there(at(t, 1500));
        // From now on it is ours, whichever comes first.
        assert!(b.window(at(t, 1700)) && b.changed(at(t, 1720)));
    }
    #[test]
    fn a_gesture_that_goes_on() {
        let t = Instant::now();
        let mut b = Bubble::default();
        b.window(t);
        // Windows shows its window once, and the volume changes many times.
        assert!((0..20).all(|i| b.changed(at(t, 20 + i * 300))));
        // As loud as it gets: only the window comes back.
        assert!(b.window(at(t, 6500)));
        assert!(!b.window(at(t, 8500)), "that is something else");
    }
}
