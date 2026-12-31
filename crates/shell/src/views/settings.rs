//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 940.0;
pub const H: f32 = 620.0;
const NAV: f32 = 236.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Tools => (g::MORE, "Features"),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn toggle_act(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        self.switch(title, sub, on, act);
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.69);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::News => tr("Notifications"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Atmos => "Dolby Atmos",
        Island::Search => "Search",
        Island::ShowDesktop => tr("Show desktop"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle("Remember open apps", "Offers to bring them back, in their places, when you sign in again", cfg.general.remember_apps, |c| c.general.remember_apps ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                "What shows through the glass",
                picks!(cfg.look.glass, look.glass; "Liquid" => Glass::Liquid, tr("Live") => Glass::Live, "Deep" => Glass::Deep, "Frosted" => Glass::Frosted, "Clear" => Glass::Clear, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if cfg.look.glass == Glass::Liquid {
                clear_to_tinted(l, "Liquid glass", cfg.look.liquid, Slide::Tint);
            } else if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, cfg.look.much(), None, tr("Tint"), Slide::Tint);
            }
            l.pick(
                "File Explorer",
                "Folder windows of glass, in dark mode",
                picks!(cfg.look.folders, look.folders; tr("Off") => Folders::Off, "Liquid" => Folders::Liquid, "Frosted" => Folders::Frosted, "Clear" => Folders::Clear),
            );
            if cfg.look.folders == Folders::Liquid {
                clear_to_tinted(l, "File Explorer glass", cfg.look.folders_liquid, Slide::FolderTint);
            } else if let Some(v) = smooth_core::folders::tint(&mut cfg.look.clone()).copied() {
                if let Some(q) = l.row("File Explorer tint", "From fully see-through to dark", 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, v / smooth_core::folders::DARKEST, None, "File Explorer tint", Slide::FolderTint);
                }
            }
            if cfg.look.folders != Folders::Off {
                l.toggle("MyShell letters in File Explorer", "Lends Windows the font Inter while MyShell runs. For folders you open next", cfg.look.folders_letters, |c| {
                    c.look.folders_letters ^= true
                });
            }
            l.toggle("Windows Settings", "Black, round and in the letters of MyShell. From the next time they open", cfg.look.rooms, |c| c.look.rooms ^= true);
            l.toggle("Apps of Windows", "Notepad, Paint, Photos, Terminal and older boxes, if Windows is dark", cfg.look.notepad, |c| c.look.notepad ^= true);
            l.toggle("Black title bars", "In all apps that use the title bar of Windows", cfg.look.frames, |c| c.look.frames ^= true);
            l.toggle("Round window buttons", "In all apps that show where their own ones are", cfg.look.buttons, |c| c.look.buttons ^= true);
            l.toggle("Right-click menu", "Desktop, files and folders (with Ctrl Windows’ own), background icons", cfg.look.menus, |c| c.look.menus ^= true);
            l.toggle("Question boxes", "Yes or No, short messages, and files being copied or deleted, in the style of MyShell", cfg.look.asks, |c| c.look.asks ^= true);
            accent(l);
            looks(l);
            let name = std::path::Path::new(&cfg.look.picture).file_name().map(|n| n.to_string_lossy().into_owned());
            l.button(
                "Picture behind the panels",
                name.as_deref().unwrap_or("None"),
                if name.is_some() { tr("Remove") } else { tr("Choose") },
                if name.is_some() { Act::Set(Rc::new(|c| c.look.picture.clear())) } else { Act::Do(Do::Picture) },
            );
            if name.is_some() {
                if let Some(q) = l.row("How much of it shows", "", 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.look.picture_shows - 0.05) / 0.85, None, "How much of it shows", Slide::Picture);
                }
            }
            pointers(l);
            l.pick("Letters", "Inter comes with MyShell", picks!(cfg.look.font, look.font; "Inter" => "Inter".to_string(), "Windows" => String::new()));
            l.pick("Icons", "", picks!(cfg.look.lines, look.lines; "Thin lines" => true, "Windows" => false));
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.toggle("Bolder text", "Heavier letters everywhere, easier to read on glass", cfg.look.bold, |c| c.look.bold ^= true);
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            // Solid glass has nothing to let through.
            if cfg.look.glass != Glass::Solid && st.look.transparency {
                l.section(tr("Background"));
                clear_to_tinted(l, "Glass of the bar", cfg.bar.shade.unwrap_or(cfg.look.much()), Slide::Shade);
                l.toggle("Same as the panels", "The bar follows the tint in Appearance", cfg.bar.shade.is_none(), |c| c.bar.shade = if c.bar.shade.is_some() { None } else { Some(c.look.much()) });
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            pixels(l, tr("App icon size"), cfg.bar.icon_size, (Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX), Slide::IconSize);
            pixels(l, "Space between icons", cfg.bar.spacing, (Bar::SPACING_MIN, Bar::SPACING_MAX), Slide::Spacing);
            l.toggle("Message counts", "How many messages wait in an app. Without it there is only a dot", cfg.bar.counts, |c| c.bar.counts ^= true);
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle("Row of tools", "Notes, calculator, clock and the others", cfg.home.tools, |c| c.home.tools ^= true);
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), "Everywhere on this PC", cfg.search.files, |c| c.search.files ^= true);
            l.toggle("Go on online", "What this PC does not know is looked up at Wikipedia and Open-Meteo", cfg.search.online, |c| c.search.online ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            if cfg.alerts.in_pill {
                l.toggle("Hide the pop-ups of Windows", "While MyShell runs. Calls, alarms and reminders still show theirs", cfg.alerts.only_here, |c| c.alerts.only_here ^= true);
            }
            l.toggle("Keep the latest one there", "Until you open, answer or close it, or something newer begins", cfg.alerts.stay, |c| c.alerts.stay ^= true);
            l.toggle("Then only icons", "The apps that have messages, stacked, and how many there are. Click them, or point at them, to read", cfg.alerts.icons, |c| c.alerts.icons ^= true);
            l.pick(
                tr("For how long"),
                if cfg.alerts.stay || cfg.alerts.icons { "At full size, then it gets smaller" } else { "" },
                picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20),
            );
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            if !(cfg.alerts.in_pill && cfg.alerts.only_here) {
                l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle(
                "Windows’ search box",
                if cfg.general.win_key { "The search of MyShell opens instead, also with three fingers on the touchpad" } else { "Needs “Windows key”, above" },
                cfg.general.search_box,
                |c| c.general.search_box ^= true,
            );
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle("Brightness keys", "The pill shows the brightness instead of the Windows bubble", cfg.general.light_keys, |c| c.general.light_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Alt + 0", "Bring back the apps of last time"),
                ("Win + Alt + 1…9", "Open a workspace"),
                ("Ctrl + Alt + G", "Windows share the screen"),
                ("Ctrl + Alt + ←↑→↓", "Swap with the one beside it, or share again"),
                ("Ctrl + Alt + L", "Next way to share it"),
                ("Ctrl + Alt + + / −", "Make the large one larger or smaller"),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Tools => {
            l.section("Panels");
            for t in Tool::ALL.iter().copied() {
                l.toggle_act(super::tools::name(t), super::tools::about(t), cfg.tools.on(t), Act::Set(Rc::new(move |c| c.tools.toggle(t))));
            }
            l.section("Their shortcuts");
            for t in Tool::ALL.iter().copied().filter(|t| cfg.tools.on(*t)) {
                let key = match cfg.tools.letter(t) {
                    _ if st.letter == Some(t) => "Press a letter…".to_string(),
                    Some(c) => format!("Win + Alt + {c}"),
                    None => "None".into(),
                };
                l.button(super::tools::name(t), "", &key, Act::Do(Do::Letter(t)));
            }
            l.section("Windows");
            l.pick(
                "Alt+Tab",
                "",
                picks!(cfg.tools.switcher, tools.switcher; "Grid" => Switch::Grid, "Carousel" => Switch::Carousel, "Ribbon" => Switch::Ribbon, "List" => Switch::List, "Map" => Switch::Map, "Icons" => Switch::Icons),
            );
            l.toggle("Windows can share the screen", "Ctrl+Alt+G starts and ends it. Until then windows behave as usual", cfg.tools.tiling, |c| c.tools.tiling ^= true);
            if cfg.tools.tiling {
                l.pick(
                    "How they share it",
                    "",
                    picks!(cfg.tools.layout, tools.layout; "One large" => Layout::Main, "Side by side" => Layout::Columns, "Grid" => Layout::Grid, "Spiral" => Layout::Spiral),
                );
            }
            l.toggle("Task manager of MyShell", "With Ctrl + Shift + Esc, from Start and from the search. Off: the one of Windows", cfg.tools.tasks_key, |c| c.tools.tasks_key ^= true);
            l.section("Calendar");
            l.toggle("Remind me", "When an entry of your own begins or a bill is due", cfg.tools.remind, |c| c.tools.remind ^= true);
            l.section("Mail");
            if cfg.tools.mail.is_empty() {
                l.button("Mailbox", "None", "Connect", Act::Open(What::Tool(smooth_core::config::Tool::Mail)));
            } else {
                l.button("Mailbox", &cfg.tools.mail, "Disconnect", Act::Do(Do::MailLeave));
                l.toggle("Tell me about new mail", "In the pill, as it comes in", cfg.tools.mail_tell, |c| c.tools.mail_tell ^= true);
            }
            l.section("Ask");
            l.pick("Who answers", "Works through the program on this PC, with your own account", picks!(cfg.tools.asker, tools.asker; "Claude" => Asker::Claude, "Codex" => Asker::Codex));
            l.section("Numbers");
            l.toggle("Exchange rates", "Fetched when you type an amount of money, such as 100 usd to inr", cfg.tools.rates, |c| c.tools.rates ^= true);
            l.section("Focus");
            l.toggle("Put distractions away", "While the focus timer runs. The list is in the Clock panel", cfg.tools.focus_away, |c| c.tools.focus_away ^= true);
            l.section("Devices");
            l.toggle("Tell me when one is nearly empty", "Headphones, mice and others that report their battery by Bluetooth", cfg.tools.low_battery, |c| c.tools.low_battery ^= true);
            l.section("Calls");
            l.toggle("Calls in the pill", "Discord, Teams, Zoom, WhatsApp and others: microphone, sound, hang up", cfg.tools.calls, |c| c.tools.calls ^= true);
            l.section("Music");
            l.toggle("Lyrics", "lrclib.net is told the title, artist and length of what plays, and knows the words", cfg.tools.lyrics, |c| c.tools.lyrics ^= true);
            if cfg.tools.lyrics {
                l.toggle("Lyrics in the pill", "The line that is being sung. Point at it for the buttons", cfg.tools.lyrics_pill, |c| c.tools.lyrics_pill ^= true);
            }
            l.section("Bar");
            l.toggle("Mouse wheel over an app", "Changes the volume of that app only", cfg.tools.wheel, |c| c.tools.wheel ^= true);
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("ChatGPT (Codex)", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.bar(cfg.ai.number(&p.id), utc(st)).iter().map(|w| if p.knows(w, utc(st)) { limit(&cfg.ai, w.used) } else { "–".into() }).collect::<Vec<_>>().join(" / ");
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            // What each account has on the bar. Nothing at all is one of the choices.
            for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden) {
                let now = (seat == Seat::Bar).then(|| cfg.ai.number(&p.id));
                let to = |n: Option<Number>| -> Change {
                    let id = p.id.clone();
                    Rc::new(move |c: &mut Config| {
                        c.ai.accounts.insert(id.clone(), if n.is_some() { Seat::Bar } else { Seat::Panel });
                        if let Some(n) = n {
                            c.ai.limits.insert(id.clone(), n);
                        }
                    })
                };
                let all = [("Nothing", None), ("5 hours", Some(Number::Session)), ("Week", Some(Number::Week)), ("Both", Some(Number::Both))];
                l.pick(&p.name, "Limits on the bar", &all.map(|(s, n)| (s, now == n, to(n))));
            }
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.note("Only while you use them: the News panel fetches headlines from Google News, an amount of money fetches the exchange rates of the European Central Bank (frankfurter.dev), and the Ask panel hands your question to Claude Code or Codex. They can all be switched off under Features.");
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            if let (Some(r), None) = (&u.release, u.newer()) {
                l.button("What is new in this version", &r.notes.count(), tr("See what is new"), Act::Open(What::Update));
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            // Whose work this is. Not through `tr`, which would put our name there.
            l.button("Based on Smooth by fursonek", "Changed since December 2026, under the same licence", "Smooth on GitHub", Act::Url("https://github.com/fursonek/smooth".into()));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// One slider from clear to tinted. What it is about shows at once what it does.
/// A length with its slider.
fn pixels(l: &mut List, name: &str, v: f32, (least, most): (f32, f32), slide: Slide) {
    let Some(q) = l.row(name, "", 250.0) else { return };
    l.ui.slider(rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0), (v - least) / (most - least), None, name, slide);
    let color = l.ui.c.text;
    l.ui.right(&format!("{} px", v as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
}
fn clear_to_tinted(l: &mut List, name: &str, v: f32, slide: Slide) {
    let Some(q) = l.row(name, "From see-through to easy to read", 300.0) else { return };
    let c = l.ui.c;
    let r = rect(q.right() - 262.0, q.cy() - 15.0, 224.0, 30.0);
    // Two panes, one over the other: seen through, and not.
    let panes = |x: f32| (rect(x, q.cy() - 8.0, 15.0, 11.0), rect(x + 5.0, q.cy() - 3.0, 15.0, 11.0));
    let (a, b) = panes(r.x - 30.0);
    l.ui.p.stroke(a, 3.5, 1.3, c.dim);
    l.ui.p.stroke(b, 5.0, 1.3, c.dim);
    let (a, b) = panes(r.right() + 10.0);
    l.ui.p.fill(a, 3.5, c.faint);
    l.ui.p.fill(b, 5.0, c.text);
    l.ui.slider(r, v, None, &format!("{name}, from clear to tinted"), slide);
}
/// Several settings at once.
fn looks(l: &mut List) {
    use smooth_core::dress::{wear, wears, ALL};
    let look = &l.ui.st.cfg.look;
    let items: Vec<_> = ALL.iter().map(|x| (x.0.to_string(), wears(look, x), Act::Set(Rc::new(move |c| wear(&mut c.look, x))))).collect();
    l.section("Ready-made looks");
    for four in items.chunks(4) {
        let row = l.a.cut_top(44.0);
        if l.dry {
            continue;
        }
        for ((name, on, act), r) in four.iter().zip(row.columns(4, 6.0)) {
            let (r, c) = (r.inset(0.0, 3.0), l.ui.c);
            l.ui.p.fill(r, 13.0, if *on { c.accent.alpha(0.26) } else { c.card });
            l.ui.center(name, r, 13.0, 600, c.text);
            l.ui.spot(r, name, 13.0, act.clone()).role = Role::Radio(*on);
        }
    }
}
fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

/// The mouse pointers, each as it looks.
fn pointers(l: &mut List) {
    let st = l.ui.st;
    let (cur, accent, c) = (st.cfg.look.cursor, st.pal.accent, l.ui.c);
    let Some(q) = l.row("Mouse pointer", "Everywhere on this PC, while MyShell runs", 7.0 * 38.0) else { return };
    let mut kept = st.faces.borrow_mut();
    if kept.as_ref().is_none_or(|k| k.0 != accent) {
        *kept = Some((accent, crate::pointer::faces(accent)));
    }
    let faces = kept.iter().flat_map(|k| k.1.iter().map(|(s, b)| (*s, Some(b))));
    let mut x = q.right() - 7.0 * 38.0;
    for (s, b) in std::iter::once((Cursor::Windows, None)).chain(faces) {
        let r = rect(x + 2.0, q.cy() - 17.0, 34.0, 34.0);
        x += 38.0;
        l.ui.p.fill(r, 10.0, if s == cur { c.accent.alpha(0.28) } else { c.track });
        if s == cur {
            l.ui.p.stroke(r, 10.0, 1.6, c.accent);
        }
        match b {
            Some(b) => l.ui.p.image(b, r.center(38.0, 38.0), 0.0, 1.0),
            None => l.ui.center("W", r, 13.0, 600, c.text),
        }
        let name = match s {
            Cursor::Windows => tr("As in Windows"),
            Cursor::Glass => "Glass",
            Cursor::Dark => "Dark",
            Cursor::Light => "Light",
            Cursor::Accent => "Accent colour",
            Cursor::Neon => "Neon",
            Cursor::Dot => "Dot",
        };
        let p = l.ui.spot(r, name, 10.0, Act::Set(Rc::new(move |c| c.look.cursor = s)));
        p.role = Role::Radio(s == cur);
        p.tip = Some(name.into());
        p.detail = "Mouse pointer".into();
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
