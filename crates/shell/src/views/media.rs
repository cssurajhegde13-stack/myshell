//! The player: what plays, with its cover or the words to it, and what is being downloaded.
use super::bar::music_color;
use crate::desk::Search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::parts::{clock, Line, Step};
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Tool;
use smooth_core::date::countdown;
use smooth_core::downloads::Item;
use smooth_core::i18n::{percent, tr};
use smooth_core::lyrics::{self, Lyrics};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Cmd, Repeat, Track};

// Music.

/// The letters of the lyrics, and how high a line of them is at least.
const LETTERS: (f32, u16) = (22.0, 700);
const LINE: f32 = 28.0;
/// Around the text of a line.
const SIDE: f32 = 14.0;
const ABOVE: f32 = 7.0;

/// How the buttons to skip and to pause are laid out: from one middle to the next, how large their signs are, and the
/// disc behind the one in the middle.
#[derive(Clone, Copy)]
pub(super) struct Keys {
    step: f32,
    skip: f32,
    toggle: f32,
    disc: Option<f32>,
    /// The page opens as a whole. Then the signs may move by themselves.
    own: bool,
}
pub(super) const CARD: Keys = Keys { step: 48.0, skip: 16.0, toggle: 13.0, disc: Some(24.0), own: false };
pub(super) const PREVIEW: Keys = Keys { step: 44.0, skip: 15.0, toggle: 11.0, disc: Some(16.0), own: false };
const LARGE: Keys = Keys { step: 90.0, skip: 26.0, toggle: 28.0, disc: None, own: true };

