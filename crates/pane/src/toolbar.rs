//! The upper part of a folder window is made with another toolkit, which can be asked for its parts the way developer
//! tools do it. Parts that only paint a background are told to paint none.
use crate::frame::LETTERS;
use crate::say;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoTaskMemFree, IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Ole::{IObjectWithSite, IObjectWithSite_Impl};
use windows::Win32::System::Threading::GetCurrentThreadId;

pub type Handle = u64;
#[repr(C)]
pub struct Source {
    file: *const u16,
    line: u32,
    column: u32,
    at: u32,
    hash: *const u16,
}
#[repr(C)]
pub struct Relation {
    pub parent: Handle,
    child: Handle,
    index: u32,
}
#[repr(C)]
pub struct Element {
    pub handle: Handle,
    source: Source,
    pub kind: *const u16,
    pub name: *const u16,
    children: u32,
}
#[repr(C)]
struct Origin {
    handle: Handle,
    kind: *const u16,
    name: *const u16,
    source: i32,
    at: Source,
}
#[repr(C)]
struct Value {
    index: u32,
    kind: *const u16,
    declared: *const u16,
    value_kind: *const u16,
    item_kind: *const u16,
    value: *const u16,
    overridden: BOOL,
    bits: i64,
    name: *const u16,
    chain: u32,
}

#[interface("AA7A8931-80E4-4FEC-8F3B-553F87B4966E")]
pub unsafe trait ICallback: IUnknown {
    unsafe fn OnVisualTreeChange(&self, relation: Relation, element: Element, mutation: i32) -> HRESULT;
}
#[interface("BAD9EB88-AE77-4397-B948-5FA2DB0A19EA")]
pub unsafe trait ICallback2: ICallback {
    unsafe fn OnElementStateChanged(&self, element: Handle, state: i32, context: *const u16) -> HRESULT;
}
#[interface("A593B11A-D17F-48BB-8F66-83910731C8A5")]
unsafe trait ITree: IUnknown {
    unsafe fn AdviseVisualTreeChange(&self, to: *mut c_void) -> HRESULT;
    unsafe fn UnadviseVisualTreeChange(&self, to: *mut c_void) -> HRESULT;
    unsafe fn GetEnums(&self, n: *mut u32, v: *mut *mut c_void) -> HRESULT;
    unsafe fn CreateInstance(&self, kind: *const u16, value: *const u16, out: *mut Handle) -> HRESULT;
    unsafe fn GetPropertyValuesChain(&self, of: Handle, n: *mut u32, from: *mut *mut Origin, m: *mut u32, values: *mut *mut Value) -> HRESULT;
    unsafe fn SetProperty(&self, of: Handle, value: Handle, index: u32) -> HRESULT;
    unsafe fn ClearProperty(&self, of: Handle, index: u32) -> HRESULT;
}

const ID: GUID = GUID::from_u128(0x5d3c1f0a_7b52_4c1e_9a44_2f8e6b1d9c37);
static ASKED: AtomicBool = AtomicBool::new(false);
static ON: AtomicBool = AtomicBool::new(false);
/// How dark the glass is, and the parts that show it because nothing else is painted below them, with their threads.
static TINT: AtomicU8 = AtomicU8::new(0);
static PAGES: Mutex<Vec<(Handle, u32)>> = Mutex::new(vec![]);

struct Tree(ITree);
// The service takes calls from the threads it calls us on.
unsafe impl Send for Tree {}
static TREE: Mutex<Option<Tree>> = Mutex::new(None);
/// Who listens to it, and where.
struct Ear(ITree, ICallback2);
unsafe impl Send for Ear {}
static EAR: Mutex<Option<Ear>> = Mutex::new(None);

pub fn text(s: *const u16) -> String {
    if s.is_null() {
        String::new()
    } else {
        unsafe { PCWSTR(s).to_string().unwrap_or_default() }
    }
}

/// Parts whose background goes, by the end of their kind and their name.
fn clear(kind: &str, name: &str) -> bool {
    matches!((kind.rsplit('.').next().unwrap_or(kind), name), ("Grid", "CommandBarControlRootGrid" | "NavigationBarControlGrid") | ("CommandBar", "FileExplorerCommandBar"))
}
/// Parts that take the place of the list of files, or lie next to it.
fn page(kind: &str, name: &str) -> bool {
    kind.ends_with(".Grid") && matches!(name, "HomeViewRootGrid" | "GalleryRootGrid" | "DetailsViewControlRootGrid")
}

