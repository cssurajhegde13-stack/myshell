//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Where releases come from. Those of Smooth are not looked at: one of them would take the place of this program.
pub const REPO: &str = "cssurajhegde13-stack/myshell";
/// What stands in front of the version in the name of a tag.
const TAG: &str = "myshell-";
/// The file of a release with the program and its library.
const FILE: &str = "MyShell.zip";
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);
impl Version {
    /// `0.2.0`, also with a `v` in front. A beta has more after that and is not for everybody, so it is none.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
        let v = Version(n.next()??, n.next()??, n.next()??);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What a change is. The page of a release has a heading for each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Better,
    Fixed,
    Gone,
}
impl Kind {
    pub const ALL: [Kind; 4] = [Kind::New, Kind::Better, Kind::Fixed, Kind::Gone];
    /// The heading, as it is written on the page and shown in the panel.
    pub fn name(self) -> &'static str {
        match self {
            Kind::New => "New",
            Kind::Better => "Improved",
            Kind::Fixed => "Fixed",
            Kind::Gone => "Removed",
        }
    }
    fn of(head: &str) -> Option<Kind> {
        Some(match head.to_lowercase().as_str() {
            "new" | "added" | "highlights" => Kind::New,
            "improved" | "better" | "changed" => Kind::Better,
            "fixed" | "fixes" => Kind::Fixed,
            "removed" => Kind::Gone,
            _ => return None,
        })
    }
}
/// The heading above the few words about a version as a whole.
const SHORT: &str = "in short";

