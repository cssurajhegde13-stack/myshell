//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island, Layout, Tool};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// Drawing on a picture.
    Sketch,
    /// Answering a notification.
    Reply,
    /// The whole message, while the pointer is on it.
    Peek,
    /// All messages nobody has looked at yet, while the pointer is on the pill.
    Unread,
    /// The same next to a list of messages. Only to be read, so the pointer never gets onto it.
    Glance,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    /// The question of another program.
    Ask,
    Work,
    /// Which of two files to keep.
    Picks,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// The apps that share this place on the bar.
    Group(u32),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
    /// A panel that opens with Win+Alt and a letter.
    Tool(Tool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
    Call,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    /// Several apps in one place.
    Group(u32),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A Wi-Fi network.
    Wifi(String),
    /// Asks first: the password is gone afterwards.
    WifiForget(String),
    /// A Bluetooth device.
    Device(u128),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// The one of Explorer with this number, see `State::called`.
    Shell(u32),
    /// What opens from it.
    Under(u32, u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Tools,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Tools, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// A new workspace, and a web page for one.
    SetName,
    SetPage,
    /// A note, the search among them, and a new folder for them.
    Note,
    NoteFind,
    NoteBook,
    Calc,
    Alarm,
    /// The mailbox to join, and its password.
    Mail,
    MailKey,
    /// The answer to a notification.
    Reply,
    /// Words on a picture.
    Sketch,
    /// A question for Claude or Codex.
    Ask,
    /// A city for the world clock, and something to put away during focus time.
    City,
    Away,
    /// A program in the task manager.
    Program,
    /// Something to run.
    Launch,
    /// What a group of apps is called.
    Group,
}
/// The pages of the task manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskPage {
    #[default]
    Running,
    Numbers,
    Starts,
    Services,
}
impl TaskPage {
    /// Whether the computer is measured for it all the time.
    pub fn measures(self) -> bool {
        matches!(self, TaskPage::Running | TaskPage::Numbers)
    }
}
impl Field {
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::MailKey)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    FolderTint,
    Picture,
    IconSize,
    Spacing,
    Shade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What the panels behind Win+Alt can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// This app gets its own place on the bar again, or all of a group do.
    GroupLeave(String),
    GroupEnd(u32),
    GroupName(u32),
    /// Start what is not open yet.
    GroupOpen(u32),
    /// Ask Claude or Codex this.
    AskThis(String),
    /// Search for this example.
    Try(&'static str),
    /// Bring this app to the front, or start it.
    Show(String),
    /// This answer need not be kept any more.
    HandedDrop(usize),
    /// Open the list of notifications, or close it.
    Notes,
    /// Windows share the screen, or stop doing so.
    Tile,
    Layout(Layout),
    SetOpen(usize),
    SetMore(usize),
    SetSave,
    SetUpdate(usize),
    SetQuiet(usize),
    SetAlone(usize),
    SetBar(usize),
    SetPageDrop(usize, usize),
    SetDrop(usize, String),
    SetDelete(usize),
    /// Wait for a letter for this one.
    Letter(Tool),
    NoteNew,
    /// Its folder and file.
    NoteShow(String, String),
    NoteList,
    NoteBook(Option<String>),
    NoteName,
    NoteMove,
    NoteDelete,
    /// Tick what starts at this position.
    NoteTick(usize),
    NoteBox,
    Calc(char),
    CalcUse(String),
    CalcClear,
    AlarmOn(usize),
    AlarmDay(usize, usize),
    AlarmDelete(usize),
    /// Whether it is to ring again soon.
    AlarmStop(bool),
    Watch,
    WatchLap,
    /// Choose a picture for behind the panels.
    Picture,
    CallMic,
    CallSound,
    CallGo,
    CallEnd,
    MailJoin,
    MailLook,
    /// Ask for the lyrics once more.
    Words,
    /// The words of the song instead of its cover, or the other way round.
    WordsShow,
    MailRead(u32),
    MailBack,
    MailSeen(u32, bool),
    MailLeave,
    /// What starts with Windows, or what runs.
    TasksPage(TaskPage),
    TasksBy(os::stats::Sort),
    /// Show more of this program, or less.
    TaskOpen(String),
    TaskWindow(String),
    /// Ask whether to end this program, and end it.
    TaskEnd(Option<String>),
    TaskEndNow(String),
    /// The same for one of its processes.
    TaskEndPart(Option<u32>),
    TaskEndPartNow(String, u32),
    /// Efficiency mode for a program, or not any more.
    TaskSaving(String, bool),
    /// Type what to run, or do not. Run it, perhaps as administrator.
    TaskNew(bool),
    TaskRun(bool),
    StartOn(usize),
    Asker(smooth_core::config::Asker),
    AskNew,
    AskStop,
    /// Copy this answer.
    AskCopy(String),
    NewsAbout(usize),
    NewsAgain,
    TermNew,
    TermCopy,
    TermPaste,
    /// Make another version of a copied text.
    Tidy(u64, smooth_core::tidy::Tidy),
    CityDrop(usize),
    AwayDrop(usize),
}

