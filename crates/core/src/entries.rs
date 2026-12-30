//! The entries of a right-click menu that belongs to another program, and how they travel from there to here.

/// What a picture may measure. Anything larger is not a picture for a menu.
const LARGEST: usize = 64;
/// More than this nobody reads.
const MOST: usize = 400;

/// Already multiplied with their transparency: blue, green, red, alpha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub w: u16,
    pub h: u16,
    pub px: Vec<u8>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// 0 for a line between two groups.
    pub id: u32,
    /// The menu behind it, or 0.
    pub sub: u64,
    pub label: String,
    /// What Windows calls it in all languages, like "copy".
    pub verb: String,
    pub off: bool,
    pub ticked: bool,
    pub icon: Option<Icon>,
}
impl Entry {
    pub fn line(&self) -> bool {
        self.id == 0 && self.sub == 0
    }
}
/// A menu, or one that opens from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    /// Counts up, so an answer to an old menu is recognised.
    pub turn: u32,
    /// The window it belongs to, and where it was called for.
    pub window: u64,
    pub at: (i32, i32),
    /// Which menu of these it is; 0 for the first.
    pub sub: u64,
    /// On something, and not on the empty space between.
    pub things: bool,
    pub all: Vec<Entry>,
}

/// "Open &with\tCtrl+O" the way it is read: "Open with".
pub fn plain(s: &str) -> String {
    let s = s.split('\t').next().unwrap_or_default();
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        // Some languages put the letter in brackets behind the word.
        if c == '(' && it.peek() == Some(&'&') {
            let rest: String = it.clone().take(3).collect();
            if rest.ends_with(')') && rest.chars().count() == 3 {
                it.nth(2);
                continue;
            }
        }
        if c == '&' {
            out.extend(it.next());
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}
/// Fill in what Windows would call the entries of a menu that only has words, as far as these are known. English only:
/// in other languages the entries are there, but without what goes by the name. Returns whether it is about things and
/// not about the empty space between them.
pub fn guess(all: &mut [Entry]) -> bool {
    const KNOWN: [(&str, &str); 25] = [
        ("open", "open"),
        ("open in new tab", "opennewtab"),
        ("open in new window", "opennewwindow"),
        ("open with", "openas"),
        ("edit", "edit"),
        ("run as administrator", "runas"),
        ("cut", "cut"),
        ("copy", "copy"),
        ("paste", "paste"),
        ("rename", "rename"),
        ("delete", "delete"),
        ("properties", "properties"),
        ("copy as path", "copyaspath"),
        ("share", "windows.modernshare"),
        ("pin to quick access", "pintohome"),
        ("unpin from quick access", "unpinfromhome"),
        ("add to favorites", "pintohomefile"),
        ("remove from favorites", "unpinfromhomefile"),
        ("view", "view"),
        ("sort by", "arrange"),
        ("refresh", "refresh"),
        ("new", "new"),
        ("display settings", "display"),
        ("personalize", "personalize"),
        ("undo", "undo"),
    ];
    for e in all.iter_mut().filter(|e| e.verb.is_empty() && !e.line()) {
        let l = e.label.to_lowercase();
        let l = l.trim_end_matches(['.', '…', ' ']);
        if let Some(k) = KNOWN.iter().find(|k| k.0 == l) {
            e.verb = k.1.into();
        }
    }
    !all.iter().any(|e| ["view", "refresh", "arrange"].contains(&e.verb.as_str()))
}
/// No lines at the ends, and never two in a row.
pub fn tidy(all: Vec<Entry>) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for e in all {
        if !e.line() || out.last().is_some_and(|l| !l.line()) {
            out.push(e);
        }
    }
    if out.last().is_some_and(Entry::line) {
        out.pop();
    }
    out
}

