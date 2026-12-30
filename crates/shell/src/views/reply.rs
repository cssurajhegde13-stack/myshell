//! Answering a notification, in the place where it showed up.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::answer::Outcome;

pub const W: f32 = 420.0;
const PAD: f32 = 18.0;
const HEAD: f32 = 40.0;
const FIELD: f32 = 42.0;
/// Longer messages scroll.
const MOST: f32 = 150.0;
const SIZE: f32 = 13.5;
const TROUBLE: f32 = 48.0;

fn words(sh: &Shared, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    sh.measure(text, SIZE, 400, Some(W - 2.0 * PAD - 24.0)).1.ceil() + 22.0
}
fn trouble(a: &Answering) -> Option<String> {
    let app = if a.note.app.is_empty() { "the app" } else { &a.note.app };
    match a.stage {
        Handing::Failed(Outcome::Refused) if a.letter.is_some() => {
            Some(format!("It was not sent: {}. Your text is still here.", if a.why.is_empty() { "no reason given" } else { a.why.trim_end_matches('.') }))
        }
        Handing::Failed(Outcome::Refused) => Some(format!("{app} could not be reached. Your text is still here.")),
        Handing::Failed(_) => Some(format!("No answer from {app}. Look there before you send it again.")),
        _ => None,
    }
}

pub fn size(st: &State, sh: &Shared) -> (f32, f32) {
    let Some(a) = &st.answering else { return (W, 120.0) };
    let words = words(sh, &chat(&a.note)).min(MOST);
    let gap = if words > 0.0 { 12.0 } else { 0.0 };
    (W, 2.0 * PAD + HEAD + 12.0 + words + gap + FIELD + if trouble(a).is_some() { TROUBLE } else { 0.0 })
}
/// Who it is from, and what the cross does.
fn head(ui: &mut Ui, mut h: Rect, n: &smooth_platform::notify::Note, letter: bool, about: &str, cross: Option<(&str, Act)>) {
    let c = ui.c;
    let face = h.cut_left(40.0).center(38.0, 38.0);
    if letter {
        ui.p.circle(face.cx(), face.cy(), 19.0, c.track);
        ui.p.icon(g::MAIL, face, 17.0, c.text);
    } else {
        ui.sender(n, face);
    }
    h.cut_left(12.0);
    if let Some((label, act)) = cross {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::CLOSE, label, act);
        h.cut_right(6.0);
    }
    ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(h.x, h.y + 1.0, h.w, 20.0), 14.5, 600, c.text);
    ui.text(&format!("{} · {about}", n.app), rect(h.x, h.y + 21.0, h.w, 17.0), 12.0, 400, c.dim);
}

// The whole message, while the pointer is on it.

