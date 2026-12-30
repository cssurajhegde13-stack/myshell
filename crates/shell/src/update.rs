//! Updating. The new version is fetched, checked, unpacked and tried before anything is replaced. The old files, the
//! program and its library, stay next to the new ones, and that old program watches over the first seconds of the new
//! one: if it does not start, everything goes back to how it was.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, Version, LARGEST, REPO};
use smooth_core::store;
use smooth_platform::util::{sha256, thread};
use smooth_platform::{pane, web};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// For trying it out: a folder with `releases.json` and `MyShell.zip` that is asked instead of GitHub. Only a program that
/// was built with this variable has it, and none that is published was.
const PRETEND: Option<&str> = option_env!("MYSHELL_PRETEND");

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// What updating needs next to the program: a folder for the new files, and the ones before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// The library, and the one before.
fn library(exe: &Path) -> (PathBuf, PathBuf) {
    let f = exe.with_file_name(pane::FILE);
    let old = f.with_extension("old.dll");
    (f, old)
}
/// Once nobody needs them any more.
pub fn clean() {
    clean_beside(&exe());
}
pub fn clean_beside(exe: &Path) {
    clean_new(exe);
    for f in [old(exe), library(exe).1, exe.with_extension("bad"), library(exe).0.with_extension("bad")] {
        let _ = std::fs::remove_file(f);
    }
}
/// Only what was put there, in case somebody else has a folder of that name.
fn clean_new(exe: &Path) {
    let dir = new(exe);
    for f in [ZIP, PROGRAM, pane::FILE] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let _ = std::fs::remove_dir(dir);
}
const ZIP: &str = "MyShell.zip";
const PROGRAM: &str = "myshell.exe";

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        let text = match PRETEND {
            Some(dir) => std::fs::read_to_string(Path::new(dir).join("releases.json")).map_err(|_| ()),
            None => web::get(&format!("https://api.github.com/repos/{REPO}/releases?per_page=30")).map_err(|_| ()),
        };
        link.send(Msg::Release(match text {
            Ok(t) => release::read(&t, Version::own()).map_or(Answer::Nothing, Answer::Newest),
            Err(()) => Answer::Silence,
        }));
    });
}

/// Fetch it and put it in place. When that has worked, this program only has to end.
pub fn fetch(link: &Link, r: Release, trial: bool) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|b| replace(&exe(), &b, &r, trial));
        link.send(Msg::Updated(done));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / r.size.max(1)).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    let b = match PRETEND {
        Some(dir) => std::fs::read(Path::new(dir).join(ZIP)).map_err(|e| e.to_string())?,
        None => web::fetch(&r.url, LARGEST as usize, part).map_err(|e| e.message())?,
    };
    if b.len() as u64 != r.size || sha256(&b) != r.sum {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(b)
}

/// Take the program and its library out of the file, into the folder next to the program.
fn unpack(exe: &Path, bytes: &[u8]) -> std::io::Result<()> {
    clean_new(exe);
    let dir = new(exe);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(ZIP), bytes)?;
    // Windows brings a program for this. It is asked for these two files and nothing else.
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
    let mut c = Command::new(tar);
    c.current_dir(&dir).args(["-xf", ZIP, "--strip-components", "1"]).args([PROGRAM, pane::FILE].map(|f| format!("MyShell/{f}")));
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
    let ok = c.status()?.success();
    for f in [PROGRAM, pane::FILE] {
        // On the disk before the old ones go.
        std::fs::OpenOptions::new().write(true).open(dir.join(f))?.sync_all()?;
    }
    if ok {
        Ok(())
    } else {
        Err(std::io::ErrorKind::InvalidData.into())
    }
}

