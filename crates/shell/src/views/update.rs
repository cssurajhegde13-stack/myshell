//! A new version: what it is about, what is new, improved, fixed or removed in it, and the button that brings it.
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::release::{Kind as Change, Release, Version};
use smooth_core::{color::Color, rect, Rect};

const W: f32 = 440.0;
const PAD: f32 = 22.0;
const HEAD: f32 = 46.0;
const FOOT: f32 = 38.0;
/// The notes scroll when there are more than fit in here.
const NOTES: f32 = 340.0;

enum Line<'a> {
    About(&'a str),
    Head(Change, usize),
    Item(Change, &'a str),
}
/// Each line with its place in a column of this width, and the height of them all.
fn places<'a>(sh: &Shared, r: &'a Release, w: f32) -> (Vec<(Line<'a>, Rect)>, f32) {
    let mut v: Vec<(Line, Rect)> = vec![];
    let mut y = 0.0;
    let mut add = |l: Line<'a>, x: f32, h: f32, gap: f32| {
        y += if v.is_empty() { 0.0 } else { gap };
        v.push((l, rect(x, y, w - x, h)));
        y += h;
    };
    let high = |t: &str, w: f32| sh.measure(t, 13.0, 400, Some(w)).1.ceil();
    if !r.notes.about.is_empty() {
        add(Line::About(&r.notes.about), 0.0, high(&r.notes.about, w), 0.0);
    }
    for (k, items) in &r.notes.changes {
        add(Line::Head(*k, items.len()), 0.0, 24.0, 16.0);
        for t in items {
            add(Line::Item(*k, t), 32.0, high(t, w - 32.0), 7.0);
        }
    }
    (v, y)
}
fn look(ui: &Ui, k: Change) -> (char, Color) {
    let c = ui.c;
    match k {
        Change::New => (g::ADD, c.accent),
        Change::Better => (g::UP, c.warn),
        Change::Fixed => (g::CHECK, c.good),
        Change::Gone => (g::DELETE, c.bad),
    }
}
/// Room for what went wrong, if something did.
fn trouble(st: &State, sh: &Shared) -> f32 {
    match &st.update.stage {
        Stage::Failed(e) => 16.0 + sh.measure(e, 12.5, 400, Some(W - 2.0 * PAD)).1.ceil().min(68.0),
        _ => 0.0,
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let notes = st.update.release.as_ref().map_or(0.0, |r| places(sh, r, W - 2.0 * PAD).1);
    let notes = if notes > 0.0 { notes.min(NOTES) + 16.0 } else { 0.0 };
    (W, (PAD + HEAD + notes + trouble(st, sh) + 18.0 + FOOT + PAD - 4.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let u = &st.update;
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 26.0, head.y - 4.0, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    mark(ui, head.cut_left(40.0).center(38.0, 38.0));
    head.cut_left(14.0);
    let own = Version::own();
    let newer = u.newer().is_some();
    let shown = u.release.as_ref().map_or(own, |r| r.version);
    ui.text(&format!("{} {shown}", smooth_core::APP), rect(head.x, head.y + 1.0, head.w, 25.0), 19.0, 600, c.text);
    let sub = match (&u.stage, newer) {
        (_, true) => {
            let have = tr("You have {}").replace("{}", &own.to_string());
            match u.release.as_ref().map_or(0, |r| r.versions) {
                0 | 1 => have,
                n => format!("{have} · {n} versions behind"),
            }
        }
        (Stage::Looking, _) => tr("Looking for a new version…").into(),
        _ => tr("This is the newest version").into(),
    };
    ui.text(&sub, rect(head.x, head.y + 26.0, head.w, 18.0), 12.5, 400, c.dim);

    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(18.0);
    if let Stage::Failed(e) = &u.stage {
        let r = a.cut_bottom(trouble(st, ui.p.shared()));
        ui.para(e, rect(r.x, r.y + 16.0, r.w, r.h - 16.0), 12.5, c.bad);
    }
    if let Some(r) = &u.release {
        a.cut_top(16.0);
        let h = places(ui.p.shared(), r, a.w).1;
        if h > 0.0 {
            ui.out.body = Some((a, h));
        }
        if !u.busy() {
            let label = tr("All changes");
            let w = ui.p.measure(label, 13.0, 600) + 26.0;
            // The words, not the invisible button, line up with what is above.
            foot.x -= 13.0;
            foot.w += 13.0;
            ui.button(foot.cut_left(w), None, label, Kind::Quiet, Act::Url(r.page.clone()));
        }
    }
    let part = match u.stage {
        Stage::Fetching(v) => Some((v, tr("Fetching the new version"))),
        Stage::Ready => Some((1.0, tr("Starting it"))),
        _ => None,
    };
    if let Some((v, label)) = part {
        // The button has become as wide as the work is long, and fills up.
        let r = foot;
        let done = r.w * v;
        for (x, w, back, ink) in [(done, r.w - done, c.track, c.text), (0.0, done, c.accent, c.on_accent)] {
            ui.p.clip(rect(r.x + x, r.y, w, r.h));
            ui.p.fill(r, 14.0, back);
            ui.center(label, r, 13.0, 600, ink);
            ui.p.unclip();
        }
        ui.spot(r, label, 14.0, Act::None).glow = None;
        return;
    }
    let mut last = |label: &str, kind, act| {
        let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
        ui.button(foot.cut_right(w), None, label, kind, act);
        foot.cut_right(6.0);
    };
    if newer {
        last(if matches!(u.stage, Stage::Failed(_)) { tr("Try again") } else { tr("Update now") }, Kind::Primary, Act::Update);
        last(tr("Not now"), Kind::Quiet, Act::Close);
    } else {
        last(tr("Close"), Kind::Normal, Act::Close);
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(r) = &st.update.release else { return };
    let w = ui.p.area().w;
    for (l, at) in places(ui.p.shared(), r, w).0 {
        match l {
            Line::About(t) => drop(ui.para(t, at, 13.0, c.text)),
            Line::Head(k, n) => {
                let (icon, ink) = look(ui, k);
                let b = rect(at.x, at.y, 22.0, 22.0);
                ui.p.fill(b, 11.0, ink.alpha(0.18));
                ui.p.icon(icon, b, 11.0, ink);
                ui.text(k.name(), rect(at.x + 32.0, at.y, at.w - 72.0, 22.0), 13.5, 600, c.text);
                ui.right(&n.to_string(), rect(at.right() - 40.0, at.y, 34.0, 22.0), 12.5, 600, c.dim);
            }
            Line::Item(k, t) => {
                let ink = look(ui, k).1;
                ui.p.circle(11.0, at.y + 9.0, 2.2, ink);
                ui.para(t, at, 13.0, c.text);
            }
        }
    }
}
