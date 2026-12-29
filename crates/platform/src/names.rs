//! The names of all files and folders on the disks of this PC. Windows only keeps an index of the user's own
//! folders. This list is made when somebody searches, and dropped when it has not been used for a while.
use crate::files::Hit;
use std::collections::BinaryHeap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

struct Item {
    at: u32,
    len: u16,
    parent: u32,
    folder: bool,
}
pub struct Names {
    text: String,
    items: Vec<Item>,
    pub made: Instant,
}
/// More than this no PC of a person has, and the list has to stay small.
const MOST: usize = 3_000_000;
const NONE: u32 = u32::MAX;

/// What nobody means who looks for a file: Windows itself, and what programs keep and fetch for themselves.
fn of_no_use(name: &str, top: bool) -> bool {
    let is = |n: &str| name.eq_ignore_ascii_case(n);
    top && (is("Windows") || is("Windows.old") || is("System Volume Information") || is("Recovery") || is("ProgramData"))
        || name.starts_with('$')
        || is("AppData")
        || is("node_modules")
        || is(".git")
        || is("WindowsApps")
}

impl Names {
    /// Goes through all disks. Takes some seconds, so not for the interface's thread.
    pub fn gather() -> Names {
        Names::of(crate::stats::fixed().into_iter().map(|d| PathBuf::from(format!("{d}:\\"))).collect())
    }
    pub fn of(roots: Vec<PathBuf>) -> Names {
        let mut n = Names { text: String::new(), items: vec![], made: Instant::now() };
        let mut todo: Vec<Dir> = vec![];
        for r in roots {
            let i = n.add(&r.to_string_lossy(), NONE, true);
            todo.push((r, i, true));
        }
        // Most of the time goes by waiting for the disk, so a few look at once.
        let all = Mutex::new(Work { names: n, todo, busy: 0 });
        let more = Condvar::new();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    crate::util::calm();
                    look(&all, &more)
                });
            }
        });
        all.into_inner().unwrap_or_else(|e| e.into_inner()).names.done()
    }
    fn add(&mut self, name: &str, parent: u32, folder: bool) -> u32 {
        let len = name.len().min(u16::MAX as usize) as u16;
        self.items.push(Item { at: self.text.len() as u32, len, parent, folder });
        self.text.push_str(name);
        self.items.len() as u32 - 1
    }
    fn done(mut self) -> Names {
        self.text.shrink_to_fit();
        self.items.shrink_to_fit();
        self.made = Instant::now();
        self
    }
    pub fn count(&self) -> usize {
        self.items.len()
    }
    fn name(&self, i: &Item) -> &str {
        &self.text[i.at as usize..i.at as usize + i.len as usize]
    }
    fn path(&self, i: usize) -> String {
        let mut parts = vec![];
        let mut at = i as u32;
        while at != NONE {
            let x = &self.items[at as usize];
            parts.push(self.name(x));
            at = x.parent;
        }
        parts.iter().rev().collect::<PathBuf>().to_string_lossy().into_owned()
    }
    /// The best of those whose name has every word in it.
    pub fn find(&self, query: &str, most: usize) -> Vec<Hit> {
        let whole = query.trim().to_lowercase();
        let words: Vec<&str> = whole.split_whitespace().collect();
        if words.is_empty() || most == 0 {
            return vec![];
        }
        // The worst of the best is on top, to be thrown out first.
        let mut best: BinaryHeap<std::cmp::Reverse<(u32, std::cmp::Reverse<u16>, usize)>> = BinaryHeap::new();
        for (i, x) in self.items.iter().enumerate().filter(|x| x.1.parent != NONE) {
            let Some(s) = rate(self.name(x), &whole, &words) else { continue };
            best.push(std::cmp::Reverse((s + x.folder as u32, std::cmp::Reverse(x.len), i)));
            if best.len() > most {
                best.pop();
            }
        }
        let mut v: Vec<_> = best.into_iter().map(|b| b.0).collect();
        v.sort_by(|a, b| b.cmp(a));
        let hits = v.into_iter().map(|(_, _, i)| Hit { name: self.name(&self.items[i]).into(), path: self.path(i), folder: self.items[i].folder, inside: false });
        // It may have been deleted since the list was made.
        hits.filter(|h| Path::new(&h.path).exists()).collect()
    }
}

