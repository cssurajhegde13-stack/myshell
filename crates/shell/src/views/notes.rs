//! Notes: the list of them, and one that is written in.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::Tool;
use smooth_core::i18n::tr;
use smooth_core::notes::{self, Kind as Line, Row};
use smooth_core::{rect, Rect};

const SIZE: f32 = 14.0;
const ROW: f32 = 60.0;
const CHIP: f32 = 30.0;

/// Size and weight of the letters, and how high a row is.
fn style(k: Line) -> (f32, u16, f32) {
    match k {
        Line::Heading(1) => (20.0, 600, 32.0),
        Line::Heading(2) => (17.0, 600, 28.0),
        Line::Heading(_) => (15.0, 600, 26.0),
        _ => (SIZE, 400, 23.0),
    }
}
fn wide(sh: &Shared, s: &str, k: Line) -> f32 {
    let (size, weight, _) = style(k);
    sh.measure(s, size, weight, None).0
}
/// The rows, each with its place from above.
fn lay(sh: &Shared, text: &str, w: f32) -> Vec<(Row, f32)> {
    let mut y = 0.0;
    let rows = notes::rows(text, w, &|s, k| wide(sh, s, k));
    rows.into_iter()
        .map(|r| {
            let at = y;
            y += style(r.kind).2;
            (r, at)
        })
        .collect()
}
fn part(c: &[char], a: usize, b: usize) -> String {
    c[a.min(c.len())..b.min(c.len())].iter().collect()
}
/// The position in a row that is nearest to `x`.
fn near(sh: &Shared, c: &[char], r: &Row, x: f32) -> usize {
    let (size, weight, _) = style(r.kind);
    notes::place_in(r, sh.char_at(&part(c, r.from, r.to), size, weight, x - r.x))
}
/// The position under a point.
pub fn at(sh: &Shared, text: &str, w: f32, x: f32, y: f32) -> usize {
    let c: Vec<char> = text.chars().collect();
    let all = lay(sh, text, w);
    let r = all.iter().rev().find(|r| r.1 <= y).unwrap_or(&all[0]);
    near(sh, &c, &r.0, x)
}
/// The position some rows further down or up.
pub fn beside(sh: &Shared, text: &str, w: f32, at: usize, by: i32) -> usize {
    let c: Vec<char> = text.chars().collect();
    let rows: Vec<Row> = lay(sh, text, w).into_iter().map(|r| r.0).collect();
    let k = notes::row_at(&rows, at);
    let to = k as i32 + by;
    if to < 0 {
        return 0;
    }
    let Some(r) = rows.get(to as usize) else { return c.len() };
    let x = rows[k].x + wide(sh, &part(&c, rows[k].from, at), rows[k].kind);
    near(sh, &c, r, x)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let _ = st;
    (500.0, (ctx.h - 90.0).min(600.0))
}

