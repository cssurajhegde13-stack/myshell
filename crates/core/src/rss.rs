//! The news: feeds in the form of RSS or Atom.
use crate::date::{Date, DAY};
use crate::mail::without_tags;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Story {
    pub title: String,
    pub link: String,
    /// The newspaper.
    pub from: String,
    /// Seconds since 1970 in UTC; 0 if it is not known.
    pub at: i64,
}

/// What stands between a tag and its end, and what is in the tag itself.
fn part<'a>(xml: &'a str, tag: &str) -> Option<(&'a str, &'a str)> {
    let mut from = 0;
    while let Some(i) = xml[from..].find('<').map(|i| from + i) {
        from = i + 1;
        let Some(rest) = xml[i + 1..].strip_prefix(tag) else { continue };
        if !rest.starts_with([' ', '>', '/', '\n', '\r', '\t']) {
            continue;
        }
        let (inside, after) = rest.split_once('>')?;
        if inside.ends_with('/') {
            return Some((inside.trim_end_matches('/'), ""));
        }
        return Some((inside, after.split_once(&format!("</{tag}>")).map_or("", |x| x.0)));
    }
    None
}
fn words(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix("<![CDATA[").and_then(|s| s.strip_suffix("]]>")).unwrap_or(s);
    without_tags(s).split_whitespace().collect::<Vec<_>>().join(" ")
}
fn text(xml: &str, tag: &str) -> String {
    part(xml, tag).map(|p| words(p.1)).unwrap_or_default()
}

/// The newest first. `most`: how many are wanted.
pub fn read(xml: &str, most: usize) -> Vec<Story> {
    let atom = !xml.contains("<item") && xml.contains("<entry");
    let (tag, end) = if atom { ("<entry", "</entry>") } else { ("<item", "</item>") };
    let head = xml.split(tag).next().unwrap_or("");
    let paper = text(head, "title");
    let mut out: Vec<Story> = vec![];
    for i in xml.split(tag).skip(1).take(400) {
        let i = i.split(end).next().unwrap_or("");
        let link = match atom {
            true => part(i, "link").and_then(|p| p.0.split_once("href=\"")).map(|x| words(x.1.split('"').next().unwrap_or(""))).unwrap_or_default(),
            false => text(i, "link"),
        };
        // It is opened with a click, so it has to be a web page.
        if !(link.starts_with("https://") || link.starts_with("http://")) || link.chars().any(|c| c.is_whitespace() || c == '"') {
            continue;
        }
        let from = Some(text(i, "source")).filter(|s| !s.is_empty() && !atom).unwrap_or_else(|| paper.clone());
        let mut title = text(i, "title");
        if let Some(t) = title.strip_suffix(&format!(" - {from}")) {
            title = t.to_string();
        }
        let when = ["pubDate", "dc:date", "published", "updated"].iter().map(|t| text(i, t)).find(|t| !t.is_empty()).unwrap_or_default();
        if !title.is_empty() && !out.iter().any(|o| o.title == title) {
            out.push(Story { title: title.chars().take(300).collect(), link, from: from.chars().take(80).collect(), at: time(&when).unwrap_or(0) });
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.at));
    out.truncate(most);
    out
}

/// `Tue, 29 Dec 2026 07:54:47 GMT` or `2026-12-29T07:54:47+05:30`.
fn time(s: &str) -> Option<i64> {
    let zone = |z: &str| -> i64 {
        let digits: String = z.chars().filter(char::is_ascii_digit).collect();
        let n = |a: usize| digits.get(a..a + 2).and_then(|d| d.parse::<i64>().ok()).unwrap_or(0);
        let t = n(0) * 3600 + n(2) * 60;
        if z.starts_with('-') {
            -t
        } else if z.starts_with('+') {
            t
        } else {
            0
        }
    };
    let clock = |t: &str| -> Option<i64> {
        let mut p = t.split(':').map(|x| x.split('.').next().unwrap_or("").parse::<i64>().ok());
        Some(p.next()?? * 3600 + p.next()?? * 60 + p.next().flatten().unwrap_or(0))
    };
    let day = |y: i32, m: u8, d: u8| -> Option<i64> {
        let x = Date::new(y, m, d);
        ((1970..2200).contains(&y) && (1..=12).contains(&m) && d >= 1 && d <= x.month_len()).then(|| x.days() * DAY)
    };
    if let Some((d, t)) = s.split_once('T').filter(|d| d.0.len() == 10) {
        let mut p = d.split('-');
        let days = day(p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?)?;
        let at = t.find(['Z', '+', '-']).unwrap_or(t.len());
        return Some(days + clock(&t[..at])? - zone(&t[at..]));
    }
    let mut p = s.split_once(',').map_or(s, |x| x.1).split_whitespace();
    let d = p.next()?.parse().ok()?;
    let m = p.next()?.to_lowercase();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| m.starts_with(x))? as u8 + 1;
    let days = day(p.next()?.parse().ok()?, m, d)?;
    Some(days + clock(p.next()?)? - zone(p.next().unwrap_or("")))
}

