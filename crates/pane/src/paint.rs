//! Painting of the folder list, the tree and the scroll bars. All of it is old: it paints colours without saying how
//! transparent they are, and Windows takes black for clear. So backgrounds become black, and text gets its transparency here.
use crate::letters::{self, Ours};
use crate::links::{self, Link};
use std::cell::{Cell, RefCell};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// The folder window of this thread, if it is glass.
    static WINDOW: Cell<isize> = const { Cell::new(0) };
    /// The windows that are being painted, the innermost last.
    static PAINTING: RefCell<Vec<isize>> = const { RefCell::new(vec![]) };
    /// Pictures in memory that belong to a window.
    static BUFFERS: RefCell<Vec<(isize, isize)>> = const { RefCell::new(vec![]) };
    /// The colours Explorer uses for backgrounds.
    static GROUNDS: RefCell<Vec<u32>> = const { RefCell::new(vec![]) };
    /// What is painted instead of them: black that lets most of what is behind through.
    static GROUND: Cell<(u8, isize)> = const { Cell::new((0, 0)) };
}

pub fn begin() {
    unsafe {
        let _ = BufferedPaintInit();
    }
}
pub unsafe fn enter(h: HWND) {
    let _ = BufferedPaintInit();
    WINDOW.set(h.0 as isize);
    let mut v = vec![GetSysColor(COLOR_WINDOW)];
    for (class, part) in
        [(w!("DarkMode::ItemsView"), 0), (w!("DarkMode::ExplorerNavPane"), 0), (w!("DarkMode::ExplorerStatusBar"), 0), (w!("DarkMode::ReadingPane"), 1), (w!("DarkMode::ProperTree"), 2)]
    {
        let t = OpenThemeData(None, class);
        if !t.is_invalid() {
            if let Ok(c) = GetThemeColor(t, part, 0, TMT_FILLCOLOR) {
                v.push(c.0);
            }
            let _ = CloseThemeData(t);
        }
    }
    crate::say!("grounds {v:x?}");
    GROUNDS.replace(v);
}
pub fn leave() {
    WINDOW.set(0);
}

