//! Glass for the windows of File Explorer. The work is done by a library inside of it (`crates/pane`); here it is
//! brought there and told what to do. Windows has a documented way for that, and nothing of Windows is changed on the disk.
use crate::{rooms, util, Post};
use smooth_core::folders;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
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

/// The window with the icons of the desktop. With some wallpapers it is not the one that is called the desktop.
pub fn desktop() -> Option<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_err() {
            return TRUE;
        }
        *(l.0 as *mut isize) = h.0 as isize;
        FALSE
    }
    let mut found = 0isize;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize));
    }
    (found != 0).then_some(found)
}
/// What to do with a menu that was sent here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Close,
    /// Do what this entry says.
    Do(u32),
    /// Send the entries of the menu behind one.
    Under(u64),
    /// Let Explorer show its own.
    Yours,
}
/// Tell the window `view` a menu came from.
pub fn answer(view: isize, turn: u32, a: Answer) {
    let (what, v) = match a {
        Answer::Close => (0usize, 0),
        Answer::Do(id) => (1, id as isize),
        Answer::Under(m) => (2, m as isize),
        Answer::Yours => (3, 0),
    };
    unsafe {
        if matches!(a, Answer::Do(_) | Answer::Yours) {
            // What opens now should come to the front.
            let _ = AllowSetForegroundWindow(process(view));
        }
        let _ = PostMessageW(Some(HWND(view as _)), RegisterWindowMessageW(w!("MyShellMenu")), WPARAM(turn as usize | what << 32), LPARAM(v));
    }
}
/// Whether a menu can come from this window, which is so for all parts of a folder window and of the desktop, and whether
/// it is the desktop.
pub fn a_view(h: isize) -> Option<bool> {
    unsafe {
        let class = |h: HWND| {
            let mut n = [0u16; 40];
            let c = GetClassNameW(h, &mut n) as usize;
            String::from_utf16_lossy(&n[..c])
        };
        match class(GetAncestor(HWND(h as _), GA_ROOT)).as_str() {
            "Progman" | "WorkerW" => Some(true),
            "CabinetWClass" => Some(false),
            _ => None,
        }
    }
}
/// Give the keyboard back to the window a menu came from.
pub fn back_to(view: isize) {
    util::foreground(unsafe { GetAncestor(HWND(view as _), GA_ROOT) });
}

