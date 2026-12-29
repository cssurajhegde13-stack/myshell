//! Drawing on a picture, in the open dock.
use crate::state::*;
use crate::ui::*;
use smooth_compose::Painter;
use smooth_core::color::rgb;
use smooth_core::i18n::tr;
use smooth_core::sketch::{Mark, Sketch, Tool, COLORS, SIZES};
use smooth_core::{rect, Rect};
use smooth_platform::image::Pixels;

const PAD: f32 = 16.0;
const BAR: f32 = 40.0;
const GAP: f32 = 12.0;
/// The tools have to fit.
const LEAST: f32 = 680.0;
const WEIGHT: u16 = 600;

/// How large the picture is shown: whole, but a small one is not blown up much.
fn shown(ctx: Ctx, w: f32, h: f32) -> (f32, f32) {
    let room = ((ctx.w * 0.8).min(ctx.w - 24.0) - 2.0 * PAD, ctx.h - 110.0 - 2.0 * (PAD + BAR + GAP));
    let k = (room.0 / w.max(1.0)).min(room.1.max(80.0) / h.max(1.0)).min(2.0);
    ((w * k).round().max(1.0), (h * k).round().max(1.0))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (w, h) = st.drawing.as_ref().map_or((600.0, 340.0), |d| shown(ctx, d.sketch.w, d.sketch.h));
    (w.max(LEAST - 2.0 * PAD).min(ctx.w - 24.0 - 2.0 * PAD) + 2.0 * PAD, h + 2.0 * (PAD + BAR + GAP))
}

