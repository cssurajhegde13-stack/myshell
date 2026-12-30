//! The letters of MyShell in the list of files and the tree. Explorer measures and places everything as if it wrote in its
//! own font; only what is painted is another one. It is a little smaller, so that it needs about the same room.
use crate::frame::LETTERS;
use std::cell::RefCell;
use std::sync::atomic::Ordering::Relaxed;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

/// Inter is wide: with this it is as wide as the font of Windows.
const SMALLER: f32 = 0.92;

#[derive(Clone, Copy)]
pub struct Ours {
    pub font: HFONT,
    /// How far its first line is above that of the other font: when written from the top, in the middle, and at the bottom.
    pub lower: [i32; 3],
}
thread_local! {
    /// By size, weight, and whether it is slanted or has a line below.
    static KNOWN: RefCell<Vec<(Key, Option<Ours>)>> = const { RefCell::new(vec![]) };
}
type Key = (i32, i32, u8, u8);

/// The same font in the letters of MyShell. There is none for signs, or when they are not wanted.
pub unsafe fn ours(dc: HDC, f: &LOGFONTW) -> Option<Ours> {
    if !LETTERS.load(Relaxed) || !plain(&f.lfFaceName) {
        return None;
    }
    let key = (f.lfHeight, f.lfWeight, f.lfItalic, f.lfUnderline);
    KNOWN.with(|k| {
        let mut k = k.try_borrow_mut().ok()?;
        if let Some(x) = k.iter().find(|x| x.0 == key) {
            return x.1;
        }
        if k.len() > 60 {
            return None;
        }
        let made = make(dc, f);
        k.push((key, made));
        made
    })
}
fn plain(face: &[u16]) -> bool {
    let n = String::from_utf16_lossy(face.split(|c| *c == 0).next().unwrap_or(&[]));
    matches!(n.as_str(), "Segoe UI" | "Segoe UI Semibold" | "Segoe UI Variable" | "Segoe UI Variable Text" | "Segoe UI Variable Small" | "MS Shell Dlg 2" | "MS Shell Dlg")
}
unsafe fn make(dc: HDC, f: &LOGFONTW) -> Option<Ours> {
    let measure = |font: HFONT| {
        let was = SelectObject(dc, font.into());
        let (mut m, mut face) = (TEXTMETRICW::default(), [0u16; 32]);
        let ok = GetTextMetricsW(dc, &mut m).as_bool();
        GetTextFaceW(dc, Some(&mut face));
        SelectObject(dc, was);
        ok.then_some((m.tmAscent, m.tmDescent, m.tmHeight - m.tmInternalLeading, face))
    };
    let theirs = CreateFontIndirectW(f);
    let old = measure(theirs);
    let _ = DeleteObject(theirs.into());
    let old = old?;
    let mut new = LOGFONTW { lfHeight: -((old.2 as f32 * SMALLER).round() as i32), lfWidth: 0, lfFaceName: [0; 32], ..*f };
    let bold = f.lfWeight >= 600;
    new.lfWeight = if bold { 700 } else { 500 };
    // So Windows calls the weights of this font.
    let name = if bold { "Inter Variable Text" } else { "Inter Variable Text Medium" };
    name.encode_utf16().zip(new.lfFaceName.iter_mut()).for_each(|(c, to)| *to = c);
    let font = CreateFontIndirectW(&new);
    let now = measure(font);
    // Windows takes another one if it does not know it.
    let Some(now) = now.filter(|n| String::from_utf16_lossy(&n.3).starts_with("Inter")) else {
        let _ = DeleteObject(font.into());
        return None;
    };
    Some(Ours { font, lower: [old.0 - now.0, ((old.0 - old.1) - (now.0 - now.1)) / 2, now.1 - old.1] })
}
/// The one that is chosen in this device now.
pub unsafe fn chosen(dc: HDC) -> Option<LOGFONTW> {
    let mut f = LOGFONTW::default();
    (GetObjectW(GetCurrentObject(dc, OBJ_FONT), size_of::<LOGFONTW>() as i32, Some(&mut f as *mut _ as _)) != 0).then_some(f)
}
/// How large a text is in both of them.
pub unsafe fn sizes(dc: HDC, s: *mut u16, n: i32, r: &RECT, f: u32, theirs: Option<HFONT>, o: &Ours) -> [(i32, i32); 2] {
    let one = |font: Option<HFONT>| {
        let was = font.map(|f| SelectObject(dc, f.into()));
        let mut q = *r;
        crate::paint::DrawTextExWRaw(dc, s, n, &mut q, (f | DT_CALCRECT.0) & !(DT_END_ELLIPSIS.0 | DT_PATH_ELLIPSIS.0 | DT_WORD_ELLIPSIS.0), std::ptr::null());
        if let Some(w) = was {
            SelectObject(dc, w);
        }
        (q.right - q.left, q.bottom - q.top)
    };
    [one(theirs), one(Some(o.font))]
}
/// Where to write it, so that nothing is cut that was not cut before. Nothing if it would need more lines.
pub fn place(r: &RECT, f: u32, [old, new]: [(i32, i32); 2], lower: [i32; 3]) -> Option<RECT> {
    let (mut q, single) = (*r, f & DT_SINGLELINE.0 != 0);
    if f & DT_WORDBREAK.0 != 0 && new.1 > old.1 {
        return None;
    }
    let room = r.right - r.left;
    let more = if old.0 <= room { (new.0 - room).max(0) } else { 0 };
    if f & DT_RIGHT.0 != 0 {
        q.left -= more;
    } else if f & DT_CENTER.0 != 0 {
        q.left -= more / 2;
        q.right += more - more / 2;
    } else {
        q.right += more;
    }
    let down = match () {
        _ if single && f & DT_VCENTER.0 != 0 => lower[1],
        _ if single && f & DT_BOTTOM.0 != 0 => lower[2],
        _ => lower[0],
    };
    q.top += down;
    q.bottom += down;
    Some(q)
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: RECT = RECT { left: 10, top: 0, right: 110, bottom: 20 };
    #[test]
    fn nothing_is_cut_that_was_not_before() {
        let at = |f: DRAW_TEXT_FORMAT, sizes| place(&R, f.0, sizes, [2, 1, -1]);
        // It fitted, and still does.
        assert_eq!(at(DT_SINGLELINE | DT_VCENTER, [(90, 16), (95, 15)]), Some(RECT { top: 1, bottom: 21, ..R }));
        // It fitted, and now needs four more.
        assert_eq!(at(DT_LEFT, [(100, 16), (104, 15)]), Some(RECT { top: 2, bottom: 22, right: 114, ..R }));
        assert_eq!(at(DT_RIGHT, [(100, 16), (104, 15)]), Some(RECT { top: 2, bottom: 22, left: 6, ..R }));
        assert_eq!(at(DT_CENTER, [(100, 16), (104, 15)]), Some(RECT { top: 2, bottom: 22, left: 8, right: 112 }));
        // It was cut before.
        assert_eq!(at(DT_LEFT, [(150, 16), (160, 15)]), Some(RECT { top: 2, bottom: 22, ..R }));
        // It would need another line.
        assert_eq!(at(DT_WORDBREAK, [(90, 32), (90, 45)]), None);
        assert!(at(DT_WORDBREAK, [(90, 32), (90, 30)]).is_some());
    }
    #[test]
    fn signs_stay_as_they_are() {
        let is = |n: &str| plain(&n.encode_utf16().chain([0, 65]).collect::<Vec<_>>());
        assert!(is("Segoe UI") && is("Segoe UI Variable Small"));
        assert!(!is("Segoe UI Symbol") && !is("Segoe UI Emoji") && !is("Segoe Fluent Icons") && !is("Marlett"));
    }
}
