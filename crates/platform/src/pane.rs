//! Glass for the windows of File Explorer. The work is done by a library inside of it (`crates/pane`); here it is
//! brought there and told what to do. Windows has a documented way for that, and nothing of Windows is changed on the disk.
use crate::{util, Post};
use smooth_core::folders;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const FILE: &str = "myshell_pane.dll";

/// The library lies next to the program.
pub fn file() -> Option<PathBuf> {
    let f = std::env::current_exe().ok()?.with_file_name(FILE);
    f.exists().then_some(f)
}
/// Explorer keeps the file open for as long as it runs, so it gets a copy, or MyShell could not be updated. The name
/// tells one version from the next.
fn copy(to: &Path) -> std::result::Result<PathBuf, String> {
    let from = file().ok_or_else(|| format!("{FILE} is missing"))?;
    let b = std::fs::read(from).map_err(|e| e.to_string())?;
    let sum = b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    let name = format!("pane-{sum:016x}.dll");
    let f = to.join(&name);
    if std::fs::read(&f).ok().as_ref() != Some(&b) {
        smooth_core::store::write_atomic(&f, &b).map_err(|e| e.to_string())?;
    }
    clean(to, Some(&name));
    Ok(f)
}
/// Copies that are not needed any more. Those that are still open stay until the next time.
pub fn clean(dir: &Path, but: Option<&str>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if n.starts_with("pane-") && n.ends_with(".dll") && Some(n.as_str()) != but {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

/// All folder windows that can be seen.
pub fn windows() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let mut n = [0u16; 32];
        let c = GetClassNameW(h, &mut n) as usize;
        if n.get(..c) == Some(w!("CabinetWClass").as_wide()) && IsWindowVisible(h).as_bool() {
            (*(l.0 as *mut Vec<isize>)).push(h.0 as isize);
        }
        TRUE
    }
    let mut v: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// Make a folder window glass (see `folders::look`), or an ordinary one again with 0.
pub fn set(dll: &Path, h: isize, look: usize) -> Result<()> {
    unsafe {
        let lib = LoadLibraryW(&HSTRING::from(dll.as_os_str()))?;
        let hook = GetProcAddress(lib, s!("pane_hook")).ok_or_else(Error::from_thread)?;
        let h = HWND(h as _);
        let thread = GetWindowThreadProcessId(h, None);
        if thread == 0 {
            return Err(Error::from_thread());
        }
        let hook = SetWindowsHookExW(
            WH_CALLWNDPROC,
            Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT>(hook)),
            Some(lib.into()),
            thread,
        )?;
        let ok = SendMessageTimeoutW(h, RegisterWindowMessageW(w!("MyShellPane")), WPARAM(look), LPARAM(0), SMTO_ABORTIFHUNG, 4000, None);
        let done = if ok.0 == 0 { Err(Error::from_thread()) } else { Ok(()) };
        let _ = UnhookWindowsHookEx(hook);
        done
    }
}

/// A Windhawk mod that works on folder windows as well. Two at once would paint over each other.
pub fn in_the_way() -> Option<String> {
    const MODS: &str = r"SOFTWARE\Windhawk\Engine\Mods";
    util::reg_keys(HKEY_LOCAL_MACHINE, MODS).into_iter().find(|m| {
        let at = format!(r"{MODS}\{m}");
        let get = |n: &str| util::reg_text(HKEY_LOCAL_MACHINE, &at, n).unwrap_or_default();
        let both = |a: &str, b: &str| format!("{}|{}", get(a), get(b));
        (m.contains("file-explorer-styler") || m.contains("translucent-windows"))
            && folders::works_on_explorer(util::reg_u32(HKEY_LOCAL_MACHINE, &at, "Disabled") == Some(1), &both("Include", "IncludeCustom"), &both("Exclude", "ExcludeCustom"))
    })
}

