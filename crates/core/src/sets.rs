//! Workspaces: named sets of apps and web pages that open together, each window in its place.
use crate::workspace::Spot;
use serde::{Deserialize, Serialize};

/// As many as there are keys for them.
pub const MOST: usize = 9;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub name: String,
    /// Front to back.
    pub spots: Vec<Spot>,
    /// Opened together in a window of their own.
    pub pages: Vec<String>,
    /// No notifications while it is the one in use.
    pub quiet: bool,
    /// Everything else is put away.
    pub alone: bool,
    /// It has a button next to the apps.
    pub bar: bool,
}

/// The address of a web page the way a browser wants it; nothing if it is not one.
pub fn page(text: &str) -> Option<String> {
    let t = text.trim();
    let bare = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://"));
    let host = bare.unwrap_or(t).split(['/', '?', '#']).next().unwrap_or("");
    let name = host.split(':').next().unwrap_or("");
    let good = name == "localhost" || name.contains('.') && !name.starts_with('.') && !name.ends_with('.');
    // It goes onto a command line, so nothing that could end the address early.
    if !good || t.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '^' | '`')) || bare.is_none() && t.contains("://") || name.contains(['@', '%']) {
        return None;
    }
    Some(if bare.is_some() { t.into() } else { format!("https://{t}") })
}

/// What a page is called in a list.
pub fn short(page: &str) -> &str {
    let p = page.trim_start_matches("https://").trim_start_matches("http://");
    p.strip_prefix("www.").unwrap_or(p).trim_end_matches('/')
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    /// Windows that are there already, and where they belong.
    pub go: Vec<(isize, Spot)>,
    /// What has to be started.
    pub start: Vec<Spot>,
    /// Windows that are not part of it.
    pub rest: Vec<isize>,
}

/// `open`: the windows there are and their apps, front to back. `browser`: the app that opens the pages.
pub fn plan(set: &Set, open: &[(isize, &str)], browser: Option<&str>) -> Plan {
    let mut out = Plan::default();
    let mut free: Vec<(isize, &str)> = open.to_vec();
    // The pages want a window of their own, and it gets the first place of the browser.
    let mut pages = !set.pages.is_empty();
    for s in &set.spots {
        if pages && browser == Some(s.app.as_str()) {
            pages = false;
            out.start.push(s.clone());
            continue;
        }
        match free.iter().position(|w| w.1 == s.app) {
            Some(i) => out.go.push((free.remove(i).0, s.clone())),
            None => out.start.push(s.clone()),
        }
    }
    out.rest = free.into_iter().map(|w| w.0).collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Shape;

    fn spot(app: &str, x: i32) -> Spot {
        Spot { app: app.into(), place: [x, 0, x + 100, 100], shape: Shape::Normal }
    }
    #[test]
    fn addresses() {
        assert_eq!(page(" github.com/a?b=1 ").as_deref(), Some("https://github.com/a?b=1"));
        assert_eq!(page("http://localhost:3000").as_deref(), Some("http://localhost:3000"));
        for bad in ["", "hello", "file:///c:/x", "javascript:alert(1)", "a.b\" --flag", "two words.com", "ftp://a.b", "https://", ".com", r"c:\a.exe", "https://a.b@c.d/"] {
            assert_eq!(page(bad), None, "{bad}");
        }
        assert_eq!(short("https://www.youtube.com/"), "youtube.com");
    }
    #[test]
    fn what_is_open_goes_to_its_place_and_the_rest_starts() {
        let set = Set { spots: vec![spot("word", 1), spot("web", 2), spot("word", 3), spot("mail", 4)], ..Default::default() };
        let open = [(10, "word"), (11, "game"), (12, "web")];
        let p = plan(&set, &open, Some("web"));
        assert_eq!(p.go, [(10, spot("word", 1)), (12, spot("web", 2))]);
        assert_eq!(p.start, [spot("word", 3), spot("mail", 4)]);
        assert_eq!(p.rest, [11]);
        // With pages the browser opens another window, even when it runs.
        let p = plan(&Set { pages: vec!["https://a.b".into()], ..set }, &open, Some("web"));
        assert_eq!(p.start, [spot("web", 2), spot("word", 3), spot("mail", 4)]);
        assert_eq!(p.rest, [11, 12]);
    }
    #[test]
    fn older_files_are_understood() {
        let s: Vec<Set> = serde_json::from_str(r#"[{"name":"Work"}]"#).unwrap();
        assert_eq!(s, [Set { name: "Work".into(), ..Default::default() }]);
    }
}
