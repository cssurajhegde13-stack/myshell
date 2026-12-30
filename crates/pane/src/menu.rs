//! Right-click on the desktop, a file or a folder. The entries are asked for here, the way Explorer does it, and sent to
//! MyShell, which shows them. What was chosen comes back and is done here as well. Other menus of a folder window, like
//! those of its Home page and of the tree, are finished when they get here: only showing them is left to MyShell.
//! Whenever anything is not as expected, Explorer opens its own menu.
use crate::{links, say};
use smooth_core::entries::{guess, plain, tidy, write, Entry, Icon, Sheet};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, IServiceProvider, CLSCTX_ALL};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::IObjectWithSite;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The window of MyShell that shows the menus, or 0.
static THERE: AtomicIsize = AtomicIsize::new(0);
static TURN: AtomicU32 = AtomicU32::new(0);
const FIRST: u32 = 1;
const LAST: u32 = 0x7fff;

/// Who knows about the entries of a menu.
enum From {
    /// Asked for here, for this view.
    Shell(IContextMenu, IShellView),
    /// Somebody wants to have this menu shown and waits for the answer. The window is told about it.
    Owner(HWND),
}
impl From {
    fn has(&self, id: u32) -> bool {
        match self {
            From::Shell(..) => (FIRST..=LAST).contains(&id),
            From::Owner(_) => id != 0 && id != u32::MAX,
        }
    }
    unsafe fn verb(&self, id: u32) -> Option<String> {
        let From::Shell(e, _) = self else { return None };
        let mut b = [0u16; 120];
        e.GetCommandString((id - FIRST) as usize, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), 119).ok()?;
        let n = b.iter().position(|c| *c == 0)?;
        Some(String::from_utf16_lossy(&b[..n]).to_lowercase())
    }
    unsafe fn pass(&self, m: u32, w: usize, l: isize) -> Option<()> {
        match self {
            From::Shell(e, _) => {
                if let Ok(e) = e.cast::<IContextMenu3>() {
                    return e.HandleMenuMsg2(m, WPARAM(w), LPARAM(l), None).ok();
                }
                e.cast::<IContextMenu2>().ok()?.HandleMenuMsg(m, WPARAM(w), LPARAM(l)).ok()
            }
            From::Owner(h) => {
                SendMessageW(*h, m, Some(WPARAM(w)), Some(LPARAM(l)));
                Some(())
            }
        }
    }
}
struct Open {
    turn: u32,
    entries: From,
    menu: HMENU,
    /// Menus that open from it, with their places, and whether they were filled.
    subs: Vec<(isize, u32, bool)>,
    at: POINT,
    things: bool,
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            // The others belong to whoever made them.
            if let From::Shell(e, _) = &self.entries {
                if let Ok(s) = e.cast::<IObjectWithSite>() {
                    let _ = s.SetSite(None);
                }
                let _ = DestroyMenu(self.menu);
            }
        }
    }
}
thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static HOOK: Cell<isize> = const { Cell::new(0) };
    /// What came of a menu somebody waits for: its turn, and what was chosen.
    static CHOSEN: Cell<Option<(u32, Chosen)>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Chosen {
    Nothing,
    This(u32),
    /// Explorer's own menu is wanted.
    Yours,
}

fn word() -> u32 {
    unsafe { RegisterWindowMessageW(w!("MyShellMenu")) }
}
unsafe fn is_view(h: HWND) -> bool {
    let mut n = [0u16; 24];
    let c = GetClassNameW(h, &mut n) as usize;
    n.get(..c) == Some(w!("SHELLDLL_DefView").as_wide())
}

