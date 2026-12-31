//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const SWAP: char = '\u{E8AB}';
    pub const SPACES: char = '\u{E7C4}';
    pub const PAD: char = '\u{E70B}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const MIC_OFF: char = '\u{F781}';
    pub const MAIL: char = '\u{E715}';
    pub const NOTE: char = '\u{EC4F}';
    pub const ERASE: char = '\u{E94F}';
    pub const EDIT: char = '\u{E70F}';
    pub const PEN: char = '\u{E76D}';
    pub const MARKER: char = '\u{E7E6}';
    pub const UNDO: char = '\u{E7A7}';
    pub const REDO: char = '\u{E7A6}';
    pub const SAVE: char = '\u{E74E}';
    pub const CUP: char = '\u{EC32}';
    pub const KEY: char = '\u{E8D7}';
    pub const CHAT: char = '\u{E8BD}';
    pub const NEWS: char = '\u{E7BC}';
    pub const TERMINAL: char = '\u{E756}';
    pub const PULSE: char = '\u{E9D9}';
    pub const ROCKET: char = '\u{E7B5}';
    pub const SHUFFLE: char = '\u{E8B1}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const REPEAT_ONE: char = '\u{E8ED}';
    pub const QUOTE: char = '\u{E90A}';
    pub const STOP: char = '\u{E71A}';
    pub const SEND: char = '\u{E724}';
    pub const CUT: char = '\u{E8C6}';
    pub const RENAME: char = '\u{E8AC}';
    pub const SORT: char = '\u{E8CB}';
    pub const EYE: char = '\u{E890}';
    pub const SHARE: char = '\u{E72D}';
    pub const OUT: char = '\u{E78B}';
    pub const OPEN: char = '\u{E838}';
    pub const STAR: char = '\u{E734}';
    pub const PALETTE: char = '\u{E790}';
    pub const PRINT: char = '\u{E749}';
    pub const PAST: char = '\u{E81C}';
    pub const PACK: char = '\u{F012}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// How many messages wait, in the corner of the icon under it.
    Count(usize),
    /// The mark of Start.
    Mark,
    /// Up to four of them, small, on one tile.
    Group(Vec<Drawn>),
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Count(a), Drawn::Count(b)) => a == b,
            (Drawn::Mark, Drawn::Mark) => true,
            (Drawn::Group(a), Drawn::Group(b)) => a == b,
            _ => false,
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    /// What belongs in the middle of the scrolled part.
    pub centre: Option<Rect>,
    /// The line of the scrolled part that is being sung.
    pub sung: Option<smooth_compose::parts::Line>,
    /// A line that makes way for the next one. One that is too long passes by once, in so many seconds.
    pub verse: Option<(Rect, String, TextStyle, Option<f32>)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    pub pieces: Vec<Piece>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

