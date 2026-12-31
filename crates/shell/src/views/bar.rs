//! The bar: the islands and the pill at rest.
use crate::overlay::grows_from;
use crate::state::*;
use crate::surface::COUNT;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::{rect, Rect};
use smooth_platform::audio::Atmos;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = height(st, i);
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn height(st: &State, i: Island) -> f32 {
    match i {
        // One that stays does not stand out of the strip that is kept free for the bar.
        Island::Pill if st.pill() == Pill::Toast && st.news().is_some() => 62.0,
        Island::News if st.news().is_some() && !st.small() => 62.0,
        Island::Pill | Island::News => PILL_H,
        _ => H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if i == Island::Search && st.finding == Some(ctx.monitor) {
        let a = ui.p.area();
        let s = ui.spot(a, "Search or ask", a.h / 2.0, Act::Field(Field::Search));
        s.role = Role::Field;
        s.glow = None;
    } else if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        if i == Island::Atmos && st.sound.atmos != Atmos::No {
            s.role = Role::Toggle(st.sound.atmos == Atmos::On);
        }
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            Island::Atmos if st.sound.atmos == Atmos::No => Some("This output cannot play Dolby Atmos. Click for its settings".into()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// How wide the text of the search field is.
pub const FIND: f32 = 190.0;
/// The same on a full bar.
pub const FIND_LEAST: f32 = 96.0;

/// Where a click on it leads.
pub fn leads(t: &Toast) -> Act {
    match &t.to {
        To::Sender => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
        To::Reopen => Act::Reopen,
        To::File(p) => Act::Reveal(p.clone()),
        To::Mail(uid) => Act::Do(Do::MailRead(*uid)),
        To::Alarm => Act::Do(Do::AlarmStop(false)),
        To::Handed => Act::Do(Do::Show(t.note.aumid.clone())),
    }
}
/// What answers it, if it can be answered here.
pub fn answer(st: &State, t: &Toast) -> Option<Act> {
    match t.to {
        To::Mail(uid) => smooth_core::mail::post(&st.cfg.tools.mail, st.post.letter(uid)?).map(|_| Act::MailReply(uid)),
        _ => t.note.reply.as_ref().map(|_| Act::NoteReply(t.note.id)),
    }
}
/// The picture of whoever it is from.
fn face(ui: &mut Ui, t: &Toast, s: f32, r: Rect) {
    let n = &t.note;
    match smooth_core::color::Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(s, s)),
        Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
        None => ui.p.icon(if matches!(t.to, To::Mail(_)) { g::MAIL } else { g::BELL }, r, 20.0, ui.c.dim),
    }
}
const REPLY: f32 = 66.0;
/// The latest message, once it is no longer news.
fn stays(f: &mut Flow, st: &State, t: &Toast) {
    let (n, c) = (&t.note, f.c);
    f.gap(11.0);
    f.add(28.0, |ui, r| counted(ui, t, 28.0, r));
    f.gap(11.0);
    let title = if n.title.is_empty() { &n.app } else { &n.title };
    let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " · ") };
    let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(&body, 11.5, 400, None).0).clamp(110.0, if st.apart() { 170.0 } else { 240.0 }).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
        ui.text(&body, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
    });
    f.gap(8.0);
    if let Some(act) = answer(st, t) {
        f.add(REPLY - 6.0, |ui, r| {
            ui.button(r.center(REPLY - 6.0, 28.0), None, "Reply", Kind::Primary, act);
        });
        f.gap(4.0);
    }
    f.add(28.0, |ui, r| {
        ui.icon_button(r.center(26.0, 26.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    });
    f.gap(9.0);
}
/// The same in a panel that covers the pill. `false` when there is nothing to tell.
pub fn strip(ui: &mut Ui, r: Rect) -> bool {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = st.news().filter(|_| grows_from(st, &What::Home).is_some() && st.pill() == Pill::Toast) else { return false };
    let n = &t.note;
    ui.spot(r, &format!("{}: {}. {}", n.app, n.title, n.body), 13.0, leads(t));
    let mut a = r.inset(4.0, 0.0);
    face(ui, t, 34.0, a.cut_left(34.0));
    a.cut_left(11.0);
    ui.icon_button(a.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    if let Some(act) = answer(st, t) {
        a.cut_right(4.0);
        ui.button(a.cut_right(REPLY).center(REPLY, 32.0), None, "Reply", Kind::Primary, act);
    }
    a.cut_right(8.0);
    let body = n.body.replace('\n', " · ");
    ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(a.x, a.cy() - 18.0, a.w, 19.0), 13.0, 600, c.text);
    ui.text(if body.is_empty() { &n.app } else { &body }, rect(a.x, a.cy() + 1.0, a.w, 17.0), 12.0, 400, c.dim);
    true
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, all)| format!("{} {}", p.name, all.iter().map(|w| format!("{} {}", short(w), share(st, p, w))).collect::<Vec<_>>().join(", "))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Atmos => atmos(st).1.into(),
        _ => String::new(),
    }
}