const FOOT: f32 = 34.0;
/// All that is unread in a chat, the latest last. If it is a lot, the oldest are left out.
fn said_in(n: &smooth_platform::notify::Note) -> Vec<&str> {
    let mut room = LONG.saturating_sub(n.body.chars().count());
    let fits = n.earlier.iter().rev().take_while(|t| {
        let len = t.chars().count() + 2;
        let ok = len <= room;
        room = room.saturating_sub(len);
        ok
    });
    let mut all: Vec<&str> = fits.map(String::as_str).collect();
    all.reverse();
    all.push(&n.body);
    all
}
fn chat(n: &smooth_platform::notify::Note) -> String {
    said_in(n).join("\n\n")
}
/// An app only ever hands over its latest message. Those that came while nobody listened can be read there.
fn rest(n: &smooth_platform::notify::Note) -> Option<String> {
    (n.unread as usize > 1 + n.earlier.len()).then(|| format!("{} are unread. Open {} to read the rest.", n.unread, if n.app.is_empty() { "the app" } else { &n.app }))
}
/// As much as there is of it.
pub fn whole(t: &Toast) -> String {
    match (t.note.body.is_empty() || t.to == To::Mail(0), t.full.is_empty()) {
        (_, true) => rest(&t.note).map_or_else(|| chat(&t.note), |r| format!("{}\n\n{r}", chat(&t.note))),
        (true, _) => t.full.clone(),
        _ => format!("{}\n\n{}", t.note.body, t.full),
    }
}
/// Longer ones scroll. A small screen has less room for them.
fn most(ctx: Ctx) -> f32 {
    (ctx.h - 260.0).clamp(80.0, 340.0)
}
pub fn peek_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let Some(t) = &st.peek else { return (W, 120.0) };
    let words = words(sh, &whole(t)).min(most(ctx));
    (W, 2.0 * PAD + HEAD + 12.0 + words + if words > 0.0 { 12.0 } else { 0.0 } + FOOT)
}
pub fn peek(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(t) = &st.peek else { return };
    head(ui, a.cut_top(HEAD), &t.note, matches!(t.to, To::Mail(_)), &super::home::ago(st, t.note.at), Some((tr("Dismiss"), Act::NoteDismiss(t.note.id))));
    a.cut_top(12.0);
    let mut f = a.cut_bottom(FOOT);
    if let Some(act) = super::bar::answer(st, t) {
        ui.button(f.cut_right(84.0), None, "Reply", Kind::Primary, act);
        f.cut_right(8.0);
    }
    ui.button(f.cut_right(84.0), None, tr("Open"), Kind::Normal, super::bar::leads(t));
    // The cross above clears the message, this only puts it away.
    f.cut_right(8.0);
    ui.button(f.cut_right(84.0), None, tr("Close"), Kind::Normal, Act::Close);
    let all = words(ui.p.shared(), &whole(t));
    if all > 0.0 {
        a.cut_bottom(12.0);
        ui.card(a);
        ui.out.body = Some((a, all));
    }
}
pub fn peek_body(ui: &mut Ui) {
    let a: Rect = ui.p.area();
    if let Some(t) = &ui.st.peek {
        ui.para(&whole(t), a.inset(12.0, 10.0), SIZE, ui.c.text);
    }
}

// Several messages, one below the other, each with all it says.

const GAP: f32 = 8.0;
const WHO: f32 = 36.0;
/// Where the pill was, so that a click still does what it would have done.
const STRIP: f32 = 40.0;
/// More than these nobody reads by pointing, and each has to be measured.
const LIST: usize = 30;
const LONG: usize = 4000;