#[implement(ICallback2, ICallback)]
struct Watcher {
    kinds: Mutex<HashMap<Handle, String>>,
}
/// Something about a part that is changed: about itself, or with `^` about what it is in. `a.b` is the b of its a.
pub type Change = (&'static str, &'static str);
const GONE: &[Change] = &[("Opacity", "0")];
/// The shapes of MyShell: round, and without lines in between.
fn shape(kind: &str, name: &str, parent: &str) -> &'static [Change] {
    match (kind.rsplit('.').next().unwrap_or(kind), name) {
        // The tab that is open is drawn as one with what is below it. Cut round it floats.
        ("Grid", "TabContainer") => &[("^CornerRadius", "12")],
        ("Path", "SelectedBackgroundPath") => &[("Fill.Color", "#2EFFFFFF")],
        ("Path", "LeftRadiusRenderArc" | "RightRadiusRenderArc") => GONE,
        ("Border", "BottomBorderLine" | "LeftBottomBorderLine" | "RightBottomBorderLine" | "TabSeparator") => GONE,
        ("Button", "AddButton" | "CloseButton") => &[("CornerRadius", "12")],
        ("Grid", "FileExplorerAddressBarGrid") => &[("CornerRadius", "16")],
        ("Border", "BorderElement") => &[("CornerRadius", "16")],
        ("Border", "AppBarButtonInnerBorder") => &[("CornerRadius", "14")],
        ("Rectangle", "SeparatorRectangle") => &[("Opacity", "0.4")],
        ("Grid", _) if parent.contains("CommandBarControl") => &[("BorderThickness", "0")],
        ("TextBlock", "TextLabel") | ("TabViewItem", _) => &[("FontWeight", "SemiBold")],
        // The names of the folders on the way here. What stands between them is a sign.
        ("TextBlock", "") if parent.is_empty() || parent.ends_with("ItemContentPresenter") || parent.ends_with(".ContentPresenter#") => &[("FontWeight", "SemiBold")],
        _ => &[],
    }
}
/// Whether there are words in it, and whether that is sure. To look takes a while, and signs are letters of other fonts.
fn written(kind: &str, name: &str, parent: &str) -> Option<bool> {
    let sure = match (kind.rsplit('.').next().unwrap_or(kind), name) {
        ("TextBox", _) | ("TextBlock", "TextLabel" | "OverflowTextLabel" | "KeyboardAcceleratorTextLabel") => true,
        ("TextBlock", "") if parent.ends_with("PART_ItemContentPresenter") => true,
        ("TextBlock", n) if n.contains("Chevron") || n.contains("Ellipsis") || parent.contains("Icon") => return None,
        ("TextBlock", _) if parent.ends_with(".Grid#") => return None,
        ("TextBlock", _) => false,
        _ => return None,
    };
    Some(sure)
}
/// One that Windows did not know would leave the whole toolbar empty, so only the name of the font is given.
pub const FONT: &str = "Inter Variable";
impl ICallback_Impl for Watcher_Impl {
    unsafe fn OnVisualTreeChange(&self, r: Relation, e: Element, mutation: i32) -> HRESULT {
        let (kind, name) = (text(e.kind), text(e.name));
        let Ok(mut kinds) = self.kinds.try_lock() else { return S_OK };
        if mutation != 0 {
            kinds.remove(&e.handle);
            if let Ok(mut p) = PAGES.try_lock() {
                p.retain(|p| p.0 != e.handle);
            }
            return S_OK;
        }
        let parent = kinds.get(&r.parent).cloned().unwrap_or_default();
        say!("+ {kind}#{name} in {parent}");
        // One of the grids has no name, only an owner.
        let page = page(&kind, &name);
        let hit = page || clear(&kind, &name) || kind.ends_with(".Grid") && (parent.contains("CommandBarControl") || parent.contains("GalleryViewControl"));
        kinds.insert(e.handle, format!("{kind}#{name}"));
        drop(kinds);
        if page {
            if let Ok(mut p) = PAGES.try_lock() {
                p.push((e.handle, GetCurrentThreadId()));
            }
        }
        if ON.load(Relaxed) {
            crate::timed("shape", || {
                for (what, value) in shape(&kind, &name, &parent) {
                    let of = if what.starts_with('^') { r.parent } else { e.handle };
                    let done = change(of, &kind, what, value, |_| true);
                    say!("{kind}#{name} < {parent} {what} {value}: {done:?}");
                }
            });
            if LETTERS.load(Relaxed) {
                if let Some(sure) = written(&kind, &name, &parent) {
                    crate::timed("letters", || change(e.handle, &kind, "FontFamily", FONT, |now| sure || now.starts_with("Segoe UI")));
                }
            }
        }
        if hit && ON.load(Relaxed) {
            crate::timed("background", || background(e.handle, if page { TINT.load(Relaxed) } else { 0 }));
        }
        S_OK
    }
}
impl ICallback2_Impl for Watcher_Impl {
    unsafe fn OnElementStateChanged(&self, _: Handle, _: i32, _: *const u16) -> HRESULT {
        S_OK
    }
}