/// A part of a page with a layer of its own. When the other side of the page has it too, under the same key, it goes from
/// one place to the other.
#[derive(Clone, PartialEq)]
pub struct Piece {
    pub key: &'static str,
    pub r: Rect,
    pub draw: Shows,
    /// It comes in from the right, and goes out there.
    pub slips: bool,
    /// It lies under everything that is painted on the page.
    pub under: bool,
}
impl Piece {
    pub fn new(key: &'static str, r: Rect, draw: Shows) -> Piece {
        Piece { key, r, draw, slips: false, under: false }
    }
    pub fn below(key: &'static str, r: Rect, draw: Shows) -> Piece {
        Piece { under: true, ..Piece::new(key, r, draw) }
    }
}
#[derive(Clone)]
pub enum Shows {
    Sign(PlaySign, f32, Color),
    Words(String, TextStyle),
    /// With these corners.
    Picture(Rc<Bitmap>, f32),
    /// One colour with these corners, from this height down.
    Ground(Color, f32, f32),
    /// A picture goes over into this colour. So much of it at the bottom is nothing else.
    Veil(Color, f32),
}
impl PartialEq for Shows {
    fn eq(&self, o: &Shows) -> bool {
        match (self, o) {
            (Shows::Sign(a, s, c), Shows::Sign(b, t, d)) => (a, s, c) == (b, t, d),
            (Shows::Words(a, s), Shows::Words(b, t)) => (a, s) == (b, t),
            (Shows::Picture(a, q), Shows::Picture(b, r)) => Rc::ptr_eq(a, b) && q == r,
            (Shows::Ground(a, q, s), Shows::Ground(b, r, t)) => (a, q, s) == (b, r, t),
            (Shows::Veil(a, q), Shows::Veil(b, r)) => (a, q) == (b, r),
            _ => false,
        }
    }
}
impl Shows {
    pub fn paint(&self, p: &mut Painter, r: Rect) {
        match self {
            Shows::Sign(s, size, col) => play_sign(p, *s, r, *size, *col),
            Shows::Words(t, style) => p.text(t, r, *style),
            Shows::Picture(b, q) => p.image(b, r, *q, 1.0),
            Shows::Ground(col, q, from) => {
                p.clip(rect(r.x, r.y + from, r.w, r.h - from));
                p.fill(r, *q, *col);
                p.unclip();
            }
            Shows::Veil(col, rest) => {
                let h = r.h - rest;
                p.fill_gradient(rect(r.x, r.y, r.w, h + 1.0), 0.0, &[(0.0, col.alpha(0.0)), (0.55, col.alpha(0.62)), (1.0, *col)], false);
                p.fill(rect(r.x, r.y + h, r.w, *rest), 0.0, *col);
            }
        }
    }
    /// How large it is, next to another one of its kind, and the point in `r` that stays when it grows.
    pub fn grows(&self, r: Rect) -> (f32, (f32, f32)) {
        match self {
            Shows::Sign(.., size, _) => (*size, (r.w / 2.0, r.h / 2.0)),
            Shows::Words(_, style) => (style.size, (0.0, r.h / 2.0)),
            Shows::Picture(..) => (r.w, (0.0, 0.0)),
            _ => (1.0, (0.0, 0.0)),
        }
    }
}
fn play_sign(p: &mut Painter, s: PlaySign, r: Rect, size: f32, col: Color) {
    let (x, y) = (r.cx(), r.cy());
    match s {
        PlaySign::Back | PlaySign::Skip => {
            // Two triangles that touch. The other way round for going back.
            let d = if s == PlaySign::Back { -1.0 } else { 1.0 };
            let (h, w) = (size * 0.37, size / 2.0);
            let one = |tip: f32| vec![(x + d * tip, y), (x + d * (tip - w * 1.1), y - h), (x + d * (tip - w * 1.1), y + h)];
            p.shape(&[one(w), one(w * 0.1)], size * 0.09, col);
        }
        PlaySign::Pause => {
            let w = size * 0.27;
            for left in [x - size * 0.39, x + size * 0.39 - w] {
                p.fill(rect(left, y - size / 2.0, w, size), w * 0.38, col);
            }
        }
        PlaySign::Play => {
            // Its weight is on the left, so it stands a little to the right.
            let (l, h) = (x - size * 0.36, size * 0.53);
            p.shape(&[vec![(l, y - h), (l + size * 0.9, y), (l, y + h)]], size * 0.13, col);
        }
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum PlaySign {
    Back,
    Play,
    Pause,
    Skip,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    /// The filled signs of a player, drawn here so that they look the same with every font. `size` is how wide the ones
    /// to skip with are, and how high the others.
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.p.fill(t, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(x, t.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// A tall slider: full where it is white, with its value written in it.
    pub fn level(&mut self, r: Rect, value: f32, glyph: char, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let (q, full) = ((r.h * 0.34).min(17.0), self.c.text);
        let on = if self.c.dark { smooth_core::color::rgb(0x141416) } else { Color::WHITE };
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.clip(fill);
        self.p.fill(r, q, full);
        self.p.unclip();
        self.p.icon(glyph, rect(r.x + 2.0, r.y, r.h, r.h), 19.0, on);
        let n = rect(r.right() - 58.0, r.y, 42.0, r.h);
        self.right(&format!("{}", (v * 100.0).round() as u32), n, 14.0, 600, if fill.right() > n.right() - 12.0 { on } else { full });
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let mut room = r.inset(3.0, 3.0);
        let mut cells = room.columns(items.len(), 3.0);
        // Words of very different length share the room by what they need.
        let need: Vec<f32> = items.iter().map(|i| self.p.measure(&i.0, 12.5, 600) + 10.0).collect();
        if need.iter().zip(&cells).any(|(n, c)| *n > c.w) {
            let spare = (room.w - 3.0 * (items.len() - 1) as f32 - need.iter().sum::<f32>()) / items.len() as f32;
            cells = need.iter().map(|n| (room.cut_left(n + spare), room.cut_left(3.0)).0).collect();
        }
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f.secret();
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| {
            let prefix: String = shown.chars().take(at).collect();
            self.p.measure(&prefix, size, 400)
        };
        let caret = x(if on { t.display_caret() } else { t.caret });
        let preedit = on.then(|| t.preedit_range()).flatten().map(|(l, r)| (x(l), x(r)));
        let marked = if preedit.is_some() {
            None
        } else {
            let m = t.selection();
            (m.0 != m.1).then(|| (x(m.0), x(m.1)))
        };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = preedit {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// How far a number reaches over the icon it belongs to, to each side and up.
const OVER: (f32, f32) = (7.0, 5.0);
/// Where a number goes. It has the middle and the foot of the icon, so that both grow and hop as one.
pub fn over_icon(icon: Rect) -> Rect {
    rect(icon.x - OVER.0, icon.y - OVER.1, icon.w + 2.0 * OVER.0, icon.h + OVER.1)
}
pub fn said(n: usize) -> String {
    if n > 99 {
        "99+".into()
    } else {
        n.to_string()
    }
}
fn count(p: &Painter, c: &Palette, n: usize, r: Rect) {
    let t = said(n);
    let h = 15.0;
    let w = (p.measure(&t, 10.0, 700) + 8.0).clamp(h, r.w);
    let q = rect(r.right() - w, r.y, w, h);
    // A dark line keeps it off the picture below.
    p.fill(q.inset(-1.0, -1.0), h / 2.0 + 1.0, Color::BLACK.alpha(if c.dark { 0.45 } else { 0.16 }));
    p.fill(q, h / 2.0, c.accent);
    p.text(&t, q, Ui::style(10.0, 700, c.on_accent, Align::Center));
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Count(n) => count(p, c, *n, r),
        Drawn::Group(v) => {
            p.fill(r, r.h * 0.26, c.track);
            let gap = (r.h * 0.07).max(1.5);
            let s = (r.h - gap * 3.0) / 2.0;
            for (i, d) in v.iter().take(4).enumerate() {
                // Two stand next to each other in the middle.
                let y = if v.len() < 3 { (r.h - s) / 2.0 } else { gap + (i / 2) as f32 * (s + gap) };
                draw_sprite(p, c, d, rect(r.x + gap + (i % 2) as f32 * (s + gap), r.y + y, s, s));
            }
        }
        // Four drops around a point.
        Drawn::Mark => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let s = r.h * 0.285;
                let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                p.fill(q, s * 0.38, if dx * dy > 0.0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, smooth_core::i18n::tr(u))
}
