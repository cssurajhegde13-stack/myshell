//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod ask;
pub mod bar;
pub mod call;
pub mod clips;
pub mod home;
pub mod mail;
pub mod media;
pub mod menu;
pub mod more;
pub mod notes;
pub mod picks;
pub mod quick;
pub mod reply;
pub mod settings;
pub mod sketch;
pub mod start;
pub mod switcher;
pub mod times;
pub mod tools;
pub mod update;
pub mod welcome;
pub mod widgets;
pub mod work;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const TOOLS: u32 = 1 << 25;
    pub const WORK: u32 = 1 << 26;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Tool(t) => tools::name(*t).into(),
        What::Shot => tr("Screenshot").into(),
        What::Sketch => "Draw on it".into(),
        What::Reply => "Reply".into(),
        What::Peek | What::Glance => "Message".into(),
        What::Unread => "Unread messages".into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Group(id) => st.app_name(&format!("group:{id}")),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Ask => st.ask.as_ref().map_or(String::new(), |a| a.q.title.clone()),
        What::Work => st.work.as_ref().map_or(String::new(), |a| a.w.title.clone()),
        What::Picks => st.picks.as_ref().map_or(String::new(), |p| p.title.clone()),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::WifiForget(ssid)) => menu::forget(ssid),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::News) => PILL | NOTES | ICONS | LISTS,
        What::Island(I::Status) => CLOCK | NET | SOUND | POWER | WEATHER | PRIVACY,
        What::Island(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Atmos) => SOUND,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS | NOTES,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(I::Search) => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Island(I::Search) => EDIT | VIEW,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW | NOTES,
        What::Sketch => VIEW | EDIT,
        What::Reply => VIEW | EDIT | ICONS | CLOCK,
        What::Peek | What::Glance => VIEW | ICONS | CLOCK,
        What::Unread => VIEW | ICONS | CLOCK | NOTES | PILL,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Tool(smooth_core::config::Tool::Tasks) => STATS | NOTES | TOOLS | VIEW | ICONS | MEDIA | APPS,
        What::Tool(_) => NOTES | TOOLS | VIEW | EDIT | ICONS | LISTS | AGENDA | TIMER | CLOCK | MEDIA | SOUND,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA | NOTES | CLOCK,
        What::Carried(_) => APPS | ICONS,
        What::Group(_) => APPS | ICONS | NOTES | EDIT | VIEW,
        What::Menu(Menu::Wifi(_) | Menu::Device(_)) => VIEW | NET,
        What::Menu(_) | What::Ask => VIEW,
        What::Work => WORK,
        What::Picks => WORK | ICONS,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | TOOLS,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
    /// One of the two sides of the same thing: what changes fades, the rest stands still.
    side: bool,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The other side: fade over.
    Side,
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else if old.side != new.side {
        Change::Side
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let told = || st.told().map_or(String::new(), |t| format!("t{}{}{}", t.note.id, t.note.title, st.news().is_some()));
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => told(),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(I::News) if st.small() => (st.senders().iter().map(|(t, _)| format!("n{}{}", t.note.aumid, t.note.id)).collect(), String::new()),
        What::Island(I::News) if st.telling() => (told(), String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Glance => (st.glance.as_ref().map_or(String::new(), |t| format!("g{}{:?}{}", t.note.id, t.to, t.note.title)), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        // Its pages are laid out differently; in another order the list starts at its top.
        What::Tool(smooth_core::config::Tool::Tasks) => (format!("tasks{:?}", st.more.page), format!("{:?}", st.more.by)),
        What::Work => (st.work.as_ref().map_or(String::new(), |w| w.kind()), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    let side = match w {
        What::Island(I::Pill) => matches!(st.pill(), Pill::Media) && !st.near,
        What::Tool(smooth_core::config::Tool::Music) => st.words,
        _ => false,
    };
    Key { shell, content, side }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Sketch => sketch::size(st, ctx),
        What::Reply => reply::size(st, sh),
        What::Peek => reply::peek_size(st, sh, ctx),
        What::Unread => reply::unread_size(st, sh, ctx),
        What::Glance => reply::glance_size(st, sh, ctx),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Ask => ask::size(st, sh, ctx),
        What::Work => work::size(st, sh, ctx),
        What::Picks => picks::size(st, sh, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Group(_) => widgets::size(st, sh, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tool(t) => tools::size(st, ctx, *t),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// The player fills its glass from edge to edge, so it has a size of its own and no line of buttons.
pub fn player(w: &What) -> bool {
    matches!(w, What::Tool(smooth_core::config::Tool::Music))
}
/// Home and the tools: pages of the open dock, over the same line of buttons.
pub fn docked(w: &What) -> bool {
    matches!(w, What::Home | What::Tool(_)) && !player(w)
}
/// Whether its parts come in one after another. The others are small, are one picture, or have some in them that are not ours.
pub fn parted(w: &What) -> bool {
    !matches!(w, What::Island(_) | What::Tip(_) | What::Carried(_) | What::Switcher | What::Ask | What::Work | What::Picks | What::Glance | What::Windows(_) | What::Group(_) | What::Sketch)
        && !player(w)
}
/// Whether it is read from the top, and not from where the bar is.
pub fn reads_down(st: &State, w: &What) -> bool {
    match w {
        What::Settings(_) | What::Welcome(_) => true,
        What::Start | What::Widget(smooth_core::config::Island::Search) => !st.draft(Field::Search).is_empty(),
        _ => false,
    }
}
/// Panels over the pill that say themselves what has come in.
pub fn tells(w: &What) -> bool {
    docked(w) || player(w) || matches!(w, What::Start)
}
/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(w: &What, h: f32) -> f32 {
    match w {
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Windows(_) | What::Group(_) => 24.0,
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    let look = &ui.st.cfg.look;
    if !look.picture.is_empty() && !matches!(w, What::Island(_) | What::Tip(_) | What::Menu(_) | What::Ask | What::Work | What::Picks | What::Carried(_) | What::Code | What::Shot | What::Sketch) {
        if let Some(b) = ui.st.icon(&format!("{}{}", crate::icons::BACK, look.picture)) {
            let a = ui.p.area();
            ui.p.image(&b, a, radius(w, a.h), look.picture_shows);
        }
    }
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Sketch => sketch::draw(ui),
        What::Reply => reply::draw(ui),
        What::Peek => reply::peek(ui),
        What::Unread => reply::unread(ui),
        What::Glance => reply::glance(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Ask => ask::draw(ui),
        What::Work => work::draw(ui),
        What::Picks => picks::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Group(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tool(t) => tools::draw(ui, *t),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Reply => reply::body(ui),
        What::Peek => reply::peek_body(ui),
        What::Unread => reply::messages(ui, None),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Picks => picks::body(ui),
        What::Tool(t) => tools::body(ui, *t),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_dock_keeps_its_width_from_home_to_every_tool() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        for h in [600.0, 1080.0] {
            let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h };
            let home = size(&st, &sh, ctx, &What::Home);
            for t in smooth_core::config::Tool::ALL {
                let w = What::Tool(*t);
                let s = size(&st, &sh, ctx, &w);
                if player(&w) {
                    assert!(!docked(&w) && tells(&w) && s.1 <= h - 24.0);
                    continue;
                }
                // Only the task manager has columns that need more.
                let wide = if *t == smooth_core::config::Tool::Tasks { s.0 > home.0 } else { s.0 == home.0 };
                assert!(docked(&w) && wide && s.1 <= h - 24.0, "{t:?} {s:?}");
            }
        }
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