/// Drawing on a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Draw {
    /// The picture itself.
    Here,
    With(smooth_core::sketch::Tool),
    Color(usize),
    Thick(usize),
    Undo,
    Redo,
    Copy,
    Save,
    Words,
}

/// What happens when something is clicked.
#[derive(Clone, Default)]
pub enum Act {
    #[default]
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    /// An entry of Explorer's menu; 0 opens the one Explorer has itself.
    Entry(u32),
    /// The menu behind one of them.
    Under(u64),
    UnderBack,
    /// A button of the question that is open.
    Answer(isize),
    /// A button of what goes on with files: which job, which button.
    Work(String, String),
    /// Tick a file, or not.
    Pick(smooth_platform::picks::Which, bool),
    PickPress(isize),
    WorkFront,
    WorkStop,
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    /// The same in the program Windows has for it.
    EditOutside(String),
    Draw(Draw),
    /// Copy the words in a picture.
    Words(String),
    /// The same for a part of the screen.
    ScreenWords,
    /// Keep the computer awake for so many hours, 0 for no end; `None`: no longer.
    Awake(Option<i64>),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Write an answer to it, and send that.
    NoteReply(u32),
    MailReply(u32),
    ReplySend,
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    /// Connect a Bluetooth device, or let go of it.
    Join(u128, bool),
    /// This one cannot be connected from here; say how it is done.
    JoinHow(u128),
    Connect(String, bool),
    Disconnect,
    /// Leave this network for good.
    ForgetWifi(String),
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// Bring back the apps that were open last time.
    Reopen,
    Do(Do),
    /// Dolby Atmos on or off.
    Atmos(bool),
    Quit,
    /// Close this shell and start the other one, by the script next to the program.
    Switch,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
    /// What there is to read about it.
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Call {
    pub exe: String,
    pub name: &'static str,
    pub since: Instant,
    /// The sound of the program is off.
    pub deaf: bool,
    /// The microphone was switched off here.
    pub quiet: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
    /// More of it than the note holds, once that is there: the text of a letter.
    pub full: String,
}
impl Toast {
    /// From somebody else, and not a word of our own.
    pub fn message(&self) -> bool {
        match self.to {
            To::Mail(_) => true,
            To::Sender => !(self.note.aumid.is_empty() && self.note.app == smooth_core::APP),
            _ => false,
        }
    }
}
/// How long an answer can be looked up again.
const HANDED: Duration = Duration::from_secs(60 * 60);
/// The latest message, which stays.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub toast: Toast,
}
/// What can go on for a while, and be newer or older than a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Call,
    Timer,
    Watch,
    Media,
    Next(i64),
    Download,
    Agents,
}
impl Doing {
    /// The first is shown when several go on.
    const RANKS: usize = 7;
}
/// The notification that is being answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Answering {
    pub note: os::notify::Note,
    pub stage: Handing,
    /// When it is a letter and no notification of Windows.
    pub letter: Option<smooth_core::mail::Letter>,
    /// What went wrong, if somebody said so.
    pub why: String,
    /// Windows no longer had it when the answer was sent. Some programs forget such messages without a word.
    pub late: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handing {
    Writing,
    Sending,
    /// It did not work, or nobody knows.
    Failed(os::answer::Outcome),
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    /// Bring back the apps of last time.
    Reopen,
    /// Stop the alarm.
    Alarm,
    /// Show this file in its folder.
    File(String),
    /// Read this letter; 0 for the list.
    Mail(u32),
    /// An answer of the user's that a program took. Whether it went out, only that program knows.
    Handed,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A picture that is drawn on.
pub struct Drawing {
    pub path: String,
    /// In its full size, while the panel is open.
    pub picture: Option<Rc<Bitmap>>,
    /// One pixel for each of the squares that hide something.
    pub squares: Pixels,
    pub sketch: smooth_core::sketch::Sketch,
}
impl Drawing {
    pub fn new(path: String, p: &Pixels) -> Self {
        let sketch = smooth_core::sketch::Sketch::new(p.w, p.h);
        let (x, y) = sketch.squares();
        Self { path, picture: None, squares: p.shrink(x, y), sketch }
    }
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Light,
    Toast,
    Shot,
    Code,
    Timer,
    /// The stopwatch runs.
    Watch,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Download,
    Call,
    Idle,
}

pub struct State {
    /// The right-click menu of Explorer.
    pub called: Option<crate::called::Called>,
    pub ask: Option<crate::ask::Asked>,
    pub work: Option<crate::work::Worked>,
    pub picks: Option<smooth_platform::picks::Picks>,
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// The same for the bar, when that has a shade of its own.
    pub bar_pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    /// The mouse pointers to choose from, in the accent colour they were drawn for.
    pub faces: RefCell<Option<(Color, crate::pointer::Faces)>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    /// The pointer is on the pill.
    pub near: bool,
    /// It is at the buttons of the player. What was paused there can be played again there.
    pub held: bool,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub call: Option<Call>,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    /// Memory, disk and graphics card while the task manager is open.
    pub loads: VecDeque<[f32; 3]>,
    pub whole: os::stats::Whole,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    pub kept: Option<Kept>,
    /// The screen on which the search field on the bar is in use.
    pub finding: Option<isize>,
    /// The icon that will take in the one being dragged.
    pub onto: Option<String>,
    /// The latest answers that were handed to a program, newest first, in case one did not go out.
    pub handed: Vec<Toast>,
    /// The one that is being read.
    pub peek: Option<Toast>,
    pub glance: Option<Toast>,
    /// The open panel belongs to the message that has a place of its own.
    pub beside: bool,
    pub answering: Option<Answering>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub light: smooth_core::light::Light,
    pub light_until: Option<Instant>,
    /// When the music was stopped. The pill does not go on about it, unless it plays again.
    pub stopped: Option<Instant>,
    /// The player shows the words, and not the cover.
    pub words: bool,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    /// The computer is kept from falling asleep.
    pub awake: Option<smooth_core::awake::Awake>,
    pub drawing: Option<Drawing>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    /// The Bluetooth device that was clicked and cannot be connected from here.
    pub how: Option<u128>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
    /// The script that goes to the other shell, if there is one.
    pub other_shell: Option<std::path::PathBuf>,
    /// Apps that were open before the last sign-in and are not now.
    pub away: Vec<String>,

    // Behind Win+Alt.
    pub sets: Vec<smooth_core::sets::Set>,
    /// The workspace that is being changed.
    pub set_open: Option<usize>,
    /// A workspace has switched notifications off.
    pub quiet_set: bool,
    pub tiling: bool,
    /// Where the windows in the switcher stand: left, top, right, bottom.
    pub stands: HashMap<isize, [i32; 4]>,
    /// The settings wait for a letter.
    pub letter: Option<Tool>,
    pub desk: crate::desk::Desk,
    pub lyrics: crate::desk::Words,
    /// Those of the songs before, the latest first.
    pub heard: Vec<crate::desk::Words>,
    pub downloads: Vec<smooth_core::downloads::Item>,
    pub finished: Vec<os::downloads::Done>,
    pub post: crate::post::Post,
    pub more: crate::more::More,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            called: None,
            ask: None,
            work: None,
            picks: None,
            pal: cfg.look.palette(true, accent),
            bar_pal: cfg.bar_palette(true, accent),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            faces: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            near: false,
            held: false,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            call: None,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            loads: Default::default(),
            whole: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            kept: None,
            finding: None,
            onto: None,
            handed: vec![],
            peek: None,
            glance: None,
            beside: false,
            answering: None,
            code: None,
            shot: None,
            volume_until: None,
            light: Default::default(),
            light_until: None,
            stopped: None,
            words: false,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            awake: None,
            drawing: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            how: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
            other_shell: None,
            away: vec![],
            sets: vec![],
            set_open: None,
            quiet_set: false,
            tiling: false,
            stands: Default::default(),
            letter: None,
            desk: Default::default(),
            lyrics: Default::default(),
            heard: vec![],
            downloads: vec![],
            finished: vec![],
            post: Default::default(),
            more: Default::default(),
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// The messages that are still there, all of them or those of one app. One that only the pill knows comes first.
    pub fn unread_of(&self, app: Option<&str>) -> Vec<Toast> {
        let told = self.told().filter(|t| t.message() && !self.notes.iter().any(|n| n.id == t.note.id && n.id != 0));
        let notes = self.notes.iter().map(|n| Toast { note: n.clone(), until: Instant::now(), to: To::Sender, full: String::new() });
        told.cloned().into_iter().chain(notes).filter(|t| app.is_none_or(|a| self.sender(&t.note) == a)).collect()
    }
    /// The colours of a piece of glass.
    pub fn ink(&self, w: &What) -> &Palette {
        if matches!(w, What::Island(_)) {
            &self.bar_pal
        } else {
            &self.pal
        }
    }
    /// How many messages wait in each app.
    pub fn waiting(&self) -> HashMap<String, usize> {
        // Two notifications of one chat may both say how many there are in it.
        let mut chats: HashMap<(String, String), (usize, usize)> = HashMap::new();
        for t in self.unread_of(None) {
            let c = chats.entry((self.sender(&t.note), t.note.title.clone())).or_default();
            *c = (c.0 + 1 + t.note.earlier.len(), c.1.max(t.note.unread as usize));
        }
        let mut out = HashMap::new();
        for ((app, _), (seen, said)) in chats {
            *out.entry(app).or_default() += seen.max(said);
        }
        out
    }
    /// How many of these messages belong to a button of the bar.
    pub fn waiting_for(&self, waiting: &HashMap<String, usize>, key: &str) -> usize {
        let of = |a: &String| waiting.get(a).copied().unwrap_or(0);
        self.group(key).map_or_else(|| waiting.get(key).copied().unwrap_or(0), |g| g.apps.iter().map(of).sum())
    }
    /// What pointing at the pill or an app lists: the messages, and after them the answers that were just given.
    pub fn listed(&self, app: Option<&str>) -> Vec<Toast> {
        let recent = |t: &&Toast| t.until > Instant::now() && app.is_none_or(|a| self.sender(&t.note) == a);
        let mut all = self.unread_of(app);
        all.extend(self.handed.iter().filter(recent).cloned());
        all
    }
    /// Remember an answer that a program took, for as long as somebody may wonder where it is.
    pub fn hand(&mut self, to: &os::notify::Note, text: String, now: i64) -> Toast {
        let app = if to.app.is_empty() { "the app" } else { &to.app };
        let title = if to.title.is_empty() { format!("Handed to {app}") } else { format!("Your reply to {}", to.title) };
        let note = os::notify::Note { id: 0, title, body: text, earlier: vec![], unread: 0, at: now, link: None, reply: None, ..to.clone() };
        let t = Toast { note, until: Instant::now() + HANDED, to: To::Handed, full: String::new() };
        self.handed.insert(0, t.clone());
        self.handed.truncate(3);
        t
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(g) = self.group(id) {
            let some: Vec<String> = g.apps.iter().take(3).map(|a| self.app_name(a)).collect();
            return if g.name.is_empty() { format!("{}{}", some.join(", "), if g.apps.len() > 3 { "…" } else { "" }) } else { g.name.clone() };
        }
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// Whether this is the Task Manager of Windows and ours is to open in its place.
    pub fn our_tasks(&self, id: &str) -> bool {
        use smooth_core::config::Tool;
        let is = |p: &str| p.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("taskmgr.exe"));
        self.cfg.tools.tasks_key && self.cfg.tools.on(Tool::Tasks) && (is(id) || self.app(id).is_some_and(|a| is(&a.target)))
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    pub fn group(&self, key: &str) -> Option<&smooth_core::groups::Group> {
        smooth_core::groups::find(&self.cfg.bar.groups, key)
    }
    /// What is in a group on this screen, in its own order.
    pub fn in_group(&self, key: &str, monitor: isize) -> Vec<Task> {
        let Some(g) = self.group(key) else { return vec![] };
        let all = self.singles_on(monitor);
        g.apps.iter().filter_map(|a| all.iter().find(|t| t.id == *a).cloned()).collect()
    }
    /// The app buttons of one screen. Several apps may share one.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        smooth_core::groups::fold(self.singles_on(monitor), &self.cfg.bar.groups)
    }
    fn singles_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    /// The newest window of the program that lies there.
    pub fn window_of(&self, exe: &str) -> Option<isize> {
        self.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(exe)).map(|w| w.hwnd)
    }
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Seconds until the next line.
    pub fn verse_left(&self) -> Option<f32> {
        match (&self.lyrics.now, &self.track) {
            (smooth_core::lyrics::Lyrics::Timed(l), Some(t)) => smooth_core::lyrics::until_next(l, t.now()).map(|s| s as f32),
            _ => None,
        }
    }
    /// The line that is being sung, if the pill is to show it.
    pub fn verse(&self) -> Option<&str> {
        let t = self.track.as_ref().filter(|t| t.playing)?;
        self.verses().map(|all| smooth_core::lyrics::verse(all, t.now()))
    }
    /// All lines of what plays or is paused, if the pill is to show them.
    pub fn verses(&self) -> Option<&[smooth_core::lyrics::Line]> {
        let t = self.track.as_ref().filter(|_| self.cfg.tools.lyrics && self.cfg.tools.lyrics_pill)?;
        match &self.lyrics.now {
            smooth_core::lyrics::Lyrics::Timed(all) if self.lyrics.song.0 == t.title && self.lyrics.song.1 == t.artist => Some(all),
            _ => None,
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now && !self.apart());
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.light_until.is_some_and(|t| t > now) {
            Pill::Light
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.kept.is_some() && !self.apart() {
            Pill::Toast
        } else if let Some((_, p)) = self.doing().next() {
            p
        } else if self.track.is_some() && self.stopped.is_none() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// Has the pill something to show that a message must not cover?
    pub fn busy(&self) -> bool {
        self.doing().next().is_some() || self.track.is_some() && self.stopped.is_none()
    }
    /// Does the message have a place of its own, next to the pill?
    pub fn apart(&self) -> bool {
        self.beside || self.telling() && (self.busy() || self.stacked())
    }
    /// Do messages end up as the icons of their apps? Whatever else there is to tell needs its words.
    fn stacked(&self) -> bool {
        self.cfg.alerts.icons && self.told().is_none_or(Toast::message)
    }
    /// Are they only icons now? A new one is there in full first.
    pub fn small(&self) -> bool {
        self.stacked() && self.news().is_none()
    }
    /// The apps with messages, the latest first, each with its latest message and how many there are.
    pub fn senders(&self) -> Vec<(Toast, usize)> {
        let counts = self.waiting();
        let mut out: Vec<(String, Toast, usize)> = vec![];
        let mut all = self.unread_of(None);
        if let Some(t) = self.told().filter(|t| t.message()) {
            // The one that came last may be anywhere in the list.
            if let Some(i) = all.iter().position(|x| x.note.id == t.note.id && x.note.aumid == t.note.aumid) {
                let t = all.remove(i);
                all.insert(0, t);
            }
        }
        for t in all {
            let app = self.sender(&t.note);
            if !out.iter().any(|o| o.0 == app) {
                let n = counts.get(&app).copied().unwrap_or(0);
                out.push((app, t, n));
            }
        }
        out.into_iter().map(|o| (o.1, o.2)).collect()
    }
    /// Is there a message to show, new or not?
    pub fn telling(&self) -> bool {
        self.news().is_some() || self.kept.is_some()
    }
    /// How many messages wait, if that is to be shown.
    pub fn count(&self) -> usize {
        if self.cfg.bar.counts {
            self.waiting().values().sum()
        } else {
            0
        }
    }
    /// Is there something next to the pill: a message, or only how many wait?
    pub fn aside(&self) -> bool {
        self.apart() || !self.telling() && (self.count() > 0 || self.cfg.alerts.icons && !self.unread_of(None).is_empty())
    }
    /// What is going on, the most important first.
    pub fn doing(&self) -> impl Iterator<Item = (Doing, Pill)> + '_ {
        (0..Doing::RANKS).filter_map(|n| match n {
            0 => self.call.is_some().then_some((Doing::Call, Pill::Call)),
            1 => self.timer.is_some().then_some((Doing::Timer, Pill::Timer)),
            2 => self.desk.watch.since.is_some().then_some((Doing::Watch, Pill::Watch)),
            3 => self.track.as_ref().is_some_and(|t| t.playing || self.held && self.stopped.is_none()).then_some((Doing::Media, Pill::Media)),
            4 => self.next_event().map(|(start, title)| (Doing::Next(start), Pill::Next(start, title.into()))),
            5 => (!self.downloads.is_empty()).then_some((Doing::Download, Pill::Download)),
            _ => (!self.busy_agents().is_empty()).then_some((Doing::Agents, Pill::Agents)),
        })
    }
    /// What has just come in.
    pub fn news(&self) -> Option<&Toast> {
        self.toast.as_ref().filter(|t| t.until > Instant::now())
    }
    /// The message in the pill: a new one, or the one that stays.
    pub fn told(&self) -> Option<&Toast> {
        self.news().or(self.kept.as_ref().map(|k| &k.toast)).or(self.toast.as_ref())
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        if let Some(g) = self.group(&t.id) {
            return self.tasks.iter().filter(|x| g.apps.contains(&x.id)).any(|x| self.alert(x));
        }
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let days = [self.today(), self.today().add(1)];
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).flat_map(|e| days.into_iter().filter_map(|d| Some((e.on(d)?, e.title.as_str()))));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Where to join something online that begins at this time.
    pub fn join(&self, start: i64, title: &str) -> Option<String> {
        let link = self.events.iter().find(|e| e.start == start && e.title == title).map(|e| e.link.clone());
        link.filter(|l| !l.is_empty()).or_else(|| smooth_core::meet::find(title))
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter_map(|(i, e)| e.on(day).map(|t| (t, t, e.title.clone(), crate::desk::about(e), Some(i)))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_message_does_not_cover_what_goes_on() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.cfg.alerts.icons = false;
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false });
        assert!(st.pill() == Pill::Timer && !st.apart());
        let note = os::notify::Note { id: 5, app: "Chat".into(), aumid: "chat".into(), title: "A".into(), body: "B".into(), earlier: vec![], unread: 0, at: 0, face: None, link: None, reply: None };
        let toast = Toast { note, until: Instant::now(), to: To::Sender, full: String::new() };
        st.kept = Some(Kept { toast: toast.clone() });
        // Both are there, whether the message is new or stays.
        assert!(st.pill() == Pill::Timer && st.apart() && st.news().is_none() && st.told() == Some(&toast));
        st.toast = Some(Toast { until: Instant::now() + Duration::from_secs(60), ..toast.clone() });
        assert!(st.pill() == Pill::Timer && st.apart());
        // With nothing else to show, the pill has room for it.
        st.timer = None;
        assert!(st.pill() == Pill::Toast && !st.apart());
        st.toast = None;
        assert!(st.pill() == Pill::Toast && !st.apart());
        st.kept = None;
        assert!(st.pill() == Pill::Idle && !st.apart());
        assert!(toast.message() && !Toast { note: os::notify::Note { app: smooth_core::APP.into(), aumid: String::new(), ..toast.note.clone() }, ..toast }.message());
    }
    #[test]
    fn only_the_icons_of_who_has_written() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let note =
            |id, from: &str| os::notify::Note { id, app: from.into(), aumid: from.into(), title: "A".into(), body: "B".into(), earlier: vec![], unread: 0, at: 0, face: None, link: None, reply: None };
        assert!(!st.apart() && !st.aside() && st.senders().is_empty());
        st.notes = vec![note(1, "chat"), note(2, "post"), note(3, "chat")];
        let toast = |n: &os::notify::Note, to| Toast { note: n.clone(), until: Instant::now() + Duration::from_secs(60), to, full: String::new() };
        let from = |st: &State| st.senders().iter().map(|s| (s.0.note.id, s.1)).collect::<Vec<_>>();
        assert_eq!((st.aside(), from(&st)), (true, vec![(1, 2), (2, 1)]));
        // The latest comes first, wherever it stands in the list, and the pill keeps what it has.
        st.toast = Some(toast(&st.notes[1], To::Sender));
        assert_eq!((st.pill() == Pill::Idle, st.apart(), from(&st)), (true, true, vec![(2, 1), (1, 2)]));
        // It is there with its words first, and then only as an icon like the others.
        assert!(!st.small());
        st.kept = Some(Kept { toast: st.toast.take().unwrap() });
        assert_eq!((st.small(), st.apart(), st.pill() == Pill::Idle, from(&st)), (true, true, true, vec![(2, 1), (1, 2)]));
        // An alarm has to be read.
        st.toast = Some(toast(&note(0, "clock"), To::Alarm));
        assert!(!st.small() && !st.apart() && st.pill() == Pill::Toast);
    }
    #[test]
    fn waiting_messages_are_counted_by_app() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let note = |id, from: &str, title: &str, earlier: usize, unread| os::notify::Note {
            id,
            app: from.into(),
            aumid: from.into(),
            title: title.into(),
            body: "B".into(),
            earlier: vec!["x".into(); earlier],
            unread,
            at: 0,
            face: None,
            link: None,
            reply: None,
        };
        // One chat with three, and another that says itself how many there are, twice.
        st.notes = vec![note(1, "chat", "Ada", 2, 0), note(2, "chat", "Bo", 0, 5), note(3, "chat", "Bo", 0, 5), note(4, "post", "Letter", 0, 0)];
        let n = st.waiting();
        assert_eq!((n.len(), n["chat"], n["post"]), (2, 8, 1));
        st.notes.clear();
        assert!(st.waiting().is_empty());
    }
    #[test]
    fn unread_messages_go_to_the_app_they_are_from() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let note =
            |id, from: &str| os::notify::Note { id, app: from.into(), aumid: from.into(), title: "A".into(), body: "B".into(), earlier: vec![], unread: 0, at: 0, face: None, link: None, reply: None };
        let toast = |n: &os::notify::Note, to| Toast { note: n.clone(), until: Instant::now(), to, full: String::new() };
        st.notes = vec![note(1, "chat"), note(2, "post"), note(3, "chat")];
        let ids = |st: &State, app| st.unread_of(app).iter().map(|t| t.note.id).collect::<Vec<_>>();
        assert_eq!((ids(&st, None), ids(&st, Some("chat")), ids(&st, Some("x"))), (vec![1, 2, 3], vec![1, 3], vec![]));
        // The one in the pill is not told twice, a letter is only there, and a word of our own is no message.
        st.kept = Some(Kept { toast: toast(&st.notes[0], To::Sender) });
        assert_eq!(ids(&st, None), [1, 2, 3]);
        st.kept = Some(Kept { toast: toast(&note(0, "mail"), To::Mail(7)) });
        assert_eq!(ids(&st, None), [0, 1, 2, 3]);
        let own = os::notify::Note { aumid: String::new(), app: smooth_core::APP.into(), ..note(0, "") };
        st.kept = Some(Kept { toast: toast(&own, To::Sender) });
        assert_eq!(ids(&st, None), [1, 2, 3]);
    }
    #[test]
    fn an_answer_can_be_looked_up_again() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let note =
            os::notify::Note { id: 4, app: "Chat".into(), aumid: "chat".into(), title: "Olek".into(), body: "Hi".into(), earlier: vec![], unread: 0, at: 0, face: None, link: None, reply: None };
        for n in 0..5 {
            st.hand(&note, format!("answer {n}"), n);
        }
        let texts = |st: &State, app| st.listed(app).iter().map(|t| t.note.body.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&st, Some("chat")), ["answer 4", "answer 3", "answer 2"]);
        assert!(texts(&st, Some("post")).is_empty());
        // It is nothing to be read: no dot, and not among the messages.
        assert!(st.unread_of(None).is_empty() && !st.handed[0].message());
        st.notes = vec![note];
        assert_eq!(texts(&st, None)[..2], ["Hi", "answer 4"]);
        st.handed[0].until = Instant::now();
        assert_eq!(texts(&st, None), ["Hi", "answer 3", "answer 2"]);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, link: String::new() }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent::new(title, start);
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false, link: String::new() }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