fn said(st: &State) -> Option<(String, Act)> {
    let t = st.told()?;
    Some((format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), leads(t)))
}
/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => said(st)?,
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Call => (format!("{}: on a call", st.call.as_ref()?.name), Act::Toggle(What::Quick(Quick::Call))),
            Pill::Download => (format!("Download: {}", st.downloads.first()?.name), Act::Toggle(What::Tool(smooth_core::config::Tool::Downloads))),
            Pill::Watch => ("Stopwatch".into(), Act::Toggle(What::Tool(smooth_core::config::Tool::Clock))),
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::News if st.small() => {
            let all: Vec<_> = st.senders().iter().map(|(t, n)| format!("{} {n}", t.note.app)).collect();
            Some((format!("{}: {}", tr("Notifications"), all.join(", ")), Act::Toggle(What::Unread)))
        }
        Island::News if st.telling() => said(st),
        Island::News => Some((format!("{}: {}", tr("Notifications"), st.count()), Act::Do(Do::Notes))),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Search => Some(("Search or ask".into(), Act::Toggle(What::Widget(i)))),
        Island::Atmos => Some((
            "Dolby Atmos".into(),
            match st.sound.atmos {
                Atmos::No => Act::Url("ms-settings:sound-defaultoutputproperties".into()),
                a => Act::Atmos(a == Atmos::Off),
            },
        )),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limits to show of it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, Vec<smooth_core::usage::Window>)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).map(|(p, _)| (p, p.bar(st.cfg.ai.number(&p.id), utc(st)))).filter(|x| !x.1.is_empty())
}

/// How far a limit of an account is used, or a dash when the last reading is too old to say.
fn share(st: &State, p: &smooth_core::usage::Plan, w: &smooth_core::usage::Window) -> String {
    match p.knows(w, utc(st)) {
        true => percent(st.cfg.ai.shown(w.used / 100.0)),
        false => "–".into(),
    }
}
/// How long a limit runs, in the fewest letters.
fn short(w: &smooth_core::usage::Window) -> String {
    match w.length {
        _ if !w.label.is_empty() => w.label.clone(),
        0 => tr("Limit").into(),
        n if n == 7 * 86400 => "week".into(),
        n if n < 86400 => format!("{}h", (n + 1800) / 3600),
        n => format!("{}d", n / 86400),
    }
}
pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

