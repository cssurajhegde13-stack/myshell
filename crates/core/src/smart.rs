//! Questions in plain words: what somebody wants to know, before anything is looked up.

#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// What time it is at a place; empty for here.
    Time(String),
    /// The weather at a place; empty for here.
    Weather(String),
    /// Today's date.
    Date,
    /// Something to work out, in the words the calculator knows.
    Sum(String),
    /// Something else that somebody asks. Others have to know.
    Question,
    /// No question at all: a name, most likely.
    Words,
}

const POLITE: [&str; 13] = ["hey ", "hi ", "ok ", "please ", "can you ", "could you ", "tell me ", "show me ", "give me ", "do you know ", "i want to know ", "claude ", "so "];
const ASKS: [&str; 24] = [
    "what", "whats", "what's", "who", "whos", "who's", "whom", "whose", "when", "where", "wheres", "where's", "why", "how", "which", "is", "are", "was", "were", "does", "did", "can", "should", "will",
];
const WHAT: [&str; 11] = ["what is ", "what's ", "whats ", "what are ", "what does ", "how much is ", "how much ", "how many ", "calculate ", "compute ", "solve "];
const NOW: [&str; 7] = ["right now", "currently", "at the moment", "now", "today", "please", "like"];

/// Small letters, single spaces, nothing at the end that only says that it was a question.
fn tidy(q: &str) -> String {
    let q = q.to_lowercase().replace('’', "'");
    let mut s = q.split_whitespace().collect::<Vec<_>>().join(" ");
    s.truncate(s.trim_end_matches(['?', '!', '=', ' ', '.']).len());
    while let Some(rest) = POLITE.iter().find_map(|p| s.strip_prefix(p)) {
        s = rest.to_string();
    }
    s
}
fn after<'a>(s: &'a str, starts: &[&str]) -> Option<&'a str> {
    // Whole words only: `timer` does not begin with `time`.
    starts.iter().find_map(|p| s.strip_prefix(p).filter(|r| r.is_empty() || r.starts_with(' '))).map(str::trim)
}
fn without_now(s: &str) -> &str {
    let mut s = s.trim();
    while let Some(r) = NOW.iter().find_map(|n| s.strip_suffix(n).filter(|r| r.is_empty() || r.ends_with(' ')).or_else(|| s.strip_prefix(n).filter(|r| r.is_empty() || r.starts_with(' ')))) {
        s = r.trim();
    }
    s
}
/// `in istanbul` → `istanbul`. `None` when something else is said there.
fn place(rest: &str) -> Option<String> {
    let rest = without_now(rest);
    if rest.is_empty() {
        return Some(String::new());
    }
    let p = after(rest, &["in", "at", "for", "of", "over in"])?;
    let p = without_now(p.strip_prefix("the ").unwrap_or(p));
    (!p.is_empty() && !p.chars().any(|c| c.is_ascii_digit())).then(|| if p == "here" { String::new() } else { p.to_string() })
}

pub fn read(q: &str) -> Wish {
    let s = tidy(q);
    let bare = after(&s, &["what is", "what's", "whats", "how is", "how's", "hows"]).unwrap_or(&s);
    let bare = bare.strip_prefix("the ").unwrap_or(bare);
    let bare = bare.strip_prefix("current ").unwrap_or(bare);
    if ["date", "today's date", "todays date", "date today", "today", "day today", "day is it", "day is today", "date is it"].contains(&without_date(bare)) && (bare != "today" || bare != s) {
        return Wish::Date;
    }
    if let Some(p) = after(bare, &["what time is it", "time is it", "local time", "time"]).and_then(place) {
        return Wish::Time(p);
    }
    if let Some(p) = after(bare, &["weather", "temperature", "forecast"]).and_then(place) {
        return Wish::Weather(p);
    }
    // The other way round, but only for what is a city for sure: `screen time` is none.
    for (word, wish) in [(" time", Wish::Time as fn(String) -> Wish), (" weather", Wish::Weather), (" temperature", Wish::Weather)] {
        if let Some(p) = without_now(bare).strip_suffix(word).filter(|p| crate::zones::near(p).is_some()) {
            return wish(p.to_string());
        }
    }
    if let Some(x) = sum(&s) {
        return Wish::Sum(x);
    }
    let first = s.split(' ').next().unwrap_or("");
    let several = s.contains(' ');
    if several && (q.trim_end().ends_with('?') || ASKS.contains(&first)) {
        return Wish::Question;
    }
    Wish::Words
}
fn without_date(s: &str) -> &str {
    s.trim_start_matches("what ").trim_start_matches("which ")
}

/// Is this fit to be sent to a search on the internet without being asked? Not what may be a password, a number
/// of somebody, an address or the place of a file.
pub fn may_leave(q: &str) -> bool {
    let digits = q.chars().filter(char::is_ascii_digit).count();
    let odd = |w: &str| w.chars().count() >= 8 && w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(char::is_alphabetic);
    q.trim().chars().count() >= 3 && digits < 6 && !q.contains(['@', '\\', '/', ':']) && !q.split_whitespace().any(odd)
}