/// From now on the views of this thread ask here first. `to`: the window of MyShell, or 0 to leave it to Windows again.
pub unsafe fn listen(h: HWND, to: isize) {
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        if is_view(h) {
            let _ = SetWindowSubclass(h, Some(view), 2, 0);
        }
        TRUE
    }
    THERE.store(to, Relaxed);
    if to == 0 {
        close();
        return;
    }
    let _ = EnumChildWindows(Some(h), Some(each), LPARAM(0));
    catch();
    // Another folder in the same window is another view.
    if HOOK.get() == 0 {
        if let Ok(k) = SetWindowsHookExW(WH_CALLWNDPROC, Some(sent), None, GetCurrentThreadId()) {
            HOOK.set(k.0 as isize);
        }
    }
}
unsafe extern "system" fn sent(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && THERE.load(Relaxed) != 0 {
        if let Some(m) = (l.0 as *const CWPSTRUCT).as_ref() {
            if matches!(m.message, WM_SHOWWINDOW | WM_SIZE | WM_SETFOCUS | WM_CONTEXTMENU) && is_view(m.hwnd) {
                let _ = SetWindowSubclass(m.hwnd, Some(view), 2, 0);
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}
fn close() {
    // What it lets go of may call back.
    let was = OPEN.with(|o| o.try_borrow_mut().ok().and_then(|mut o| o.take()));
    drop(was);
}

unsafe extern "system" fn view(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_CONTEXTMENU if THERE.load(Relaxed) != 0 && !BUSY.get() => {
            say!("menu {h:?} {l:?}");
            BUSY.set(true);
            let r = open(h, l);
            BUSY.set(false);
            say!("menu {r:?}");
            // A test must not leave a menu on the screen.
            if r.is_ok() || cfg!(feature = "log") {
                return LRESULT(0);
            }
            close();
        }
        WM_NCDESTROY => {
            close();
            let _ = RemoveWindowSubclass(h, Some(view), 2);
        }
        m if m >= 0xc000 && m == word() => {
            answer(h, w.0, l.0);
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}

#[track_caller]
fn odd() -> Error {
    say!("odd at {}", std::panic::Location::caller().line());
    E_FAIL.into()
}
unsafe fn held(k: VIRTUAL_KEY) -> bool {
    GetKeyState(k.0 as i32) < 0
}
/// The browser a view lives in. Not in the documentation, but every version tells it to those who ask one of its windows.
unsafe fn browser(h: HWND) -> *mut c_void {
    let mut up = h;
    loop {
        let p = GetAncestor(up, GA_PARENT);
        if p.is_invalid() {
            return std::ptr::null_mut();
        }
        let b = SendMessageW(p, WM_USER + 7, None, None).0 as *mut c_void;
        let mut n = [0u16; 40];
        let c = GetClassNameW(p, &mut n) as usize;
        say!("ask {} {b:?}", String::from_utf16_lossy(&n[..c]));
        if !b.is_null() {
            return b;
        }
        up = p;
    }
}
/// The view of the desktop. Its window does not tell the browser, but the list of all of them has it.
unsafe fn desktop(h: HWND) -> Result<IShellView> {
    let mut n = [0u16; 40];
    let c = GetClassNameW(GetAncestor(h, GA_ROOT), &mut n) as usize;
    if !matches!(String::from_utf16_lossy(&n[..c]).as_str(), "Progman" | "WorkerW") {
        return Err(odd());
    }
    let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
    let mut win = 0;
    let none = Default::default();
    let d = all.FindWindowSW(&none, &none, SWC_DESKTOP, &mut win, SWFO_NEEDDISPATCH)?;
    let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
    b.QueryActiveShellView()
}
/// The window of MyShell, if it is still there.
unsafe fn there() -> Result<HWND> {
    let to = HWND(THERE.load(Relaxed) as _);
    if !IsWindow(Some(to)).as_bool() {
        THERE.store(0, Relaxed);
        return Err(odd());
    }
    Ok(to)
}
unsafe fn open(h: HWND, l: LPARAM) -> Result<()> {
    // Explorer's own menu is always one key away.
    if held(VK_CONTROL) && l.0 != -1 {
        return Err(odd());
    }
    close();
    let to = there()?;
    let b = browser(h);
    let view = match IShellBrowser::from_raw_borrowed(&b) {
        Some(b) => b.QueryActiveShellView()?,
        None => desktop(h)?,
    };
    if view.GetWindow()? != h {
        return Err(odd());
    }
    let folder: IFolderView = view.cast()?;
    let things = folder.ItemCount(SVGIO_SELECTION).unwrap_or(0) > 0;
    let at = if l.0 == -1 { by_keys(h, &folder, things) } else { POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 } };
    let entries: IContextMenu = view.GetItemObject(if things { SVGIO_SELECTION } else { SVGIO_BACKGROUND })?;
    if let Ok(s) = entries.cast::<IObjectWithSite>() {
        let _ = s.SetSite(&view);
    }
    let menu = CreatePopupMenu()?;
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let more = if held(VK_SHIFT) { CMF_EXTENDEDVERBS } else { 0 };
    let filled = entries.QueryContextMenu(menu, 0, FIRST, LAST, CMF_NORMAL | CMF_CANRENAME | more).ok();
    let mut o = Open { turn, entries: From::Shell(entries, view), menu, subs: vec![], at, things };
    filled?;
    let all = tidy(rows(&mut o, menu).0);
    if all.is_empty() {
        return Err(odd());
    }
    let mut pid = 0;
    GetWindowThreadProcessId(to, Some(&mut pid));
    let _ = AllowSetForegroundWindow(pid);
    let s = Sheet { turn, window: h.0 as u64, at: (at.x, at.y), sub: 0, things, all };
    OPEN.with(|p| p.try_borrow_mut().map(|mut p| *p = Some(o)).map_err(|_| odd()))?;
    tell(to, h, &s)
}
type Track = unsafe extern "system" fn(HMENU, u32, i32, i32, i32, HWND, *const RECT) -> i32;
type TrackEx = unsafe extern "system" fn(HMENU, u32, i32, i32, HWND, *const TPMPARAMS) -> i32;
unsafe extern "system" fn track(menu: HMENU, flags: u32, x: i32, y: i32, _: i32, owner: HWND, _: *const RECT) -> i32 {
    track_ex(menu, flags, x, y, owner, std::ptr::null())
}
unsafe extern "system" fn track_ex(menu: HMENU, flags: u32, x: i32, y: i32, owner: HWND, not: *const TPMPARAMS) -> i32 {
    // Only on threads that were told to, and one that hangs from a button has its place there.
    let aside = TPM_RIGHTALIGN.0 | TPM_CENTERALIGN.0 | TPM_BOTTOMALIGN.0 | TPM_VCENTERALIGN.0;
    let ours = HOOK.get() != 0 && THERE.load(Relaxed) != 0 && !BUSY.get() && !held(VK_CONTROL) && flags & aside == 0 && not.is_null();
    let chosen = if ours { wait(menu, flags, (x, y), owner).unwrap_or(Chosen::Yours) } else { Chosen::Yours };
    match chosen {
        Chosen::Nothing => 0,
        Chosen::This(id) if flags & TPM_RETURNCMD.0 != 0 => id as i32,
        Chosen::This(id) => {
            let _ = PostMessageW(Some(owner), WM_COMMAND, WPARAM(id as u16 as usize), LPARAM(0));
            1
        }
        Chosen::Yours => TrackPopupMenuEx(menu, flags, x, y, owner, (!not.is_null()).then_some(not)).0,
    }
}
/// Let the libraries Explorer's windows are made of ask here before they open a menu. That stays: with nobody there it is
/// one step more on the way to Windows.
unsafe fn catch() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Relaxed) {
        return;
    }
    let Ok(user) = GetModuleHandleW(w!("user32.dll")) else { return };
    let (a, b): (Track, TrackEx) = (track, track_ex);
    let ours = [
        links::Link { name: c"TrackPopupMenu", ours: a as _, theirs: links::real(user, s!("TrackPopupMenu")) },
        links::Link { name: c"TrackPopupMenuEx", ours: b as _, theirs: links::real(user, s!("TrackPopupMenuEx")) },
    ];
    for (m, name) in links::loaded().into_iter().map(|m| (m, links::name(m))) {
        if matches!(name.as_str(), "shell32.dll" | "explorerframe.dll" | "windows.storage.dll") {
            let _n = links::for_good(m, &ours);
            say!("{name}: {_n} menus");
        }
    }
}
/// The answer about a menu, for a window that has none of its own for it.
unsafe extern "system" fn heard(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if m >= 0xc000 && m == word() {
        answer(h, w.0, l.0);
        return LRESULT(0);
    }
    DefSubclassProc(h, m, w, l)
}
/// Have a finished menu shown, and wait for what is chosen, as Windows does it: everything else goes on meanwhile.
unsafe fn wait(menu: HMENU, flags: u32, at: (i32, i32), owner: HWND) -> Result<Chosen> {
    let to = there()?;
    if GetWindowThreadProcessId(owner, None) != GetCurrentThreadId() {
        return Err(odd());
    }
    // One that is open already is over.
    close();
    let turn = TURN.fetch_add(1, Relaxed) + 1;
    let mut o = Open { turn, entries: From::Owner(owner), menu, subs: vec![], at: POINT { x: at.0, y: at.1 }, things: false };
    let told = flags & TPM_NONOTIFY.0 == 0;
    if told {
        o.entries.pass(WM_INITMENU, menu.0 as usize, 0);
        o.entries.pass(WM_INITMENUPOPUP, menu.0 as usize, 0);
    }
    let (all, without) = rows(&mut o, menu);
    let mut all = tidy(all);
    // One that is painted by somebody else cannot be read.
    if all.is_empty() || without * 2 > all.len() {
        return Err(odd());
    }
    o.things = guess(&mut all);
    let s = Sheet { turn, window: owner.0 as u64, at, sub: 0, things: o.things, all };
    let mut pid = 0;
    GetWindowThreadProcessId(to, Some(&mut pid));
    let _ = AllowSetForegroundWindow(pid);
    OPEN.with(|p| p.try_borrow_mut().map(|mut p| *p = Some(o)).map_err(|_| odd()))?;
    CHOSEN.set(None);
    let _ = SetWindowSubclass(owner, Some(heard), 4, 0);
    let r = tell(to, owner, &s).map(|_| until(turn, owner, to));
    let still = OPEN.with(|p| p.try_borrow_mut().ok().and_then(|mut p| p.take_if(|o| o.turn == turn)));
    drop(still);
    if IsWindow(Some(owner)).as_bool() {
        let _ = RemoveWindowSubclass(owner, Some(heard), 4);
        if told && r.is_ok() {
            SendMessageW(owner, WM_UNINITMENUPOPUP, Some(WPARAM(menu.0 as usize)), None);
        }
    }
    say!("chosen {r:?}");
    r
}
unsafe fn until(turn: u32, owner: HWND, to: HWND) -> Chosen {
    loop {
        if let Some((_, c)) = CHOSEN.get().filter(|c| c.0 == turn) {
            CHOSEN.set(None);
            return c;
        }
        // Another one has taken its place, or somebody is gone.
        let open = OPEN.with(|p| p.try_borrow().is_ok_and(|p| p.as_ref().is_some_and(|o| o.turn == turn)));
        if !open || THERE.load(Relaxed) != to.0 as isize || !IsWindow(Some(owner)).as_bool() || !IsWindow(Some(to)).as_bool() {
            return Chosen::Nothing;
        }
        let mut m = MSG::default();
        if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            MsgWaitForMultipleObjectsEx(None, 250, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            continue;
        }
        if m.message == WM_QUIT {
            PostQuitMessage(m.wParam.0 as i32);
            return Chosen::Nothing;
        }
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
}
/// Where a menu opens that was asked for with a key.
unsafe fn by_keys(h: HWND, folder: &IFolderView, things: bool) -> POINT {
    let mut r = RECT::default();
    let _ = GetWindowRect(h, &mut r);
    let mut p = POINT { x: r.left + 24, y: r.top + 24 };
    if things {
        let find = || -> Result<POINT> {
            let id = folder.Item(folder.GetFocusedItem()?)?;
            let at = folder.GetItemPosition(id);
            windows::Win32::System::Com::CoTaskMemFree(Some(id as _));
            let mut at = at?;
            let _ = ClientToScreen(h, &mut at);
            Ok(at)
        };
        if let Ok(q) = find() {
            p = POINT { x: (q.x + 24).clamp(r.left, r.right), y: (q.y + 24).clamp(r.top, r.bottom) };
        }
    }
    p
}
unsafe fn tell(to: HWND, from: HWND, s: &Sheet) -> Result<()> {
    let b = write(s);
    let d = COPYDATASTRUCT { dwData: 0x4d53, cbData: b.len() as u32, lpData: b.as_ptr() as _ };
    let mut heard = 0;
    let r = SendMessageTimeoutW(to, WM_COPYDATA, WPARAM(from.0 as usize), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 600, Some(&mut heard));
    if r.0 == 0 || heard != 1 {
        return Err(odd());
    }
    Ok(())
}

/// The entries, and how many there are that nothing can be read of.
unsafe fn rows(o: &mut Open, menu: HMENU) -> (Vec<Entry>, usize) {
    let (mut all, mut without) = (vec![], 0);
    for i in 0..GetMenuItemCount(Some(menu)).max(0) as u32 {
        let mut text = [0u16; 300];
        let mut m = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_BITMAP | MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING | MIIM_SUBMENU | MIIM_DATA,
            dwTypeData: PWSTR(text.as_mut_ptr()),
            cch: 299,
            ..Default::default()
        };
        if GetMenuItemInfoW(menu, i, true, &mut m).is_err() {
            continue;
        }
        if m.fType.contains(MFT_SEPARATOR) {
            all.push(Entry::default());
            continue;
        }
        let label = plain(&String::from_utf16_lossy(text.get(..m.cch as usize).unwrap_or(&[])));
        let known = o.entries.has(m.wID);
        let sub = m.hSubMenu.0 as isize;
        if label.is_empty() || !known && sub == 0 {
            without += 1;
            continue;
        }
        if sub != 0 && !o.subs.iter().any(|s| s.0 == sub) {
            o.subs.push((sub, i, false));
        }
        all.push(Entry {
            id: if known && sub == 0 { m.wID } else { 0 },
            sub: sub as u64,
            label,
            verb: if known { o.entries.verb(m.wID).unwrap_or_default() } else { String::new() },
            off: (m.fState.0 & MFS_DISABLED.0) != 0,
            ticked: (m.fState.0 & MFS_CHECKED.0) != 0,
            icon: icon(o, menu, &m),
        });
    }
    (all, without)
}

/// A sheet of pixels to draw on.
struct Paper {
    dc: HDC,
    map: HBITMAP,
    was: HGDIOBJ,
    px: *mut u8,
    w: i32,
    h: i32,
}
impl Paper {
    unsafe fn new(w: i32, h: i32) -> Option<Paper> {
        let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut px = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let Ok(map) = CreateDIBSection(Some(dc), &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut px, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let was = SelectObject(dc, map.into());
        Some(Paper { dc, map, was, px: px as _, w, h })
    }
    unsafe fn icon(&self) -> Option<Icon> {
        let _ = GdiFlush();
        let mut px = std::slice::from_raw_parts(self.px, (self.w * self.h * 4) as usize).to_vec();
        if px.iter().all(|b| *b == 0) {
            return None;
        }
        // Old pictures know nothing of transparency.
        if px.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
            px.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[..3] != [0; 3]).for_each(|p| p[3] = 255);
        }
        Some(Icon { w: self.w as u16, h: self.h as u16, px })
    }
}
impl Drop for Paper {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.was);
            let _ = DeleteObject(self.map.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
unsafe fn icon(o: &Open, menu: HMENU, m: &MENUITEMINFOW) -> Option<Icon> {
    match m.hbmpItem.0 as isize {
        0..=11 => None,
        -1 => {
            // Whoever added the entry draws it.
            let mut size = MEASUREITEMSTRUCT { CtlType: ODT_MENU, itemID: m.wID, itemData: m.dwItemData, ..Default::default() };
            o.entries.pass(WM_MEASUREITEM, 0, &mut size as *mut _ as isize)?;
            let side = 16;
            let p = Paper::new(side, side)?;
            let rcItem = RECT { left: 0, top: 0, right: side, bottom: side };
            let mut d = DRAWITEMSTRUCT { CtlType: ODT_MENU, itemID: m.wID, itemAction: ODA_DRAWENTIRE, hwndItem: HWND(menu.0), hDC: p.dc, rcItem, itemData: m.dwItemData, ..Default::default() };
            o.entries.pass(WM_DRAWITEM, 0, &mut d as *mut _ as isize)?;
            p.icon()
        }
        _ => {
            let mut b = BITMAP::default();
            if GetObjectW(m.hbmpItem.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 {
                return None;
            }
            let (w, h) = (b.bmWidth, b.bmHeight.abs());
            if !(4..=64).contains(&w) || !(4..=64).contains(&h) {
                return None;
            }
            let p = Paper::new(w, h)?;
            let bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut head = BITMAPINFO { bmiHeader, ..Default::default() };
            if GetDIBits(p.dc, m.hbmpItem, 0, h as u32, Some(p.px as _), &mut head, DIB_RGB_COLORS) == 0 {
                return None;
            }
            p.icon()
        }
    }
}

/// What came back from MyShell. `w`: the turn, and in its upper half what to do: 0 close, 1 do the entry `l`, 2 open the
/// menu `l`, 3 show Explorer's own menu.
unsafe fn answer(h: HWND, w: usize, l: isize) {
    let (turn, what) = (w as u32, w >> 32);
    let take = || OPEN.with(|o| o.try_borrow_mut().ok().and_then(|mut o| o.take_if(|o| o.turn == turn)));
    say!("answer {turn} {what} {l:x}");
    if what != 2 && OPEN.with(|o| o.try_borrow().is_ok_and(|o| o.as_ref().is_some_and(|o| o.turn == turn && matches!(o.entries, From::Owner(_))))) {
        CHOSEN.set(Some((turn, [Chosen::Nothing, Chosen::This(l as u32), Chosen::Nothing, Chosen::Yours].get(what).copied().unwrap_or(Chosen::Nothing))));
        return;
    }
    match what {
        0 => drop(take()),
        1 => {
            let Some(o) = take() else { return };
            let r = invoke(h, &o, l as u32);
            say!("invoked {r:?}");
        }
        2 => {
            let Some(mut o) = take() else { return };
            let Some(i) = o.subs.iter().position(|s| s.0 == l) else {
                OPEN.with(|p| p.try_borrow_mut().map(|mut p| *p = Some(o)).ok());
                return;
            };
            if !o.subs[i].2 {
                o.subs[i].2 = true;
                let _ = o.entries.pass(WM_INITMENUPOPUP, l as usize, o.subs[i].1 as isize);
            }
            let mut all = tidy(rows(&mut o, HMENU(l as _)).0);
            guess(&mut all);
            let s = Sheet { turn, window: h.0 as u64, at: (o.at.x, o.at.y), sub: l as u64, things: o.things, all };
            OPEN.with(|p| p.try_borrow_mut().map(|mut p| *p = Some(o)).ok());
            let _ = tell(HWND(THERE.load(Relaxed) as _), h, &s);
        }
        3 => {
            let Some(o) = take() else { return };
            let at = o.at;
            drop(o);
            BUSY.set(true);
            SendMessageW(h, WM_CONTEXTMENU, Some(WPARAM(h.0 as usize)), Some(LPARAM((at.x as u16 as u32 | (at.y as u16 as u32) << 16) as i32 as isize)));
            BUSY.set(false);
        }
        _ => {}
    }
}
unsafe fn invoke(h: HWND, o: &Open, id: u32) -> Result<()> {
    let From::Shell(entries, view) = &o.entries else { return Err(odd()) };
    if !o.entries.has(id) {
        return Err(odd());
    }
    // The name is written in the view itself.
    if o.entries.verb(id).as_deref() == Some("rename") {
        return view.cast::<IFolderView2>()?.DoRename();
    }
    let c = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE | if held(VK_SHIFT) { CMIC_MASK_SHIFT_DOWN } else { 0 },
        hwnd: GetAncestor(h, GA_ROOT),
        lpVerb: PCSTR((id - FIRST) as usize as _),
        lpVerbW: PCWSTR((id - FIRST) as usize as _),
        nShow: SW_SHOWNORMAL.0,
        ptInvoke: o.at,
        ..Default::default()
    };
    entries.InvokeCommand(&c as *const _ as _)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::*;
    /// Asks from outside for what Explorer is asked from within. Nothing is shown.
    #[test]
    #[ignore]
    fn the_desktop_is_found_by_its_list() {
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            if let Ok(v) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) {
                *(l.0 as *mut HWND) = v;
            }
            TRUE
        }
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
            let mut h = HWND::default();
            let _ = EnumWindows(Some(each), LPARAM(&mut h as *mut _ as isize));
            assert!(browser(h).is_null());
            let v = desktop(h).unwrap();
            assert_eq!(v.GetWindow().unwrap(), h);
            println!("things chosen: {:?}", v.cast::<IFolderView>().unwrap().ItemCount(SVGIO_SELECTION).is_ok());
            println!("entries: {:?}", v.GetItemObject::<IContextMenu>(SVGIO_BACKGROUND).is_ok());
        }
    }
}