/// The window this is painted for, if it is part of a folder window made of glass.
unsafe fn target(dc: HDC) -> Option<HWND> {
    let top = WINDOW.get();
    if top == 0 {
        return None;
    }
    let mut h = WindowFromDC(dc);
    if h.is_invalid() {
        let of = BUFFERS.try_with(|b| b.try_borrow().ok()?.iter().find(|b| b.0 == dc.0 as isize).map(|b| b.1)).ok().flatten();
        let now = || PAINTING.try_with(|p| p.try_borrow().ok()?.last().copied()).ok().flatten();
        h = HWND(of.or_else(now)? as _);
    }
    (GetAncestor(h, GA_ROOT).0 as isize == top).then_some(h)
}
fn ground(c: COLORREF) -> bool {
    GROUNDS.with(|g| g.try_borrow().is_ok_and(|g| g.contains(&c.0)))
}
unsafe fn ground_brush(dc: HDC, b: HBRUSH) -> bool {
    if b.0 as usize == COLOR_WINDOW.0 as usize + 1 {
        return true;
    }
    if std::ptr::eq(b.0, GetStockObject(DC_BRUSH).0) {
        return ground(GetDCBrushColor(dc));
    }
    let mut l = LOGBRUSH::default();
    GetObjectW(b.into(), size_of::<LOGBRUSH>() as i32, Some(&mut l as *mut _ as _)) != 0 && l.lbStyle == BS_SOLID && ground(l.lbColor)
}
/// Where one types, the blinking line only turns colours around and needs something solid behind it.
unsafe fn edit(h: HWND) -> bool {
    let mut n = [0u16; 8];
    let c = GetClassNameW(h, &mut n) as usize;
    n.get(..c).is_some_and(|n| String::from_utf16_lossy(n).eq_ignore_ascii_case("edit"))
}
fn black() -> HBRUSH {
    let (_, b) = GROUND.get();
    HBRUSH(if b != 0 { b as _ } else { unsafe { GetStockObject(BLACK_BRUSH).0 } })
}
/// How dark the glass is below the letters. A plain brush has no transparency, but one made of a picture keeps it.
pub unsafe fn tint(a: u8) {
    if GROUND.get().0 == a {
        return;
    }
    let i =
        BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 8, biHeight: 8, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let Ok(m) = CreateDIBSection(None, &i, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
    std::slice::from_raw_parts_mut(bits as *mut u32, 64).fill((a as u32) << 24);
    let b = CreatePatternBrush(m);
    let _ = DeleteObject(m.into());
    let was = GROUND.replace((a, b.0 as isize)).1;
    if was != 0 {
        let _ = DeleteObject(HGDIOBJ(was as _));
    }
}

/// Paint with transparency: `f` gets the pixels of `r`, premultiplied, and how many there are in a row.
unsafe fn pixels(dc: HDC, r: &RECT, before: impl FnOnce(HDC) -> bool, f: impl FnOnce(&mut [RGBQUAD], usize, usize, usize)) -> bool {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return false;
    }
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let p = BP_PAINTPARAMS { cbSize: size_of::<BP_PAINTPARAMS>() as u32, dwFlags: BPPF_ERASE | BPPF_NOCLIP, pBlendFunction: &blend, ..Default::default() };
    let mut mem = HDC::default();
    let b = BeginBufferedPaint(dc, r, BPBF_TOPDOWNDIB, Some(&p), &mut mem);
    if b == 0 {
        return false;
    }
    let (mut bits, mut row) = (std::ptr::null_mut(), 0);
    let ok = before(mem) && GdiFlush().as_bool() && GetBufferedPaintBits(b, &mut bits, &mut row).is_ok() && !bits.is_null();
    if ok {
        let all = std::slice::from_raw_parts_mut(bits, row as usize * h as usize);
        f(all, row as usize, w as usize, h as usize);
    }
    let _ = EndBufferedPaint(b, ok);
    ok
}
fn px(c: COLORREF, a: u32) -> RGBQUAD {
    let part = |s: u32| ((c.0 >> s & 255) * a / 255) as u8;
    RGBQUAD { rgbRed: part(0), rgbGreen: part(8), rgbBlue: part(16), rgbReserved: a as u8 }
}
/// A shape with round corners.
unsafe fn pill(dc: HDC, r: &RECT, q: f32, c: COLORREF, a: u32) -> bool {
    pixels(
        dc,
        r,
        |_| true,
        |all, row, w, h| {
            let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
            let q = q.min(hw).min(hh);
            for (y, line) in all.chunks_mut(row).enumerate() {
                for (x, p) in line.iter_mut().take(w).enumerate() {
                    let dx = (x as f32 + 0.5 - hw).abs() - hw + q;
                    let dy = (y as f32 + 0.5 - hh).abs() - hh + q;
                    let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - q;
                    *p = px(c, (a as f32 * (0.5 - d).clamp(0.0, 1.0)) as u32);
                }
            }
        },
    )
}

unsafe extern "system" fn begin_paint(h: HWND, p: *mut PAINTSTRUCT) -> HDC {
    if WINDOW.get() != 0 {
        PAINTING.with(|v| {
            v.try_borrow_mut()
                .map(|mut v| {
                    if v.len() < 16 {
                        v.push(h.0 as isize)
                    }
                })
                .ok()
        });
    }
    let dc = BeginPaint(h, p);
    if dc.is_invalid() {
        painted(h);
    }
    dc
}
fn painted(h: HWND) {
    PAINTING.with(|v| {
        if let Ok(mut v) = v.try_borrow_mut() {
            if let Some(i) = v.iter().rposition(|x| *x == h.0 as isize) {
                v.truncate(i);
            }
        }
    });
}
unsafe extern "system" fn end_paint(h: HWND, p: *const PAINTSTRUCT) -> BOOL {
    painted(h);
    EndPaint(h, p)
}
unsafe extern "system" fn create_dc(dc: HDC) -> HDC {
    let mem = CreateCompatibleDC(Some(dc));
    if WINDOW.get() != 0 && !mem.is_invalid() {
        let h = WindowFromDC(dc);
        if !h.is_invalid() {
            BUFFERS.with(|b| {
                b.try_borrow_mut()
                    .map(|mut b| {
                        if b.len() < 32 {
                            b.push((mem.0 as isize, h.0 as isize))
                        }
                    })
                    .ok()
            });
        }
    }
    mem
}
unsafe extern "system" fn delete_dc(dc: HDC) -> BOOL {
    BUFFERS.with(|b| b.try_borrow_mut().map(|mut b| b.retain(|b| b.0 != dc.0 as isize)).ok());
    DeleteDC(dc)
}
unsafe extern "system" fn fill_rect(dc: HDC, r: *const RECT, b: HBRUSH) -> i32 {
    if cfg!(feature = "log") && WINDOW.get() != 0 {
        let mut l = LOGBRUSH::default();
        GetObjectW(b.into(), size_of::<LOGBRUSH>() as i32, Some(&mut l as *mut _ as _));
        crate::say!("fill {:x} {:?} ground {} for {:?}", l.lbColor.0, r.as_ref().map(|r| (r.right - r.left, r.bottom - r.top)), ground_brush(dc, b), target(dc).is_some());
    }
    let b = match target(dc) {
        Some(h) if ground_brush(dc, b) && !edit(h) => black(),
        _ => b,
    };
    FillRect(dc, r, b)
}
unsafe extern "system" fn pat_blt(dc: HDC, x: i32, y: i32, w: i32, h: i32, op: ROP_CODE) -> BOOL {
    if op == PATCOPY && target(dc).is_some_and(|t| !edit(t)) && ground_brush(dc, HBRUSH(GetCurrentObject(dc, OBJ_BRUSH).0)) {
        let was = SelectObject(dc, black().into());
        let ok = PatBlt(dc, x, y, w, h, op);
        SelectObject(dc, was);
        return ok;
    }
    PatBlt(dc, x, y, w, h, op)
}

