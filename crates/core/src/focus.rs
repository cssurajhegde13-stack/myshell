//! What is put away while the user wants to focus: apps by their name, web pages by the title of the window.

/// To begin with.
pub const USUAL: [&str; 6] = ["YouTube", "Instagram", "Facebook", "Reddit", "Netflix", "TikTok"];
pub const MOST: usize = 30;

const BROWSERS: [&str; 11] = ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe", "zen.exe", "librewolf.exe", "chromium.exe", "comet.exe"];

/// Does the word stand in it as a word of its own?
fn has(text: &str, word: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    text.match_indices(word).any(|(i, w)| edge(text[..i].chars().next_back()) && edge(text[i + w.len()..].chars().next()))
}
/// The word on the list that this window is about. Only a browser is judged by its title: a document may well be
/// called like a web page.
pub fn distracts<'a>(list: &'a [String], app: &str, exe: &str, title: &str) -> Option<&'a str> {
    let exe = exe.rsplit('\\').next().unwrap_or(exe).to_lowercase();
    let (app, title) = (app.to_lowercase(), title.to_lowercase());
    let web = BROWSERS.contains(&exe.as_str());
    list.iter().map(String::as_str).find(|w| {
        let w = w.trim().to_lowercase();
        !w.is_empty() && (has(&app, &w) || web && has(&title, &w))
    })
}
/// A word for the list the way it can stand in a title: `https://www.youtube.com/x` → `youtube`.
pub fn word(text: &str) -> Option<String> {
    let t = text.trim();
    let bare = t.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    let page = bare.len() < t.len() || !bare.contains(' ') && bare.contains('.');
    let w = if page { bare.split(['/', '?', '#']).next()?.split('.').next()? } else { t };
    let w: String = w.chars().filter(|c| !c.is_control()).take(40).collect();
    (w.chars().any(char::is_alphanumeric)).then_some(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn apps_by_name_and_pages_by_title() {
        let list: Vec<String> = ["YouTube", "WhatsApp", " "].map(String::from).into();
        let d = |app: &str, exe: &str, title: &str| distracts(&list, app, exe, title);
        assert_eq!(d("Google Chrome", r"C:\x\chrome.exe", "(3) Cats - YouTube - Google Chrome"), Some("YouTube"));
        assert_eq!(d("Google Chrome", r"C:\x\chrome.exe", "Youtuber salaries - Google Chrome"), None);
        assert_eq!(d("Word", r"C:\x\winword.exe", "YouTube script - Word"), None);
        assert_eq!(d("WhatsApp", r"C:\x\WhatsApp.exe", "WhatsApp"), Some("WhatsApp"));
        assert_eq!(d("Notepad", "notepad.exe", ""), None);
    }
    #[test]
    fn words_for_the_list() {
        let w = |t: &str| word(t);
        assert_eq!(w("https://www.youtube.com/watch?v=1").as_deref(), Some("youtube"));
        assert_eq!(w("reddit.com").as_deref(), Some("reddit"));
        assert_eq!(w(" Clash of Clans ").as_deref(), Some("Clash of Clans"));
        assert_eq!((w(""), w("  "), w("...")), (None, None, None));
    }
}