/// Each message by itself, so that the pointer can be on one of them.
fn texts(t: &Toast) -> Vec<String> {
    let cut = |s: &str| s.chars().take(LONG).collect::<String>();
    let all = if t.full.is_empty() && t.to != To::Mail(0) { said_in(&t.note).into_iter().map(cut).collect() } else { vec![cut(&whole(t))] };
    all.into_iter().filter(|s| !s.is_empty()).collect()
}
const LINE: f32 = 12.0;
fn line(sh: &Shared, text: &str, size: f32) -> f32 {
    sh.measure(text, size, 400, Some(W - 24.0 - 24.0)).1.ceil() + LINE
}
fn row(sh: &Shared, t: &Toast) -> f32 {
    let said: f32 = texts(t).iter().map(|s| line(sh, s, SIZE)).sum();
    let more = rest(&t.note).map_or(0.0, |r| line(sh, &r, 12.0));
    12.0 + WHO + if said + more > 0.0 { 2.0 + said + more } else { 0.0 } + 8.0
}
fn long(sh: &Shared, all: &[Toast]) -> f32 {
    all.iter().take(LIST).map(|t| row(sh, t) + GAP).sum::<f32>() - GAP
}
pub fn unread_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let all = st.listed(None);
    (W, 24.0 + STRIP + long(sh, &all).clamp(60.0, (ctx.h - 200.0).clamp(120.0, 460.0)))
}
pub fn unread(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let all = st.listed(None);
    let mut a = ui.p.area().inset(12.0, 12.0);
    let r = if st.cfg.bar.edge == smooth_core::config::Edge::Top { a.cut_top(STRIP) } else { a.cut_bottom(STRIP) };
    // Out of the small pill a click on where it was keeps this open, and the next one closes it.
    let small = st.beside && st.cfg.alerts.icons;
    ui.spot(r, if small { tr("Notifications") } else { tr("Home") }, 14.0, if small { Act::Toggle(What::Unread) } else { Act::Open(What::Home) });
    let mut q = r.inset(10.0, 0.0);
    // At the side: the pill was in the middle, and a click meant for it must not hit this.
    ui.button(q.cut_right(84.0).center(84.0, 28.0), None, "Clear all", Kind::Normal, Act::NotesClear);
    q.cut_right(12.0);
    let label = match all.iter().filter(|t| t.to != To::Handed).map(|t| t.note.count()).sum::<usize>() {
        0 => "Your latest replies".into(),
        1 => "1 unread message".into(),
        n => format!("{n} unread messages"),
    };
    ui.text(&label, q, 13.0, 600, c.text);
    if !small {
        ui.right(tr("Home"), q, 12.5, 400, c.dim);
    }
    ui.out.body = Some((a, long(ui.p.shared(), &all)));
}
/// The room the messages of an app take above its windows; nothing if there are none.
pub fn said_height(st: &State, sh: &Shared, app: &str) -> f32 {
    match st.listed(Some(app)) {
        all if all.is_empty() => 0.0,
        all => 24.0 + long(sh, &all).min(320.0),
    }
}
pub fn said(ui: &mut Ui, a: Rect, app: &str) {
    let all = ui.st.listed(Some(app));
    ui.out.body = Some((a.inset((a.w - W).max(0.0) / 2.0 + 12.0, 12.0), long(ui.p.shared(), &all)));
}
/// Which of the answers this is.
fn nth(st: &State, t: &Toast) -> usize {
    st.handed.iter().position(|x| x.note == t.note).unwrap_or(usize::MAX)
}
pub fn messages(ui: &mut Ui, app: Option<&str>) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for t in st.listed(app).iter().take(LIST) {
        let r = a.cut_top(row(ui.p.shared(), t));
        a.cut_top(GAP);
        ui.card(r);
        let mut q = r.inset(12.0, 12.0);
        let mut h = q.cut_top(WHO);
        let face = h.cut_left(34.0).center(32.0, 32.0);
        if matches!(t.to, To::Mail(_)) {
            ui.p.circle(face.cx(), face.cy(), 16.0, c.track);
            ui.p.icon(g::MAIL, face, 15.0, c.text);
        } else {
            ui.sender(&t.note, face);
        }
        h.cut_left(10.0);
        ui.icon_button(h.cut_right(28.0).center(26.0, 26.0), g::CLOSE, tr("Dismiss"), if t.to == To::Handed { Act::Do(Do::HandedDrop(nth(st, t))) } else { Act::NoteDismiss(t.note.id) });
        h.cut_right(4.0);
        ui.button(h.cut_right(54.0).center(54.0, 28.0), None, tr("Open"), Kind::Normal, super::bar::leads(t));
        if let Some(act) = super::bar::answer(st, t) {
            h.cut_right(6.0);
            ui.button(h.cut_right(56.0).center(56.0, 28.0), None, "Reply", Kind::Primary, act);
        }
        if t.to == To::Handed {
            h.cut_right(6.0);
            ui.button(h.cut_right(54.0).center(54.0, 28.0), None, tr("Copy"), Kind::Normal, Act::Do(Do::AskCopy(t.note.body.clone())));
        }
        h.cut_right(8.0);
        let n = &t.note;
        ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(h.x, h.y, h.w, 19.0), 13.5, 600, c.text);
        let about = match n.count() {
            _ if t.to == To::Handed => format!("Not confirmed by {}", n.app),
            1 => n.app.clone(),
            more => format!("{} · {more} messages", n.app),
        };
        ui.text(&format!("{about} · {}", super::home::ago(st, n.at)), rect(h.x, h.y + 19.0, h.w, 16.0), 11.5, 400, c.dim);
        // Each line brings some room of its own.
        q.h += 4.0;
        q.cut_top(2.0);
        let more = rest(n);
        for (text, size, col) in texts(t).iter().map(|s| (s, SIZE, c.text)).chain(more.iter().map(|s| (s, 12.0, c.dim))) {
            let l = q.cut_top(line(ui.p.shared(), text, size));
            ui.spot(l.inset(-6.0, 0.0), text, 9.0, super::bar::leads(t));
            ui.para(text, l.inset(0.0, LINE / 2.0), size, col);
        }
    }
}

