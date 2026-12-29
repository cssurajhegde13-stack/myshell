//! The words of a song, as lrclib.net gives them.
use crate::search::{encode, fold};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A word of a line: when it begins, and where in the text it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub at: f64,
    pub from: usize,
    pub to: usize,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Seconds from the start.
    pub at: f64,
    /// When it is over, if somebody has written that down.
    pub end: Option<f64>,
    pub text: String,
    /// Empty when only the line has a time.
    pub words: Vec<Word>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Lyrics {
    #[default]
    Unknown,
    Plain(Vec<String>),
    Timed(Vec<Line>),
}
/// One recording of a song, as somebody has written it down.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Version {
    /// How long it is, 0 if nobody says.
    pub long: f64,
    pub lines: Vec<Line>,
    pub plain: Vec<String>,
}
impl Version {
    pub fn by_word(&self) -> bool {
        self.lines.iter().any(|l| !l.words.is_empty())
    }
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
        out.extend(times.into_iter().filter(|t| t.is_finite()).map(|at| Line { at, text: rest.to_string(), ..Default::default() }));
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}
/// The line that is sung at `t`.
pub fn line_at(all: &[Line], t: f64) -> Option<usize> {
    // A little early, so that it can be read before it is heard.
    all.iter().rposition(|l| l.at <= t + 0.15)
}
/// What the pill shows at `t`. A note stands for a break, and for the time before anybody sings.
pub fn verse(all: &[Line], t: f64) -> &str {
    line_at(all, t).map(|i| all[i].text.trim()).filter(|x| !x.is_empty()).unwrap_or("♪")
}
/// Seconds until the next line.
pub fn until_next(all: &[Line], t: f64) -> Option<f64> {
    all.iter().map(|l| l.at - 0.15 - t).find(|d| *d > 0.0)
}

