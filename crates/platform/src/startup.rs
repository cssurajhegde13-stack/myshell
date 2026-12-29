//! What starts with Windows, from the places the Startup page of Task Manager reads as well. Apps from the
//! Store keep their own list, which only Windows can change.
use crate::util;
use smooth_core::startup as marks;
use windows::core::*;
use windows::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const MARKS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Entry {
    pub name: String,
    /// The program or shortcut, to show its picture.
    pub path: String,
    pub on: bool,
    /// For everybody on this computer. Changing that takes an administrator.
    pub everybody: bool,
    /// Where its mark is: the last part of the key, and its name there.
    key: &'static str,
    id: String,
}
impl Entry {
    /// One that stands for nothing, for pictures of the list.
    pub fn example(name: &str, path: &str, on: bool, everybody: bool) -> Entry {
        Entry { name: name.into(), path: path.into(), on, everybody, ..Default::default() }
    }
}

fn values(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_ok() {
            let mut b = vec![0u16; 16384];
            let mut n = b.len() as u32;
            while RegEnumValueW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
                out.push(String::from_utf16_lossy(&b[..n as usize]));
                n = b.len() as u32;
            }
            let _ = RegCloseKey(k);
        }
    }
    out
}

pub fn list() -> Vec<Entry> {
    let mut out = vec![];
    let on = |root, key: &str, id: &str| marks::on(util::reg_bytes(root, &format!(r"{MARKS}\{key}"), id).as_deref());
    for (root, path, key) in [(HKEY_CURRENT_USER, RUN, "Run"), (HKEY_LOCAL_MACHINE, RUN, "Run"), (HKEY_LOCAL_MACHINE, RUN32, "Run32")] {
        for id in values(root, path) {
            let Some(command) = util::reg_text(root, path, &id).filter(|c| !c.trim().is_empty() && !id.is_empty()) else { continue };
            out.push(Entry { name: id.clone(), path: marks::program(&command).into(), on: on(root, key, &id), everybody: root == HKEY_LOCAL_MACHINE, key, id });
        }
    }
    for (var, root) in [("APPDATA", HKEY_CURRENT_USER), ("ProgramData", HKEY_LOCAL_MACHINE)] {
        let Some(dir) = std::env::var_os(var).map(|d| std::path::PathBuf::from(d).join(FOLDER)) else { continue };
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_file())) {
            let id = f.file_name().to_string_lossy().into_owned();
            if id.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = f.path();
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            out.push(Entry { name, path: path.to_string_lossy().into_owned(), on: on(root, "StartupFolder", &id), everybody: root == HKEY_LOCAL_MACHINE, key: "StartupFolder", id });
        }
    }
    out.sort_by_key(|e| (e.everybody, e.name.to_lowercase()));
    out
}
/// Only for those of the user. The entry itself stays, so that it can be switched on again.
pub fn set(e: &Entry, on: bool) -> bool {
    if e.everybody {
        return false;
    }
    // Windows counts in tenths of a microsecond since 1601.
    let now = (util::now() + 11_644_473_600) as u64 * 10_000_000;
    let m = marks::mark(on, now);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{MARKS}\{}", e.key)), &HSTRING::from(&e.id), REG_BINARY.0, Some(m.as_ptr() as _), m.len() as u32) }.is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn can_be_listed() {
        for e in super::list() {
            assert!(!e.name.is_empty() && !e.id.is_empty() && !e.path.is_empty());
        }
    }
    #[test]
    #[ignore = "writes an entry of its own to the registry for a moment"]
    fn can_be_switched() {
        use std::process::Command;
        let run = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let marks = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
        let reg = |a: &[&str]| Command::new("reg").args(a).output().unwrap().status.success();
        assert!(reg(&["add", run, "/v", "MyShellSwitchTest", "/d", r"C:\Windows\notepad.exe", "/f"]));
        let find = || super::list().into_iter().find(|e| e.name.contains("MyShellSwitchTest") || e.id == "MyShellSwitchTest").unwrap();
        let seen: Vec<bool> = [None, Some(false), Some(true)]
            .into_iter()
            .map(|to| {
                if let Some(on) = to {
                    assert!(super::set(&find(), on));
                }
                find().on
            })
            .collect();
        reg(&["delete", run, "/v", "MyShellSwitchTest", "/f"]);
        reg(&["delete", marks, "/v", "MyShellSwitchTest", "/f"]);
        assert_eq!(seen, [true, false, true]);
    }
}
