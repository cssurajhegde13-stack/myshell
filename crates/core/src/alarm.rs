//! Alarms at a time of the day, once or on some days of the week.
use crate::date::{minutes, Date};
use crate::quickadd;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alarm {
    /// Minutes after midnight.
    pub at: i64,
    pub title: String,
    /// Monday is the first bit. None of them: once.
    pub days: u8,
    pub on: bool,
    /// When it rings, for one that rings once.
    pub once: i64,
}

impl Alarm {
    /// When it rings next after `now`, in seconds of the clock on the wall.
    pub fn next(&self, now: i64) -> Option<i64> {
        if !self.on {
            return None;
        }
        if self.days == 0 {
            return (self.once > now).then_some(self.once);
        }
        let today = Date::of(now);
        (0..8).map(|n| today.add(n)).filter(|d| self.days >> d.weekday() & 1 == 1).map(|d| d.at(self.at)).find(|t| *t > now)
    }
    /// When it should have rung since `was`.
    pub fn due(&self, was: i64, now: i64) -> Option<i64> {
        self.next(was).filter(|t| *t <= now)
    }
    /// Switch it on or off; one that rings once is set for the next such time.
    pub fn switch(&mut self, on: bool, now: i64) {
        self.on = on;
        if on && self.days == 0 {
            let t = Date::of(now).at(self.at);
            self.once = if t > now { t } else { Date::of(now).add(1).at(self.at) };
        }
    }
    pub fn flip_day(&mut self, day: usize, now: i64) {
        self.days ^= 1 << day;
        self.switch(true, now);
    }
}

/// `7:30 wake up weekdays` → an alarm that is on.
pub fn parse(text: &str, now: i64) -> Option<Alarm> {
    const EVERY: [(&str, u8); 6] = [("every day", 0x7f), ("everyday", 0x7f), ("daily", 0x7f), ("on weekdays", 0x1f), ("weekdays", 0x1f), ("weekends", 0x60)];
    let mut text = format!(" {} ", text.trim());
    let mut days = 0;
    for (w, d) in EVERY {
        if let Some(i) = text.to_ascii_lowercase().find(&format!(" {w} ")) {
            text.replace_range(i..i + w.len() + 1, "");
            days = d;
        }
    }
    // It wants a title, and an alarm needs none.
    const MARK: &str = "\u{23f0}";
    let today = Date::of(now);
    let e = quickadd::parse(&format!("{} {MARK}", text.trim()), today, today)?;
    let mut a = Alarm { at: e.minutes?, title: e.title.replace(MARK, "").trim().into(), days, ..Default::default() };
    a.switch(true, now);
    if days == 0 && e.day > today {
        a.once = e.day.at(a.at);
    }
    Some(a)
}

/// The parts of the day between `from` and `to` that nothing fills, each at least `least` long.
pub fn free(busy: &[(i64, i64)], from: i64, to: i64, least: i64) -> Vec<(i64, i64)> {
    let mut busy: Vec<_> = busy.iter().copied().filter(|b| b.1 > from && b.0 < to).collect();
    busy.sort();
    let (mut at, mut out) = (from, vec![]);
    for (a, b) in busy.into_iter().chain([(to, to)]) {
        if a - at >= least {
            out.push((at, a));
        }
        at = at.max(b);
    }
    out
}

/// `9:00–10:30` of the wall clock.
pub fn hours(part: (i64, i64), h24: bool) -> String {
    let c = |t| crate::date::clock(minutes(t), h24);
    format!("{}–{}", c(part.0), c(part.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn once_and_on_some_days() {
        // A Tuesday.
        let day = Date::new(2026, 12, 29);
        let now = day.at(8 * 60);
        let a = parse("7:30 wake up", now).unwrap();
        assert_eq!((a.title.as_str(), a.at, a.once), ("wake up", 450, day.add(1).at(450)), "today it is too late");
        assert_eq!(a.due(day.add(1).at(449), day.add(1).at(450)), Some(day.add(1).at(450)));
        assert_eq!(a.due(day.add(1).at(450), day.add(1).at(451)), None, "only once");
        let a = parse("weekdays 6:15", now).unwrap();
        assert_eq!((a.title.as_str(), a.days), ("", 0x1f));
        let friday = day.add(3);
        assert_eq!(a.next(friday.at(400)), Some(friday.add(3).at(375)));
        assert_eq!(parse("wake up", now), None);
        let mut a = parse("9:00", now).unwrap();
        assert_eq!(a.once, day.at(540));
        a.on = false;
        assert_eq!(a.next(now), None);
        a.flip_day(1, now);
        assert_eq!((a.on, a.next(now)), (true, Some(day.at(540))));
    }
    #[test]
    fn time_that_is_left() {
        let busy = [(600, 660), (540, 610), (900, 960), (1000, 2000)];
        assert_eq!(free(&busy, 540, 1080, 30), [(660, 900), (960, 1000)]);
        assert_eq!(free(&[], 0, 10, 30), []);
        assert_eq!(hours((36000, 41400), true), "10:00–11:30");
    }
}
