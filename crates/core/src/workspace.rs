//! The apps that were open and where their windows stood, and bringing them back after the next sign-in.
//!
//! Only which app it was and its place are kept: no titles, no files, nothing of what was inside.
use serde::{Deserialize, Serialize};

/// Left, top, right and bottom, on the desktop.
pub type Place = [i32; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Normal,
    Maximized,
    Minimized,
}

/// One window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub app: String,
    pub place: Place,
    pub shape: Shape,
}

/// Kept in `session.json`. Windows are front to back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Which sign-in `now` belongs to.
    pub id: i64,
    pub now: Vec<Spot>,
    /// What was open when the one before it ended.
    pub last: Vec<Spot>,
}
impl Session {
    /// Called at every start. `true` when the user has signed in since, so that there may be something to bring back.
    pub fn begin(&mut self, id: i64) -> bool {
        if self.id == id {
            return false;
        }
        self.id = id;
        let was = std::mem::take(&mut self.now);
        // A computer that restarts twice in a row, as after an update, has had nothing open in between.
        if !was.is_empty() {
            self.last = was;
        }
        true
    }
    /// The windows of apps that are not open. One that is open already is the user's business.
    pub fn missing<'a>(&'a self, open: impl Fn(&str) -> bool + 'a) -> impl Iterator<Item = &'a Spot> {
        self.last.iter().filter(move |s| !open(&s.app))
    }
}

/// Whether an app is one to start again without being asked for it by name. `listed`: it is in the list of apps.
pub fn returns(id: &str, exe: &str, listed: bool) -> bool {
    let exe = exe.to_lowercase();
    // Nobody wants a game to start by itself, nor the installer that was open.
    if id.starts_with("steam:") || exe.contains("\\steamapps\\") || exe.contains("\\temp\\") {
        return false;
    }
    // Packaged programs cannot be started by their path.
    listed || id.contains(":\\") && !id.to_lowercase().contains("\\windowsapps\\")
}

/// Bringing apps back, one after the other. Each new window of one of them gets the next place that is waiting.
#[derive(Debug, Default)]
pub struct Reopening {
    /// Windows that were there before, which stay where they are.
    known: Vec<isize>,
    waiting: Vec<Spot>,
    placed: Vec<(isize, Spot)>,
    /// To be started, the next one last.
    start: Vec<String>,
}
impl Reopening {
    pub fn new(spots: Vec<Spot>, known: Vec<isize>) -> Reopening {
        let mut start: Vec<String> = vec![];
        for s in &spots {
            if !start.contains(&s.app) {
                start.push(s.app.clone());
            }
        }
        // What was in front is started last, so that it ends up there again.
        Reopening { known, waiting: spots, placed: vec![], start }
    }
    pub fn start_next(&mut self) -> Option<String> {
        self.start.pop()
    }
    /// The windows there are now, with their apps. Returns those that have just come, and where they belong.
    pub fn seen(&mut self, windows: &[(isize, &str)]) -> Vec<(isize, Spot)> {
        // What was taken for the window may have been the picture a program shows while it starts.
        let (stay, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.placed).into_iter().partition(|(h, _)| windows.iter().any(|w| w.0 == *h));
        self.placed = stay;
        self.waiting.splice(0..0, gone.into_iter().map(|(_, s)| s));
        let mut out = vec![];
        for (h, app) in windows {
            if self.known.contains(h) || self.placed.iter().any(|p| p.0 == *h) {
                continue;
            }
            if let Some(i) = self.waiting.iter().position(|s| s.app == *app) {
                let s = self.waiting.remove(i);
                self.placed.push((*h, s.clone()));
                out.push((*h, s));
            }
        }
        out
    }
}

/// The place moved into this area, and made smaller if it has to be. For when the screen it was on is gone.
pub fn fit([l, t, r, b]: Place, [al, at, ar, ab]: Place) -> Place {
    let (w, h) = ((r - l).clamp(1, (ar - al).max(1)), (b - t).clamp(1, (ab - at).max(1)));
    let (x, y) = (l.clamp(al, (ar - w).max(al)), t.clamp(at, (ab - h).max(at)));
    [x, y, x + w, y + h]
}

