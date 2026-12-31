//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, What};
use crate::ui::{draw_sprite, Ctx, Drawn, Out, Piece, Shows, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::entry::{fill, Coming, Part, Rise, Soft, Strip};
use smooth_compose::glass::{fade, go, scale, still, zoom};
use smooth_compose::painter::{Log, TextStyle};
use smooth_compose::parts::{glide, soft_edges, Caret, Frame, Lens, Marquee, Sung, Wave};
use smooth_compose::play;
use smooth_compose::slide::Slide;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::cascade::{cue, parts, Side};
use smooth_core::color::Color;
use smooth_core::config::Edge;
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring, Ways};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// A line of a song: in its place, or passing by.
enum Verse {
    Still(Layer),
    Passing(Marquee),
}
impl Verse {
    fn visual(&self) -> &SpriteVisual {
        match self {
            Verse::Still(l) => &l.visual,
            Verse::Passing(m) => &m.visual,
        }
    }
}

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

const TILE: f32 = 480.0;
/// Where strip `i` begins and how high it is. It ends on a whole pixel, or two strips would share one,
/// and what is translucent would show a line there.
fn strip(i: i32, total: f32, k: f32) -> (f32, f32) {
    let tile = tile(k);
    let y = i as f32 * tile;
    // A hair less than whole pixels, as layers round up.
    (y, (tile - 0.01 / k).min(total - y).max(1.0))
}
fn tile(k: f32) -> f32 {
    (TILE * k).round() / k
}
/// How far the glow around text on clear glass reaches.
const HALO: f32 = 5.0;
/// Where the line that is being sung stands.
const MIDDLE: f32 = 0.42;
/// How much an icon grows right under the pointer.
const GROWTH: f32 = 1.4;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// How the parts of a page come in.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// Which of them come first.
    side: Side,
    /// Where they come from: 1 from below, -1 from above.
    from: f32,
    /// When the first one sets out, in milliseconds.
    lead: f32,
    /// At what part of the usual distance the others follow.
    pace: f32,
    /// So much at the edge of the screen is there already.
    line: f32,
}

/// The rings that are filling up, and when they are full.
type Rings = Option<(ContainerVisual, Instant)>;

/// Let what was painted on `strips` come in part by part. `area` is all of it, in pixels; `at`: where its origin is on
/// `page`, both in units of the interface.
fn come_in(cx: &Cx, e: &Entry, (host, over): (&ContainerVisual, &Visual), strips: &[Strip], log: &Log, (area, at, page): (Rect, (f32, f32), Rect)) -> Result<(Option<Coming>, Rings)> {
    let k = cx.scale;
    let on_page = |r: Rect| rect(r.x / k + at.0, r.y / k + at.1, r.w / k, r.h / k);
    let after = |r: Rect| {
        let r = on_page(r);
        let there = if e.from > 0.0 { r.y >= page.bottom() - e.line - 2.0 } else { r.bottom() <= page.y + e.line + 2.0 };
        (e.line == 0.0 || !there).then(|| cx.motion.cue(e.lead + e.pace * cue(r, page, e.side)))
    };
    let all: Vec<Part> = parts(&log.marks, area, k).into_iter().map(|r| Part { r, after: after(r) }).collect();
    let mut rings: Vec<_> = vec![];
    for r in &log.rings {
        // Two strips that meet in the middle of one both have it.
        if !rings.iter().any(|(x, _): &(smooth_compose::painter::Ring, Duration)| (x.x - r.x).abs() < 1.0 && (x.y - r.y).abs() < 1.0) {
            let own = all.iter().find(|p| p.r.contains(r.x, r.y)).and_then(|p| p.after).unwrap_or_default();
            rings.push((*r, own + cx.motion.cue(110.0)));
        }
    }
    let how = rise(cx, e.from);
    let coming = if all.is_empty() {
        for s in strips {
            fade(&s.layer.visual, Some(0.0), 1.0, cx.motion.reveal(), cx.motion.cue(e.lead))?;
        }
        None
    } else {
        Some(Coming::new(cx.gfx, host, over, strips, &all, how, halo(cx))?)
    };
    let last = all.iter().filter_map(|p| p.after).max().unwrap_or_default();
    still(cx.gfx, last + cx.motion.cue(230.0))?;
    let full = rings.iter().map(|r| r.1).max().map(|t| Instant::now() + t + cx.motion.sweep());
    let rings = match full {
        Some(t) => {
            let v = fill(cx.gfx, &rings, cx.motion.sweep())?;
            host.Children()?.InsertAtTop(&v)?;
            Some((v, t))
        }
        None => None,
    };
    Ok((coming, rings))
}
fn rise(cx: &Cx, from: f32) -> Rise {
    Rise { from: 26.0 * cx.scale * from, scale: 0.9, on: cx.motion.rise(), time: cx.motion.reveal() }
}
fn halo(cx: &Cx) -> Option<(Color, f32)> {
    cx.st.pal.halo.map(|c| (c, HALO * cx.scale))
}

