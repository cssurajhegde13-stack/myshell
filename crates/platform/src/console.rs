//! A command line without a window, for the terminal in the dock, and programs that are asked something and answer.
use crate::{util, Post};
use std::io::{BufRead, Read, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows::Win32::System::Console::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::*;

/// Something that is closed when nobody needs it any more, and may be used by any thread.
struct Owned(isize);
impl Owned {
    fn get(&self) -> HANDLE {
        HANDLE(self.0 as _)
    }
}
impl From<HANDLE> for Owned {
    fn from(h: HANDLE) -> Self {
        Owned(h.0 as isize)
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.get());
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// There is something to `take`.
    Text,
    Ended,
}

pub struct Console {
    con: isize,
    input: std::sync::mpsc::Sender<Vec<u8>>,
    out: Arc<Mutex<Vec<u8>>>,
}
/// So much may wait to be shown before the program has to.
const WAITING: usize = 1 << 20;

fn size(w: usize, h: usize) -> COORD {
    COORD { X: w.clamp(2, 1000) as i16, Y: h.clamp(2, 1000) as i16 }
}
impl Console {
    /// `command` is ours and never holds anything a user or a program has written.
    pub fn start(command: &str, dir: &Path, w: usize, h: usize, post: Post<News>) -> Result<Console> {
        unsafe {
            let (mut in_read, mut in_write, mut out_read, mut out_write) = Default::default();
            CreatePipe(&mut in_read, &mut in_write, None, 0)?;
            let (in_read, in_write) = (Owned::from(in_read), Owned::from(in_write));
            CreatePipe(&mut out_read, &mut out_write, None, 0)?;
            let (out_read, out_write) = (Owned::from(out_read), Owned::from(out_write));
            let con = CreatePseudoConsole(size(w, h), in_read.get(), out_write.get(), 0)?;
            // The console has its own copies of these. The ends have to be ours alone, or nobody notices the end.
            drop((in_read, out_write));
            let process = match spawn(con, command, dir) {
                Ok(p) => p,
                Err(e) => {
                    drop(out_read);
                    ClosePseudoConsole(con);
                    return Err(e);
                }
            };
            let out = Arc::new(Mutex::new(Vec::new()));
            let (all, tell) = (out.clone(), post.clone());
            util::thread("terminal", move || {
                let mut b = vec![0u8; 1 << 16];
                loop {
                    let mut n = 0;
                    if ReadFile(out_read.get(), Some(&mut b), Some(&mut n), None).is_err() || n == 0 {
                        return;
                    }
                    let first = {
                        let mut a = all.lock().unwrap();
                        a.extend_from_slice(&b[..n as usize]);
                        a.len() == n as usize
                    };
                    if first {
                        tell(News::Text);
                    }
                    // Much at once is painted once.
                    std::thread::sleep(Duration::from_millis(6));
                    while all.lock().unwrap().len() > WAITING && Arc::strong_count(&all) > 1 {
                        std::thread::sleep(Duration::from_millis(6));
                    }
                }
            });
            util::thread("terminal end", move || {
                WaitForSingleObject(process.get(), INFINITE);
                // Its last words are on their way.
                std::thread::sleep(Duration::from_millis(60));
                post(News::Ended);
            });
            // A program that does not read must not hold up the interface.
            let (input, rx) = std::sync::mpsc::channel::<Vec<u8>>();
            util::thread("terminal keys", move || {
                while let Ok(b) = rx.recv() {
                    let mut rest = &b[..];
                    while !rest.is_empty() {
                        let mut n = 0;
                        if WriteFile(in_write.get(), Some(rest), Some(&mut n), None).is_err() || n == 0 {
                            return;
                        }
                        rest = &rest[n as usize..];
                    }
                }
            });
            Ok(Console { con: con.0, input, out })
        }
    }
    pub fn take(&self) -> Vec<u8> {
        std::mem::take(&mut self.out.lock().unwrap())
    }
    pub fn write(&self, s: &str) {
        if !s.is_empty() {
            let _ = self.input.send(s.as_bytes().to_vec());
        }
    }
}
impl Drop for Console {
    /// Everything that still uses it is told to end.
    fn drop(&mut self) {
        let con = self.con;
        // Older versions of Windows wait here until all has been read.
        util::thread("terminal close", move || unsafe { ClosePseudoConsole(HPCON(con)) });
    }
}
unsafe fn spawn(con: HPCON, command: &str, dir: &Path) -> Result<Owned> {
    unsafe {
        let mut n = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut n);
        // Aligned for the pointers it holds.
        let mut room = vec![0usize; n.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr() as _);
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut n)?;
        let done = UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, Some(con.0 as _), size_of::<HPCON>(), None, None).and_then(|_| {
            let mut s = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
            s.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            // Without this it would write to where we were started from, if that was a console.
            s.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            let mut line: Vec<u16> = command.encode_utf16().chain([0]).collect();
            let mut p = PROCESS_INFORMATION::default();
            CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT, None, &HSTRING::from(dir.as_os_str()), &s.StartupInfo, &mut p)?;
            let _ = CloseHandle(p.hThread);
            Ok(Owned::from(p.hProcess))
        });
        DeleteProcThreadAttributeList(list);
        done
    }
}

