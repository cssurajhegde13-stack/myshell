//! Lets chosen Windows libraries call our functions instead of the ones they are linked to. Only their tables of links are
//! changed, not a single instruction, and only of the libraries that draw folder windows.
use std::ffi::{c_void, CStr};
use std::sync::Mutex;
use windows::core::PCSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::LibraryLoader::GetProcAddress;
use windows::Win32::System::Memory::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::System::Threading::GetCurrentProcess;

pub struct Link {
    pub name: &'static CStr,
    pub ours: *const c_void,
    /// The real one.
    pub theirs: *const c_void,
}
/// An entry of the table of libraries that are loaded when they are needed.
#[repr(C)]
struct Delayed {
    flags: u32,
    name: u32,
    module: u32,
    slots: u32,
    names: u32,
    rest: [u32; 3],
}
/// What was changed: the place, and what stood there.
static CHANGED: Mutex<Vec<(usize, usize)>> = Mutex::new(vec![]);

pub fn real(lib: HMODULE, name: PCSTR) -> *const c_void {
    unsafe { GetProcAddress(lib, name).map_or(std::ptr::null(), |f| f as *const c_void) }
}
/// All loaded libraries.
pub fn loaded() -> Vec<HMODULE> {
    let mut all = vec![HMODULE::default(); 2048];
    let mut need = 0;
    if unsafe { EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), (all.len() * size_of::<HMODULE>()) as u32, &mut need) }.is_err() {
        return vec![];
    }
    all.truncate(need as usize / size_of::<HMODULE>());
    all
}
/// The name of one in lower case.
pub fn name(m: HMODULE) -> String {
    let mut n = [0u16; 128];
    let c = unsafe { GetModuleBaseNameW(GetCurrentProcess(), Some(m), &mut n) } as usize;
    String::from_utf16_lossy(n.get(..c).unwrap_or(&[])).to_lowercase()
}

unsafe fn put(slot: *mut usize, v: usize) -> bool {
    let mut old = PAGE_PROTECTION_FLAGS::default();
    if VirtualProtect(slot as _, 8, PAGE_READWRITE, &mut old).is_err() {
        return false;
    }
    std::ptr::write_volatile(slot, v);
    let _ = VirtualProtect(slot as _, 8, old, &mut old);
    true
}

/// Change these links of a library. Doing it twice does nothing. Returns how many were changed.
pub fn change(lib: HMODULE, links: &[Link]) -> usize {
    let Ok(mut changed) = CHANGED.lock() else { return 0 };
    edit(lib, links, |slot, was| changed.push((slot, was)))
}
/// The same, and `restore` leaves them.
pub fn for_good(lib: HMODULE, links: &[Link]) -> usize {
    edit(lib, links, |_, _| {})
}
fn edit(lib: HMODULE, links: &[Link], mut changed: impl FnMut(usize, usize)) -> usize {
    let mut n = 0;
    unsafe {
        let base = lib.0 as usize;
        let dos = &*(base as *const IMAGE_DOS_HEADER);
        if dos.e_magic != IMAGE_DOS_SIGNATURE {
            return 0;
        }
        let nt = &*((base + dos.e_lfanew as usize) as *const IMAGE_NT_HEADERS64);
        let dir = |i: IMAGE_DIRECTORY_ENTRY| nt.OptionalHeader.DataDirectory[i.0 as usize].VirtualAddress as usize;
        let mut table = |names: usize, slots: usize| {
            if names == 0 || slots == 0 {
                return;
            }
            let (mut name, mut slot) = ((base + names) as *const usize, (base + slots) as *mut usize);
            while *name != 0 {
                // By name; the few without one are found by where they lead.
                let text = (*name >> 63 == 0).then(|| CStr::from_ptr((base + *name + 2) as *const i8));
                let hit = links.iter().find(|l| !l.theirs.is_null() && (text == Some(l.name) || *slot == l.theirs as usize));
                if let Some(l) = hit {
                    if *slot != l.ours as usize {
                        let was = *slot;
                        if put(slot, l.ours as usize) {
                            changed(slot as usize, was);
                            n += 1;
                        }
                    }
                }
                (name, slot) = (name.add(1), slot.add(1));
            }
        };
        let mut at = dir(IMAGE_DIRECTORY_ENTRY_IMPORT);
        while at != 0 {
            let d = &*((base + at) as *const IMAGE_IMPORT_DESCRIPTOR);
            if d.FirstThunk == 0 {
                break;
            }
            table(d.Anonymous.OriginalFirstThunk as usize, d.FirstThunk as usize);
            at += size_of::<IMAGE_IMPORT_DESCRIPTOR>();
        }
        let mut at = dir(IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT);
        while at != 0 {
            let d = &*((base + at) as *const Delayed);
            if d.name == 0 {
                break;
            }
            table(d.names as usize, d.slots as usize);
            at += size_of::<Delayed>();
        }
    }
    n
}
/// Put everything back.
pub fn restore() {
    let Ok(mut changed) = CHANGED.lock() else { return };
    for (slot, was) in changed.drain(..) {
        unsafe {
            put(slot as *mut usize, was);
        }
    }
}
