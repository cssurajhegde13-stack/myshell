//! Programs that are used for calls. One of them listening to the microphone means that there is a call.

pub struct Caller {
    /// The program, without its folder and `.exe`.
    exe: &'static str,
    pub name: &'static str,
    /// What its button for hanging up is called.
    pub hang_up: &'static [&'static str],
}
const fn c(exe: &'static str, name: &'static str, hang_up: &'static [&'static str]) -> Caller {
    Caller { exe, name, hang_up }
}
const DISCORD: &[&str] = &["Disconnect"];
const TEAMS: &[&str] = &["Leave", "Hang up", "Leave (Ctrl+Shift+H)", "Hang up (Ctrl+Shift+H)"];
const ALL: &[Caller] = &[
    c("discord", "Discord", DISCORD),
    c("discordptb", "Discord", DISCORD),
    c("discordcanary", "Discord", DISCORD),
    c("ms-teams", "Teams", TEAMS),
    c("teams", "Teams", TEAMS),
    c("zoom", "Zoom", &["Leave", "Leave meeting", "End"]),
    c("whatsapp", "WhatsApp", &["End call"]),
    c("whatsapp.root", "WhatsApp", &["End call"]),
    c("slack", "Slack", &["Leave huddle", "Leave Huddle"]),
    c("skype", "Skype", &["End call", "Leave"]),
    c("telegram", "Telegram", &[]),
    c("signal", "Signal", &["End call", "Leave call", "End"]),
    c("viber", "Viber", &["End call"]),
    c("ciscocollabhost", "Webex", &["Leave", "End call", "Leave meeting"]),
    c("ts3client_win64", "TeamSpeak", &[]),
    c("teamspeak", "TeamSpeak", &[]),
];

pub fn caller(path: &str) -> Option<&'static Caller> {
    let file = path.rsplit(['\\', '/']).next()?.to_lowercase();
    let stem = file.strip_suffix(".exe").unwrap_or(&file);
    ALL.iter().find(|c| c.exe == stem)
}
/// The call among the programs that listen. One that is known already stays.
pub fn on_call<'a>(listening: &'a [String], now: Option<&str>) -> Option<&'a String> {
    let same = listening.iter().find(|p| Some(p.as_str()) == now);
    same.or_else(|| listening.iter().find(|p| caller(p).is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_calls() {
        assert_eq!(caller(r"C:\Users\A\AppData\Local\Discord\app-1.0\Discord.exe").map(|c| c.name), Some("Discord"));
        assert_eq!(caller(r"C:\Program Files\WindowsApps\x\WhatsApp.Root.exe").map(|c| c.name), Some("WhatsApp"));
        assert!(caller(r"C:\obs64.exe").is_none() && caller("").is_none());
    }
    #[test]
    fn a_second_one_does_not_take_over() {
        let v = [r"C:\Discord.exe".to_string(), r"C:\obs64.exe".into(), r"C:\Zoom.exe".into()];
        assert_eq!(on_call(&v, None), Some(&v[0]));
        assert_eq!(on_call(&v, Some(r"C:\Zoom.exe")), Some(&v[2]));
        assert_eq!(on_call(&v[1..2], Some(r"C:\Zoom.exe")), None);
    }
}
