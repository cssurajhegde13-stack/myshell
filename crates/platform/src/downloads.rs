//! Notices downloads of browsers and of Steam. Sleeps until one begins, and looks once a second while it goes on.
use crate::util::take;
use crate::Post;
use smooth_core::downloads::{speeds, steam, unfinished, Item};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Event {
    pub now: Vec<Item>,
    /// A file that has just been finished.
    pub done: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub path: String,
    pub size: u64,
    pub at: i64,
}

/// Nothing is looked at while this is off.
pub static ON: AtomicBool = AtomicBool::new(false);

pub fn folder() -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok().map(take).filter(|p| !p.is_empty()).map(PathBuf::from) }
}
fn files(dir: &Path) -> Vec<(String, PathBuf, std::fs::Metadata)> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.filter_map(|e| Some((e.file_name().into_string().ok()?, e.path(), e.metadata().ok()?))).filter(|f| f.2.is_file()).collect()
}
/// What the folder says about itself is not up to date while a file grows, so each is asked.
fn size(p: &Path) -> u64 {
    std::fs::File::open(p).and_then(|f| f.metadata()).or_else(|_| p.metadata()).map_or(0, |m| m.len())
}
fn look(dir: &Path, games: &[PathBuf]) -> Vec<Item> {
    let mut out: Vec<Item> = files(dir).into_iter().filter_map(|(n, p, _)| Some(Item { name: unfinished(&n)?, have: size(&p), key: p.to_string_lossy().into_owned(), ..Default::default() })).collect();
    // One that has not been touched for long was given up.
    out.retain(|i| fresh(Path::new(&i.key), 120));
    for d in games {
        for (n, p, m) in files(d) {
            if n.starts_with("appmanifest_") && n.ends_with(".acf") && m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(600))) {
                out.extend(std::fs::read_to_string(p).ok().and_then(|t| steam(&t)));
            }
        }
    }
    out
}
fn fresh(p: &Path, secs: u64) -> bool {
    let at = std::fs::File::open(p).and_then(|f| f.metadata()).or_else(|_| p.metadata()).and_then(|m| m.modified());
    at.is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|d| d.as_secs() < secs))
}
/// The latest finished files.
pub fn recent(most: usize) -> Vec<Done> {
    let Some(dir) = folder() else { return vec![] };
    let secs = |m: &std::fs::Metadata| m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
    let mut all: Vec<Done> = files(&dir)
        .into_iter()
        .filter(|(n, ..)| unfinished(n).is_none() && !n.eq_ignore_ascii_case("desktop.ini"))
        .map(|(_, p, m)| Done { path: p.to_string_lossy().into_owned(), size: m.len(), at: secs(&m) })
        .collect();
    all.sort_by_key(|d| std::cmp::Reverse(d.at));
    all.truncate(most);
    all
}

fn notice(dir: &Path) -> Option<HANDLE> {
    unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE).ok() }
}

pub fn watch(post: Post<Event>) {
    crate::util::thread("downloads", move || {
        let Some(dir) = folder() else { return };
        watch_in(&dir, &crate::apps::steam_dirs(), &post, || false);
    });
}
fn watch_in(dir: &Path, games: &[PathBuf], post: &Post<Event>, stop: impl Fn() -> bool) {
    let signs: Vec<HANDLE> = std::iter::once(dir).chain(games.iter().map(PathBuf::as_path)).filter_map(notice).collect();
    if signs.is_empty() {
        return;
    }
    let mut was: Vec<Item> = vec![];
    let mut at = Instant::now();
    while !stop() {
        let mut now = if ON.load(Relaxed) { look(dir, games) } else { vec![] };
        speeds(&was, &mut now, at.elapsed().as_secs_f64());
        at = Instant::now();
        // Which of them have ended, and as what?
        let ended = was.iter().any(|w| !w.key.starts_with("steam:") && !Path::new(&w.key).exists());
        let done = if ended && ON.load(Relaxed) {
            let new = files(dir).into_iter().filter(|(n, p, _)| unfinished(n).is_none() && fresh(p, 90)).max_by_key(|f| f.2.modified().ok());
            new.map(|f| f.1.to_string_lossy().into_owned())
        } else {
            None
        };
        if now != was || done.is_some() {
            post(Event { now: now.clone(), done });
        }
        was = now;
        let r = unsafe { WaitForMultipleObjects(&signs, false, if was.is_empty() { INFINITE } else { 1000 }) };
        if r == WAIT_FAILED {
            break;
        }
        // Several changes come at once, and one look is enough for them.
        std::thread::sleep(Duration::from_millis(if was.is_empty() { 250 } else { 700 }));
        for s in &signs {
            unsafe {
                if WaitForSingleObject(*s, 0) == WAIT_OBJECT_0 || r.0.wrapping_sub(WAIT_OBJECT_0.0) < signs.len() as u32 {
                    let _ = FindNextChangeNotification(*s);
                }
            }
        }
    }
    for s in signs {
        unsafe {
            let _ = FindCloseChangeNotification(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc::channel, Arc};
    #[test]
    fn a_download_is_seen_and_its_end_too() {
        let dir = std::env::temp_dir().join(format!("myshell-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = channel();
        ON.store(true, Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        let (d, s) = (dir.clone(), stop.clone());
        let t = std::thread::spawn(move || {
            let post: Post<Event> = Arc::new(move |e| {
                let _ = tx.send(e);
            });
            watch_in(&d, &[], &post, || s.load(Relaxed))
        });
        std::thread::sleep(Duration::from_millis(200));
        let part = dir.join("film.mkv.crdownload");
        std::fs::write(&part, vec![0; 5000]).unwrap();
        let e = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((e.now.len(), e.now[0].name.as_str(), e.now[0].have), (1, "film.mkv", 5000));
        std::fs::rename(&part, dir.join("film.mkv")).unwrap();
        let e = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(5)).ok()).find(|e| e.done.is_some()).unwrap();
        assert!(e.now.is_empty() && e.done.unwrap().ends_with("film.mkv"));
        stop.store(true, Relaxed);
        std::fs::write(dir.join("wake"), "").unwrap();
        t.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