/// Without what a video or a new edition adds to a title, and without the guests.
pub fn clean(title: &str) -> String {
    const EXTRA: [&str; 14] = ["official", "video", "audio", "lyric", "remaster", "visuali", "hd", "4k", "hq", "feat", "ft.", "explicit", "mono", "stereo"];
    let is = |w: &str| EXTRA.iter().any(|e| if e.len() < 3 { w == *e } else { w.contains(e) });
    let extra = |s: &str| s.to_lowercase().split_whitespace().any(is);
    // After a dash there may be the song itself, so nothing else may stand there.
    let only = |s: &str| {
        const FILL: [&str; 8] = ["music", "version", "edition", "clip", "full", "the", "in", "digital"];
        extra(s) && s.to_lowercase().split_whitespace().all(|w| is(w) || FILL.contains(&w) || w.parse::<u32>().is_ok())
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
    // The guests stand behind the singer or behind the song: up to the next dash.
    for by in [" ft. ", " ft ", " feat. ", " feat ", " featuring "] {
        while let Some(a) = t.to_ascii_lowercase().find(by) {
            let b = [" - ", " | "].iter().filter_map(|d| t[a..].find(d)).min().map_or(t.len(), |b| a + b);
            t.replace_range(a..b, "");
        }
    }
    if let Some((a, b)) = t.clone().rsplit_once(" - ") {
        if only(b) {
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
/// Where to ask for the one recording of this length. This is answered quickly.
pub fn exact(title: &str, artist: &str, long: f64) -> Option<String> {
    let (t, a) = song(title, artist);
    (long > 0.0 && !a.is_empty()).then(|| format!("https://lrclib.net/api/get?track_name={}&artist_name={}&duration={}", encode(&t), encode(&a), long.round()))
}
/// Where to look for all recordings, one after the other until something is found.
pub fn searches(title: &str, artist: &str) -> Vec<String> {
    let (t, a) = song(title, artist);
    let by = |t: &str, a: &str| {
        let by = if a.is_empty() { String::new() } else { format!("&artist_name={}", encode(a)) };
        format!("https://lrclib.net/api/search?track_name={}{by}", encode(t))
    };
    let mut out = vec![by(&t, &a)];
    // Whoever uploaded a video is often not the singer, and "Song - Film" looks like "Singer - Song".
    for t in [first(title).as_str(), t.as_str()] {
        let u = by(t, "");
        if !t.is_empty() && !out.contains(&u) {
            out.push(u);
        }
    }
    out
}
/// What a title begins with.
fn first(title: &str) -> String {
    let whole = clean(title);
    whole.split_once(" - ").map_or(whole.as_str(), |x| x.0).split([':', '(', '[']).next().unwrap_or("").trim().into()
}

/// How far the length may be off when only the title says that it is this song.
const SURE: f64 = 3.0;

/// Is this what plays? A search also finds what is only called a little like it, or is by somebody else.
struct Asked {
    /// The title, and what else could be it.
    title: String,
    first: String,
    /// All that the player says.
    all: String,
    long: f64,
}
impl Asked {
    fn new(title: &str, artist: &str, long: f64) -> Asked {
        Asked { title: song(title, artist).0, first: first(title), all: letters(&format!("{title} {artist}")), long }
    }
    fn fits(&self, v: &Value) -> bool {
        let text = |k: &str| v[k].as_str().unwrap_or("");
        let (name, album) = (text("trackName"), letters(text("albumName")));
        // Who sings it, or what it is from, is said by the player too. That must be more than the name of the song once again.
        let also = |not: &str| {
            let not = letters(not);
            let says = |x: &str| x.chars().count() > 2 && x != not && self.all.contains(x);
            let by = clean(text("artistName")).to_lowercase();
            says(&album) || by.split([',', ';', '&', '/']).map(|n| letters(n.trim().trim_start_matches("the "))).any(|n| says(&n) || n == not && self.all.matches(&n).count() > 1)
        };
        let near = self.long > 0.0 && v["duration"].as_f64().is_some_and(|d| (d - self.long).abs() <= SURE);
        let words = |s: &str| s.split_whitespace().count();
        alike(name, &self.title) && (also(&self.title) || near && words(&self.title) > 1) || alike(name, &self.first) && also(&self.first)
    }
}
/// Only its letters and numbers, without accents.
fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).map(fold).collect()
}
/// The same title, but for something in brackets or after a dash.
fn alike(theirs: &str, ours: &str) -> bool {
    let all = |s: &str| {
        let s = clean(s);
        let bare = letters(s.split(['(', '[']).next().unwrap_or(""));
        let mut v: Vec<String> = std::iter::once(letters(&s)).chain([bare]).chain(s.split(" - ").map(letters)).collect();
        v.retain(|x| !x.is_empty());
        v
    };
    let ours = all(ours);
    all(theirs).iter().any(|t| ours.contains(t))
}

/// What the service has answered, one recording or a list of them, as far as it is this song.
pub fn versions(json: &str, title: &str, artist: &str, long: f64) -> Vec<Version> {
    let asked = Asked::new(title, artist, long);
    read(json, |v| asked.fits(v))
}
fn read(json: &str, fits: impl Fn(&Value) -> bool) -> Vec<Version> {
    let all = match serde_json::from_str(json) {
        Ok(Value::Array(all)) => all,
        Ok(one @ Value::Object(_)) => vec![one],
        _ => vec![],
    };
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let read = |v: &Value| {
        let (file, lrc) = (file(&text(v, "lyricsfile")), timed(&text(v, "syncedLyrics")));
        let lines = if lrc.is_empty() || file.iter().any(|l| !l.words.is_empty()) { file } else { lrc };
        let plain = text(v, "plainLyrics");
        let plain = if plain.trim().is_empty() { vec![] } else { plain.lines().map(|l| l.trim().to_string()).collect() };
        Version { long: v["duration"].as_f64().unwrap_or(0.0), lines, plain }
    };
    all.iter().filter(|v| fits(v)).map(read).filter(|v| !v.lines.is_empty() || !v.plain.is_empty()).collect()
}

/// How far the times of another recording may be off, and its length when only the words count.
const NEAR: f64 = 4.0;
const FAR: f64 = 60.0;
/// So long nothing is sung before it counts as a break.
const BREAK: f64 = 4.0;

/// The best of what was found for a recording of this length: with times if possible, and those of each word if anybody
/// has written them down.
pub fn choose(all: &[Version], long: f64) -> Lyrics {
    let (best, others) = pick(all, long);
    match best {
        Some(v) if others.is_none() => Lyrics::Plain(v.plain.clone()),
        Some(v) => {
            let mut lines = v.lines.clone();
            others.iter().flatten().for_each(|o| lend(&mut lines, &o.lines));
            Lyrics::Timed(breaks(lines))
        }
        None => Lyrics::Unknown,
    }
}
/// The best one, and if it has times those that may lend it some for its words.
fn pick(all: &[Version], long: f64) -> (Option<&Version>, Option<Vec<&Version>>) {
    let off = |v: &Version| if long > 0.0 && v.long > 0.0 { (v.long - long).abs() } else { 0.0 };
    let score = |v: &Version| off(v) - if v.by_word() { 2.0 } else { 0.0 };
    let best = all.iter().filter(|v| !v.lines.is_empty() && off(v) <= NEAR).min_by(|a, b| score(a).total_cmp(&score(b)));
    if let Some(v) = best {
        let mut others: Vec<_> = all.iter().filter(|o| o.by_word() && !std::ptr::eq(*o, v)).collect();
        others.sort_by(|a, b| off(a).total_cmp(&off(b)));
        others.truncate(4);
        return (best, Some(others));
    }
    let plain = all.iter().filter(|v| !v.plain.is_empty() && off(v) <= FAR).min_by(|a, b| off(a).total_cmp(&off(b)));
    (plain, None)
}

/// What is kept of a song on this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub title: String,
    pub artist: String,
    /// Everybody has been asked; there is no more to be had.
    pub complete: bool,
    pub versions: Vec<Version>,
    /// How it was looked for. What was found in an earlier way may be another song.
    pub way: u8,
}
const WAY: u8 = 1;
impl Kept {
    /// The name of its file, the same in every version of the program.
    pub fn file(title: &str, artist: &str) -> String {
        let all = title.bytes().chain([0]).chain(artist.bytes());
        format!("{:016x}.json", all.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
    }
    /// What the file has to say about this song, if it is about this song and nobody has spoiled it.
    pub fn of(mut self, title: &str, artist: &str) -> Kept {
        if (self.title.as_str(), self.artist.as_str(), self.way) != (title, artist, WAY) {
            return Kept { title: title.into(), artist: artist.into(), way: WAY, ..Default::default() };
        }
        for l in self.versions.iter_mut().flat_map(|v| &mut v.lines) {
            let text = &l.text;
            l.words.retain(|w| text.get(w.from..w.to).is_some());
        }
        self
    }
    /// Keep what counts for a recording of this length, next to that for others, such as the video of the song.
    pub fn add(&mut self, found: &[Version], long: f64, complete: bool) {
        /// So many are enough for a few recordings.
        const MOST: usize = 12;
        let (best, others) = pick(found, long);
        let timed = others.is_some();
        let mut all: Vec<Version> = best.into_iter().chain(others.into_iter().flatten()).cloned().collect();
        for v in &mut all {
            if timed {
                v.plain.clear();
            } else {
                v.lines.clear();
            }
        }
        self.complete = complete;
        let old = std::mem::take(&mut self.versions);
        for v in all.into_iter().chain(old) {
            if !self.versions.contains(&v) && self.versions.len() < MOST {
                self.versions.push(v);
            }
        }
    }
}
/// Lines without times for their words get them from another recording, such as the album for its video. It may break its
/// lines elsewhere and have other words here and there, so both are laid side by side as a whole.
fn lend(lines: &mut [Line], from: &[Line]) {
    /// For a word that is only here, next to those that are in both.
    const STEP: f64 = 0.3;
    /// Whoever writes down when a line begins is off by up to this.
    const HAND: f64 = 0.6;
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    // What each word is, when it begins and when it is over.
    let mut theirs: Vec<(String, f64, Option<f64>)> = vec![];
    for l in from {
        for (i, w) in l.words.iter().enumerate() {
            theirs.push((plain(&l.text[w.from..w.to]), w.at, l.words.get(i + 1).map(|n| n.at).or(l.end)));
        }
    }
    theirs.retain(|w| !w.0.is_empty());
    let own: Vec<Vec<(String, usize, usize)>> = lines.iter().map(|l| tokens(&l.text).into_iter().map(|(a, b)| (plain(&l.text[a..b]), a, b)).filter(|w| !w.0.is_empty()).collect()).collect();
    let all: Vec<&str> = own.iter().flatten().map(|w| w.0.as_str()).collect();
    let pairs = common(&all, &theirs.iter().map(|w| w.0.as_str()).collect::<Vec<_>>());
    // When each word of a line is sung over there.
    let mut first = 0;
    let mut there: Vec<Option<(Vec<f64>, Option<f64>)>> = vec![];
    for w in &own {
        let p = &pairs[first..first + w.len()];
        first += w.len();
        let known: Vec<(usize, usize)> = p.iter().enumerate().filter_map(|(i, k)| Some((i, (*k)?))).collect();
        // Three of five, or it is another line.
        if known.is_empty() || known.len() * 5 < w.len() * 3 {
            there.push(None);
            continue;
        }
        let at = |i: usize| {
            let after = known.iter().find(|k| k.0 >= i);
            let before = known.iter().rev().find(|k| k.0 <= i);
            match (before, after) {
                (Some(b), Some(a)) if a.0 > b.0 => theirs[b.1].1 + (theirs[a.1].1 - theirs[b.1].1) * (i - b.0) as f64 / (a.0 - b.0) as f64,
                (Some(b), _) => theirs[b.1].1 + (i - b.0) as f64 * STEP,
                (_, Some(a)) => theirs[a.1].1 - (a.0 - i) as f64 * STEP,
                _ => 0.0,
            }
        };
        let end = p.last().copied().flatten().and_then(|k| theirs[k].2);
        there.push(Some(((0..w.len()).map(at).collect(), end)));
    }
    let shift: Vec<Option<f64>> = lines.iter().zip(&there).map(|(l, t)| Some(l.at - t.as_ref()?.0[0])).collect();
    for i in 0..lines.len() {
        let (Some((times, end)), Some(mine)) = (&there[i], shift[i]) else { continue };
        let room = lines.get(i + 1).map_or(f64::MAX, |n| n.at - lines[i].at);
        // Sung much slower there, or not the same place.
        if !lines[i].words.is_empty() || times[times.len() - 1] - times[0] > room + HAND {
            continue;
        }
        // The lines around it know better how far apart the two are, unless there is a cut right here.
        let mut near: Vec<f64> = shift[i.saturating_sub(3)..shift.len().min(i + 4)].iter().flatten().copied().filter(|s| (s - mine).abs() <= HAND * 2.0).collect();
        near.sort_by(f64::total_cmp);
        let by = near[near.len() / 2];
        let before = if i > 0 { lines[i - 1].at } else { 0.0 };
        let l = &mut lines[i];
        l.words = own[i].iter().zip(times).map(|(w, t)| Word { at: (t + by).max(before), from: w.1, to: w.2 }).collect();
        l.at = l.words[0].at;
        l.end = end.map(|e| e + by).or(l.end);
    }
}
/// The longest row of words that is in both, in this order: for each of the first ones, which of the second ones it is.
fn common(a: &[&str], b: &[&str]) -> Vec<Option<usize>> {
    let mut out = vec![None; a.len()];
    // No song has more, and the table grows with both.
    if a.len().max(b.len()) > 2500 {
        return out;
    }
    let wide = b.len() + 1;
    let mut t = vec![0u16; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for k in (0..b.len()).rev() {
            t[i * wide + k] = if a[i] == b[k] { t[(i + 1) * wide + k + 1] + 1 } else { t[(i + 1) * wide + k].max(t[i * wide + k + 1]) };
        }
    }
    let (mut i, mut k) = (0, 0);
    while i < a.len() && k < b.len() {
        if a[i] == b[k] {
            out[i] = Some(k);
            (i, k) = (i + 1, k + 1);
        } else if t[(i + 1) * wide + k] >= t[i * wide + k + 1] {
            i += 1;
        } else {
            k += 1;
        }
    }
    out
}
/// From where to where each word of a text goes.
fn tokens(text: &str) -> Vec<(usize, usize)> {
    let start = text.as_ptr() as usize;
    text.split_whitespace().map(|w| (w.as_ptr() as usize - start, w.as_ptr() as usize - start + w.len())).collect()
}
/// Where these words stand in the line. None at all if one of them is not there.
fn place(text: &str, words: impl Iterator<Item = (String, f64)>) -> Vec<Word> {
    let (mut out, mut from): (Vec<Word>, usize) = (vec![], 0);
    let low = text.to_lowercase();
    // Small letters may take more room than capitals. Then only the very same letters are found.
    let same = low.len() == text.len();
    for (w, at) in words {
        let w = w.trim();
        if w.is_empty() {
            continue;
        }
        let Some(i) = text[from..].find(w).or_else(|| low.get(from..).filter(|_| same)?.find(&w.to_lowercase())) else { return vec![] };
        let (a, b) = (from + i, from + i + w.len());
        if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
            return vec![];
        }
        // Times only go forward.
        out.push(Word { at: out.last().map_or(at, |o| at.max(o.at)), from: a, to: b });
        from = b;
    }
    out
}
/// A long time without words is a line of its own, without any.
fn breaks(lines: Vec<Line>) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    for l in lines {
        let quiet = match out.last() {
            None => Some(0.0),
            Some(o) if o.text.is_empty() => None,
            Some(o) => o.end,
        };
        if let Some(at) = quiet.filter(|q| l.at - q > BREAK && !l.text.is_empty()) {
            out.push(Line { at, ..Default::default() });
        }
        out.push(l);
    }
    out
}
/// From when to when something lights up, and from which byte of the text to which.
pub type Lit = (f64, f64, usize, usize);
/// How the words of a line light up: from when to when, and which part of the text. Of a break it is three dots.
pub fn sweep(l: &Line, next: Option<f64>) -> Vec<Lit> {
    let end = |at: f64, letters: usize| l.end.or(next).unwrap_or(f64::MAX).min(at + 0.4 + letters as f64 * 0.12).max(at + 0.1);
    (0..l.words.len())
        .map(|i| {
            let w = &l.words[i];
            let to = l.words.get(i + 1).map_or_else(|| end(w.at, l.text[w.from..w.to].chars().count()), |n| n.at);
            (w.at, to, w.from, w.to)
        })
        .collect()
}
/// What stands for a break, and how it lights up. Only for one that is long enough to be seen.
pub fn pause(l: &Line, next: Option<f64>) -> Option<(&'static str, Vec<Lit>)> {
    const DOTS: &str = "•  •  •";
    let long = next? - l.at;
    let third = long / 3.0;
    let step = "•  ".len();
    (long > 2.0).then(|| (DOTS, (0..3).map(|i| (l.at + i as f64 * third, l.at + (i + 1) as f64 * third, i * step, i * step + "•".len())).collect()))
}

