//! What goes on with files, with the words and the buttons of Windows.
use super::ask::{self, GAP, PAD, PICTURE, PRESS, SIZE, TICK, W};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::works::{Halt, Job};

const SMALL: (f32, f32) = (268.0, 64.0);
const WIDE: f32 = W - 2.0 * PAD;
const BAR: f32 = 10.0;
const ROW: f32 = 21.0;
/// Between two jobs.
const APART: f32 = 30.0;
const TITLE: f32 = 15.5;

fn high(sh: &Shared, t: &str, size: f32, weight: u16, w: f32) -> f32 {
    sh.measure(t, size, weight, Some(w)).1.ceil()
}
/// The paragraphs of a question, and its picture: next to all but the first.
fn places(sh: &Shared, h: &Halt, picture: bool) -> (Vec<Rect>, Option<Rect>, f32) {
    let (mut y, mut pic) = (0.0, None);
    let mut out = vec![];
    for (i, t) in h.text.iter().enumerate() {
        if i > 0 {
            y += if i == 1 { 10.0 } else { 4.0 };
        }
        if i == 1 && picture {
            pic = Some(rect(0.0, y + 2.0, PICTURE, PICTURE));
        }
        let x = if pic.is_some() { PICTURE + 14.0 } else { 0.0 };
        let r = rect(x, y, WIDE - x, high(sh, t, SIZE, 400, WIDE - x));
        y = r.bottom();
        out.push(r);
    }
    (out, pic, y.max(pic.map_or(0.0, |p| p.bottom())))
}
fn labels(h: &Halt) -> Vec<&str> {
    h.buttons.iter().map(|b| b.label.as_str()).collect()
}
fn halt_high(sh: &Shared, h: &Halt, picture: bool) -> f32 {
    places(sh, h, picture).2 + if h.tick.is_some() { 8.0 + TICK } else { 0.0 } + 20.0 + ask::presses(sh, &labels(h))
}
fn about_high(sh: &Shared, j: &Job) -> f32 {
    high(sh, &j.about, TITLE, 700, WIDE).min(44.0)
}
fn job_high(sh: &Shared, j: &Job, picture: bool) -> f32 {
    match &j.halt {
        Some(h) => halt_high(sh, h, picture),
        None => about_high(sh, j) + 4.0 + 20.0 + 12.0 + BAR + 12.0 + j.rows.len() as f32 * ROW + 14.0 + PRESS,
    }
}
fn heading(w: &crate::work::Worked) -> bool {
    w.halted() && !w.w.title.is_empty()
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let Some(w) = &st.work else { return SMALL };
    if w.small() {
        return SMALL;
    }
    let jobs: f32 = w.w.jobs.iter().map(|j| job_high(sh, j, w.picture.is_some())).sum();
    let all = jobs + (w.w.jobs.len() - 1) as f32 * APART + if heading(w) { 32.0 } else { 0.0 };
    (W, (2.0 * PAD - 2.0 + all).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.work else { return };
    if w.small() {
        return small(ui, w);
    }
    let sh = ui.p.shared();
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 2.0;
    if heading(w) {
        let mut head = a.cut_top(32.0).cut_top(24.0);
        // Some questions can only be left with the cross of the window.
        let way_out = w.w.jobs.iter().any(|j| j.cancel.is_some() || j.halt.iter().flat_map(|h| &h.buttons).any(|b| b.id.contains("Cancel")));
        if !way_out {
            ui.icon_button(head.cut_right(28.0).center(28.0, 28.0).offset(6.0, 0.0), g::CLOSE, tr("Cancel"), Act::WorkStop);
        }
        ui.text(&w.w.title, head, TITLE, 700, c.text);
    }
    let mut picture = w.picture.as_ref();
    for (i, j) in w.w.jobs.iter().enumerate() {
        if i > 0 {
            let gap = a.cut_top(APART);
            ui.p.fill(rect(gap.x, gap.cy(), gap.w, 1.0), 0.0, c.line);
        }
        let r = a.cut_top(job_high(sh, j, w.picture.is_some()));
        match &j.halt {
            Some(h) => halt(ui, r, j, h, picture.take()),
            None => runs(ui, r, j, w.bars[i]),
        }
    }
}

fn bar(ui: &mut Ui, r: Rect, v: f32, paused: bool) {
    let c = ui.c;
    ui.p.fill(r, r.h / 2.0, c.track);
    if v > 0.0 {
        ui.p.fill(rect(r.x, r.y, (r.w * v).max(r.h), r.h), r.h / 2.0, if paused { c.dim } else { c.accent });
    }
}

fn runs(ui: &mut Ui, mut a: Rect, j: &Job, v: f32) {
    let (c, sh) = (ui.c, ui.p.shared());
    let title = a.cut_top(about_high(sh, j));
    ui.p.clip(title);
    ui.p.text(&j.about, title, smooth_compose::painter::TextStyle { size: TITLE, weight: 700, align: smooth_compose::painter::Align::Left, color: c.text, wrap: true });
    ui.p.unclip();
    a.cut_top(4.0);
    let line = a.cut_top(20.0);
    ui.text(&j.summary, line, 13.0, 600, c.dim);
    ui.right(&j.speed, line, 13.0, 400, c.dim);
    a.cut_top(12.0);
    bar(ui, a.cut_top(BAR), v, j.paused);
    a.cut_top(12.0);
    for (l, t) in &j.rows {
        let mut r = a.cut_top(ROW);
        let l = l.trim_end_matches([':', ' ']);
        let w = sh.measure(l, 13.0, 400, None).0.ceil() + 14.0;
        ui.text(l, r.cut_left(w), 13.0, 400, c.dim);
        ui.right(t, r, 13.0, 500, c.text);
    }
    let mut low = a.cut_bottom(PRESS);
    let n = [&j.pause, &j.cancel].into_iter().flatten().count().max(1) as f32;
    let w = (low.w - GAP * (n - 1.0)) / n;
    let (glyph, label) = if j.paused { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
    for (b, glyph, label) in [(&j.pause, glyph, label), (&j.cancel, g::CLOSE, tr("Cancel"))] {
        let Some(b) = b else { continue };
        let r = low.cut_left(w);
        low.cut_left(GAP);
        if b.enabled {
            ui.button(r, Some(glyph), label, if j.paused && glyph == g::PLAY { Kind::Primary } else { Kind::Normal }, Act::Work(j.id.clone(), b.id.clone()));
        } else {
            ui.p.fill(r, 14.0, c.track);
            ui.center(label, r, 13.0, 600, c.dim.alpha(0.4));
        }
    }
}

fn halt(ui: &mut Ui, mut a: Rect, j: &Job, h: &Halt, picture: Option<&std::rc::Rc<smooth_compose::Bitmap>>) {
    let (c, sh) = (ui.c, ui.p.shared());
    let mut low = a.cut_bottom(ask::presses(sh, &labels(h)));
    let (text, pic, end) = places(sh, h, picture.is_some());
    if let (Some(b), Some(r)) = (picture, pic) {
        ui.p.image_fit(b, r.offset(a.x, a.y), 1.0);
    }
    for (i, r) in text.into_iter().enumerate() {
        ui.para(&h.text[i], r.offset(a.x, a.y), SIZE, if i == 0 { c.text } else { c.dim });
    }
    if let Some((b, on)) = &h.tick {
        let r = rect(a.x - 8.0, a.y + end + 8.0, a.w + 16.0, TICK);
        ask::tick(ui, r, &b.label, *on, b.focus, b.enabled.then(|| Act::Work(j.id.clone(), b.id.clone())));
    }
    let beside = ask::side_by_side(sh, &labels(h));
    let n = h.buttons.len().max(1) as f32;
    let w = (low.w - GAP * (n - 1.0)) / n;
    // The one Enter presses. While another window has the keyboard that is none of them, and the first is what Windows offers.
    let main = h.buttons.iter().position(|b| b.focus).unwrap_or(0);
    for (i, b) in h.buttons.iter().enumerate() {
        let r = if beside { low.cut_left(w) } else { low.cut_top(PRESS) };
        if beside {
            low.cut_left(GAP);
        } else {
            low.cut_top(GAP);
        }
        if b.enabled {
            ui.button(r, None, &b.label, if i == main { Kind::Primary } else { Kind::Normal }, Act::Work(j.id.clone(), b.id.clone()));
        } else {
            ui.p.fill(r, 14.0, c.track);
            ui.center(&b.label, r, 13.0, 600, c.dim.alpha(0.4));
        }
    }
}

/// While the user does something else.
fn small(ui: &mut Ui, w: &crate::work::Worked) {
    let c = ui.c;
    let Some(j) = w.w.jobs.first() else { return };
    let all = ui.p.area();
    // Several of them are one number here.
    let v = w.bars.iter().sum::<f32>() / w.bars.len() as f32;
    let mut a = all.inset(14.0, 10.0);
    let r = a.cut_left(44.0);
    ui.p.ring(r.cx(), r.cy(), 18.0, 4.0, v, if j.paused { c.dim } else { c.accent }, c.track);
    // It waits for an answer.
    let words = j.halt.as_ref().and_then(|h| h.text.first());
    let inside = if words.is_some() { "?".into() } else { format!("{}", (v * 100.0).round() as u32) };
    ui.center(&inside, r, 12.0, 700, c.text);
    a.cut_left(12.0);
    let mut a = a.center(a.w, 40.0);
    ui.text(&j.about, a.cut_top(21.0), 13.5, 700, c.text);
    ui.text(words.unwrap_or(&j.summary), a, 12.5, 400, c.dim);
    ui.spot(all, &w.w.title, 28.0, Act::WorkFront);
}
