//! Tidying up copied text before it is pasted.
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tidy {
    Upper,
    Lower,
    Title,
    Sentence,
    Trim,
    OneLine,
    Unique,
    Sort,
}

impl Tidy {
    pub const ALL: [Tidy; 8] = [Tidy::Upper, Tidy::Lower, Tidy::Title, Tidy::Sentence, Tidy::Trim, Tidy::OneLine, Tidy::Unique, Tidy::Sort];

    /// Short, and written the way it writes.
    pub fn label(self) -> &'static str {
        match self {
            Tidy::Upper => "ABC",
            Tidy::Lower => "abc",
            Tidy::Title => "Abc Def",
            Tidy::Sentence => "Abc def",
            Tidy::Trim => "Trim",
            Tidy::OneLine => "One line",
            Tidy::Unique => "No repeats",
            Tidy::Sort => "Sort A–Z",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Tidy::Upper => "All capitals",
            Tidy::Lower => "All small letters",
            Tidy::Title => "Every word with a capital",
            Tidy::Sentence => "Every sentence with a capital",
            Tidy::Trim => "Without extra spaces and empty lines",
            Tidy::OneLine => "All lines joined into one",
            Tidy::Unique => "Lines that come again are left out",
            Tidy::Sort => "Lines in the order of the alphabet",
        }
    }
    pub fn apply(self, text: &str) -> String {
        let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let lines = || text.lines();
        match self {
            Tidy::Upper => text.to_uppercase(),
            Tidy::Lower => text.to_lowercase(),
            Tidy::Title => capitals(text, |before| before.is_none_or(|c| !c.is_alphanumeric() && c != '\'' && c != '’')),
            Tidy::Sentence => sentences(text),
            Tidy::Trim => {
                let mut out: Vec<String> = vec![];
                for l in lines().map(squeeze) {
                    // One empty line parts paragraphs; more of them say nothing.
                    if !(l.is_empty() && out.last().is_none_or(String::is_empty)) {
                        out.push(l);
                    }
                }
                while out.last().is_some_and(String::is_empty) {
                    out.pop();
                }
                out.join(end)
            }
            Tidy::OneLine => squeeze(text),
            Tidy::Unique => {
                let mut seen = HashSet::new();
                lines().filter(|l| l.trim().is_empty() || seen.insert(l.trim_end())).collect::<Vec<_>>().join(end)
            }
            Tidy::Sort => {
                let mut all: Vec<&str> = lines().filter(|l| !l.trim().is_empty()).collect();
                all.sort_by_cached_key(|l| (l.trim().to_lowercase(), l.to_string()));
                all.join(end)
            }
        }
    }
}

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Small letters, but a capital wherever `first` says so of what stands before.
fn capitals(text: &str, first: impl Fn(Option<char>) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before = None;
    for c in text.chars() {
        if first(before) {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
        before = Some(c);
    }
    out
}
fn sentences(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // A dot begins a new sentence only with a space after it: `3.5` and `a.com` go on.
    let (mut begin, mut ended) = (true, false);
    for c in text.chars() {
        if c == '\n' || ended && c.is_whitespace() {
            begin = true;
        }
        ended = matches!(c, '.' | '!' | '?' | '…') || ended && matches!(c, '"' | '”' | ')' | '\'' | '’');
        if begin && c.is_alphanumeric() {
            out.extend(c.to_uppercase());
            begin = false;
        } else {
            out.extend(c.to_lowercase());
        }
    }
    // The one word that is always large.
    let mut fixed = String::with_capacity(out.len());
    let all: Vec<char> = out.chars().collect();
    for (i, c) in all.iter().enumerate() {
        let edge = |x: Option<&char>| x.is_none_or(|x| !x.is_alphanumeric() && *x != '.' && *x != '-');
        let alone = *c == 'i' && edge(i.checked_sub(1).and_then(|k| all.get(k))) && all.get(i + 1).is_none_or(|x| x.is_whitespace() || matches!(x, '\'' | '’' | ',' | '!' | '?'));
        fixed.push(if alone { 'I' } else { *c });
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters() {
        assert_eq!(Tidy::Upper.apply("Straße 5"), "STRASSE 5");
        assert_eq!(Tidy::Lower.apply("LOUD Words"), "loud words");
        assert_eq!(Tidy::Title.apply("don't STOP me-now"), "Don't Stop Me-Now");
        assert_eq!(Tidy::Sentence.apply("HELLO THERE. IT COSTS 3.5 AT A.COM! \"REALLY?\" YES\nNEXT, i'm IN"), "Hello there. It costs 3.5 at a.com! \"Really?\" Yes\nNext, I'm in");
    }
    #[test]
    fn lines() {
        assert_eq!(Tidy::Trim.apply("\n  a   b \n\n\n c\t d\n\n"), "a b\n\nc d");
        assert_eq!(Tidy::OneLine.apply("a\r\n  b\n\nc "), "a b c");
        assert_eq!(Tidy::Unique.apply("b\r\na\r\nb \r\n\r\n\r\nB"), "b\r\na\r\n\r\n\r\nB");
        assert_eq!(Tidy::Sort.apply("pear\nApple\n\nbanana\napple"), "Apple\napple\nbanana\npear");
    }
    #[test]
    fn nothing_stays_nothing() {
        for t in Tidy::ALL {
            assert_eq!(t.apply(""), "", "{t:?}");
        }
    }
}
