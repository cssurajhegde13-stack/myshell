//! What was typed to be run: a program with what comes after it, a file, a folder or a web page.

/// The thing itself and the words for it. `there` says whether something lies at a path.
pub fn command(text: &str, there: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix('"') {
        let (a, b) = rest.split_once('"').unwrap_or((rest, ""));
        return (!a.trim().is_empty()).then(|| (a.trim().into(), b.trim().into()));
    }
    // A path may have spaces in it, with or without words after it: the longest that is there.
    let mut end = t.len();
    while end > 0 && t.contains('\\') {
        if there(&t[..end]) {
            return Some((t[..end].into(), t[end..].trim().into()));
        }
        end = t[..end].trim_end().rfind(' ').unwrap_or(0);
    }
    let (a, b) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
    (!a.is_empty()).then(|| (a.into(), b.trim().into()))
}

#[cfg(test)]
mod tests {
    use super::command;

    #[test]
    fn all_kinds() {
        let there = |p: &str| matches!(p, r"C:\Program Files\Tool\tool.exe" | r"C:\My Things");
        let is = |t: &str, a: &str, b: &str| assert_eq!(command(t, there), Some((a.into(), b.into())), "{t}");
        is(" notepad ", "notepad", "");
        is("ping example.com -n 1", "ping", "example.com -n 1");
        is(r"C:\Program Files\Tool\tool.exe /quiet now", r"C:\Program Files\Tool\tool.exe", "/quiet now");
        is(r"C:\My Things", r"C:\My Things", "");
        is(r#""C:\Program Files\Tool\tool.exe" /a "b c""#, r"C:\Program Files\Tool\tool.exe", r#"/a "b c""#);
        is(r"C:\not there\x.exe", r"C:\not", r"there\x.exe");
        is("https://example.com", "https://example.com", "");
        is(r#""open"#, "open", "");
        assert!(command("  ", there).is_none() && command("\"\"", there).is_none());
    }
}