/// A folder to look into, its place in the list, and whether it is a whole disk.
type Dir = (PathBuf, u32, bool);
struct Work {
    names: Names,
    todo: Vec<Dir>,
    /// How many are looking into a folder now, and may come back with more.
    busy: usize,
}
fn look(all: &Mutex<Work>, more: &Condvar) {
    let mut w = all.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let Some((dir, parent, top)) = w.todo.pop() else {
            if w.busy == 0 {
                return more.notify_all();
            }
            w = more.wait(w).unwrap_or_else(|e| e.into_inner());
            continue;
        };
        w.busy += 1;
        drop(w);
        // What the entries are comes with the list, no file is touched.
        let list = std::fs::read_dir(&dir).into_iter().flatten().flatten();
        let mut list: Vec<_> = list.filter_map(|e| Some((e.file_name().into_string().ok()?, e.file_type().ok()?))).collect();
        // Programs mark folders like this that can be made again at any time.
        if list.iter().any(|e| e.0 == "CACHEDIR.TAG") {
            list.clear();
        }
        list.retain(|(name, kind)| !kind.is_dir() || !of_no_use(name, top));
        w = all.lock().unwrap_or_else(|e| e.into_inner());
        w.busy -= 1;
        for (name, kind) in list {
            if w.names.items.len() >= MOST {
                w.todo.clear();
                break;
            }
            let i = w.names.add(&name, parent, kind.is_dir());
            // Links lead to what is somewhere else already, or in circles.
            if kind.is_dir() && !kind.is_symlink() {
                w.todo.push((dir.join(&name), i, false));
            }
        }
        more.notify_all();
    }
}

/// How well a name fits: all of it, its beginning, the beginning of a word, or anywhere.
fn rate(name: &str, whole: &str, words: &[&str]) -> Option<u32> {
    if !words.iter().all(|w| within(name, w).is_some()) {
        return None;
    }
    let stem = name.rsplit_once('.').map_or(name, |n| n.0);
    let same = |a: &str| a.len() == whole.len() && within(a, whole) == Some(0);
    Some(match within(name, words[0]) {
        _ if same(name) || same(stem) => 40,
        Some(0) => 30,
        Some(at) if name.is_char_boundary(at) && name[..at].ends_with(|c: char| !c.is_alphanumeric()) => 20,
        _ => 10,
    })
}
/// Where `word`, in small letters, is in `name`. There are a great many names, so nothing is copied for the usual ones.
fn within(name: &str, word: &str) -> Option<usize> {
    if !name.is_ascii() {
        return name.to_lowercase().find(word);
    }
    let (n, w) = (name.as_bytes(), word.as_bytes());
    if w.is_empty() || n.len() < w.len() {
        return None;
    }
    (0..=n.len() - w.len()).find(|i| n[*i].to_ascii_lowercase() == w[0] && n[*i..*i + w.len()].eq_ignore_ascii_case(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_by_name_and_leaves_out_what_programs_keep() {
        let dir = std::env::temp_dir().join(format!("myshell-names-{}", std::process::id()));
        for d in ["Work/Bills", "node_modules/bill", "made", "AppData"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["Work/Bills/March bill.pdf", "Work/billing.txt", "Work/ŻÓŁTY bill.txt", "node_modules/bill/bill.js", "made/CACHEDIR.TAG", "made/bill.o", "AppData/bill.db", "Work/unbilled.txt"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let n = Names::of(vec![dir.clone()]);
        let find = |q: &str| n.find(q, 10).into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert_eq!(find("BILL"), ["Bills", "billing.txt", "March bill.pdf", "ŻÓŁTY bill.txt", "unbilled.txt"]);
        assert_eq!((find("bill march"), find("żółty"), find("nothing"), find(" ")), (vec!["March bill.pdf".to_string()], vec!["ŻÓŁTY bill.txt".to_string()], vec![], vec![]));
        let hit = &n.find("march", 1)[0];
        assert_eq!((Path::new(&hit.path), hit.folder), (dir.join("Work").join("Bills").join("March bill.pdf").as_path(), false));
        std::fs::remove_file(&hit.path).unwrap();
        assert!(n.find("march", 1).is_empty(), "what is gone is not shown");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// The disks of this PC. Says only how many and how long.
    #[test]
    #[ignore]
    fn all_of_this_pc() {
        let t = Instant::now();
        let n = Names::gather();
        println!("{} names, {} MB, made in {:?}", n.count(), (n.text.len() + n.items.len() * size_of::<Item>()) >> 20, t.elapsed());
        let t = Instant::now();
        println!("{} found in {:?}", n.find("report", 8).len(), t.elapsed());
        let t = Instant::now();
        println!("inside: {:?} in {:?}", crate::files::inside("report", 8).map(|v| v.len()), t.elapsed());
    }
}