fn name(t: Tool) -> &'static str {
    match t {
        Tool::Pen => "Pen",
        Tool::Marker => "Highlighter",
        Tool::Arrow => "Arrow",
        Tool::Box => "Box",
        Tool::Text => "Text",
        Tool::Hide => "Hide a part",
    }
}
fn sign(ui: &Ui, t: Tool, r: Rect) {
    let c = ui.c.text;
    let a = r.center(14.0, 14.0);
    match t {
        Tool::Pen => ui.p.icon(g::PEN, r, 16.0, c),
        Tool::Marker => ui.p.icon(g::MARKER, r, 16.0, c),
        Tool::Text => ui.p.icon(g::TEXT, r, 15.0, c),
        Tool::Arrow => {
            ui.p.line(&[(a.x, a.bottom()), (a.right(), a.y)], 1.8, c, false);
            ui.p.line(&[(a.x + 5.0, a.y), (a.right(), a.y), (a.right(), a.y + 9.0)], 1.8, c, false);
        }
        Tool::Box => ui.p.stroke(a.inset(-1.0, 0.5), 3.0, 1.7, c),
        Tool::Hide => {
            for i in 0..9 {
                let q = rect(a.x + (i % 3) as f32 * 5.0, a.y + (i / 3) as f32 * 5.0, 4.4, 4.4);
                ui.p.fill(q, 1.0, c.alpha(if i % 2 == 0 { 1.0 } else { 0.45 }));
            }
        }
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(d) = &st.drawing else { return };
    let s = &d.sketch;
    let mut a = ui.p.area().inset(PAD, PAD);

    // With what.
    let mut top = a.cut_top(BAR);
    a.cut_top(GAP);
    ui.icon_button(top.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Close"), Act::Close).tip = Some("Close. What you drew stays until you open another picture".into());
    top.cut_right(8.0);
    for (glyph, label, act, on) in [(g::REDO, "Do it again", Draw::Redo, s.can_redo()), (g::UNDO, "Undo", Draw::Undo, !s.marks.is_empty())] {
        let r = top.cut_right(36.0).center(34.0, 34.0);
        if on {
            ui.icon_button(r, glyph, label, Act::Draw(act)).tip = Some(label.into());
        } else {
            ui.p.icon(glyph, r, 15.0, c.faint.alpha(0.35));
        }
    }
    let tools = top.cut_left(Tool::ALL.len() as f32 * 40.0 + 4.0);
    ui.p.fill(tools, 13.0, c.well);
    for (t, r) in Tool::ALL.into_iter().zip(tools.inset(2.0, 2.0).columns(Tool::ALL.len(), 2.0)) {
        if t == s.tool {
            ui.p.fill(r, 11.0, c.raised);
        }
        sign(ui, t, r);
        let b = ui.spot(r, name(t), 11.0, Act::Draw(Draw::With(t)));
        b.role = Role::Radio(t == s.tool);
        b.tip = Some(name(t).into());
    }
    if s.tool != Tool::Hide {
        top.cut_left(16.0);
        for (i, v) in COLORS.iter().enumerate() {
            let r = top.cut_left(28.0);
            ui.p.circle(r.cx(), r.cy(), 9.0, rgb(*v));
            ui.p.stroke(r.center(18.0, 18.0), 9.0, 1.0, c.line);
            if i == s.color {
                ui.p.stroke(r.center(25.0, 25.0), 12.5, 2.0, c.text);
            }
            let b = ui.spot(r.center(27.0, 27.0), COLOR_NAMES[i], 13.5, Act::Draw(Draw::Color(i)));
            b.role = Role::Radio(i == s.color);
        }
        top.cut_left(12.0);
        for (i, label) in ["Thin", "Middle", "Thick"].into_iter().enumerate().take(SIZES) {
            let r = top.cut_left(32.0).center(30.0, 30.0);
            if i == s.thick {
                ui.p.fill(r, 10.0, c.raised);
            }
            ui.p.circle(r.cx(), r.cy(), 2.5 + 2.0 * i as f32, c.text);
            ui.spot(r, label, 10.0, Act::Draw(Draw::Thick(i))).role = Role::Radio(i == s.thick);
        }
    } else {
        top.cut_left(16.0);
        ui.text("Drag over what nobody should see", top, 12.5, 400, c.dim);
    }

    // What to do with it.
    let mut foot = a.cut_bottom(BAR).inset(0.0, 2.0);
    a.cut_bottom(GAP);
    let b = ui.button(foot.cut_right(112.0), Some(g::COPY), tr("Copy"), Kind::Primary, Act::Draw(Draw::Copy));
    b.tip = Some("Copy the picture, to paste it anywhere (Ctrl+C)".into());
    foot.cut_right(8.0);
    let b = ui.button(foot.cut_right(96.0), Some(g::SAVE), "Save", Kind::Normal, Act::Draw(Draw::Save));
    b.tip = Some("Save it with your screenshots (Ctrl+S)".into());
    let b = ui.button(foot.cut_left(124.0), Some(g::TEXT), "Copy text", Kind::Normal, Act::Draw(Draw::Words));
    b.tip = Some("Copy the words in this picture".into());
    foot.cut_left(8.0);
    let b = ui.icon_button(foot.cut_left(36.0).center(34.0, 34.0), g::WINDOW, "Open in the Snipping Tool", Act::EditOutside(d.path.clone()));
    b.tip = Some("Open in the Snipping Tool, for example to crop it".into());

    let r = a.center(a.w.min(s.w / s.h * a.h).round(), a.h.min(s.h / s.w * a.w).round());
    let Some(b) = &d.picture else { return };
    ui.p.image(b, r, 4.0, 1.0);
    ui.p.clip(r);
    ui.p.zoomed(r, (s.w, s.h), |p| marks(p, s, &d.squares));
    ui.p.unclip();
    ui.p.stroke(r.inset(-1.0, -1.0), 5.0, 1.0, c.line);
    if let Some(m) = s.writing() {
        let k = r.w / s.w;
        let (x, y) = m.points[0];
        let before: String = m.text.chars().take(st.drafts.get(&Field::Sketch).map_or(0, |t| t.caret)).collect();
        let x = x + ui.p.measure(&before, m.size, WEIGHT);
        // It may have been written beyond the edge.
        ui.out.caret = Some(rect(r.x + (x * k).min(r.w), r.y + (y - m.size * 0.62) * k, 2.0, m.size * 1.24 * k));
    }
    let b = ui.spot(r, "The picture, to draw on", 4.0, Act::Draw(Draw::Here));
    b.glow = None;
}
const COLOR_NAMES: [&str; 7] = ["Red", "Orange", "Yellow", "Green", "Blue", "White", "Black"];

/// Everything that was drawn, on an area of the size of the picture. `squares` is the picture, one pixel for each square.
pub fn marks(p: &mut Painter, s: &Sketch, squares: &Pixels) {
    for m in &s.marks {
        let col = rgb(COLORS[m.color]);
        match m.tool {
            Tool::Pen => p.line(&m.points, m.size, col, true),
            Tool::Marker => p.line(&m.points, m.size, col.alpha(0.4), true),
            Tool::Arrow => {
                p.line(&m.points, m.size, col, false);
                if let (Some([a, b]), Some(tip)) = (m.head(), m.points.last()) {
                    p.line(&[a, *tip, b], m.size, col, false);
                }
            }
            Tool::Box => p.stroke(m.span().inset(-m.size / 2.0, -m.size / 2.0), m.size * 1.6, m.size, col),
            Tool::Text => {
                let (x, y) = m.points[0];
                let w = p.measure(&m.text, m.size, WEIGHT) + m.size;
                p.text(&m.text, rect(x, y - m.size, w, m.size * 2.0), Ui::style(m.size, WEIGHT, col, smooth_compose::Align::Left));
            }
            Tool::Hide => hide(p, s, m, squares),
        }
    }
}
fn hide(p: &Painter, s: &Sketch, m: &Mark, squares: &Pixels) {
    let a = m.cover();
    let (nx, ny) = (squares.w as usize, squares.h as usize);
    if nx == 0 || ny == 0 {
        return;
    }
    let (w, h) = (s.w / nx as f32, s.h / ny as f32);
    let (x0, x1) = ((a.x / w) as usize, ((a.right() / w).ceil() as usize).min(nx));
    let (y0, y1) = ((a.y / h) as usize, ((a.bottom() / h).ceil() as usize).min(ny));
    // Under the squares, whose edges may let a little through.
    p.fill(a, 0.0, rgb(0x808080));
    for y in y0..y1 {
        for x in x0..x1 {
            let q = &squares.bgra[(y * nx + x) * 4..][..3];
            let (l, t) = ((x as f32 * w).round().max(a.x), (y as f32 * h).round().max(a.y));
            let (r, b) = (((x + 1) as f32 * w).round().min(a.right()), ((y + 1) as f32 * h).round().min(a.bottom()));
            p.fill(rect(l, t, r - l, b - t), 0.0, rgb((q[2] as u32) << 16 | (q[1] as u32) << 8 | q[0] as u32));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_panel_fits_and_the_picture_keeps_its_shape() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (sw, sh) in [(1920.0, 1080.0), (1280.0, 720.0), (3840.0, 1600.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w: sw, h: sh };
            for (w, h) in [(1920, 1080), (20, 20), (4000, 100), (100, 4000), (3840, 2160)] {
                st.drawing = Some(Drawing::new(String::new(), &Pixels { w, h, bgra: vec![0; (w * h * 4) as usize] }));
                let s = size(&st, ctx);
                assert!(s.0 <= sw - 24.0 && s.1 <= sh - 24.0 && s.0 >= LEAST, "{w}x{h} on {sw}: {s:?}");
                let p = shown(ctx, w as f32, h as f32);
                assert!(p.0 <= s.0 - 2.0 * PAD + 0.5 && p.1 <= s.1 - 2.0 * (PAD + BAR + GAP) + 0.5);
            }
        }
    }
}
