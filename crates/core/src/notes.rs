//! Notes: plain text files in folders. A line that starts with `# ` is a heading, `- ` a point, `- [ ] ` something to tick off.
use crate::edit::TextBox;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    /// The folder it is in; empty for none.
    pub book: String,
    pub file: String,
    pub text: String,
    /// Seconds since 1970, when it was last written.
    pub at: i64,
    /// Different from what is in the file.
    pub changed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Plain,
    /// 1 is the largest.
    Heading(u8),
    Point,
    Check(bool),
}

/// What a line is, and how many characters at its start say so.
pub fn kind(line: &str) -> (Kind, usize) {
    let marks = [("- [ ] ", Kind::Check(false)), ("- [x] ", Kind::Check(true)), ("- [X] ", Kind::Check(true)), ("- ", Kind::Point), ("* ", Kind::Point)];
    let heads = [("# ", Kind::Heading(1)), ("## ", Kind::Heading(2)), ("### ", Kind::Heading(3))];
    marks.into_iter().chain(heads).find(|m| line.starts_with(m.0)).map_or((Kind::Plain, 0), |m| (m.1, m.0.len()))
}

/// One line on the screen. Positions count characters of the whole text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
    /// Characters of the mark at its start.
    pub mark: usize,
    /// How far it is set in.
    pub x: f32,
    /// The line goes on in the next row.
    pub more: bool,
}

/// Break a text into rows. `measure` tells how wide some text of that kind is.
pub fn rows(text: &str, width: f32, measure: &dyn Fn(&str, Kind) -> f32) -> Vec<Row> {
    let mut out = Vec::new();
    let mut at = 0;
    for line in text.split('\n') {
        let c: Vec<char> = line.chars().collect();
        let (kind, mark) = kind(line);
        let part = |a: usize, b: usize| measure(c[a..b].iter().collect::<String>().trim_end(), kind);
        let aside = if matches!(kind, Kind::Point | Kind::Check(_)) { part(0, mark - 1) + measure("- ", kind) - measure("-", kind) } else { 0.0 };
        let mut a = 0;
        loop {
            let x = if a == 0 { 0.0 } else { aside };
            let fits = |b: usize| x + part(a, b) <= width;
            let mut b = c.len();
            if !fits(b) {
                // The longest beginning that fits; at least one character, or it would never end.
                let (mut lo, mut hi) = (a + 1, b);
                while lo + 1 < hi {
                    let mid = (lo + hi) / 2;
                    if fits(mid) {
                        lo = mid
                    } else {
                        hi = mid
                    }
                }
                b = lo;
                if let Some(k) = (a.max(if a == 0 { mark } else { 0 }) + 1..=b).rev().find(|k| c[*k - 1].is_whitespace()) {
                    b = k;
                }
            }
            let more = b < c.len();
            out.push(Row { from: at + a, to: at + b, kind, mark: if a == 0 { mark } else { 0 }, x, more });
            a = b;
            if !more {
                break;
            }
        }
        at += c.len() + 1;
    }
    out
}
/// The row a position is in.
pub fn row_at(rows: &[Row], at: usize) -> usize {
    rows.iter().rposition(|r| r.from <= at).unwrap_or(0)
}
/// A position in a row, from how many of its characters are to the left.
pub fn place_in(r: &Row, n: usize) -> usize {
    (r.from + n).min(if r.more { r.to - 1 } else { r.to })
}

/// Enter: a list goes on, and ends at an empty point.
pub fn enter(t: &mut TextBox) {
    if t.selection().0 != t.selection().1 {
        return t.insert("\n");
    }
    let before = t.before(t.caret);
    let line = before.rsplit('\n').next().unwrap_or("");
    let (kind, mark) = kind(line);
    let next = match kind {
        Kind::Point => "\n- ",
        Kind::Check(_) => "\n- [ ] ",
        _ => "\n",
    };
    if mark > 0 && line.chars().count() == mark && !matches!(kind, Kind::Heading(_)) {
        t.anchor = t.caret - mark;
        return t.insert("");
    }
    t.insert(next);
}
/// Tick the box of the line that starts at `from`, or untick it.
pub fn tick(text: &str, from: usize) -> Option<String> {
    let c: Vec<char> = text.chars().collect();
    let line: String = c.get(from..)?.iter().take_while(|c| **c != '\n').collect();
    let Kind::Check(done) = kind(&line).0 else { return None };
    let mut c = c;
    c[from + 3] = if done { ' ' } else { 'x' };
    Some(c.into_iter().collect())
}
/// Give the line of the caret a box, or take it away.
pub fn boxed(t: &mut TextBox) {
    let from = t.before(t.caret).rfind('\n').map_or(0, |b| t.text[..b].chars().count() + 1);
    let line: String = t.text.chars().skip(from).take_while(|c| *c != '\n').collect();
    let (kind, mark) = kind(&line);
    let caret = t.caret;
    let with = if matches!(kind, Kind::Check(_)) { "" } else { "- [ ] " };
    (t.anchor, t.caret) = (from, from + mark);
    t.insert(with);
    let at = (caret.max(from + mark) - mark + with.len()).min(t.len());
    t.place(at, false);
}