type TextOut = unsafe extern "system" fn(HDC, i32, i32, u32, *const RECT, *const u16, u32, *const i32) -> BOOL;
unsafe extern "system" fn text_out(dc: HDC, x: i32, y: i32, o: u32, r: *const RECT, s: *const u16, n: u32, dx: *const i32) -> BOOL {
    if let Some(h) = target(dc) {
        if !edit(h) {
            if let Some(ok) = text(dc, x, y, o, r, s, n, dx) {
                return ok;
            }
        }
    }
    plain_text(dc, x, y, o, r, s, n, dx)
}
#[allow(clippy::too_many_arguments)]
unsafe fn plain_text(dc: HDC, x: i32, y: i32, o: u32, r: *const RECT, s: *const u16, n: u32, dx: *const i32) -> BOOL {
    ExtTextOutW(dc, x, y, ETO_OPTIONS(o), (!r.is_null()).then_some(r), PCWSTR(s), n, (!dx.is_null()).then_some(dx))
}
#[allow(clippy::too_many_arguments)]
unsafe fn text(dc: HDC, x: i32, y: i32, o: u32, r: *const RECT, s: *const u16, n: u32, dx: *const i32) -> Option<BOOL> {
    let clip = r.as_ref();
    if o & ETO_OPAQUE.0 != 0 {
        let c = GetBkColor(dc);
        let b = if ground(c) { black() } else { CreateSolidBrush(c) };
        FillRect(dc, clip?, b);
        if b != black() {
            let _ = DeleteObject(b.into());
        }
    }
    if s.is_null() || n == 0 {
        return Some(TRUE);
    }
    let align = GetTextAlign(dc).0;
    if align & TA_UPDATECP.0 != 0 {
        return None;
    }
    // Letters that are given by their number are those of one font only.
    let ours = letters::chosen(dc).filter(|_| o & ETO_GLYPH_INDEX.0 == 0).and_then(|f| letters::ours(dc, &f));
    let was = ours.map(|o| SelectObject(dc, o.font.into()));
    let mut size = SIZE::default();
    let measured = if o & ETO_GLYPH_INDEX.0 != 0 {
        GetTextExtentPointI(dc, std::slice::from_raw_parts(s, n as usize), &mut size)
    } else {
        GetTextExtentPoint32W(dc, std::slice::from_raw_parts(s, n as usize), &mut size)
    };
    if let Some(w) = was {
        SelectObject(dc, w);
    }
    if !measured.as_bool() {
        return None;
    }
    // How far apart they are was found out for the other font.
    let dx = if ours.is_some() { std::ptr::null() } else { dx };
    if !dx.is_null() && o & ETO_PDY.0 == 0 {
        size.cx = size.cx.max(std::slice::from_raw_parts(dx, n as usize).iter().sum());
    }
    let y = y + ours.map_or(0, |o| if align & TA_BASELINE.0 == TA_BASELINE.0 { 0 } else { o.lower[if align & TA_BOTTOM.0 != 0 { 2 } else { 0 }] });
    let (mut l, mut t) = (x, y);
    if align & TA_BASELINE.0 == TA_BASELINE.0 {
        let mut m = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut m);
        t -= m.tmAscent;
    } else if align & TA_BOTTOM.0 != 0 {
        t -= size.cy;
    }
    if align & TA_CENTER.0 == TA_CENTER.0 {
        l -= size.cx / 2;
    } else if align & TA_RIGHT.0 != 0 {
        l -= size.cx;
    }
    // Slanted letters reach out a little.
    let mut area = RECT { left: l - REACH, top: t - REACH, right: l + size.cx + REACH + 2, bottom: t + size.cy + REACH };
    if o & ETO_CLIPPED.0 != 0 {
        let all = area;
        if !IntersectRect(&mut area, &all, clip?).as_bool() {
            return Some(TRUE);
        }
    }
    letters(dc, &area, GetTextColor(dc), ours, |mem| plain_text(mem, x, y, o & !ETO_OPAQUE.0, r, s, n, dx).as_bool()).then_some(TRUE)
}
/// Text with transparency: `draw` writes it in white on black, which tells how much of each pixel is covered.
unsafe fn letters(dc: HDC, area: &RECT, col: COLORREF, ours: Option<Ours>, draw: impl FnOnce(HDC) -> bool) -> bool {
    pixels(
        dc,
        area,
        |mem| {
            let font = SelectObject(mem, ours.map_or(GetCurrentObject(dc, OBJ_FONT), |o| o.font.into()));
            SetTextAlign(mem, TEXT_ALIGN_OPTIONS(GetTextAlign(dc).0));
            SetBkMode(mem, TRANSPARENT);
            SetTextColor(mem, COLORREF(0xffffff));
            let ok = draw(mem);
            SelectObject(mem, font);
            ok
        },
        |all, row, w, h| {
            let light = (col.0 & 255) * 299 + (col.0 >> 8 & 255) * 587 + (col.0 >> 16 & 255) * 114 >= 128_000;
            let glow = glow(all, row, w, h);
            let under = if light { 0 } else { 255 };
            for (p, g) in all.chunks_mut(row).flat_map(|l| l.iter_mut().take(w)).zip(glow) {
                let much = (p.rgbBlue as u32 + 2 * p.rgbGreen as u32 + p.rgbRed as u32) / 4;
                // Thin light letters look thinner still without a background.
                let a = if light && much > 0 { ((much as f32 / 255.0).powf(0.72) * 255.0) as u32 } else { much };
                let g = g * (255 - a) / 255;
                let q = px(col, a);
                let add = |c: u8| (c as u32 + under * g / 255).min(255) as u8;
                *p = RGBQUAD { rgbRed: add(q.rgbRed), rgbGreen: add(q.rgbGreen), rgbBlue: add(q.rgbBlue), rgbReserved: (a + g) as u8 };
            }
        },
    )
}

