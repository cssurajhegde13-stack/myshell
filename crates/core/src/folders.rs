//! What is decided about the folder windows of File Explorer without asking Windows.
use crate::config::{Folders, Look};
use std::time::Duration;

/// Added to a tint for frosted glass.
pub const FROSTED: usize = 1 << 32;
/// Added to a tint for liquid glass.
pub const LIQUID: usize = 1 << 33;
/// Added when folder windows are written in our letters.
pub const LETTERS: usize = 1 << 34;

/// The strongest tint. Beyond it there would be no glass left to see.
pub const DARKEST: f32 = 0.9;

/// The tint of the glass that is chosen now, if there is any.
pub fn tint(l: &mut Look) -> Option<&mut f32> {
    match l.folders {
        Folders::Off => None,
        Folders::Clear => Some(&mut l.folders_clear),
        Folders::Frosted => Some(&mut l.folders_frosted),
        Folders::Liquid => Some(&mut l.folders_liquid),
    }
}
/// Where the slider for it ends. Liquid glass goes from clear to tinted, as in the rest of the program.
pub fn most(l: &Look) -> f32 {
    if l.folders == Folders::Liquid {
        1.0
    } else {
        DARKEST
    }
}

/// What the folder windows are told: 0 for their ordinary look, else the tint as 0xAABBGGRR and perhaps `FROSTED` or `LIQUID`.
/// `dark` is about apps, `transparent` about the effects in Windows. The glass is made for light letters, so there is
/// none in light mode.
pub fn look(l: &Look, dark: bool, transparent: bool) -> usize {
    // An alpha of 0 would mean something else to Windows.
    let black = |a: f32| ((a.clamp(0.0, DARKEST) * 255.0).round() as usize).max(1) << 24;
    let glass = match l.folders {
        _ if !dark || !transparent => 0,
        Folders::Off => 0,
        Folders::Clear => black(l.folders_clear),
        Folders::Frosted => FROSTED | black(l.folders_frosted),
        Folders::Liquid => LIQUID | black(smooth_shapes::color::veil(l.folders_liquid)),
    };
    // The letters come with the glass, or not at all.
    if glass != 0 && l.folders_letters {
        glass | LETTERS
    } else {
        glass
    }
}

/// Whether Explorer has crashed, going by the code it ended with and how long it had the glass. The Task Manager ends
/// programs with 1, which people also do with one that hangs.
fn crashed(code: u32, had: Duration) -> bool {
    code >= 0xc000_0000 || (code == 1 && had < SOON)
}
const SOON: Duration = Duration::from_secs(60);
/// Whether to leave Explorer alone from now on. It also crashes by itself now and then, so one time long after it got the
/// glass says nothing, but one right after it does, and so does a second one within minutes. `before`: how long ago the
/// last crash was. Several windows that go down together are one.
pub fn too_much(code: u32, had: Duration, before: Option<Duration>) -> bool {
    crashed(code, had) && (had < SOON || before.is_some_and(|b| b > Duration::from_secs(5) && b < Duration::from_secs(600)))
}
/// Whether the Settings of Windows have crashed so soon after they were changed that it is better left. Windows, and
/// people who end them, use other codes.
pub fn rooms_fell(code: u32, had: Duration) -> bool {
    (0xc000_0000..0xd000_0000).contains(&code) && had < SOON
}
/// Whether that end is one to remember.
pub fn counts(code: u32, had: Duration) -> bool {
    crashed(code, had)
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
        assert_eq!(look(&of(Folders::Frosted), true, true) & (FROSTED | LIQUID), FROSTED);
        assert_eq!(look(&of(Folders::Liquid), true, true) & (FROSTED | LIQUID), LIQUID);
        assert_eq!(look(&of(Folders::Liquid), false, true), 0);
        let ours = |folders| look(&Look { folders, folders_letters: true, ..Default::default() }, true, true);
        assert_eq!(ours(Folders::Off), 0);
        assert_eq!(ours(Folders::Clear), look(&of(Folders::Clear), true, true) | LETTERS);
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
        assert_eq!(alpha(&l), 64);
        l.folders = Folders::Liquid;
        *tint(&mut l).unwrap() = 0.0;
        assert!((20..50).contains(&alpha(&l)), "some tint is always there");
        *tint(&mut l).unwrap() = most(&l);
        assert_eq!(alpha(&l), 230);
        l.folders = Folders::Off;
        assert!(tint(&mut l).is_none());
    }
    #[test]
    fn a_crash_is_told_from_an_end() {
        assert!(
            rooms_fell(0xc000_0005, Duration::from_secs(3))
                && !rooms_fell(1, Duration::from_secs(3))
                && !rooms_fell(u32::MAX, Duration::from_secs(3))
                && !rooms_fell(0xc000_0005, Duration::from_secs(3000))
        );
        let (soon, late) = (Duration::from_secs(5), Duration::from_secs(5000));
        assert!(crashed(0xc000_0005, late) && crashed(0xc000_0409, soon));
        assert!(!crashed(0, soon));
        assert!(crashed(1, soon) && !crashed(1, late));
        // Signing out.
        assert!(!crashed(0x4001_0004, soon));
        let ago = |s| Some(Duration::from_secs(s));
        let bad = 0xc000_0005;
        assert!(too_much(bad, soon, None) && !too_much(0, soon, ago(60)));
        // By itself, after hours; two windows at once; and again within minutes.
        assert!(!too_much(bad, late, None) && !too_much(bad, late, ago(0)) && !too_much(bad, late, ago(3600)));
        assert!(too_much(bad, late, ago(120)));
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
