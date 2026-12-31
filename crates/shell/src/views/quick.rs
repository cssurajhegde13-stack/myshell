//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::audio::Atmos;
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
const HEAD: f32 = 34.0;
const WIDE: f32 = 64.0;
const TILE: f32 = 60.0;
const LEVEL: f32 = 48.0;
const GAP: f32 = 8.0;
/// Three rows of small tiles and what is under them.
const TILES: f32 = 3.0 * TILE + 2.0 * GAP;
/// The part about staying awake in the power panel.
/// The devices that say how full they are.
fn charged(st: &State) -> impl Iterator<Item = (&str, u8)> {
    st.net.devices.iter().filter(|d| d.connected).filter_map(|d| Some((d.name.as_str(), d.battery?)))
}
fn devices_height(st: &State) -> f32 {
    match charged(st).count() {
        0 => 0.0,
        n => 28.0 + n as f32 * 42.0 + 8.0,
    }
}
const AWAKE: f32 = 28.0 + 40.0 + 22.0 + 10.0;

/// The icons of programs in the background: those that are shown, or those the user has put out of sight.
fn tray(st: &State, hidden: bool) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available() && st.cfg.bar.tray_hidden.contains(&i.pin_key) == hidden).map(|(i, _)| i).collect()
}
/// How high the list is in which they are chosen.
fn tray_height(st: &State) -> f32 {
    let (shown, hidden) = (tray(st, false).len(), tray(st, true).len());
    (shown + hidden) as f32 * 46.0 + if hidden > 0 { 30.0 } else { 0.0 }
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_hidden(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_hidden(&key)))
}
pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Call => super::call::height(st),
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            let n = tray(st, false).len().div_ceil(TRAY_COLS) as f32;
            PAD * 2.0 + HEAD + 2.0 * (WIDE + GAP) + TILES + 12.0 + sliders * (LEVEL + GAP) + if tray_height(st) > 0.0 { 28.0 + n * 42.0 } else { 0.0 } + 4.0 + 40.0
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray_height(st).max(46.0)).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + atmos_height(st) + 44.0 + session_height(st)).min(620.0),
        Quick::Power => {
            PAD * 2.0
                + 48.0
                + if st.battery.is_some() { 76.0 } else { 0.0 }
                + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 }
                + AWAKE
                + devices_height(st)
                + 28.0
                + st.plans.len() as f32 * 42.0
                + 44.0
        }
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Call => super::call::draw(ui),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let h = tray_height(ui.st);
            if h == 0.0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, h));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + atmos_height(st) + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 21.0, c.card);
    let s = ui.spot(r, &format!("{title}: {sub}"), 21.0, act);
    s.role = Role::Toggle(on);
    let mut a = r.inset(12.0, 0.0);
    let i = a.cut_left(42.0).center(42.0, 42.0);
    ui.p.circle(i.cx(), i.cy(), 21.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 18.0, if on { c.on_accent } else { c.text });
    a.cut_left(13.0);
    if let Some(m) = more {
        let b = a.cut_right(26.0);
        ui.p.icon(g::RIGHT, b, 14.0, c.dim);
        ui.spot(rect(b.x - 10.0, r.y, r.right() - b.x + 10.0, r.h), &format!("{title}: {}", tr("more")), 21.0, m);
    }
    ui.text(title, rect(a.x, a.cy() - 19.0, a.w, 19.0), 14.0, 700, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 17.0), 12.5, 400, c.dim);
}

