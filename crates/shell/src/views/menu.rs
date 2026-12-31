//! Right-click menus.
use crate::called::{Called, Row, MORE};
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Bitmap;
use smooth_core::i18n::tr;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use std::rc::Rc;

#[derive(Clone, Default)]
struct Item {
    glyph: char,
    /// A picture of its own, for entries of other programs.
    pic: Option<Rc<Bitmap>>,
    label: String,
    act: Act,
    bad: bool,
    off: bool,
}
const ROW: f32 = 36.0;
const GAP: f32 = 9.0;
/// The round buttons at the top: how large, and how much room with what they are called.
const ROUND: f32 = 40.0;
const TOP: f32 = 66.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
pub fn forget(ssid: &str) -> String {
    format!("Forget {ssid}?")
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, ..Default::default() });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, ..Default::default() });
    match m {
        Menu::Shell(turn) => {
            let Some(c) = st.called.as_ref().filter(|c| c.turn == *turn) else { return vec![] };
            let mut v: Vec<Option<Item>> = c.plan.main.iter().map(|n| n.map(|n| entry(&c.all[n]))).collect();
            if c.tray {
                return v;
            }
            // What Explorer says about it is always the last one.
            let last =
                if v.iter().rev().take(2).map(Option::is_some).eq([true, false]) && c.plan.main.last().is_some_and(|n| n.is_some_and(|n| c.all[n].0.verb == "properties")) { v.pop() } else { None };
            if last.is_none() && !v.is_empty() {
                v.push(None);
            }
            if c.desktop {
                v.push(i(g::SETTINGS, "MyShell settings", Act::Open(What::Settings(Page::General))));
            }
            v.push(i(g::MORE, "More options", Act::Under(MORE)));
            if let Some(l) = last {
                v.extend([None, l]);
            }
            v
        }
        Menu::Under(turn, sub) => {
            let Some(c) = st.called.as_ref().filter(|c| c.turn == *turn) else { return vec![] };
            let mut v = vec![];
            if c.path.len() > 1 {
                v = vec![i(g::LEFT, "Back", Act::UnderBack), None];
            }
            let all: Vec<_> = c.behind(*sub).into_iter().map(|r| r.map(entry)).collect();
            if all.is_empty() && *sub != MORE {
                v.push(Some(Item { label: "Nothing here".into(), off: true, ..Default::default() }));
            }
            v.extend(all);
            if *sub == MORE {
                if v.last().is_some_and(Option::is_some) {
                    v.push(None);
                }
                v.push(i(g::WINDOW, "Windows menu", Act::Entry(0)));
            }
            v
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            if smooth_core::groups::of(&st.cfg.bar.groups, id).is_some() {
                v.push(i(g::UP, "Take out of the group", Act::Do(Do::GroupLeave(id.clone()))));
            }
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::Group(id) => {
            vec![i(g::WINDOW, "Open all of them", Act::Do(Do::GroupOpen(*id))), i(g::EDIT, "Rename", Act::Do(Do::GroupName(*id))), None, i(g::CLOSE, "Ungroup", Act::Do(Do::GroupEnd(*id)))]
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), ..Default::default() };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::Wifi(ssid) => {
            let settings = i(g::SETTINGS, tr("Network settings"), Act::Url("ms-settings:network-wifi".into()));
            // It may have gone out of reach while the menu was open.
            let Some(w) = st.net.networks.iter().find(|w| w.ssid == *ssid) else { return vec![settings] };
            let mut v = vec![];
            if st.net.going.as_ref().is_none_or(|g| g.0 != *ssid) {
                v.push(if super::quick::in_use(st, w) { i(g::CLOSE, "Disconnect", Act::Disconnect) } else { i(g::WIFI[4], tr("Connect"), Act::Connect(ssid.clone(), w.secure && !w.known)) });
            }
            if w.known {
                v.push(bad(g::DELETE, "Forget this network…", Act::Open(What::Menu(Menu::WifiForget(ssid.clone())))));
            }
            if !v.is_empty() {
                v.push(None);
            }
            v.push(settings);
            v
        }
        Menu::WifiForget(ssid) => {
            let first = Item { glyph: QUESTION, label: forget(ssid), ..Default::default() };
            vec![Some(first), None, bad(g::DELETE, "Forget", Act::ForgetWifi(ssid.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::Device(id) => {
            let settings = i(g::SETTINGS, "Bluetooth settings", Act::Url("ms-settings:bluetooth".into()));
            // One at a time, and some only listen to themselves.
            let Some(d) = st.net.devices.iter().find(|d| d.id == *id && d.able && st.net.joining.is_none()) else { return vec![settings] };
            let (glyph, label) = if d.connected { (g::CLOSE, "Disconnect") } else { (g::BLUETOOTH, tr("Connect")) };
            vec![i(glyph, label, Act::Join(*id, !d.connected)), None, settings]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            let newer = st.update.newer().is_some();
            if newer {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            if !st.away.is_empty() {
                v.extend([i(g::WINDOW, "Bring back last apps", Act::Reopen), None]);
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(
                    g::SPEED,
                    tr("Task Manager"),
                    if st.cfg.tools.on(smooth_core::config::Tool::Tasks) { Act::Open(What::Tool(smooth_core::config::Tool::Tasks)) } else { Act::Url("taskmgr.exe".into()) },
                ),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            if !newer {
                v.insert(v.len() - 1, i(g::DOWNLOAD, "Look for updates", Act::Open(What::Update)));
            }
            if st.other_shell.is_some() {
                v.insert(v.len() - 1, i(g::SWAP, crate::views::home::SWITCH, Act::Switch));
            }
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone())), i(g::HIDE, "Hide this icon", super::quick::toggle_hidden(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => v.extend([
                    i(g::WINDOW, tr("Open"), Act::Url(p.clone())),
                    i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())),
                    i(g::TEXT, "Copy text", Act::Words(p.clone())),
                    i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone())),
                ]),
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

/// An entry as Explorer has told it.
fn entry((e, pic): &Row) -> Item {
    let glyph = if e.ticked { g::CHECK } else { sign(&e.verb).unwrap_or(NONE) };
    Item { glyph, pic: pic.clone().filter(|_| glyph == NONE), label: e.label.clone(), act: if e.sub != 0 { Act::Under(e.sub) } else { Act::Entry(e.id) }, bad: e.verb == "delete", off: e.off }
}
/// Our own signs for what Windows calls the same in all languages.
fn sign(verb: &str) -> Option<char> {
    Some(match verb {
        "open" | "opencontaining" => g::OPEN,
        "opennewtab" => g::ADD,
        "opennewwindow" => g::OUT,
        "openas" => g::APPS,
        "edit" => g::EDIT,
        "print" => g::PRINT,
        "runas" | "runasuser" => g::SHIELD,
        "cut" => g::CUT,
        "copy" => g::COPY,
        "paste" => g::PASTE,
        "pastelink" | "link" => g::LINK,
        "copyaspath" => g::TEXT,
        "delete" => g::DELETE,
        "rename" => g::RENAME,
        "properties" => g::INFO,
        "view" => g::EYE,
        "arrange" => g::SORT,
        "groupby" => g::SPACES,
        "refresh" => g::REFRESH,
        "undo" => g::UNDO,
        "redo" => g::REDO,
        "new" => g::ADD,
        "newfolder" => g::FOLDER,
        "display" => g::SCREEN,
        "personalize" => g::PALETTE,
        "pintohome" | "pintostartscreen" | "taskbarpin" => g::PIN,
        "unpinfromhome" | "unpinfromstartscreen" | "taskbarunpin" => g::UNPIN,
        "pintohomefile" => g::STAR,
        "windows.modernshare" | "windows.share" => g::SHARE,
        "previousversions" => g::PAST,
        "viewcustomwizard" => g::BRUSH,
        _ => return None,
    })
}
/// Explorer's menus have no end, but the screen has one. What does not fit is in its own menu.
fn fit(mut v: Vec<Option<Item>>, m: &Menu, room: f32) -> Vec<Option<Item>> {
    if !matches!(m, Menu::Shell(_) | Menu::Under(..)) || tall(&v) <= room {
        return v;
    }
    while !v.is_empty() && tall(&v) + GAP + ROW > room {
        v.pop();
    }
    if v.last().is_some_and(Option::is_some) {
        v.push(None);
    }
    v.push(Some(Item { glyph: g::WINDOW, label: "Windows menu".into(), act: Act::Entry(0), ..Default::default() }));
    v
}
fn tall(v: &[Option<Item>]) -> f32 {
    v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum()
}
/// The round buttons at the top.
fn round(st: &State, m: &Menu) -> Vec<Item> {
    let mine = |c: &&Called| matches!(m, Menu::Shell(t) if c.turn == *t);
    st.called.as_ref().filter(mine).map_or(vec![], |c| c.plan.round.iter().map(|n| entry(&c.all[*n])).collect())
}

fn shown(st: &State, ctx: Ctx, m: &Menu) -> Vec<Option<Item>> {
    let above = if round(st, m).is_empty() { 0.0 } else { TOP + GAP };
    fit(items(st, ctx.monitor, m), m, ctx.h - 40.0 - above)
}
pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = shown(st, ctx, m);
    let wide = |i: &Item| {
        let w = sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 500 }, None).0;
        w + if i.glyph == QUESTION { -28.0 } else { 0.0 } + if matches!(i.act, Act::Under(_)) { 22.0 } else { 0.0 }
    };
    let top = round(st, m).len();
    let least = if matches!(m, Menu::Shell(_)) { 167.0_f32.max(top as f32 * 54.0 - 54.0) } else { 120.0 };
    let w = v.iter().flatten().map(wide).fold(least, f32::max).min(320.0);
    let above = if top > 0 { TOP + GAP } else { 0.0 };
    (w.ceil() + 68.0, tall(&v) + 14.0 + above)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    let line = |ui: &Ui, r: Rect| ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
    let top = round(ui.st, m);
    if !top.is_empty() {
        let r = a.cut_top(TOP);
        let w = r.w / top.len() as f32;
        for (n, i) in top.into_iter().enumerate() {
            let q = rect(r.x + n as f32 * w, r.y, w, r.h);
            let b = rect(q.cx() - ROUND / 2.0, q.y + 5.0, ROUND, ROUND);
            let col = if i.bad { c.bad } else { c.text };
            ui.p.fill(b, ROUND / 2.0, if i.bad { c.bad.alpha(0.14) } else { c.card });
            ui.p.icon(i.glyph, b, 16.0, col);
            ui.center(&i.label, rect(q.x, b.bottom() + 3.0, q.w, 15.0), 10.5, 500, if i.bad { c.bad } else { c.dim });
            ui.spot(b, &i.label, ROUND / 2.0, i.act);
        }
        line(ui, a.cut_top(GAP));
    }
    // The way to the menu that is open next to this one stays marked.
    let way = ui.st.called.as_ref().filter(|_| matches!(m, Menu::Shell(_))).and_then(|c| c.path.first().copied());
    for i in shown(ui.st, ui.ctx, m) {
        let Some(i) = i else {
            line(ui, a.cut_top(GAP));
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        let under = matches!(i.act, Act::Under(_));
        if matches!((&i.act, way), (Act::Under(s), Some(w)) if *s == w) {
            ui.p.fill(r, 11.0, c.card);
        }
        if !i.off {
            ui.spot(r, &i.label, 11.0, i.act);
        }
        let mut q = r.inset(11.0, 0.0);
        let (col, dim) = if i.off {
            (c.faint, c.faint)
        } else if i.bad {
            (c.bad, c.bad)
        } else {
            (c.text, c.dim)
        };
        let place = q.cut_left(16.0);
        match &i.pic {
            Some(b) => ui.p.image_fit(b, place.center(16.0, 16.0), if i.off { 0.4 } else { 1.0 }),
            None if i.glyph != NONE => ui.p.icon(i.glyph, place, 15.0, dim),
            None => {}
        }
        q.cut_left(12.0);
        if under {
            ui.p.icon(g::RIGHT, q.cut_right(14.0), 13.0, c.dim);
        }
        ui.text(&i.label, q, 13.0, 500, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::net::{Bluetooth, Wifi};

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        State::new(Default::default(), look)
    }
    fn labels(st: &State, m: Menu) -> Vec<String> {
        items(st, 1, &m).into_iter().flatten().map(|i| i.label).collect()
    }
    #[test]
    fn the_menu_of_a_network_offers_what_can_be_done_with_it() {
        let mut st = state();
        let w = |ssid: &str, known, connected| Wifi { ssid: ssid.into(), secure: true, known, connected, ..Default::default() };
        st.net.networks = vec![w("Lighthouse", true, true), w("Library", false, false)];
        let of = |st: &State, s: &str| labels(st, Menu::Wifi(s.into()));
        assert_eq!(of(&st, "Lighthouse"), ["Disconnect", "Forget this network…", "Network settings"]);
        assert_eq!(of(&st, "Library"), ["Connect", "Network settings"]);
        assert_eq!(of(&st, "Gone"), ["Network settings"]);
        st.net.going = Some(("Library".into(), true));
        assert_eq!(of(&st, "Library"), ["Network settings"]);
        // Back to the one that was in use, while another one is on its way.
        assert_eq!(of(&st, "Lighthouse")[0], "Connect");
        // Nothing is forgotten without a question, and the first line of that is not a button.
        let ask = items(&st, 1, &Menu::WifiForget("Lighthouse".into()));
        assert!(matches!(&ask[0], Some(Item { glyph: QUESTION, act: Act::None, .. })));
        assert!(matches!(&ask[2], Some(Item { act: Act::ForgetWifi(s), .. }) if s == "Lighthouse"));
    }
    #[test]
    fn a_device_that_cannot_be_reached_from_here_only_has_settings() {
        let mut st = state();
        let d = |id, able, connected| Bluetooth { id, able, connected, ..Default::default() };
        st.net.devices = vec![d(1, true, true), d(2, true, false), d(3, false, false)];
        assert_eq!(labels(&st, Menu::Device(1)), ["Disconnect", "Bluetooth settings"]);
        assert_eq!(labels(&st, Menu::Device(2)), ["Connect", "Bluetooth settings"]);
        assert_eq!(labels(&st, Menu::Device(3)), ["Bluetooth settings"]);
        st.net.joining = Some((2, true));
        assert_eq!(labels(&st, Menu::Device(1)), ["Bluetooth settings"]);
    }
    #[test]
    fn a_menu_never_leaves_the_screen() {
        let of = |n: usize| (0..n).map(|k| Some(Item { label: k.to_string(), ..Default::default() })).collect::<Vec<_>>();
        let m = Menu::Under(1, 2);
        assert_eq!(fit(of(5), &m, 300.0).len(), 5);
        let v = fit(of(90), &m, 500.0);
        assert!(tall(&v) <= 500.0 && v.len() > 10);
        assert!(matches!(v.last(), Some(Some(Item { act: Act::Entry(0), .. }))));
        assert!(v[v.len() - 2].is_none());
        assert_eq!(fit(of(90), &Menu::Bar, 500.0).len(), 90);
    }
}