pub fn draw(ui: &mut Ui, a: &mut Rect) {
    if ui.st.desk.open.is_some() {
        editor(ui, a)
    } else {
        list(ui, a)
    }
}
fn chips(ui: &Ui, w: f32) -> Vec<(String, Option<String>, bool, Rect)> {
    let d = &ui.st.desk;
    let mut all = vec![("All".to_string(), None, d.book.is_none())];
    all.extend(d.books.iter().map(|b| (b.clone(), Some(b.clone()), d.book.as_ref() == Some(b))));
    let (mut x, mut y) = (0.0, 0.0);
    let mut out = vec![];
    for (name, book, on) in all {
        let q = (ui.p.measure(&name, 12.5, 600) + 24.0).min(180.0);
        if x + q > w - 40.0 && x > 0.0 {
            (x, y) = (0.0, y + CHIP + 6.0);
        }
        out.push((name, book, on, rect(x, y, q, CHIP)));
        x += q + 6.0;
    }
    out
}
fn list(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut h = super::tools::head(ui, a, Tool::Notes);
    h.cut_right(6.0);
    ui.button(h.cut_right(104.0), Some(g::ADD), "New note", Kind::Primary, Act::Do(Do::NoteNew)).tip = Some("Ctrl + N".into());
    ui.field(a.cut_top(38.0), Field::NoteFind, "Search in your notes", Some(g::SEARCH), 13.5);
    a.cut_top(10.0);
    let chips = chips(ui, a.w);
    let end = chips.last().map_or(rect(0.0, 0.0, 0.0, CHIP), |x| x.3);
    let place = a.cut_top(end.bottom().min(3.0 * (CHIP + 6.0)));
    for (name, book, on, r) in chips.into_iter().filter(|x| x.3.bottom() <= place.h) {
        let r = r.offset(place.x, place.y);
        ui.p.fill(r, 11.0, if on { c.accent } else { c.track });
        ui.center(&name, r.inset(8.0, 0.0), 12.5, 600, if on { c.on_accent } else { c.text });
        ui.spot(r, &name, 11.0, Act::Do(Do::NoteBook(book))).role = Role::Radio(on);
    }
    let more = rect(place.x + end.right() + 6.0, place.y + end.y.min(place.h - CHIP), CHIP, CHIP);
    ui.icon_button(more, g::ADD, "New notebook", Act::Do(Do::NoteName));
    a.cut_top(10.0);
    if st.desk.naming {
        ui.field(a.cut_top(36.0), Field::NoteBook, "Name of the new notebook, then Enter", Some(g::FOLDER), 13.0);
        a.cut_top(10.0);
    }
    let n = st.desk.shown(st.draft(Field::NoteFind)).len();
    if n == 0 {
        let (t, s) = if st.desk.notes.is_empty() { ("No notes yet", "Everything you write is saved by itself, on this PC only") } else { ("Nothing found", "") };
        return ui.empty(*a, g::EDIT, t, s);
    }
    ui.out.body = Some((*a, n as f32 * ROW));
}
fn editor(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut h = a.cut_top(32.0);
    a.cut_top(10.0);
    ui.icon_button(h.cut_right(32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(h.cut_right(32.0), g::DELETE, tr("Delete"), Act::Do(Do::NoteDelete));
    ui.icon_button(h.cut_right(32.0), g::TODO, "Box to tick off", Act::Do(Do::NoteBox));
    ui.icon_button(h.cut_left(32.0), g::BACK, "All notes", Act::Do(Do::NoteList));
    h.cut_left(6.0);
    let Some(n) = st.desk.current() else { return };
    if !st.desk.books.is_empty() {
        let name = if n.book.is_empty() { "No notebook" } else { &n.book };
        let w = (ui.p.measure(name, 12.5, 600) + 46.0).min(200.0);
        ui.button(h.cut_left(w).inset(0.0, 1.0), Some(g::FOLDER), name, Kind::Quiet, Act::Do(Do::NoteMove)).tip = Some("Put it into the next notebook".into());
    }
    let (done, all) = notes::boxes(&n.text);
    if all > 0 {
        ui.right(&format!("{done} of {all}"), h.inset(8.0, 0.0), 12.0, 400, c.dim);
    }
    ui.card(*a);
    let area = a.inset(4.0, 8.0);
    let t = st.drafts.get(&Field::Note).map(|t| t.display_text()).unwrap_or_default();
    let rows = lay(ui.p.shared(), &t, area.w - 2.0 * SIDE);
    let high = rows.last().map_or(0.0, |r| r.1 + style(r.0.kind).2);
    ui.out.body = Some((area, (high + 48.0).max(area.h)));
}
const SIDE: f32 = 12.0;

pub fn body(ui: &mut Ui) {
    if ui.st.desk.open.is_some() {
        return written(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for n in st.desk.shown(st.draft(Field::NoteFind)) {
        let mut r = a.cut_top(ROW);
        let title = notes::title(&n.text).unwrap_or("Empty note");
        ui.spot(r.inset(0.0, 2.0), title, 14.0, Act::Do(Do::NoteShow(n.book.clone(), n.file.clone())));
        r = r.inset(12.0, 0.0);
        let (done, all) = notes::boxes(&n.text);
        let mut side = r.cut_right(74.0);
        ui.right(&super::home::ago(st, n.at), rect(side.x, side.y + 11.0, side.w, 18.0), 11.5, 400, c.faint);
        if all > 0 {
            ui.right(&format!("{done} of {all}"), side.cut_bottom(29.0).inset(0.0, 5.0), 11.5, 600, if done == all { c.faint } else { c.accent });
        }
        ui.text(title, rect(r.x, r.y + 9.0, r.w, 21.0), 14.0, 600, c.text);
        let mut more = notes::preview(&n.text);
        if !n.book.is_empty() && st.desk.book.is_none() {
            more = if more.is_empty() { n.book.clone() } else { format!("{} · {more}", n.book) };
        }
        ui.text(&more, rect(r.x, r.y + 31.0, r.w, 18.0), 12.0, 400, c.dim);
    }
}
/// The text itself.
fn written(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let s = ui.spot(a, "Note", 0.0, Act::Field(Field::Note));
    (s.role, s.glow) = (Role::Field, None);
    let a = a.inset(SIDE, 0.0);
    ui.out.edits.push((Field::Note, a, SIZE));
    let empty = Default::default();
    let t = st.drafts.get(&Field::Note).unwrap_or(&empty);
    let on = st.field == Some(Field::Note);
    let text = t.display_text();
    let ch: Vec<char> = text.chars().collect();
    let rows = lay(ui.p.shared(), &text, a.w);
    if ch.is_empty() {
        ui.text("Write something. The first line is the title.", rect(a.x, a.y, a.w, 23.0), SIZE, 400, c.faint);
    }
    let (from, to) = if t.composing() { (0, 0) } else { t.selection() };
    let caret = t.display_caret();
    let mut done = false;
    for (r, y) in &rows {
        let (size, weight, h) = style(r.kind);
        let line = rect(a.x + r.x, a.y + y, a.w - r.x, h);
        let x = |ui: &Ui, at: usize| line.x + wide(ui.p.shared(), &part(&ch, r.from, at), r.kind);
        if r.mark > 0 {
            done = r.kind == Line::Check(true);
        } else if r.x == 0.0 {
            done = false;
        }
        if ui.p.sees(line) {
            if on && from < to && from <= r.to && to > r.from {
                let (l, q) = (x(ui, from.max(r.from)), x(ui, to.min(r.to)));
                // A line break that is selected shows as a little more.
                let q = if to > r.to && !r.more { q + 6.0 } else { q };
                ui.p.fill(rect(l, line.y + 1.0, q - l, h - 2.0), 4.0, c.accent.alpha(0.35));
            }
            let begin = x(ui, r.from + r.mark);
            match r.kind {
                Line::Heading(_) if r.mark > 0 => ui.text(&part(&ch, r.from, r.from + r.mark), line, size, weight, c.faint),
                Line::Point if r.mark > 0 => ui.p.circle(line.x + 3.0, line.cy() + 1.0, 2.2, c.accent),
                Line::Check(d) if r.mark > 0 => {
                    let b = rect(line.x, line.cy() - 8.5, 17.0, 17.0);
                    if d {
                        ui.p.fill(b, 5.5, c.accent);
                        ui.p.icon(g::CHECK, b, 10.0, c.on_accent);
                    } else {
                        ui.p.stroke(b, 5.5, 1.6, c.dim);
                    }
                }
                _ => {}
            }
            let words = part(&ch, r.from + r.mark, r.to);
            ui.text(&words, rect(begin, line.y, line.right() - begin + 40.0, h), size, weight, if done { c.faint } else { c.text });
            if let Some((l, q)) = t.preedit_range().filter(|p| on && p.0 <= r.to && p.1 >= r.from) {
                let (l, q) = (x(ui, l.max(r.from)), x(ui, q.min(r.to)));
                ui.p.fill(rect(l, line.bottom() - 3.0, (q - l).max(2.0), 1.5), 0.75, c.accent);
            }
        }
        if let (Line::Check(d), true) = (r.kind, r.mark > 0) {
            let words = part(&ch, r.from + r.mark, r.to);
            ui.spot(rect(line.x - 4.0, line.y, 25.0, h), &words, 7.0, Act::Do(Do::NoteTick(r.from))).role = Role::Toggle(d);
        }
    }
    if on {
        let only: Vec<Row> = rows.iter().map(|r| r.0).collect();
        let k = notes::row_at(&only, caret);
        let (r, y) = rows[k];
        let h = style(r.kind).2;
        let x = a.x + r.x + wide(ui.p.shared(), &part(&ch, r.from, caret), r.kind);
        ui.out.caret = Some(rect(x, a.y + y + 2.5, 1.6, h - 5.0));
    }
}
