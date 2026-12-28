//! The words of a song, as lrclib.net gives them.
use crate::search::encode;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Seconds from the start.
    pub at: f64,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Lyrics {
    #[default]
    Unknown,
    Plain(Vec<String>),
    Timed(Vec<Line>),
}

/// Lines like `[01:02.50]words`; one text may be sung at several times.
pub fn timed(lrc: &str) -> Vec<Line> {
    let mut out = vec![];
    for l in lrc.lines() {
        let (mut rest, mut times) = (l.trim(), vec![]);
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(t) = tag.split_once(':').and_then(|(m, s)| Some(m.trim().parse::<f64>().ok()? * 60.0 + s.trim().parse::<f64>().ok()?)) else { break };
            times.push(t);
            rest = after.trim_start();
        }
        out.extend(times.into_iter().filter(|t| t.is_finite()).map(|at| Line { at, text: rest.to_string() }));
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}
/// The line that is sung at `t`.
pub fn line_at(all: &[Line], t: f64) -> Option<usize> {
    // A little early, so that it can be read before it is heard.
    all.iter().rposition(|l| l.at <= t + 0.15)
}
/// Seconds until the next line.
pub fn until_next(all: &[Line], t: f64) -> Option<f64> {
    all.iter().map(|l| l.at - 0.15 - t).find(|d| *d > 0.0)
}

/// Without what a video or a new edition adds to a title.
pub fn clean(title: &str) -> String {
    const EXTRA: [&str; 14] = ["official", "video", "audio", "lyric", "remaster", "visuali", "hd", "4k", "hq", "feat", "ft.", "explicit", "mono", "stereo"];
    let extra = |s: &str| {
        let s = s.to_lowercase();
        EXTRA.iter().any(|e| if e.len() < 3 { s.split_whitespace().any(|w| w == *e) } else { s.contains(e) })
    };
    let mut t = title.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = t[from..].find(open).map(|a| a + from) {
            let Some(b) = t[a..].find(close).map(|b| b + a) else { break };
            if extra(&t[a + 1..b]) {
                t.replace_range(a..=b, "");
            } else {
                from = b;
            }
        }
    }
    if let Some((a, b)) = t.clone().rsplit_once(" - ") {
        if extra(b) {
            t = a.into();
        }
    }
    let t = t.split(" | ").next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() {
        title.trim().into()
    } else {
        t
    }
}
/// Title and artist to look for. In a browser both are often in the title.
pub fn song(title: &str, artist: &str) -> (String, String) {
    let t = clean(title);
    let by = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim();
    match t.split_once(" - ") {
        Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() => (b.trim().into(), a.trim().into()),
        _ => (t, by.split([',', ';']).next().unwrap_or("").trim().into()),
    }
}
pub fn url(title: &str, artist: &str) -> String {
    let (t, a) = song(title, artist);
    let by = if a.is_empty() { String::new() } else { format!("&artist_name={}", encode(&a)) };
    format!("https://lrclib.net/api/search?track_name={}{by}", encode(&t))
}
/// The best of what was found: timed if possible, and only of a recording about as long.
pub fn choose(json: &str, duration: f64) -> Lyrics {
    let Ok(Value::Array(all)) = serde_json::from_str(json) else { return Lyrics::Unknown };
    let off = |v: &Value| v["duration"].as_f64().map_or(f64::MAX, |d| if duration > 0.0 { (d - duration).abs() } else { 0.0 });
    let text = |v: &Value, k: &str| v[k].as_str().filter(|s| !s.trim().is_empty()).map(String::from);
    let best = |k: &str, most: f64| all.iter().filter(|v| off(v) <= most).filter_map(|v| Some((off(v), text(v, k)?))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
    if let Some(l) = best("syncedLyrics", 4.0).map(|s| timed(&s)).filter(|l| !l.is_empty()) {
        return Lyrics::Timed(l);
    }
    best("plainLyrics", 20.0).map_or(Lyrics::Unknown, |s| Lyrics::Plain(s.lines().map(|l| l.trim().to_string()).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        let l = timed("[ar:Nobody]\n[00:10.50]one\n[00:20.00][01:00]two\n[bad]x\nplain\n[00:30.00]");
        assert_eq!(l.iter().map(|l| (l.at, l.text.as_str())).collect::<Vec<_>>(), [(10.5, "one"), (20.0, "two"), (30.0, ""), (60.0, "two")]);
        assert_eq!((line_at(&l, 5.0), line_at(&l, 25.0), line_at(&l, 99.0)), (None, Some(1), Some(3)));
        assert!((until_next(&l, 25.0).unwrap() - 4.85).abs() < 1e-9);
        assert_eq!(until_next(&l, 70.0), None);
    }
    #[test]
    fn what_is_looked_for() {
        assert_eq!(song("Band - Song (Official Video) [HD]", "BandVEVO"), ("Song".into(), "Band".into()));
        assert_eq!(song("Song (Reprise) - Remastered 2011", "A Singer, Another"), ("Song (Reprise)".into(), "A Singer".into()));
        assert_eq!(clean("(Official Video)"), "(Official Video)");
        assert_eq!(url("Żółw & co", ""), "https://lrclib.net/api/search?track_name=%C5%BB%C3%B3%C5%82w%20%26%20co");
    }
    #[test]
    fn the_recording_has_to_fit() {
        let j = r#"[{"duration":100,"syncedLyrics":"[00:01.00]long","plainLyrics":"long"},{"duration":61,"syncedLyrics":"[00:01.00]right","plainLyrics":"right"}]"#;
        assert_eq!(choose(j, 60.0), Lyrics::Timed(vec![Line { at: 1.0, text: "right".into() }]));
        assert_eq!(choose(j, 110.0), Lyrics::Plain(vec!["long".into()]));
        assert_eq!((choose(j, 500.0), choose("{}", 1.0), choose("[{}]", 1.0)), (Lyrics::Unknown, Lyrics::Unknown, Lyrics::Unknown));
    }
}