/// How a menu is laid out here. Numbers are places in `Sheet::all`, `None` is a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Round buttons at the top.
    pub round: Vec<usize>,
    pub main: Vec<Option<usize>>,
    /// Behind "More options": everything that is in neither.
    pub more: Vec<Option<usize>>,
}
/// What people open the menu for stands in it, in an order that is always the same. The rest is one step away.
pub fn arrange(s: &Sheet) -> Plan {
    let at = |v: &str| s.all.iter().position(|e| e.verb == v);
    let usable = |i: &usize| !s.all[*i].off;
    let mut p = Plan::default();
    if s.things {
        p.round = ["cut", "copy", "paste", "rename", "delete"].into_iter().filter_map(at).filter(usable).collect();
    }
    let mut groups: Vec<Vec<usize>> = if s.things {
        // The first one is what a double click does, whatever it is called.
        let first = s.all.iter().position(|e| !e.line()).filter(|i| !p.round.contains(i));
        let open = first.into_iter().chain(["open", "opennewtab", "opennewwindow", "openas", "edit", "runas"].into_iter().filter_map(at)).collect();
        let keep = ["pintohome", "unpinfromhome", "pintohomefile", "windows.modernshare", "copyaspath"].into_iter().filter_map(at).collect();
        vec![open, keep]
    } else {
        [&["view", "arrange"][..], &["refresh", "undo", "paste"], &["new"], &["display", "personalize"]].map(|g| g.iter().filter_map(|v| at(v)).filter(usable).collect()).into()
    };
    // Programs that bring a menu of their own, like one that packs files.
    groups.push(s.all.iter().enumerate().filter(|(_, e)| e.sub != 0 && e.icon.is_some()).map(|e| e.0).take(3).collect());
    let mut used = p.round.clone();
    for g in groups {
        let mut fresh = vec![];
        for i in g {
            if !used.contains(&i) {
                used.push(i);
                fresh.push(Some(i));
            }
        }
        if fresh.is_empty() {
            continue;
        }
        if !p.main.is_empty() {
            p.main.push(None);
        }
        p.main.extend(fresh);
    }
    let last = at("properties").filter(|i| !used.contains(i));
    used.extend(last);
    p.more = (0..s.all.len()).filter(|i| !used.contains(i)).map(|i| (!s.all[i].line()).then_some(i)).fold(vec![], |mut v, i| {
        if i.is_some() || v.last().is_some_and(Option::is_some) {
            v.push(i);
        }
        v
    });
    if p.more.last() == Some(&None) {
        p.more.pop();
    }
    if let Some(l) = last {
        // The view puts "More options" where this line ends.
        p.main.extend([None, Some(l)]);
    }
    p
}

const MARK: u32 = 0x314d_534d;
struct Pen(Vec<u8>);
impl Pen {
    fn n(&mut self, v: u64, bytes: usize) {
        self.0.extend_from_slice(&v.to_le_bytes()[..bytes]);
    }
    fn s(&mut self, s: &str) {
        let mut n = s.len().min(400);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        self.n(n as u64, 2);
        self.0.extend_from_slice(&s.as_bytes()[..n]);
    }
}
struct Eye<'a>(&'a [u8]);
impl<'a> Eye<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn n(&mut self, bytes: usize) -> Option<u64> {
        let mut b = [0; 8];
        b[..bytes].copy_from_slice(self.take(bytes)?);
        Some(u64::from_le_bytes(b))
    }
    fn s(&mut self) -> Option<String> {
        let n = self.n(2)? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}
