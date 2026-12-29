//! What comes back when a search goes on to the internet.
use serde_json::Value;

/// Something an encyclopedia knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Article {
    pub title: String,
    pub text: String,
    pub url: String,
}

/// Where to ask Wikipedia for the articles that fit best, with how each begins.
pub fn wikipedia(q: &str, most: usize) -> String {
    format!(
        "https://en.wikipedia.org/w/api.php?action=query&format=json&generator=search&gsrlimit={most}&prop=extracts%7Cinfo&inprop=url&exintro=1&explaintext=1&exsentences=3&exlimit={most}&gsrsearch={}",
        crate::search::encode(q)
    )
}
pub fn articles(json: &str) -> Vec<Article> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let mut all: Vec<(i64, Article)> = v["query"]["pages"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .filter_map(|p| {
            let s = |k: &str| p[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            let a = Article { title: s("title"), text: readable(&s("extract")), url: s("fullurl") };
            // Pages that only list others say nothing themselves.
            (a.url.starts_with("https://") && !a.text.is_empty() && !a.text.ends_with("may refer to:")).then_some((p["index"].as_i64().unwrap_or(99), a))
        })
        .collect();
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}
/// Without how a name is spoken: `Eiffel Tower ( EYE-fəl; French: [tuʁ ɛfɛl] ) is a tower`.
fn readable(text: &str) -> String {
    let Some(open) = text.find('(').filter(|i| *i < 160) else { return text.into() };
    let mut depth = 0;
    let end = text[open..].char_indices().find(|(_, c)| {
        depth += (*c == '(') as i32 - (*c == ')') as i32;
        depth == 0
    });
    let Some((len, _)) = end else { return text.into() };
    let (before, inner, after) = (&text[..open], &text[open + 1..open + len], &text[open + len + 1..]);
    let inner = inner.trim_matches([' ', ';', ',']);
    if inner.is_empty() || inner.contains(['[', 'ə', 'ˈ']) {
        return format!("{}{after}", before.trim_end());
    }
    format!("{before}({inner}){after}")
}
/// How far the clock of a weather report is ahead of UTC, in seconds.
pub fn offset(json: &str) -> Option<i64> {
    serde_json::from_str::<Value>(json).ok()?["utc_offset_seconds"].as_i64().filter(|s| s.abs() <= 15 * 3600)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn articles_in_the_order_they_fit() {
        let json = r#"{"query":{"pages":{"7":{"index":2,"title":"Paris Hilton","extract":"An  American\nperson.","fullurl":"https://en.wikipedia.org/wiki/Paris_Hilton"},
            "3":{"index":1,"title":"Paris","extract":"Paris is the capital of France.","fullurl":"https://en.wikipedia.org/wiki/Paris"},
            "9":{"index":3,"title":"Paris (disambiguation)","extract":"Paris may refer to:","fullurl":"https://en.wikipedia.org/wiki/P"},
            "8":{"index":4,"title":"Odd","extract":"x","fullurl":"file:///c:/x"}}}}"#;
        let v = articles(json);
        assert_eq!(v.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["Paris", "Paris Hilton"]);
        assert_eq!(v[1].text, "An American person.");
        for x in ["", "{}", "[]", r#"{"query":{"pages":[]}}"#] {
            assert!(articles(x).is_empty());
        }
        assert!(wikipedia("a&b c", 3).ends_with("gsrsearch=a%26b%20c") || wikipedia("a&b c", 3).ends_with("gsrsearch=a%26b+c"));
    }
    #[test]
    fn how_a_name_is_spoken_is_left_out() {
        assert_eq!(readable("The Eiffel Tower ( EYE-fəl; French: [tuʁ ɛfɛl] ) is a tower (tall)."), "The Eiffel Tower is a tower (tall).");
        assert_eq!(readable("Bell ( ; born A (B) Bell; 1847 – 1922) was an inventor"), "Bell (born A (B) Bell; 1847 – 1922) was an inventor");
        for s in ["", "No brackets.", "Never closed (oh", "())"] {
            assert!(readable(s).len() <= s.len());
        }
    }
    #[test]
    fn clocks() {
        assert_eq!(offset(r#"{"utc_offset_seconds":19800}"#), Some(19800));
        assert_eq!((offset("{}"), offset(r#"{"utc_offset_seconds":999999}"#)), (None, None));
    }
}
