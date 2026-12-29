//! The parts of a page on their way in: each is a window onto what is painted, and goes its own way until it is in its
//! place. Then they make room for the page itself. Sizes are physical pixels.
use crate::gfx::{glow, Gfx, Layer};
use crate::glass::{ease, fade, go, scale, span, ui_color};
use crate::painter::Ring;
use crate::parts::soft_edges;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// One of the layers a page is painted on, and where it is on it. Scrolled ones fade out at the edges of their view.
pub struct Strip<'a> {
    pub layer: &'a Layer,
    pub y: f32,
    pub h: f32,
    pub soft: Option<Soft<'a>>,
}
#[derive(Clone, Copy)]
pub struct Soft<'a> {
    pub scroller: &'a Visual,
    pub view: f32,
    pub total: f32,
    pub reach: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub r: Rect,
    /// When it sets out. Without one it is there at once.
    pub after: Option<Duration>,
}

/// How each of them comes in.
#[derive(Clone, Copy, Debug)]
pub struct Rise {
    /// From how far below, and how small.
    pub from: f32,
    pub scale: f32,
    pub on: Option<Spring>,
    pub time: Duration,
}

pub struct Coming {
    host: ContainerVisual,
    visual: ContainerVisual,
    /// Not to be seen until they have arrived.
    hidden: Vec<Visual>,
    places: Vec<Rect>,
    pub until: Instant,
}

impl Coming {
    /// Take the place of the layers, right above `over`.
    pub fn new(gfx: &Gfx, host: &ContainerVisual, over: &Visual, strips: &[Strip], parts: &[Part], how: Rise, halo: Option<(Color, f32)>) -> Result<Coming> {
        let visual = gfx.compositor.CreateContainerVisual()?;
        let mut c = Coming { host: host.clone(), visual, hidden: vec![], places: vec![], until: Instant::now() };
        c.add(gfx, strips, parts, how, halo)?;
        host.Children()?.InsertAbove(&c.visual, over)?;
        for s in strips {
            c.hide(&s.layer.visual.cast()?)?;
        }
        let last = parts.iter().filter_map(|p| p.after).max().unwrap_or_default();
        c.until += last + how.on.map_or(how.time, |s| Duration::from_secs_f32(s.settle(0.008)).max(how.time));
        Ok(c)
    }
    /// Something else that has to wait for them.
    pub fn hide(&mut self, v: &Visual) -> Result<()> {
        v.SetIsVisible(false)?;
        self.hidden.push(v.clone());
        Ok(())
    }
    /// The page changed meanwhile: show what none of the parts would.
    pub fn more(&mut self, gfx: &Gfx, strips: &[Strip], found: &[Rect], how: Rise, halo: Option<(Color, f32)>) -> Result<()> {
        let covers = |a: &Rect, b: &Rect| a.x <= b.x + 2.0 && a.y <= b.y + 2.0 && a.right() >= b.right() - 2.0 && a.bottom() >= b.bottom() - 2.0;
        let new: Vec<Part> = found.iter().filter(|r| !self.places.iter().any(|p| covers(p, r))).map(|r| Part { r: *r, after: Some(Duration::ZERO) }).collect();
        self.add(gfx, strips, &new, Rise { on: None, ..how }, halo)
    }
    fn add(&mut self, gfx: &Gfx, strips: &[Strip], parts: &[Part], how: Rise, halo: Option<(Color, f32)>) -> Result<()> {
        for p in parts {
            let r = p.r;
            let v = gfx.compositor.CreateContainerVisual()?;
            v.SetSize(Vector2 { X: r.w, Y: r.h })?;
            v.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
            v.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: r.h / 2.0, Z: 0.0 })?;
            for s in strips {
                let (top, bottom) = (r.y.max(s.y), r.bottom().min(s.y + s.h));
                if bottom <= top {
                    continue;
                }
                let (w, b) = s.layer.part(rect(r.x, top - s.y, r.w, bottom - top))?;
                w.SetOffset(Vector3 { X: 0.0, Y: top - r.y, Z: 0.0 })?;
                if let Some((col, blur)) = halo {
                    glow(&w, &b, col, blur)?;
                }
                // Only what is at the far end of the view needs it.
                if let Some(f) = s.soft.filter(|f| f.total > f.view && bottom > f.view - f.reach) {
                    soft_edges(gfx, &w, &b, f.scroller, top, f.view, f.total, f.reach)?;
                }
                v.Children()?.InsertAtTop(&w)?;
            }
            if let Some(after) = p.after {
                fade(&v, Some(0.0), 1.0, how.time, after)?;
                if how.on.is_some() {
                    go(&v, h!("Offset.Y"), Some(r.y + how.from), r.y, how.on, after)?;
                    scale(&v, Some(how.scale), 1.0, how.on, after)?;
                }
            }
            self.visual.Children()?.InsertAtTop(&v)?;
            self.places.push(r);
        }
        Ok(())
    }
    /// They are all in their places: the page takes over.
    pub fn finish(self) -> Result<()> {
        for v in &self.hidden {
            v.SetIsVisible(true)?;
        }
        self.host.Children()?.Remove(&self.visual)
    }
}

/// Rings that fill up to their values, each after a while. They are to be put over the empty ones.
pub fn fill(gfx: &Gfx, rings: &[(Ring, Duration)], time: Duration) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let all = c.CreateContainerVisual()?;
    for (r, after) in rings {
        let half = r.radius + r.width;
        let v = c.CreateShapeVisual()?;
        v.SetSize(Vector2 { X: half * 2.0, Y: half * 2.0 })?;
        v.SetOffset(Vector3 { X: r.x - half, Y: r.y - half, Z: 0.0 })?;
        let g = c.CreateEllipseGeometry()?;
        g.SetRadius(Vector2 { X: r.radius, Y: r.radius })?;
        g.SetCenter(Vector2 { X: half, Y: half })?;
        let s = c.CreateSpriteShapeWithGeometry(&g)?;
        // It begins at the top.
        s.SetCenterPoint(Vector2 { X: half, Y: half })?;
        s.SetRotationAngleInDegrees(-90.0)?;
        s.SetStrokeThickness(r.width)?;
        s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
        s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
        s.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(r.color))?)?;
        v.Shapes()?.Append(&s)?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, r.value, &ease(c)?)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        a.SetDelayTime(span(*after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        g.StartAnimation(h!("TrimEnd"), &a)?;
        // An empty line with round ends is still a dot.
        fade(&v, Some(0.0), 1.0, Duration::from_millis(20), *after)?;
        all.Children()?.InsertAtTop(&v)?;
    }
    Ok(all)
}
