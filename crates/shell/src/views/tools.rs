//! The panels behind Win+Alt.
use crate::state::*;
use crate::tools::{apps_of, layout_name};
use crate::ui::*;
use smooth_core::config::{Edge, Layout, Tool};
use smooth_core::i18n::tr;
use smooth_core::sets;
use smooth_core::{rect, Rect};

pub const PAD: f32 = 18.0;
const HEAD: f32 = 44.0;

pub fn name(t: Tool) -> &'static str {
    match t {
        Tool::Workspaces => "Workspaces",
        Tool::Notes => "Notes",
        Tool::Calculator => "Calculator",
        Tool::Clock => "Clock",
        Tool::Calendar => "Calendar",
        Tool::Music => "Music",
        Tool::Downloads => "Downloads",
        Tool::Mail => "Mail",
        Tool::Tasks => "Task manager",
        Tool::Ask => "Ask",
        Tool::News => "News",
        Tool::Terminal => "Terminal",
    }
}
pub fn glyph(t: Tool) -> char {
    match t {
        Tool::Workspaces => g::SPACES,
        Tool::Notes => g::PAD,
        Tool::Calculator => g::CALC,
        Tool::Clock => g::CLOCK,
        Tool::Calendar => g::CALENDAR,
        Tool::Music => g::NOTE,
        Tool::Downloads => g::DOWNLOAD,
        Tool::Mail => g::MAIL,
        Tool::Tasks => g::PULSE,
        Tool::Ask => g::CHAT,
        Tool::News => g::NEWS,
        Tool::Terminal => g::TERMINAL,
    }
}
/// As wide as Home, so that the dock keeps its size from one to the next.
const W: f32 = super::home::W;
/// The line of the open dock where the pill was: Home and the tools. It stays put while the rest changes.
pub const DOCK: f32 = super::bar::PILL_H + 2.0;
/// Between the content and that line.
pub const FOOT: f32 = 12.0;
const AROUND: f32 = PAD + HEAD + FOOT + DOCK;

/// Cuts the line off and draws it. Gives back the place for the content.
pub fn dock(ui: &mut Ui, now: Option<Tool>) -> Rect {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let r = if bottom { a.cut_bottom(DOCK) } else { a.cut_top(DOCK) };
    ui.p.fill(rect(r.x + PAD, if bottom { r.y } else { r.bottom() - 1.0 }, r.w - 2.0 * PAD, 1.0), 0.0, c.line);
    // Home has more room for it.
    let told = now.is_some() && super::bar::strip(ui, r.inset(PAD - 6.0, 2.0));
    let tools = Tool::ALL.iter().copied().filter(|t| st.cfg.tools.on(*t) || now == Some(*t)).map(Some);
    let all: Vec<Option<Tool>> = std::iter::once(None).chain(tools).collect();
    for (t, r) in all.iter().zip(r.inset(PAD - 6.0, 7.0).columns(all.len(), 4.0)).filter(|_| !told) {
        let on = *t == now;
        let (icon, label, to) = match t {
            Some(t) => (glyph(*t), name(*t), What::Tool(*t)),
            None => (g::HOME, tr("Home"), What::Home),
        };
        if on {
            ui.p.fill(r, 13.0, c.accent.alpha(0.2));
        }
        ui.p.icon(icon, r, 16.0, if on { c.accent } else { c.text });
        let key = t.and_then(|t| st.cfg.tools.letter(t));
        let s = ui.spot(r, label, 13.0, Act::Open(to));
        s.role = Role::Radio(on);
        s.tip = Some(key.map_or(label.to_string(), |k| format!("{label} · Win + Alt + {k}")));
    }
    let mut a = a.inset(PAD, 0.0);
    a.cut_top(if bottom { PAD } else { FOOT });
    a.cut_bottom(if bottom { FOOT } else { PAD });
    a
}
pub fn about(t: Tool) -> &'static str {
    match t {
        Tool::Workspaces => "Sets of apps and web pages that open together, each in its place",
        Tool::Notes => "Plain text files on this PC, with headings, lists and boxes to tick off",
        Tool::Calculator => "Sums, units such as 5 km to miles, and money such as 100 usd to inr",
        Tool::Clock => "Alarms, timer, stopwatch, other time zones, and focus without distractions",
        Tool::Calendar => "The month, the day and its free time, bills that come again",
        Tool::Music => "What plays with its cover, the volume, and the lyrics if you want them",
        Tool::Mail => "Your inbox, once you have connected it",
        Tool::Tasks => "What runs, what keeps the PC busy, and what starts with Windows",
        Tool::Ask => "Questions to Claude Code or Codex, with your own account",
        Tool::News => "Headlines of Google News for your country, fetched when you open it",
        Tool::Terminal => "PowerShell, for typing commands",
        Tool::Downloads => "How far browsers and Steam are, and what came last",
    }
}