/// What can be read about: the name, and what Google News calls it.
pub const TOPICS: [(&str, &str); 6] = [("Top", ""), ("World", "WORLD"), ("Business", "BUSINESS"), ("Tech", "TECHNOLOGY"), ("Science", "SCIENCE"), ("Sport", "SPORTS")];

/// The feed for a topic, in English for a country: `IN`.
pub fn address(topic: usize, country: &str) -> String {
    let c = if country.len() == 2 && country.chars().all(|c| c.is_ascii_alphabetic()) { country.to_ascii_uppercase() } else { "US".into() };
    let path = match TOPICS.get(topic).map_or("", |t| t.1) {
        "" => "rss".to_string(),
        t => format!("rss/headlines/section/topic/{t}"),
    };
    format!("https://news.google.com/{path}?hl=en-{c}&gl={c}&ceid={c}:en")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stories() {
        let x = r#"<?xml version="1.0"?><rss><channel><title>Paper &amp; Co</title><link>https://p.example/</link>
            <item><title>Old one - The Hindu</title><link>https://a.example/1</link><pubDate>Mon, 28 Dec 2026 07:00:00 GMT</pubDate><source url="https://h.example">The Hindu</source></item>
            <item><title><![CDATA[Cats &amp; <b>dogs</b>]]></title><link>https://a.example/2?a=1&amp;b=2</link><pubDate>Tue, 29 Dec 2026 07:54:47 +0530</pubDate></item>
            <item><title>Bad</title><link>javascript:alert(1)</link></item>
            <item><title>Old one</title><link>https://a.example/3</link></item></channel></rss>"#;
        let s = read(x, 10);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].title.as_str(), s[0].link.as_str(), s[0].from.as_str()), ("Cats & dogs", "https://a.example/2?a=1&b=2", "Paper & Co"));
        assert_eq!((s[1].title.as_str(), s[1].from.as_str()), ("Old one", "The Hindu"));
        assert_eq!(s[1].at, Date::new(2026, 12, 28).days() * DAY + 7 * 3600);
        assert_eq!(s[0].at, Date::new(2026, 12, 29).days() * DAY + 7 * 3600 + 54 * 60 + 47 - 19800);
        assert_eq!(read(x, 1).len(), 1);
    }
    #[test]
    fn atom_too() {
        let x = r#"<feed><title>Blog</title><entry><title type="html">Hello</title><link rel="alternate" href="https://b.example/h"/><updated>2026-12-29T10:00:00Z</updated></entry></feed>"#;
        assert_eq!(read(x, 5), [Story { title: "Hello".into(), link: "https://b.example/h".into(), from: "Blog".into(), at: Date::new(2026, 12, 29).days() * DAY + 36000 }]);
    }
    #[test]
    fn nonsense_is_no_news() {
        for x in ["", "<html>", "<item>", "<item><title>", "<rss><item><title>a</title><link></link></item>", "<item><title>ß</title><link>https://ß", "<", "<item"] {
            assert!(read(x, 5).is_empty(), "{x}");
        }
        for t in ["", "yesterday", "Tue, 32 Dec 2026 07:00:00", "2026-13-01T00:00:00Z", "T"] {
            assert_eq!(time(t), None, "{t}");
        }
    }
    #[test]
    fn addresses() {
        assert_eq!(address(0, "in"), "https://news.google.com/rss?hl=en-IN&gl=IN&ceid=IN:en");
        assert_eq!(address(3, "x&y"), "https://news.google.com/rss/headlines/section/topic/TECHNOLOGY?hl=en-US&gl=US&ceid=US:en");
    }
}
