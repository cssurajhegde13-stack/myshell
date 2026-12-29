//! Alt+Tab as a deck of cards: the chosen window in front, the others behind it on both sides. All of it follows
//! one number, the place in the list, which runs on a spring. So however fast one goes on, nothing jumps.
use crate::state::IconRef;
use crate::surface::{px, Cx};
use crate::ui::{g, Ui};
use crate::views::switcher::{far, CARD, DARK, FEW, NARROW, SIDE, SPREAD};
use smooth_compose::glass::{drive, fade, scale, still, ui_color, zoom};
use smooth_compose::thumbs::Live;
use smooth_compose::{Bitmap, Gfx, Layer};
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_motion::Animated;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

const ROUND: f32 = 18.0;
/// How far the shadow reaches, how soft it is, how low it lies and how dark it is.
const REACH: f32 = 40.0;
const SOFT: f32 = 11.5;
const LOW: f32 = 8.0;
const SHADE: f32 = 0.42;
/// The name below the cards, and the dots below that.
const NAME: (f32, f32) = (12.0, 34.0);
const DOTS: (f32, f32) = (NAME.0 + NAME.1 + 7.5, 16.0);
/// A dot, from one to the next, how much longer the chosen one is, and the room at both ends.
const DOT: f32 = 6.0;
const NEXT: f32 = 12.0;
const LONG: f32 = 12.0;
const ENDS: f32 = 10.5;

struct Card {
    win: isize,
    visual: ContainerVisual,
    /// Holds its place in the list as `i`.
    own: CompositionPropertySet,
    place: Animated,
    /// What dims further back.
    face: ContainerVisual,
    live: Option<Live>,
    /// Whether its picture was asked for. Those far away never are.
    asked: bool,
    icon: Option<Layer>,
}

pub struct Deck {
    pub visual: ContainerVisual,
    host: ContainerVisual,
    /// `at`: the place in front. `open`: how far the cards have been dealt.
    props: CompositionPropertySet,
    at: Animated,
    open: Animated,
    /// The last one lies on top.
    cards: Vec<Card>,
    gone: Vec<(ContainerVisual, Instant)>,
    /// When another card comes to lie on top.
    swap: Option<Instant>,
    name: Layer,
    typed: Layer,
    dots: Option<(usize, ContainerVisual)>,
    shadow: Layer,
    rim: Layer,
    size: (f32, f32),
    /// The window with the pictures.
    ours: isize,
}

/// The shadow of a card, as large as the card and `REACH` on each side.
fn shadow() -> std::rc::Rc<Bitmap> {
    let (w, h) = ((CARD.0 + 2.0 * REACH) as usize, (CARD.1 + 2.0 * REACH) as usize);
    // How much of a soft box is at `x`, from the middle.
    let part = |x: f32, half: f32| {
        let s = |v: f32| 1.0 / (1.0 + (-1.702 * v / SOFT).exp());
        s(x + half) - s(x - half)
    };
    let mut out = vec![0; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let a = part(x as f32 + 0.5 - w as f32 / 2.0, CARD.0 / 2.0) * part(y as f32 + 0.5 - h as f32 / 2.0, CARD.1 / 2.0);
            out[(y * w + x) * 4 + 3] = (a * SHADE * 255.0) as u8;
        }
    }
    Bitmap::new(w as u32, h as u32, out)
}

/// The windows from the back to the front, for places in the list and the place that is in front.
fn order(places: &[f32], at: f32) -> Vec<usize> {
    let mut v: Vec<usize> = (0..places.len()).collect();
    v.sort_by(|a, b| (places[*b] - at).abs().total_cmp(&(places[*a] - at).abs()));
    v
}

