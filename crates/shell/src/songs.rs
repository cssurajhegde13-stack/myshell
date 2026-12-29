//! The words of songs: from this computer, or from lrclib.net.
use crate::jobs::{Link, Msg};
use smooth_core::lyrics::{choose, exact, searches, versions, Kept, Lyrics, Version};
use smooth_core::store;
use smooth_platform::util::{data_dir, thread};
use smooth_platform::web::{self, Trouble};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// So many songs are kept.
const MOST: usize = 500;

/// Who asks now. What an earlier song still wanted to know is of no use any more.
static TURN: AtomicU32 = AtomicU32::new(0);
/// lrclib.net wants one question at a time, and a moment between two. When the last one was over.
static LINE: Mutex<Option<Instant>> = Mutex::new(None);

struct Asker(u32);
impl Asker {
    fn over(&self) -> bool {
        TURN.load(SeqCst) != self.0
    }
    /// Sleeps, but not longer than somebody wants to know.
    fn rest(&self, time: Duration) {
        let end = Instant::now() + time;
        while !self.over() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    /// What it answers, `None` if it does not. Most answers come within seconds, but now and then one hangs. Then a new
    /// question is answered long before the old one.
    fn ask(&self, url: &str, song: &(String, String), long: f64) -> Option<Vec<Version>> {
        for wait in [6_000, 9_000, 25_000] {
            let mut line = LINE.lock().unwrap_or_else(|e| e.into_inner());
            self.rest(line.map_or(Duration::ZERO, |t| Duration::from_millis(400).saturating_sub(t.elapsed())));
            if self.over() {
                return None;
            }
            let answer = web::ask(url, wait);
            *line = Some(Instant::now());
            match answer {
                Ok(j) => return Some(versions(&j, &song.0, &song.1, long)),
                Err(Trouble::Missing) => return Some(vec![]),
                Err(Trouble::Busy(s)) if s > 60 => return None,
                Err(Trouble::Busy(s)) => {
                    // Not all at the same moment. Nobody else may ask either, so the line stays closed.
                    let more = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.subsec_millis()) as f32 / 1000.0 * 0.3;
                    std::thread::sleep(Duration::from_secs_f32(s as f32 * (1.0 + more)));
                }
                Err(Trouble::Silent) => {
                    drop(line);
                    self.rest(Duration::from_secs(1));
                }
            }
        }
        None
    }
}

/// First what is known from the last time. Then the one recording of this length, and all of them: somebody may have
/// written down when each word is sung.
pub fn look(link: &Link, song: (String, String), long: f64) {
    let me = Asker(TURN.fetch_add(1, SeqCst) + 1);
    let link = link.clone();
    thread("lyrics", move || {
        let dir = data_dir().join("lyrics");
        let path = dir.join(Kept::file(&song.0, &song.1));
        let mut kept = store::load::<Kept>(&path).of(&song.0, &song.1);
        let known = choose(&kept.versions, long) != Lyrics::Unknown;
        let done = known && kept.complete;
        if known {
            // The ones that were not heard for the longest time go first.
            let _ = std::fs::File::options().write(true).open(&path).and_then(|f| f.set_modified(SystemTime::now()));
            link.send(Msg::Lyrics(song.clone(), kept.versions.clone(), done.then_some(true)));
        }
        if done {
            return;
        }
        // Whoever looks for a song skips others.
        me.rest(Duration::from_millis(500));
        let mut all = vec![];
        let mut answered = true;
        if let Some(u) = exact(&song.0, &song.1, long).filter(|_| !known) {
            all = me.ask(&u, &song, long).unwrap_or_default();
            link.send(Msg::Lyrics(song.clone(), all.clone(), None));
        }
        if !all.iter().any(|v: &Version| v.by_word()) {
            for url in searches(&song.0, &song.1) {
                let Some(found) = me.ask(&url, &song, long) else {
                    answered = false;
                    break;
                };
                if !found.is_empty() {
                    link.send(Msg::Lyrics(song.clone(), found.clone(), None));
                    all.extend(found);
                    break;
                }
            }
        }
        if choose(&all, long) != Lyrics::Unknown {
            kept.add(&all, long, answered);
            let _ = serde_json::to_vec(&kept).map(|b| store::write_atomic(&path, &b));
            thin_out(&dir);
        }
        if !me.over() {
            link.send(Msg::Lyrics(song, vec![], Some(answered)));
        }
    });
}
fn thin_out(dir: &Path) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<_> = all.flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    if all.len() > MOST {
        all.sort();
        all[..all.len() - MOST].iter().for_each(|f| {
            let _ = std::fs::remove_file(&f.1);
        });
    }
}
