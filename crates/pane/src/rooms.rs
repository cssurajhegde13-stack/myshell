//! The Settings of Windows in the style of MyShell. They are made with a relative of the toolkit of Explorer's toolbar
//! and can be asked for their parts in the same way (see `toolbar.rs`). Here MyShell asks from outside, because no
//! library may come in through a hook.
use crate::say;
use crate::toolbar::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;

/// The programs that are dressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Settings,
    Notepad,
    /// Another program of Windows. The same list is in `crates/platform/src/rooms.rs`.
    App,
}
/// Those that only let in what the Store has signed are not among them.
pub const APPS: &[&str] = &["mspaint.exe", "photos.exe", "snippingtool.exe", "windowsterminal.exe"];
/// Which of them this is.
pub fn which() -> Option<Room> {
    let p = std::env::current_exe().ok()?;
    match p.file_name()?.to_string_lossy().to_ascii_lowercase().as_str() {
        "systemsettings.exe" => Some(Room::Settings),
        "notepad.exe" => Some(Room::Notepad),
        n if APPS.contains(&n) => Some(Room::App),
        _ => None,
    }
}
static DONE: AtomicBool = AtomicBool::new(false);
/// Whether its toolkit has come to us.
pub fn begun() -> bool {
    DONE.load(Relaxed)
}
/// It may come once more.
pub fn over() {
    DONE.store(false, Relaxed);
}
/// The same, if it is not dressed yet.
pub fn here() -> Option<Room> {
    which().filter(|_| !DONE.swap(true, Relaxed))
}

#[implement(ICallback2, ICallback)]
pub struct Watcher {
    room: Room,
    /// What each part is called, and what it is in.
    all: Mutex<HashMap<Handle, (String, Handle)>>,
    /// Whether there are words in the parts of this name at this place. To look takes a while, and there are thousands.
    words: Mutex<HashMap<String, bool>>,
}
impl Watcher {
    pub fn new(room: Room) -> Watcher {
        Watcher { room, all: Mutex::default(), words: Mutex::default() }
    }
}

/// The picture of the desktop on the page for the background. Windows cannot lay it out for the first time while anybody is
/// connected to the parts of the program, not even one who only looks: the Settings end with an error. When such a page is
/// made, the picture comes before what it is in.
fn fragile(name: &str, known: bool) -> bool {
    name == "BackgroundPreviewGrid" && !known
}