impl Deck {
    /// `r`: where it is on the screen, in units of the interface.
    pub fn new(cx: &Cx, ours: isize, r: Rect) -> Result<Deck> {
        let (c, k) = (&cx.gfx.compositor, cx.scale);
        let (visual, host) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let props = c.CreatePropertySet()?;
        props.InsertScalar(h!("at"), 0.0)?;
        props.InsertScalar(h!("open"), 0.0)?;
        let (shadow_layer, rim) = (cx.gfx.layer()?, cx.gfx.layer()?);
        let dark = shadow();
        shadow_layer.paint(CARD.0 + 2.0 * REACH, CARD.1 + 2.0 * REACH, k, |p| p.image(&dark, p.area(), 0.0, 1.0))?;
        rim.paint(CARD.0, CARD.1, k, |p| p.stroke(p.area(), ROUND, 1.25, Color::WHITE.alpha(0.17)))?;
        let (name, typed) = (cx.gfx.layer()?, cx.gfx.layer()?);
        let kids = visual.Children()?;
        kids.InsertAtTop(&host)?;
        kids.InsertAtTop(&name.visual)?;
        kids.InsertAtTop(&typed.visual)?;
        let q = px(r, k);
        visual.SetSize(Vector2 { X: q.w, Y: q.h })?;
        visual.SetOffset(Vector3 { X: q.x, Y: q.y, Z: 0.0 })?;
        visual.SetCenterPoint(Vector3 { X: q.w / 2.0, Y: q.h / 2.0, Z: 0.0 })?;
        let mut d = Deck {
            visual,
            host,
            props,
            at: Animated::new(cx.st.selected as f32),
            open: Animated::new(0.0),
            cards: vec![],
            gone: vec![],
            swap: None,
            name,
            typed,
            dots: None,
            shadow: shadow_layer,
            rim,
            size: (r.w, r.h),
            ours,
        };
        d.props.InsertScalar(h!("at"), cx.st.selected as f32)?;
        d.update(cx)?;
        still(cx.gfx, cx.motion.cue(350.0))?;
        let now = Instant::now();
        drive(c, &d.props, h!("open"), &mut d.open, 1.0, cx.motion.deal(), now)?;
        fade(&d.visual, Some(0.0), 1.0, cx.motion.cue(70.0), Duration::ZERO)?;
        scale(&d.visual, Some(0.8), 1.0, cx.motion.stage(), Duration::ZERO)?;
        Ok(d)
    }
    fn formula(&self, gfx: &Gfx, own: Option<&CompositionPropertySet>, e: &str) -> Result<ExpressionAnimation> {
        let x = gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        x.SetReferenceParameter(h!("p"), &self.props)?;
        if let Some(own) = own {
            x.SetReferenceParameter(h!("c"), own)?;
        }
        Ok(x)
    }

