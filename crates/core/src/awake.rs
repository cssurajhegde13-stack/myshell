//! Keeping the computer from falling asleep, for a while or until told otherwise.
use serde::{Deserialize, Serialize};

/// Outlives a restart of the program, so it is written down as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Awake {
    /// For how long it was asked for; 0 is without an end.
    pub hours: i64,
    /// When it ends, in seconds since 1970; means nothing without an end.
    pub until: i64,
}

/// What can be chosen from.
pub const HOURS: [i64; 3] = [1, 4, 0];

impl Awake {
    pub fn new(hours: i64, now: i64) -> Self {
        let hours = hours.clamp(0, 24);
        Self { hours, until: if hours > 0 { now + hours * 3600 } else { 0 } }
    }
    pub fn over(&self, now: i64) -> bool {
        // A clock that was put back must not make an hour last for days.
        self.hours > 0 && !(now < self.until && self.until - now <= self.hours * 3600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_ends_when_it_should() {
        let a = Awake::new(1, 1000);
        assert!(!a.over(1000) && !a.over(4599) && a.over(4600) && a.over(999_999));
        assert!(a.over(-90_000));
        let on = Awake::new(0, 1000);
        assert!(!on.over(1000) && !on.over(i64::MAX) && !on.over(0));
        // What is not a sensible file says nothing.
        assert!(serde_json::from_str::<Awake>("{\"hours\":3}").unwrap().over(1000));
    }
}
