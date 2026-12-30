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
use windows_numerics::Vector2;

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

/// One ring: all of the glass, with the picture enlarged this much from the inside of its frame. The corners are enlarged
/// both ways and the sides only across, which is what Windows does for frames of buttons; so the picture is taken in
/// once and not for each of the eight pieces. With those it took four pictures of the screen to draw a folder window.
fn ring(c: &Compositor, expr: Formula, behind: &Behind, frame: f32, much: f32) -> Result<(SpriteVisual, CompositionVisualSurface)> {
    let f = |e: String| expr(&HSTRING::from(e));
    // Glass that is smaller than two frames shows the middle of one that is not.
    let (w, h) = (format!("Max(g.w, {})", 2.0 * frame), format!("Max(g.h, {})", 2.0 * frame));
    // What is further out than this is not seen.
    let (shown, out) = (frame / much, frame - frame / much);
    let s = c.CreateVisualSurface()?;
    s.SetSourceVisual(&behind.visual)?;
    s.StartAnimation(h!("SourceOffset"), &f(format!("Vector2(g.px - g.w * g.ax + (g.w - {w}) / 2 + {out}, g.py - g.h * g.ay + (g.h - {h}) / 2 + {out})"))?)?;
    s.StartAnimation(h!("SourceSize"), &f(format!("Vector2({w} - {0}, {h} - {0})", 2.0 * out))?)?;
    let b = c.CreateSurfaceBrushWithSurface(&s)?;
    b.SetStretch(CompositionStretch::Fill)?;
    let nine = c.CreateNineGridBrush()?;
    nine.SetSource(&b)?;
    nine.SetInsetsWithValues(shown, shown, shown, shown)?;
    nine.SetInsetScalesWithValues(much, much, much, much)?;
    nine.SetIsCenterHollow(true)?;
    let v = c.CreateSpriteVisual()?;
    v.StartAnimation(h!("Offset"), &f(format!("Vector3((g.w - {w}) / 2, (g.h - {h}) / 2, 0)"))?)?;
    v.StartAnimation(h!("Size"), &f(format!("Vector2({w}, {h})"))?)?;
    v.SetBrush(&nine)?;
    Ok((v, s))
}

/// Makes a formula in which `g` has the glass: its place on the screen (`px`, `py`) and which point of it that is
/// (`ax`, `ay`, from 0 to 1), its size (`w`, `h`) and the radius of its corners (`r`).
pub type Formula<'a> = &'a dyn Fn(&HSTRING) -> Result<ExpressionAnimation>;

/// What is seen through this glass. `k`: pixels of a unit of the interface. `soft`: large glass with things to read on
/// it blurs what is behind its middle, this strongly. Also returns all that takes the picture in.
pub fn lens(c: &Compositor, expr: Formula, behind: &Behind, k: f32, soft: Option<f32>) -> Result<(ContainerVisual, Vec<CompositionVisualSurface>)> {
    let picture = c.CreateVisualSurface()?;
    picture.SetSourceVisual(&behind.visual)?;
    picture.StartAnimation(h!("SourceOffset"), &expr(h!("Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)"))?)?;
    picture.StartAnimation(h!("SourceSize"), &expr(h!("Vector2(g.w, g.h)"))?)?;
    let mut pictures = vec![];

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
        let clipped = c.CreateContainerVisual()?;
        clipped.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        if i > 0 {
            let d = d * k;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetOffset(Vector2 { X: d, Y: d })?;
            geo.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(Max(g.w - {0}, 0), Max(g.h - {0}, 0))", 2.0 * d)))?)?;
            geo.StartAnimation(h!("CornerRadius"), &expr(&HSTRING::from(format!("Vector2(Max(Min(g.r, Min(g.w, g.h) / 2) - {d}, 0), Max(Min(g.r, Min(g.w, g.h) / 2) - {d}, 0))")))?)?;
            clipped.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        }
        if i + 1 == RINGS.len() {
            clipped.Children()?.InsertAtTop(&plain)?;
        } else {
            // Half a step further in is what most of the ring shows.
            let much = enlarged((d + RINGS[i + 1]) / 2.0);
            let (v, from) = ring(c, expr, behind, FRAME * k, much)?;
            clipped.Children()?.InsertAtTop(&v)?;
            pictures.push(from);
        }
        rings.Children()?.InsertAtTop(&clipped)?;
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
    pictures.push(picture);
    Ok((out, pictures))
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