pub fn size(st: &State, ctx: Ctx, t: Tool) -> (f32, f32) {
    let max = ctx.h - 24.0;
    let high = |h: f32| (AROUND + h).min(max);
    let h = match t {
        Tool::Workspaces => high((144.0 + sets_height(st)).min(600.0)),
        Tool::Notes => high(500.0),
        Tool::Calculator => high(442.0),
        Tool::Clock => high(super::times::clock_height(st).min(580.0)),
        Tool::Music => return super::media::player_size(st, ctx),
        Tool::Downloads => high(super::media::downloads_height(st).min(520.0)),
        Tool::Mail => high(super::mail::height(st)),
        Tool::Calendar => high(super::times::calendar_height(st)),
        t => high(super::more::height(t)),
    };
    // There is more to see side by side here.
    (if t == Tool::Tasks { 660.0 } else { W }, h)
}
pub fn draw(ui: &mut Ui, t: Tool) {
    if t == Tool::Music {
        return super::media::player(ui);
    }
    let mut a = dock(ui, Some(t));
    match t {
        Tool::Workspaces => workspaces(ui, &mut a),
        Tool::Notes => super::notes::draw(ui, &mut a),
        Tool::Calculator => super::times::calculator(ui, &mut a),
        Tool::Clock => super::times::clock_panel(ui, &mut a),
        Tool::Calendar => super::times::calendar(ui, &mut a),
        Tool::Music => {}
        Tool::Downloads => super::media::downloads(ui, &mut a),
        Tool::Mail => super::mail::draw(ui, &mut a),
        Tool::Tasks => super::more::tasks(ui, &mut a),
        Tool::Ask => super::more::asking(ui, &mut a),
        Tool::News => super::more::news(ui, &mut a),
        Tool::Terminal => super::more::terminal(ui, &mut a),
    }
}
pub fn body(ui: &mut Ui, t: Tool) {
    match t {
        Tool::Workspaces => sets_list(ui),
        Tool::Notes => super::notes::body(ui),
        Tool::Calculator => super::times::tape(ui),
        Tool::Clock => super::times::alarms(ui),
        Tool::Calendar => super::times::day(ui),
        Tool::Music => super::media::words(ui),
        Tool::Downloads => super::media::downloads_list(ui),
        Tool::Mail => super::mail::body(ui),
        Tool::Tasks => super::more::tasks_list(ui),
        Tool::Ask => super::more::talk(ui),
        Tool::News => super::more::stories(ui),
        Tool::Terminal => super::more::screen(ui),
    }
}

/// What is on show. What is left of the line, for buttons at its end.
pub fn head(ui: &mut Ui, a: &mut Rect, t: Tool) -> Rect {
    let h = a.cut_top(30.0);
    a.cut_top(HEAD - 30.0);
    ui.text(name(t), h, 15.0, 600, ui.c.text);
    h
}
// Workspaces.

const SET: f32 = 58.0;

