//! What is behind our window, as it is: sharp, live, and ours to bend. The brush Windows documents for this only
//! comes heavily blurred. What is used here is what the system's own task view is made of, found by number instead of
//! by name, so every step may fail; then there is no such picture and the glass is made without.
use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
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
#[derive(Clone, Debug)]
pub struct Ask {
    id: isize,
    /// Our own windows, which are not to be seen in it.
    without: Vec<isize>,
    /// Nor this one and all that is above it.
    under: Option<isize>,
    /// The screen: left, top, width, height.
    screen: (i32, i32, i32, i32),
    /// Where on the desktop somebody looks through it.
    places: Arc<Mutex<Vec<RECT>>>,
    /// What was found the last time.
    last: Arc<Mutex<Last>>,
}
impl PartialEq for Ask {
    fn eq(&self, o: &Ask) -> bool {
        (self.id, &self.without, self.under, self.screen) == (o.id, &o.without, o.under, o.screen)
    }
}

/// A window that can be seen through the glass, and where it is.
type Shown = (isize, [i32; 4]);
/// A new picture makes Windows draw every lens again, which takes as long as several pictures of the screen. So there is
/// none if nothing behind the glass has changed, as when a menu opens in front of it.
#[derive(Debug, Default)]
struct Last {
    shown: Option<Vec<Shown>>,
    at: Option<Instant>,
    /// It was looked at once more when all was quiet: Windows may not have been done the first time.
    sure: bool,
}
/// By then Windows has a window where it says it is.
const DONE: Duration = Duration::from_millis(60);
impl Last {
    /// Whether a new picture is needed.
    fn differs(&mut self, shown: Vec<Shown>, now: Instant) -> bool {
        if self.shown.as_ref() != Some(&shown) {
            *self = Last { shown: Some(shown), at: Some(now), sure: false };
            return true;
        }
        !self.sure && self.at.is_some_and(|t| now - t >= DONE) && {
            self.sure = true;
            true
        }
    }
}

fn meet(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}
fn holds(a: &RECT, b: &RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}
/// Which of these windows, the topmost first, can be seen at these places: where they are, and whether nothing shines
/// through them.
fn seen(places: &[RECT], windows: impl Iterator<Item = Option<(RECT, bool)>>) -> Vec<bool> {
    let mut open = places.to_vec();
    let look = |w: Option<(RECT, bool)>| {
        let Some((r, solid)) = w.filter(|(r, _)| open.iter().any(|p| meet(p, r))) else { return false };
        if solid {
            open.retain(|p| !holds(&r, p));
        }
        true
    };
    windows.map(look).collect()
}
/// Where a window is, and whether nothing shines through it. `None` if there is nothing to see of it.
fn place(h: HWND) -> Option<(RECT, bool)> {
    unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        // What lets every click through is a shadow, or the drawings of some helper, as large as the screen and mostly empty.
        if style.contains(WS_EX_TRANSPARENT) || cloaked != 0 || IsIconic(h).as_bool() {
            return None;
        }
        // Without the frame nobody sees, which reaches a few pixels further.
        let mut r = RECT::default();
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            GetWindowRect(h, &mut r).ok()?;
        }
        // Folder windows can be made of glass, too.
        let mut class = [0u16; 32];
        let n = GetClassNameW(h, &mut class) as usize;
        let folder = String::from_utf16_lossy(&class[..n]) == "CabinetWClass";
        Some((r, !folder && !style.contains(WS_EX_LAYERED)))
    }
}

