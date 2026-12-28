//! What is decided about the folder windows of File Explorer without asking Windows.
use crate::config::{Folders, Look};
use std::time::Duration;

/// Added to a tint for frosted glass.
pub const FROSTED: usize = 1 << 32;

/// The strongest tint. Beyond it there would be no glass left to see.
pub const DARKEST: f32 = 0.9;

/// The tint of the glass that is chosen now, if there is any.
pub fn tint(l: &mut Look) -> Option<&mut f32> {
    match l.folders {
        Folders::Off => None,
        Folders::Clear => Some(&mut l.folders_clear),
        Folders::Frosted => Some(&mut l.folders_frosted),
    }
}

/// What the folder windows are told: 0 for their ordinary look, else the tint as 0xAABBGGRR and perhaps `FROSTED`.
/// `dark` is about apps, `transparent` about the effects in Windows. The glass is made for light letters, so there is
/// none in light mode.
pub fn look(l: &Look, dark: bool, transparent: bool) -> usize {
    // An alpha of 0 would mean something else to Windows.
    let black = |a: f32| ((a.clamp(0.0, DARKEST) * 255.0).round() as usize).max(1) << 24;
    match l.folders {
        _ if !dark || !transparent => 0,
        Folders::Off => 0,
        Folders::Clear => black(l.folders_clear),
        Folders::Frosted => FROSTED | black(l.folders_frosted),
    }
}

/// Whether Explorer has crashed, going by the code it ended with and how long it had the glass. The Task Manager ends
/// programs with 1, which people also do with one that hangs.
pub fn crashed(code: u32, had: Duration) -> bool {
    code >= 0xc000_0000 || (code == 1 && had < Duration::from_secs(60))
}

/// Whether a Windhawk mod works on Explorer. The lists hold patterns with `|` between them.
pub fn works_on_explorer(disabled: bool, include: &str, exclude: &str) -> bool {
    let has = |l: &str, any: bool| l.split('|').map(str::trim).any(|p| (any && p == "*") || p.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe")));
    !disabled && has(include, true) && !has(exclude, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glass_only_where_it_can_be_read() {
        let of = |folders| Look { folders, ..Default::default() };
        assert_eq!(look(&of(Folders::Off), true, true), 0);
        assert_eq!(look(&of(Folders::Clear), false, true), 0);
        assert_eq!(look(&of(Folders::Frosted), true, false), 0);
        assert_eq!(look(&of(Folders::Clear), true, true) & FROSTED, 0);
        assert_eq!(look(&of(Folders::Frosted), true, true) & FROSTED, FROSTED);
    }
    #[test]
    fn each_glass_has_a_tint_of_its_own() {
        let mut l = Look { folders: Folders::Clear, ..Default::default() };
        let alpha = |l: &Look| look(l, true, true) >> 24 & 255;
        *tint(&mut l).unwrap() = 0.0;
        // Still glass, though without any colour.
        assert_eq!(alpha(&l), 1);
        *tint(&mut l).unwrap() = 5.0;
        assert_eq!(alpha(&l), 230);
        l.folders = Folders::Frosted;
        assert_eq!(alpha(&l), 140);
        l.folders = Folders::Off;
        assert!(tint(&mut l).is_none());
    }
    #[test]
    fn a_crash_is_told_from_an_end() {
        let (soon, late) = (Duration::from_secs(5), Duration::from_secs(5000));
        assert!(crashed(0xc000_0005, late) && crashed(0xc000_0409, soon));
        assert!(!crashed(0, soon));
        assert!(crashed(1, soon) && !crashed(1, late));
        // Signing out.
        assert!(!crashed(0x4001_0004, soon));
    }
    #[test]
    fn mods_that_are_in_the_way() {
        assert!(works_on_explorer(false, "explorer.exe", ""));
        assert!(works_on_explorer(false, "*|", "EXCEL.EXE|"));
        assert!(works_on_explorer(false, r"C:\Windows\Explorer.EXE", ""));
        assert!(!works_on_explorer(true, "explorer.exe", ""));
        assert!(!works_on_explorer(false, "*|", "EXCEL.EXE|explorer.exe|"));
        assert!(!works_on_explorer(false, "StartMenuExperienceHost.exe|SearchHost.exe", ""));
    }
}