fn set_height(st: &State, i: usize) -> f32 {
    let more = st.sets.get(i).filter(|_| st.set_open == Some(i)).map_or(0.0, |s| {
        let rows = apps_of(s).len() + s.pages.len();
        rows as f32 * 34.0 + 46.0 + 3.0 * 44.0 + 52.0
    });
    SET + more
}
fn sets_height(st: &State) -> f32 {
    if st.sets.is_empty() {
        return 110.0;
    }
    (0..st.sets.len()).map(|i| set_height(st, i) + 6.0).sum()
}
fn workspaces(ui: &mut Ui, a: &mut Rect) {
    let st = ui.st;
    head(ui, a, Tool::Workspaces);
    let mut top = a.cut_top(38.0);
    a.cut_top(10.0);
    let save = top.cut_right(78.0);
    top.cut_right(8.0);
    ui.field(top, Field::SetName, "Name for what is open now", Some(g::ADD), 13.5);
    let named = !st.draft(Field::SetName).trim().is_empty();
    ui.button(save.inset(0.0, 1.0), None, "Save", if named { Kind::Primary } else { Kind::Normal }, Act::Do(Do::SetSave));
    let mut foot = a.cut_bottom(80.0);
    a.cut_bottom(8.0);
    // How windows share the screen.
    ui.card(foot);
    let mut line = foot.cut_top(40.0).inset(14.0, 0.0);
    ui.toggle(line.cut_right(56.0), 6.0, 12.0, st.tiling, "Windows share the screen", Act::Do(Do::Tile));
    ui.text("Windows share the screen", line, 13.0, 600, ui.c.text);
    let items: Vec<_> = Layout::ALL.iter().map(|l| (layout_name(*l).to_string(), st.cfg.tools.layout == *l, Act::Do(Do::Layout(*l)))).collect();
    ui.segments(foot.cut_top(34.0).inset(8.0, 1.0), &items);
    if st.sets.is_empty() {
        return ui.empty(*a, g::WINDOW, "No workspaces yet", "Arrange your windows, type a name above, press Enter");
    }
    ui.out.body = Some((*a, sets_height(st)));
}
fn sets_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (i, s) in st.sets.iter().enumerate() {
        let mut card = a.cut_top(set_height(st, i));
        a.cut_top(6.0);
        ui.card(card);
        let open = st.set_open == Some(i);
        let mut r = card.cut_top(SET);
        let more = r.cut_right(44.0);
        ui.icon_button(more.center(32.0, 32.0), if open { g::UP } else { g::DOWN }, if open { "Less" } else { "Change" }, Act::Do(Do::SetMore(i)));
        ui.spot(r, &format!("Open {}", s.name), 16.0, Act::Do(Do::SetOpen(i))).tip = Some(format!("Win + Alt + {}", i + 1));
        let mut q = r.inset(14.0, 0.0);
        let n = q.cut_left(26.0).center(26.0, 26.0);
        ui.p.fill(n, 9.0, c.accent);
        ui.center(&(i + 1).to_string(), n, 13.0, 600, c.on_accent);
        q.cut_left(12.0);
        let apps = apps_of(s);
        let shown = apps.len().min(6);
        let mut icons = q.cut_right(shown as f32 * 24.0);
        for (id, _) in &apps[..shown] {
            ui.picture(&IconRef::App(id.clone()), icons.cut_left(24.0).center(19.0, 19.0));
        }
        q.cut_right(6.0);
        let mut words = vec![format!("{} {}", s.spots.len(), if s.spots.len() == 1 { "window" } else { "windows" })];
        if !s.pages.is_empty() {
            words.push(format!("{} {}", s.pages.len(), if s.pages.len() == 1 { "page" } else { "pages" }));
        }
        if s.quiet {
            words.push("silent".into());
        }
        ui.text(&s.name, rect(q.x, q.y + 9.0, q.w, 20.0), 14.0, 600, c.text);
        ui.text(&words.join(" · "), rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.dim);
        if !open {
            continue;
        }
        let mut b = card.inset(14.0, 0.0);
        for (id, n) in &apps {
            let mut r = b.cut_top(34.0);
            ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, "Leave it out", Act::Do(Do::SetDrop(i, id.clone())));
            ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(18.0, 18.0));
            r.cut_left(10.0);
            let t = if *n > 1 { format!("{} ({n} windows)", st.app_name(id)) } else { st.app_name(id) };
            ui.text(&t, r, 12.5, 400, c.text);
        }
        for (k, p) in s.pages.iter().enumerate() {
            let mut r = b.cut_top(34.0);
            ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Remove"), Act::Do(Do::SetPageDrop(i, k)));
            ui.p.icon(g::GLOBE, r.cut_left(26.0), 15.0, c.dim);
            r.cut_left(10.0);
            ui.text(sets::short(p), r, 12.5, 400, c.text);
        }
        let r = b.cut_top(46.0);
        ui.field(r.inset(0.0, 5.0), Field::SetPage, "Add a web page: youtube.com", Some(g::GLOBE), 12.5);
        for (t, on, d) in [("Silence notifications", s.quiet, Do::SetQuiet(i)), ("Put other windows away", s.alone, Do::SetAlone(i)), ("Button on the bar", s.bar, Do::SetBar(i))] {
            let r = b.cut_top(44.0);
            ui.text(t, r, 12.5, 400, c.text);
            ui.toggle(r.inset(-6.0, 3.0), 6.0, 12.0, on, t, Act::Do(d));
        }
        let mut r = b.cut_top(52.0).inset(0.0, 9.0);
        ui.button(r.cut_right(94.0), Some(g::DELETE), tr("Delete"), Kind::Quiet, Act::Do(Do::SetDelete(i)));
        r.cut_right(8.0);
        ui.button(r, None, "Take what is open now", Kind::Normal, Act::Do(Do::SetUpdate(i))).tip = Some("Replaces its apps and places".into());
    }
}

