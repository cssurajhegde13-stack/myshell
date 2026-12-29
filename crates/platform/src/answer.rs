//! Answering a notification: the text goes to the program that sent it, the same way Windows hands it over.
use crate::util::{reg_text, thread};
use smooth_core::toast::{activator, Reply};
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::ApplicationModel::AppInfo;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA};

/// A program may have to be started first.
const PATIENCE: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The program has it. What it does with it is up to the program.
    Taken,
    /// It never got there.
    Refused,
    /// It may have got there or not.
    Unknown,
}

/// Can the program behind this notification be handed an answer?
pub fn possible(aumid: &str) -> bool {
    door(aumid).is_some()
}
/// Takes as long as the program does, so not for the interface's thread.
pub fn send(aumid: &str, to: &Reply, text: &str) -> Outcome {
    let Some(clsid) = door(aumid) else { return Outcome::Refused };
    let (tx, rx) = channel();
    let (aumid, to, text) = (aumid.to_string(), to.clone(), text.to_string());
    thread("answer", move || {
        let _ = tx.send(hand(&clsid, &aumid, &to, &text));
    });
    rx.recv_timeout(PATIENCE).unwrap_or(Outcome::Unknown)
}
fn hand(clsid: &GUID, aumid: &str, to: &Reply, text: &str) -> Outcome {
    unsafe {
        let Ok(program) = CoCreateInstance::<_, INotificationActivationCallback>(clsid, None, CLSCTX_LOCAL_SERVER) else { return Outcome::Refused };
        let (key, value) = (HSTRING::from(&to.input), HSTRING::from(text));
        let data = [NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(key.as_ptr()), Value: PCWSTR(value.as_ptr()) }];
        match program.Activate(&HSTRING::from(aumid), &HSTRING::from(&to.arguments), &data) {
            Ok(()) => Outcome::Taken,
            // It was reached, so it may have done its work before it failed.
            Err(_) => Outcome::Unknown,
        }
    }
}

/// The object a program offers for this. Looked for once: it takes reading files.
fn door(aumid: &str) -> Option<GUID> {
    static KNOWN: Mutex<Vec<(String, Option<GUID>)>> = Mutex::new(vec![]);
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(d) = known().iter().find(|k| k.0 == aumid) {
        return d.1;
    }
    // Not locked meanwhile: this can take half a second.
    let d = if aumid.is_empty() { None } else { registered(aumid).or_else(|| packaged(aumid)).or_else(|| crate::apps::shortcut_activator(aumid)) };
    known().push((aumid.to_string(), d));
    d
}
fn registered(aumid: &str) -> Option<GUID> {
    let key = format!(r"Software\Classes\AppUserModelId\{aumid}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| guid(&reg_text(root, &key, "CustomActivator")?))
}
fn packaged(aumid: &str) -> Option<GUID> {
    let (_, app) = aumid.split_once('!')?;
    let place = AppInfo::GetFromAppUserModelId(&HSTRING::from(aumid)).ok()?.Package().ok()?.InstalledPath().ok()?;
    let manifest = std::fs::read_to_string(PathBuf::from(place.to_os_string()).join("AppxManifest.xml")).ok()?;
    guid(&activator(&manifest, app)?)
}
fn guid(s: &str) -> Option<GUID> {
    let s = format!("{{{}}}", s.trim().trim_matches(['{', '}']));
    unsafe { CLSIDFromString(&HSTRING::from(s)) }.ok().filter(|g| *g != GUID::zeroed())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_come_with_and_without_braces() {
        let g = GUID::from_u128(0x53E31837_6600_4A81_9395_75CFFE746F94);
        assert_eq!(guid("53E31837-6600-4A81-9395-75CFFE746F94"), Some(g));
        assert_eq!(guid(" {53e31837-6600-4a81-9395-75cffe746f94} "), Some(g));
        for x in ["", "{}", "x", "{00000000-0000-0000-0000-000000000000}"] {
            assert_eq!(guid(x), None, "{x}");
        }
    }
    #[test]
    fn nobody_is_not_answered() {
        let to = Reply { input: "a".into(), hint: String::new(), arguments: String::new() };
        assert!(!possible("") && !possible("Smooth.No.Such.App") && !possible("no_such!App"));
        assert_eq!(send("Smooth.No.Such.App", &to, "x"), Outcome::Refused);
    }
}