pub const BLACK: &str = "#FF0B0C10";
const CARD: &[Change] = &[("CornerRadius", "16")];
const SMALL: &[Change] = &[("CornerRadius", "12")];
const BOLD: &[Change] = &[("FontWeight", "SemiBold")];
/// The shapes and colours. `up` is what the part is in, from the inside to the outside, each with ` < ` before it.
fn shape(kind: &str, name: &str, up: &str) -> &'static [Change] {
    let within = |s: &str| up.starts_with(s);
    match (kind, name) {
        // Its letters are light, so it stays dark should the user choose light colours in it.
        ("RootPage", _) => &[("RequestedTheme", "Dark")],
        ("Grid", "RootPageGrid") => &[("Background", BLACK)],
        // The pages at the left.
        ("Grid", "LayoutRoot") if within(" < NavigationViewItemPresenter#") => &[("CornerRadius", "14")],
        // The cards. Rows of one that is open stay as they are, the whole is cut round.
        ("ListViewItemPresenter", "") if up.contains(" < SettingsListView#settingPagesList") => CARD,
        ("Border", "") if within(" < ListViewItemPresenter# ") && up.contains(" < SettingsListView#settingPagesList") => CARD,
        // Those of the first page.
        ("Grid", "") if within(" < CardView#") || within(" < StorageCard#") || within(" < M365Card#") => CARD,
        ("EntityItem", _) if within(" < ContentPresenter# < SpacingStackPanel#") => CARD,
        ("Grid", "") if within(" < EntityItem# < ContentPresenter# < SpacingStackPanel#") || within(" < SettingsExpander#") => CARD,
        ("Button", "ContainerButton")
            if within(" < ButtonEntityItem# < ContentPresenter# < SpacingStackPanel#") || within(" < ButtonEntityItem# < ContentPresenter# < StackPanel# < ContentPresenter# < SpacingStackPanel#") =>
        {
            CARD
        }
        // Its line would be cut into pieces where the card is cut round.
        ("ExpanderToggleButton", "ContainerButton") => &[("BorderThickness", "0")],
        ("Button", "" | "UserProfileButton") | ("StableComboBox" | "ComboBox" | "CalendarDatePicker", _) => SMALL,
        ("TextBlock", _) if within(" < ContentPresenter#TitleContent") || within(" < StackPanel# < ContentPresenter#TitleContent") || up.contains(" < NavigationViewItemPresenter#") => BOLD,
        _ => &[],
    }
}
/// Whether words may be written in it. Signs are letters of other fonts.
fn written(kind: &str, name: &str, up: &str) -> bool {
    matches!(kind, "TextBlock" | "RichTextBlock" | "TextBox" | "PasswordBox") && !["Icon", "Badge", "Glyph", "Chevron", "Ellipsis"].iter().any(|s| up.contains(s) || name.contains(s))
}
/// Whether there are signs among the words, like the one on the Windows key, which our letters do not have.
fn signs(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{2190}'..='\u{2bff}' | '\u{e000}'..='\u{f8ff}'))
}
impl ICallback_Impl for Watcher_Impl {
    unsafe fn OnVisualTreeChange(&self, r: Relation, e: Element, mutation: i32) -> HRESULT {
        let Ok(mut all) = self.all.try_lock() else { return S_OK };
        if mutation != 0 {
            all.remove(&e.handle);
            match self.room {
                Room::Notepad => crate::notepad::gone(e.handle),
                Room::App => crate::apps::gone(e.handle),
                Room::Settings => {}
            }
            return S_OK;
        }
        let (whole, name) = (text(e.kind), text(e.name));
        let kind = whole.rsplit('.').next().unwrap_or(&whole);
        if self.room == Room::Settings && fragile(&name, all.contains_key(&r.parent)) {
            crate::toolbar::apart();
        }
        all.insert(e.handle, (format!("{kind}#{name}"), r.parent));
        let (mut up, mut h) = (String::new(), r.parent);
        for _ in 0..6 {
            let Some((n, p)) = all.get(&h) else { break };
            up.push_str(" < ");
            up.push_str(n);
            h = *p;
        }
        drop(all);
        say!("+ {kind}#{name}{up}");
        if self.room == Room::Notepad && crate::notepad::ground(kind, &name, &up) {
            crate::notepad::paint(e.handle, &whole);
        }
        if self.room == Room::App && crate::apps::ground(kind, &name, &up) {
            crate::apps::paint(e.handle, &whole);
        }
        crate::timed("room", || {
            let all = match self.room {
                Room::Settings => shape(kind, &name, &up),
                Room::Notepad => crate::notepad::shape(kind, &name, &up),
                Room::App => crate::apps::shape(kind, &name, &up),
            };
            for (what, value) in all {
                let of = if what.starts_with('^') { r.parent } else { e.handle };
                let done = change(of, &whole, what, value, |_| true);
                say!("{kind}#{name}{up} {what} {value}: {done:?}");
            }
        });
        if written(kind, &name, &up) && !(self.room == Room::App && crate::toolbar::now(e.handle, "Text").is_some_and(|t| signs(&t))) {
            crate::timed("words", || self.write(&e, &whole, format!("{kind}#{name}{up}")));
        }
        S_OK
    }
}
impl Watcher {
    /// Its letters become ours, unless they are signs.
    unsafe fn write(&self, e: &Element, whole: &str, place: String) {
        let Ok(mut words) = self.words.try_lock() else { return };
        match words.get(&place) {
            Some(false) => {}
            Some(true) => {
                change(e.handle, whole, "FontFamily", FONT, |_| true);
            }
            None => {
                let done = change(e.handle, whole, "FontFamily", FONT, |now| now.starts_with("Segoe UI Variable") || now == FONT);
                say!("words {place}: {done:?}");
                // Some come before it is known what they are in, words and signs alike.
                if place.matches(" < ").count() > 3 {
                    words.insert(place, done.is_some());
                }
            }
        }
    }
}
impl ICallback2_Impl for Watcher_Impl {
    unsafe fn OnElementStateChanged(&self, _: Handle, _: i32, _: *const u16) -> HRESULT {
        S_OK
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_new_picture_of_the_desktop_is_fragile() {
        assert!(fragile("BackgroundPreviewGrid", false));
        // It stands already, or it is something else.
        assert!(!fragile("BackgroundPreviewGrid", true) && !fragile("LayoutRoot", false));
    }
    #[test]
    fn signs_and_rows_stay_as_they_are() {
        assert!(signs("Press \u{e782} + Shift + S") && !signs("Gr\u{f6}\u{df}e \u{2013} 100 %") && !signs("\u{939}\u{93f}"));
        assert!(written("TextBlock", "", " < ContentPresenter#TitleContent < StackPanel#"));
        assert!(!written("TextBlock", "", " < Grid# < FontIcon#ChevronIcon < Grid#"));
        assert!(!written("TextBlock", "", " < Grid# < ContentControl# < Grid# < ContentPresenter#IconContentPresenter < Grid#"));
        assert!(!written("Grid", "", ""));
        // A row of a card that is open.
        assert!(shape("EntityItem", "", " < ContentPresenter# < StackPanel# < ItemsPresenter#").is_empty());
        assert_eq!(shape("EntityItem", "", " < ContentPresenter# < SpacingStackPanel# < ItemsPresenter#"), CARD);
        assert_eq!(shape("Grid", "RootPageGrid", " < RootPage#")[0], ("Background", BLACK));
    }
}