/// Where a program for the command line is: on the path, or where its installers put it.
pub fn find(name: &str) -> Option<PathBuf> {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect()).unwrap_or_default();
    dirs.extend(var("USERPROFILE").map(|d| d.join(r".local\bin")));
    dirs.extend(var("LOCALAPPDATA").map(|d| d.join(r"Microsoft\WinGet\Links")));
    dirs.extend(var("APPDATA").map(|d| d.join("npm")));
    ["exe", "cmd"].iter().find_map(|e| dirs.iter().map(|d| d.join(format!("{name}.{e}"))).find(|p| p.is_file()))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    Line(String),
    /// It has ended: whether it went well, and the last it had to complain about.
    Ended(bool, String),
}
/// A program that works on an answer. It and all it has started end with this.
pub struct Talk {
    _job: Owned,
}
/// `args` are ours; what the user has written goes in as `question` and never stands on a command line.
pub fn talk(exe: &Path, args: &[String], dir: &Path, question: String, post: Post<Heard>) -> std::io::Result<Talk> {
    unsafe {
        let job = Owned::from(CreateJobObjectW(None, None)?);
        let mut rule = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        rule.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job.get(), JobObjectExtendedLimitInformation, &rule as *const _ as _, size_of_val(&rule) as u32)?;
        let mut c = Command::new(exe);
        c.args(args).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        // They would make it believe that it is part of another talk.
        for v in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SSE_PORT", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CODE_CHILD_SESSION"] {
            c.env_remove(v);
        }
        let mut p = c.spawn()?;
        if let Err(e) = AssignProcessToJobObject(job.get(), HANDLE(p.as_raw_handle())) {
            let _ = p.kill();
            return Err(e.into());
        }
        let (stdin, stdout, stderr) = (p.stdin.take(), p.stdout.take(), p.stderr.take());
        util::thread("question", move || {
            if let Some(mut i) = stdin {
                let _ = i.write_all(question.as_bytes());
            }
        });
        let wrong = Arc::new(Mutex::new(String::new()));
        let w = wrong.clone();
        util::thread("complaints", move || {
            let mut e = stderr;
            let mut b = [0u8; 4096];
            while let Some(n) = e.as_mut().and_then(|e| e.read(&mut b).ok()).filter(|n| *n > 0) {
                let mut w = w.lock().unwrap();
                w.push_str(&String::from_utf8_lossy(&b[..n]));
                // Only the end is of interest.
                let cut = w.len().saturating_sub(4000);
                if let Some(i) = (cut..w.len()).find(|i| w.is_char_boundary(*i)).filter(|i| *i > 0) {
                    w.drain(..i);
                }
            }
        });
        util::thread("answer", move || {
            let mut r = std::io::BufReader::new(stdout.unwrap());
            let mut line = vec![];
            while r.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                post(Heard::Line(String::from_utf8_lossy(&line).trim_end().to_string()));
                line.clear();
            }
            let ok = p.wait().is_ok_and(|s| s.success());
            std::thread::sleep(Duration::from_millis(30));
            let last = wrong.lock().unwrap().trim().to_string();
            post(Heard::Ended(ok, last));
        });
        Ok(Talk { _job: job })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Instant;
    fn poster<T: Send + 'static>() -> (Post<T>, std::sync::mpsc::Receiver<T>) {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        (Arc::new(move |v| drop(tx.lock().unwrap().send(v))), rx)
    }
    fn windows() -> PathBuf {
        std::env::var_os("SystemRoot").map(PathBuf::from).unwrap()
    }
    #[test]
    fn a_command_line_can_be_typed_into() {
        let (post, rx) = poster();
        let c = Console::start("cmd.exe /d /q /k prompt $G", &windows(), 40, 10, post).unwrap();
        let mut t = smooth_core::term::Term::new(40, 10);
        c.write("echo a%PATHEXT:~0,4%b\r");
        let since = Instant::now();
        let all = |t: &smooth_core::term::Term| (0..t.count()).map(|i| t.text(i)).collect::<Vec<_>>().join("\n");
        while !all(&t).contains("a.COMb") && since.elapsed() < Duration::from_secs(15) {
            let _ = rx.recv_timeout(Duration::from_secs(1));
            t.write(&c.take());
            c.write(&std::mem::take(&mut t.reply));
        }
        assert!(all(&t).contains("a.COMb"), "{}", all(&t));
        c.write("exit\r");
        while rx.recv_timeout(Duration::from_secs(10)).unwrap() != News::Ended {}
    }
    #[test]
    fn a_question_goes_in_and_an_answer_comes_out() {
        let (post, rx) = poster();
        let _t = talk(&windows().join(r"System32\findstr.exe"), &["/n".into(), "b".into()], &windows(), "abc\nxyz\n& b\n".into(), post).unwrap();
        let got: Vec<Heard> = (0..3).map(|_| rx.recv_timeout(Duration::from_secs(10)).unwrap()).collect();
        assert_eq!(got, [Heard::Line("1:abc".into()), Heard::Line("3:& b".into()), Heard::Ended(true, String::new())]);
    }
    #[test]
    fn it_ends_when_nobody_wants_the_answer() {
        let (post, rx) = poster();
        // Waits for more than there is.
        let t = talk(&windows().join(r"System32\PING.EXE"), &["-n".into(), "60".into(), "127.0.0.1".into()], &windows(), String::new(), post).unwrap();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(10)), Ok(Heard::Line(_))));
        drop(t);
        let since = Instant::now();
        while !matches!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), Heard::Ended(..)) {}
        assert!(since.elapsed() < Duration::from_secs(5));
    }
}