impl Ask {
    /// Look again where the windows are. Takes about two milliseconds; any thread will do.
    pub fn again(&self) -> bool {
        let Some(update) = call(164) else { return false };
        let (x, y, w, h) = self.screen;
        let mut without: Vec<HWND> = self.without.iter().map(|h| HWND(*h as _)).collect();
        // Kept to the end: two at a time could leave the older answer standing.
        let mut places = self.places.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = self.under {
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(HWND(h as _), &mut r) };
            *places = vec![r];
        }
        let mut next = self.under.map(|h| HWND(h as _));
        // The order may change on the way, so there has to be an end.
        for _ in 0..2000 {
            let Some(h) = next else { break };
            if unsafe { IsWindowVisible(h) }.as_bool() && !without.contains(&h) {
                without.push(h);
            }
            next = unsafe { GetWindow(h, GW_HWNDPREV) }.ok().filter(|h| !h.is_invalid());
        }
        // Every window in the picture is drawn again for each of the hundreds of pieces that a lens is made of, seen or
        // not, and that for every picture on the screen. So only those are in it that can be seen through the glass.
        let after = |h: &HWND| unsafe { GetWindow(*h, GW_HWNDNEXT) }.ok().filter(|h| !h.is_invalid());
        let first = unsafe { GetTopWindow(None) }.ok();
        let others: Vec<HWND> = std::iter::successors(first, after).take(4000).filter(|h| unsafe { IsWindowVisible(*h) }.as_bool() && !without.contains(h)).collect();
        let at: Vec<_> = others.iter().map(|h| place(*h)).collect();
        let shown = seen(&places, at.iter().copied());
        let now = others.iter().zip(&at).zip(&shown).filter(|(_, s)| **s);
        let now = now.filter_map(|((h, p), _)| p.map(|(r, _)| (h.0 as isize, [r.left, r.top, r.right, r.bottom]))).collect();
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if !last.differs(now, Instant::now()) {
            return true;
        }
        without.extend(others.iter().zip(shown).filter(|(_, s)| !s).map(|(h, _)| *h));
        let (from, size) = (RECT { left: x, top: y, right: x + w, bottom: y + h }, SIZE { cx: w, cy: h });
        unsafe {
            let update = std::mem::transmute::<unsafe extern "system" fn() -> isize, Update>(update);
            let fine = update(self.id, std::ptr::null(), 0, without.as_ptr(), without.len() as u32, &from, &size, 1).is_ok();
            if !fine {
                *last = Last::default();
            }
            fine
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
            let whole = RECT { left: screen.0, top: screen.1, right: screen.0 + screen.2, bottom: screen.1 + screen.3 };
            let ask = Ask { id, without, under, screen, places: Arc::new(Mutex::new(vec![whole])), last: Default::default() };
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
    /// Where glass is on this screen, in its pixels: left, top, right, bottom.
    pub fn look_at(&self, places: &[(i32, i32, i32, i32)]) {
        let (x, y, ..) = self.ask.screen;
        let new: Vec<RECT> = places.iter().map(|p| RECT { left: x + p.0, top: y + p.1, right: x + p.2, bottom: y + p.3 }).collect();
        let was = std::mem::replace(&mut *self.ask.places.lock().unwrap_or_else(|e| e.into_inner()), new.clone());
        if was != new {
            self.ask.again();
        }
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

/// Two pictures: one for the bar and one for what opens over the windows. With only one, every piece of the bar would
/// draw the windows behind a panel.
pub struct Both {
    pub low: Behind,
    pub high: Behind,
}
impl Both {
    pub fn new(c: &Compositor, show: isize, input: isize, screen: (i32, i32, i32, i32)) -> Option<Both> {
        Some(Both { low: Behind::new(c, show, input, screen)?, high: Behind::new(c, show, input, screen)? })
    }
    pub fn holds(&self) -> bool {
        self.low.holds() && self.high.holds()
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_changed_behind_the_glass_makes_a_new_picture() {
        let (mut l, t) = (Last::default(), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        let (a, moved) = ((1, [0, 0, 9, 9]), (1, [5, 0, 14, 9]));
        assert!(l.differs(vec![a], t));
        assert!(!l.differs(vec![a], ms(10)));
        // Once more when it is quiet, and then no longer.
        assert!(l.differs(vec![a], ms(90)) && !l.differs(vec![a], ms(200)) && !l.differs(vec![a], ms(9000)));
        assert!(l.differs(vec![moved], ms(9001)) && l.differs(vec![(2, a.1), moved], ms(9002)) && l.differs(vec![moved, (2, a.1)], ms(9003)));
        assert!(l.differs(vec![], ms(9004)));
    }
    #[test]
    fn only_what_reaches_under_the_glass_counts() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let bar = r(0, 1030, 1920, 1076);
        assert!(!meet(&bar, &r(0, 0, 1920, 1022)) && !meet(&bar, &r(0, 0, 1920, 1030)));
        assert!(meet(&bar, &r(0, 0, 1920, 1031)) && meet(&bar, &r(500, 900, 700, 1060)) && meet(&bar, &r(-9, -9, 1929, 1089)));
        assert!(!meet(&bar, &r(1920, 900, 2500, 1080)));
        let panel = r(500, 200, 900, 1076);
        let (max, small, wide) = (r(0, 0, 1920, 1080), r(600, 300, 700, 400), r(0, 0, 1920, 1022));
        // Nothing under a window that fills the place; everything under one that shines through or leaves some of it free.
        assert_eq!(seen(&[panel], [Some((small, true)), None, Some((max, true)), Some((small, true))].into_iter()), [true, false, true, false]);
        assert_eq!(seen(&[panel], [Some((max, false)), Some((wide, true)), Some((small, true))].into_iter()), [true, true, true]);
        assert_eq!(seen(&[bar], [Some((wide, true)), Some((max, true)), Some((max, true))].into_iter()), [false, true, false]);
        assert_eq!(seen(&[], [Some((max, true))].into_iter()), [false]);
    }
}