/// Make a folder window glass (see `folders::look`), or an ordinary one again with 0.
pub fn set(dll: &Path, h: isize, look: usize) -> Result<()> {
    order(dll, h, w!("MyShellPane"), look)
}
/// Right-clicks in this window are shown by the window `to`, or by Explorer again with 0.
pub fn menus(dll: &Path, h: isize, to: isize) -> Result<()> {
    order(dll, h, w!("MyShellMenus"), to as usize)
}
fn order(dll: &Path, h: isize, what: PCWSTR, v: usize) -> Result<()> {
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
        let ok = SendMessageTimeoutW(h, RegisterWindowMessageW(what), WPARAM(v), LPARAM(0), SMTO_ABORTIFHUNG, 4000, None);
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

/// The programs whose end is waited for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Explorer,
    Settings,
    Apps,
}
pub enum Event {
    /// An Explorer that had glass has ended, with this code and after this time.
    Ended(u32, Duration),
    /// The Settings of Windows, or another program of it, which had been dressed, have ended.
    RoomsEnded(Who, u32, Duration),
    /// This mod does the same.
    Taken(String),
    Failed(String),
}
enum Order {
    Look(usize),
    Menus(isize),
    /// The Settings of Windows are to look like MyShell when they open.
    Rooms,
    Room(u32),
    /// Notepad, Paint and the like as well.
    Notes,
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
            let mut w = Work {
                dir,
                dll: None,
                done: HashMap::new(),
                asked: HashMap::new(),
                seen: HashSet::new(),
                rooms: HashSet::new(),
                notes: HashMap::new(),
                looking: Default::default(),
                told: false,
                me,
                tell,
            };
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
                    Order::Menus(to) => w.menus(to),
                    Order::Rooms => w.rooms(),
                    Order::Room(p) => w.room(p),
                    Order::Notes => w.notes(),
                    Order::Gone(p) => {
                        w.rooms.remove(&p);
                        w.notes.retain(|k, _| k.1 != p);
                        w.seen.remove(&p);
                        w.done.retain(|k, _| k.1 != p);
                        w.asked.retain(|k, _| k.1 != p);
                    }
                    Order::Leave(done) => {
                        w.menus(0);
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
    /// Right-clicks on the desktop and in all folder windows are sent to the window `to`, or are left to Explorer with 0.
    pub fn menus(&self, to: isize) {
        let _ = self.0.send(Order::Menus(to));
    }
    /// Dress the Settings of Windows, if they are open.
    pub fn rooms(&self) {
        let _ = self.0.send(Order::Rooms);
    }
    /// Dress all windows of Notepad, Paint and the like.
    pub fn notes(&self) {
        let _ = self.0.send(Order::Notes);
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
    /// The same about their menus: who shows them.
    asked: HashMap<(isize, u32), (isize, u8)>,
    /// Processes whose end is being waited for.
    seen: HashSet<u32>,
    /// The Settings that were asked to load the library, by their processes.
    rooms: HashSet<u32>,
    /// Windows of Notepad and the like, and how often they were asked in vain; more than enough once they have answered.
    notes: HashMap<(isize, u32), u8>,
    /// Whether somebody waits for the inside of a frame.
    looking: Arc<AtomicBool>,
    told: bool,
    me: Sender<Order>,
    tell: Post<Event>,
}
impl Work {
    fn look(&mut self, look: usize) {
        // The desktop only passes it on to the folders that are opened from it.
        let all: Vec<(isize, u32)> = desktop().into_iter().chain(windows()).map(|h| (h, process(h))).filter(|w| w.1 != 0).collect();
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
        let Some(dll) = self.library() else { return };
        for w in todo {
            if look != 0 {
                self.watch(w.1, Who::Explorer);
            }
            let ok = set(&dll, w.0, look).is_ok();
            let d = self.done.entry(w).or_default();
            // One that did not answer in time may still have heard it, so it counts as glass when that is taken away.
            *d = if ok { (look, 0) } else { (d.0.max(1), d.1 + 1) };
        }
    }
    fn library(&mut self) -> Option<PathBuf> {
        if self.dll.is_none() {
            match copy(&self.dir) {
                Ok(f) => self.dll = Some(f),
                Err(e) => {
                    if !std::mem::replace(&mut self.told, true) {
                        (self.tell)(Event::Failed(e));
                    }
                }
            }
        }
        self.dll.clone()
    }
    fn menus(&mut self, to: isize) {
        self.asked.retain(|k, _| unsafe { IsWindow(Some(HWND(k.0 as _))).as_bool() });
        let todo: Vec<_> = if to == 0 {
            self.asked.iter().filter(|(_, d)| d.0 != 0).map(|(k, _)| *k).collect()
        } else {
            let all = windows().into_iter().chain(desktop()).map(|h| (h, process(h))).filter(|w| w.1 != 0);
            all.filter(|w| self.asked.get(w).is_none_or(|d| d.0 != to && d.1 < 3)).collect()
        };
        if todo.is_empty() {
            return;
        }
        let Some(dll) = self.library() else { return };
        for w in todo {
            if to != 0 {
                self.watch(w.1, Who::Explorer);
            }
            let ok = menus(&dll, w.0, to).is_ok();
            let d = self.asked.entry(w).or_default();
            *d = if ok { (to, 0) } else { (d.0, d.1 + 1) };
        }
    }
    fn rooms(&mut self) {
        let (all, empty) = rooms::framed();
        all.iter().for_each(|p| self.room(*p));
        // The frame comes first and is empty for a moment. That is the time to start, or their old look would be seen.
        // Frames of other programs may stay empty, so nobody else has to wait for that.
        if !empty || self.looking.swap(true, Relaxed) {
            return;
        }
        let (looking, me) = (self.looking.clone(), self.me.clone());
        util::thread("frames", move || {
            for _ in 0..12 {
                let now = rooms::running();
                now.iter().for_each(|p| drop(me.send(Order::Room(*p))));
                if !now.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(60));
            }
            looking.store(false, Relaxed);
        });
    }
    fn room(&mut self, pid: u32) {
        if self.rooms.contains(&pid) || !rooms::is(pid) {
            return;
        }
        let Some(dll) = self.library() else { return };
        self.rooms.insert(pid);
        self.watch(pid, Who::Settings);
        util::thread("rooms", move || drop(rooms::dress(pid, &dll)));
    }
    fn notes(&mut self) {
        self.notes.retain(|k, _| unsafe { IsWindow(Some(HWND(k.0 as _))).as_bool() });
        let todo: Vec<_> =
            rooms::apps().into_iter().chain(if util::dark_apps() { rooms::olds() } else { vec![] }).map(|h| (h, process(h))).filter(|w| w.1 != 0 && self.notes.get(w).is_none_or(|n| *n < 3)).collect();
        if todo.is_empty() {
            return;
        }
        let Some(dll) = self.library() else { return };
        for w in todo {
            let explorer = util::process_path(w.1).is_some_and(|p| util::file_stem(&p).eq_ignore_ascii_case("explorer"));
            self.watch(w.1, if explorer { Who::Explorer } else { Who::Apps });
            let ok = order(&dll, w.0, w!("MyShellRoom"), 1).is_ok();
            *self.notes.entry(w).or_default() += if ok { 100 } else { 1 };
        }
    }
    fn watch(&mut self, pid: u32, who: Who) {
        if self.seen.contains(&pid) {
            return;
        }
        let Ok(p) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return };
        self.seen.insert(pid);
        let (p, me, tell, since) = (p.0 as isize, self.me.clone(), self.tell.clone(), Instant::now());
        let desktop = unsafe { FindWindowW(w!("Progman"), None) }.is_ok_and(|d| process(d.0 as isize) == pid);
        util::thread("explorer", move || unsafe {
            let (p, mut code) = (HANDLE(p as _), 0);
            WaitForSingleObject(p, INFINITE);
            let _ = GetExitCodeProcess(p, &mut code);
            let _ = CloseHandle(p);
            let _ = me.send(Order::Gone(pid));
            code = ended(code, desktop);
            tell(if who == Who::Explorer { Event::Ended(code, since.elapsed()) } else { Event::RoomsEnded(who, code, since.elapsed()) });
        });
    }
}
/// An Explorer without the desktop always ends with 1, about a minute after its last folder is closed. That is no crash.
fn ended(code: u32, desktop: bool) -> u32 {
    if code == 1 && !desktop {
        0
    } else {
        code
    }
}
fn process(h: isize) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut p)) };
    p
}