/// What the island says about Dolby Atmos, and what someone who listens hears.
fn atmos(st: &State) -> (&'static str, &'static str) {
    match st.sound.atmos {
        Atmos::On => ("Atmos on", "On"),
        Atmos::Off => ("Atmos off", "Off"),
        Atmos::No => ("No Atmos", "Not available"),
    }
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key && !st.cfg.bar.tray_hidden.contains(key)))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::News if st.small() => return senders(f, st),
        Island::News if st.telling() => return message(f, st),
        Island::News => return bell(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                if st.awake.is_some() {
                    f.icon(g::CUP, 14.0, c.accent);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(if st.cfg.look.lines { 7.0 } else { 3.0 });
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.text);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away. Where an account has two limits
                // to show, it has a mark of its own.
                f.x = (f.h - 24.0) / 2.0;
                let all: Vec<_> = on_bar(st).map(|x| x.1).collect();
                let marks = if all.iter().any(|x| x.len() > 1) { all } else { vec![all.concat()] };
                for (n, mark) in marks.iter().enumerate() {
                    f.gap(if n > 0 { 6.0 } else { 0.0 });
                    f.add(24.0, |ui, r| {
                        for (i, w) in mark.iter().take(3).enumerate() {
                            let v = w.used / 100.0;
                            ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                        }
                    });
                }
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, all) in on_bar(st) {
                f.gap(if any { 14.0 } else { 0.0 });
                any = true;
                // Two rings are hard to tell from two others. Without the name, the icon says whose they are.
                let face = super::widgets::app_of(st, p).filter(|_| cfg.detail == Detail::Numbers);
                f.add(if face.is_some() { 24.0 } else { 20.0 }, |ui, r| {
                    if let (Some(i), Some(w)) = (&face, all.first()) {
                        // Like the memory and the disk next to it: a ring with a small picture in it.
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, cfg.shown(v), load_color(&c, v), load_track(&c, v));
                        return ui.picture(i, r.center(12.0, 12.0));
                    }
                    let two = all.len() > 1;
                    for (i, w) in all.iter().enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), if two { 9.0 - 4.2 * i as f32 } else { 8.5 }, if two { 2.5 } else { 3.0 }, cfg.shown(v), load_color(&c, v), load_track(&c, v));
                    }
                });
                f.gap(8.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                for (i, w) in all.iter().enumerate() {
                    f.gap(if i > 0 { 10.0 } else { 0.0 });
                    let v = w.used / 100.0;
                    // They change so rarely that no room has to be kept for longer ones.
                    f.text(&share(st, p, w), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
                    // Two numbers have to say which is which.
                    if all.len() > 1 {
                        f.gap(5.0);
                        f.text(&short(w), 12.5, 400, c.dim);
                    }
                }
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Atmos => {
            let on = st.sound.atmos == Atmos::On;
            let col = if on { c.accent } else { c.dim };
            f.gap(12.0);
            // Sound all around.
            f.add(20.0, |ui, r| {
                ui.p.circle(r.cx(), r.cy(), 2.4, col);
                ui.p.ring(r.cx(), r.cy(), 5.6, 1.5, 1.0, col, c.track);
                ui.p.ring(r.cx(), r.cy(), 9.2, 1.5, 1.0, col.alpha(if on { 0.7 } else { 0.5 }), c.track);
            });
            f.gap(8.0);
            f.sized(atmos(st).0, "Atmos off", 13.0, 600, if on { c.text } else { c.dim });
            f.gap(13.0);
        }
        Island::Search => {
            let on = st.finding == Some(ctx.monitor);
            f.gap(4.0);
            f.icon(g::SEARCH, 15.0, if on { c.accent } else { c.dim });
            f.gap(8.0);
            // It may have been given less room than it asked for.
            let room = f.ui.as_ref().map_or(FIND, |ui| (ui.p.area().w - f.x - 10.0).clamp(FIND_LEAST, FIND));
            f.add(room, |ui, r| {
                if on {
                    ui.edit(r, Field::Search, "Search or ask", 13.5);
                } else {
                    ui.text("Search or ask", r, 13.0, 400, c.dim);
                }
            });
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// The mark of messages that nobody has looked at: a number, or only a dot. `key` is the picture it belongs to.
fn waits(st: &State, c: &Palette, key: &str, n: usize, icon: Rect) -> Option<Sprite> {
    match n {
        0 => None,
        n if st.cfg.bar.counts => Some(Sprite { key: format!("{COUNT}{key}"), r: over_icon(icon), draw: Drawn::Count(n), magnify: true }),
        _ => Some(Sprite { key: format!("unread:{key}"), r: rect(icon.right() - 6.0, icon.y - 2.0, 8.0, 8.0), draw: Drawn::Dot(c.accent), magnify: false }),
    }
}
/// What a right click on a button of the bar opens.
pub(super) fn app_menu(st: &State, key: &str) -> Act {
    Act::Open(What::Menu(st.group(key).map_or_else(|| Menu::App(key.into()), |g| Menu::Group(g.id))))
}
/// The picture of a button: that of the app, or several small ones for a group.
pub(super) fn app_face(st: &State, key: &str, monitor: isize) -> Drawn {
    let one = |id: &str| match st.icon(st.cfg.bar.icons.get(id).map_or(id, |i| i)) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(st.app_name(id)),
    };
    match st.group(key) {
        Some(_) => Drawn::Group(st.in_group(key, monitor).iter().take(4).map(|t| one(&t.id)).collect()),
        None => one(key),
    }
}
fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let (icon, slot) = (st.cfg.bar.icon_size, st.cfg.bar.slot());
    // Places must not lie on each other.
    let wide = |w: f32| w.min(slot);
    f.gap(5.0);
    f.add(slot, |ui, r| {
        let a = r.center(wide(36.0), 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    let waiting = st.waiting();
    let of = |id: &str| st.waiting_for(&waiting, id);
    for t in &tasks[..n] {
        f.add(slot, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let unread = match of(&t.id) {
                0 => String::new(),
                1 => ", 1 unread message".into(),
                n => format!(", {n} unread messages"),
            };
            let s = ui.spot(r.center(wide(38.0), 34.0), &format!("{name}{open}{unread}"), 11.0, Act::App(t.id.clone()));
            s.alt = app_menu(st, &t.id);
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            if st.onto.as_ref() == Some(&t.id) {
                // It will take in the one that is being held over it.
                let q = icon.inset(-3.0, -3.0);
                ui.p.fill(q, q.h * 0.28, c.accent.alpha(0.45));
            }
            let draw = app_face(st, &t.id, ctx.monitor);
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            ui.out.sprites.extend(waits(st, &c, &t.id, of(&t.id), icon));
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(slot, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(wide(36.0), 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
            let hidden = tasks[n..].iter().map(|t| of(&t.id)).sum();
            ui.out.sprites.extend(waits(st, &c, "", hidden, r.center(22.0, 22.0)).map(|s| Sprite { magnify: false, ..s }));
        });
    }
    // Sets of apps that open together.
    for (i, s) in st.sets.iter().enumerate().filter(|s| s.1.bar) {
        f.add(slot, |ui, r| {
            let a = r.center(icon + 2.0, icon + 2.0);
            ui.p.fill(a, a.h * 0.26, c.track);
            let apps = crate::tools::apps_of(s);
            if apps.is_empty() {
                ui.p.icon(g::GLOBE, a, a.h * 0.5, c.text);
            }
            for (k, (id, _)) in apps.iter().take(4).enumerate() {
                let q = (a.h - 6.0) / 2.0;
                let (x, y) = if apps.len() == 1 { (a.cx() - q / 2.0, a.cy() - q / 2.0) } else { (a.x + 2.0 + (k % 2) as f32 * (q + 2.0), a.y + 2.0 + (k / 2) as f32 * (q + 2.0)) };
                ui.picture(&IconRef::App(id.clone()), rect(x, y, q, q).inset(0.5, 0.5));
            }
            let s = ui.spot(r.center(wide(38.0), 34.0), &format!("Open {}", s.name), 11.0, Act::Do(Do::SetOpen(i)));
            s.alt = Act::Open(What::Tool(smooth_core::config::Tool::Workspaces));
            s.tip = Some(st.sets[i].name.clone());
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// How much room a line of a song has in the pill.
const VERSE: f32 = 236.0;

/// What plays, small, over the line that is being sung.
fn verse(ui: &mut Ui, r: Rect, line: &str) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let w = ui.p.measure(&t.title, 11.0, 600).ceil() + 1.0;
    let w = if t.artist.is_empty() { r.w } else { w.min(r.w * 0.66) };
    let small = Ui::style(11.0, 600, c.text.alpha(0.78), Align::Left);
    ui.out.pieces.push(Piece::new("title", rect(r.x, 6.0, w, 16.0), Shows::Words(t.title.clone(), small)));
    ui.text(&t.artist, rect(r.x + w + 7.0, 6.0, (r.w - w - 7.0).max(0.0), 16.0), 11.0, 500, c.dim);
    // A long line is written a little smaller, and a very long one passes by while it is sung.
    let fits = 13.5 * r.w / (ui.p.measure(line, 13.5, 700) + 2.0);
    let size = if fits < 12.0 { 13.0 } else { fits.min(13.5) };
    let pass = (fits < 12.0 && st.look.animations).then(|| st.verse_left().unwrap_or(4.0));
    let col = music_color(st);
    let col = if c.dark { smooth_core::color::readable(col).mix(Color::WHITE, 0.2) } else { col.mix(c.text, 0.45) };
    ui.out.verse = Some((rect(r.x, 21.0, r.w, 19.0), line.into(), Ui::style(size, 700, col, Align::Left), pass));
}

/// How many messages wait, when none of them is shown.
fn bell(f: &mut Flow, st: &State) {
    let (n, c) = (st.count(), f.c);
    if n == 0 {
        return;
    }
    f.gap(14.0);
    f.icon(g::BELL, 16.0, c.text);
    f.gap(7.0);
    f.text(&if n > 99 { "99+".into() } else { n.to_string() }, 13.5, 600, c.text);
    f.gap(15.0);
}
/// So many icons fit into the small pill.
const SENDERS: usize = 4;
/// The apps that have something to say.
fn senders(f: &mut Flow, st: &State) {
    let (all, c) = (st.senders(), f.c);
    if all.is_empty() {
        return;
    }
    // Coins that lie on each other, the latest on top. All are round, whatever the icon looks like.
    const S: f32 = 28.0;
    const STEP: f32 = 19.0;
    const RIM: f32 = 2.0;
    let fits = all.len().min(SENDERS);
    f.gap(10.0);
    f.add(S + STEP * (fits - 1) as f32, |ui, r| {
        for (i, (t, _)) in all.iter().take(fits).enumerate().rev() {
            let q = rect(r.x + STEP * i as f32, r.cy() - S / 2.0, S, S);
            if i + 1 < fits {
                // It keeps the ones below apart from it.
                ui.p.fill(q.inset(-RIM, -RIM), S, c.solid);
            }
            coin(ui, st, t, q);
        }
    });
    // One number for all of them can be read at a glance; the list says how many each app has.
    let n = st.count();
    if n > 0 {
        f.gap(8.0);
        f.text(&crate::ui::said(n), 14.0, 600, c.text);
    }
    f.gap(15.0);
}
/// The app of a message as a round picture: its icon if that fills a circle, or else on a plate.
fn coin(ui: &mut Ui, st: &State, t: &Toast, q: Rect) {
    let app = (!matches!(t.to, To::Mail(_)) && !t.note.aumid.is_empty()).then(|| st.sender(&t.note));
    let icon = app.as_ref().and_then(|a| st.icon(a));
    if let Some((b, k)) = icon.and_then(|b| Some((b.clone(), b.round()?))) {
        return ui.p.image_zoomed(&b, q, q.h / 2.0, 1.0, 1.0 / k);
    }
    ui.p.fill(q, q.h / 2.0, ui.c.solid.mix(ui.c.text, 0.16));
    let small = q.center(q.w * 0.68, q.h * 0.68);
    match app {
        Some(a) => ui.picture(&IconRef::App(a), small),
        None => ui.p.icon(if matches!(t.to, To::Mail(_)) { g::MAIL } else { g::BELL }, q, 14.0, ui.c.text),
    }
}
/// The picture of whoever it is from, and on it how many messages wait: altogether, or from that app if each has its own icon.
fn counted(ui: &mut Ui, t: &Toast, s: f32, r: Rect) {
    face(ui, t, s, r);
    let st = ui.st;
    let n = if st.cfg.alerts.icons && st.cfg.bar.counts { st.waiting().get(&st.sender(&t.note)).copied().unwrap_or(0) } else { st.count() };
    if n > 0 && t.message() {
        crate::ui::draw_sprite(ui.p, &ui.c, &Drawn::Count(n), crate::ui::over_icon(r.center(s, s)));
    }
}
/// The latest message.
fn message(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(t) = st.told() else { return };
    let n = &t.note;
    if st.news().is_none() {
        return stays(f, st, t);
    }
    f.gap(16.0);
    f.add(32.0, |ui, r| counted(ui, t, 34.0, r));
    f.gap(13.0);
    let body = n.body.replace('\n', " · ");
    let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, if st.apart() { 250.0 } else { 330.0 }).ceil() + 2.0;
    f.add(w, |ui, r| {
        ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
        ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
    });
    f.gap(8.0);
    if let Some(act) = answer(st, t) {
        f.add(REPLY, |ui, r| {
            ui.button(r.center(REPLY, 32.0), None, "Reply", Kind::Primary, act);
        });
        f.gap(6.0);
    }
    f.add(30.0, |ui, r| {
        ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    });
    f.gap(12.0);
}
fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            // Pointed at, the buttons take the place of the wave. It stays as wide, also when
            // paused, so that nothing moves away.
            let sung = st.verse();
            let wide = if st.verses().is_some() { VERSE } else { (f.sh.measure(&t.title, 13.5, 700, None).0.ceil() + 2.0).clamp(150.0, 200.0) };
            let title = |ui: &mut Ui, r: Rect| {
                let style = Ui::style(13.5, 700, c.text, Align::Left);
                if !st.near && ui.p.measure(&t.title, 13.5, 700) > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((r, t.title.clone(), style));
                } else {
                    ui.out.pieces.push(Piece::new("title", r, Shows::Words(t.title.clone(), style)));
                }
            };
            if !st.near {
                match sung {
                    Some(line) => f.add(wide, |ui, r| verse(ui, r, line)),
                    None => f.add(wide, title),
                }
                f.gap(8.0);
                f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
                f.gap(16.0);
                return;
            }
            use smooth_platform::media::Cmd;
            const KEY: f32 = 33.0;
            f.add(wide + 42.0 - 3.0 * KEY - 8.0, title);
            f.gap(8.0);
            let toggle = if t.playing { (PlaySign::Pause, tr("Pause")) } else { (PlaySign::Play, tr("Play")) };
            for (key, (can, (sign, label), cmd)) in
                super::media::KEYS.into_iter().zip([(t.can_prev, (PlaySign::Back, tr("Previous")), Cmd::Prev), (true, toggle, Cmd::Toggle), (t.can_next, (PlaySign::Skip, tr("Next")), Cmd::Next)])
            {
                f.add(KEY, |ui, r| {
                    let r = r.center(32.0, 32.0);
                    let size = if cmd == Cmd::Toggle { 11.0 } else { 14.0 };
                    let draw = Shows::Sign(sign, size, c.text.alpha(if can { 0.9 } else { 0.3 }));
                    ui.out.pieces.push(Piece { slips: true, ..Piece::new(key, r, draw) });
                    super::media::key(ui, r, label, 16.0, can.then_some(Act::Media(cmd))).tip = Some(label.into());
                });
            }
            f.gap(8.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Watch => {
            let t = st.desk.watch.time().as_secs() as i64;
            f.gap(14.0);
            f.add(18.0, |ui, r| ui.p.icon(g::CLOCK, r, 15.0, c.accent));
            f.gap(10.0);
            f.sized(&countdown(t), if t < 3600 { "00:00" } else { "0:00:00" }, 15.0, 600, c.text);
            f.gap(8.0);
            f.text("Stopwatch", 12.5, 400, c.dim);
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(30.0, 30.0), g::PAUSE, tr("Pause"), Act::Do(Do::Watch));
            });
            f.gap(8.0);
        }
        Pill::Toast => message(f, st),
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        p @ (Pill::Volume | Pill::Light) => {
            let (glyph, v) = match p {
                Pill::Light => (g::SUN, st.light.level().unwrap_or(0.0)),
                _ => (volume_glyph(st), if st.sound.muted { 0.0 } else { st.sound.volume }),
            };
            f.gap(16.0);
            f.icon(glyph, 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Call => {
            let Some(k) = &st.call else { return };
            f.gap(10.0);
            f.add(28.0, |ui, r| ui.picture(&IconRef::App(k.exe.clone()), r.center(28.0, 28.0)));
            f.gap(10.0);
            let sub = super::call::long(k);
            let w = f.sh.measure(k.name, 13.0, 600, None).0.max(f.sh.measure(&sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(k.name, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(10.0);
            let mic = st.sound.mic_muted == Some(true);
            let two = [
                (if mic { g::MIC_OFF } else { g::MIC }, mic, if mic { "Turn the microphone on" } else { "Turn the microphone off" }, Do::CallMic),
                (if k.deaf { g::MUTE } else { g::HEADPHONES }, k.deaf, if k.deaf { "Turn the sound on" } else { "Turn the sound off" }, Do::CallSound),
            ];
            for (glyph, off, label, act) in two {
                f.add(32.0, |ui, r| {
                    let r = r.center(30.0, 30.0);
                    ui.p.icon(glyph, r, 15.0, if off { c.warn } else { c.text });
                    ui.spot(r, label, 15.0, Act::Do(act));
                });
            }
            f.gap(8.0);
        }
        Pill::Download => {
            let Some(i) = st.downloads.first() else { return };
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, i.share().unwrap_or(0.0), c.accent, c.track);
                ui.p.icon(g::DOWNLOAD, r, 11.0, c.dim);
            });
            f.gap(10.0);
            let mut sub = match i.share() {
                Some(s) => percent(s),
                None => bytes(i.have),
            };
            if i.speed > 1000.0 {
                sub += &format!(" · {}/s", bytes(i.speed as u64));
            }
            let name = if st.downloads.len() > 1 { format!("{} (+{})", i.name, st.downloads.len() - 1) } else { i.name.clone() };
            let w = f.sh.measure(&name, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(130.0, 210.0), |ui, r| {
                ui.text(&name, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(18.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            match st.join(start, &title) {
                Some(l) => {
                    f.gap(12.0);
                    f.add(54.0, |ui, r| {
                        ui.button(r.center(54.0, 28.0), None, "Join", Kind::Primary, Act::Url(l));
                    });
                    f.gap(9.0);
                }
                None => f.gap(18.0),
            }
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
