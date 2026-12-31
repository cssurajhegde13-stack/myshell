//! What typing in Start finds.
use crate::state::*;
use crate::ui::g;
use smooth_core::config::{Island, Tool};
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::smart::{self, Wish};
use smooth_core::{calc, quickadd, search, zones};

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score, text: String::new() }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = with_app(st, id).concat();
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = crate::views::start::pinned(st).iter().any(|p| p == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
pub fn file_hit(f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(
        &f.name,
        &dir,
        IconRef::File(f.path.clone()),
        if f.inside {
            "Text"
        } else if f.folder {
            tr("Folder")
        } else {
            tr("File")
        },
        Act::Url(f.path.clone()),
        if f.inside { 50 } else { 60 },
    );
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    if let Some(x) = calc::eval(q, smooth_platform::util::decimal_comma()) {
        let s = calc::show(x);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000));
    }
    if let Some((s, about)) = v.is_empty().then(|| crate::more::answer(st, q)).flatten() {
        v.push(hit(&s, if about.is_empty() { q } else { &about }, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.clone()), 1000));
    }
    let wish = smart::read(q);
    if v.is_empty() {
        v.extend(known(st, q, &wish));
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    // Ours is among the tools below.
    for a in st.apps.iter().filter(|a| !st.our_tasks(&a.id)) {
        if let Some(s) = search::score(q, &a.name) {
            // Something already open or pinned is more likely to be meant.
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            v.push(app_hit(st, &a.id, s + known));
        }
    }
    let commands: [(&'static str, char, Act); 17] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Copy text from the screen", g::TEXT, Act::ScreenWords),
        ("Stay awake", g::CUP, Act::Awake(st.awake.is_none().then_some(0))),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager of Windows", g::SPEED, Act::Url("taskmgr.exe".into())),
        ("Weather", g::SUN, Act::Open(What::Weather)),
        ("Bring back last apps", g::WINDOW, Act::Reopen),
        (crate::views::home::SWITCH, g::SWAP, Act::Switch),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() || matches!(act, Act::Reopen) && st.away.is_empty() || matches!(act, Act::Switch) && st.other_shell.is_none() {
            continue;
        }
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    for t in smooth_core::config::Tool::ALL.iter().copied().filter(|t| st.cfg.tools.on(*t)) {
        let name = crate::views::tools::name(t);
        if let Some(s) = search::score(q, name) {
            v.push(hit(name, smooth_core::APP, IconRef::Glyph(crate::views::tools::glyph(t)), tr("Command"), Act::Open(What::Tool(t)), s - 28));
        }
    }
    for (name, url, glyph) in PAGES {
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s - 45));
        }
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    if st.cfg.tools.on(Tool::Ask) && words.len() > 1 {
        let who = crate::more::asker(st.cfg.tools.asker);
        let first = wish == Wish::Question;
        v.push(hit(q, &format!("Ask {who}"), IconRef::Glyph(crate::views::tools::glyph(Tool::Ask)), who, Act::Do(Do::AskThis(q.into())), if first { 930 } else { 38 }));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), 40));
    sort(&mut v);
    v
}
pub fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
    // However much there is on this PC, the way on to the web stays in sight.
    let last = crate::views::start::ROWS - 1;
    let web = |h: &Hit| matches!(h.kind, ONLINE | WIKI) || matches!(&h.act, Act::Url(u) if u.starts_with("https:"));
    if v.len() > last + 1 && !v[..=last].iter().any(web) {
        if let Some(i) = v.iter().position(web) {
            v[last..=i].rotate_right(1);
        }
    }
}
const ONLINE: &str = "Online";
const WIKI: &str = "Wikipedia";