#[cfg(test)]
mod menu_tests {
    use super::*;
    use smooth_core::entries::{read, Entry, Sheet};
    use std::sync::Mutex;
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    static CAME: Mutex<Vec<Sheet>> = Mutex::new(vec![]);

    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_COPYDATA {
            let d = &*(l.0 as *const COPYDATASTRUCT);
            if let Some(s) = read(std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize)) {
                CAME.lock().unwrap().push(s);
                return LRESULT(1);
            }
        }
        DefWindowProcW(h, m, w, l)
    }
    fn turn(ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        let mut m = MSG::default();
        while Instant::now() < end {
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    fn show(s: &Sheet) {
        for e in &s.all {
            let Entry { id, sub, label, verb, off, ticked, icon } = e;
            println!(
                "  {id:>6} {} {label:<34} [{verb}] {}{}{}",
                if *sub != 0 { '>' } else { ' ' },
                if *off { "off " } else { "" },
                if *ticked { "ticked " } else { "" },
                icon.as_ref().map_or(String::new(), |i| format!("{}x{}", i.w, i.h))
            );
        }
    }
    /// Wants the process of a folder window in `MYSHELL_PID`, the library in `MYSHELL_PANE`, and in `MYSHELL_AT` where to
    /// ask for a menu: `tree`, or `home` for the first thing on its Home page.
    #[test]
    #[ignore]
    fn explorer_leaves_its_other_menus_to_us() {
        use windows::Win32::System::Com::*;
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::*;
        let get = |n: &str| std::env::var(n).unwrap();
        let (pid, dll, at) = (get("MYSHELL_PID").parse::<u32>().unwrap(), PathBuf::from(get("MYSHELL_PANE")), get("MYSHELL_AT"));
        let h = windows().into_iter().find(|h| process(*h) == pid).expect("the window");
        static KID: Mutex<(String, isize)> = Mutex::new((String::new(), 0));
        unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
            let mut n = [0u16; 40];
            let c = GetClassNameW(h, &mut n) as usize;
            let mut k = KID.lock().unwrap();
            if String::from_utf16_lossy(&n[..c]) == k.0 && IsWindowVisible(h).as_bool() {
                k.1 = h.0 as isize;
            }
            TRUE
        }
        let kid = |class: &str| unsafe {
            *KID.lock().unwrap() = (class.into(), 0);
            let _ = EnumChildWindows(Some(HWND(h as _)), Some(each), LPARAM(0));
            KID.lock().unwrap().1
        };
        unsafe {
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("MyShellMenuTest"), ..Default::default() };
            RegisterClassW(&wc);
            let me = CreateWindowExW(Default::default(), w!("MyShellMenuTest"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            menus(&dll, h, me.0 as isize).unwrap();
            let word = RegisterWindowMessageW(w!("MyShellMenu"));
            for how in 0..3usize {
                if at == "tree" {
                    let tree = HWND(kid("SysTreeView32") as _);
                    PostMessageW(Some(tree), WM_CONTEXTMENU, WPARAM(tree.0 as usize), LPARAM(-1)).unwrap();
                } else {
                    let view = kid("SHELLDLL_DefView");
                    // It may only come back when the menu is closed.
                    std::thread::spawn(move || {
                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).unwrap();
                        let item = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ListItemControlTypeId.0)).unwrap();
                        let all = a.ElementFromHandle(HWND(view as _)).unwrap().FindAll(TreeScope_Descendants, &item).unwrap();
                        let n = all.Length().unwrap_or(0);
                        let e = all.GetElement(n - 1);
                        println!("things: {n}, at {:?}", e.as_ref().ok().and_then(|e| e.CurrentBoundingRectangle().ok()));
                        println!("a thing on the page: {}", e.is_ok());
                        println!(
                            "asked: {:?}",
                            e.and_then(|e| {
                                // Without this it is the menu of the page.
                                println!("focus: {:?}", e.SetFocus());
                                std::thread::sleep(Duration::from_millis(300));
                                println!("has it: {:?}", e.CurrentHasKeyboardFocus());
                                e.cast::<IUIAutomationElement3>()?.ShowContextMenu()
                            })
                        );
                    });
                }
                let t = Instant::now();
                while CAME.lock().unwrap().is_empty() && t.elapsed() < Duration::from_secs(4) {
                    turn(4);
                }
                let Some(s) = CAME.lock().unwrap().pop() else {
                    println!("{how}: nothing came");
                    continue;
                };
                println!("{how}: {} entries after {:?}, things {}, desktop {:?}, at {:?}", s.all.len(), t.elapsed(), s.things, a_view(s.window as isize), s.at);
                let from = HWND(s.window as _);
                if how == 0 {
                    show(&s);
                    for e in s.all.iter().filter(|e| e.sub != 0) {
                        PostMessageW(Some(from), word, WPARAM(s.turn as usize | 2 << 32), LPARAM(e.sub as isize)).unwrap();
                        let t = Instant::now();
                        while CAME.lock().unwrap().is_empty() && t.elapsed() < Duration::from_secs(3) {
                            turn(4);
                        }
                        println!("behind {}: {:?}", e.label, CAME.lock().unwrap().pop().map(|s| s.all.len()));
                    }
                }
                // Closed twice; the last time MyShell itself is suddenly gone.
                if how < 2 {
                    PostMessageW(Some(from), word, WPARAM(s.turn as usize), LPARAM(0)).unwrap();
                } else {
                    DestroyWindow(me).unwrap();
                }
                turn(700);
                let fine = SendMessageTimeoutW(HWND(h as _), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None);
                println!("the window answers: {}", fine.0 != 0);
            }
            let _ = menus(&dll, h, 0);
        }
    }
    /// Wants a folder window whose title begins with `MYSHELL_FOLDER`, and the library in `MYSHELL_PANE`.
    #[test]
    #[ignore]
    fn explorer_tells_its_entries() {
        let (title, dll) = (std::env::var("MYSHELL_FOLDER").unwrap(), PathBuf::from(std::env::var("MYSHELL_PANE").unwrap()));
        let name = |h: isize| {
            let mut b = [0u16; 200];
            let n = unsafe { GetWindowTextW(HWND(h as _), &mut b) } as usize;
            String::from_utf16_lossy(&b[..n])
        };
        let h = windows().into_iter().find(|h| name(*h).starts_with(&title)).expect("the folder");
        unsafe {
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("MyShellMenuTest"), ..Default::default() };
            RegisterClassW(&wc);
            let me = CreateWindowExW(Default::default(), w!("MyShellMenuTest"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            menus(&dll, h, me.0 as isize).unwrap();
            let mut view = HWND::default();
            unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
                let mut n = [0u16; 24];
                let c = GetClassNameW(h, &mut n) as usize;
                if n[..c] == *w!("SHELLDLL_DefView").as_wide() && IsWindowVisible(h).as_bool() {
                    *(l.0 as *mut HWND) = h;
                }
                TRUE
            }
            let _ = EnumChildWindows(Some(HWND(h as _)), Some(each), LPARAM(&mut view as *mut _ as isize));
            let mut r = RECT::default();
            GetWindowRect(view, &mut r).unwrap();
            let word = RegisterWindowMessageW(w!("MyShellMenu"));
            let at = |x: i32, y: i32| LPARAM((x as u16 as u32 | (y as u16 as u32) << 16) as i32 as isize);
            let t = Instant::now();
            PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(view.0 as usize), at(r.right - 40, r.bottom - 40)).unwrap();
            while CAME.lock().unwrap().is_empty() && t.elapsed() < Duration::from_secs(6) {
                turn(4);
            }
            println!("first after {:?}", t.elapsed());
            let s = CAME.lock().unwrap().pop().expect("a menu");
            println!("things {} at {:?}, same thread {}", s.things, s.at, GetWindowThreadProcessId(view, None) == GetWindowThreadProcessId(HWND(h as _), None));
            show(&s);
            for e in s.all.iter().filter(|e| e.sub != 0) {
                let t = Instant::now();
                PostMessageW(Some(view), word, WPARAM(s.turn as usize | 2 << 32), LPARAM(e.sub as isize)).unwrap();
                while CAME.lock().unwrap().is_empty() && t.elapsed() < Duration::from_secs(3) {
                    turn(4);
                }
                println!("{} after {:?}", e.label, t.elapsed());
                if let Some(s) = CAME.lock().unwrap().pop() {
                    show(&s);
                }
            }
            // Again and again: nothing may be left behind in Explorer.
            let left = || {
                let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION, false, process(h)).unwrap();
                let n = (GetGuiResources(p, GR_GDIOBJECTS), GetGuiResources(p, GR_USEROBJECTS));
                let _ = CloseHandle(p);
                n
            };
            for n in 0..std::env::var("MYSHELL_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(0) {
                PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(view.0 as usize), at(r.right - 40, r.bottom - 40)).unwrap();
                let t = Instant::now();
                while CAME.lock().unwrap().is_empty() && t.elapsed() < Duration::from_secs(3) {
                    turn(3);
                }
                let s = CAME.lock().unwrap().pop().expect("a menu again");
                for e in s.all.iter().filter(|e| e.sub != 0) {
                    answer(view.0 as isize, s.turn, Answer::Under(e.sub));
                }
                turn(120);
                CAME.lock().unwrap().clear();
                answer(view.0 as isize, s.turn, Answer::Close);
                if n % 10 == 3 {
                    turn(100);
                    println!("round {n}: GDI and USER objects {:?}, menu after {:?}", left(), t.elapsed());
                }
            }
            PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(view.0 as usize), at(r.right - 40, r.bottom - 40)).unwrap();
            turn(1200);
            let s = CAME.lock().unwrap().pop().unwrap_or(s);
            let run = std::env::var("MYSHELL_VERB").unwrap_or_default();
            let id = s.all.iter().find(|e| !run.is_empty() && e.verb == run).map(|e| e.id);
            println!("run {run:?} {id:?}");
            PostMessageW(Some(view), word, WPARAM(s.turn as usize | (id.is_some() as usize) << 32), LPARAM(id.unwrap_or(0) as isize)).unwrap();
            turn(700);
            menus(&dll, h, 0).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Wants the number of a window in `MYSHELL_WINDOW` and the library in `MYSHELL_DLL`, and how long to wait in `MYSHELL_SECONDS`.
    #[test]
    fn a_closed_folder_is_no_crash() {
        assert_eq!((ended(1, false), ended(1, true)), (0, 1));
        assert_eq!((ended(0xc000_0005, false), ended(0, false)), (0xc000_0005, 0));
    }
    #[test]
    #[ignore]
    fn dress_a_window() {
        let get = |n: &str| std::env::var(n).unwrap();
        // Or the first window of a class, as early as there is one.
        let h = get("MYSHELL_WINDOW").parse().unwrap_or_else(|_| loop {
            if let Ok(h) = unsafe { FindWindowExW(None, None, &HSTRING::from(get("MYSHELL_WINDOW")), None) } {
                break h.0 as isize;
            }
        });
        assert!(h != 0 && process(h) != 0);
        println!("dressed: {:?}", order(Path::new(&get("MYSHELL_DLL")), h, w!("MyShellRoom"), 1));
    }
}
