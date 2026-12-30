//! Which of two files with the same name to keep.
use super::ask::{self, GAP, PAD, PRESS, SIZE, TICK};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::{rect, Rect};
use smooth_platform::picks::{Picks, Side, Which};

const W: f32 = 580.0;
const WIDE: f32 = W - 2.0 * PAD;
const TITLE: f32 = 32.0;
const HEADS: f32 = 40.0;
/// One file: its name, and both of it side by side.
const CELL: f32 = 60.0;
const ROW: f32 = 24.0 + CELL + 14.0;
/// So many are seen without scrolling.
const SEEN: f32 = 3.6;
const ICON: f32 = 36.0;

fn ask_high(sh: &Shared, p: &Picks) -> f32 {
    p.ask.iter().map(|t| sh.measure(t, SIZE, 400, Some(WIDE)).1.ceil() + 4.0).sum()
}
/// To leave out files that are the same, if there are any.
fn left_out(p: &Picks) -> Option<&(String, bool, bool)> {
    p.same.as_ref().filter(|s| s.1)
}
/// All but the list.
fn rest(sh: &Shared, p: &Picks) -> f32 {
    2.0 * PAD - 2.0 + TITLE + ask_high(sh, p) + 10.0 + HEADS + 10.0 + if left_out(p).is_some() { TICK + 8.0 } else { 0.0 } + 8.0 + PRESS
}
pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let Some(p) = &st.picks else { return (W, 200.0) };
    let list = p.pairs.len() as f32 * ROW - 8.0;
    (W, (rest(sh, p) + list.min(ROW * SEEN)).min(ctx.h - 24.0))
}
/// The two columns.
fn halves(r: Rect) -> [Rect; 2] {
    let w = (r.w - GAP) / 2.0;
    [rect(r.x, r.y, w, r.h), rect(r.x + w + GAP, r.y, w, r.h)]
}

pub fn draw(ui: &mut Ui) {
    let (st, c, sh) = (ui.st, ui.c, ui.p.shared());
    let Some(p) = &st.picks else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 2.0;
    ui.text(&p.title, a.cut_top(TITLE).cut_top(24.0), 15.5, 700, c.text);
    for (i, t) in p.ask.iter().enumerate() {
        let h = sh.measure(t, SIZE, 400, Some(WIDE)).1.ceil();
        ui.para(t, a.cut_top(h + 4.0), SIZE, if i == 0 { c.text } else { c.dim });
    }
    a.cut_top(10.0);
    for (i, r) in halves(a.cut_top(HEADS)).into_iter().enumerate() {
        let (label, on) = &p.heads[i];
        ask::tick(ui, r.inset(0.0, 4.0), label, *on, false, Some(Act::Pick(Which::All(i), !on)));
    }
    a.cut_top(10.0);
    let mut low = a.cut_bottom(PRESS);
    a.cut_bottom(8.0);
    if let Some((label, _, on)) = left_out(p) {
        let r = a.cut_bottom(TICK);
        a.cut_bottom(8.0);
        ask::tick(ui, r, label, *on, false, Some(Act::Pick(Which::Same, !on)));
    }
    let w = (low.w - GAP) / 2.0;
    for (i, b) in p.buttons.iter().enumerate() {
        let r = low.cut_left(w);
        low.cut_left(GAP);
        // Until all files are known there is nothing to go on with.
        if b.enabled && (i > 0 || p.pairs.iter().all(|p| p.is_some())) {
            ui.button(r, None, &b.label, if i == 0 { Kind::Primary } else { Kind::Normal }, Act::PickPress(b.id));
        } else {
            ui.p.fill(r, 14.0, c.track);
            ui.center(&b.label, r, 13.0, 600, c.dim.alpha(0.4));
        }
    }
    ui.out.body = Some((a, p.pairs.len() as f32 * ROW - 14.0 + 6.0));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(p) = &st.picks else { return };
    let w = ui.p.area().w;
    for (i, pair) in p.pairs.iter().enumerate() {
        let Some(pair) = pair else { continue };
        let mut r = rect(0.0, i as f32 * ROW, w, ROW);
        ui.text(&pair.name, r.cut_top(24.0).inset(2.0, 0.0), 13.5, 700, c.text);
        for (s, r) in halves(r.cut_top(CELL)).into_iter().enumerate() {
            cell(ui, r, &pair.name, &pair.sides[s], Which::One(i, s));
        }
    }
}
fn cell(ui: &mut Ui, r: Rect, name: &str, s: &Side, which: Which) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 14.0, if s.on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(12.0, 0.0);
    let square = a.cut_left(18.0).center(18.0, 18.0);
    ui.p.fill(square, 6.0, if s.on { c.accent } else { c.track });
    if s.on {
        ui.p.icon(g::CHECK, square, 12.0, c.on_accent);
    }
    a.cut_left(12.0);
    let icon = a.cut_left(ICON).center(ICON, ICON);
    match st.icon(&s.path) {
        Some(b) => ui.p.image_fit(&b, icon, 1.0),
        None => ui.p.icon(g::FILE, icon, 22.0, c.dim),
    }
    a.cut_left(12.0);
    let mut a = a.center(a.w, 38.0);
    ui.text(&s.date, a.cut_top(19.0), 12.5, 500, c.text);
    ui.text(&s.size, a, 12.5, 400, c.dim);
    ui.spot(r, &format!("{name}, {}, {}", s.date, s.size), 14.0, Act::Pick(which, !s.on)).role = Role::Toggle(s.on);
}