/// Words of a sum as signs. Only when there is a number in it.
fn sum(s: &str) -> Option<String> {
    if !s.chars().any(|c| c.is_ascii_digit()) {
        return how_many(s);
    }
    let asked = WHAT.iter().find_map(|w| s.strip_prefix(w));
    if let Some(x) = how_many(s) {
        return Some(x);
    }
    let mut x = format!(" {} ", asked.unwrap_or(s));
    for (word, sign) in [
        (" multiplied by ", " * "),
        (" divided by ", " / "),
        (" to the power of ", " ^ "),
        (" percent of ", "% of "),
        (" per cent of ", "% of "),
        (" percent ", "% "),
        (" plus ", " + "),
        (" minus ", " - "),
        (" times ", " * "),
        (" over ", " / "),
        (" squared ", "^2 "),
        (" cubed ", "^3 "),
    ] {
        x = x.replace(word, sign);
    }
    for root in [" the square root of ", " square root of ", " root of ", " sqrt of "] {
        if let Some((before, rest)) = x.split_once(root) {
            let (n, more) = rest.split_once(' ').unwrap_or((rest, ""));
            x = format!("{before} sqrt({n}) {more}");
        }
    }
    // `2 x 3` and `2 into 3`, but not `2 xl` or `5 usd into eur`.
    let words: Vec<&str> = x.split_whitespace().collect();
    let digit = |w: Option<&&str>| w.is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit() || c == '('));
    let ends = |w: &str| w.ends_with(|c: char| c.is_ascii_digit() || c == ')');
    let words: Vec<String> = words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if matches!(*w, "x" | "into") && i > 0 && ends(words[i - 1]) && digit(words.get(i + 1)) {
                "*".to_string()
            } else {
                // `2x3`
                let c: Vec<char> = w.chars().collect();
                (0..c.len()).map(|k| if c[k] == 'x' && k > 0 && c[k - 1].is_ascii_digit() && c.get(k + 1).is_some_and(char::is_ascii_digit) && !w.starts_with("0x") { '*' } else { c[k] }).collect()
            }
        })
        .collect();
    let x = words.join(" ");
    (asked.is_some() || x != s).then_some(x)
}
/// `how many cm in 5 feet` → `5 feet in cm`, `how many grams are in a pound` → `1 pound in grams`.
fn how_many(s: &str) -> Option<String> {
    let rest = s.strip_prefix("how many ")?;
    let (unit, of) = [" are there in ", " are in ", " is in ", " in ", " is "].iter().find_map(|m| rest.split_once(m))?;
    let of = of
        .strip_prefix("an ")
        .or_else(|| of.strip_prefix("a "))
        .or_else(|| of.strip_prefix("one "))
        .map_or_else(|| if of.starts_with(|c: char| c.is_ascii_digit()) { of.to_string() } else { format!("1 {of}") }, |o| format!("1 {o}"));
    (!unit.contains(' ')).then(|| format!("{of} in {unit}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks_for_the_time() {
        let t = |p: &str| Wish::Time(p.into());
        for q in [
            "what is the time in istambul",
            "What's the time in Istambul?",
            "time in istambul",
            "what time is it in istambul right now?",
            "current time in istambul",
            "tell me the time in istambul please",
        ] {
            assert_eq!(read(q), t("istambul"), "{q}");
        }
        assert_eq!(read("istambul time"), t("istambul"));
        for q in ["what time is it", "time", "what is the time now?"] {
            assert_eq!(read(q), t(""), "{q}");
        }
        for q in ["timer 10", "screen time", "time machine", "times", "time tracker 2"] {
            assert!(!matches!(read(q), Wish::Time(_)), "{q}");
        }
    }
    #[test]
    fn asks_for_the_weather_and_the_date() {
        assert_eq!(read("weather in new york today"), Wish::Weather("new york".into()));
        assert_eq!(read("what's the weather like in Goa?"), Wish::Weather("goa".into()));
        assert_eq!(read("what is the temperature"), Wish::Weather(String::new()));
        for q in ["what is the date today", "what day is it?", "today's date", "what is today"] {
            assert_eq!(read(q), Wish::Date, "{q}");
        }
        assert_eq!(read("today"), Wish::Words);
    }
    #[test]
    fn sums_in_words() {
        let works = |q: &str| match read(q) {
            Wish::Sum(x) => crate::calc::eval(&x, false),
            _ => None,
        };
        for (q, v) in [
            ("what is 2*2", 4.0),
            ("what is 2 x 2?", 4.0),
            ("2x3", 6.0),
            ("2 into 5", 10.0),
            ("how much is 12 plus 30", 42.0),
            ("what is 15 percent of 200", 30.0),
            ("100 divided by 8", 12.5),
            ("what is the square root of 81", 9.0),
            ("5 squared", 25.0),
            ("2 to the power of 10", 1024.0),
        ] {
            assert_eq!(works(q), Some(v), "{q}: {:?}", read(q));
        }
        assert_eq!(read("how many cm in 5 feet"), Wish::Sum("5 feet in cm".into()));
        assert_eq!(read("how many grams are in a pound?"), Wish::Sum("1 pound in grams".into()));
        assert_eq!(read("what is 5 usd in inr"), Wish::Sum("5 usd in inr".into()));
    }
    #[test]
    fn some_things_stay_here() {
        for q in ["hunter2hunter2", "me@example.com", r"C:\x", "4111 1111 1111", "ab"] {
            assert!(!may_leave(q), "{q}");
        }
        assert!(may_leave("who won in 2018?") && may_leave("eiffel tower"));
    }
    #[test]
    fn tells_a_question_from_a_name() {
        for q in ["who is the president of france", "capital of france?", "why is the sky blue", "how tall is the eiffel tower"] {
            assert_eq!(read(q), Wish::Question, "{q}");
        }
        for q in ["notepad", "invoice march", "whatsapp", "is", "report 2024", ""] {
            assert_eq!(read(q), Wish::Words, "{q}");
        }
    }
}
