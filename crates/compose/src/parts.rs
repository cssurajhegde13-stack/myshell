//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, span, ui_color};
use crate::painter::TextStyle;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    /// Over and over; with `once` a single time in so many seconds, and then it stays at its end.
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle, once: Option<f32>) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            if once.is_none() {
                p.text(text, rect(SOFT + one, 0.0, one, h), style);
            }
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go, far) = match once {
            // The last letter comes to a stop before the soft edge.
            Some(s) => ((s * 0.2).min(0.9), (s * 0.6).max(0.4), (one - 36.0 + SOFT - w * 0.9).max(0.0)),
            None => (3.0, one / 32.0, one),
        };
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(far * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        if once.is_none() {
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        }
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
#[allow(clippy::too_many_arguments)]
pub fn soft_edges(gfx: &Gfx, on: &SpriteVisual, brush: &CompositionSurfaceBrush, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(brush)?;
    b.SetMask(&g)?;
    on.SetBrush(&b)
}

/// Seconds since the program started, for whatever has to go on while nobody looks.
pub fn clock() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}
/// A part of a line that is being sung: from when to when, in seconds of the song, and where it stands in the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub from: f64,
    pub to: f64,
    pub r: Rect,
}
/// The line that is being sung. Without steps all of it is lit.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub r: Rect,
    pub text: String,
    pub style: TextStyle,
    pub steps: Vec<Step>,
    /// What the clock said when the song began, or where the song stands still.
    pub since: std::result::Result<f64, f64>,
}
impl Line {
    fn now(&self) -> f64 {
        self.since.map_or_else(|t| t, |zero| clock() - zero)
    }
    pub fn same_words(&self, o: &Line) -> bool {
        (self.r, &self.text, self.style, &self.steps) == (o.r, &o.text, o.style, &o.steps)
    }
    /// The same at the same time. Players are never quite sure where they are.
    pub fn same(&self, o: &Line) -> bool {
        let near = match (self.since, o.since) {
            (Ok(a), Ok(b)) | (Err(a), Err(b)) => (a - b).abs() < 0.08,
            _ => false,
        };
        near && self.same_words(o)
    }
    /// The rows with their steps.
    fn rows(&self) -> Vec<&[Step]> {
        self.steps.chunk_by(|a, b| (a.r.y - b.r.y).abs() < 1.0).collect()
    }
    /// Paint it as it is right now.
    pub fn still(&self, p: &mut crate::Painter) {
        let r = self.r;
        if self.steps.is_empty() {
            return p.text(&self.text, r, self.style);
        }
        let now = self.now();
        for row in self.rows() {
            let x = path(row).iter().rev().find(|k| k.0 <= now).map_or(0.0, |k| k.1);
            p.clip(rect(r.x, r.y + row[0].r.y, x, row[0].r.h));
            p.text(&self.text, r, self.style);
            p.unclip();
        }
    }
}
/// When the light is where in a row.
fn path(row: &[Step]) -> Vec<(f64, f32)> {
    let mut out = vec![];
    for (i, s) in row.iter().enumerate() {
        out.push((s.from, s.r.x));
        // Up to the next word, or there would be a jump over the space.
        out.push((s.to, row.get(i + 1).map_or(s.r.right(), |n| n.r.x)));
    }
    out
}
/// Lights up a line word by word on top of the dim one. The compositor moves the light.
pub struct Sung {
    pub visual: ContainerVisual,
    text: Layer,
}
impl Sung {
    pub fn new(gfx: &Rc<Gfx>, scale: f32, line: &Line) -> Result<Sung> {
        /// How wide the edge of the light is, for the size of the letters.
        const SOFT: f32 = 0.9;
        let (c, k) = (&gfx.compositor, scale);
        let visual = c.CreateContainerVisual()?;
        visual.SetOffset(v3((line.r.x * k).round(), (line.r.y * k).round()))?;
        let text = gfx.layer()?;
        text.paint(line.r.w, line.r.h, k, |p| p.text(&line.text, p.area(), line.style))?;
        let rows = line.rows();
        if rows.is_empty() {
            visual.Children()?.InsertAtTop(&text.visual)?;
            return Ok(Sung { visual, text });
        }
        let (now, soft) = (line.now(), (line.style.size * SOFT * k).round());
        for row in rows {
            let (x0, x1) = (row[0].r.x * k, row[row.len() - 1].r.right() * k);
            // The soft edge lies before the first letter when it begins and behind the last one when it ends.
            let keys: Vec<(f64, f32)> = path(row).into_iter().map(|(t, x)| (t - now, x * k + soft * ((x * k - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0))).collect();
            let r = rect(0.0, (row[0].r.y * k).floor(), (line.r.w * k).ceil(), (row[0].r.h * k).ceil());
            let (v, words) = text.part(r)?;
            v.SetOffset(v3(r.x, r.y))?;
            let g = c.CreateLinearGradientBrush()?;
            g.SetMappingMode(CompositionMappingMode::Absolute)?;
            g.SetStartPoint(v2(-soft, 0.0))?;
            g.SetEndPoint(v2(0.0, 0.0))?;
            for (at, a) in [(0.0, 1.0), (1.0, 0.0)] {
                g.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(Color::WHITE.alpha(a)))?)?;
            }
            let past = keys.iter().rposition(|k| k.0 <= 0.0);
            let here = match past {
                None => keys[0].1,
                Some(i) => keys.get(i + 1).map_or(keys[i].1, |n| keys[i].1 + (n.1 - keys[i].1) * (-keys[i].0 / (n.0 - keys[i].0).max(1e-6)) as f32),
            };
            // Before the first word nothing is lit, not even the edge.
            g.SetOffset(v2(here, 0.0))?;
            let to_come: Vec<_> = keys.iter().filter(|k| k.0 > 0.0).collect();
            if let Some(end) = to_come.last().filter(|_| line.since.is_ok()).map(|k| k.0) {
                let a = c.CreateScalarKeyFrameAnimation()?;
                let linear = c.CreateLinearEasingFunction()?;
                a.InsertKeyFrame(0.0, here)?;
                let mut last = 0.0;
                for key in to_come {
                    // Two at the same time would be an error.
                    last = ((key.0 / end) as f32).max(last + 1e-4).min(1.0);
                    a.InsertKeyFrameWithEasingFunction(last, key.1, &linear)?;
                }
                a.SetDuration(span(Duration::from_secs_f64(end.max(0.01))))?;
                g.StartAnimation(h!("Offset.X"), &a)?;
            }
            let b = c.CreateMaskBrush()?;
            b.SetSource(&words)?;
            b.SetMask(&g)?;
            v.SetBrush(&b)?;
            visual.Children()?.InsertAtTop(&v)?;
        }
        Ok(Sung { visual, text })
    }
    pub fn stale(&self) -> bool {
        self.text.stale()
    }
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32) -> Result<()> {
        let c = v.Compositor()?;
        let near = "Max(0, 1 - Abs(this.Target.Offset.X + this.Target.Size.X / 2 - l.x) / r)";
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}