/// Next to a list nothing can be scrolled, so the end is cut off if there is no room for it.
fn glanced(sh: &Shared, ctx: Ctx, t: &Toast) -> (String, f32) {
    let room = (ctx.h - 2.0 * PAD - HEAD - 12.0 - 90.0).max(60.0);
    // More does not fit on any screen, and would only take time to measure.
    let mut text: String = whole(t).chars().take(8000).collect();
    let mut h = words(sh, &text);
    if h > room {
        let (mut fits, mut over) = (0, text.chars().count());
        while over - fits > 8 {
            let half = (fits + over) / 2;
            let s: String = text.chars().take(half).collect();
            if words(sh, &(s + "…")) > room {
                over = half;
            } else {
                fits = half;
            }
        }
        text = text.chars().take(fits).collect::<String>().trim_end().to_string() + "…";
        h = words(sh, &text);
    }
    (text, h)
}
pub fn glance_size(st: &State, sh: &Shared, ctx: Ctx) -> (f32, f32) {
    let h = st.glance.as_ref().map_or(0.0, |t| glanced(sh, ctx, t).1);
    (W, 2.0 * PAD + HEAD + if h > 0.0 { 12.0 + h } else { 0.0 })
}
pub fn glance(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(t) = &st.glance else { return };
    head(ui, a.cut_top(HEAD), &t.note, matches!(t.to, To::Mail(_)), &super::home::ago(st, t.note.at), None);
    let (text, h) = glanced(ui.p.shared(), ui.ctx, t);
    if h > 0.0 {
        a.cut_top(12.0);
        ui.card(a);
        ui.para(&text, a.inset(12.0, 10.0), SIZE, ui.c.text);
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(k) = &st.answering else { return };
    let n = &k.note;
    // An answer may go somewhere else than where the letter came from.
    let about = k.letter.as_ref().map_or_else(|| super::home::ago(st, n.at), |l| format!("to {}", l.answer_to));
    head(ui, a.cut_top(HEAD), n, k.letter.is_some(), &about, Some((tr("Close"), Act::Close)));
    a.cut_top(12.0);
    let all = words(ui.p.shared(), &n.body);
    if all > 0.0 {
        let r = a.cut_top(all.min(MOST));
        a.cut_top(12.0);
        ui.card(r);
        ui.out.body = Some((r, all));
    }
    let mut f = a.cut_top(FIELD);
    let ready = k.stage != Handing::Sending && !st.draft(Field::Reply).trim().is_empty();
    let b = f.cut_right(FIELD);
    f.cut_right(8.0);
    let hint = n.reply.as_ref().map_or("", |r| r.hint.as_str());
    ui.field(f, Field::Reply, if hint.is_empty() { "Write a reply" } else { hint }, None, SIZE);
    ui.p.circle(b.cx(), b.cy(), FIELD / 2.0, if ready { c.accent } else { c.track });
    ui.p.icon(if k.stage == Handing::Sending { g::CLOCK } else { g::SEND }, b, 16.0, if ready { c.on_accent } else { c.dim });
    ui.spot(b, if k.stage == Handing::Sending { "Sending" } else { "Send" }, FIELD / 2.0, Act::ReplySend);
    if let Some(t) = trouble(k) {
        a.cut_top(12.0);
        let mut r = a.cut_top(TROUBLE - 12.0);
        let open = k.letter.as_ref().map(|l| Act::Do(Do::MailRead(l.uid))).or_else(|| (!n.aumid.is_empty()).then_some(Act::NoteOpen(n.id)));
        if let Some(act) = open {
            ui.button(r.cut_right(76.0).center(76.0, 30.0), None, tr("Open"), Kind::Normal, act);
            r.cut_right(10.0);
        }
        ui.para(&t, r, 12.0, c.warn);
    }
}
pub fn body(ui: &mut Ui) {
    let a: Rect = ui.p.area();
    if let Some(k) = &ui.st.answering {
        ui.para(&chat(&k.note), a.inset(12.0, 10.0), SIZE, ui.c.text);
    }
}