    fn card(&self, cx: &Cx, win: isize, place: usize) -> Result<Card> {
        let (c, k) = (&cx.gfx.compositor, cx.scale);
        let (w, h) = (CARD.0 * k, CARD.1 * k);
        let own = c.CreatePropertySet()?;
        own.InsertScalar(h!("i"), place as f32)?;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(Vector2 { X: w, Y: h })?;
        visual.SetCenterPoint(Vector3 { X: w / 2.0, Y: h / 2.0, Z: 0.0 })?;
        let kids = visual.Children()?;
        let sprite = |brush: &CompositionBrush, r: Rect| -> Result<SpriteVisual> {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: r.w, Y: r.h })?;
            v.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
            v.SetBrush(brush)?;
            Ok(v)
        };
        kids.InsertAtTop(&sprite(&self.shadow.brush().cast()?, rect(-REACH * k, (LOW - REACH) * k, w + 2.0 * REACH * k, h + 2.0 * REACH * k))?)?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: w, Y: h })?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.SetSize(Vector2 { X: w, Y: h })?;
        geo.SetCornerRadius(Vector2 { X: ROUND * k, Y: ROUND * k })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        // What is further back is darker: less of it is seen over black.
        body.Children()?.InsertAtTop(&sprite(&c.CreateColorBrushWithColor(ui_color(Color::BLACK))?.cast()?, rect(0.0, 0.0, w, h))?)?;
        let face = c.CreateContainerVisual()?;
        face.SetSize(Vector2 { X: w, Y: h })?;
        body.Children()?.InsertAtTop(&face)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&sprite(&self.rim.brush().cast()?, rect(0.0, 0.0, w, h))?)?;

        // How far from the front, not more than what is seen.
        let d = format!("Clamp(c.i - p.at, -{far:.1}, {far:.1})", far = far());
        let x = format!("{} + p.open * {k} * ({d} < 0 ? -1 : 1) * {SPREAD} * (1 - Pow({NARROW}, Abs({d})))", (self.size.0 * k - w) / 2.0);
        visual.StartAnimation(h!("Offset.X"), &self.formula(cx.gfx, Some(&own), &x)?)?;
        let s = self.formula(cx.gfx, Some(&own), &format!("(0.8 + 0.2 * p.open) / (1 + {SIDE} * Abs({d}))"))?;
        visual.StartAnimation(h!("Scale.X"), &s)?;
        visual.StartAnimation(h!("Scale.Y"), &s)?;
        visual.StartAnimation(h!("Opacity"), &self.formula(cx.gfx, Some(&own), &format!("Clamp({:.1} - Abs({d}), 0, 1) * Clamp(p.open * 2.5 - 0.1 * Abs({d}), 0, 1)", far()))?)?;
        face.StartAnimation(h!("Opacity"), &self.formula(cx.gfx, Some(&own), &format!("Abs({d}) < 1 ? 1 - {:.2} * Pow(Abs({d}), 1.6) : Pow({DARK}, Abs({d}))", 1.0 - DARK))?)?;
        Ok(Card { win, visual, own, place: Animated::new(place as f32), face, live: None, asked: false, icon: None })
    }

    /// The live picture of a card that can be seen soon, or the sign of its app.
    fn ask(&mut self, cx: &Cx, i: usize) -> Result<()> {
        let k = cx.scale;
        let ours = self.ours;
        let card = &mut self.cards[i];
        if !card.asked {
            card.asked = true;
            card.live = Live::new(&cx.gfx.compositor, ours, card.win, CARD.0 * k, CARD.1 * k);
            if let Some(l) = &card.live {
                card.face.Children()?.InsertAtTop(&l.visual)?;
            }
        }
        if card.live.is_none() {
            // The picture of the app may still be on its way, so it is painted each time.
            let id = cx.st.owner.get(&card.win).cloned().unwrap_or_default();
            let fresh = card.icon.is_none();
            let layer = match card.icon.take() {
                Some(l) => l,
                None => cx.gfx.layer()?,
            };
            layer.paint(CARD.0, CARD.1, k, |p| {
                let a = p.area();
                p.fill(a, 0.0, rgb(0x18181b));
                Ui::new(p, cx.st, cx.ctx).picture(&IconRef::App(id), a.center(56.0, 56.0));
            })?;
            if fresh {
                card.face.Children()?.InsertAtTop(&layer.visual)?;
            }
            card.icon = Some(layer);
        }
        Ok(())
    }

    /// Bring it in line with the list and with what is chosen.
    pub fn update(&mut self, cx: &Cx) -> Result<()> {
        let now = Instant::now();
        let list = &cx.st.switch;
        let on = cx.st.selected.min(list.len().saturating_sub(1));
        let step = cx.motion.deck();
        let c = &cx.gfx.compositor;

        // Closed, or no longer what is typed.
        let out = cx.motion.content_in();
        let (kept, lost): (Vec<Card>, Vec<Card>) = std::mem::take(&mut self.cards).into_iter().partition(|c| list.contains(&c.win));
        self.cards = kept;
        for l in lost {
            self.host.Children()?.Remove(&l.visual)?;
        }
        for (i, win) in list.iter().enumerate() {
            match self.cards.iter_mut().find(|c| c.win == *win) {
                Some(card) if card.place.target() != i as f32 => drive(c, &card.own, h!("i"), &mut card.place, i as f32, step, now)?,
                Some(_) => {}
                None => {
                    let card = self.card(cx, *win, i)?;
                    self.host.Children()?.InsertAtBottom(&card.visual)?;
                    self.cards.insert(0, card);
                }
            }
        }
        if self.at.target() != on as f32 {
            drive(c, &self.props, h!("at"), &mut self.at, on as f32, step, now)?;
        }
        for i in 0..self.cards.len() {
            if (self.cards[i].place.target() - on as f32).abs() <= far() {
                self.ask(cx, i)?;
            }
        }
        self.arrange(now)?;
        self.names(cx, on)?;
        self.dots(cx, list.len(), out)
    }

    /// Lay the cards over each other as they are now, and find out when that changes.
    fn arrange(&mut self, now: Instant) -> Result<()> {
        let at = |t: Instant| order(&self.cards.iter().map(|c| c.place.value(t)).collect::<Vec<_>>(), self.at.value(t));
        let new = at(now);
        let first = new.iter().enumerate().position(|(i, o)| i != *o);
        if let Some(first) = first {
            let kids = self.host.Children()?;
            let mut old: Vec<Option<Card>> = std::mem::take(&mut self.cards).into_iter().map(Some).collect();
            self.cards = new.iter().filter_map(|i| old[*i].take()).collect();
            for c in &self.cards[first..] {
                kids.Remove(&c.visual)?;
                kids.InsertAtTop(&c.visual)?;
            }
        }
        const STEP: Duration = Duration::from_millis(4);
        let at = |t: Instant| order(&self.cards.iter().map(|c| c.place.value(t)).collect::<Vec<_>>(), self.at.value(t));
        let moving = !self.at.settled(now) || self.cards.iter().any(|c| !c.place.settled(now));
        self.swap = if moving { (1..150).map(|i| now + STEP * i).find(|t| at(*t).iter().enumerate().any(|(i, o)| i != *o)) } else { None };
        Ok(())
    }

    /// The name of the chosen window, and what was typed.
    fn names(&self, cx: &Cx, on: usize) -> Result<()> {
        let (st, k) = (cx.st, cx.scale);
        let sh = &cx.gfx.shared;
        let ground = if st.pal.dark { rgb(0x09090a) } else { rgb(0xfafafb) }.alpha(0.94);
        let ink = if st.pal.dark { Color::WHITE } else { rgb(0x141416) };
        let put = |l: &Layer, w: f32, y: f32| l.visual.SetOffset(Vector3 { X: ((self.size.0 - w) / 2.0 * k).round(), Y: (y * k).round(), Z: 0.0 });
        let win = st.switch.get(on);
        let typed = st.draft(crate::state::Field::Filter);
        let title = match win.and_then(|h| st.wins.iter().find(|w| w.hwnd == *h)) {
            Some(w) if w.title.is_empty() => win.and_then(|h| st.owner.get(h)).map(|o| st.app_name(o)).unwrap_or_default(),
            Some(w) => w.title.clone(),
            None if typed.is_empty() => tr("No windows").into(),
            None => tr("Nothing matches").into(),
        };
        const SIZE: f32 = 12.5;
        let wide = sh.measure(&title, SIZE, 650, None).0.ceil().min(360.0) + 1.0;
        let (left, right) = (if win.is_some() { 42.0 } else { 20.0 }, if win.is_some() { 19.0 } else { 20.0 });
        let w = left + wide + right;
        self.name.paint(w, NAME.1, k, |p| {
            let a = p.area();
            p.fill(a, a.h / 2.0, ground);
            let ui = Ui::new(p, st, cx.ctx);
            if let Some(h) = win {
                ui.picture(&IconRef::App(st.owner.get(h).cloned().unwrap_or_default()), rect(13.5, (a.h - 18.0) / 2.0, 18.0, 18.0));
            }
            ui.text(&title, rect(left, 0.0, wide, a.h), SIZE, 650, ink);
        })?;
        put(&self.name, w, CARD.1 + NAME.0)?;
        self.typed.visual.SetIsVisible(!typed.is_empty())?;
        if !typed.is_empty() {
            let wide = sh.measure(typed, SIZE, 500, None).0.ceil().min(360.0) + 1.0;
            let w = 38.0 + wide + 16.0;
            self.typed.paint(w, 30.0, k, |p| {
                let a = p.area();
                p.fill(a, a.h / 2.0, ground);
                p.icon(g::SEARCH, rect(12.0, 0.0, 18.0, a.h), 13.0, ink.alpha(0.6));
                Ui::new(p, st, cx.ctx).text(typed, rect(38.0, 0.0, wide, a.h), SIZE, 500, ink);
            })?;
            put(&self.typed, w, CARD.1 + DOTS.0 + DOTS.1 + 8.0)?;
        }
        Ok(())
    }

    /// One dot for each window. The chosen one is long, and its length wanders with the deck.
    fn dots(&mut self, cx: &Cx, n: usize, out: Duration) -> Result<()> {
        if self.dots.as_ref().is_some_and(|d| d.0 == n) {
            return Ok(());
        }
        let first = self.dots.is_none();
        if let Some((_, v)) = self.dots.take() {
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((v, Instant::now() + out));
        }
        // With very many there would be nothing to read from them.
        if n == 0 || n > FEW {
            return Ok(());
        }
        let (c, k, dark) = (&cx.gfx.compositor, cx.scale, cx.st.pal.dark);
        let w = 2.0 * ENDS + n as f32 * DOT + (n - 1) as f32 * (NEXT - DOT) + LONG;
        let host = c.CreateContainerVisual()?;
        host.SetOffset(Vector3 { X: ((self.size.0 - w) / 2.0 * k).round(), Y: (CARD.1 + DOTS.0) * k, Z: 0.0 })?;
        let v = c.CreateShapeVisual()?;
        v.SetSize(Vector2 { X: w * k, Y: DOTS.1 * k })?;
        host.Children()?.InsertAtTop(&v)?;
        let round = |h: f32| -> Result<CompositionRoundedRectangleGeometry> {
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(Vector2 { X: h / 2.0 * k, Y: h / 2.0 * k })?;
            Ok(geo)
        };
        let ground = round(DOTS.1)?;
        ground.SetSize(Vector2 { X: w * k, Y: DOTS.1 * k })?;
        let s = c.CreateSpriteShapeWithGeometry(&ground)?;
        let col = if dark { rgb(0x09090a) } else { rgb(0xfafafb) }.alpha(0.94);
        s.SetFillBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        v.Shapes()?.Append(&s)?;
        let named = |c: Color| {
            let u = ui_color(c);
            format!("ColorRgb({}, {}, {}, {})", u.A, u.R, u.G, u.B)
        };
        let (off, on) = (named(if dark { Color::WHITE } else { Color::BLACK }.alpha(0.5)), named(cx.st.pal.accent));
        for j in 0..n {
            let geo = round(DOT)?;
            geo.SetSize(Vector2 { X: DOT * k, Y: DOT * k })?;
            geo.SetOffset(Vector2 { X: 0.0, Y: (DOTS.1 - DOT) / 2.0 * k })?;
            let long = format!("Max(0, 1 - Abs({j}.0 - p.at))");
            geo.StartAnimation(h!("Size.X"), &self.formula(cx.gfx, None, &format!("{k} * ({DOT} + {LONG} * {long})"))?)?;
            geo.StartAnimation(h!("Offset.X"), &self.formula(cx.gfx, None, &format!("{k} * ({} + {LONG} * Clamp({j}.0 - p.at, 0, 1))", ENDS + NEXT * j as f32))?)?;
            let brush = c.CreateColorBrush()?;
            brush.StartAnimation(h!("Color"), &self.formula(cx.gfx, None, &format!("ColorLerpRGB({off}, {on}, {long})"))?)?;
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            s.SetFillBrush(&brush)?;
            v.Shapes()?.Append(&s)?;
        }
        self.visual.Children()?.InsertAtTop(&host)?;
        if !first {
            fade(&host, Some(0.0), 1.0, out, Duration::ZERO)?;
        }
        self.dots = Some((n, host));
        Ok(())
    }

    /// It shrinks a little and is gone. Returns when it can be taken away.
    pub fn leave(&mut self, cx: &Cx) -> Result<Instant> {
        let time = cx.motion.cue(240.0);
        fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        if !time.is_zero() {
            still(cx.gfx, time)?;
            zoom(&self.visual, None, 0.8, time)?;
        }
        Ok(Instant::now() + time)
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.swap.is_some_and(|t| now >= t) {
            let _ = self.arrange(now);
        }
        let kids = self.visual.Children();
        self.gone.retain(|(v, t)| {
            if now >= *t {
                let _ = kids.as_ref().map(|k| k.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.1).chain(self.swap).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::switcher::near;
    #[test]
    fn the_nearest_card_lies_on_top() {
        let places = [0.0, 1.0, 2.0, 3.0];
        assert_eq!(order(&places, 1.0).last(), Some(&1));
        assert_eq!(order(&places, 1.4).last(), Some(&1));
        assert_eq!(order(&places, 1.6).last(), Some(&2));
        assert_eq!(order(&places, 0.0), [3, 2, 1, 0]);
    }
    #[test]
    fn the_shadow_is_soft_and_ends_before_its_picture_does() {
        let b = shadow();
        let at = |x: u32, y: u32| b.bgra[((y * b.w + x) * 4 + 3) as usize];
        assert!(at(b.w / 2, b.h / 2) > 100);
        assert!(at(0, b.h / 2) < 3 && at(b.w / 2, 0) < 3);
    }
    #[test]
    fn cards_get_smaller_to_the_side_and_stay_in_order() {
        let ends: Vec<f32> = (0..=4).map(|d| near(d as f32)).map(|(x, s)| x + CARD.0 * s / 2.0).collect();
        assert!(ends[..4].windows(2).all(|w| w[0] < w[1]), "{ends:?}");
    }
}