/// Whether text in this format stays where it is told to, and only paints.
fn tame(f: u32) -> bool {
    f & (DT_CALCRECT.0 | DT_NOCLIP.0 | DT_MODIFYSTRING.0) == 0
}
unsafe fn may_write(dc: HDC) -> bool {
    target(dc).is_some_and(|h| !edit(h)) && GetTextAlign(dc).0 & TA_UPDATECP.0 == 0 && (GetBkMode(dc) == TRANSPARENT.0 as i32 || ground(GetBkColor(dc)))
}
/// A little more room than the text has, for the glow. The text itself is cut off where it would be.
fn around(r: &RECT) -> RECT {
    RECT { left: r.left - REACH, top: r.top - REACH, right: r.right + REACH, bottom: r.bottom + REACH }
}
/// Write it in the letters of MyShell instead of the font `l`, if they are wanted. Tells how high it is.
#[allow(clippy::too_many_arguments)]
unsafe fn in_ours(dc: HDC, l: &LOGFONTW, theirs: Option<HFONT>, s: *mut u16, n: i32, r: &RECT, f: u32, col: COLORREF) -> Option<i32> {
    let o = letters::ours(dc, l)?;
    let q = letters::place(r, f, letters::sizes(dc, s, n, r, f, theirs, &o), o.lower)?;
    let mut high = 0;
    letters(dc, &around(&q), col, Some(o), |mem| {
        let mut q = q;
        high = DrawTextExWRaw(mem, s, n, &mut q, f, std::ptr::null());
        high != 0
    })
    .then_some(high)
}
unsafe extern "system" fn draw_text(dc: HDC, s: *mut u16, n: i32, r: *mut RECT, f: u32) -> i32 {
    draw_text_ex(dc, s, n, r, f, std::ptr::null())
}
unsafe extern "system" fn draw_text_ex(dc: HDC, s: *mut u16, n: i32, r: *mut RECT, f: u32, o: *const DRAWTEXTPARAMS) -> i32 {
    // Windows takes the length as it is, also "until the end".
    let plain = |dc: HDC, r: *mut RECT| DrawTextExWRaw(dc, s, n, r, f, o);
    if !s.is_null() && tame(f) && may_write(dc) {
        if let Some(q) = r.as_ref().copied() {
            if let Some(high) = letters::chosen(dc).and_then(|l| in_ours(dc, &l, None, s, n, &q, f, GetTextColor(dc))) {
                return high;
            }
            let mut high = 0;
            let drawn = letters(dc, &around(&q), GetTextColor(dc), None, |mem| {
                let mut q = q;
                high = plain(mem, &mut q);
                high != 0
            });
            if drawn {
                return high;
            }
        }
    }
    plain(dc, r)
}
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn theme_text(t: HTHEME, dc: HDC, part: i32, state: i32, s: *const u16, n: i32, f: u32, _: u32, r: *const RECT) -> HRESULT {
    let Some(q) = r.as_ref() else { return E_POINTER };
    let mut q = *q;
    theme_text_ex(t, dc, part, state, s, n, f, &mut q, std::ptr::null())
}
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn theme_text_ex(t: HTHEME, dc: HDC, part: i32, state: i32, s: *const u16, n: i32, f: u32, r: *mut RECT, o: *const DTTOPTS) -> HRESULT {
    let given = o.as_ref();
    let flags = given.map_or(0, |o| o.dwFlags.0);
    // Only a colour of its own. Everything else is rare, or has its transparency already.
    if !s.is_null() && tame(f) && flags & !DTT_TEXTCOLOR.0 == 0 && may_write(dc) {
        let col = match given.filter(|_| flags != 0) {
            Some(o) => Some(o.crText),
            None => GetThemeColor(t, part, state, TMT_TEXTCOLOR).ok(),
        };
        if let (Some(col), Some(q)) = (col, r.as_ref().copied()) {
            let mut l = LOGFONTW::default();
            let own = GetThemeFont(t, Some(dc), part, state, TMT_FONT.0 as i32, &mut l).is_ok().then_some(l);
            if let Some(l) = own.or_else(|| letters::chosen(dc)) {
                let theirs = own.map(|l| CreateFontIndirectW(&l));
                let drawn = in_ours(dc, &l, theirs, s as _, n, &q, f, col);
                if let Some(f) = theirs {
                    let _ = DeleteObject(f.into());
                }
                if drawn.is_some() {
                    return S_OK;
                }
            }
            let white = DTTOPTS { dwSize: size_of::<DTTOPTS>() as u32, dwFlags: DTT_TEXTCOLOR, crText: COLORREF(0xffffff), ..Default::default() };
            let drawn = letters(dc, &around(&q), col, None, |mem| {
                let mut q = q;
                DrawThemeTextExRaw(t, mem, part, state, s, n, f, &mut q, &white).is_ok()
            });
            if drawn {
                return S_OK;
            }
        }
    }
    DrawThemeTextExRaw(t, dc, part, state, s, n, f, r, o)
}
// The ready-made versions want to know the length, which is not always given.
windows_core::link!("user32.dll" "system" "DrawTextExW" fn DrawTextExWRaw(dc: HDC, s: *mut u16, n: i32, r: *mut RECT, f: u32, o: *const DRAWTEXTPARAMS) -> i32);
windows_core::link!("uxtheme.dll" "system" "DrawThemeTextEx" fn DrawThemeTextExRaw(t: HTHEME, dc: HDC, part: i32, state: i32, s: *const u16, n: i32, f: u32, r: *mut RECT, o: *const DTTOPTS) -> HRESULT);

