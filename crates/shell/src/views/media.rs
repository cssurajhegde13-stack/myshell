//! What plays, with the words to it, and what is being downloaded.
use crate::desk::Search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::parts::{clock, Line, Step};
use smooth_compose::{Align, TextStyle};
use smooth_core::config::Tool;
use smooth_core::downloads::Item;
use smooth_core::i18n::{percent, tr};
use smooth_core::lyrics::{self, Lyrics};
use smooth_core::{rect, Rect};
use smooth_platform::util::file_stem;

// Music.

/// The letters of the lyrics, and how high a line of them is at least.
const LETTERS: (f32, u16) = (19.0, 700);
const LINE: f32 = 25.0;
/// Around the text of a line.
const SIDE: f32 = 14.0;
const ABOVE: f32 = 7.0;

pub fn music_height(st: &State) -> f32 {
    match (&st.track, st.cfg.tools.lyrics) {
        (None, _) => 110.0,
        (_, true) => 116.0 + 10.0 + 44.0 + 10.0 + 330.0,
        (_, false) => 116.0 + 10.0 + 44.0 + 10.0 + 62.0,
    }
}
/// The program whose volume can be changed on its own.
fn session(st: &State) -> Option<&smooth_platform::audio::Session> {
    let t = st.track.as_ref()?;
    let of = |exe: &str| st.sound.sessions.iter().find(|s| s.exe.eq_ignore_ascii_case(exe));
    let app = t.app.to_lowercase();
    let by_window = st.wins.iter().filter(|w| w.aumid.eq_ignore_ascii_case(&t.app) || st.owner.get(&w.hwnd).is_some_and(|o| o.eq_ignore_ascii_case(&t.app))).find_map(|w| of(&w.exe));
    by_window.or_else(|| st.sound.sessions.iter().find(|s| !s.exe.is_empty() && app.contains(&file_stem(&s.exe).to_lowercase())))
}
pub fn music(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    super::tools::head(ui, a, Tool::Music);
    if st.track.is_none() {
        return ui.empty(*a, g::NOTE, "Nothing is playing", "Start a song or a video in any app");
    }
    super::home::media(ui, a.cut_top(116.0), false);
    a.cut_top(10.0);
    let mut r = a.cut_top(44.0);
    a.cut_top(10.0);
    ui.card(r);
    r = r.inset(14.0, 0.0);
    let (name, v, slide) = match session(st) {
        Some(s) => (st.app_name(&s.exe), s.volume, Slide::App(s.exe.clone())),
        None => (tr("Volume").to_string(), st.sound.volume, Slide::Volume),
    };
    ui.text(&name, r.cut_left(110.0), 12.5, 600, c.text);
    ui.right(&percent((v * 100.0).round()), r.cut_right(44.0), 12.0, 400, c.dim);
    ui.slider(r.inset(4.0, 11.0), v, None, &name, slide);
    if !st.cfg.tools.lyrics {
        ui.card(*a);
        let mut r = a.inset(14.0, 0.0);
        ui.button(r.cut_right(108.0).inset(0.0, 14.0), None, "Show lyrics", Kind::Normal, Act::Set(std::rc::Rc::new(|c| c.tools.lyrics = true)));
        r.cut_right(10.0);
        ui.para("Asks lrclib.net for the title, artist and length of what plays while this panel is open.", rect(r.x, r.y + 14.0, r.w, 40.0), 12.0, c.dim);
        return;
    }
    match (&st.lyrics.now, st.lyrics.search) {
        (Lyrics::Unknown, Search::Waiting | Search::Asking) => ui.center("Looking for the lyrics…", *a, 13.0, 400, c.dim),
        (Lyrics::Unknown, Search::Failed) => {
            let r = a.center(a.w, 130.0);
            ui.empty(rect(r.x, r.y, r.w, 78.0), g::NOTE, "lrclib.net does not answer", "The lyrics come from there");
            ui.button(rect(r.cx() - 50.0, r.y + 92.0, 100.0, 30.0), None, "Try again", Kind::Normal, Act::Do(Do::Words));
        }
        (Lyrics::Unknown, Search::Done) => ui.empty(*a, g::NOTE, "No lyrics found", "They come from lrclib.net, where people add them"),
        // Room below, so that the last line gets to the middle too.
        _ => ui.out.body = Some((*a, lines(ui, a.w).last().map_or(0.0, |l| l.1.bottom()) + if matches!(st.lyrics.now, Lyrics::Timed(_)) { a.h * 0.5 } else { 40.0 })),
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
            ui.spot(r.inset(4.0, 1.0), &text, 12.0, Act::Media(smooth_platform::media::Cmd::Seek(line.at)));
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
