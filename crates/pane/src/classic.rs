//! Old programs of Windows that know only light colours, like the Character Map. Windows has dark buttons, lists and fields
//! for its own newer windows; here the old ones are given the same, and what they paint themselves becomes black.
use crate::{class, say};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::{DefSubclassProc, GetWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The same list is in `crates/platform/src/rooms.rs`.
pub const APPS: &[&str] = &["charmap.exe", "winver.exe", "dxdiag.exe", "rundll32.exe", "explorer.exe"];
pub fn here() -> bool {
    let Some(p) = std::env::current_exe().ok() else { return false };
    p.file_name().is_some_and(|n| APPS.contains(&n.to_string_lossy().to_ascii_lowercase().as_str()))
}
fn program(name: &str) -> bool {
    std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.eq_ignore_ascii_case(name))).unwrap_or(false)
}
/// These have other windows, too, that are none of our business here: only their boxes are.
fn only_boxes() -> bool {
    program("explorer.exe") || program("rundll32.exe")
}
/// 0x00BBGGRR: behind everything, in fields, and the letters.
const BLACK: COLORREF = COLORREF(0x0010_0c0b);
const FIELD: COLORREF = COLORREF(0x001f_1a18);
const WORDS: COLORREF = COLORREF(0x00f0_f0f0);