/// How far the glow around letters reaches, in pixels.
const REACH: i32 = 3;
/// A soft spot around everything that is painted, so that it can be read on whatever is behind.
fn glow(all: &[RGBQUAD], row: usize, w: usize, h: usize) -> Vec<u32> {
    let mut m: Vec<u32> = all.chunks(row).take(h).flat_map(|l| l.iter().take(w).map(|p| p.rgbGreen as u32)).collect();
    if m.len() != w * h {
        return vec![0; w * h];
    }
    // Twice along and twice down, which is as good as round.
    let n = REACH as usize;
    let mut line = vec![0; w.max(h)];
    for _ in 0..2 {
        for (count, len, step, next) in [(h, w, 1, w), (w, h, w, 1)] {
            for i in 0..count {
                for (k, v) in line.iter_mut().enumerate().take(len) {
                    let (a, b) = (k.saturating_sub(n / 2), (k + n / 2 + 1).min(len));
                    *v = (a..b).map(|j| m[i * next + j * step]).sum::<u32>() / n as u32;
                }
                for (k, v) in line.iter().enumerate().take(len) {
                    m[i * next + k * step] = *v;
                }
            }
        }
    }
    m.into_iter().map(|v| (v * 2).min(190)).collect()
}

unsafe fn themed(t: HTHEME, dc: HDC, part: i32, state: i32, r: *const RECT, clip: Option<&RECT>) -> bool {
    let (Some(h), Some(r)) = (target(dc), r.as_ref()) else {
        if WINDOW.get() != 0 {
            crate::say!("theme for nobody: part {part} state {state}");
        }
        return false;
    };
    let Ok(ux) = GetModuleHandleW(w!("uxtheme.dll")) else { return false };
    // GetThemeClass has no name.
    let Some(f) = GetProcAddress(ux, PCSTR(74 as _)) else { return false };
    let f: unsafe extern "system" fn(HTHEME, *mut u16, i32) -> HRESULT = std::mem::transmute(f);
    let mut name = [0u16; 64];
    if f(t, name.as_mut_ptr(), 64).is_err() {
        return false;
    }
    let name = String::from_utf16_lossy(name.split(|c| *c == 0).next().unwrap_or(&[]));
    let k = windows::Win32::UI::HiDpi::GetDpiForWindow(h).max(96) as f32 / 96.0;
    let grey = COLORREF(0xb4b4b4);
    let saved = clip.map(|c| {
        let s = SaveDC(dc);
        IntersectClipRect(dc, c.left, c.top, c.right, c.bottom);
        s
    });
    let clear = || {
        FillRect(dc, r, black());
        true
    };
    let done = match name.to_lowercase().as_str() {
        // Thumbs lying and standing, then arrows, then the empty parts.
        "scrollbar" if part == 2 || part == 3 => {
            let side = if state == 1 { 6.0 } else { 4.5 } * k;
            let r = if part == 2 { RECT { top: r.top + side as i32, bottom: r.bottom - side as i32, ..*r } } else { RECT { left: r.left + side as i32, right: r.right - side as i32, ..*r } };
            clear() && pill(dc, &r, 9.0 * k, grey, if state == 1 { 130 } else { 200 })
        }
        "scrollbar" if part == 1 && matches!(state, 1 | 5 | 9 | 13) => clear(),
        "scrollbar" if (4..=7).contains(&part) => clear(),
        "header" if part == 0 => clear(),
        "header" if part == 1 => clear() && (state % 3 == 1 || pill(dc, r, 6.0 * k, grey, if state % 3 == 2 { 70 } else { 45 })),
        "previewpane" if part == 3 || part == 4 => clear(),
        // Under the pointer, chosen, chosen elsewhere, and both.
        "treeview" | "listview" if part == 1 && matches!(state, 2 | 3 | 5 | 6) => pill(dc, r, 6.0 * k, COLORREF(0xffffff), if state == 2 { 26 } else { 46 }),
        "commandmodule" if part == 4 && matches!(state, 2 | 3) => pill(dc, r, 5.0 * k, COLORREF(0xffffff), 46),
        _ => false,
    };
    if let Some(s) = saved {
        let _ = RestoreDC(dc, s);
    }
    if !done {
        crate::say!("theme {name} part {part} state {state}");
    }
    done
}
unsafe extern "system" fn theme(t: HTHEME, dc: HDC, part: i32, state: i32, r: *const RECT, clip: *const RECT) -> HRESULT {
    if themed(t, dc, part, state, r, clip.as_ref()) {
        return S_OK;
    }
    DrawThemeBackground(t, dc, part, state, r, (!clip.is_null()).then_some(clip)).into()
}
unsafe extern "system" fn theme_ex(t: HTHEME, dc: HDC, part: i32, state: i32, r: *const RECT, o: *const DTBGOPTS) -> HRESULT {
    let clip = o.as_ref().filter(|o| o.dwFlags & DTBG_CLIPRECT != 0).map(|o| &o.rcClip);
    if themed(t, dc, part, state, r, clip) {
        return S_OK;
    }
    DrawThemeBackgroundEx(t, dc, part, state, r, (!o.is_null()).then_some(o)).into()
}
/// The line in the tree.
unsafe extern "system" fn line(dc: HDC, p: *const POINT, n: i32) -> BOOL {
    if n == 2 && target(dc).is_some() {
        let (a, b) = (*p, *p.add(1));
        let r = RECT { left: a.x.min(b.x), top: a.y, right: a.x.max(b.x), bottom: a.y + 1 };
        if a.y == b.y && pill(dc, &r, 0.0, COLORREF(0xffffff), 60) {
            return TRUE;
        }
    }
    Polyline(dc, std::slice::from_raw_parts(p, n.max(0) as usize))
}

