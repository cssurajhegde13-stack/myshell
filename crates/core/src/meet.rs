//! Finding the address of an online meeting in what a calendar says about it.

/// Whose addresses these are, and what has to follow for it to be a meeting and not the front page.
const PLACES: &[(&str, &str, &[&str])] = &[
    ("Google Meet", "meet.google.com", &["/"]),
    ("Zoom", "zoom.us", &["/j/", "/my/", "/w/", "/s/"]),
    ("Zoom", "zoom.com", &["/j/", "/my/", "/w/", "/s/"]),
    ("Teams", "teams.microsoft.com", &["/l/meetup-join", "/meet", "/v2"]),
    ("Teams", "teams.live.com", &["/meet"]),
    ("Webex", "webex.com", &["/meet", "/join", "/wbxmjs", "/j.php", "/"]),
    ("Whereby", "whereby.com", &["/"]),
    ("Jitsi", "meet.jit.si", &["/"]),
    ("GoTo", "meet.goto.com", &["/"]),
    ("GoTo", "gotomeeting.com", &["/join", "/"]),
    ("Slack", "app.slack.com", &["/huddle"]),
    ("Discord", "discord.gg", &["/"]),
    ("Zoho", "meeting.zoho.com", &["/"]),
    ("Zoho", "meeting.zoho.in", &["/"]),
];

fn place(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    // `https://zoom.us@evil.example/j/1` belongs to somebody else.
    if host.contains(['@', ':', '%', '\\']) {
        return None;
    }
    let host = host.to_ascii_lowercase();
    PLACES.iter().find(|p| (host == p.1 || host.strip_suffix(p.1).is_some_and(|h| h.ends_with('.'))) && p.2.iter().any(|s| path.starts_with(s) && path.len() > 1)).map(|p| p.0)
}
/// The first address of a meeting in a text, which may be a web page.
pub fn find(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(i) = rest.find("https://") {
        rest = &rest[i..];
        let end = rest.find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\'' | '`' | '\\' | '^' | '|' | '{' | '}')).unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(['.', ',', ';', ')', ']', '!']).replace("&amp;", "&");
        if url.len() < 2000 && place(&url).is_some() {
            return Some(url);
        }
        rest = &rest["https://".len()..];
    }
    None
}
/// Whose meeting it is.
pub fn name(url: &str) -> &'static str {
    place(url).unwrap_or("Meeting")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meetings_are_found_in_all_kinds_of_text() {
        assert_eq!(find("Join: https://meet.google.com/abc-defg-hij.").as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        assert_eq!(find(r#"<a href="https://us02web.zoom.us/j/123?pwd=a&amp;x=1">x</a>"#).as_deref(), Some("https://us02web.zoom.us/j/123?pwd=a&x=1"));
        assert_eq!(
            find("See https://example.com/a and <https://teams.microsoft.com/l/meetup-join/19%3a/0?context=%7b%7d>").as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/19%3a/0?context=%7b%7d")
        );
        assert_eq!(name("https://us02web.zoom.us/j/123"), "Zoom");
    }
    #[test]
    fn nothing_else_is() {
        for t in [
            "",
            "Room 5",
            "http://meet.google.com/abc",
            "https://zoom.us/",
            "https://zoom.us/pricing",
            "https://zoom.us@evil.example/j/1",
            "https://evilzoom.us/j/1",
            "https://meet.google.com.evil.example/x",
            "https://meet.google.com",
            "https://",
        ] {
            assert_eq!(find(t), None, "{t}");
        }
    }
}