pub enum Event {
    /// An Explorer that had glass has ended, with this code and after this time.
    Ended(u32, Duration),
    /// This mod does the same.
    Taken(String),
    Failed(String),
}
enum Order {
    Look(usize),
    Gone(u32),
    Leave(Sender<()>),
}
/// Explorer may take its time to answer, so it is spoken to on a thread of its own, which sleeps in between.
pub struct Panes(Sender<Order>);
impl Panes {
    /// `dir`: where the copy of the library goes.
    pub fn new(dir: PathBuf, tell: Post<Event>) -> Panes {
        let (tx, rx) = channel();
        let me = tx.clone();
        util::thread("folders", move || {
            let mut w = Work { dir, dll: None, done: HashMap::new(), seen: HashSet::new(), told: false, me, tell };
            let mut next = None;
            while let Some(o) = next.take().or_else(|| rx.recv().ok()) {
                match o {
                    Order::Look(mut l) => {
                        // While a slider is being pulled only the newest tint matters.
                        while let Ok(o) = rx.try_recv() {
                            match o {
                                Order::Look(n) => l = n,
                                o => {
                                    next = Some(o);
                                    break;
                                }
                            }
                        }
                        w.look(l);
                    }
                    Order::Gone(p) => {
                        w.seen.remove(&p);
                        w.done.retain(|k, _| k.1 != p);
                    }
                    Order::Leave(done) => {
                        w.look(0);
                        let _ = done.send(());
                        return;
                    }
                }
            }
        });
        Panes(tx)
    }
    /// All folder windows should look like this, also those that are new since the last time.
    pub fn look(&self, look: usize) {
        let _ = self.0.send(Order::Look(look));
    }
    /// Give all windows their ordinary look, and wait for it, but not for long.
    pub fn leave(self) {
        let (tx, rx) = channel();
        let _ = self.0.send(Order::Leave(tx));
        let _ = rx.recv_timeout(Duration::from_secs(3));
    }
}
struct Work {
    dir: PathBuf,
    dll: Option<PathBuf>,
    /// What each window of each process was told, and how often that has failed since.
    done: HashMap<(isize, u32), (usize, u8)>,
    /// Processes whose end is being waited for.
    seen: HashSet<u32>,
    told: bool,
    me: Sender<Order>,
    tell: Post<Event>,
}
impl Work {
    fn look(&mut self, look: usize) {
        let all: Vec<(isize, u32)> = windows().into_iter().map(|h| (h, process(h))).filter(|w| w.1 != 0).collect();
        self.done.retain(|k, _| unsafe { IsWindow(Some(HWND(k.0 as _))).as_bool() });
        let todo: Vec<_> = if look == 0 {
            self.told = false;
            self.done.iter().filter(|(_, d)| d.0 != 0).map(|(k, _)| *k).collect()
        } else {
            all.into_iter().filter(|w| self.done.get(w).is_none_or(|d| d.0 != look && d.1 < 3)).collect()
        };
        if todo.is_empty() {
            return;
        }
        if look != 0 {
            if let Some(m) = in_the_way() {
                if !std::mem::replace(&mut self.told, true) {
                    (self.tell)(Event::Taken(m));
                }
                return;
            }
        }
        if self.dll.is_none() {
            match copy(&self.dir) {
                Ok(f) => self.dll = Some(f),
                Err(e) => {
                    if !std::mem::replace(&mut self.told, true) {
                        (self.tell)(Event::Failed(e));
                    }
                    return;
                }
            }
        }
        let Some(dll) = self.dll.clone() else { return };
        for w in todo {
            if look != 0 {
                self.watch(w.1);
            }
            let ok = set(&dll, w.0, look).is_ok();
            let d = self.done.entry(w).or_default();
            // One that did not answer in time may still have heard it, so it counts as glass when that is taken away.
            *d = if ok { (look, 0) } else { (d.0.max(1), d.1 + 1) };
        }
    }
    fn watch(&mut self, pid: u32) {
        if self.seen.contains(&pid) {
            return;
        }
        let Ok(p) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return };
        self.seen.insert(pid);
        let (p, me, tell, since) = (p.0 as isize, self.me.clone(), self.tell.clone(), Instant::now());
        util::thread("explorer", move || unsafe {
            let (p, mut code) = (HANDLE(p as _), 0);
            WaitForSingleObject(p, INFINITE);
            let _ = GetExitCodeProcess(p, &mut code);
            let _ = CloseHandle(p);
            let _ = me.send(Order::Gone(pid));
            tell(Event::Ended(code, since.elapsed()));
        });
    }
}
fn process(h: isize) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut p)) };
    p
}