/// The lines of a "lyricsfile", which is YAML that always looks the same: a list of lines, each with a list of words.
fn file(yaml: &str) -> Vec<Line> {
    #[derive(Default)]
    struct Raw {
        text: String,
        start: Option<f64>,
        end: Option<f64>,
        words: Vec<Raw>,
    }
    let (mut out, mut inside, mut depth): (Vec<Raw>, bool, Option<usize>) = (vec![], false, None);
    let mut all = yaml.lines().peekable();
    while let Some(row) = all.next() {
        let body = row.trim_start();
        let indent = row.len() - body.len();
        let (item, body) = body.strip_prefix("- ").map_or((false, body), |b| (true, b.trim_start()));
        if !item && indent == 0 && !body.is_empty() {
            inside = body.trim_end() == "lines:";
            continue;
        }
        let Some((key, value)) = body.split_once(':').filter(|_| inside) else { continue };
        // The first one tells how far in the lines are.
        if item && indent == *depth.get_or_insert(indent) {
            out.push(Raw::default());
        } else if item {
            let Some(l) = out.last_mut() else { continue };
            l.words.push(Raw::default());
        }
        let Some(line) = out.last_mut() else { continue };
        // What belongs to an item stands two further in than its dash.
        let of_word = depth.is_some_and(|d| if item { indent > d } else { indent > d + 2 });
        let Some(raw) = (if of_word { line.words.last_mut() } else { Some(line) }) else { continue };
        let mut value = value.trim().to_string();
        if key == "text" {
            // A long one goes on in the next row.
            while let Some(more) = all.peek().filter(|r| open(&value) || !r.trim_start().starts_with("- ") && !named(r) && !r.trim().is_empty() && !value.is_empty()) {
                value = format!("{value} {}", more.trim());
                all.next();
            }
            raw.text = scalar(&value);
        } else if let Ok(ms) = value.parse::<f64>() {
            match key {
                "start_ms" => raw.start = Some(ms / 1000.0),
                "end_ms" => raw.end = Some(ms / 1000.0),
                _ => {}
            }
        }
    }
    let line = |r: Raw| {
        let text = r.text.trim().to_string();
        let words = place(&text, r.words.into_iter().filter_map(|w| Some((w.text, w.start?))));
        Some(Line { at: r.start.filter(|s| s.is_finite())?, end: r.end, text, words })
    };
    let mut lines: Vec<Line> = out.into_iter().filter_map(line).collect();
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    lines
}
/// `start_ms: 5`
fn named(row: &str) -> bool {
    let word = row.trim_start().split(':').next().unwrap_or("");
    matches!(word, "text" | "start_ms" | "end_ms" | "words" | "lines" | "plain" | "metadata" | "version")
}
/// A text in quotes that does not end yet.
fn open(v: &str) -> bool {
    match v.chars().next() {
        Some('\'') => v.len() == 1 || v.chars().rev().take_while(|c| *c == '\'').count() % 2 == usize::from(v.chars().all(|c| c == '\'')),
        Some('"') => v.len() == 1 || !v.ends_with('"') || v[..v.len() - 1].chars().rev().take_while(|c| *c == '\\').count() % 2 == 1,
        _ => false,
    }
}
fn scalar(v: &str) -> String {
    if let Some(t) = v.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        return t.replace("''", "'");
    }
    let Some(t) = v.strip_prefix('"').and_then(|t| t.strip_suffix('"')) else { return v.into() };
    // The same signs as in JSON, but for `\x41`, which nobody needs for words.
    serde_json::from_str(&format!("\"{t}\"")).unwrap_or_else(|_| t.into())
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
        assert_eq!(searches("Żółw & co", ""), ["https://lrclib.net/api/search?track_name=%C5%BB%C3%B3%C5%82w%20%26%20co"]);
        assert_eq!(exact("Song", "Band", 200.4).unwrap(), "https://lrclib.net/api/get?track_name=Song&artist_name=Band&duration=200");
        assert_eq!((exact("Song", "Band", 0.0), exact("Song", "", 9.0)), (None, None));
        // "Song - Film", uploaded by the studio.
        let all: Vec<_> = searches("Song - Film | Actor", "Studio").into_iter().map(|s| s.split_once('?').unwrap().1.to_string()).collect();
        assert_eq!(all, ["track_name=Film&artist_name=Song", "track_name=Song", "track_name=Film"]);
        // The guests are not the song, and neither is what looks like an extra.
        assert_eq!(song("Bänd - Some Song ft. Mr Guest", "BandVEVO"), ("Some Song".into(), "Bänd".into()));
        assert_eq!(song("Band feat. Guest - Video Games (Official Music Video)", ""), ("Video Games".into(), "Band".into()));
        assert_eq!(song("Song - Official Music Video", "Band"), ("Song".into(), "Band".into()));
    }
    #[test]
    fn only_this_song_will_do() {
        let is = |(title, artist, long): (&str, &str, f64), (t, a, album, d): (&str, &str, &str, f64)| {
            Asked::new(title, artist, long).fits(&serde_json::json!({"trackName": t, "artistName": a, "albumName": album, "duration": d}))
        };
        let video = ("B-ÄND - Some Song ft. Mr Guest", "BandVEVO", 334.0);
        assert!(is(video, ("Some Song", "B‐and", "", 254.0)));
        assert!(is(video, ("Some Song (feat. Mr Guest)", "Band & Mr Guest", "", 335.0)));
        // Songs that are named after the band, or are by others.
        for other in [("B-and", "Somebody", "", 334.0), ("Others Featuring Band", "Somebody featuring Band", "", 308.0), ("Some Song", "Somebody", "", 200.0), ("Some Song Two", "Band", "", 334.0)] {
            assert!(!is(video, other), "{other:?}");
        }
        // "Song - Film" from a studio: the film is the album, or the length says it.
        let film = ("My Tune - Great Film | Actor", "Studio", 200.0);
        assert!(is(film, ("My Tune", "Singer", "Great Film", 262.0)));
        assert!(!is(film, ("My Tune", "Singer", "Another Film", 262.0)));
        assert!(is(("My Tune", "Studio", 200.0), ("My Tune", "Singer", "", 201.0)));
        assert!(!is(("Tune", "Studio", 200.0), ("Tune", "Singer", "", 201.0)));
        // A song, its album and its singer may all have one name.
        assert!(is(("Bänd - Bänd", "BandVEVO", 200.0), ("Band", "Band", "Band", 200.0)));
        assert!(is(("Tune", "The Singers", 200.0), ("Tune", "Singers", "", 240.0)));
    }
    #[test]
    fn the_recording_has_to_fit() {
        let all = |j: &str| read(j, |_| true);
        let v = all(r#"[{"duration":100,"syncedLyrics":"[00:01.00]long","plainLyrics":"long"},{"duration":61,"syncedLyrics":"[00:01.00]right","plainLyrics":"right"},{}]"#);
        assert_eq!(v.len(), 2);
        assert_eq!(choose(&v, 60.0), Lyrics::Timed(vec![Line { at: 1.0, text: "right".into(), ..Default::default() }]));
        assert_eq!(choose(&v, 110.0), Lyrics::Plain(vec!["long".into()]));
        assert_eq!((choose(&v, 500.0), choose(&all("[{}]"), 1.0), all("nonsense")), (Lyrics::Unknown, Lyrics::Unknown, vec![]));
        assert_eq!(all(r#"{"duration":9,"plainLyrics":"a\nb"}"#), [Version { long: 9.0, lines: vec![], plain: vec!["a".into(), "b".into()] }]);
    }
    const FILE: &str = "version: '1.0'\nmetadata:\n  title: 'A: b'\n  duration_ms: 60000\nlines:\n- text: It's a small, made-up line\n  start_ms: 5000\n  end_ms: 8000\n  words:\n  - text: 'It''s '\n    start_ms: 5000\n  - text: 'a '\n    start_ms: 5400\n  - text: 'small, '\n    start_ms: 5600\n  - text: made-up \n    start_ms: 6000\n  - text: \"line\"\n    start_ms: 7000\n- text: 'Goes on\n    here: ''yes'''\n  start_ms: 20000\n- text: \"\\\"No\\\" words\"\n  start_ms: 21000\n  end_ms: 22000\nplain: |\n  text: not a line\n";
    #[test]
    fn times_of_words() {
        let l = file(FILE);
        assert_eq!(l.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["It's a small, made-up line", "Goes on here: 'yes'", "\"No\" words"]);
        let w: Vec<_> = l[0].words.iter().map(|w| (w.at, &l[0].text[w.from..w.to])).collect();
        assert_eq!(w, [(5.0, "It's"), (5.4, "a"), (5.6, "small,"), (6.0, "made-up"), (7.0, "line")]);
        assert_eq!((l[0].at, l[0].end, l[1].end, l[1].words.len()), (5.0, Some(8.0), None, 0));
        assert_eq!((file("").len(), file("lines:\n- start_ms: x\n  - \n").len()), (0, 0));
        // One word after the other, the last until the line ends.
        let s = sweep(&l[0], Some(20.0));
        assert_eq!((s.len(), s[0], s[1].1, s[4].0), (5, (5.0, 5.4, 0, 4), 5.6, 7.0));
        assert!(s[4].1 > 7.0 && s[4].1 <= 8.0);
        assert!(sweep(&l[1], None).is_empty());
    }
    #[test]
    fn the_pill_shows_one_line_or_a_note() {
        let l = breaks(file(FILE));
        assert_eq!([verse(&l, 1.0), verse(&l, 10.0), verse(&[], 3.0)], ["♪"; 3]);
        assert_eq!(verse(&l, 5.0), l[1].text);
        // A little early, like in the panel.
        assert_eq!(verse(&l, 19.9), l[3].text);
    }
    #[test]
    fn what_is_kept_shows_the_same() {
        let line = |at: f64, text: &str| Line { at, text: text.into(), ..Default::default() };
        let album = Version { long: 60.0, lines: file(FILE), plain: vec!["Words".into()] };
        let video = Version { long: 90.0, lines: vec![line(1.0, "Only in the video"), line(35.0, "It's a small, made-up line")], plain: vec![] };
        let words = Version { long: 200.0, lines: vec![], plain: vec!["Only words".into()] };
        let all = [album, video, words];
        let mut k = Kept::default().of("Song", "Singer");
        k.add(&all, 90.0, true);
        k.add(&all, 210.0, true);
        k.add(&all, 90.0, true);
        assert_eq!(k.versions.len(), 3);
        let k: Kept = serde_json::from_str(&serde_json::to_string(&k).unwrap()).unwrap();
        for long in [60.0, 90.0, 210.0] {
            assert_eq!(choose(&k.versions, long), choose(&all, long), "{long}");
        }
        assert_eq!(choose(&k.versions, 400.0), Lyrics::Unknown);
        // Another song under the same name, or a file somebody has changed.
        assert!(k.clone().of("Song", "Somebody else").versions.is_empty());
        let mut bad = k;
        bad.versions.iter_mut().flat_map(|v| &mut v.lines).for_each(|l| l.text = "é".into());
        assert!(bad.of("Song", "Singer").versions.iter().all(|v| !v.by_word()));
        assert_ne!(Kept::file("a", "bc"), Kept::file("ab", "c"));
        assert_eq!(Kept::file("", ""), "af63bd4c8601b7df.json");
    }
    #[test]
    fn a_long_break_is_a_line_of_its_own() {
        let l = breaks(file(FILE));
        // Before the first line, and after the first one has ended. Nobody knows when the second one does.
        assert_eq!(l.iter().map(|l| (l.at, l.text.is_empty())).collect::<Vec<_>>(), [(0.0, true), (5.0, false), (8.0, true), (20.0, false), (21.0, false)]);
        let (dots, s) = pause(&l[2], Some(20.0)).unwrap();
        assert_eq!((s.len(), s[0].0, s[2].1), (3, 8.0, 20.0));
        assert!(s.iter().all(|x| &dots[x.2..x.3] == "•"));
        assert_eq!((pause(&l[2], Some(9.0)), pause(&l[2], None)), (None, None));
    }
    #[test]
    fn a_video_gets_the_words_of_the_album() {
        let album = Version { long: 60.0, lines: file(FILE), plain: vec![] };
        let line = |at: f64, text: &str| Line { at, text: text.into(), ..Default::default() };
        let video = Version { long: 90.0, lines: vec![line(1.0, "Only in the video"), line(35.0, "it’s a SMALL made-up line"), line(50.0, "\"No\" words")], plain: vec![] };
        let short = Version { lines: vec![line(35.0, "It's a small, made-up line"), line(36.0, "Next")], ..video.clone() };
        let Lyrics::Timed(l) = choose(&[album.clone(), video.clone()], 90.0) else { panic!() };
        let l = l.iter().find(|l| l.at == 35.0).unwrap();
        assert_eq!((l.words.len(), l.words[0].at, l.words[4].at, l.end), (5, 35.0, 37.0, Some(38.0)));
        assert_eq!(&l.text[l.words[2].from..l.words[2].to], "SMALL");
        // Its lines may be broken elsewhere.
        let split = Version { lines: vec![line(35.0, "It's a small,"), line(35.95, "made-up line"), line(50.0, "\"No\" words")], ..video.clone() };
        let Lyrics::Timed(l) = choose(&[album.clone(), split], 90.0) else { panic!() };
        let times: Vec<Vec<f64>> = l.iter().filter(|l| !l.words.is_empty()).map(|l| l.words.iter().map(|w| (w.at * 100.0).round() / 100.0).collect()).collect();
        assert_eq!(times, [vec![35.0, 35.4, 35.6], vec![36.0, 37.0]]);
        // One word is another one: it gets its time from those around it.
        let other = Version { lines: vec![line(35.0, "It's a tiny, made-up line")], ..video.clone() };
        let Lyrics::Timed(l) = choose(&[album.clone(), other], 90.0) else { panic!() };
        assert_eq!(l.last().unwrap().words.iter().map(|w| (w.at * 100.0).round() / 100.0).collect::<Vec<_>>(), [35.0, 35.4, 35.7, 36.0, 37.0]);
        // Sung much faster there, so those times would be wrong.
        let Lyrics::Timed(l) = choose(&[album.clone(), short], 90.0) else { panic!() };
        assert!(l.iter().all(|l| l.words.is_empty()));
        // One with words is worth more than one that is a second closer.
        let near = Version { long: 61.0, ..video };
        assert!(matches!(choose(&[near, album], 61.0), Lyrics::Timed(l) if l.iter().any(|l| !l.words.is_empty())));
    }
}
