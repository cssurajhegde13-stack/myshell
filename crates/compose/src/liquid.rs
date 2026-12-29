//! The edge of a drop of water. Behind the middle of the glass everything is where it belongs; towards the edge the
//! glass curves down, and shows what is further inside instead: stretched first, then mirrored.
//!
//! The compositor cannot move single pixels, but it can show the same picture many times. So the edge is a stack of
//! rings, each a step further in and with the picture a little less enlarged. The round corners are enlarged from
//! the middle of their curve, the straight sides only across.
use crate::behind::Behind;
use crate::effect::Effect;
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// All in units of the interface: how far in the glass is curved, how far away it looks there at most, how wide the
/// frame is that is drawn piece by piece (half as high as the bar, so that its round ends have the middle of their
/// curve there), and how soft everything is.
const CURVED: f32 = 14.0;
const AWAY: f32 = 16.0;
pub(crate) const FRAME: f32 = 23.0;
const SOFT: f32 = 0.7;
const RINGS: [f32; 10] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.5, 7.0, 9.0, 11.5, CURVED];

/// Which place is seen at this distance from the edge.
fn seen(at: f32) -> f32 {
    let t = (1.0 - at / CURVED).clamp(0.0, 1.0);
    at + AWAY * (1.0 - (1.0 - t * t).sqrt())
}
/// How much the picture is enlarged there, from the inside of the frame.
fn enlarged(at: f32) -> f32 {
    (FRAME - at) / (FRAME - seen(at))
}

/// One of the pieces of a ring. `end`: at the left or top (0) or at the right or bottom (1); `None` spans what is between.
struct Piece {
    x: Option<f32>,
    y: Option<f32>,
}
const PIECES: [Piece; 8] = [
    Piece { x: Some(0.0), y: Some(0.0) },
    Piece { x: Some(1.0), y: Some(0.0) },
    Piece { x: Some(0.0), y: Some(1.0) },
    Piece { x: Some(1.0), y: Some(1.0) },
    Piece { x: None, y: Some(0.0) },
    Piece { x: None, y: Some(1.0) },
    Piece { x: Some(0.0), y: None },
    Piece { x: Some(1.0), y: None },
];

fn piece(c: &Compositor, picture: &CompositionVisualSurface, p: &Piece, frame: f32, much: f32) -> Result<SpriteVisual> {
    let b = c.CreateSurfaceBrushWithSurface(picture)?;
    b.SetStretch(CompositionStretch::None)?;
    b.SetHorizontalAlignmentRatio(p.x.unwrap_or(0.0))?;
    b.SetVerticalAlignmentRatio(p.y.unwrap_or(0.0))?;
    b.SetOffset(Vector2 { X: if p.x.is_none() { -frame } else { 0.0 }, Y: if p.y.is_none() { -frame } else { 0.0 } })?;
    b.SetCenterPoint(Vector2 { X: p.x.map_or(0.0, |e| frame * (1.0 - e)), Y: p.y.map_or(0.0, |e| frame * (1.0 - e)) })?;
    b.SetScale(Vector2 { X: if p.x.is_some() { much } else { 1.0 }, Y: if p.y.is_some() { much } else { 1.0 } })?;
    let v = c.CreateSpriteVisual()?;
    let at = |e: Option<f32>| e.map_or(frame, |e| -frame * e);
    v.SetOffset(Vector3 { X: at(p.x), Y: at(p.y), Z: 0.0 })?;
    v.SetRelativeOffsetAdjustment(Vector3 { X: p.x.unwrap_or(0.0), Y: p.y.unwrap_or(0.0), Z: 0.0 })?;
    let long = |e: Option<f32>| if e.is_some() { frame } else { -2.0 * frame };
    v.SetSize(Vector2 { X: long(p.x), Y: long(p.y) })?;
    let all = |e: Option<f32>| if e.is_some() { 0.0 } else { 1.0 };
    v.SetRelativeSizeAdjustment(Vector2 { X: all(p.x), Y: all(p.y) })?;
    v.SetBrush(&b)?;
    Ok(v)
}

/// Makes a formula in which `g` has the glass: its place on the screen (`px`, `py`) and which point of it that is
/// (`ax`, `ay`, from 0 to 1), its size (`w`, `h`) and the radius of its corners (`r`).
pub type Formula<'a> = &'a dyn Fn(&HSTRING) -> Result<ExpressionAnimation>;

