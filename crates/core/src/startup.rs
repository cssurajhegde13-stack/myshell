//! What starts with Windows: reading and writing the marks of the Startup page.

/// Windows keeps twelve bytes for each entry. An odd first one means that it is switched off.
pub fn on(mark: Option<&[u8]>) -> bool {
    mark.and_then(|m| m.first()).is_none_or(|b| b % 2 == 0)
}
/// `now`: the time as Windows files have it. It is written down when something is switched off.
pub fn mark(on: bool, now: u64) -> [u8; 12] {
    let mut m = [0; 12];
    m[0] = if on { 2 } else { 3 };
    if !on {
        m[4..].copy_from_slice(&now.to_le_bytes());
    }
    m
}
/// The program in a command line: `"C:\a b\x.exe" --quiet`, or the same without quotes.
pub fn program(command: &str) -> &str {
    let c = command.trim();
    if let Some(q) = c.strip_prefix('"') {
        return q.split('"').next().unwrap_or(q);
    }
    // ASCII only, so that every position in one is a position in the other.
    let low = c.to_ascii_lowercase();
    low.match_indices(".exe").map(|(i, _)| i + 4).find(|i| c[*i..].chars().next().is_none_or(char::is_whitespace)).map_or_else(|| c.split(' ').next().unwrap_or(c), |i| &c[..i])
}
/// Part of Windows, or this program: ending it would take the desktop along.
pub fn vital(exe: &str, windows: &str, own: &str) -> bool {
    let e = exe.to_lowercase();
    let w = windows.trim_end_matches('\\').to_lowercase() + "\\";
    // Small programs in there that people start by themselves.
    let harmless = ["notepad.exe", "mspaint.exe", "calc.exe", "cmd.exe", "powershell.exe", "write.exe", "taskmgr.exe", "regedit.exe"];
    e == own.to_lowercase() || e.starts_with(&w) && !harmless.iter().any(|h| e.rsplit('\\').next() == Some(h)) || !e.contains('\\')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_can_be_read_back() {
        assert!(on(None) && on(Some(&[])) && on(Some(&[2, 0])) && on(Some(&[6])) && !on(Some(&[3, 0])) && !on(Some(&[7])));
        assert!(on(Some(&mark(true, 5))) && !on(Some(&mark(false, 5))));
        assert_eq!(mark(true, 5), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(mark(false, 0x0102), [3, 0, 0, 0, 2, 1, 0, 0, 0, 0, 0, 0]);
    }
    #[test]
    fn programs_in_command_lines() {
        assert_eq!(program(r#""C:\a b\x.exe" --quiet "y.exe""#), r"C:\a b\x.exe");
        assert_eq!(program(r"C:\Program Files\X\x.EXE /min"), r"C:\Program Files\X\x.EXE");
        assert_eq!(program(r"C:\my.exe.d\x.exe"), r"C:\my.exe.d\x.exe");
        assert_eq!((program("rundll32 a,b"), program(""), program("\"")), ("rundll32", "", ""));
    }
    #[test]
    fn windows_itself_is_left_alone() {
        let v = |e: &str| vital(e, r"C:\WINDOWS", r"C:\Apps\MyShell.exe");
        assert!(v(r"c:\windows\explorer.exe") && v(r"C:\Windows\System32\svchost.exe") && v(r"C:\apps\myshell.exe") && v("Registry"));
        assert!(!v(r"C:\Windows\System32\notepad.exe") && !v(r"C:\Windows2\x.exe") && !v(r"D:\Game\g.exe"));
    }
}