pub(super) fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    let ink = if lit { c.on_accent } else { c.text };
    ui.p.fill(r, 18.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + (r.h - 60.0) / 2.0 + 9.0, r.w, 24.0), 18.0, ink);
    ui.center(label, rect(r.x + 3.0, r.bottom() - (r.h - 60.0) / 2.0 - 25.0, r.w - 6.0, 16.0), 11.0, 600, ink);
    let s = ui.spot(r, label, 18.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    top(ui, a.cut_top(HEAD));
    let row = a.cut_top(WIDE);
    let name = match &n.going {
        Some((_, true)) => "Connecting…",
        Some(_) => "Disconnecting…",
        None if n.name.is_empty() => tr("Not connected"),
        None => &n.name,
    };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row, if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row,
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    a.cut_top(GAP);
    let bt = n.bluetooth.unwrap_or(false);
    let named;
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => match d.battery {
            Some(b) => {
                named = format!("{} · {}", smooth_core::i18n::percent(b), d.name);
                &named
            }
            None => &d.name,
        },
        None => tr("On"),
    };
    wide(ui, a.cut_top(WIDE), g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(GAP);

    // The mixer takes the place of the tiles, so that the volume stays under the pointer.
    let label = tr("Volume mixer");
    let mut tiles = a.cut_top(TILES);
    a.cut_top(12.0);
    if st.mixer {
        ui.text(label, tiles.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        ui.out.body = Some((tiles, session_height(st)));
    } else {
        shortcuts(ui, tiles);
    }
    let beside = |ui: &mut Ui, r: Rect, glyph: char, label: &str, act: Act| {
        ui.p.fill(r, 17.0, ui.c.card);
        ui.p.icon(glyph, r, 17.0, ui.c.text);
        ui.spot(r, label, 17.0, act).tip = Some(label.into());
    };
    let mut volume = a.cut_top(LEVEL);
    let button = volume.cut_right(LEVEL);
    volume.cut_right(GAP);
    ui.level(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, volume_glyph(st), tr("Volume"), Slide::Volume);
    beside(ui, button, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    if let Some(s) = ui.out.spots.last_mut() {
        s.role = Role::Toggle(st.mixer);
    }
    a.cut_top(GAP);
    if let Some(s) = brightness(st, ui.ctx) {
        let mut light = a.cut_top(LEVEL);
        let button = light.cut_right(LEVEL);
        light.cut_right(GAP);
        ui.level(light, s.level, g::SUN, tr("Brightness"), Slide::Brightness(s.monitor));
        beside(ui, button, g::NIGHT, tr("Night light"), Act::Url("ms-settings:nightlight".into()));
        a.cut_top(GAP);
    }
    let icons = tray(st, false);
    // With all of them hidden, this is still the way back to them.
    if tray_height(st) > 0.0 {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = "Pin or hide";
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
    }
    a.cut_top(4.0);
    let foot = a.cut_top(40.0).columns(2, GAP);
    for (r, label, page) in [(foot[0], "Look", Page::Look), (foot[1], "All settings", Page::General)] {
        ui.p.fill(r, 17.0, c.card);
        ui.center(label, r, 13.0, 600, c.text);
        ui.spot(r, label, 17.0, Act::Open(What::Settings(page)));
    }
}

/// How full the battery is, or else the day, and what ends the session.
fn top(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut a = rect(a.x + 4.0, a.y - 4.0, a.w - 4.0, 30.0);
    ui.icon_button(a.cut_right(32.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(a.cut_right(32.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    let big = match &st.battery {
        Some(b) => smooth_core::i18n::percent(b.percent),
        None => st.clock(smooth_core::date::minutes(st.now)),
    };
    ui.text(&big, a.cut_left(ui.p.measure(&big, 20.0, 700) + 2.0), 20.0, 700, c.text);
    a.cut_left(10.0);
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), a.cut_left(24.0), 18.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
        a.cut_left(9.0);
    }
    if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, a.cut_left(16.0), 14.0, c.warn);
        a.cut_left(5.0);
        return ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), a, 12.5, 400, c.dim);
    }
    let sub = st.battery.as_ref().map_or_else(|| smooth_core::i18n::long_date(smooth_core::date::Date::of(st.now)), battery_says);
    ui.text(&sub, a, 12.5, 400, c.dim);
}