/// What is different, in the order of `Kind::ALL`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    /// What the version is about, in a sentence or two.
    pub about: String,
    pub changes: Vec<(Kind, Vec<String>)>,
}
impl Notes {
    fn add(&mut self, kind: Kind, items: Vec<String>) {
        if items.is_empty() {
            return;
        }
        match self.changes.iter_mut().find(|c| c.0 == kind) {
            Some(c) => c.1.extend(items),
            None => self.changes.push((kind, items)),
        }
        self.changes.sort_by_key(|c| c.0 as u8);
    }
    /// `2 new · 1 fixed`.
    pub fn count(&self) -> String {
        self.changes.iter().map(|(k, v)| format!("{} {}", v.len(), k.name().to_lowercase())).collect::<Vec<_>>().join(" · ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    /// For somebody who has missed a few versions, the changes of all of them.
    pub notes: Notes,
    /// How many versions the notes are about.
    pub versions: usize,
    /// Where the file can be fetched.
    pub url: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

/// The answer of `/repos/…/releases`: the newest one that is not older than this program, with everything that has changed since then.
pub fn read(json: &str, own: Version) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut all: Vec<Release> = v.as_array()?.iter().filter_map(one).filter(|r| r.version >= own).collect();
    all.sort_by_key(|r| std::cmp::Reverse(r.version));
    all.dedup_by_key(|r| r.version);
    // What is running already is only worth telling when there is nothing newer.
    if all.first()?.version > own {
        all.retain(|r| r.version > own);
    }
    let versions = all.len();
    let mut all = all.into_iter();
    let mut newest = all.next()?;
    for r in all {
        r.notes.changes.into_iter().for_each(|(k, v)| newest.notes.add(k, v));
    }
    newest.versions = versions;
    // Nobody reads more than that, and the page has it all.
    newest.notes.changes.iter_mut().for_each(|c| c.1.truncate(40));
    Some(newest)
}
/// A release that lacks anything needed to check the file is none.
fn one(v: &Value) -> Option<Release> {
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let file = v.get("assets")?.as_array()?.iter().find(|a| text(a, "name") == FILE)?;
    let digest = text(file, "digest").to_lowercase();
    let tag = text(v, "tag_name");
    let r = Release {
        version: Version::parse(tag.strip_prefix(TAG)?)?,
        notes: notes(&text(v, "body")),
        versions: 1,
        url: text(file, "browser_download_url"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        page: text(v, "html_url"),
    };
    let ours = r.url == format!("https://github.com/{REPO}/releases/download/{tag}/{FILE}") && r.page.starts_with(&format!("https://github.com/{REPO}/releases/"));
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

/// What the page of a release says about changes. How to install it and the like is left out.
pub fn notes(md: &str) -> Notes {
    enum At {
        Elsewhere,
        Short,
        Changes(Kind, Vec<String>),
    }
    let mut out = Notes::default();
    let mut at = At::Elsewhere;
    // Whether the next line still belongs to the last one.
    let mut on = false;
    let end = |out: &mut Notes, at: At| {
        if let At::Changes(k, v) = at {
            out.add(k, v.into_iter().filter(|t| !t.is_empty()).collect());
        }
    };
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            let head = plain(l.trim_start_matches('#'));
            let next = if head.to_lowercase() == SHORT { At::Short } else { Kind::of(&head).map_or(At::Elsewhere, |k| At::Changes(k, vec![])) };
            end(&mut out, std::mem::replace(&mut at, next));
            on = false;
        } else if let At::Short = at {
            out.about = format!("{} {}", out.about, plain(l)).trim().chars().take(400).collect();
        } else if let At::Changes(_, v) = &mut at {
            if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
                v.push(plain(t));
                on = true;
            } else if let (true, Some(t)) = (on, v.last_mut()) {
                *t = format!("{t} {}", plain(l));
            }
        }
    }
    end(&mut out, at);
    out
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace(['*', '`'], "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
    /// One that did not start and was taken back.
    pub failed: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => Some(News::Failed(f)),
            _ => was.filter(|w| *w < own).map(|_| News::Updated),
        }
    }
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        let new = Version::parse(&self.told).is_none_or(|t| t < v);
        if new {
            self.told = v.to_string();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(version: &str, body: &str) -> Value {
        let page = format!("https://github.com/{REPO}/releases");
        serde_json::json!({
            "tag_name": format!("myshell-{version}"), "draft": false, "prerelease": false, "html_url": format!("{page}/tag/myshell-{version}"), "body": body,
            "assets": [{ "name": "SHA256SUMS.txt", "size": 78 }, {
                "name": "MyShell.zip", "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "browser_download_url": format!("{page}/download/myshell-{version}/MyShell.zip"),
            }],
        })
    }
    const BODY: &str = "Hello!\r\n\r\n## In short\r\n\r\nIt keeps\r\nitself **new**.\r\n\r\n## Fixed\r\n- One\r\n\r\n## New\r\n\r\n**More**\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* *Second*\r\n\r\nThanks!\r\n\r\n## Install\r\n- Not a change\r\n";
    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = entry("0.3.0", BODY);
        change(&mut v);
        read(&Value::from(vec![v]).to_string(), Version(0, 2, 0))
    }
    fn list(v: &[&str]) -> Vec<String> {
        v.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("v0.2.10"), Some(Version(0, 2, 10)));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        for bad in ["", "v", "1.2", "1.2.3.4", "0.3.0-beta", "1.+2.3", "1.2.99999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!(Version::own().to_string(), env!("CARGO_PKG_VERSION"));
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size, r.versions), (Version(0, 3, 0), 3_000_000, 1));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes.about, "It keeps itself new.");
        assert_eq!(r.notes.changes, [(Kind::New, list(&["Updates from the program itself, with notes", "Second"])), (Kind::Fixed, list(&["One"]))]);
        assert_eq!(r.notes.count(), "2 new · 1 fixed");
    }
    /// Whoever skips versions is told about all of them, and about none twice.
    #[test]
    fn several_at_once() {
        let all = Value::from(vec![entry("0.3.0", "## New\n- three"), entry("0.5.0", "## In short\nFive.\n## Removed\n- old\n## New\n- five"), entry("0.4.0", "## In short\nFour.\n## Fixes\n- four")])
            .to_string();
        let r = read(&all, Version(0, 3, 0)).unwrap();
        assert_eq!((r.version, r.versions, r.notes.about.as_str()), (Version(0, 5, 0), 2, "Five."));
        assert_eq!(r.notes.changes, [(Kind::New, list(&["five"])), (Kind::Fixed, list(&["four"])), (Kind::Gone, list(&["old"]))]);
        // The newest one itself, and one that is not published yet.
        assert_eq!(read(&all, Version(0, 5, 0)).map(|r| (r.version, r.versions)), Some((Version(0, 5, 0), 1)));
        assert_eq!(read(&all, Version(0, 6, 0)), None);
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        let from = |url: &'static str| answer(move |v| v["assets"][1]["browser_download_url"] = url.into());
        assert!(from("https://github.com/cssurajhegde13-stack/myshell/releases/download/myshell-0.3.0/MyShell.zip").is_some());
        assert_eq!(from("https://github.com/cssurajhegde13-stack/myshell-2/releases/download/myshell-0.3.0/MyShell.zip"), None);
        assert_eq!(from("https://github.com/cssurajhegde13-stack/myshell/releases/download/myshell-0.2.0/MyShell.zip"), None);
        assert_eq!(from("http://github.com/cssurajhegde13-stack/myshell/releases/download/myshell-0.3.0/MyShell.zip"), None);
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["tag_name"] = "v0.3.0".into()), None);
        assert_eq!(answer(|v| v["assets"][1]["name"] = "MyShell-arm64.zip".into()), None);
        assert_eq!(answer(|v| v["assets"][1]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][1]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][1]["size"] = (1u64 << 40).into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#, Version(0, 2, 0)), None);
        assert_eq!(read("[]", Version(0, 2, 0)), None);
    }
    /// The text of the next release says what it is about, and is not the one of the last.
    #[test]
    fn our_own_text() {
        let md = include_str!("../../../.github/release-notes.md");
        assert!(md.starts_with(&format!("<!-- {} -->", env!("CARGO_PKG_VERSION"))), "the release notes are about another version");
        let n = notes(md);
        assert!(!n.about.is_empty() && !n.changes.is_empty());
    }
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version(0, 3, 0)) && !m.tell(Version(0, 3, 0)) && !m.tell(Version(0, 2, 9)) && m.tell(Version(0, 3, 1)));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        assert_eq!(m.begin(Version(0, 3, 0)), Some(News::Updated));
        assert_eq!(m.begin(Version(0, 3, 0)), None);
        // Back to an old one by hand.
        assert_eq!(m.begin(Version(0, 2, 0)), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version(0, 2, 0)), Some(News::Failed("0.3.1".into())));
        assert_eq!(m.begin(Version(0, 2, 0)), None);
    }
}
