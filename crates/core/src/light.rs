//! How bright the screen is, and when that is worth telling. Windows reports every change, whoever made it.
use std::time::{Duration, Instant};

/// What we asked for ourselves is reported back a moment later.
const ECHO: Duration = Duration::from_millis(700);
/// A screen that wakes up gets back to what it was, a little after Windows says so.
const WAKES: Duration = Duration::from_millis(1500);

#[derive(Debug, Default)]
pub struct Light {
    level: Option<f32>,
    own: Option<Instant>,
    dim: bool,
    woke: Option<Instant>,
}
impl Light {
    /// 0–1, once it is known.
    pub fn level(&self) -> Option<f32> {
        self.level
    }
    /// It is this bright now. `true` when somebody has turned it, with a key for example.
    pub fn is(&mut self, level: f32, now: Instant) -> bool {
        let before = self.level.replace(level);
        let lately = |t: Option<Instant>, d| t.is_some_and(|t| now.saturating_duration_since(t) < d);
        // The first report only says how things are.
        before.is_some_and(|b| (b - level).abs() > 0.001) && !self.dim && !lately(self.woke, WAKES) && !lately(self.own, ECHO)
    }
    /// We have set it ourselves.
    pub fn set(&mut self, level: f32, now: Instant) {
        (self.level, self.own) = (Some(level), Some(now));
    }
    /// Windows makes the screen darker before it turns it off, or has stopped doing so.
    pub fn dims(&mut self, on: bool, now: Instant) {
        if std::mem::replace(&mut self.dim, on) && !on {
            self.woke = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_key_is_told() {
        let (t, mut l) = (Instant::now(), Light::default());
        assert!(!l.is(1.0, t), "how it was when we started");
        assert!(l.is(0.9, at(t, 10)) && l.is(0.8, at(t, 50)));
        assert!(!l.is(0.8, at(t, 90)), "the same again");
        assert_eq!(l.level(), Some(0.8));
    }
    #[test]
    fn our_own_slider_is_not() {
        let (t, mut l) = (Instant::now(), Light::default());
        l.is(1.0, t);
        l.set(0.5, at(t, 100));
        assert!(!l.is(0.52, at(t, 130)), "an earlier step that is reported late");
        assert!(l.is(0.6, at(t, 2000)));
    }
    #[test]
    fn nor_is_a_screen_that_falls_asleep() {
        let (t, mut l) = (Instant::now(), Light::default());
        l.is(0.8, t);
        l.dims(true, at(t, 10));
        assert!(!l.is(0.3, at(t, 20)));
        l.dims(false, at(t, 9000));
        assert!(!l.is(0.8, at(t, 9100)));
        assert!(l.is(0.7, at(t, 12000)));
        // Windows says "on" at the start too, and nothing woke up.
        let mut l = Light::default();
        l.dims(false, t);
        l.is(1.0, t);
        assert!(l.is(0.9, at(t, 30)));
    }
}
