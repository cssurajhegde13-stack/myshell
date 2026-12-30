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

/// Whether this program is the Settings, and they are not dressed yet.
pub fn here() -> bool {
    static DONE: AtomicBool = AtomicBool::new(false);
    std::env::current_exe().is_ok_and(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("SystemSettings.exe"))) && !DONE.swap(true, Relaxed)
}

#[implement(ICallback2, ICallback)]
pub struct Watcher {
    /// What each part is called, and what it is in.
    all: Mutex<HashMap<Handle, (String, Handle)>>,
    /// Whether there are words in the parts of this name at this place. To look takes a while, and there are thousands.
    words: Mutex<HashMap<String, bool>>,
}
impl Watcher {
    pub fn new() -> Watcher {
        Watcher { all: Mutex::default(), words: Mutex::default() }
    }
}

const BLACK: &str = "#FF0B0C10";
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
impl ICallback_Impl for Watcher_Impl {
    unsafe fn OnVisualTreeChange(&self, r: Relation, e: Element, mutation: i32) -> HRESULT {
        let Ok(mut all) = self.all.try_lock() else { return S_OK };
        if mutation != 0 {
            all.remove(&e.handle);
            return S_OK;
        }
        let (whole, name) = (text(e.kind), text(e.name));
        let kind = whole.rsplit('.').next().unwrap_or(&whole);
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
        crate::timed("room", || {
            for (what, value) in shape(kind, &name, &up) {
                let done = change(e.handle, &whole, what, value, |_| true);
                say!("{kind}#{name}{up} {what} {value}: {done:?}");
            }
        });
        if written(kind, &name, &up) {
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
    fn signs_and_rows_stay_as_they_are() {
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
