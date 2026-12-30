//! The upper part of a folder window is made with another toolkit, which can be asked for its parts the way developer
//! tools do it. Parts that only paint a background are told to paint none.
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

type Handle = u64;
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
    parent: Handle,
    child: Handle,
    index: u32,
}
#[repr(C)]
pub struct Element {
    handle: Handle,
    source: Source,
    kind: *const u16,
    name: *const u16,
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
unsafe trait ICallback: IUnknown {
    unsafe fn OnVisualTreeChange(&self, relation: Relation, element: Element, mutation: i32) -> HRESULT;
}
#[interface("BAD9EB88-AE77-4397-B948-5FA2DB0A19EA")]
unsafe trait ICallback2: ICallback {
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

fn text(s: *const u16) -> String {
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
        if let Ok(mut t) = TREE.lock() {
            *t = Some(Tree(tree.clone()));
        }
        let tree = Tree(tree);
        // On a thread of its own, or Explorer may wait for itself.
        let _ = std::thread::Builder::new().spawn(move || {
            let tree = tree;
            let w: ICallback2 = Watcher { kinds: Mutex::default() }.into();
            let r = crate::timed("advise", || unsafe { tree.0.AdviseVisualTreeChange(w.as_raw()) });
            say!("advise {r:?}");
            // It is wanted as long as Explorer runs.
            std::mem::forget(w);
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
    type Start = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;
    let Some(f) = GetModuleHandleW(w!("Microsoft.Internal.FrameworkUdk.dll")).ok().and_then(|m| GetProcAddress(m, s!("InitializeXamlDiagnosticsEx"))) else {
        ASKED.store(false, Relaxed);
        return;
    };
    let f: Start = std::mem::transmute(f);
    let mut path = [0u16; 512];
    let n = GetModuleFileNameW(Some(HMODULE(crate::SELF.load(Relaxed) as _)), &mut path) as usize;
    if n == 0 || n >= path.len() {
        return;
    }
    ON.store(true, Relaxed);
    let pid = std::process::id();
    // Which of the doors is open is not known.
    let mut r = S_OK;
    for i in 1..=10_000 {
        let door = HSTRING::from(format!("WinUIVisualDiagConnection{i}"));
        r = f(PCWSTR(door.as_ptr()), pid, w!(""), PCWSTR(path.as_ptr()), ID, PCWSTR::null());
        if r != ERROR_NOT_FOUND.to_hresult() {
            break;
        }
    }
    say!("toolbar {r:?}");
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