pub unsafe fn link(lib: HMODULE, name: &str) -> usize {
    let whole = matches!(name, "dui70.dll" | "duser.dll" | "comctl32.dll" | "explorerframe.dll" | "shell32.dll" | "uxtheme.dll");
    if !whole && name != "user32.dll" {
        return 0;
    }
    let get = |lib: PCWSTR, f: PCSTR| GetModuleHandleW(lib).map_or(std::ptr::null(), |m| links::real(m, f));
    let (user, gdi, ux) = (w!("user32.dll"), w!("gdi32.dll"), w!("uxtheme.dll"));
    let out: TextOut = text_out;
    let mut v = vec![Link { name: c"ExtTextOutW", ours: out as _, theirs: get(gdi, s!("ExtTextOutW")) }];
    if whole {
        v.push(Link { name: c"FillRect", ours: fill_rect as _, theirs: get(user, s!("FillRect")) });
        v.push(Link { name: c"PatBlt", ours: pat_blt as _, theirs: get(gdi, s!("PatBlt")) });
        v.push(Link { name: c"BeginPaint", ours: begin_paint as _, theirs: get(user, s!("BeginPaint")) });
        v.push(Link { name: c"EndPaint", ours: end_paint as _, theirs: get(user, s!("EndPaint")) });
        if name != "uxtheme.dll" {
            v.push(Link { name: c"DrawTextW", ours: draw_text as _, theirs: get(user, s!("DrawTextW")) });
            v.push(Link { name: c"DrawTextExW", ours: draw_text_ex as _, theirs: get(user, s!("DrawTextExW")) });
            v.push(Link { name: c"DrawThemeText", ours: theme_text as _, theirs: get(ux, s!("DrawThemeText")) });
            v.push(Link { name: c"DrawThemeTextEx", ours: theme_text_ex as _, theirs: get(ux, s!("DrawThemeTextEx")) });
            v.push(Link { name: c"DrawThemeBackground", ours: theme as _, theirs: get(ux, s!("DrawThemeBackground")) });
            v.push(Link { name: c"DrawThemeBackgroundEx", ours: theme_ex as _, theirs: get(ux, s!("DrawThemeBackgroundEx")) });
        }
    }
    if name == "comctl32.dll" {
        v.push(Link { name: c"CreateCompatibleDC", ours: create_dc as _, theirs: get(gdi, s!("CreateCompatibleDC")) });
        v.push(Link { name: c"DeleteDC", ours: delete_dc as _, theirs: get(gdi, s!("DeleteDC")) });
    }
    if name == "explorerframe.dll" {
        v.push(Link { name: c"Polyline", ours: line as _, theirs: get(gdi, s!("Polyline")) });
    }
    links::change(lib, &v)
}