fn replace(exe: &Path, bytes: &[u8], r: &Release, trial: bool) -> Result<(), String> {
    let done = put(exe, bytes, r, trial);
    if done.is_err() {
        clean_new(exe);
    }
    done
}
fn put(exe: &Path, bytes: &[u8], r: &Release, trial: bool) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    let (lib, old_lib) = library(exe);
    // A folder that belongs to administrators, for example.
    let refused = |e: std::io::Error| format!("{} {e}", tr("Smooth cannot change its own file:"));
    unpack(exe, bytes).map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied { refused(e) } else { tr("What arrived is not what was published").into() })?;
    if says(&new.join(PROGRAM)).as_deref() != Some(&format!("{} {}", smooth_core::APP, r.version)) {
        return Err(tr("The new version does not start on this computer").into());
    }
    make_room(&old, Duration::from_secs(30));
    make_room(&old_lib, Duration::from_secs(5));
    // Windows lets a program that is running be renamed, but not overwritten.
    swap(exe, &new.join(PROGRAM), &old).map_err(refused)?;
    let back = |e: String| {
        take_back(exe, &old);
        e
    };
    swap(&lib, &new.join(pane::FILE), &old_lib).map_err(|e| back(refused(e)))?;
    let mut c = Command::new(&old);
    c.args(["--handover", &std::process::id().to_string(), &r.version.to_string()]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        take_back(&lib, &old_lib);
        back(e.to_string())
    })
}
/// `new` takes the place of `file`, which is kept as `old`. Either all of it happens or nothing.
fn swap(file: &Path, new: &Path, old: &Path) -> std::io::Result<()> {
    let had = file.exists();
    if had {
        std::fs::rename(file, old)?;
    }
    std::fs::rename(new, file).inspect_err(|_| {
        if had {
            let _ = std::fs::rename(old, file);
        }
    })
}
/// Undo that. Without an old one the new one stays: it is better than none.
fn take_back(file: &Path, old: &Path) {
    if !old.exists() {
        return;
    }
    // Something may still run from the new file, and Windows lets that be renamed but not deleted.
    let aside = file.with_extension("bad");
    let _ = std::fs::remove_file(&aside);
    if std::fs::rename(file, &aside).is_ok() && std::fs::rename(old, file).is_err() {
        let _ = std::fs::rename(&aside, file);
    }
    let _ = std::fs::remove_file(&aside);
}
/// Right after an update the program before it still watches over this one, and Windows keeps the file of whatever is running.
fn make_room(old: &Path, time: Duration) {
    let since = Instant::now();
    while std::fs::remove_file(old).is_err() && old.exists() && since.elapsed() < time {
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// What a program answers to `--version`, if it does so within a moment.
fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    // Whoever looks for viruses wants to see a new program first, and may take a while.
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// `Some(true)`: it has ended well. `None`: it is still running after that time.
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
    }
    let me = exe();
    // myshell.old.exe → myshell.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || Command::new(&exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    let (lib, old_lib) = library(&exe);
    take_back(&exe, &me);
    if !me.exists() {
        take_back(&lib, &old_lib);
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\myshell.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\myshell.new"));
        assert_eq!(library(exe).1, Path::new(r"C:\Some.folder\myshell_pane.old.dll"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
    #[test]
    fn nothing_that_is_published_pretends() {
        assert_eq!(PRETEND, None);
    }
    /// Two updates in a row: the second one waits for the watch of the first to end.
    #[test]
    fn waits_for_a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let old = std::env::temp_dir().join(format!("smooth-room-{}.exe", std::process::id()));
        std::fs::write(&old, "the one before").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&old).unwrap();
        make_room(&old, Duration::from_millis(100));
        assert!(old.exists());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        make_room(&old, Duration::from_secs(20));
        assert!(!old.exists());
        t.join().unwrap();
    }
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("myshell-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PROGRAM), "the old one").unwrap();
        std::fs::write(dir.join(pane::FILE), "its library").unwrap();
        dir
    }
    fn all(dir: &Path) -> Vec<(String, String)> {
        let read = |f: std::fs::DirEntry| (f.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(f.path()).unwrap());
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(read).collect();
        v.sort();
        v
    }
    /// Something that is not the program must leave the running one alone.
    #[test]
    fn a_wrong_file_changes_nothing() {
        let dir = folder("update");
        let before = all(&dir);
        let r = Release { version: Version(9, 9, 9), notes: Default::default(), versions: 1, url: String::new(), size: 0, sum: String::new(), page: String::new() };
        assert!(replace(&dir.join(PROGRAM), b"not a zip", &r, false).is_err());
        assert_eq!(all(&dir), before);
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Both files change together, and both come back.
    #[test]
    fn there_and_back() {
        let dir = folder("swap");
        let before = all(&dir);
        let exe = dir.join(PROGRAM);
        let (lib, old_lib) = library(&exe);
        for (f, old) in [(&exe, &old(&exe)), (&lib, &old_lib)] {
            let new = dir.join("new");
            std::fs::write(&new, "the new one").unwrap();
            swap(f, &new, old).unwrap();
            assert_eq!(std::fs::read_to_string(f).unwrap(), "the new one");
            assert!(swap(f, &dir.join("nothing"), &dir.join("x")).is_err());
            assert_eq!(std::fs::read_to_string(f).unwrap(), "the new one");
        }
        take_back(&exe, &old(&exe));
        take_back(&lib, &old_lib);
        assert_eq!(all(&dir), before);
        // There is nothing left to take back.
        take_back(&exe, &old(&exe));
        assert_eq!(all(&dir), before);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
