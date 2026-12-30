//! A question of Windows or of another program, with its own words and buttons.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::{rect, Rect};
use smooth_platform::asks::Button;

pub const W: f32 = 420.0;
pub const PAD: f32 = 22.0;
pub const SIZE: f32 = 13.5;
const SIGN: f32 = 32.0;
pub const PICTURE: f32 = 60.0;
pub const TICK: f32 = 30.0;
pub const PRESS: f32 = 36.0;
pub const GAP: f32 = 8.0;

/// The paragraphs, those next to the picture as well, each with its place.
fn places(sh: &Shared, a: &crate::ask::Asked) -> (Vec<(usize, Rect)>, Option<Rect>, f32) {
    let left = if a.sign.is_some() { SIGN + 14.0 } else { 0.0 };
    let (mut y, mut pic) = (0.0, None);
    let mut out = vec![];
    for (i, t) in a.q.text.iter().enumerate() {
        // The first one asks; what it is about stands next to its picture.
        if i == 1 && a.picture.is_some() {
            pic = Some(rect(left, y + 4.0, PICTURE, PICTURE));
        }
        let x = left + if pic.is_some() { PICTURE + 14.0 } else { 0.0 };
        let w = W - 2.0 * PAD - x;
        let h = sh.measure(t, SIZE, 400, Some(w)).1.ceil();
        y += if i == 0 { 0.0 } else { 6.0 };
        out.push((i, rect(x, y, w, h)));
        y += h;
    }
    if a.picture.is_some() && pic.is_none() {
        pic = Some(rect(left, y + 8.0, PICTURE, PICTURE));
    }
    let low = pic.map_or(0.0, |p| p.bottom()).max(if a.sign.is_some() { SIGN } else { 0.0 });
    (out, pic, y.max(low))
}
fn labels(all: &[Button]) -> Vec<&str> {
    all.iter().map(|b| b.label.as_str()).collect()
}
/// Side by side, if all their words fit.
pub fn side_by_side(sh: &Shared, all: &[&str]) -> bool {
    let w = (W - 2.0 * PAD - GAP * (all.len() - 1) as f32) / all.len() as f32;
    all.iter().all(|b| sh.measure(b, 13.0, 600, None).0 + 20.0 <= w)
}
pub fn presses(sh: &Shared, all: &[&str]) -> f32 {
    match all.len() {
        0 => 0.0,
        n if !side_by_side(sh, all) => n as f32 * (PRESS + GAP) - GAP,
        _ => PRESS,
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let Some(a) = &st.ask else { return (W, 120.0) };
    let head = if a.q.title.is_empty() { 0.0 } else { 30.0 };
    let tick = if a.q.ticks.is_some() { 8.0 + TICK } else { 0.0 };
    (W, (PAD + head + places(sh, a).2 + tick + 20.0 + presses(sh, &labels(&a.q.buttons)) + PAD - 2.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c, sh) = (ui.st, ui.c, ui.p.shared());
    let Some(asked) = &st.ask else { return };
    let q = &asked.q;
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 2.0;
    if !q.title.is_empty() {
        ui.text(&q.title, a.cut_top(30.0).cut_top(22.0), 15.5, 700, c.text);
    }
    // Whatever happens, the buttons can be seen.
    let mut low = a.cut_bottom(presses(sh, &labels(&q.buttons)));
    let (text, picture, _) = places(sh, asked);
    if let Some(b) = &asked.sign {
        ui.p.image_fit(b, rect(a.x, a.y, SIGN, SIGN), 1.0);
    }
    if let (Some(b), Some(r)) = (&asked.picture, picture) {
        ui.p.image_fit(b, r.offset(a.x, a.y), 1.0);
    }
    let mut end: f32 = picture.map_or(0.0, |r| r.bottom()).max(if asked.sign.is_some() { SIGN } else { 0.0 });
    for (i, r) in text {
        end = end.max(r.bottom());
        ui.para(&q.text[i], r.offset(a.x, a.y), SIZE, if i == 0 { c.text } else { c.dim });
    }
    if let Some((b, on)) = &q.ticks {
        let r = rect(a.x - 8.0, a.y + end + 8.0, a.w + 16.0, TICK);
        tick(ui, r, &b.label, *on, q.focus == b.id, b.enabled.then_some(Act::Answer(b.id)));
    }
    let beside = side_by_side(sh, &labels(&q.buttons));
    let n = q.buttons.len().max(1) as f32;
    let w = (low.w - GAP * (n - 1.0)) / n;
    for b in &q.buttons {
        let r = if beside { low.cut_left(w) } else { low.cut_top(PRESS) };
        if beside {
            low.cut_left(GAP);
        } else {
            low.cut_top(GAP);
        }
        if b.enabled {
            ui.button(r, None, &b.label, if b.main { Kind::Primary } else { Kind::Normal }, Act::Answer(b.id));
        } else {
            ui.p.fill(r, 14.0, c.track);
            ui.center(&b.label, r, 13.0, 600, c.dim.alpha(0.4));
        }
    }
}
/// A box to tick. `r` is all of the row.
pub fn tick(ui: &mut Ui, r: Rect, label: &str, on: bool, focus: bool, act: Option<Act>) {
    let c = ui.c;
    if focus {
        ui.p.fill(r, 10.0, c.track);
    }
    let square = rect(r.x + 8.0, r.cy() - 9.0, 18.0, 18.0);
    ui.p.fill(square, 6.0, if on { c.accent } else { c.track });
    if on {
        ui.p.icon(g::CHECK, square, 12.0, c.on_accent);
    }
    ui.text(label, rect(square.right() + 10.0, r.y, r.right() - square.right() - 14.0, r.h), 13.0, 400, c.text);
    if let Some(act) = act {
        ui.spot(r, label, 10.0, act).role = Role::Toggle(on);
    }
}
