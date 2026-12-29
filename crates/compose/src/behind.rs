//! What is behind our window, as it is: sharp, live, and ours to bend. The brush Windows documents for this only
//! comes heavily blurred. What is used here is what the system's own task view is made of, found by number instead of
//! by name, so every step may fail; then there is no such picture and the glass is made without.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

type Create = unsafe extern "system" fn(HWND, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;
type Update = unsafe extern "system" fn(isize, *const HWND, u32, *const HWND, u32, *const RECT, *const SIZE, u32) -> HRESULT;
type SetAttribute = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
#[repr(C)]
struct Attribute {
    which: u32,
    data: *const c_void,
    size: u32,
}

#[interface("22118adf-23f1-4801-bcfa-66cbf48cc51b")]
unsafe trait IFactoryPartner: IUnknown {
    unsafe fn iids(&self, n: *mut u32, out: *mut *mut GUID) -> HRESULT;
    unsafe fn name(&self, out: *mut *mut c_void) -> HRESULT;
    unsafe fn trust(&self, out: *mut i32) -> HRESULT;
    unsafe fn create_interop(&self, device: *mut c_void, callback: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
}
const PARTNER: GUID = GUID::from_u128(0xe7894c70_af56_4f52_b382_4b3cd263dc6f);

/// The usual compositor, which also takes in visuals made by the window manager. `None` where there is no such thing.
pub fn compositor() -> Option<Compositor> {
    unsafe {
        let f = factory::<Compositor, IFactoryPartner>().ok()?;
        let mut out = std::ptr::null_mut();
        f.create_interop(std::ptr::null_mut(), std::ptr::null_mut(), &PARTNER, &mut out).ok().ok()?;
        if out.is_null() {
            return None;
        }
        let c: Compositor = IUnknown::from_raw(out).cast().ok()?;
        c.cast::<IDCompositionDesktopDevice>().ok()?;
        Some(c)
    }
}

/// The desktop itself, which is not among the windows. A picture of one window, as large as the screen.
struct Desktop {
    win: HWND,
    id: isize,
    visual: IUnknown,
}
impl Desktop {
    fn new(dev: &IDCompositionDesktopDevice, ours: HWND, (x, y, w, h): (i32, i32, i32, i32)) -> Option<Desktop> {
        unsafe {
            let win = FindWindowW(w!("Progman"), None).ok()?;
            let mut all = RECT::default();
            GetWindowRect(win, &mut all).ok()?;
            let (x, y) = (x - all.left, y - all.top);
            const ENABLE_3D: u32 = 0x400_0000;
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                rcDestination: RECT { left: 0, top: 0, right: w, bottom: h },
                rcSource: RECT { left: x, top: y, right: x + w, bottom: y + h },
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            let (mut v, mut id) = (std::ptr::null_mut(), 0);
            crate::thumbs::shared()?(ours, win, 2, &p, dev.as_raw(), &mut v, &mut id).ok().ok()?;
            (!v.is_null()).then(|| Desktop { win, id, visual: IUnknown::from_raw(v) })
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

pub struct Behind {
    /// As large as the screen, in its pixels. Not to be shown itself.
    pub(crate) visual: Visual,
    ask: Ask,
    desktop: Desktop,
}

/// Every window's content is live, but where they are is only looked up when somebody asks.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    id: isize,
    /// Our own windows, which are not to be seen in it.
    without: Vec<isize>,
    /// Nor this one and all that is above it.
    under: Option<isize>,
    /// The screen: left, top, width, height.
    screen: (i32, i32, i32, i32),
}

impl Ask {
    /// Look again where the windows are. Takes about two milliseconds; any thread will do.
    pub fn again(&self) -> bool {
        let Some(update) = call(164) else { return false };
        let (x, y, w, h) = self.screen;
        let mut without: Vec<HWND> = self.without.iter().map(|h| HWND(*h as _)).collect();
        let mut next = self.under.map(|h| HWND(h as _));
        // The order may change on the way, so there has to be an end.
        for _ in 0..2000 {
            let Some(h) = next else { break };
            if unsafe { IsWindowVisible(h) }.as_bool() && !without.contains(&h) {
                without.push(h);
            }
            next = unsafe { GetWindow(h, GW_HWNDPREV) }.ok().filter(|h| !h.is_invalid());
        }
        let (from, size) = (RECT { left: x, top: y, right: x + w, bottom: y + h }, SIZE { cx: w, cy: h });
        unsafe {
            let update = std::mem::transmute::<unsafe extern "system" fn() -> isize, Update>(update);
            update(self.id, std::ptr::null(), 0, without.as_ptr(), without.len() as u32, &from, &size, 1).is_ok()
        }
    }
}

fn call(number: usize) -> FARPROC {
    unsafe { GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(number as _)) }
}

impl Behind {
    /// What is behind `show` on the screen it covers.
    pub fn new(c: &Compositor, show: isize, input: isize, screen: (i32, i32, i32, i32)) -> Option<Behind> {
        Behind::make(c, show, vec![show, input], None, screen)
    }
    /// What is behind `over`, for `show`, which lies right under it.
    pub fn under(c: &Compositor, show: isize, over: isize, screen: (i32, i32, i32, i32)) -> Option<Behind> {
        Behind::make(c, show, vec![show], Some(over), screen)
    }
    fn make(c: &Compositor, show: isize, without: Vec<isize>, under: Option<isize>, screen: (i32, i32, i32, i32)) -> Option<Behind> {
        // Both numbers have meant something else before Windows 11.
        if !(22000..).contains(&build()) {
            return None;
        }
        unsafe {
            let dev = c.cast::<IDCompositionDesktopDevice>().ok()?;
            let win = HWND(show as _);
            // Without this mark the window may not have such a picture.
            let set = GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, s!("SetWindowCompositionAttribute"))?;
            let set = std::mem::transmute::<unsafe extern "system" fn() -> isize, SetAttribute>(set);
            let on = BOOL(1);
            let _ = set(win, &mut Attribute { which: 13, data: &on as *const _ as _, size: 4 });
            let desktop = Desktop::new(&dev, win, screen)?;
            let create = std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(call(163)?);
            let (mut v, mut id) = (std::ptr::null_mut(), 0);
            create(win, dev.as_raw(), &mut v, &mut id).ok().ok()?;
            if v.is_null() {
                return None;
            }
            let v = IUnknown::from_raw(v);
            let ask = Ask { id, without, under, screen };
            let made = (|| -> Result<Visual> {
                let host = dev.CreateVisual()?;
                // The windows, then the desktop under them.
                host.AddVisual(&v.cast::<IDCompositionVisual>()?, false, None)?;
                host.AddVisual(&desktop.visual.cast::<IDCompositionVisual>()?, false, &v.cast::<IDCompositionVisual>()?)?;
                let host: Visual = host.cast()?;
                host.SetSize(Vector2 { X: screen.2 as f32, Y: screen.3 as f32 })?;
                Ok(host)
            })();
            match made {
                Ok(visual) if ask.again() => Some(Behind { visual, ask, desktop }),
                _ => {
                    let _ = DwmUnregisterThumbnail(id);
                    None
                }
            }
        }
    }
    /// Not once Explorer has started again: that is another desktop.
    pub fn holds(&self) -> bool {
        unsafe { IsWindow(Some(self.desktop.win)) }.as_bool()
    }
    pub fn ask(&self) -> Ask {
        self.ask.clone()
    }
}
impl Drop for Behind {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.ask.id);
        }
    }
}

fn build() -> u32 {
    #[repr(C)]
    struct Version(u32, u32, u32, u32, u32, [u16; 128]);
    let mut v = Version(std::mem::size_of::<Version>() as u32, 0, 0, 0, 0, [0; 128]);
    unsafe {
        let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("RtlGetVersion"))) else { return 0 };
        let f = std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(*mut Version) -> i32>(f);
        f(&mut v);
    }
    v.3
}