fn battery_says(b: &smooth_platform::power::Battery) -> String {
    if b.charging {
        tr("Charging").to_string()
    } else if b.plugged {
        tr("Plugged in").to_string()
    } else {
        b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
    }
}

/// Until when the computer stays awake.
fn awake(st: &State) -> String {
    match st.awake {
        None => tr("Off").into(),
        Some(a) if a.hours == 0 => tr("On").into(),
        Some(a) => format!("Until {}", st.clock(smooth_core::date::minutes(smooth_platform::util::to_local(a.until)))),
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let up = st.awake.is_some();
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    let tiles: [(char, &str, Option<bool>, Act); 12] = [
        (if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER }, tr("Sound"), None, Act::Open(What::Quick(Quick::Sound))),
        (if saver { g::LEAF } else { g::SPEED }, tr("Power"), saver.then_some(true), Act::Open(What::Quick(Quick::Power))),
        (g::CUP, "Stay awake", Some(up), Act::Awake((!up).then_some(0))),
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::TEXT, "Copy text", None, Act::ScreenWords),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }))
        }),
        (g::MUTE, tr("Mute"), Some(st.sound.muted), Act::Mute),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..3 {
        for r in a.cut_top(TILE).columns(4, GAP) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
        a.cut_top(GAP);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        ui.text(&battery_says(b), rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text("Stay awake", a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    let now = st.awake.map(|a| a.hours);
    let mut items = vec![(tr("Off").to_string(), now.is_none(), Act::Awake(None))];
    items.extend(smooth_core::awake::HOURS.map(|h| {
        let label = match h {
            0 => "No limit".into(),
            1 => "1 hour".into(),
            h => format!("{h} hours"),
        };
        (label, now == Some(h), Act::Awake(Some(h)))
    }));
    ui.segments(a.cut_top(40.0), &items);
    let note = match st.awake {
        Some(a) if a.hours > 0 => format!("{}. The screen may still turn off", awake(st)),
        _ => "The screen may still turn off. Closing the lid still counts".into(),
    };
    ui.text(&note, a.cut_top(22.0).inset(4.0, 0.0), 11.5, 400, c.faint);
    a.cut_top(10.0);
    if charged(st).next().is_some() {
        ui.text("Devices", a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        for (name, b) in charged(st) {
            let r = a.cut_top(42.0).inset(0.0, 2.0);
            ui.p.fill(r, 12.0, c.card);
            let mut r = r.inset(14.0, 0.0);
            ui.p.icon(g::BLUETOOTH, r.cut_left(18.0), 14.0, c.dim);
            r.cut_left(10.0);
            let col = if b <= 20 { c.bad } else { c.good };
            ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 13.0, 600, c.text);
            let bar = r.cut_right(64.0).center(56.0, 6.0);
            ui.p.fill(bar, 3.0, c.track);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * b as f32 / 100.0).max(6.0), bar.h), 3.0, col);
            r.cut_right(10.0);
            ui.text(name, r, 13.0, 400, c.text);
        }
        a.cut_top(8.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

pub(super) fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

/// Whether this network is to look like the one in use. It no longer is as soon as another one was chosen.
pub fn in_use(st: &State, w: &smooth_platform::net::Wifi) -> bool {
    w.connected && st.net.going.is_none()
}
/// The line under the name of a network, if there is anything to say about it.
fn network_says(st: &State, w: &smooth_platform::net::Wifi, c: &Palette) -> Option<(&'static str, Color)> {
    let its = |o: &Option<String>| o.as_deref() == Some(&w.ssid);
    match &st.net.going {
        Some((s, true)) if *s == w.ssid => Some(("Connecting…", c.accent)),
        Some((s, false)) if *s == w.ssid => Some(("Disconnecting…", c.dim)),
        _ if in_use(st, w) => Some((tr("Connected"), c.dim)),
        _ if its(&st.net.failed) => Some((tr("Could not connect"), c.warn)),
        _ if its(&st.net.kept) => Some(("Windows did not let go of it", c.warn)),
        _ => None,
    }
}

/// The line under the name of a Bluetooth device.
fn device_says(st: &State, d: &smooth_platform::net::Bluetooth, c: &Palette) -> (&'static str, Color) {
    match st.net.joining {
        Some((id, true)) if id == d.id => return ("Connecting…", c.accent),
        Some((id, false)) if id == d.id => return ("Disconnecting…", c.dim),
        _ => {}
    }
    if st.net.lost == Some(d.id) {
        return if d.connected { ("Could not disconnect", c.warn) } else { ("Could not connect. Is it on and nearby?", c.warn) };
    }
    match (st.how == Some(d.id), d.connected) {
        (true, true) => ("Disconnect it on the device itself", c.accent),
        (true, false) => ("Connect it from the device itself", c.accent),
        (_, true) => (tr("Connected"), c.dim),
        _ => (tr("Paired"), c.dim),
    }
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            let (shown, hidden) = (tray(st, false), tray(st, true));
            for &i in shown.iter().chain(&hidden) {
                let away = hidden.contains(&i);
                if hidden.first() == Some(&i) {
                    ui.text("Hidden", a.cut_top(30.0).inset(6.0, 0.0), 12.5, 600, c.dim);
                }
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                ui.p.fill(r, 13.0, c.card);
                let mut row = r.inset(12.0, 0.0);
                if away {
                    let say = "Show again";
                    let w = ui.p.measure(say, 13.0, 600) + 40.0;
                    ui.button(row.cut_right(w).inset(0.0, 6.0), Some(g::EYE), say, Kind::Normal, toggle_hidden(key));
                } else {
                    ui.toggle(r, 12.0, 13.0, st.cfg.bar.tray_pins.contains(&key), &label, toggle_pin(key.clone()));
                    row.cut_right(46.0);
                    let s = ui.icon_button(row.cut_right(32.0).center(30.0, 30.0), g::HIDE, &format!("Hide {label}"), toggle_hidden(key));
                    s.tip = Some("Hide this icon".into());
                }
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(6.0);
                ui.text(&label, row, 13.0, 500, if away { c.dim } else { c.text });
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                let on = in_use(st, w);
                let act = match &st.net.going {
                    Some((s, _)) if *s == w.ssid => Act::None,
                    _ if on => Act::Disconnect,
                    _ => Act::Connect(w.ssid.clone(), ask),
                };
                let s = ui.spot(r, &w.ssid, 12.0, act);
                (s.role, s.alt) = (Role::Radio(on), Act::Open(What::Menu(Menu::Wifi(w.ssid.clone()))));
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if on { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if let Some((says, col)) = network_says(st, w, &c) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, if on { 600 } else { 400 }, c.text);
                    ui.text(says, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, col);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let act = match st.net.joining {
                    Some(_) => Act::None,
                    None if d.able => Act::Join(d.id, !d.connected),
                    None => Act::JoinHow(d.id),
                };
                let s = ui.spot(r, &d.name, 12.0, act);
                (s.role, s.alt) = (Role::Radio(d.connected), Act::Open(What::Menu(Menu::Device(d.id))));
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                let (says, col) = device_says(st, d, &c);
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(says, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, col);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            if atmos_height(st) > 0.0 {
                a.cut_top(8.0);
                let mut r = a.cut_top(44.0);
                ui.card(r);
                r = r.inset(14.0, 0.0);
                let on = st.sound.atmos == Atmos::On;
                ui.toggle(r.cut_right(46.0), 0.0, 12.0, on, "Dolby Atmos", Act::Atmos(!on));
                ui.text("Dolby Atmos", r, 13.0, 600, c.text);
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

/// The switch for Dolby Atmos, on an output that can do it.
fn atmos_height(st: &State) -> f32 {
    if st.sound.atmos == Atmos::No {
        0.0
    } else {
        52.0
    }
}
fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
