//! Things the user keeps: to-dos, own events, screen time. Plain JSON files, written atomically.
use crate::date::Date;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// The text of a file, or `None` if there is no such file. What the program cannot read it would
/// replace with the next save, so a file that is busy is tried again, and one that is not proper
/// text is copied to `.bad` first.
pub fn read(path: &Path) -> Option<String> {
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => {
                if let Some(b) = b.strip_prefix(&[0xff, 0xfe]) {
                    // What Notepad calls Unicode.
                    return Some(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()));
                }
                let b = b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&b);
                if std::str::from_utf8(b).is_err() {
                    let _ = std::fs::copy(path, path.with_extension("bad"));
                }
                return Some(String::from_utf8_lossy(b).into_owned());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    let _ = std::fs::rename(path, path.with_extension("bad"));
    None
}

/// Reads a file, or gives the default. A file that makes no sense is kept as `.bad`.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Some(text) = read(path) else { return T::default() };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    write_atomic(path, serde_json::to_string_pretty(value)?.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    // Or a power cut could leave the new name with nothing behind it.
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// A timer that outlives a restart of the program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTimer {
    pub total: i64,
    /// Milliseconds that were left when it was written down.
    pub left: i64,
    /// That moment, in seconds since 1970.
    pub at: i64,
    pub paused: bool,
    pub focus: bool,
}
impl KeptTimer {
    /// Milliseconds left now, if it still runs.
    pub fn now(&self, utc: i64) -> Option<i64> {
        let gone = if self.paused { 0 } else { (utc - self.at).max(0) * 1000 };
        Some(self.left - gone).filter(|l| self.total > 0 && *l > 0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    pub day: Date,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnEvent {
    pub title: String,
    /// For one that comes again, the first time.
    pub start: i64,
    #[serde(default, skip_serializing_if = "Every::is_once")]
    pub every: Every,
    /// What it costs, for a bill: the sign of the money and how much.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<(String, f64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Every {
    #[default]
    Once,
    Day,
    Week,
    Month,
    Year,
}
impl Every {
    fn is_once(&self) -> bool {
        *self == Every::Once
    }
}

impl OwnEvent {
    pub fn new(title: &str, start: i64) -> Self {
        Self { title: title.into(), start, every: Every::Once, cost: None }
    }
    /// When it is on that day. The 31st is the last day of a shorter month.
    pub fn on(&self, day: Date) -> Option<i64> {
        let first = Date::of(self.start);
        if day < first {
            return None;
        }
        let same_day = day.d == first.d.min(day.month_len());
        let yes = match self.every {
            Every::Once => day == first,
            Every::Day => true,
            Every::Week => (day.days() - first.days()) % 7 == 0,
            Every::Month => same_day,
            Every::Year => same_day && day.m == first.m,
        };
        yes.then(|| day.at(crate::date::minutes(self.start)))
    }
    /// The first time after `was` and not after `now`. What has no time of its own counts from nine in the morning.
    pub fn due(&self, was: i64, now: i64) -> Option<i64> {
        let at = |d: Date| self.on(d).map(|t| if crate::date::minutes(t) == 0 { d.at(9 * 60) } else { t });
        let (mut d, last) = (Date::of(was), Date::of(now));
        while d <= last {
            if let Some(t) = at(d).filter(|t| *t > was && *t <= now) {
                return Some(t);
            }
            d = d.add(1);
        }
        None
    }
}
/// `Netflix ₹499 every month` → without the words, what they mean.
pub fn bill(text: &str) -> (String, Every, Option<(String, f64)>) {
    const AGAIN: [(&str, Every); 11] = [
        ("every day", Every::Day),
        ("daily", Every::Day),
        ("every week", Every::Week),
        ("weekly", Every::Week),
        ("every month", Every::Month),
        ("monthly", Every::Month),
        ("a month", Every::Month),
        ("every year", Every::Year),
        ("yearly", Every::Year),
        ("annually", Every::Year),
        ("a year", Every::Year),
    ];
    let mut text = format!(" {} ", text.split_whitespace().collect::<Vec<_>>().join(" "));
    let mut every = Every::Once;
    for (w, e) in AGAIN {
        if let Some(i) = text.to_ascii_lowercase().find(&format!(" {w} ")).filter(|_| every == Every::Once) {
            text.replace_range(i..i + w.len() + 1, "");
            every = e;
        }
    }
    const SIGNS: [&str; 10] = ["₹", "$", "€", "£", "¥", "rs.", "rs", "inr", "usd", "eur"];
    let sign = |s: &str| match s {
        "rs." | "rs" | "inr" => "₹".to_string(),
        "usd" => "$".into(),
        "eur" => "€".into(),
        s => s.to_string(),
    };
    let number = |s: &str| s.replace(',', "").parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0 && s.starts_with(|c: char| c.is_ascii_digit()));
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut cost = None;
    let mut gone = 0..0;
    for (i, w) in words.iter().enumerate() {
        let low = w.to_lowercase();
        for s in SIGNS {
            let next = words.get(i + 1).filter(|_| low == s).and_then(|n| number(n)).map(|v| (v, 2));
            let glued = low.strip_prefix(s).or_else(|| low.strip_suffix(s)).and_then(number).map(|v| (v, 1));
            if let Some((v, n)) = next.or(glued).filter(|_| cost.is_none()) {
                cost = Some((sign(s), v));
                gone = i..i + n;
            }
        }
    }
    let rest: Vec<&str> = words.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|x| *x.1).collect();
    (rest.join(" "), every, cost)
}
/// `₹1,499.50`
pub fn money(sign: &str, v: f64) -> String {
    let cents = (v * 100.0).round() as i64;
    let whole = (cents / 100).to_string();
    let mut s = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            s.push(',');
        }
        s.push(c);
    }
    if cents % 100 != 0 {
        s += &format!(".{:02}", cents % 100);
    }
    format!("{sign}{s}")
}
/// What the bills of a month come to, for each kind of money.
pub fn month_cost(all: &[OwnEvent], month: Date) -> Vec<(String, f64)> {
    let mut sum: BTreeMap<String, f64> = BTreeMap::new();
    for e in all {
        let Some((s, v)) = &e.cost else { continue };
        let n = (1..=month.month_len()).filter(|d| e.on(Date::new(month.y, month.m, *d)).is_some()).count();
        if n > 0 {
            *sum.entry(s.clone()).or_default() += v * n as f64;
        }
    }
    sum.into_iter().collect()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScreenTime {
    /// Day → app → seconds.
    pub days: BTreeMap<String, BTreeMap<String, i64>>,
}

impl ScreenTime {
    pub fn add(&mut self, day: Date, app: &str, secs: i64) {
        *self.days.entry(day.key()).or_default().entry(app.to_string()).or_default() += secs;
        let oldest = day.add(-60).key();
        self.days.retain(|k, _| *k >= oldest);
    }
    pub fn total(&self, day: Date) -> i64 {
        self.days.get(&day.key()).map_or(0, |d| d.values().sum())
    }
    pub fn top(&self, day: Date, n: usize) -> Vec<(String, i64)> {
        let mut v: Vec<_> = self.days.get(&day.key()).into_iter().flatten().map(|(a, s)| (a.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

/// Smooth is removed and the settings stay: what nobody would miss goes, copies of what is elsewhere and notes of the program to itself.
pub fn forget(dir: &Path) {
    for f in ["claude.json", "crash.txt", "update.json", "timer.json", "session.json"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let _ = std::fs::remove_dir_all(dir.join("calendars"));
    // Only goes if nothing is left in it.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bills_come_again() {
        let (t, e, c) = bill("Netflix ₹1,499.50 every month 31 Jan");
        assert_eq!((t.as_str(), e, c), ("Netflix 31 Jan", Every::Month, Some(("₹".into(), 1499.5))));
        assert_eq!(bill("rent Rs 12000 monthly").2, Some(("₹".into(), 12000.0)));
        assert_eq!(bill("lunch 13:00"), ("lunch 13:00".into(), Every::Once, None));
        assert_eq!(bill("Dollars and rs").2, None);
        let first = Date::new(2026, 1, 31);
        let b = OwnEvent { every: Every::Month, cost: Some(("₹".into(), 1499.5)), ..OwnEvent::new("Netflix", first.at(0)) };
        assert!(b.on(Date::new(2026, 2, 28)).is_some() && b.on(Date::new(2026, 3, 28)).is_none() && b.on(Date::new(2025, 12, 31)).is_none());
        assert_eq!(month_cost(std::slice::from_ref(&b), Date::new(2026, 2, 3)), [("₹".to_string(), 1499.5)]);
        assert_eq!((money("₹", 1499.5).as_str(), money("$", 1234567.0).as_str(), money("$", 5.0).as_str()), ("₹1,499.50", "$1,234,567", "$5"));
        // A bill without a time is brought up at nine.
        let day = Date::new(2026, 3, 31);
        assert_eq!(b.due(day.at(539), day.at(540)), Some(day.at(540)));
        assert_eq!(b.due(day.at(540), day.at(541)), None);
        assert_eq!(OwnEvent::new("x", day.at(600)).due(day.at(0), day.add(2).at(0)), Some(day.at(600)));
        // Files of earlier versions.
        let old: OwnEvent = serde_json::from_str(r#"{"title":"a","start":5}"#).unwrap();
        assert_eq!(old, OwnEvent::new("a", 5));
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"title":"a","start":5}"#);
    }
    #[test]
    fn a_timer_goes_on() {
        let t = KeptTimer { total: 600, left: 90_000, at: 1000, paused: false, focus: true };
        assert_eq!((t.now(1002), t.now(990), t.now(1090)), (Some(88_000), Some(90_000), None));
        assert_eq!(KeptTimer { paused: true, ..t }.now(5000), Some(90_000));
        assert_eq!(KeptTimer::default().now(0), None);
    }
    #[test]
    fn forgets_only_what_is_not_the_users() {
        let dir = std::env::temp_dir().join(format!("smooth-forget-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("calendars")).unwrap();
        for f in ["claude.json", "crash.txt", "update.json", "calendars/a.ics", "config.toml", "todos.json"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        forget(&dir);
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["config.toml", "todos.json"]);
        left.iter().for_each(|f| std::fs::remove_file(dir.join(f)).unwrap());
        forget(&dir);
        assert!(!dir.exists(), "an empty folder is of no use to anyone");
    }
    #[test]
    fn broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-test-{}.json", std::process::id()));
        std::fs::write(&p, "{oops").unwrap();
        let v: Vec<Todo> = load(&p);
        assert!(v.is_empty() && p.with_extension("bad").exists());
        save(&p, &vec![Todo { text: "x".into(), done: true, day: Date::new(2026, 1, 2) }]).unwrap();
        assert_eq!(load::<Vec<Todo>>(&p).len(), 1);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("bad"));
    }
    #[test]
    fn reads_what_editors_write() {
        let p = std::env::temp_dir().join(format!("smooth-read-{}.txt", std::process::id()));
        let bad = p.with_extension("bad");
        assert_eq!(read(&p), None);
        for (bytes, text, kept) in [(&b"\xef\xbb\xbf\xc5\xbb"[..], "Ż", false), (b"\xff\xfe\x7b\x01a\0", "Ża", false), (b"a = \xaf", "a = \u{fffd}", true)] {
            std::fs::write(&p, bytes).unwrap();
            assert_eq!((read(&p).as_deref(), bad.exists()), (Some(text), kept));
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&bad);
    }
    #[test]
    fn screen_time() {
        let mut s = ScreenTime::default();
        let d = Date::new(2026, 12, 24);
        s.add(d.add(-100), "Old", 5);
        s.add(d, "Edge", 60);
        s.add(d, "Notepad", 90);
        s.add(d, "Edge", 60);
        assert_eq!((s.total(d), s.top(d, 1)), (210, vec![("Edge".into(), 120)]));
        assert_eq!(s.days.len(), 1);
    }
}