/// Behind everything, and in fields. Every box of Explorer has a thread of its own, so all of them share these.
fn brush(field: bool) -> HBRUSH {
    static ALL: std::sync::OnceLock<[usize; 2]> = std::sync::OnceLock::new();
    HBRUSH(ALL.get_or_init(|| [BLACK, FIELD].map(|c| unsafe { CreateSolidBrush(c) }.0 as usize))[field as usize] as _)
}
/// MyShell asks for it, on the thread of the window.
pub unsafe fn begin(h: HWND) {
    if GetWindowSubclass(h, Some(watch), 4, None).as_bool() || only_boxes() && class(h) != "#32770" {
        return;
    }
    // Explorer knows dark windows and decides about its own.
    if let (Ok(m), false) = (GetModuleHandleW(w!("uxtheme.dll")), program("explorer.exe")) {
        // Functions without a name: this program may be dark, and its menus as well.
        if let Some(f) = GetProcAddress(m, PCSTR(135 as _)) {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32) -> i32>(f)(2);
        }
        if let Some(f) = GetProcAddress(m, PCSTR(136 as _)) {
            f();
        }
    }
    dress(h);
    newcomers(h);
    SetTimer(Some(h), LOOK, 200, None);
    let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME);
}
unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
    if !GetWindowSubclass(h, Some(watch), 4, None).as_bool() {
        dress(h);
        let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME);
    }
    TRUE
}
/// Pages behind the tabs are made when they are first opened, and nobody says so. Until they are dressed, their words
/// would be black on black.
unsafe fn newcomers(h: HWND) {
    let _ = EnumChildWindows(Some(h), Some(each), LPARAM(0));
}
unsafe fn dress(h: HWND) {
    let c = class(h);
    if let Some(f) = GetModuleHandleW(w!("uxtheme.dll")).ok().and_then(|m| GetProcAddress(m, PCSTR(133 as _))) {
        let _ = std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(HWND, BOOL) -> BOOL>(f)(h, TRUE);
    }
    let send = |m: u32, v: COLORREF| _ = SendMessageW(h, m, Some(WPARAM(0)), Some(LPARAM(v.0 as isize)));
    let theme = match c.as_str() {
        "ComboBox" | "Edit" | "ComboBoxEx32" => w!("DarkMode_CFD"),
        "Button" | "SysTabControl32" | "msctls_progress32" | "msctls_statusbar32" => w!("DarkMode_DarkTheme"),
        "SysHeader32" | "SysListView32" => w!("DarkMode_ItemsView"),
        _ => w!("DarkMode_Explorer"),
    };
    let done = SetWindowTheme(h, theme, None);
    say!("classic {c} {done:?}");
    match c.as_str() {
        "SysListView32" => {
            send(LVM_SETBKCOLOR, BLACK);
            send(LVM_SETTEXTBKCOLOR, BLACK);
            send(LVM_SETTEXTCOLOR, WORDS);
        }
        "SysTreeView32" => {
            send(TVM_SETBKCOLOR, BLACK);
            send(TVM_SETTEXTCOLOR, WORDS);
        }
        c if c.to_ascii_lowercase().starts_with("richedit") => {
            const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
            const EM_SETCHARFORMAT: u32 = WM_USER + 68;
            /// CHARFORMATW, of which only the colour is said.
            #[repr(C)]
            struct Letters(u32, u32, u32, i32, i32, u32, [u8; 2], [u16; 32]);
            send(EM_SETBKGNDCOLOR, FIELD);
            let to = Letters(size_of::<Letters>() as u32, 0x4000_0000, 0, 0, 0, WORDS.0, [0; 2], [0; 32]);
            for which in [0, 4] {
                SendMessageW(h, EM_SETCHARFORMAT, Some(WPARAM(which)), Some(LPARAM(&to as *const _ as isize)));
            }
        }
        _ => {}
    }
    // Pages of a window with tabs come later, and their texture is light.
    if c == "#32770" || GetParent(h).is_err() {
        let _ = EnableThemeDialogTexture(h, ETDT_DISABLE);
        // Whoever makes the pages gives it back to them when they are first shown.
        SetTimer(Some(h), AGAIN, 30, None);
    }
    let _ = SetWindowSubclass(h, Some(watch), 4, 0);
    if c == "SysListView32" {
        // The names of groups are only light in that theme, and scroll bars only dark in this one: the list does not hear of it.
        DEAF.set(true);
        let _ = SetWindowTheme(h, w!("DarkMode_Explorer"), None);
        DEAF.set(false);
    }
}
thread_local! {
    static DEAF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
const AGAIN: usize = 0x6d7d;
const LOOK: usize = 0x6d7e;
unsafe fn untextured(h: HWND) {
    let _ = EnableThemeDialogTexture(h, ETDT_DISABLE);
    let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
}
unsafe extern "system" fn watch(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            DefSubclassProc(h, m, w, l);
            let field = matches!(m, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX);
            let dc = HDC(w.0 as _);
            SetTextColor(dc, WORDS);
            SetBkColor(dc, if field { FIELD } else { BLACK });
            return LRESULT(brush(field).0 as isize);
        }
        WM_THEMECHANGED if DEAF.get() => return DefWindowProcW(h, m, w, l),
        WM_TIMER if w.0 == LOOK => {
            newcomers(h);
            SetTimer(Some(h), LOOK, 200, None);
            return LRESULT(0);
        }
        // The names of columns, whose words stay dark, and those of groups in a list.
        WM_NOTIFY if (l.0 as *const NMHDR).as_ref().is_some_and(|n| n.code == NM_CUSTOMDRAW && class(n.hwndFrom) == "SysHeader32") => {
            let d = &*(l.0 as *const NMCUSTOMDRAW);
            let r = DefSubclassProc(h, m, w, l);
            // It wants exactly this answer.
            return match d.dwDrawStage {
                CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                CDDS_ITEMPREPAINT => {
                    SetTextColor(d.hdc, WORDS);
                    LRESULT(CDRF_DODEFAULT as isize)
                }
                _ => r,
            };
        }
        WM_NOTIFY if (l.0 as *const NMHDR).as_ref().is_some_and(|n| n.code == NM_CUSTOMDRAW && class(n.hwndFrom) == "SysListView32") => {
            let d = &mut *(l.0 as *mut NMLVCUSTOMDRAW);
            if d.nmcd.dwDrawStage == CDDS_PREPAINT && d.dwItemType == LVCDI_GROUP {
                let r = DefSubclassProc(h, m, w, l);
                d.clrText = WORDS;
                SetTextColor(d.nmcd.hdc, WORDS);
                return r;
            }
        }
        // The list of what somebody may do with a file.
        WM_ERASEBKGND if class(h).to_ascii_uppercase().starts_with("CHECKLIST") => {
            let mut all = RECT::default();
            let _ = GetClientRect(h, &mut all);
            FillRect(HDC(w.0 as _), &all, brush(false));
            return LRESULT(1);
        }
        // Another tab was clicked: at once, before it is painted.
        WM_NOTIFY if (l.0 as *const NMHDR).as_ref().is_some_and(|n| n.code == TCN_SELCHANGE) => {
            let r = DefSubclassProc(h, m, w, l);
            newcomers(h);
            return r;
        }
        // Or chosen with the keys.
        TCM_SETCURSEL => {
            let r = DefSubclassProc(h, m, w, l);
            if let Ok(p) = GetParent(h) {
                SetTimer(Some(p), LOOK, 10, None);
            }
            return r;
        }
        WM_TIMER if w.0 == AGAIN => {
            let _ = KillTimer(Some(h), AGAIN);
            untextured(h);
            return LRESULT(0);
        }
        WM_SHOWWINDOW => {
            let r = DefSubclassProc(h, m, w, l);
            if w.0 != 0 && class(h) == "#32770" {
                untextured(h);
            }
            return r;
        }
        // Beside the tabs it paints light whatever it is told.
        WM_PAINT if class(h) == "SysTabControl32" => {
            let r = DefSubclassProc(h, m, w, l);
            let n = SendMessageW(h, TCM_GETITEMCOUNT, None, None).0;
            let (mut all, mut last) = (RECT::default(), RECT::default());
            if n > 0 && GetClientRect(h, &mut all).is_ok() {
                let dc = GetDC(Some(h));
                for i in 0..n as usize {
                    if SendMessageW(h, TCM_GETITEMRECT, Some(WPARAM(i)), Some(LPARAM(&mut last as *mut _ as isize))).0 != 0 {
                        // The one that is open is a little larger.
                        let open = i as isize == SendMessageW(h, TCM_GETCURSEL, None, None).0;
                        let (more, less) = if open { (2, 0) } else { (0, 2) };
                        ExcludeClipRect(dc, last.left - more, last.top - more, last.right + more - less, last.bottom + more);
                    }
                }
                let strip = RECT { left: 0, top: 0, right: all.right, bottom: last.bottom };
                FillRect(dc, &strip, brush(false));
                ReleaseDC(Some(h), dc);
            }
            return r;
        }
        WM_PARENTNOTIFY if w.0 as u32 & 0xffff == WM_CREATE => {
            let r = DefSubclassProc(h, m, w, l);
            newcomers(h);
            return r;
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}