/// Goes before the name of an app, for the number on its icon.
pub const COUNT: &str = "count:";

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    slide: Slide,
    strips: BTreeMap<i32, Layer>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    thumb: SpriteVisual,
    area: Rect,
    total: f32,
    scroll: f32,
    out: Out,
    coming: Option<Coming>,
    rings: Rings,
    sung: Option<(smooth_compose::parts::Line, Sung)>,
    /// The line before it, which fades away.
    sang: Option<Sung>,
    /// What was last brought to the middle. From there the user may scroll on.
    centred: Option<Rect>,
    /// When the mark on the right edge was last lit up.
    lit: Option<Instant>,
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = Frame::new(cx.gfx, (a.w, total * k), 0.0, cx.st.pal.glow)?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        // It is always where the scrolling has got to.
        let (tall, limit) = ((area.h * area.h / total.max(1.0)).max(24.0), (total - area.h).max(1.0));
        thumb.SetSize(Vector2 { X: (3.0 * k).round(), Y: tall * k })?;
        thumb.SetOffset(Vector3 { X: ((area.w - 4.0) * k).round(), Y: 0.0, Z: 0.0 })?;
        let e = c.CreateExpressionAnimationWithExpression(h!("-s.Offset.Y * r"))?;
        e.SetReferenceParameter(h!("s"), &scroller)?;
        e.SetScalarParameter(h!("r"), (area.h - tall) / limit)?;
        thumb.StartAnimation(h!("Offset.Y"), &e)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body {
            slide: Slide::new(&scroller)?,
            clip,
            scroller,
            strips: BTreeMap::new(),
            hover,
            ring: None,
            focus: None,
            caret: None,
            thumb,
            area,
            total,
            scroll: 0.0,
            out: Out::default(),
            coming: None,
            rings: None,
            sung: None,
            sang: None,
            centred: None,
            lit: None,
        })
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        self.draw(cx, w, again, false).map(|_| ())
    }
    /// Paint all of it, and tell what is where, if somebody wants to know.
    fn draw(&mut self, cx: &Cx, w: &What, again: bool, tell: bool) -> Result<Log> {
        let k = cx.scale;
        let mut log = Log::default();
        let tile = tile(k);
        let last = ((self.total / tile).ceil() as i32 - 1).max(0);
        let from = (((self.scroll - tile * 0.5) / tile).floor() as i32).clamp(0, last);
        let to = (((self.scroll + self.area.h + tile * 0.5) / tile).floor() as i32).clamp(0, last);
        let kids = self.scroller.Children()?;
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let (y, h) = strip(i, self.total, k);
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, cx.gfx.layer()?);
            }
            let l = &self.strips[&i];
            let out = &mut self.out;
            let paint = |p: &mut smooth_compose::Painter| {
                p.inner(rect(0.0, -y, self.area.w, self.total), |p| {
                    let mut ui = Ui::new(p, cx.st, cx.ctx);
                    views::body(&mut ui, w);
                    *out = ui.out;
                })
            };
            if tell {
                let one = l.paint_logged(self.area.w, h, k, paint)?;
                let top = (y * k).round();
                log.marks.extend(one.marks.iter().map(|m| m.offset(0.0, top)));
                log.rings.extend(one.rings.iter().map(|r| smooth_compose::painter::Ring { y: r.y + top, ..*r }));
            } else {
                l.paint(self.area.w, h, k, paint)?;
            }
            l.halo(cx.st.pal.halo, HALO * k)?;
            if fresh {
                let top = (y * k).round();
                l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                if self.limit() > 0.0 {
                    soft_edges(cx.gfx, &l.visual, l.brush(), &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
            }
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.st.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        self.sing(cx)?;
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(log)
    }
    /// Light up the line that is being sung.
    fn sing(&mut self, cx: &Cx) -> Result<()> {
        const FADE: f32 = 150.0;
        if match (&self.out.sung, &self.sung) {
            (Some(now), Some((was, s))) => now.same(was) && !s.stale(),
            (None, None) => true,
            _ => false,
        } {
            return Ok(());
        }
        let kids = self.scroller.Children()?;
        // Somebody has only moved on in the same line.
        let moved = matches!((&self.out.sung, &self.sung), (Some(now), Some((was, _))) if now.same_words(was));
        if let Some((_, s)) = self.sung.take() {
            if let Some(old) = self.sang.take() {
                kids.Remove(&old.visual)?;
            }
            if moved {
                kids.Remove(&s.visual)?;
            } else {
                fade(&s.visual, None, 0.0, cx.motion.cue(FADE), Duration::ZERO)?;
                self.sang = Some(s);
            }
        }
        if let Some(l) = &self.out.sung {
            let s = Sung::new(cx.gfx, cx.scale, l)?;
            if !moved {
                fade(&s.visual, Some(0.0), 1.0, cx.motion.cue(FADE), Duration::ZERO)?;
            }
            kids.InsertAtTop(&s.visual)?;
            self.sung = Some((l.clone(), s));
        }
        Ok(())
    }
    /// Its parts come in one after another, or it is painted where it stands.
    fn show_up(&mut self, cx: &Cx, w: &What, entry: Option<&Entry>, page: Rect) -> Result<()> {
        let filling = self.rings.as_ref().is_some_and(|r| Instant::now() < r.1);
        let log = self.draw(cx, w, true, entry.is_some() || filling || self.coming.is_some())?;
        if entry.is_some() || !filling {
            if let Some((v, _)) = self.rings.take() {
                self.scroller.Children()?.Remove(&v)?;
            }
        }
        let k = cx.scale;
        let scroller: Visual = self.scroller.cast()?;
        let soft = Soft { scroller: &scroller, view: self.area.h * k, total: self.total * k, reach: 26.0 * k };
        let strips: Vec<Strip> = self
            .strips
            .iter()
            .map(|(i, l)| {
                let (y, h) = strip(*i, self.total, k);
                Strip { layer: l, y: (y * k).round(), h: (h * k).ceil(), soft: Some(soft) }
            })
            .collect();
        let whole = rect(0.0, 0.0, (self.area.w * k).ceil(), (self.total * k).ceil());
        match (entry, &mut self.coming) {
            (Some(e), _) => {
                let over = self.hover.visual.cast()?;
                (self.coming, self.rings) = come_in(cx, e, (&self.scroller, &over), &strips, &log, (whole, (self.area.x, self.area.y - self.scroll), page))?;
                if let (Some(c), Some(caret)) = (&mut self.coming, &self.caret) {
                    c.hide(&caret.visual.cast()?)?;
                }
            }
            (None, Some(c)) => c.more(cx.gfx, &strips, &parts(&log.marks, whole, k), rise(cx, 1.0), halo(cx))?,
            _ => {}
        }
        Ok(())
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.roll(cx, w, to, spring)?;
        // Show for a moment where we are. Lit up again at every step of a touchpad it would never get bright.
        if self.lit.is_some_and(|t| t.elapsed() < Duration::from_millis(150)) {
            return Ok(());
        }
        self.lit = Some(Instant::now());
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    fn roll(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        self.scroll = to.clamp(0.0, self.limit());
        self.paint(cx, w, false)?;
        self.slide.go(-(self.scroll * cx.scale).round(), spring)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false)?;
        self.slide.set(-(self.scroll * cx.scale).round())
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
pub struct Page {
    root: ContainerVisual,
    /// Pieces under what is painted.
    under: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    size: Rect,
    body: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    pieces: Vec<(Piece, Layer)>,
    marquee: Option<(Rect, String, Marquee)>,
    verse: Option<(Rect, String, TextStyle, Verse)>,
    sprites: HashMap<String, Live>,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    /// The other side is about to be painted.
    over: bool,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    /// Whether it is an island of the bar.
    bar: bool,
    pub out: Out,
    coming: Option<Coming>,
    rings: Rings,
}

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        let under = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&under)?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            under,
            above,
            chrome,
            size: Rect::default(),
            body: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            wave: None,
            pieces: vec![],
            marquee: None,
            verse: None,
            sprites: HashMap::new(),
            gone: vec![],
            turned: false,
            over: false,
            held: None,
            bar: false,
            out: Out::default(),
            coming: None,
            rings: None,
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The line that was sung leaves upwards, and the next one follows it.
    fn verse(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let new = self.out.verse.clone();
        let words = |v: Option<(Rect, &String)>| v.map(|(r, t)| (r, t.clone()));
        let was = self.verse.take();
        let same = words(new.as_ref().map(|n| (n.0, &n.1))) == words(was.as_ref().map(|w| (w.0, &w.1)));
        let mut delay = Duration::ZERO;
        let mut kept = None;
        if let Some(w) = was {
            if same {
                kept = Some(w);
            } else {
                let out = cx.motion.content_out();
                let y = px(w.0, k).y;
                go(w.3.visual(), h!("Offset.Y"), None, y - 3.0 * k, cx.motion.follow(), Duration::ZERO)?;
                fade(w.3.visual(), None, 0.0, out, Duration::ZERO)?;
                self.gone.push((self.root.clone(), w.3.visual().cast()?, Instant::now() + out));
                delay = out;
            }
        }
        let Some((r, text, style, pass)) = new else { return Ok(()) };
        let at = px(r, k);
        let fresh = kept.is_none();
        let verse = match (kept, pass) {
            // One that passes by is not begun again; its colour is as old as the line.
            (Some(v), _) if matches!(v.3, Verse::Passing(_)) || v.2 == style => {
                self.verse = Some(v);
                return Ok(());
            }
            (None, Some(time)) => Verse::Passing(Marquee::new(cx.gfx, at, k, &text, style, Some(time))?),
            (kept, _) => {
                let layer = match kept {
                    Some((.., Verse::Still(l))) => l,
                    _ => cx.gfx.layer()?,
                };
                layer.paint(r.w, r.h, k, |p| p.text(&text, rect(0.0, 0.0, r.w, r.h), style))?;
                if fresh {
                    layer.visual.SetOffset(Vector3 { X: at.x, Y: at.y, Z: 0.0 })?;
                }
                Verse::Still(layer)
            }
        };
        if fresh {
            let v = verse.visual();
            self.root.Children()?.InsertAtTop(v)?;
            go(v, h!("Offset.Y"), Some(at.y + 6.0 * k), at.y, cx.motion.follow(), delay)?;
            fade(v, Some(0.0), 1.0, cx.motion.reveal(), delay)?;
        }
        self.verse = Some((r, text, style, verse));
        Ok(())
    }

    /// It fades out, and then it is taken away.
    fn part_from(&mut self, v: &impl Interface, time: Duration) -> Result<()> {
        fade(v, None, 0.0, time, Duration::ZERO)?;
        self.gone.push((self.root.clone(), v.cast()?, Instant::now() + time));
        Ok(())
    }
    /// What gives way to something else in its place.
    fn shrink(&mut self, cx: &Cx, v: &Visual, r: Rect) -> Result<()> {
        if !self.over {
            self.drop_part(v);
            return Ok(());
        }
        v.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: r.h / 2.0, Z: 0.0 })?;
        let time = cx.motion.content_in();
        zoom(v, None, 0.6, time)?;
        self.part_from(v, time)
    }
    /// The parts with a layer of their own. One that both sides have goes from place to place, a button with another
    /// sign changes it where it is.
    fn pieces(&mut self, cx: &Cx) -> Result<()> {
        /// How far those that slip in are away.
        const FAR: f32 = 16.0;
        let k = cx.scale;
        let (kids, under) = (self.root.Children()?, self.under.Children()?);
        let slip = cx.motion.slip();
        let time = cx.motion.content_in();
        let mut was = std::mem::take(&mut self.pieces);
        for n in std::mem::take(&mut self.out.pieces) {
            let at = px(n.r, k);
            let old = was.iter().position(|w| w.0.key == n.key).map(|i| was.remove(i));
            let same = old.as_ref().is_some_and(|o| o.0 == n && !o.1.stale());
            // It is only written anew where it stands, unless it has become something else.
            let turns = |o: &Piece| {
                self.over
                    || match (&o.draw, &n.draw) {
                        (Shows::Sign(a, ..), Shows::Sign(b, ..)) => a != b,
                        (Shows::Words(_, a), Shows::Words(_, b)) => a.size != b.size,
                        _ => false,
                    }
            };
            let (old, layer) = match old {
                Some((o, l)) if same || !turns(&o) => (None, l),
                old => {
                    let l = cx.gfx.layer()?;
                    match (&old, n.under) {
                        (Some(o), true) => under.InsertAbove(&l.visual, &o.1.visual)?,
                        (None, true) => under.InsertAtTop(&l.visual)?,
                        (_, false) => kids.InsertAtTop(&l.visual)?,
                    }
                    (Some(old), l)
                }
            };
            if !same {
                layer.paint(n.r.w, n.r.h, k, |p| {
                    let a = p.area();
                    n.draw.paint(p, a)
                })?;
                layer.halo(if self.bar { &cx.st.bar_pal } else { &cx.st.pal }.halo.filter(|_| !n.under), HALO * k)?;
                glide(&layer.visual, at.x, at.y, None)?;
            }
            match old {
                Some(None) if self.over => {
                    if n.slips {
                        go(&layer.visual, h!("Offset.X"), Some(at.x + FAR * k), at.x, slip, Duration::ZERO)?;
                    }
                    // What lies under a page waits for what comes back over it.
                    let after = if n.under { cx.motion.cue(90.0) } else { Duration::ZERO };
                    go(&layer.visual, h!("Opacity"), Some(0.0), 1.0, slip, after)?;
                }
                Some(Some((o, l))) => {
                    self.trade(cx, (&o, &l), (&n, &layer))?;
                    // The same words, only larger or smaller: two of them on top of each other would look pale.
                    let one = matches!((&o.draw, &n.draw), (Shows::Words(a, _), Shows::Words(b, _)) if a == b);
                    if !one && !matches!(n.draw, Shows::Ground(..)) {
                        go(&layer.visual, h!("Opacity"), Some(0.0), 1.0, slip, Duration::ZERO)?;
                    }
                    if one {
                        self.drop_part(&l.visual);
                    } else if n.under {
                        // Not before the other one can be seen in full, or both would be translucent.
                        let end = cx.motion.cue(130.0);
                        fade(&l.visual, None, 0.0, time, end)?;
                        self.gone.push((self.under.clone(), l.visual.cast()?, Instant::now() + end + time));
                    } else {
                        self.part_from(&l.visual, time)?;
                    }
                }
                _ => {}
            }
            self.pieces.push((n, layer));
        }
        for (o, l) in was {
            let host = if o.under { &self.under } else { &self.root }.clone();
            let v: Visual = l.visual.cast()?;
            if !self.over {
                host.Children()?.Remove(&v)?;
                continue;
            }
            if o.slips {
                go(&v, h!("Offset.X"), None, px(o.r, k).x + FAR * k, slip, Duration::ZERO)?;
            }
            let time = if o.under { cx.motion.content_out() } else { time };
            fade(&v, None, 0.0, time, Duration::ZERO)?;
            self.gone.push((host, v, Instant::now() + time));
        }
        Ok(())
    }
    /// Both go the same way from the place of the old one to that of the new one, so that they look like one.
    fn trade(&self, cx: &Cx, (o, old): (&Piece, &Layer), (n, new): (&Piece, &Layer)) -> Result<()> {
        let k = cx.scale;
        let ((a, p), (b, q)) = (o.draw.grows(o.r), n.draw.grows(n.r));
        for (v, c) in [(&old.visual, p), (&new.visual, q)] {
            v.SetCenterPoint(Vector3 { X: c.0 * k, Y: c.1 * k, Z: 0.0 })?;
        }
        let on = cx.motion.travel();
        if matches!(n.draw, Shows::Sign(..)) && o.draw != n.draw {
            scale(&new.visual, Some(0.6), 1.0, on, Duration::ZERO)?;
            return scale(&old.visual, None, 0.6, on, Duration::ZERO);
        }
        let (from, at) = (px(o.r, k), px(n.r, k));
        let way = (at.x + q.0 * k - from.x - p.0 * k, at.y + q.1 * k - from.y - p.1 * k);
        for (v, r, far) in [(&new.visual, at, 0.0), (&old.visual, from, 1.0)] {
            let (x, y) = (r.x + way.0 * far, r.y + way.1 * far);
            go(v, h!("Offset.X"), Some(x - way.0), x, on, Duration::ZERO)?;
            go(v, h!("Offset.Y"), Some(y - way.1), y, on, Duration::ZERO)?;
        }
        scale(&new.visual, Some(a / b), 1.0, on, Duration::ZERO)?;
        scale(&old.visual, Some(1.0), b / a, on, Duration::ZERO)
    }

    /// What is painted next fades in over what is there now. Where both are alike nothing seems to happen.
    fn turn_over(&mut self, cx: &Cx) -> Result<()> {
        if let Some(c) = self.coming.take() {
            c.finish()?;
        }
        self.over = true;
        let new = cx.gfx.layer()?;
        self.root.Children()?.InsertAbove(&new.visual, &self.chrome.visual)?;
        let old = std::mem::replace(&mut self.chrome, new);
        let time = cx.motion.reveal();
        fade(&self.chrome.visual, Some(0.0), 1.0, time, Duration::ZERO)?;
        fade(&old.visual, None, 0.0, time, time.mul_f32(0.4))?;
        self.gone.push((self.root.clone(), old.visual.cast()?, Instant::now() + time.mul_f32(1.4)));
        Ok(())
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = if self.over { cx.motion.popover() } else { cx.motion.content_out() };
        if self.over {
            go(&old.clip, h!("Offset.Y"), None, px(old.area, cx.scale).y + 16.0 * cx.scale, cx.motion.slip(), Duration::ZERO)?;
        }
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are. With an `entry` what is
    /// new comes in part by part.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swap: bool, entry: Option<Entry>) -> Result<()> {
        let k = cx.scale;
        let p = px(at, k);
        if (p.w, p.h) != (self.size.w, self.size.h) {
            // Everything is somewhere else now.
            if let Some(c) = self.coming.take() {
                c.finish()?;
            }
            self.size = p;
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        let mut out = Out::default();
        let whole = entry.as_ref().filter(|_| !swap);
        let filling = self.rings.as_ref().is_some_and(|r| Instant::now() < r.1);
        let paint = |p: &mut smooth_compose::Painter| {
            let mut ui = Ui::new(p, cx.st, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.out;
        };
        let log = if whole.is_some() || filling || self.coming.is_some() {
            self.chrome.paint_logged(at.w, at.h, k, paint)?
        } else {
            self.chrome.paint(at.w, at.h, k, paint)?;
            Log::default()
        };
        if !filling {
            if let Some((v, _)) = self.rings.take() {
                self.drop_part(&v);
            }
        }
        // On a ground of its own nothing has to be lifted off what is behind the glass.
        self.chrome.halo(cx.st.ink(w).halo.filter(|_| !views::player(w)), HALO * k)?;
        self.bar = matches!(w, What::Island(_));
        self.out = out;
        self.parts(cx)?;
        self.sprites(cx)?;
        let page = rect(0.0, 0.0, at.w, at.h);
        let area = rect(0.0, 0.0, p.w, p.h);
        let strips = [Strip { layer: &self.chrome, y: 0.0, h: p.h, soft: None }];
        match (whole, &mut self.coming) {
            (Some(e), _) => {
                let over = self.chrome.visual.cast()?;
                (self.coming, self.rings) = come_in(cx, e, (&self.root, &over), &strips, &log, (area, (0.0, 0.0), page))?;
                if let (Some(c), Some(caret)) = (&mut self.coming, &self.caret) {
                    c.hide(&caret.visual.cast()?)?;
                }
                // What moves by itself is not painted, but belongs to the page.
                let own = [
                    self.ring.as_ref().map(|f| f.visual.cast::<Visual>()),
                    self.wave.as_ref().map(|w| w.2.visual.cast()),
                    self.marquee.as_ref().map(|m| m.2.visual.cast()),
                    self.verse.as_ref().map(|v| v.3.visual().cast()),
                ];
                for v in own.into_iter().flatten() {
                    fade(&v?, Some(0.0), 1.0, cx.motion.reveal(), cx.motion.cue(e.lead + e.pace * 90.0))?;
                }
            }
            (None, Some(c)) => c.more(cx.gfx, &strips, &parts(&log.marks, area, k), rise(cx, 1.0), halo(cx))?,
            _ => {}
        }
        match self.out.body {
            Some((area, total)) => {
                if swap || self.body.as_ref().is_none_or(|b| b.area != area || b.total != total) {
                    let was = self.body.take();
                    let mut b = Body::new(cx, &self.root, area, total)?;
                    if swap {
                        b.scroll = 0.0;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                    } else if let Some(old) = was {
                        self.drop_part(&old.clip);
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        // It must be in its place before it is seen for the first time.
                        b.slide.set(-(b.scroll * k).round())?;
                    }
                    if self.over {
                        // The rest is on its way first.
                        let after = cx.motion.cue(45.0);
                        let y = px(area, k).y;
                        go(&b.clip, h!("Offset.Y"), Some(y + 24.0 * k), y, cx.motion.travel(), after)?;
                        go(&b.clip, h!("Opacity"), Some(0.0), 1.0, cx.motion.slip(), after)?;
                    }
                    self.body = Some(b);
                }
                let b = self.body.as_mut().unwrap();
                b.show_up(cx, w, entry.as_ref(), page)?;
                if let Some(r) = b.out.centre.filter(|_| b.centred.is_none()) {
                    // It begins at the right line.
                    b.centred = Some(r);
                    b.resume(cx, w, r.cy() - b.area.h * MIDDLE)?;
                }
            }
            None => {
                if let Some(b) = self.body.take() {
                    if swap || self.over {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        self.over = false;
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    fn parts(&mut self, cx: &Cx) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.drop_part(&w.2.visual);
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        kids.InsertAtTop(&w.visual)?;
                        if self.over {
                            go(&w.visual, h!("Opacity"), Some(0.0), 1.0, cx.motion.slip(), Duration::ZERO)?;
                        }
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some((r, _, w)) = self.wave.take() {
                    self.shrink(cx, &w.visual.cast()?, r)?;
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.drop_part(&m.2.visual);
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s, None)?;
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    if self.over {
                        self.part_from(&m.2.visual, cx.motion.content_in())?;
                    } else {
                        self.drop_part(&m.2.visual);
                    }
                }
            }
        }
        self.verse(cx)?;
        self.pieces(cx)?;
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove.
    fn sprites(&mut self, cx: &Cx) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, &cx.st.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let ground = if s.draw == Drawn::Mark { r.h / 2.0 } else { self.ground(cx, r.h) };
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: ground, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, GROWTH)?;
                        }
                    }
                    if self.held.as_deref() != Some(s.key.strip_prefix(COUNT).unwrap_or(&s.key)) {
                        glide(holder, r.x, r.y, cx.motion.follow().filter(|_| !fresh))?;
                    }
                    if fresh && !first {
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), Duration::ZERO)?;
                    }
                }
            }
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (_, l) in old {
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, l)), _) => {
                    zoom(&l.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => d.visual.cast()?,
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        Ok(())
    }
    /// A picture and the number on it.
    fn with_count(&self, key: &str) -> impl Iterator<Item = &Live> {
        [self.sprites.get(key), self.sprites.get(&format!("{COUNT}{key}"))].into_iter().flatten()
    }
    /// Put a held sprite under the pointer.
    pub fn carry(&self, key: &str, x: f32, k: f32) -> Result<()> {
        for (l, s) in self.with_count(key).filter_map(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), (s.r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.edge == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        self.with_count(key).filter_map(|l| l.pic.as_ref()).try_for_each(|(_, l)| Self::feel(cx, l, p))
    }
    fn feel(cx: &Cx, l: &Layer, p: Poke) -> Result<()> {
        let up = if cx.st.cfg.bar.edge == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.edge == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw == Drawn::Mark).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel().map(|w| w.h), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way a little under the finger.
    pub fn press(&self, cx: &Cx, p: Place, down: bool) -> Result<()> {
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            Place::Body(_) => self.body.as_ref().map(|b| &b.hover),
        };
        let (by, on) = if down { (1.5 * cx.scale, cx.motion.feedback()) } else { (0.0, cx.motion.follow()) };
        frame.map_or(Ok(()), |f| f.squeeze(by, on))
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.body.as_ref().filter(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(Place::Body);
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) => self.body.as_ref()?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(match (p, &self.body) {
            (Place::Body(_), Some(b)) => r.offset(b.area.x, b.area.y - b.scroll),
            _ => r,
        })
    }
    /// Whether something in the scrolled part can be seen.
    pub fn in_view(&self, r: Rect) -> bool {
        self.body.as_ref().is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above the scrolled part, the part itself, the rest.
    pub fn order(&self) -> Vec<Place> {
        let chrome = (0..self.out.spots.len()).map(Place::Chrome);
        let Some(b) = &self.body else { return chrome.collect() };
        let (top, bottom): (Vec<_>, Vec<_>) = chrome.partition(|p| matches!(p, Place::Chrome(i) if self.out.spots[*i].r.y < b.area.y));
        top.into_iter().chain((0..b.out.spots.len()).map(Place::Body)).chain(bottom).collect()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| {
            let b = self.body.as_ref()?;
            find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))
        })
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| {
            let b = self.body.as_ref()?;
            b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))
        })
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.r, s.glow?))));
        let time = cx.motion.hover();
        let later = Instant::now() + time;
        // It does not travel: one goes out here while another lights up there.
        let elsewhere = |f: &Frame, r: Rect| f.at().is_some_and(|a| a != r);
        let mut done = [false; 2];
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if let Some(f) = self.hover.take_if(|f| elsewhere(f, px(r, k))) {
                    f.hide(time)?;
                    self.gone.push((self.root.clone(), f.visual.cast()?, later));
                }
                if self.hover.is_none() {
                    let f = Frame::new(cx.gfx, (self.size.w, self.size.h), 0.0, cx.st.pal.glow)?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                f.go(px(r, k), q * k, None, time)?;
                done[0] = true;
            }
            Some((Place::Body(_), r, q)) => {
                if let Some(b) = &mut self.body {
                    let r = px(r, k);
                    if elsewhere(&b.hover, r) {
                        let f = Frame::new(cx.gfx, (b.area.w * k, b.total * k), 0.0, cx.st.pal.glow)?;
                        b.scroller.Children()?.InsertAbove(&f.visual, &b.hover.visual)?;
                        let old = std::mem::replace(&mut b.hover, f);
                        old.hide(time)?;
                        self.gone.push((b.scroller.clone(), old.visual.cast()?, later));
                    }
                    b.hover.go(r, q * k, None, time)?;
                    done[1] = true;
                }
            }
            None => {}
        }
        if let Some(f) = self.hover.as_ref().filter(|_| !done[0]) {
            f.hide(time)?;
        }
        if let Some(b) = self.body.as_ref().filter(|_| !done[1]) {
            b.hover.hide(time)?;
        }
        Ok(())
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        if let Some(f) = self.body.as_ref().and_then(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            Place::Body(_) => {
                let Some(b) = &mut self.body else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        if let Some((r, b)) = self.body.as_mut().and_then(|b| Some((b.out.centre?, b))) {
            if b.centred.replace(r) == Some(r) {
                return Ok(());
            }
            // By itself, so without the mark that shows where one has scrolled to.
            return b.roll(cx, w, r.cy() - b.area.h * MIDDLE, cx.motion.feedback());
        }
        match self.body.as_mut().and_then(|b| Some((b.out.ring.map(|r| r.0).or(b.out.caret)?, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The pointer may be anywhere on the page. `fine`: from a touchpad,
    /// whose steps are a movement of their own, which the list has to keep up with.
    pub fn scroll(&mut self, cx: &Cx, w: &What, by: f32, fine: bool) -> Result<bool> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega * if fine { 2.4 } else { 0.77 }, 1.0));
        match self.body.as_mut().filter(|b| b.limit() > 0.0) {
            Some(b) => b.go(cx, w, b.scroll + by, spring).map(|_| true),
            None => Ok(false),
        }
    }

    /// All of it at once.
    fn arrive(&self, cx: &Cx, after: f32, time: f32) -> Result<()> {
        for v in [&self.root, &self.above] {
            fade(v, Some(0.0), 1.0, cx.motion.cue(time), cx.motion.cue(after))?;
        }
        Ok(())
    }
    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        for c in std::iter::once(&mut self.coming).chain(self.body.as_mut().map(|b| &mut b.coming)) {
            if let Some(c) = c.take_if(|c| now >= c.until) {
                let _ = c.finish();
            }
        }
        let rolling = self.body.as_mut().and_then(|b| b.slide.tick(now));
        let coming = self.coming.iter().chain(self.body.as_ref().and_then(|b| b.coming.as_ref())).map(|c| c.until).chain(rolling);
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).chain(coming).min()
    }
}

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
    /// Where a menu was called for.
    born: Option<(f32, f32)>,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows. `opens`: somebody has just called for it. `born`: where a menu
    /// was called for.
    #[allow(clippy::too_many_arguments)]
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32), opens: bool, born: Option<(f32, f32)>) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_)) {
            glass.over()?;
        }
        glass.high(!matches!(what, What::Island(_)))?;
        glass.style(style, &cx.st.pal)?;
        glass.dye(cx.st.ink(what).tint, Duration::ZERO)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what), swapped: false, page: Page::new(cx, &glass)?, glass, old: vec![], rect: r, born };
        s.glass.move_to(s.shape(cx, r), None)?;
        let entry = match what {
            _ if !opens => None,
            // The glass has to be there first, and nobody wants to wait for the last entry.
            What::Menu(_) => s.entry(cx, 60.0, 0.6),
            _ => s.entry(cx, 25.0, 1.0),
        };
        s.page.paint(cx, &s.glass, what, r, false, entry)?;
        Ok(s)
    }
    /// How the parts of what is shown come in, if they do it one by one.
    fn entry(&self, cx: &Cx, lead: f32, pace: f32) -> Option<Entry> {
        if cx.motion.reduced || !views::parted(&self.what) {
            return None;
        }
        if let (What::Menu(_), Some((_, y))) = (&self.what, self.born) {
            // Out of the point that was clicked, wherever the bar is.
            let down = y < self.rect.cy();
            return Some(Entry { side: if down { Side::Top } else { Side::Bottom }, from: if down { -1.0 } else { 1.0 }, lead, pace, line: 0.0 });
        }
        let bottom = cx.st.cfg.bar.edge == Edge::Bottom;
        // What was found begins next to what was typed.
        let down = views::reads_down(cx.st, &self.what) || !bottom;
        let middle = crate::overlay::in_the_middle(&self.what);
        Some(Entry { side: if down { Side::Top } else { Side::Bottom }, from: if bottom || middle { 1.0 } else { -1.0 }, lead, pace, line: 0.0 })
    }
    /// A menu opens out of the point that was clicked. Its entries stand still: the glass only uncovers them.
    pub fn unfold(&self, cx: &Cx) -> Result<()> {
        self.glass.show()?;
        let Some(ways) = cx.motion.menu(self.rect.h) else { return Ok(()) };
        self.glass.move_to(Shape { rect: px(self.seed(21.0, 30.0), cx.scale), radius: 90.0 * cx.scale }, None)?;
        self.glass.move_to(self.shape(cx, self.rect), Some(ways))?;
        self.still(cx)?;
        fade(&self.glass.root, Some(0.0), 1.0, cx.motion.cue(40.0), Duration::ZERO)
    }
    /// And runs together again at the same point.
    pub fn fold(&self, cx: &Cx) -> Result<()> {
        let Some(ways) = cx.motion.fold() else { return self.glass.hide() };
        let end = Shape { rect: px(self.seed(14.0, 14.0), cx.scale), radius: 7.0 * cx.scale };
        self.still(cx)?;
        self.page.leave(cx.motion.cue(90.0))?;
        self.glass.shrink(end, ways, cx.motion.cue(270.0), cx.motion.cue(80.0))
    }
    /// The corner next to where it was called for, as a box of this size.
    fn seed(&self, w: f32, h: f32) -> Rect {
        let (r, (x, y)) = (self.rect, self.born.unwrap_or((self.rect.x, self.rect.y)));
        rect(x.clamp(r.x, (r.right() - w).max(r.x)), y.clamp(r.y, (r.bottom() - h).max(r.y)), w, h)
    }
    fn still(&self, cx: &Cx) -> Result<()> {
        let r = px(self.rect, cx.scale);
        for v in [&self.page.root, &self.page.above] {
            v.StopAnimation(h!("Offset"))?;
            v.SetOffset(Vector3 { X: r.x, Y: r.y, Z: 0.0 })?;
        }
        Ok(())
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(&self.what, r.h) * cx.scale }
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, on: Option<Ways>) -> Result<()> {
        let key = views::key(cx.st, what);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        if change == views::Change::InPlace && other && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        // The line with the tools stands still while the page over it changes.
        let still = views::docked(&self.what) && views::docked(what);
        let bar = |w: &What| matches!(w, What::Island(_));
        let (from_bar, to_bar) = (bar(&self.what), bar(what));
        let was_full = views::player(&self.what);
        self.what = what.clone();
        self.glass.high(!to_bar)?;
        if from_bar != to_bar && cx.st.bar_pal.tint != cx.st.pal.tint {
            self.glass.dye(cx.st.ink(what).tint, cx.motion.content_in())?;
        }
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list is another one.
            self.key = key;
            self.swapped = true;
            let entry = self.entry(cx, 15.0, 0.45);
            self.page.paint(cx, &self.glass, what, r, true, entry)?;
        } else if change == views::Change::Page {
            self.key = key;
            let ring = self.page.ring.as_ref().and_then(|f| f.at());
            let mut next = Page::new(cx, &self.glass)?;
            // The selection frame crosses over from the old page.
            if let Some(at) = ring {
                let f = Frame::new(cx.gfx, (px(r, cx.scale).w, px(r, cx.scale).h), (2.0 * cx.scale).round(), cx.st.pal.accent)?;
                f.go(at, 12.0 * cx.scale, None, Duration::ZERO)?;
                next.root.Children()?.InsertAtTop(&f.visual)?;
                next.size = px(r, cx.scale);
                self.glass.pin(&next.root, next.size.w, next.size.h)?;
                self.glass.pin(&next.above, next.size.w, next.size.h)?;
                next.ring = Some(f);
            }
            // Out of the bar it takes its time; from one page to the next it is quick.
            let mut entry = if from_bar { self.entry(cx, 55.0, 1.0) } else { self.entry(cx, 15.0, 0.45) };
            if let Some(e) = entry.as_mut().filter(|_| still) {
                e.line = views::tools::DOCK;
            }
            let parted = entry.is_some();
            next.paint(cx, &self.glass, what, r, false, entry)?;
            // A picture that fills the glass comes in over what was there, or the glass would be empty for a moment.
            let full = views::player(what) || was_full;
            let (out, into) = (if full { cx.motion.popover() } else { cx.motion.content_out() }, cx.motion.content_in());
            if to_bar && !from_bar {
                next.arrive(cx, 30.0, 120.0)?;
            } else if !into.is_zero() && !parted {
                let (ax, ay) = self.glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, cx.motion.cue(35.0))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    if full {
                        scale(v, Some(0.92), 1.0, cx.motion.rise(), Duration::ZERO)?;
                    } else {
                        zoom(v, Some(0.95), 1.0, into * 3)?;
                    }
                }
            }
            let was = std::mem::replace(&mut self.page, next);
            was.leave(out)?;
            self.old.push((was, Instant::now() + out));
        } else if sized || other || change == views::Change::Side || dirty & views::topics(what) != 0 {
            if change == views::Change::Side {
                self.key = key;
                self.page.turn_over(cx)?;
            }
            self.page.paint(cx, &self.glass, what, r, false, None)?;
        }
        self.rect = r;
        self.glass.move_to(self.shape(cx, r), on)
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &cx.st.pal)?;
        self.glass.dye(cx.st.ink(&self.what).tint, Duration::ZERO)?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        next.paint(cx, &self.glass, &self.what, self.rect, false, None)?;
        if let (Some(b), Some(old)) = (&mut next.body, &self.page.body) {
            b.resume(cx, &self.what, old.scroll)?;
        }
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_meet_without_sharing_a_pixel() {
        for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for size in [0.88, 1.0, 1.14, 1.3] {
                let k: f32 = screen * size;
                for i in 0..20 {
                    let (y, h) = strip(i, 1e5, k);
                    let next = strip(i + 1, 1e5, k).0;
                    assert_eq!((y * k).round() + (h * k).ceil(), (next * k).round(), "strip {i} at {k}");
                    assert!(((y * k) - (y * k).round()).abs() < 0.01);
                }
            }
        }
    }
}
