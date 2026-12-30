//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::behind::Both;
use crate::effect::Effect;
use crate::gfx::Gfx;
use crate::play::Away;
use smooth_motion::{Animated, Spring, Ways};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The same, resting while the glass moves.
    Deep,
    /// The same with livelier colours, and with a thick edge where they come through untinted.
    Frosted,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    /// Nothing at all: what is behind the window is seen as it is, and only the edge bends the light.
    Clear,
    /// Hardly blurred at all, and bent at the edge.
    Liquid(Rc<Both>),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow: CompositionNineGridBrush,
    pub shadow_reach: f32,
    /// Where the inside of tall glass is, away from the curved edge.
    inside: Option<CompositionNineGridBrush>,
    /// How much of the tint is where, if it is not the same everywhere, and the glow at the edge that goes with it.
    frost: Option<(CompositionNineGridBrush, CompositionNineGridBrush)>,
    /// What gathers towards the edge of liquid glass.
    milk: Option<CompositionNineGridBrush>,
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        // These two hardly throw any.
        let strength = match backdrop {
            Backdrop::Liquid(_) => strength * 0.4,
            Backdrop::Deep => strength * 0.3,
            _ => strength,
        };
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let nine = |n: u32, inset: f32, px: &[u8]| -> Result<CompositionNineGridBrush> {
            let layer = gfx.layer()?;
            layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, px))?;
            layer.stretch()?;
            let nine = gfx.compositor.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(layer.brush())?;
            Ok(nine)
        };
        let shadow = nine(n, inset, &shadow_pixels(n, reach, corner, strength, matches!(backdrop, Backdrop::Clear | Backdrop::Frosted | Backdrop::Deep | Backdrop::Liquid(_))))?;
        // Painted once and stretched: shapes that change with the glass would be worked out anew for every picture.
        let m = corner as u32 * 2 + 2;
        let frost = if matches!(backdrop, Backdrop::Frosted) {
            let ring = |f: fn(f32) -> f32| nine(m, corner, &ring_pixels(m, corner, 8.0 * scale, f));
            Some((ring(tinted)?, ring(glowing)?))
        } else {
            None
        };
        let (inside, milk) = if matches!(backdrop, Backdrop::Liquid(_)) {
            let wide = (crate::liquid::FRAME * scale).round();
            let m = wide as u32 * 2 + 2;
            (Some(nine(m, wide, &ring_pixels(m, wide, wide, deep))?), Some(nine(m, wide, &ring_pixels(m, wide, 8.8 * scale, thinning))?))
        } else {
            (None, None)
        };
        Ok(GlassStyle { backdrop, shadow, shadow_reach: reach, inside, frost, milk })
    }
}

/// `hollow`: none of it under the glass, where it would be seen.
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32, hollow: bool) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let seen = if hollow { (d + 0.5).clamp(0.0, 1.0) * 0.6 } else { 1.0 };
            let a = ((soft + tight) * strength * seen).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// How strong the tint of frosted glass is from its edge, 0, to where the edge ends, 1.
fn tinted(t: f32) -> f32 {
    0.1 + 0.9 * t * t * (3.0 - 2.0 * t)
}
/// The same for the glow of the edge.
fn glowing(t: f32) -> f32 {
    (1.0 - t).powi(2)
}
/// All of it at the edge, and evenly less.
fn thinning(t: f32) -> f32 {
    1.0 - t
}
/// Nothing over the outer half, then more and more.
fn deep(t: f32) -> f32 {
    let t = ((t - 0.5) * 2.0).max(0.0);
    t * t * (3.0 - 2.0 * t)
}
/// White, as strong as `f` says over the last `edge` pixels.
fn ring_pixels(n: u32, corner: f32, edge: f32, f: fn(f32) -> f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    (0..n * n)
        .flat_map(|i| {
            let at = |v: u32| (v as f32 + 0.5 - half).abs() - half + corner;
            let (qx, qy) = (at(i % n), at(i / n));
            let deep = corner - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
            [(f((deep / edge).clamp(0.0, 1.0)) * 255.0).round() as u8; 4]
        })
        .collect()
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

/// The pictures it is made of, the pixels of a unit of the interface, all that takes one in, and what shows it.
type Lens = (Rc<Both>, f32, Vec<CompositionVisualSurface>, Rc<Visual>);

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    /// The two colours of it, top and bottom.
    stain: RefCell<Option<CompositionLinearGradientBrush>>,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    /// The thick edge of clear and frosted glass.
    edge: RefCell<Vec<Visual>>,
    /// What is seen through liquid glass, and of what it is made.
    lens: RefCell<Option<Lens>>,
    /// Whether it lies over the windows and not where the bar is.
    high: Cell<bool>,
    /// What is higher than this is a panel.
    tall: Cell<f32>,
}

