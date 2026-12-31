//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// What Alt+Tab looks like.
    Switch { Grid, Carousel, Ribbon, List, Map, Icons }
);
choice!(
    /// How windows share the screen: one large and the others beside it, side by side, in rows, or each half as big as the one before.
    Layout { Main, Columns, Grid, Spiral }
);
choice!(
    /// Which limit of an account stands for all of them, or both the one for 5 hours and the one for the week.
    Number { Both, Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Deep, Frosted, Clear, Liquid, Wallpaper, Solid });
choice!(
    /// What the folder windows of File Explorer are made of. Anything but `Off` puts code of ours into Explorer.
    Folders { Off, Clear, Frosted, Liquid }
);
choice!(Theme { Dark, Light, Auto });
choice!(
    /// The mouse pointer, in all programs. `Windows` leaves it alone.
    Cursor { Windows, Glass, Dark, Light, Accent, Neon, Dot }
);
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(
    /// Who answers in the Ask panel, by its program on this PC.
    Asker { Claude, Codex }
);
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    /// Dolby Atmos, on or off.
    Atmos,
    /// A field to search and ask in.
    Search,
    Tray,
    ShowDesktop,
    /// A message, while the pill has something else to show. It comes and goes by itself next to the pill.
    News,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Atmos,
        Island::Search,
        Island::Tray,
        Island::ShowDesktop,
        Island::News,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::News)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub tools: Tools,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// The pill shows the brightness, instead of Windows.
    pub light_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Our search opens instead of the one of Windows, however that was called for.
    pub search_box: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// Keep which apps are open and where, to bring them back after the next sign-in.
    pub remember_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// The same for clear glass: 0 (nothing) – 0.6.
    pub smoke: f32,
    /// The same for frosted glass, which is never without any: 0 – 1.
    pub frost: f32,
    /// Liquid glass: 0 (clear) – 1 (tinted).
    pub liquid: f32,
    /// Deep glass, which is always dark enough to read on: 0 – 1.
    pub deep: f32,
    pub folders: Folders,
    /// How dark the clear and the frosted glass of folder windows are: 0 (nothing) – 0.9 each.
    pub folders_clear: f32,
    pub folders_frosted: f32,
    pub folders_liquid: f32,
    /// They are written in the font of this program, which Windows is lent for that.
    pub folders_letters: bool,
    /// The Settings of Windows look like those of this program.
    pub rooms: bool,
    /// Notepad, Paint, Photos, the Terminal and the like as well, and old boxes of Windows.
    pub notepad: bool,
    /// The buttons to minimise, maximise and close windows are round.
    pub buttons: bool,
    /// Title bars of other programs are black.
    pub frames: bool,
    /// Right-clicks on the desktop, on files and on folders open a menu of this program.
    pub menus: bool,
    /// Question boxes of Windows and of programs look like the panels of this one.
    pub asks: bool,
    pub cursor: Cursor,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    /// Signs drawn with thin, round lines.
    pub lines: bool,
    /// Every text a step heavier.
    pub bold: bool,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// A picture behind the panels, and how much of it shows: 0.05 – 0.9.
    pub picture: String,
    pub picture_shows: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    /// Between two app icons.
    pub spacing: f32,
    /// How dark the bar is, 0 – 1 like the tint of its glass. `None`: like the panels.
    pub shade: Option<f32>,
    /// How many messages wait, on the icon of their app. Without it there is a dot.
    pub counts: bool,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Apps that share one place.
    pub groups: Vec<crate::groups::Group>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// Those that are not shown anywhere.
    pub tray_hidden: Vec<String>,
}