/// What is seen through this glass. `k`: pixels of a unit of the interface. `soft`: large glass with things to read on
/// it blurs what is behind its middle, this strongly. Also returns what takes the picture in.
pub fn lens(c: &Compositor, expr: Formula, behind: &Behind, k: f32, soft: Option<f32>) -> Result<(ContainerVisual, CompositionVisualSurface)> {
    let picture = c.CreateVisualSurface()?;
    picture.SetSourceVisual(&behind.visual)?;
    picture.StartAnimation(h!("SourceOffset"), &expr(h!("Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)"))?)?;
    picture.StartAnimation(h!("SourceSize"), &expr(h!("Vector2(g.w, g.h)"))?)?;

    let rings = c.CreateContainerVisual()?;
    rings.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
    let plain = c.CreateSpriteVisual()?;
    plain.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
    let b = c.CreateSurfaceBrushWithSurface(&picture)?;
    b.SetStretch(CompositionStretch::None)?;
    b.SetHorizontalAlignmentRatio(0.0)?;
    b.SetVerticalAlignmentRatio(0.0)?;
    plain.SetBrush(&b)?;
    for (i, d) in RINGS.iter().enumerate() {
        let ring = c.CreateContainerVisual()?;
        ring.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        if i > 0 {
            let d = d * k;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetOffset(Vector2 { X: d, Y: d })?;
            geo.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(Max(g.w - {0}, 0), Max(g.h - {0}, 0))", 2.0 * d)))?)?;
            geo.StartAnimation(h!("CornerRadius"), &expr(&HSTRING::from(format!("Vector2(Max(Min(g.r, Min(g.w, g.h) / 2) - {d}, 0), Max(Min(g.r, Min(g.w, g.h) / 2) - {d}, 0))")))?)?;
            ring.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        }
        if i + 1 == RINGS.len() {
            ring.Children()?.InsertAtTop(&plain)?;
        } else {
            // Half a step further in is what most of the ring shows.
            let much = enlarged((d + RINGS[i + 1]) / 2.0);
            for p in &PIECES {
                ring.Children()?.InsertAtTop(&piece(c, &picture, p, FRAME * k, much)?)?;
            }
        }
        rings.Children()?.InsertAtTop(&ring)?;
    }
    let all = c.CreateVisualSurface()?;
    all.SetSourceVisual(&rings)?;
    all.StartAnimation(h!("SourceSize"), &expr(h!("Vector2(g.w, g.h)"))?)?;
    let src = CompositionEffectSourceParameter::Create(h!("lens"))?;
    let little = Effect::blur(Effect::saturation(src.cast::<IGraphicsEffectSource>()?, 1.25).cast()?, SOFT * k);
    let brush = c.CreateEffectFactory(&little)?.CreateBrush()?;
    brush.SetSourceParameter(h!("lens"), &c.CreateSurfaceBrushWithSurface(&all)?)?;
    let out = c.CreateContainerVisual()?;
    let sheet = |brush: &CompositionBrush| -> Result<()> {
        let v = c.CreateSpriteVisual()?;
        v.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        v.SetBrush(brush)?;
        out.Children()?.InsertAtTop(&v)
    };
    sheet(&brush.cast()?)?;
    if let Some(soft) = soft {
        // One plate on the next, each a little smaller: together they fade out towards the edge.
        let plates = c.CreateShapeVisual()?;
        plates.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        let thin = c.CreateColorBrushWithColor(windows::UI::Color { A: 56, R: 255, G: 255, B: 255 })?;
        for i in 0..6 {
            let d = (CURVED * 0.5 + i as f32 * 3.0) * k;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetOffset(Vector2 { X: d, Y: d })?;
            geo.SetCornerRadius(Vector2 { X: 6.0 * k, Y: 6.0 * k })?;
            geo.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(Max(g.w - {0}, 0), Max(g.h - {0}, 0))", 2.0 * d)))?)?;
            let plate = c.CreateSpriteShapeWithGeometry(&geo)?;
            plate.SetFillBrush(&thin)?;
            plates.Shapes()?.Append(&plate)?;
        }
        let inside = c.CreateVisualSurface()?;
        inside.SetSourceVisual(&plates)?;
        inside.StartAnimation(h!("SourceSize"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        let (b, m) = (CompositionEffectSourceParameter::Create(h!("behind"))?, CompositionEffectSourceParameter::Create(h!("inside"))?);
        let brush = c.CreateEffectFactory(&Effect::within(Effect::blur(b.cast()?, soft * k).cast()?, m.cast()?))?.CreateBrush()?;
        brush.SetSourceParameter(h!("behind"), &c.CreateSurfaceBrushWithSurface(&picture)?)?;
        brush.SetSourceParameter(h!("inside"), &c.CreateSurfaceBrushWithSurface(&inside)?)?;
        sheet(&brush.cast()?)?;
    }
    Ok((out, picture))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_edge_shows_what_is_further_inside() {
        assert!((seen(0.0) - AWAY).abs() < 0.01 && seen(CURVED) == CURVED && seen(40.0) == 40.0);
        // Never what is outside of the glass, and never so far in that the picture would turn over.
        for i in 0..=140 {
            let d = i as f32 / 10.0;
            assert!(seen(d) >= d && seen(d) < FRAME - 4.0, "{d}: {}", seen(d));
            assert!(enlarged(d) >= 1.0 && enlarged(d) < 6.0);
        }
        // Mirrored at the very edge, stretched after it, and joining the middle without a step.
        assert!(seen(1.0) < seen(0.0) && seen(12.0) > seen(8.0));
        assert!((enlarged(CURVED) - 1.0).abs() < 0.001);
        assert!(RINGS.windows(2).all(|w| w[0] < w[1]));
    }
}