fn answer_hit(title: &str, sub: &str, glyph: char, kind: &'static str) -> Hit {
    hit(title, sub, IconRef::Glyph(glyph), kind, Act::Copy(title.into()), 1000)
}
fn time_hit(st: &State, place: &str, there: i64, kind: &'static str) -> Hit {
    let here = smooth_platform::util::to_local(crate::views::bar::utc(st));
    answer_hit(&st.clock(there.rem_euclid(86400) / 60), &format!("{place} · {}", zones::apart(here, there)), g::CLOCK, kind)
}
fn weather_hit(st: &State, place: &str, w: &smooth_core::feeds::Weather, kind: &'static str) -> Hit {
    let t = |x| crate::views::bar::degrees(st, x);
    let day = w.days.first().map(|d| format!(" · {} to {}", t(d.1), t(d.2))).unwrap_or_default();
    answer_hit(&format!("{} {}", t(w.temp), crate::views::widgets::sky_name(w.sky)), &format!("{place}, feels like {}{day}", t(w.feels)), g::SUN, kind)
}
/// What can be answered without asking anybody.
fn known(st: &State, q: &str, wish: &Wish) -> Option<Hit> {
    let now = crate::views::bar::utc(st);
    match wish {
        Wish::Sum(x) => {
            let (s, about) = crate::more::answer(st, x)?;
            Some(answer_hit(&s, if about.is_empty() { q } else { &about }, g::CALC, tr("Result")))
        }
        Wish::Time(p) if p.is_empty() => {
            let day = smooth_core::i18n::long_date(smooth_core::date::Date::of(st.now));
            Some(answer_hit(&st.clock(st.now.rem_euclid(86400) / 60), &day, g::CLOCK, tr("Result")))
        }
        Wish::Time(p) => {
            let city = zones::near(p)?;
            let there = smooth_platform::util::zone_time(zones::zone(city)?, now)?;
            Some(time_hit(st, city, there, tr("Result")))
        }
        Wish::Date => Some(answer_hit(&smooth_core::i18n::long_date(smooth_core::date::Date::of(st.now)), "Today", g::CLOCK, tr("Result"))),
        Wish::Weather(p) if p.is_empty() => {
            let town = st.cfg.weather.town.as_ref().map_or("Here", |t| t.name.as_str());
            Some(weather_hit(st, town, st.weather.as_ref()?, tr("Result")))
        }
        _ => None,
    }
}
/// Is this about nothing but the answer, so that files would only be in the way?
pub fn only_an_answer(st: &State, q: &str) -> bool {
    st.results.iter().any(|h| h.score >= 1000) || matches!(smart::read(q), Wish::Time(_) | Wish::Weather(_) | Wish::Sum(_) | Wish::Date)
}
/// What to ask the internet, if this PC has little to say to it.
pub fn beyond(st: &State, q: &str) -> Option<crate::jobs::Beyond> {
    use crate::jobs::Beyond;
    if !st.cfg.search.online || !smart::may_leave(q) || st.results.iter().any(|h| h.score >= 940) {
        return None;
    }
    let here = st.results.iter().filter(|h| h.score >= 60 && h.score < 900).count();
    match smart::read(q) {
        Wish::Time(p) if !p.is_empty() => Some(Beyond::Time(zones::near(&p).map_or(p, String::from))),
        Wish::Weather(p) if !p.is_empty() => Some(Beyond::Weather(zones::near(&p).map_or(p, String::from))),
        Wish::Question => Some(Beyond::Facts),
        Wish::Words if here < 3 => Some(Beyond::Facts),
        _ => None,
    }
}
pub fn beyond_hits(st: &State, found: &[crate::jobs::Learnt], question: bool) -> Vec<Hit> {
    use crate::jobs::Learnt;
    let of = |f: &Learnt| match f {
        Learnt::Time(town, there) => time_hit(st, town, *there, ONLINE),
        Learnt::Weather(town, w) => weather_hit(st, town, w, ONLINE),
        Learnt::Article(a) => {
            // After the way to ask, so that nothing slips under a finger that is about to press Enter.
            let mut h = hit(&a.title, &a.text, IconRef::Glyph(g::GLOBE), WIKI, Act::Url(a.url.clone()), if question { 920 } else { 45 });
            h.text = a.text.clone();
            h
        }
    };
    found.iter().map(of).collect()
}
/// The search field on the bar, if it is there.
pub fn on_bar(st: &State) -> bool {
    st.cfg.bar.order.contains(&Island::Search)
}
/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_)) || matches!(h.kind, ONLINE | WIKI)).cloned());
        sort(&mut v);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_task_manager_is_ours_unless_switched_off() {
        let mut st = state();
        st.apps.push(smooth_platform::apps::App { id: "Some.Name".into(), name: "Task Manager".into(), target: r"C:\Windows\System32\Taskmgr.exe".into(), ..Default::default() });
        let opens = |st: &State| results(st, "task manager").iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "Some.Name"));
        assert!(st.our_tasks("Some.Name") && st.our_tasks(r"C:\Windows\System32\Taskmgr.exe") && !st.our_tasks("taskmgr.exe.txt"));
        assert!(!opens(&st) && results(&st, "task manager").iter().any(|h| matches!(h.act, Act::Open(What::Tool(smooth_core::config::Tool::Tasks)))));
        st.cfg.tools.tasks_key = false;
        assert!(!st.our_tasks("Some.Name") && opens(&st));
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("таймер 10"), "Timer 10m");
        assert_eq!(first("таймер 1ч 30м"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn plain_questions_are_answered() {
        let st = state();
        let first = |q: &str| results(&st, q).swap_remove(0);
        assert_eq!(first("what is 2*2").title, "4");
        assert_eq!(first("how much is 15 percent of 200?").title, "30");
        assert_eq!(first("how many cm in 2 m").title, "200 cm");
        let h = first("what is the time in istambul");
        assert!(h.sub.starts_with("Istanbul · ") && h.title.contains(':') && matches!(h.act, Act::Copy(_)), "{} {}", h.title, h.sub);
        assert_eq!(first("what day is it?").sub, "Today");
        // Everything else can be asked with one key.
        assert!(matches!(first("why is the sky blue").act, Act::Do(Do::AskThis(_))));
        assert!(matches!(first("notepad").act, Act::Launch(_)));
    }
    #[test]
    fn the_internet_is_only_asked_when_it_helps() {
        use crate::jobs::Beyond;
        let mut st = state();
        let mut ask = |q: &str| {
            st.results = results(&st, q);
            beyond(&st, q)
        };
        assert!(ask("2*2").is_none() && ask("time in istambul").is_none() && ask("hunter2hunter2").is_none());
        assert!(matches!(ask("time in nashik"), Some(Beyond::Time(p)) if p == "nashik"));
        assert!(matches!(ask("weather in istambul"), Some(Beyond::Weather(p)) if p == "Istanbul"));
        assert!(matches!(ask("why is the sky blue"), Some(Beyond::Facts)));
        st.cfg.search.online = false;
        st.results = vec![];
        assert!(beyond(&st, "why is the sky blue").is_none());
    }
    #[test]
    fn the_web_stays_in_sight() {
        let file = |n: i32| hit(&format!("{n}.txt"), "", IconRef::File(n.to_string()), "File", Act::Url("C:\\x".into()), 60);
        let mut v: Vec<Hit> = (0..9).map(file).collect();
        v.push(hit("q", "", IconRef::Glyph(g::GLOBE), "Web", Act::Url("https://x".into()), 40));
        sort(&mut v);
        assert_eq!((v.len(), v[crate::views::start::ROWS - 1].title.as_str()), (10, "q"));
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit(&smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false, inside: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