fn bare(line: &str) -> &str {
    line[kind(line).1..].trim()
}
/// The first line that says something.
pub fn title(text: &str) -> Option<&str> {
    text.lines().map(bare).find(|l| !l.is_empty())
}
/// What follows the title.
pub fn preview(text: &str) -> String {
    let rest: Vec<&str> = text.lines().map(bare).filter(|l| !l.is_empty()).skip(1).take(3).collect();
    rest.join(" · ").chars().take(160).collect()
}
/// How many boxes are ticked, and how many there are.
pub fn boxes(text: &str) -> (usize, usize) {
    let all = text.lines().filter_map(|l| if let Kind::Check(d) = kind(l).0 { Some(d) } else { None });
    all.fold((0, 0), |(d, n), x| (d + x as usize, n + 1))
}
/// Every word of what is looked for is somewhere in it.
pub fn matches(n: &Note, query: &str) -> bool {
    let (all, q) = (format!("{} {}", n.book, n.text).to_lowercase(), query.to_lowercase());
    q.split_whitespace().all(|w| all.contains(w))
}
/// A name that Windows takes for a folder.
pub fn folder(name: &str) -> Option<String> {
    let s: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).take(40).collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    let low = s.to_lowercase();
    let stem = low.split('.').next().unwrap_or("");
    let taken = ["con", "prn", "aux", "nul"].contains(&stem) || stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && stem.ends_with(|c: char| c.is_ascii_digit());
    (!s.is_empty() && !taken).then_some(s)
}

/// All notes, the latest first, and the names of the folders. Two levels are looked at, no more.
pub fn load(dir: &Path) -> (Vec<Note>, Vec<String>) {
    let (mut notes, mut books) = (vec![], vec![]);
    let mut read = |dir: &Path, book: &str| -> Vec<String> {
        let mut folders = vec![];
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let (Ok(m), Ok(file)) = (e.metadata(), e.file_name().into_string()) else { continue };
            if m.is_dir() {
                folders.push(file);
            } else if m.len() < 1 << 20 && [".txt", ".md"].iter().any(|x| file.to_lowercase().ends_with(x)) {
                let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                if let Some(text) = crate::store::read(&e.path()) {
                    notes.push(Note { book: book.into(), file, text: text.replace("\r\n", "\n"), at, changed: false });
                }
            }
        }
        folders
    };
    for b in read(dir, "") {
        read(&dir.join(&b), &b);
        books.push(b);
    }
    notes.sort_by(|a, b| b.at.cmp(&a.at).then(b.file.cmp(&a.file)));
    books.sort_by_key(|b| b.to_lowercase());
    (notes, books)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every character is ten wide.
    fn ten(s: &str, _: Kind) -> f32 {
        s.chars().count() as f32 * 10.0
    }
    #[test]
    fn long_lines_are_broken_at_spaces() {
        let t = "one two three\n\nabcdefghijkl";
        let r = rows(t, 80.0, &ten);
        let part = |r: &Row| t.chars().skip(r.from).take(r.to - r.from).collect::<String>();
        assert_eq!(r.iter().map(part).collect::<Vec<_>>(), ["one two ", "three", "", "abcdefgh", "ijkl"]);
        // Every position is in some row, and only one.
        for at in 0..=t.chars().count() {
            let k = row_at(&r, at);
            assert!(r[k].from <= at && at <= r[k].to, "{at}");
        }
        assert_eq!(row_at(&r, 8), 1, "the start of the next row, not the end of this one");
        assert_eq!((place_in(&r[0], 99), place_in(&r[1], 99)), (7, 13));
        // What goes on is set in below the text, not below the box.
        let r = rows("- [ ] some milk", 100.0, &ten);
        assert_eq!((r.len(), r[0].x, r[1].x, r[0].mark), (2, 0.0, 60.0, 6));
        assert_eq!(rows("wide", 1.0, &ten).len(), 4);
        assert_eq!(rows("", 50.0, &ten).len(), 1);
    }
    #[test]
    fn lists_go_on_and_end() {
        let mut t = TextBox { lines: true, ..Default::default() };
        t.insert("- [ ] milk");
        enter(&mut t);
        assert_eq!(t.text, "- [ ] milk\n- [ ] ");
        enter(&mut t);
        assert_eq!((t.text.as_str(), t.caret), ("- [ ] milk\n", 11));
        t.insert("żółw");
        boxed(&mut t);
        assert_eq!((t.text.as_str(), t.caret), ("- [ ] milk\n- [ ] żółw", 21));
        assert_eq!(tick(&t.text, 11).unwrap(), "- [ ] milk\n- [x] żółw");
        assert_eq!(tick(&t.text, 12), None);
        boxed(&mut t);
        assert_eq!((t.text.as_str(), t.caret), ("- [ ] milk\nżółw", 15));
    }
    #[test]
    fn what_a_note_is_called() {
        let t = "\n# Shopping\n- [x] milk\n- [ ] eggs";
        assert_eq!((title(t), preview(t).as_str(), boxes(t)), (Some("Shopping"), "milk · eggs", (1, 2)));
        assert_eq!(title(" \n"), None);
        let n = Note { book: "Home".into(), text: t.into(), ..Default::default() };
        assert!(matches(&n, "home EGGS") && !matches(&n, "bread"));
        assert_eq!(folder(" a/b: c. ").as_deref(), Some("ab c"));
        assert_eq!((folder("..\\"), folder("nul"), folder("COM1")), (None, None, None));
    }
    #[test]
    fn folders_are_read() {
        let d = std::env::temp_dir().join(format!("myshell-notes-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Work/deeper")).unwrap();
        std::fs::write(d.join("a.txt"), "one\r\ntwo").unwrap();
        std::fs::write(d.join("Work/b.md"), "three").unwrap();
        std::fs::write(d.join("Work/c.exe"), "no").unwrap();
        let (n, b) = load(&d);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!((n.len(), b), (2, vec!["Work".to_string()]));
        assert!(n.iter().any(|n| n.text == "one\ntwo") && n.iter().any(|n| n.book == "Work" && n.file == "b.md"));
    }
}