/// What the three are called among the pieces of a page.
pub(super) const KEYS: [&str; 3] = ["back", "toggle", "on"];
/// Back, play or pause, and on, around `at`. What the player cannot do is only shown.
pub(super) fn transport(ui: &mut Ui, at: (f32, f32), k: Keys, playing: bool, does: [Option<Act>; 3]) {
    let c = ui.c;
    let toggle = if playing { (PlaySign::Pause, tr("Pause")) } else { (PlaySign::Play, tr("Play")) };
    let all = [(PlaySign::Back, tr("Previous")), toggle, (PlaySign::Skip, tr("Next"))];
    for (i, ((sign, label), act)) in all.into_iter().zip(does).enumerate() {
        let (x, mid) = (at.0 + (i as f32 - 1.0) * k.step, i == 1);
        let q = match k.disc {
            Some(d) if mid => d,
            _ => (k.step * 0.4).min(26.0),
        };
        let r = rect(x - q, at.1 - q, 2.0 * q, 2.0 * q);
        let ink = c.text.alpha(c.text.a * if act.is_some() { 0.88 } else { 0.3 });
        let ink = match k.disc {
            Some(d) if mid => {
                ui.p.circle(x, at.1, d, c.text.alpha(if act.is_some() { 1.0 } else { 0.3 }));
                if c.dark {
                    smooth_core::color::rgb(0x0a0a0c)
                } else {
                    Color::WHITE
                }
            }
            _ => ink,
        };
        let draw = Shows::Sign(sign, if mid { k.toggle } else { k.skip }, ink);
        match k.own {
            true => ui.out.pieces.push(Piece::new(KEYS[i], r, draw)),
            false => draw.paint(ui.p, r),
        }
        key(ui, r, label, q, act);
    }
}
/// The place of one of these buttons. A click with the right one on pause is the end of it.
pub(super) fn key<'a>(ui: &'a mut Ui, r: Rect, label: &str, q: f32, act: Option<Act>) -> &'a mut Spot {
    let able = act.is_some();
    let act = act.unwrap_or(Act::None);
    let stops = matches!(act, Act::Media(Cmd::Toggle));
    let s = ui.spot(r, label, q, act);
    if !able {
        // Nothing to press, but not a part of what is behind it either.
        s.glow = None;
    }
    if stops {
        s.alt = Act::Media(Cmd::Stop);
    }
    s
}
/// The picture of what plays, or that of its app.
pub(super) fn cover(ui: &mut Ui, r: Rect, q: f32) {
    let st = ui.st;
    match (&st.cover, &st.track) {
        (Some(k), _) => ui.p.image(&k.1, r, q, 1.0),
        (None, Some(t)) => {
            ui.p.fill(r, q, ui.c.track);
            ui.picture(&IconRef::App(t.app.clone()), r.center(r.w * 0.5, r.w * 0.5));
        }
        _ => {}
    }
}
/// The title over the artist, in the middle of `r`.
pub(super) fn names(t: &Track, c: &Palette, r: Rect, size: f32) -> [Piece; 2] {
    let line = (size * 1.45).round();
    let y = r.cy() - line;
    let by = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    let words = |t: &str, size, weight, col| Shows::Words(t.into(), Ui::style(size, weight, col, Align::Left));
    [Piece::new("title", rect(r.x, y, r.w, line), words(&t.title, size, 700, c.text)), Piece::new("artist", rect(r.x, y + line, r.w, line), words(by, size - 1.5, 600, c.dim))]
}
/// A line that is white as far as it has come.
fn bar(ui: &mut Ui, r: Rect, v: f32) {
    let c = ui.c;
    ui.p.fill(r, r.h / 2.0, c.text.alpha(0.22));
    ui.p.fill(rect(r.x, r.y, (r.w * v.clamp(0.0, 1.0)).max(r.h), r.h), r.h / 2.0, c.text.alpha(0.92));
}
/// How far it is, at the top of `r`, with the times under it.
pub(super) fn seek(ui: &mut Ui, r: Rect, t: &Track) {
    if t.duration <= 0.0 {
        return;
    }
    let c = ui.c;
    let now = t.now();
    let v = (now / t.duration) as f32;
    bar(ui, rect(r.x, r.y - 2.5, r.w, 5.0), v);
    if t.can_seek {
        let s = ui.spot(rect(r.x, r.y - 9.0, r.w, 18.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
        (s.role, s.glow, s.value) = (Role::Slider, None, v);
    }
    let times = rect(r.x, r.y + 11.0, r.w, 17.0);
    ui.text(&countdown(now as i64), times, 11.5, 600, c.dim);
    ui.right(&format!("-{}", countdown((t.duration - now) as i64)), times, 11.5, 600, c.dim);
}

const PLAYER: (f32, f32) = (384.0, 636.0);
/// From the edge to what is written.
const EDGE: f32 = 28.0;

pub fn player_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (PLAYER.0, if st.track.is_some() { PLAYER.1.min(ctx.h - 24.0) } else { 210.0 })
}
/// The cover, or the words, over the buttons.
pub fn player(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let corner = super::radius(&What::Tool(Tool::Music), a.h);
    let back = |ui: &mut Ui| {
        let r = rect(15.0, 14.0, 32.0, 32.0);
        ui.p.fill(r, 16.0, Color::BLACK.alpha(0.32));
        ui.p.icon(g::LEFT, r, 16.0, Color::WHITE);
        ui.spot(r, tr("Back"), 16.0, Act::Open(What::Home));
    };
    let Some(t) = &st.track else {
        back(ui);
        ui.empty(rect(a.x, a.y + 30.0, a.w, a.h - 30.0), g::NOTE, "Nothing is playing", "Start a song or a video in any app");
        return;
    };
    let tint = music_color(st);
    let ground = tint.mix(if c.dark { Color::BLACK } else { Color::WHITE }, 0.8);
    let up = |y: f32| a.bottom() - y;
    // Not behind the cover: it would shine through at the round corners.
    let from = if st.words || st.cover.is_none() { 0.0 } else { up(285.0) };
    ui.out.pieces.push(Piece::below("ground", a, Shows::Ground(ground, corner, from)));
    let wide = rect(EDGE, 0.0, a.w - 2.0 * EDGE, 0.0);
    if st.words {
        words_page(ui, t, rect(wide.x, 57.0, wide.w, up(PLAYER.1 - 446.0) - 57.0));
    } else {
        // The cover goes over into its own colour.
        let end = up(285.0);
        match &st.cover {
            Some(k) => {
                ui.out.pieces.push(Piece::below("cover", rect(0.0, 0.0, a.w, a.w), Shows::Picture(k.1.clone(), corner)));
                // It covers what is left of the picture, also when that swings a little too far.
                let rest = (a.w - end).max(0.0) + 18.0;
                ui.out.pieces.push(Piece::below("veil", rect(0.0, end - 150.0, a.w, 150.0 + rest), Shows::Veil(ground, rest)));
            }
            None => {
                ui.p.clip(rect(0.0, 0.0, a.w, end));
                ui.p.fill_gradient(rect(0.0, 0.0, a.w, a.w), corner, &[(0.0, tint.mix(ground, 0.35)), (1.0, ground)], false);
                ui.picture(&IconRef::App(t.app.clone()), rect(0.0, 0.0, a.w, end).center(112.0, 112.0));
                ui.p.unclip();
                ui.p.fill_gradient(rect(0.0, end - 150.0, a.w, 151.0), 0.0, &[(0.0, ground.alpha(0.0)), (0.55, ground.alpha(0.62)), (1.0, ground)], false);
            }
        }
        let r = rect(wide.x, up(268.0), wide.w, 54.0);
        if let Some(act) = super::home::player_target(st, &t.app) {
            let w = ui.p.measure(&t.title, 19.0, 700).min(r.w);
            ui.spot(rect(r.x - 8.0, r.y, w + 16.0, r.h), tr("Open"), 12.0, act).detail = t.title.clone();
        }
        ui.out.pieces.extend(names(t, &c, r, 19.0));
    }
    seek(ui, rect(wide.x, up(178.0), wide.w, 30.0), t);
    let does = [t.can_prev.then_some(Act::Media(Cmd::Prev)), Some(Act::Media(Cmd::Toggle)), t.can_next.then_some(Act::Media(Cmd::Next))];
    transport(ui, (a.cx(), up(114.0)), LARGE, t.playing, does);
    // The volume.
    let y = up(66.0);
    let volume = if st.sound.muted { 0.0 } else { st.sound.volume };
    let quiet = rect(wide.x - 6.0, y - 13.0, 26.0, 26.0);
    ui.p.icon(g::MUTE, quiet, 15.0, if st.sound.muted { c.text } else { c.dim });
    ui.spot(quiet, tr("Mute"), 13.0, Act::Mute).role = Role::Toggle(st.sound.muted);
    ui.p.icon(g::VOLUME[3], rect(wide.right() - 20.0, y - 13.0, 26.0, 26.0), 18.0, c.dim);
    let line = rect(wide.x + 26.0, y - 2.5, wide.w - 56.0, 5.0);
    bar(ui, line, volume);
    let s = ui.spot(rect(line.x, y - 9.0, line.w, 18.0), tr("Volume"), 0.0, Act::Slide(Slide::Volume));
    (s.role, s.glow, s.value) = (Role::Slider, None, volume);
    // What else there is.
    let next = |r: Repeat| match r {
        Repeat::Nothing => Repeat::All,
        Repeat::All => Repeat::One,
        Repeat::One => Repeat::Nothing,
    };
    let again = if t.repeat == Some(Repeat::One) { g::REPEAT_ONE } else { g::REPEAT };
    let all = [
        (g::SHUFFLE, "Shuffle", t.shuffle == Some(true), t.shuffle.map(|on| Act::Media(Cmd::Shuffle(!on)))),
        (g::QUOTE, "Lyrics", st.words, Some(Act::Do(Do::WordsShow))),
        (g::HEADPHONES, tr("Sound"), false, Some(Act::Open(What::Quick(Quick::Sound)))),
        (again, "Repeat", t.repeat.is_some_and(|r| r != Repeat::Nothing), t.repeat.map(|r| Act::Media(Cmd::Repeat(next(r))))),
    ];
    let lit = if c.dark { smooth_core::color::readable(tint) } else { tint.mix(c.text, 0.35) };
    for (i, (sign, label, on, act)) in all.into_iter().enumerate() {
        let r = rect(a.w / 8.0 * (2 * i + 1) as f32 - 20.0, up(48.0), 40.0, 40.0);
        if on {
            ui.p.fill(r, 12.0, tint.alpha(0.28));
        }
        ui.p.icon(sign, r, 18.0, if on { lit } else { c.text.alpha(if act.is_some() { 0.62 } else { 0.24 }) });
        let tip = if act.is_some() { label.to_string() } else { format!("{label}: not in this player") };
        let s = key(ui, r, label, 12.0, act);
        (s.tip, s.role) = (Some(tip), if i == 2 { Role::Button } else { Role::Toggle(on) });
    }
    back(ui);
    if t.sources > 1 {
        let r = rect(a.w - 47.0, 14.0, 32.0, 32.0);
        ui.p.fill(r, 16.0, Color::BLACK.alpha(0.32));
        ui.p.icon(g::CAST, r, 15.0, Color::WHITE);
        ui.spot(r, tr("Another player"), 16.0, Act::Media(Cmd::Other)).tip = Some(tr("Another player").into());
    }
    // What has just come in: this covers the pill.
    if st.news().is_some() && st.pill() == Pill::Toast {
        let r = rect(10.0, 8.0, a.w - 20.0, 50.0);
        ui.p.fill(r, 18.0, ground.mix(c.text, 0.1));
        super::bar::strip(ui, r.inset(4.0, 2.0));
    }
}
/// The cover, small, and the words under it.
fn words_page(ui: &mut Ui, t: &Track, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let small = rect(r.x, r.y, 60.0, 60.0);
    match &st.cover {
        Some(k) => ui.out.pieces.push(Piece::below("cover", small, Shows::Picture(k.1.clone(), 14.0))),
        None => cover(ui, small, 14.0),
    }
    ui.out.pieces.extend(names(t, &c, rect(r.x + 76.0, r.y, r.w - 76.0, 60.0), 14.0));
    let a = rect(r.x - SIDE, r.y + 84.0, r.w + 2.0 * SIDE, r.h - 84.0);
    // Where a line would be sung.
    let y = a.y + 56.0;
    let say = |ui: &mut Ui, head: &str, more: &str, act: Option<(&str, Act)>| {
        ui.text(head, rect(r.x, y, r.w, 34.0), 24.0, 700, c.text);
        let h = ui.para(more, rect(r.x, y + 40.0, r.w, 80.0), 15.0, c.dim);
        if let Some((label, act)) = act {
            ui.button(rect(r.x, y + 56.0 + h, 118.0, 32.0), None, label, Kind::Normal, act);
        }
    };
    if !st.cfg.tools.lyrics {
        let on = Act::Set(std::rc::Rc::new(|c| c.tools.lyrics = true));
        return say(ui, "Lyrics", "They come from lrclib.net, which is told the title, artist and length of what plays.", Some(("Show lyrics", on)));
    }
    match (&st.lyrics.now, st.lyrics.search) {
        (Lyrics::Unknown, Search::Waiting | Search::Asking) => say(ui, "One moment", "Looking for the lyrics…", None),
        (Lyrics::Unknown, Search::Failed) => say(ui, "No answer", "lrclib.net does not answer. The lyrics come from there.", Some(("Try again", Act::Do(Do::Words)))),
        (Lyrics::Unknown, Search::Done) => say(ui, "No lyrics", "lrclib.net has none for this song.", None),
        // Room below, so that the last line gets to the middle too.
        _ => ui.out.body = Some((a, lines(ui, a.w).last().map_or(0.0, |l| l.1.bottom()) + if matches!(st.lyrics.now, Lyrics::Timed(_)) { a.h * 0.5 } else { 40.0 })),
    }
}
/// Every line with its place.
fn lines(ui: &Ui, w: f32) -> Vec<(String, Rect)> {
    let all: Vec<&str> = match &ui.st.lyrics.now {
        Lyrics::Timed(l) => l.iter().map(|l| l.text.as_str()).collect(),
        Lyrics::Plain(l) => l.iter().map(String::as_str).collect(),
        Lyrics::Unknown => vec![],
    };
    let mut y = 30.0;
    let place = |t: &str| {
        let h = if t.is_empty() { LINE } else { ui.p.height(t, LETTERS.0, LETTERS.1, w - 2.0 * SIDE).max(LINE).ceil() } + 2.0 * ABOVE;
        let r = rect(0.0, y, w, h);
        y += h;
        (t.to_string(), r)
    };
    all.into_iter().map(place).collect()
}
pub fn words(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area();
    let style = |color| TextStyle { size: LETTERS.0, weight: LETTERS.1, align: Align::Left, color, wrap: true };
    let (Lyrics::Timed(timed), Some(track)) = (&st.lyrics.now, &st.track) else {
        for (t, r) in lines(ui, a.w).into_iter().filter(|l| !l.0.is_empty()) {
            ui.p.text(&t, r.inset(SIDE, ABOVE), style(c.text));
        }
        return;
    };
    let t = track.now();
    let now = lyrics::line_at(timed, t);
    let shade = c.text.alpha(0.34);
    for (i, (text, r)) in lines(ui, a.w).into_iter().enumerate() {
        let (line, next) = (&timed[i], timed.get(i + 1).map(|n| n.at));
        let on = now == Some(i);
        let q = r.inset(SIDE, ABOVE);
        if on {
            ui.out.centre = Some(r);
            // Without anything to sing there are three dots, which only stand there as long as it lasts.
            let (text, times) = match lyrics::pause(line, next).filter(|_| text.is_empty()) {
                Some((dots, times)) => (dots, times),
                None => (text.as_str(), lyrics::sweep(line, next)),
            };
            if !text.is_empty() {
                let places = ui.p.shared().places(text, LETTERS.0, LETTERS.1, q.w, &times.iter().map(|x| (x.2, x.3)).collect::<Vec<_>>());
                let mut steps: Vec<Step> = times.iter().zip(places).map(|(x, r)| Step { from: x.0, to: x.1, r }).collect();
                // Where one writes from right to left the light would go the wrong way. Then the line lights up as a whole.
                if !st.look.animations || steps.windows(2).any(|s| s[1].r.y < s[0].r.y + 1.0 && s[1].r.x < s[0].r.x) {
                    steps.clear();
                }
                ui.p.text(text, q, style(shade));
                let since = if track.playing { Ok(clock() - t) } else { Err(t) };
                ui.out.sung = Some(Line { r: q, text: text.into(), style: style(c.text), steps, since });
            }
        } else if !text.is_empty() {
            ui.p.text(&text, q, style(shade));
        }
        if track.can_seek && !text.is_empty() {
            ui.spot(r.inset(4.0, 1.0), &text, 12.0, Act::Media(Cmd::Seek(line.at)));
        }
    }
}

// Downloads.

const ACTIVE: f32 = 64.0;
const FILE: f32 = 46.0;

pub fn downloads_height(st: &State) -> f32 {
    let n = st.downloads.len() as f32 * (ACTIVE + 6.0);
    let rest = if st.finished.is_empty() { 100.0 } else { 28.0 + st.finished.len() as f32 * FILE };
    n + rest
}
/// `12 MB of 80 MB · 3 MB/s · 20s`
pub fn far(i: &Item) -> String {
    let mut v = vec![match i.total {
        Some(t) => format!("{} of {}", bytes(i.have), bytes(t)),
        None => bytes(i.have),
    }];
    if i.speed > 1000.0 {
        v.push(format!("{}/s", bytes(i.speed as u64)));
    }
    v.extend(i.left().map(|s| format!("{} left", smooth_core::date::span(s))));
    v.join(" · ")
}
pub fn downloads(ui: &mut Ui, a: &mut Rect) {
    let st = ui.st;
    let mut h = super::tools::head(ui, a, Tool::Downloads);
    if let Some(d) = smooth_platform::downloads::folder() {
        h.cut_right(4.0);
        ui.icon_button(h.cut_right(30.0), g::FOLDER, "Open the folder", Act::Url(d.to_string_lossy().into_owned()));
    }
    if st.downloads.is_empty() && st.finished.is_empty() {
        return ui.empty(*a, g::DOWNLOAD, "Nothing is being downloaded", "Browsers and Steam show up here by themselves");
    }
    ui.out.body = Some((*a, downloads_height(st)));
}
pub fn downloads_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for i in &st.downloads {
        let r = a.cut_top(ACTIVE);
        a.cut_top(6.0);
        ui.card(r);
        let q = r.inset(14.0, 0.0);
        ui.text(&i.name, rect(q.x, q.y + 8.0, q.w - 50.0, 19.0), 13.0, 600, c.text);
        if let Some(s) = i.share() {
            ui.right(&percent((s * 100.0) as i32), rect(q.x, q.y + 8.0, q.w, 19.0), 13.0, 600, c.accent);
        }
        ui.text(&far(i), rect(q.x, q.y + 27.0, q.w, 17.0), 12.0, 400, c.dim);
        let b = rect(q.x, q.y + 50.0, q.w, 4.0);
        ui.p.fill(b, 2.0, c.track);
        match i.share() {
            Some(s) => ui.p.fill(rect(b.x, b.y, (b.w * s).max(4.0), 4.0), 2.0, c.accent),
            // Nobody has said how much there will be.
            None => ui.p.fill(b, 2.0, c.accent.alpha(0.35)),
        }
        let label = format!("{}, {}", i.name, far(i));
        let act = if i.key.starts_with("steam:") { Act::Url("steam://open/downloads".into()) } else { Act::Reveal(i.key.clone()) };
        ui.spot(r, &label, 16.0, act);
    }
    if st.finished.is_empty() {
        return;
    }
    ui.text("In your Downloads folder", a.cut_top(28.0).inset(4.0, 0.0), 12.0, 600, c.dim);
    for d in &st.finished {
        let mut r = a.cut_top(FILE);
        let p = std::path::Path::new(&d.path);
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        ui.spot(r.inset(0.0, 1.0), &name, 12.0, Act::Url(d.path.clone()));
        ui.icon_button(r.cut_right(36.0).center(28.0, 28.0), g::FOLDER, tr("Show in folder"), Act::Reveal(d.path.clone()));
        r.cut_left(8.0);
        ui.picture(&IconRef::File(d.path.clone()), r.cut_left(28.0).center(26.0, 26.0));
        r.cut_left(12.0);
        ui.text(&name, rect(r.x, r.y + 5.0, r.w, 19.0), 13.0, 400, c.text);
        ui.text(&format!("{} · {}", bytes(d.size), super::home::ago(st, d.at)), rect(r.x, r.y + 23.0, r.w, 16.0), 11.5, 400, c.dim);
    }
}