/// What Windows tells about one thing of a part: its number, of what kind it is, and what it is now.
unsafe fn about(tree: &ITree, of: Handle, what: &str) -> Option<(u32, String, String)> {
    let (mut n, mut from, mut m, mut values) = (0, std::ptr::null_mut(), 0, std::ptr::null_mut());
    if tree.GetPropertyValuesChain(of, &mut n, &mut from, &mut m, &mut values).is_err() || values.is_null() {
        return None;
    }
    let found = std::slice::from_raw_parts(values, m as usize).iter().find(|v| text(v.name) == what).map(|v| (v.index, text(v.kind), text(v.value)));
    CoTaskMemFree(Some(from as _));
    CoTaskMemFree(Some(values as _));
    found
}
/// The numbers of what is changed, by the kind of the part, and of what kind each is. To ask for them takes a while.
static NUMBERS: Mutex<Vec<(String, &'static str, u32, String)>> = Mutex::new(vec![]);
/// Change this thing of a part to `value`, if what it is now is `fit` for that.
pub unsafe fn change(mut of: Handle, on: &str, whole: &'static str, value: &str, fit: impl Fn(&str) -> bool) -> Option<()> {
    let tree = TREE.try_lock().ok()?.as_ref()?.0.clone();
    let mut what = whole.trim_start_matches('^');
    if let Some((a, b)) = what.split_once('.') {
        of = about(&tree, of, a)?.2.parse().ok().filter(|h| *h != 0)?;
        what = b;
    }
    // Whether it fits is only seen by looking.
    let known = if fit("") { NUMBERS.try_lock().ok().and_then(|n| n.iter().find(|n| n.0 == on && n.1 == whole).map(|n| (n.2, n.3.clone()))) } else { None };
    let (index, kind) = match known {
        Some(k) => k,
        None => {
            let (index, kind, now) = about(&tree, of, what)?;
            if !fit(&now) {
                return None;
            }
            if let Ok(mut n) = NUMBERS.try_lock() {
                n.push((on.to_string(), whole, index, kind.clone()));
            }
            (index, kind)
        }
    };
    // A colour is only one kind of brush.
    let kind = if kind.ends_with(".Brush") { kind.replace(".Brush", ".SolidColorBrush") } else { kind };
    let mut new = 0;
    (tree.CreateInstance(BSTR::from(kind).as_ptr(), BSTR::from(value).as_ptr(), &mut new).is_ok() && tree.SetProperty(of, new, index).is_ok()).then_some(())
}
/// What this thing of a part is now.
pub unsafe fn now(of: Handle, what: &str) -> Option<String> {
    let tree = TREE.try_lock().ok()?.as_ref()?.0.clone();
    about(&tree, of, what).map(|a| a.2)
}
/// Whether its colours are light. One toolkit says it in words, the other as a number.
pub unsafe fn light(of: Handle) -> Option<bool> {
    Some(matches!(now(of, "ActualTheme")?.as_str(), "Light" | "1"))
}
/// Let it be again what it was before `change`.
pub unsafe fn forget(of: Handle, on: &str, what: &str) {
    let Some(tree) = TREE.try_lock().ok().and_then(|t| t.as_ref().map(|t| t.0.clone())) else { return };
    let index = NUMBERS.try_lock().ok().and_then(|n| n.iter().find(|n| n.0 == on && n.1 == what).map(|n| n.2));
    if let Some(i) = index {
        let _ = tree.ClearProperty(of, i);
    }
}
unsafe fn background(of: Handle, tint: u8) {
    let Some(tree) = TREE.try_lock().ok().and_then(|t| t.as_ref().map(|t| t.0.clone())) else { return };
    let (mut n, mut from, mut m, mut values) = (0, std::ptr::null_mut(), 0, std::ptr::null_mut());
    if tree.GetPropertyValuesChain(of, &mut n, &mut from, &mut m, &mut values).is_err() || values.is_null() {
        return;
    }
    let index = std::slice::from_raw_parts(values, m as usize).iter().find(|v| text(v.name) == "Background").map(|v| (v.index, text(v.value_kind), text(v.value)));
    CoTaskMemFree(Some(from as _));
    CoTaskMemFree(Some(values as _));
    let Some((index, _kind, _was)) = index else { return };
    let mut brush = 0;
    let (kind, value) = (BSTR::from("Microsoft.UI.Xaml.Media.SolidColorBrush"), BSTR::from(format!("#{tint:02X}000000")));
    let made = tree.CreateInstance(kind.as_ptr(), value.as_ptr(), &mut brush);
    let done = if made.is_ok() { tree.SetProperty(of, brush, index) } else { made };
    say!("background of {of:x}: {_kind} {_was} -> {made:?} {done:?}");
}

#[implement(IObjectWithSite)]
struct Site;
impl IObjectWithSite_Impl for Site_Impl {
    fn SetSite(&self, site: Ref<IUnknown>) -> Result<()> {
        let Some(site) = site.as_ref() else { return Ok(()) };
        let tree: ITree = site.cast()?;
        let rooms = crate::rooms::here();
        // A second answer is of no use: the parts of the first are not known to it.
        if rooms.is_none() && crate::rooms::which().is_some() {
            return Ok(());
        }
        if let Ok(mut t) = TREE.lock() {
            *t = Some(Tree(tree.clone()));
        }
        let tree = Tree(tree);
        if rooms.is_none() && !ASKED.load(Relaxed) {
            return Ok(());
        }
        // On a thread of its own, or Explorer may wait for itself.
        let _ = std::thread::Builder::new().spawn(move || {
            let tree = tree;
            let w: ICallback2 = if let Some(r) = rooms { crate::rooms::Watcher::new(r).into() } else { Watcher { kinds: Mutex::default() }.into() };
            // A program that is only starting may have come to us, but has no parts yet.
            for _ in 0..if rooms.is_some() { 300 } else { 1 } {
                let r = crate::timed("advise", || unsafe { tree.0.AdviseVisualTreeChange(w.as_raw()) });
                say!("advise {r:?}");
                if r.is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            // It is wanted until `end`.
            match EAR.lock() {
                Ok(mut e) => std::mem::forget(e.replace(Ear(tree.0.clone(), w))),
                Err(_) => std::mem::forget(w),
            }
        });
        Ok(())
    }
    fn GetSite(&self, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
#[implement(IClassFactory)]
struct Factory;
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, id: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let s: IUnknown = Site.into();
        unsafe { s.query(id, out).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}
#[no_mangle]
unsafe extern "system" fn DllGetClassObject(class: *const GUID, id: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if class.is_null() || id.is_null() || out.is_null() {
        return E_POINTER;
    }
    if *class != ID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let f: IUnknown = Factory.into();
    f.query(id, out)
}
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

/// Ask for the parts, once per program.
pub unsafe fn begin() {
    if ASKED.swap(true, Relaxed) {
        return;
    }
    let Some(f) = GetModuleHandleW(w!("Microsoft.Internal.FrameworkUdk.dll")).ok().and_then(|m| GetProcAddress(m, s!("InitializeXamlDiagnosticsEx"))) else {
        ASKED.store(false, Relaxed);
        return;
    };
    ON.store(true, Relaxed);
    let r = ask(std::mem::transmute::<unsafe extern "system" fn() -> isize, Start>(f), "WinUIVisualDiagConnection", 10_000);
    say!("toolbar {r:?}");
}
type Start = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;
/// The same for a program that may only be starting: whether that is done.
pub unsafe fn enter() -> bool {
    if ASKED.load(Relaxed) {
        return true;
    }
    // The older toolkit lies in Windows itself.
    let ways = [(w!("Microsoft.Internal.FrameworkUdk.dll"), "WinUIVisualDiagConnection"), (w!("Windows.UI.Xaml.dll"), "VisualDiagConnection")];
    // Some have both, and it is not known which of them paints their windows.
    let done = ways.into_iter().any(|(m, door)| {
        let Some(f) = GetModuleHandleW(m).ok().and_then(|m| GetProcAddress(m, s!("InitializeXamlDiagnosticsEx"))) else { return false };
        let r = ask(std::mem::transmute::<unsafe extern "system" fn() -> isize, Start>(f), door, 3);
        say!("enter {door} {r:?}");
        r != ERROR_NOT_FOUND.to_hresult()
    });
    ASKED.store(done, Relaxed);
    done
}
/// The last folder of an Explorer that has nothing else to do is closed. While somebody listens to its parts it would
/// never end, and every folder would leave its hundred megabytes behind.
pub fn end() {
    let _ = std::thread::Builder::new().spawn(|| {
        let ear = EAR.lock().ok().and_then(|mut e| e.take());
        let tree = TREE.lock().ok().and_then(|mut t| t.take());
        if let Some(e) = ear {
            let r = unsafe { e.0.UnadviseVisualTreeChange(e.1.as_raw()) };
            say!("unadvise {r:?}");
        }
        drop(tree);
        if let Ok(mut p) = PAGES.lock() {
            p.clear();
        }
        ASKED.store(false, Relaxed);
    });
}
/// How long a new page is left alone.
const APART: std::time::Duration = std::time::Duration::from_millis(600);
/// Let go of the Settings entirely, and come back a little later. To stop listening is not enough, nothing may be held.
pub fn apart() {
    static AWAY: AtomicBool = AtomicBool::new(false);
    if AWAY.swap(true, Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new().spawn(|| {
        let ear = EAR.lock().ok().and_then(|mut e| e.take());
        let tree = TREE.lock().ok().and_then(|mut t| t.take());
        if let Some(e) = &ear {
            let r = unsafe { e.0.UnadviseVisualTreeChange(e.1.as_raw()) };
            say!("apart {r:?}");
        }
        drop((ear, tree));
        std::thread::sleep(APART);
        AWAY.store(false, Relaxed);
        crate::rooms::over();
        let f = unsafe { GetModuleHandleW(w!("Windows.UI.Xaml.dll")).ok().and_then(|m| GetProcAddress(m, s!("InitializeXamlDiagnosticsEx"))) };
        if let Some(f) = f {
            let r = unsafe { ask(std::mem::transmute::<unsafe extern "system" fn() -> isize, Start>(f), "VisualDiagConnection", 8) };
            say!("back {r:?}");
        }
    });
}
/// Nobody came, though a door was open: the next `enter` asks once more.
pub fn not_yet() {
    ASKED.store(false, Relaxed);
}
/// Knock at so many doors.
unsafe fn ask(f: Start, name: &str, doors: u32) -> HRESULT {
    let mut path = [0u16; 512];
    let n = GetModuleFileNameW(Some(HMODULE(crate::SELF.load(Relaxed) as _)), &mut path) as usize;
    if n == 0 || n >= path.len() {
        return E_FAIL;
    }
    let pid = std::process::id();
    // Which of the doors is open is not known.
    let mut r = S_OK;
    for i in 1..=doors {
        let door = HSTRING::from(format!("{name}{i}"));
        r = f(PCWSTR(door.as_ptr()), pid, w!(""), PCWSTR(path.as_ptr()), ID, PCWSTR::null());
        if r != ERROR_NOT_FOUND.to_hresult() {
            break;
        }
    }
    r
}
pub fn again(on: bool) {
    ON.store(on, Relaxed);
}
/// The glass is as dark as this from now on. For the parts of the calling thread; others hear it on theirs.
pub unsafe fn tint(a: u8) {
    TINT.store(a, Relaxed);
    if !ON.load(Relaxed) {
        return;
    }
    let me = GetCurrentThreadId();
    let mine: Vec<Handle> = PAGES.try_lock().map(|p| p.iter().filter(|p| p.1 == me).map(|p| p.0).collect()).unwrap_or_default();
    for h in mine {
        background(h, a);
    }
}