/// Something to show in pictures of a panel.
pub fn demo(st: &mut State, name: &str) {
    use smooth_core::sets::Set;
    use smooth_core::workspace::{Shape, Spot};
    let spot = |app: &str| Spot { app: app.into(), place: [0, 0, 900, 700], shape: Shape::Normal };
    if name.starts_with("workspaces") && !name.ends_with("empty") {
        st.sets = vec![
            Set { name: "Work".into(), spots: vec![spot("MSEdge"), spot("Notes"), spot("Notes")], pages: vec!["https://calendar.google.com".into()], quiet: true, alone: false, bar: true },
            Set { name: "Evening".into(), spots: vec![spot("MSEdge")], ..Default::default() },
        ];
        st.set_open = name.ends_with("open").then_some(0);
    }
    if name.ends_with("empty") {
        return;
    }
    super::more::demo(st, name);
    use smooth_core::notes::Note;
    let now = smooth_platform::util::now();
    let note = |book: &str, file: &str, text: &str, ago: i64| Note { book: book.into(), file: file.into(), text: text.into(), at: now - ago, changed: false };
    let long = "# Trip to Goa\nTrain leaves at 6:40, be at the station half an hour before that, with the tickets and something to eat.\n\n## Packing\n- [x] Charger\n- [x] Sun cream\n- [ ] Book for the train, the long one that has been lying on the table since summer\n- [ ] Umbrella\n\n- Ask about the late checkout\n- Water";
    st.desk.notes =
        vec![note("Travel", "a", long, 200), note("", "b", "Ideas for the garden\nMint, basil, something that climbs", 7000), note("Work", "c", "# Monday\n- [x] Report\n- [x] Call", 90000)];
    st.desk.books = vec!["Travel".into(), "Work".into()];
    if name == "notes-open" {
        st.desk.open = Some(("Travel".into(), "a".into()));
        let mut t = smooth_core::edit::TextBox { lines: true, ..smooth_core::edit::TextBox::new(long) };
        (t.anchor, t.caret) = (120, 150);
        st.drafts.insert(Field::Note, t);
        st.field = Some(Field::Note);
    }
    if name.starts_with("music-paused") {
        st.track.iter_mut().for_each(|t| (t.playing, t.can_prev, t.shuffle) = (false, false, None));
    } else if name.starts_with("music-nothing") {
        (st.track, st.cover) = (None, None);
    } else if name.starts_with("music-bare") {
        st.cover = None;
    } else if name.starts_with("music-ask") {
        (st.words, st.cfg.tools.lyrics) = (true, false);
    } else if name.starts_with("music-") {
        st.words = true;
        use smooth_core::lyrics::{Line, Lyrics, Word};
        st.cfg.tools.lyrics = true;
        let words = [
            "First line of a made-up song",
            "Second line, a longer one that has to be broken because it does not fit",
            "",
            "Third line, which is sung now",
            "Fourth line",
            "Fifth line",
            "Sixth line",
            "Seventh line",
            "Eighth line",
        ];
        let t = st.track.as_ref().map_or(0.0, |t| t.now());
        // Sung evenly, and right now in the middle of a line, or of a break.
        let since = t - if name.contains("break") {
            7.6
        } else if name.contains("long") {
            5.2
        } else {
            10.4
        };
        let line = |(i, w): (usize, &&str)| {
            let at = since + i as f64 * 3.0;
            let mut words = vec![];
            for (n, x) in w.split(' ').enumerate().filter(|x| !x.1.is_empty() && !name.contains("lines")) {
                let from = x.as_ptr() as usize - w.as_ptr() as usize;
                words.push(Word { at: at + 2.8 * n as f64 / w.split(' ').count() as f64, from, to: from + x.len() });
            }
            Line { at, end: Some(at + 2.8), text: w.to_string(), words }
        };
        st.lyrics.now = Lyrics::Timed(words.iter().enumerate().map(line).collect());
        match name.rsplit('-').next() {
            Some("waiting") => (st.lyrics.now, st.lyrics.search) = (Lyrics::Unknown, crate::desk::Search::Asking),
            Some("failed") => (st.lyrics.now, st.lyrics.search) = (Lyrics::Unknown, crate::desk::Search::Failed),
            Some("none") => st.lyrics.now = Lyrics::Unknown,
            Some("plain") => st.lyrics.now = Lyrics::Plain(words.iter().map(|w| w.to_string()).collect()),
            _ => {}
        }
    }
    if name.starts_with("mail-") {
        use smooth_core::mail::Letter;
        let l = |uid, from: &str, subject: &str, ago: i64, seen| Letter {
            uid,
            from: from.into(),
            address: "someone@mail.example".into(),
            subject: subject.into(),
            at: now - ago,
            seen,
            answer_to: "someone@mail.example".into(),
            ..Default::default()
        };
        st.post.letters = vec![
            l(9, "Zoë Example", "Saturday, then?", 300, false),
            l(8, "The Bookshop", "Your order is on its way, and here is a long line to see where it is cut off", 9000, false),
            l(7, "Library", "", 100_000, true),
        ];
        if name == "mail-join" {
            st.drafts.insert(Field::Mail, smooth_core::edit::TextBox::new("someone@gmail.com"));
            st.drafts.insert(Field::MailKey, smooth_core::edit::TextBox::new("abcdefgh"));
        } else {
            st.cfg.tools.mail = "someone@gmail.com".into();
        }
        if name == "mail-open" {
            st.post.open = Some((9, Some("Hi!\n\nThe weather looks good, so let us meet at the north entrance at ten. Bring the big umbrella anyway, one never knows.\n\nSee you\nZoë".into())));
        }
    }
    if name == "downloads" {
        use smooth_core::downloads::Item;
        st.downloads = vec![
            Item { name: "A Large Game".into(), have: 3_400_000_000, total: Some(9_000_000_000), speed: 21_000_000.0, key: "steam:1".into() },
            Item { name: "holiday-pictures.zip".into(), have: 84_000_000, speed: 6_100_000.0, ..Default::default() },
        ];
        st.finished = smooth_platform::downloads::recent(0);
        st.finished.push(smooth_platform::downloads::Done { path: "C:\\Windows\\notepad.exe".into(), size: 361_000, at: now - 600 });
    }
    st.desk.tape = [("5000*12", "60000"), ("15% of 80", "12"), ("sqrt(2)", "1.4142135624")].map(|(a, b)| (a.to_string(), b.to_string())).to_vec();
    if name == "calculator" {
        st.drafts.insert(Field::Calc, smooth_core::edit::TextBox::new("60000/7"));
        st.field = Some(Field::Calc);
    }
    st.desk.alarms = [("7:30 Wake up weekdays", true), ("22:15", true), ("9:00 Market opens", false)]
        .iter()
        .filter_map(|(t, on)| {
            let mut a = smooth_core::alarm::parse(t, st.now)?;
            a.on = *on;
            Some(a)
        })
        .collect();
    if name == "clock-more" {
        st.desk.alarms.clear();
    }
    if name == "clock-ringing" {
        st.desk.ringing = Some((st.today().at(450), "Wake up".into()));
        st.desk.watch.laps = vec![std::time::Duration::from_millis(61230), std::time::Duration::from_millis(130450)];
        st.desk.watch.since = Some(std::time::Instant::now());
    }
    let day = st.today();
    let mut rent = smooth_core::store::OwnEvent::new("Rent", day.at(0));
    (rent.every, rent.cost) = (smooth_core::store::Every::Month, Some(("₹".into(), 12000.0)));
    st.own.push(rent);
}