impl Bar {
    /// Put an icon out of sight, or show it again. One that is hidden is not pinned either.
    pub fn toggle_tray_hidden(&mut self, key: &str) {
        if self.tray_hidden.iter().any(|k| k == key) {
            self.tray_hidden.retain(|k| k != key);
        } else if !key.is_empty() {
            self.tray_pins.retain(|k| k != key);
            self.tray_hidden.push(key.to_owned());
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_hidden.retain(|k| k != key);
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const SPACING_MIN: f32 = 6.0;
    pub const SPACING_MAX: f32 = 30.0;
    const SPACING: f32 = 16.0;
    /// The room an app has.
    pub fn slot(&self) -> f32 {
        self.icon_size + self.spacing
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    /// The panels behind Win+Alt as a row of buttons.
    pub tools: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    /// What this PC does not know is looked up on the internet.
    pub online: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// The pop-ups of Windows say the same, and stay out of sight.
    pub only_here: bool,
    pub codes: bool,
    pub seconds: u32,
    /// The latest message stays in the pill until it has been dealt with, or something newer begins.
    pub stay: bool,
    /// Messages are only the icons of their apps, next to the pill, until they are pointed at or clicked.
    pub icons: bool,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    /// The same by account, where it is not `number`.
    pub limits: BTreeMap<String, Number>,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

/// A panel that opens with Win+Alt and a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    Workspaces,
    Notes,
    Calculator,
    Clock,
    Calendar,
    Music,
    Downloads,
    Mail,
    Tasks,
    Ask,
    News,
    Terminal,
}
impl Tool {
    pub const ALL: &'static [Tool] =
        &[Tool::Workspaces, Tool::Notes, Tool::Calculator, Tool::Clock, Tool::Calendar, Tool::Music, Tool::Downloads, Tool::Mail, Tool::Tasks, Tool::Ask, Tool::News, Tool::Terminal];
    /// Its name in the settings file.
    pub fn id(self) -> String {
        format!("{self:?}").to_lowercase()
    }
    fn usual(self) -> char {
        match self {
            Tool::Workspaces => 'W',
            Tool::Notes => 'N',
            Tool::Calculator => 'C',
            Tool::Clock => 'T',
            // Where Windows opens its own calendar.
            Tool::Calendar => 'D',
            Tool::Music => 'S',
            Tool::Mail => 'E',
            // As in browsers.
            Tool::Downloads => 'J',
            Tool::Tasks => 'U',
            Tool::Ask => 'A',
            Tool::News => 'H',
            Tool::Terminal => 'X',
        }
    }
}

/// What can be opened with Win+Alt and a letter, and other helpers. Each has its own switch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    /// Panels that are switched off.
    pub off: Vec<Tool>,
    /// Other letters than the usual ones, by `Tool::id`; an empty one is none.
    pub letters: BTreeMap<String, String>,
    /// Ctrl+Alt+G makes windows share the screen.
    pub tiling: bool,
    /// They do so now. It stays that way until the user ends it, also when the program or the computer starts again.
    pub sharing: bool,
    pub layout: Layout,
    pub switcher: Switch,
    /// The mouse wheel over an app on the bar changes its volume.
    pub wheel: bool,
    /// Say when an entry of the user's own in the calendar begins or a bill is due.
    pub remind: bool,
    /// Ask lrclib.net for the words of what plays.
    pub lyrics: bool,
    /// The line that is being sung stands in the pill.
    pub lyrics_pill: bool,
    /// Show a call in the pill.
    pub calls: bool,
    /// The address of the mailbox to read; empty for none. Its password is in the Windows vault.
    pub mail: String,
    pub mail_tell: bool,
    /// The world clock.
    pub cities: Vec<String>,
    /// Ask frankfurter.dev for exchange rates when an amount is to be converted.
    pub rates: bool,
    /// Who answers in the Ask panel.
    pub asker: Asker,
    /// Put away what is on the list while the focus timer runs.
    pub focus_away: bool,
    pub distractions: Vec<String>,
    /// Say when a wireless device is nearly empty.
    pub low_battery: bool,
    /// Ctrl+Shift+Esc opens MyShell's task manager.
    pub tasks_key: bool,
}
impl Default for Tools {
    fn default() -> Self {
        Self {
            off: vec![],
            letters: BTreeMap::new(),
            tiling: true,
            sharing: false,
            layout: Layout::Main,
            switcher: Switch::Grid,
            wheel: true,
            remind: true,
            lyrics: false,
            lyrics_pill: true,
            calls: true,
            mail: String::new(),
            mail_tell: true,
            cities: vec![],
            rates: true,
            asker: Asker::Claude,
            focus_away: true,
            distractions: crate::focus::USUAL.map(String::from).into(),
            low_battery: true,
            tasks_key: true,
        }
    }
}

impl Tools {
    pub fn on(&self, t: Tool) -> bool {
        !self.off.contains(&t)
    }
    pub fn letter(&self, t: Tool) -> Option<char> {
        match self.letters.get(&t.id()) {
            Some(s) => s.chars().next().map(|c| c.to_ascii_uppercase()).filter(char::is_ascii_uppercase),
            None => Some(t.usual()),
        }
    }
    pub fn toggle(&mut self, t: Tool) {
        if self.on(t) {
            self.off.push(t);
        } else {
            self.off.retain(|x| *x != t);
        }
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            light_keys: true,
            clips_key: true,
            search_box: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
            remember_apps: true,
        }
    }
}
impl Look {
    /// How strong the tint of the glass in use is, from 0 to 1.
    pub fn much(&self) -> f32 {
        match self.glass {
            Glass::Clear => self.smoke / 0.6,
            Glass::Frosted => self.frost,
            Glass::Liquid => self.liquid,
            Glass::Deep => self.deep,
            _ => (self.tint - 0.3) / 0.65,
        }
    }
    pub fn set_much(&mut self, v: f32) {
        match self.glass {
            Glass::Clear => self.smoke = 0.6 * v,
            Glass::Frosted => self.frost = v,
            Glass::Liquid => self.liquid = v,
            Glass::Deep => self.deep = v,
            _ => self.tint = 0.3 + 0.65 * v,
        }
    }
    /// The colours for these settings.
    pub fn palette(&self, dark: bool, accent: Color) -> crate::color::Palette {
        let p = crate::color::Palette::new(dark, accent, self.tint);
        match self.glass {
            Glass::Clear => p.clear(self.smoke),
            Glass::Frosted => p.frosted(self.frost),
            Glass::Liquid => p.liquid(self.liquid),
            Glass::Deep => p.deep(self.deep),
            _ => p,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            smoke: 0.08,
            frost: 0.25,
            liquid: 0.4,
            deep: 0.1,
            folders: Folders::Off,
            folders_clear: 0.3,
            folders_frosted: 0.25,
            folders_liquid: 0.4,
            folders_letters: false,
            rooms: false,
            notepad: false,
            buttons: false,
            frames: false,
            menus: false,
            asks: true,
            cursor: Cursor::Windows,
            accent: String::new(),
            font: String::new(),
            lines: false,
            bold: true,
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            picture: String::new(),
            picture_shows: 0.35,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            spacing: Bar::SPACING,
            shade: None,
            counts: true,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            groups: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            tray_hidden: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, tools: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, online: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, only_here: true, codes: true, seconds: 10, stay: true, icons: true, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Both, limits: BTreeMap::new(), count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// Which limits of an account are on the bar.
    pub fn number(&self, id: &str) -> Number {
        self.limits.get(id).copied().unwrap_or(self.number)
    }
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// The colours of the bar, which can be clearer or darker than the panels.
    pub fn bar_palette(&self, dark: bool, accent: Color) -> crate::color::Palette {
        let mut look = self.look.clone();
        if let Some(v) = self.bar.shade {
            look.set_much(v);
        }
        look.palette(dark, accent)
    }
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            tools: section(&t, "tools"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| *i != Island::News && seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        for (v, usual) in [(&mut self.look.folders_clear, 0.3), (&mut self.look.folders_frosted, 0.25)] {
            *v = if v.is_finite() { v.clamp(0.0, crate::folders::DARKEST) } else { usual };
        }
        self.look.picture_shows = if self.look.picture_shows.is_finite() { self.look.picture_shows.clamp(0.05, 0.9) } else { 0.35 };
        self.look.smoke = if self.look.smoke.is_finite() { self.look.smoke.clamp(0.0, 0.6) } else { 0.08 };
        self.look.folders_liquid = if self.look.folders_liquid.is_finite() { self.look.folders_liquid.clamp(0.0, 1.0) } else { 0.4 };
        self.look.liquid = if self.look.liquid.is_finite() { self.look.liquid.clamp(0.0, 1.0) } else { 0.4 };
        self.look.deep = if self.look.deep.is_finite() { self.look.deep.clamp(0.0, 1.0) } else { 0.1 };
        self.look.frost = if self.look.frost.is_finite() { self.look.frost.clamp(0.0, 1.0) } else { 0.25 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        self.bar.spacing = if self.bar.spacing.is_finite() { self.bar.spacing.clamp(Bar::SPACING_MIN, Bar::SPACING_MAX).round() } else { Bar::SPACING };
        self.bar.shade = self.bar.shade.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 1.0));
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        crate::groups::tidy(&mut self.bar.groups);
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.tools.cities.retain(|c| crate::zones::zone(c).is_some());
        self.tools.distractions.truncate(crate::focus::MOST);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn hidden_icons_are_not_pinned() {
        let mut c = Config::default();
        c.bar.toggle_tray_pin("a");
        c.bar.toggle_tray_hidden("a");
        c.bar.toggle_tray_hidden("");
        assert!(c.bar.tray_pins.is_empty() && c.bar.tray_hidden == ["a"]);
        c.bar.groups = vec![crate::groups::Group { id: 1, name: "Work".into(), apps: vec!["x".into(), "y".into()] }];
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("a");
        assert!(c.bar.tray_pins == ["a"] && c.bar.tray_hidden.is_empty());
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn explorer_is_left_alone_unless_asked() {
        assert_eq!(Config::parse("").look.folders, Folders::Off);
        assert_eq!(Config::parse("[look]\nfolders = \"mirror\"\n").look.folders, Folders::Off);
        assert_eq!(Config::parse("[look]\nfolders = \"frosted\"\n").look.folders, Folders::Frosted);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds, c.alerts.stay), (0.95, "", 2, true));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
        let bar = |t: &str| Config::parse(&format!("[bar]\n{t}")).bar;
        assert_eq!((bar("").slot(), bar("").shade, bar("spacing = 99.0").spacing, bar("spacing = nan").spacing), (42.0, None, 30.0, 16.0));
        assert_eq!((bar("shade = 7.0").shade, bar("shade = nan").shade), (Some(1.0), None));
    }
    #[test]
    fn the_bar_can_have_a_shade_of_its_own() {
        for glass in [Glass::Clear, Glass::Frosted, Glass::Liquid, Glass::Deep, Glass::Live] {
            let mut c = Config::default();
            c.look.glass = glass;
            let accent = crate::color::rgb(0x4cc2ff);
            assert!(c.bar_palette(true, accent) == c.look.palette(true, accent));
            let was = c.look.much();
            c.look.set_much(was);
            assert!((c.look.much() - was).abs() < 1e-5, "{glass:?}");
            for (shade, more) in [(0.0, false), (1.0, true)] {
                c.bar.shade = Some(shade);
                let (bar, panel) = (c.bar_palette(true, accent), c.look.palette(true, accent));
                assert!((bar.tint.0.a > panel.tint.0.a) == more && bar.tint.0.a != panel.tint.0.a, "{glass:?} {shade}");
                assert!((bar.text, bar.accent) == (panel.text, panel.accent));
            }
            let again = Config::parse(&toml::to_string_pretty(&c).unwrap());
            assert_eq!(again.bar.shade, Some(1.0));
        }
    }
}