/// "Word", "Word and Excel", "Word, Excel and 3 more".
pub fn names(apps: &[String]) -> String {
    match apps {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(app: &str, x: i32) -> Spot {
        Spot { app: app.into(), place: [x, 0, x + 100, 100], shape: Shape::Normal }
    }

    #[test]
    fn a_new_sign_in_keeps_what_was_open() {
        let mut s = Session::default();
        assert!(s.begin(1));
        s.now = vec![spot("a", 0)];
        // The program was only restarted.
        assert!(!s.begin(1));
        assert_eq!((s.now.len(), s.last.len()), (1, 0));
        assert!(s.begin(2));
        assert_eq!((s.now.len(), &s.last), (0, &vec![spot("a", 0)]));
        // Nothing was open in between, so the older set is not lost.
        assert!(s.begin(3));
        assert_eq!(s.last, [spot("a", 0)]);
    }
    #[test]
    fn open_apps_are_left_alone() {
        let s = Session { last: vec![spot("a", 0), spot("b", 1), spot("a", 2)], ..Default::default() };
        assert_eq!(s.missing(|app| app == "a").collect::<Vec<_>>(), [&spot("b", 1)]);
    }
    #[test]
    fn survives_the_disk() {
        let s = Session { id: 7, now: vec![Spot { shape: Shape::Maximized, ..spot("a", 0) }], last: vec![] };
        let t = serde_json::to_string(&s).unwrap();
        assert!(t.contains("\"maximized\""));
        assert_eq!(serde_json::from_str::<Session>(&t).unwrap(), s);
        assert_eq!(serde_json::from_str::<Session>("{}").unwrap(), Session::default());
    }
    #[test]
    fn what_comes_back() {
        assert!(returns("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", true));
        assert!(returns(r"D:\tool.exe", r"D:\tool.exe", false));
        assert!(!returns("steam://rungameid/10", "", true));
        assert!(!returns("Game", r"D:\SteamLibrary\steamapps\common\Game\game.exe", true));
        assert!(!returns(r"C:\Users\a\AppData\Local\Temp\setup.exe", r"C:\Users\a\AppData\Local\Temp\setup.exe", false));
        assert!(!returns(r"C:\Program Files\WindowsApps\X_1\x.exe", r"C:\Program Files\WindowsApps\X_1\x.exe", false));
        assert!(!returns("Some.Id", "", false));
    }
    #[test]
    fn the_front_one_starts_last_and_each_once() {
        let mut r = Reopening::new(vec![spot("front", 0), spot("mid", 1), spot("front", 2)], vec![]);
        assert_eq!([r.start_next(), r.start_next(), r.start_next()], [Some("mid".into()), Some("front".into()), None]);
    }
    #[test]
    fn windows_find_their_places() {
        let mut r = Reopening::new(vec![spot("a", 1), spot("a", 2), spot("b", 3)], vec![10]);
        // One that was there before, and an app that is not expected.
        assert!(r.seen(&[(10, "a"), (11, "x")]).is_empty());
        assert_eq!(r.seen(&[(12, "a"), (10, "a")]), [(12, spot("a", 1))]);
        // Told once only.
        assert!(r.seen(&[(12, "a"), (10, "a")]).is_empty());
        // The first was a splash screen: the real window gets its place.
        assert_eq!(r.seen(&[(13, "a"), (10, "a")]), [(13, spot("a", 1))]);
        assert_eq!(r.seen(&[(14, "a"), (13, "a"), (15, "b")]), [(14, spot("a", 2)), (15, spot("b", 3))]);
        assert!(r.seen(&[(16, "a"), (14, "a"), (13, "a"), (15, "b")]).is_empty());
    }
    #[test]
    fn a_screen_that_is_gone() {
        let screen = [0, 0, 1920, 1032];
        assert_eq!(fit([2000, 100, 2800, 700], screen), [1120, 100, 1920, 700]);
        assert_eq!(fit([-900, -500, -100, 100], screen), [0, 0, 800, 600]);
        assert_eq!(fit([3000, 0, 6840, 2160], screen), screen);
        assert_eq!(fit([10, 10, 5, 5], screen), [10, 10, 11, 11]);
    }
    #[test]
    fn the_names() {
        let n = |v: &[&str]| names(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!([n(&[]), n(&["A"]), n(&["A", "B"]), n(&["A", "B", "C", "D"])], ["", "A", "A and B", "A, B and 2 more"].map(String::from));
    }
}