/// How long clear and liquid glass take to turn soft again once they have arrived.
const LOOK: Duration = Duration::from_millis(220);
/// After something closed, the next thing is often opened at once. It would have to wait for the lenses if they were
/// just coming back.
const LINGER: Duration = Duration::from_millis(600);
const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2), Min(g.r, Min(g.w, g.h) / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2) - 0.5, Min(g.r, Min(g.w, g.h) / 2) - 0.5)"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            stain: RefCell::new(None),
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            edge: RefCell::new(vec![]),
            lens: RefCell::new(None),
            high: Cell::new(false),
            tall: Cell::new(f32::MAX),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Which of the two pictures liquid glass is made of: that of the bar, or that of what lies over the windows.
    pub fn high(&self, on: bool) -> Result<()> {
        if self.high.replace(on) != on {
            if let Some((b, _, pictures, _)) = &*self.lens.borrow() {
                for p in pictures {
                    p.SetSourceVisual(if on { &b.high.visual } else { &b.low.visual })?;
                }
            }
        }
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        if e.to_string_lossy().contains("s.look") {
            x.SetReferenceParameter(h!("s"), &self.gfx.look)?;
        }
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        let (clear, frosted, deep) = (matches!(s.backdrop, Backdrop::Clear), matches!(s.backdrop, Backdrop::Frosted), matches!(s.backdrop, Backdrop::Deep));
        match &s.backdrop {
            Backdrop::Live | Backdrop::Frosted | Backdrop::Deep => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let life = if frosted { 1.9 } else { 1.55 };
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { life } else { life - 0.2 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Clear | Backdrop::Liquid(_) => self.backdrop.SetBrush(None)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        let scale = s.shadow_reach / 34.0;
        let liquid = if let Backdrop::Liquid(b) = &s.backdrop { Some(b) } else { None };
        self.look_through(liquid, scale)?;
        self.edge((clear || liquid.is_some()).then_some(scale), p, s)?;
        for n in [h!("Opacity"), h!("IsVisible")] {
            self.backdrop.StopAnimation(n)?;
        }
        self.backdrop.SetOpacity(1.0)?;
        self.backdrop.SetIsVisible(true)?;
        if s.frost.is_some() || deep {
            // The blur stays while a panel moves. Without it the shade of all glass would change with every click.
            self.tall.set(60.0 * scale);
        }
        if let Some((_, glow)) = &s.frost {
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            let b = c.CreateMaskBrush()?;
            b.SetSource(&self.lamp(p.rim.a * 0.34)?)?;
            b.SetMask(glow)?;
            v.SetBrush(&b)?;
            self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.tint)?;
            self.edge.borrow_mut().push(v.cast()?);
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = clear || frosted || deep || matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let tint = self.falls(p.tint.0, p.tint.1)?;
        if let Some((inside, _)) = &s.frost {
            let b = c.CreateMaskBrush()?;
            b.SetSource(&tint)?;
            b.SetMask(inside)?;
            self.tint.SetBrush(&b)?;
        } else {
            self.tint.SetBrush(&tint)?;
        }
        self.stain.replace(Some(tint));
        let line = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        line.SetStrokeThickness(if frosted { 1.5 * scale } else { 1.0 })?;
        let rim = if liquid.is_some() {
            self.falls(Color::BLACK.alpha(0.42), Color::BLACK.alpha(0.42))?
        } else if frosted {
            self.lamp(p.rim.a * 1.1)?
        } else {
            self.falls(p.rim, p.rim.alpha(p.rim.a * 0.3))?
        };
        line.SetStrokeBrush(&rim)?;

        self.shadow.SetBrush(&s.shadow)?;
        let r = s.shadow_reach;
        let drop = if clear || frosted || deep || liquid.is_some() { 0.0 } else { (r * 0.18).round() };
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r} + {drop}, 0)")))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)
    }

    /// Give it another tint than the one it was styled with. Everything else stays as it is.
    pub fn dye(&self, tint: (Color, Color), time: Duration) -> Result<()> {
        let stain = self.stain.borrow();
        let Some(stops) = stain.as_ref().map(|b| b.ColorStops()).transpose()? else { return Ok(()) };
        for (i, c) in [tint.0, tint.1].into_iter().enumerate() {
            let stop = stops.GetAt(i as u32)?;
            stop.StopAnimation(h!("Color"))?;
            if time.is_zero() {
                stop.SetColor(ui_color(c))?;
                continue;
            }
            let a = self.gfx.compositor.CreateColorKeyFrameAnimation()?;
            a.InsertKeyFrame(1.0, ui_color(c))?;
            a.SetDuration(span(time))?;
            stop.StartAnimation(h!("Color"), &a)?;
        }
        Ok(())
    }

    /// Liquid glass lies on a picture of what is behind the window, bent at the edge. It is kept while only the
    /// colours change, as they do under a finger on the slider.
    fn look_through(&self, b: Option<&Rc<Both>>, k: f32) -> Result<()> {
        if let (Some(b), Some((was, at, ..))) = (b, &*self.lens.borrow()) {
            if Rc::ptr_eq(b, was) && *at == k {
                return Ok(());
            }
        }
        let kids = self.backdrop.Parent()?.Children()?;
        if let Some((.., v)) = self.lens.take() {
            kids.Remove(&*v)?;
        }
        let Some(b) = b else { return Ok(()) };
        let from = if self.high.get() { &b.high } else { &b.low };
        let (v, pictures) = crate::liquid::lens(&self.gfx.compositor, &|e| self.expr(e), from, k, None)?;
        let v: Rc<Visual> = Rc::new(v.cast()?);
        self.fills(&v)?;
        v.StartAnimation(h!("Opacity"), &self.expr(h!("s.look"))?)?;
        v.SetIsVisible(!self.gfx.shut.get())?;
        kids.InsertAbove(&*v, &self.backdrop)?;
        self.gfx.lenses.borrow_mut().push(Rc::downgrade(&v));
        self.lens.replace(Some((b.clone(), k, pictures, v)));
        Ok(())
    }
    /// As large as the glass, and where it is.
    fn fills(&self, v: &Visual) -> Result<()> {
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)
    }
    /// Clear glass is seen by its edge: there the light of what is behind runs together, and catches the lamp above.
    fn edge(&self, scale: Option<f32>, p: &Palette, s: &GlassStyle) -> Result<()> {
        let inside = s.inside.as_ref();
        let c = &self.gfx.compositor;
        let kids = self.backdrop.Parent()?.Children()?;
        for v in self.edge.take() {
            kids.Remove(&v)?;
        }
        self.tall.set(scale.map_or(f32::MAX, |k| 60.0 * k));
        let Some(k) = scale else { return Ok(()) };
        // All of this goes on top of the picture, if there is one.
        let under: Visual = match &*self.lens.borrow() {
            Some(l) => (*l.3).clone(),
            None => self.backdrop.cast()?,
        };
        // Lines of many widths on top of each other make a band that fades inwards.
        let band = c.CreateShapeVisual()?;
        band.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        let thin = c.CreateColorBrushWithColor(ui_color(Color::WHITE.alpha(0.3)))?.cast()?;
        for i in 1..=7 {
            band.Shapes()?.Append(&self.line(None, i as f32 * 2.6 * k, &thin)?)?;
        }
        let mask = c.CreateVisualSurface()?;
        mask.SetSourceVisual(&band)?;
        mask.StartAnimation(h!("SourceSize"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        let mut edge: Vec<Visual> = vec![];
        if let Ok(behind) = c.CreateHostBackdropBrush() {
            // Two texts on top of each other cannot be read. What is as high as a panel softens what is behind it.
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            let soft = if inside.is_some() { 0.6 } else { (p.tint.0.a * 9.0).min(0.85) };
            let high = format!("Clamp((g.h - {}) / {}, 0, 1) * {soft}", 60.0 * k, 60.0 * k);
            v.StartAnimation(h!("Opacity"), &self.expr(&HSTRING::from(format!("{high} * s.look")))?)?;
            match inside {
                // The edge stays as sharp as it is.
                Some(mask) => {
                    let m = c.CreateSpriteVisual()?;
                    m.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
                    m.SetBrush(mask)?;
                    let drawn = c.CreateVisualSurface()?;
                    drawn.SetSourceVisual(&m)?;
                    drawn.StartAnimation(h!("SourceSize"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
                    let (b, m) = (CompositionEffectSourceParameter::Create(h!("behind"))?, CompositionEffectSourceParameter::Create(h!("inside"))?);
                    let brush = c.CreateEffectFactory(&Effect::within(b.cast()?, m.cast()?))?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    brush.SetSourceParameter(h!("inside"), &c.CreateSurfaceBrushWithSurface(&drawn)?)?;
                    v.SetBrush(&brush)?;
                }
                None => v.SetBrush(&behind)?,
            }
            kids.InsertAbove(&v, &under)?;
            // Not to be seen is not enough: the compositor would still work it out.
            v.StartAnimation(h!("IsVisible"), &self.expr(&HSTRING::from(format!("s.look > 0 && g.h > {}", 60.0 * k)))?)?;
            edge.push(v.cast()?);
            // Stands in for it on the way: as easy to read on, and costs nothing.
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            v.StartAnimation(h!("Opacity"), &self.expr(&HSTRING::from(format!("{high} * (1 - s.look)")))?)?;
            v.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid.alpha(1.0)))?)?;
            kids.InsertAbove(&v, &under)?;
            edge.push(v.cast()?);
            // White text needs something darker than a white page. Only there, and only with some tint allowed. The
            // more of its own tint liquid glass has, the less it needs this.
            let much = if inside.is_some() { 0.5 * (1.0 - p.tint.0.a / 0.6).max(0.0) } else { (p.tint.0.a * 5.5).min(0.5) };
            if much > 0.02 {
                let b = CompositionEffectSourceParameter::Create(h!("behind"))?;
                let brush = c.CreateEffectFactory(&Effect::against(b.cast()?, !p.dark)?)?.CreateBrush()?;
                brush.SetSourceParameter(h!("behind"), &behind)?;
                let v = c.CreateSpriteVisual()?;
                v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
                v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
                v.SetBrush(&brush)?;
                v.StartAnimation(h!("Opacity"), &self.expr(&HSTRING::from(format!("s.look * {}", much)))?)?;
                v.StartAnimation(h!("IsVisible"), &self.expr(h!("s.look > 0"))?)?;
                kids.InsertBelow(&v, &self.tint)?;
                edge.push(v.cast()?);
            }
        }
        if inside.is_some() {
            // The picture itself is bent there.
        } else if let Ok(behind) = c.CreateHostBackdropBrush() {
            let (b, m) = (CompositionEffectSourceParameter::Create(h!("behind"))?, CompositionEffectSourceParameter::Create(h!("band"))?);
            let light = Effect::saturation(b.cast::<IGraphicsEffectSource>()?, 1.9);
            let brush = c.CreateEffectFactory(&Effect::within(light.cast()?, m.cast()?))?.CreateBrush()?;
            brush.SetSourceParameter(h!("behind"), &behind)?;
            brush.SetSourceParameter(h!("band"), &c.CreateSurfaceBrushWithSurface(&mask)?)?;
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            v.SetBrush(&brush)?;
            v.StartAnimation(h!("Opacity"), &self.expr(h!("s.look"))?)?;
            v.StartAnimation(h!("IsVisible"), &self.expr(h!("s.look > 0"))?)?;
            kids.InsertBelow(&v, &self.tint)?;
            edge.push(v.cast()?);
        }
        self.edge.replace(edge);
        if let Some(milk) = &s.milk {
            let v = c.CreateSpriteVisual()?;
            self.fills(&v.cast()?)?;
            let b = c.CreateMaskBrush()?;
            b.SetSource(&c.CreateColorBrushWithColor(ui_color(Color::WHITE.alpha(if p.dark { 0.15 } else { 0.53 })))?)?;
            b.SetMask(milk)?;
            v.SetBrush(&b)?;
            kids.InsertAbove(&v, &self.tint)?;
            self.edge.borrow_mut().push(v.cast()?);
        }
        self.shine(k, p, inside.is_some())
    }
    /// A line of this width along the edge.
    fn line(&self, at: Option<&HSTRING>, width: f32, brush: &CompositionBrush) -> Result<CompositionSpriteShape> {
        let c = &self.gfx.compositor;
        let geo = c.CreateRoundedRectangleGeometry()?;
        if let Some(at) = at {
            geo.StartAnimation(h!("Offset"), &self.expr(at)?)?;
        }
        geo.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        geo.StartAnimation(h!("CornerRadius"), &self.expr(h!("Vector2(Min(g.r, Min(g.w, g.h) / 2), Min(g.r, Min(g.w, g.h) / 2))"))?)?;
        let l = c.CreateSpriteShapeWithGeometry(&geo)?;
        l.SetStrokeThickness(width)?;
        l.SetStrokeBrush(brush)?;
        Ok(l)
    }
    /// Brightest where the lamp shines on it, and where it leaves the glass on the other side.
    fn lamp(&self, much: f32) -> Result<CompositionLinearGradientBrush> {
        let c = &self.gfx.compositor;
        let g = c.CreateLinearGradientBrush()?;
        g.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        g.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
        for (stop, part) in [(0.0, 1.0), (0.34, 0.22), (0.66, 0.16), (1.0, 0.8)] {
            g.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(stop, ui_color(Color::WHITE.alpha(much * part)))?)?;
        }
        Ok(g)
    }
    /// One colour turning into another from top to bottom.
    fn falls(&self, top: Color, bottom: Color) -> Result<CompositionLinearGradientBrush> {
        let c = &self.gfx.compositor;
        let b = c.CreateLinearGradientBrush()?;
        b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(top))?)?;
        b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(bottom))?)?;
        Ok(b)
    }
    /// The light of a lamp above on the edge.
    fn shine(&self, k: f32, p: &Palette, liquid: bool) -> Result<()> {
        let c = &self.gfx.compositor;
        let shine = c.CreateShapeVisual()?;
        shine.SetSize(self.rim.Size()?)?;
        let at = h!("Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)");
        let light: &[(f32, f32)] = if liquid { &[(5.0, if p.dark { 0.9 } else { 1.5 })] } else { &[(14.0, 0.10), (7.0, 0.16), (3.0, 0.75)] };
        for (width, much) in light {
            let g = self.lamp((p.rim.a * much).min(1.0))?;
            shine.Shapes()?.Append(&self.line(Some(at), width * k, &g.cast()?)?)?;
        }
        let kids = self.backdrop.Parent()?.Children()?;
        match self.edge.borrow().last().filter(|_| liquid) {
            Some(milk) => kids.InsertAbove(&shine, milk)?,
            None => kids.InsertAbove(&shine, &self.tint)?,
        }
        self.edge.borrow_mut().push(shine.cast()?);
        Ok(())
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, on: Option<Ways>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        let (height, mut far) = (vals[3].value(now), false);
        for (i, a) in vals.iter_mut().enumerate() {
            let spring = on.map(|w| [w.x, w.y, w.w, w.h, w.r][i]);
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            // Small glass gives way a little all the time, and its edge would flicker.
            let much = if height.max(s.rect.h) > self.tall.get() { 8.0 } else { 24.0 };
            far |= spring.is_some() && (a.value(now) - target[i]).abs() > much;
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        let left = vals.iter().map(|v| v.left(now, 1.5)).max().unwrap_or_default();
        drop(vals);
        if far {
            let closes = s.rect.h <= self.tall.get();
            still(&self.gfx, if closes { left + LINGER } else { left })?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Come from a little way off, growing around `at`.
    pub fn arrive(&self, at: (f32, f32), from: Away, on: Option<Spring>, time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: at.0, Y: at.1, Z: 0.0 })?;
        self.rest_while(time * 2)?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        go(&self.root, h!("Offset.X"), Some(from.x), 0.0, on, Duration::ZERO)?;
        go(&self.root, h!("Offset.Y"), Some(from.y), 0.0, on, Duration::ZERO)?;
        scale(&self.root, Some(from.scale), 1.0, on, Duration::ZERO)
    }
    /// The same way back, and gone.
    pub fn depart(&self, to: Away, time: Duration) -> Result<()> {
        self.pop_out(time)?;
        if time.is_zero() {
            return Ok(());
        }
        for (n, v) in [(h!("Offset.X"), to.x), (h!("Offset.Y"), to.y), (h!("Scale.X"), to.scale), (h!("Scale.Y"), to.scale)] {
            slide(&self.root, n, v, time)?;
        }
        Ok(())
    }
    /// Run together into `end`, and be gone: seen in full for `time`, and then fading for `out`.
    pub fn shrink(&self, end: Shape, ways: Ways, time: Duration, out: Duration) -> Result<()> {
        if !self.visible() {
            return self.hide();
        }
        self.move_to(end, Some(ways))?;
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time + out));
        fade(&self.root, None, 0.0, out, time)
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        self.rest_while(time)?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.rest_while(time + LINGER)?;
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Only panels: tooltips come and go all the time.
    fn rest_while(&self, time: Duration) -> Result<()> {
        if self.target().rect.h > self.tall.get() {
            still(&self.gfx, time)?;
        }
        Ok(())
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Something moves for a while. The parts of clear and liquid glass that look at what is behind the window cost
/// half the pictures per second meanwhile, all of them, wherever they are: they rest until it is over.
pub fn still(gfx: &Gfx, time: Duration) -> Result<()> {
    let end = Instant::now() + time;
    if time.is_zero() || gfx.rests.get().is_some_and(|t| t >= end) {
        return Ok(());
    }
    gfx.rests.set(Some(end));
    let all = time + LOOK;
    let a = gfx.compositor.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, 0.0)?;
    a.InsertKeyFrame(time.as_secs_f32() / all.as_secs_f32(), 0.0)?;
    a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &gfx.compositor.CreateLinearEasingFunction()?)?;
    a.SetDuration(span(all))?;
    gfx.look.StartAnimation(h!("look"), &a)?;
    // The formulas only know of it one picture later, and one more picture of all lenses takes as long as ten others.
    // So does an animation of whether they are to be seen: only this is in time.
    gfx.shut.set(true);
    gfx.lenses.borrow_mut().retain(|v| v.upgrade().is_some_and(|v| v.SetIsVisible(false).is_ok()));
    Ok(())
}
/// Whether the lenses are out of sight at the moment.
pub fn resting(gfx: &Gfx) -> bool {
    gfx.shut.get()
}
/// Let the lenses be seen again once nothing moves, and do something right before. Returns when to call again.
pub fn wake(gfx: &Gfx, now: Instant, before: impl FnOnce()) -> Option<Instant> {
    let end = gfx.rests.get().filter(|_| gfx.shut.get())?;
    if now < end {
        return Some(end);
    }
    gfx.shut.set(false);
    before();
    gfx.lenses.borrow_mut().retain(|v| v.upgrade().is_some_and(|v| v.SetIsVisible(true).is_ok()));
    None
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Take one number of something to a value in this time, from wherever it is.
fn slide(o: &impl Interface, name: &HSTRING, to: f32, time: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    o.StartAnimation(name, &a)
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_tint_of_frosted_glass_fades_out_at_the_edge() {
        let (n, corner) = (46, 22.0);
        let px = ring_pixels(n, corner, 8.0, tinted);
        assert_eq!(px.len(), (n * n * 4) as usize);
        let at = |x: u32, y: u32| px[((y * n + x) * 4) as usize];
        assert_eq!(at(n / 2, n / 2), 255);
        assert!(at(0, n / 2) < 40 && at(0, 0) < 40 && at(n / 2, n - 1) < 40);
        assert!((1..n / 2).all(|x| at(x, n / 2) >= at(x - 1, n / 2)), "never darker again on the way in");
        // The same on both sides.
        assert!((0..n).all(|i| at(i, 3) == at(n - 1 - i, 3) && at(3, i) == at(i, 3)));
        // Where the tint ends, there is no glow left.
        assert_eq!((tinted(1.0), glowing(1.0)), (1.0, 0.0));
    }
}