pub fn write(s: &Sheet) -> Vec<u8> {
    let mut p = Pen(vec![]);
    p.n(MARK as u64, 4);
    p.n(s.turn as u64, 4);
    p.n(s.window, 8);
    p.n(s.at.0 as u32 as u64, 4);
    p.n(s.at.1 as u32 as u64, 4);
    p.n(s.sub, 8);
    p.n(s.things as u64, 1);
    let all = &s.all[..s.all.len().min(MOST)];
    p.n(all.len() as u64, 2);
    for e in all {
        p.n(e.id as u64, 4);
        p.n(e.sub, 8);
        p.s(&e.label);
        p.s(&e.verb);
        p.n(e.off as u64 | (e.ticked as u64) << 1, 1);
        let i = e.icon.as_ref().filter(|i| fits(i));
        p.n(i.map_or(0, |i| i.w as u64), 2);
        if let Some(i) = i {
            p.n(i.h as u64, 2);
            p.0.extend_from_slice(&i.px);
        }
    }
    p.0
}
fn fits(i: &Icon) -> bool {
    let (w, h) = (i.w as usize, i.h as usize);
    w > 0 && h > 0 && w <= LARGEST && h <= LARGEST && i.px.len() == w * h * 4
}
/// `None` if it is anything else.
pub fn read(b: &[u8]) -> Option<Sheet> {
    let mut e = Eye(b);
    if e.n(4)? != MARK as u64 {
        return None;
    }
    let mut s = Sheet { turn: e.n(4)? as u32, window: e.n(8)?, at: (e.n(4)? as u32 as i32, e.n(4)? as u32 as i32), sub: e.n(8)?, things: e.n(1)? != 0, all: vec![] };
    for _ in 0..(e.n(2)? as usize).min(MOST) {
        let mut x = Entry { id: e.n(4)? as u32, sub: e.n(8)?, label: e.s()?, verb: e.s()?, ..Default::default() };
        let f = e.n(1)?;
        (x.off, x.ticked) = (f & 1 != 0, f & 2 != 0);
        let w = e.n(2)? as u16;
        if w > 0 {
            let h = e.n(2)? as u16;
            if w as usize > LARGEST || h as usize > LARGEST {
                return None;
            }
            let i = Icon { w, h, px: e.take(w as usize * h as usize * 4)?.to_vec() };
            x.icon = fits(&i).then_some(i);
        }
        s.all.push(x);
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_menu_with_words_only_gets_its_names() {
        let e = |l: &str| Entry { id: 7, label: l.into(), ..Default::default() };
        let mut a = [e("Open with..."), Entry::default(), e("Copy"), Entry { verb: "mine".into(), ..e("Delete") }, e("Go To")];
        assert!(guess(&mut a));
        assert_eq!(a.iter().map(|e| e.verb.as_str()).collect::<Vec<_>>(), ["openas", "", "copy", "mine", ""]);
        // The empty space of a folder can be looked at in other ways, a thing cannot.
        assert!(!guess(&mut [e("Sort by"), e("Paste")]));
    }
    fn e(id: u32, label: &str) -> Entry {
        Entry { id, label: label.into(), ..Default::default() }
    }
    #[test]
    fn labels_lose_their_marks() {
        for (a, b) in [("Open &with", "Open with"), ("&Copy\tCtrl+C", "Copy"), ("Cut && paste", "Cut & paste"), ("Öffnen(&O)", "Öffnen"), ("A (&b", "A (b"), ("&", ""), (" x ", "x")] {
            assert_eq!(plain(a), b);
        }
    }
    #[test]
    fn lines_only_stand_between() {
        let l = || Entry::default();
        let v = tidy(vec![l(), e(1, "a"), l(), l(), e(2, "b"), l()]);
        assert_eq!(v, [e(1, "a"), l(), e(2, "b")]);
        assert!(tidy(vec![l(), l()]).is_empty());
    }
    fn sheet(things: bool, all: &[(&str, bool)]) -> Sheet {
        let f = |(i, (v, sub)): (usize, &(&str, bool))| match *v {
            "-" => Entry::default(),
            v => Entry {
                id: if *sub { 0 } else { i as u32 + 1 },
                sub: *sub as u64 * 9,
                label: v.into(),
                verb: v.trim_start_matches('*').into(),
                icon: v.starts_with('*').then(Icon::default),
                ..Default::default()
            },
        };
        Sheet { things, all: all.iter().enumerate().map(f).collect(), ..Default::default() }
    }
    fn names(s: &Sheet, v: &[Option<usize>]) -> String {
        v.iter().map(|i| i.map_or("-", |i| s.all[i].label.as_str())).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn a_file_has_its_buttons_and_the_rest_is_kept() {
        let s = sheet(
            true,
            &[
                ("play", false),
                ("open", false),
                ("print", false),
                ("*zip", true),
                ("-", false),
                ("sendto", true),
                ("-", false),
                ("cut", false),
                ("copy", false),
                ("-", false),
                ("link", false),
                ("delete", false),
                ("rename", false),
                ("-", false),
                ("properties", false),
            ],
        );
        let p = arrange(&s);
        assert_eq!(names(&s, &p.round.iter().map(|i| Some(*i)).collect::<Vec<_>>()), "cut copy rename delete");
        assert_eq!(names(&s, &p.main), "play open - *zip - properties");
        assert_eq!(names(&s, &p.more), "print - sendto - link");
    }
    #[test]
    fn nothing_is_lost_and_nothing_is_there_twice() {
        let mut s = sheet(
            false,
            &[
                ("view", true),
                ("arrange", true),
                ("groupby", true),
                ("refresh", false),
                ("-", false),
                ("paste", false),
                ("*tool", true),
                ("-", false),
                ("new", true),
                ("-", false),
                ("display", false),
                ("personalize", false),
            ],
        );
        s.all[5].off = true;
        let p = arrange(&s);
        assert_eq!(names(&s, &p.main), "view arrange - refresh - new - display personalize - *tool");
        assert_eq!(names(&s, &p.more), "groupby - paste");
        let mut all: Vec<usize> = p.round.iter().copied().chain(p.main.iter().chain(&p.more).flatten().copied()).collect();
        all.sort();
        assert_eq!(all, (0..s.all.len()).filter(|i| !s.all[*i].line()).collect::<Vec<_>>());
        assert_eq!(arrange(&Sheet::default()), Plan::default());
        assert_eq!(arrange(&Sheet { things: true, ..Default::default() }), Plan::default());
    }
    #[test]
    fn it_arrives_as_it_was_sent() {
        let icon = Icon { w: 2, h: 1, px: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        let mut s = Sheet { turn: 7, window: 1 << 40, at: (-1920, 30), sub: 9, things: true, all: vec![e(1, "Öffnen"), Entry::default()] };
        s.all.push(Entry { sub: 5, verb: "new".into(), off: true, ticked: true, icon: Some(icon), ..e(0, "Neu") });
        let b = write(&s);
        assert_eq!(read(&b), Some(s.clone()));
        // Cut anywhere, or anything else: no menu, and above all no panic.
        assert!((0..b.len()).all(|n| read(&b[..n]).is_none()));
        for i in 0..b.len() {
            let mut b = b.clone();
            b[i] ^= 0xff;
            let _ = read(&b);
        }
        s.all[0].icon = Some(Icon { w: 900, h: 1, px: vec![0; 3600] });
        assert_eq!(read(&write(&s)).unwrap().all[0].icon, None);
    }
}
