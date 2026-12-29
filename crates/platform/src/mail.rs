//! A mailbox: the encrypted connection, the password in the Windows vault, a thread that asks and sends, and one that
//! waits for new letters.
use crate::Post;
use smooth_core::mail::{self, Letter, Mailbox, Sent, Trouble, Wire};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Networking::HostName;
use windows::Networking::Sockets::*;
use windows::Storage::Streams::*;
use windows::Win32::Security::Credentials::*;

/// Long enough for a slow line, short enough to notice that nothing comes.
const WAIT: Duration = Duration::from_secs(25);
/// A connection is kept this long for the next question.
const KEEP: Duration = Duration::from_secs(60);
const LATEST: u32 = 40;
/// Servers hang up after half an hour of silence, so begin again before that.
const SILENCE: Duration = Duration::from_secs(20 * 60);
const READ: &str = "993";
const SEND: &str = "465";

pub struct Tls {
    socket: StreamSocket,
    out: DataWriter,
    from: DataReader,
    patience: Duration,
}
/// Wait for Windows, but not for ever.
macro_rules! wait {
    ($op:expr) => {
        wait!($op, WAIT)
    };
    ($op:expr, $time:expr) => {{
        let op = $op?;
        let (tx, rx) = channel();
        op.when(move |r| drop(tx.send(r)))?;
        match rx.recv_timeout($time) {
            Ok(r) => r?,
            Err(_) => {
                let _ = op.Cancel();
                return Err(windows::Win32::Foundation::E_ABORT.into());
            }
        }
    }};
}
impl Tls {
    /// Windows checks that the certificate belongs to `host` and is trusted; otherwise there is no connection.
    pub fn open(host: &str, port: &str) -> Result<Tls> {
        let socket = StreamSocket::new()?;
        wait!(socket.ConnectWithProtectionLevelAsync(&HostName::CreateHostName(&host.into())?, &port.into(), SocketProtectionLevel::Tls12));
        let from = DataReader::CreateDataReader(&socket.InputStream()?)?;
        from.SetInputStreamOptions(InputStreamOptions::Partial)?;
        Ok(Tls { out: DataWriter::CreateDataWriter(&socket.OutputStream()?)?, from, socket, patience: WAIT })
    }
    fn put(&mut self, b: &[u8]) -> Result<()> {
        self.out.WriteBytes(b)?;
        wait!(self.out.StoreAsync());
        Ok(())
    }
    fn get(&mut self) -> Result<Vec<u8>> {
        let n = wait!(self.from.LoadAsync(32768), self.patience);
        let mut b = vec![0; n as usize];
        self.from.ReadBytes(&mut b)?;
        Ok(b)
    }
}
impl Drop for Tls {
    fn drop(&mut self) {
        let _ = self.socket.Close();
    }
}
impl Wire for Tls {
    fn send(&mut self, b: &[u8]) -> std::result::Result<(), Trouble> {
        self.put(b).map_err(|_| Trouble::Offline)
    }
    fn receive(&mut self) -> std::result::Result<Vec<u8>, Trouble> {
        self.get().map_err(|_| Trouble::Offline)
    }
}

// The vault. Only this Windows account can read what is in it.

fn place(address: &str) -> HSTRING {
    format!("MyShell mail: {}", address.to_lowercase()).into()
}
pub fn keep_password(address: &str, password: &str) -> Result<()> {
    let (at, user) = (place(address), HSTRING::from(address));
    let mut b = password.as_bytes().to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(at.as_ptr() as _),
        UserName: PWSTR(user.as_ptr() as _),
        CredentialBlobSize: b.len() as u32,
        CredentialBlob: b.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    let r = unsafe { CredWriteW(&c, 0) };
    b.fill(0);
    r
}
fn password(address: &str) -> Option<String> {
    unsafe {
        let mut p = std::ptr::null_mut();
        CredReadW(&place(address), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        let s = (!c.CredentialBlob.is_null()).then(|| std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)).and_then(|b| String::from_utf8(b.to_vec()).ok());
        CredFree(p as _);
        s
    }
}
pub fn forget_password(address: &str) {
    unsafe {
        let _ = CredDeleteW(&place(address), CRED_TYPE_GENERIC, None);
    }
}

// The thread.

pub enum Cmd {
    /// Try this password, and keep it if it is right.
    Join(String),
    Look,
    Read(u32),
    Mark(u32, bool),
    /// Send this as an answer to the letter.
    Answer(Letter, String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Joined,
    Letters(Vec<Letter>),
    Text(u32, String),
    /// Something has come in.
    News,
    /// What became of the answer to this letter.
    Sent(u32, Sent),
    Trouble(Trouble),
}

fn answer(own: &str, l: &Letter, text: &str) -> Sent {
    let Some(host) = mail::post(own, l) else { return Sent::No("This letter cannot be answered from here".into()) };
    let Some(p) = password(own) else { return Sent::No("The password is missing".into()) };
    let Ok(mut t) = Tls::open(host, SEND) else { return Sent::No("No connection".into()) };
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let letter = mail::compose(own, l, text, crate::util::now(), &format!("{nanos:x}.{:x}", std::process::id()));
    mail::hand_in(&mut t, own, &p, &l.answer_to, &letter)
}

/// Waits for new letters until it is dropped.
struct Watch {
    _stay: Sender<()>,
    line: Arc<Mutex<Option<StreamSocket>>>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        // Otherwise the thread would notice only at the end of the silence.
        if let Some(s) = self.line.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = s.Close();
        }
    }
}
fn watch(address: String, host: String, post: Post<Event>) -> Watch {
    let (stay, left) = channel::<()>();
    let line = Arc::new(Mutex::new(None));
    let mine = line.clone();
    crate::util::thread("mail watch", move || {
        const SHORT: Duration = Duration::from_secs(30);
        let mut pause = SHORT;
        loop {
            let since = Instant::now();
            let r = (|| -> std::result::Result<(), Trouble> {
                let p = password(&address).ok_or(Trouble::Refused(String::new()))?;
                let t = Tls::open(&host, READ).map_err(|_| Trouble::Offline)?;
                *mine.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.socket.clone());
                if left.try_recv() == Err(TryRecvError::Disconnected) {
                    return Err(Trouble::Offline);
                }
                let mut m = Mailbox::open(t, &address, &p)?;
                m.wire().patience = SILENCE;
                loop {
                    m.wait()?;
                    post(Event::News);
                }
            })();
            // Wrong password, or a server that does not know how: then only the look every few minutes is left.
            if !matches!(r, Err(Trouble::Offline)) {
                return;
            }
            pause = if since.elapsed() > Duration::from_secs(60) { SHORT } else { (pause * 2).min(Duration::from_secs(600)) };
            if left.recv_timeout(pause) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        }
    });
    Watch { _stay: stay, line }
}

/// Ends when the sender is dropped.
pub fn start(address: String, host: String, post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    crate::util::thread("mail", move || {
        let mut open: Option<(Mailbox<Tls>, Instant)> = None;
        let mut watching: Option<Watch> = None;
        loop {
            let cmd = match if open.is_some() { rx.recv_timeout(KEEP) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } {
                Ok(c) => c,
                Err(e) => {
                    if let Some((m, _)) = open.take() {
                        m.leave();
                    }
                    match e {
                        RecvTimeoutError::Timeout => continue,
                        RecvTimeoutError::Disconnected => return,
                    }
                }
            };
            let connect = |given: Option<&str>| {
                let p = given.map(String::from).or_else(|| password(&address)).ok_or(Trouble::Refused(String::new()))?;
                Mailbox::open(Tls::open(&host, READ).map_err(|_| Trouble::Offline)?, &address, &p)
            };
            if let Cmd::Answer(l, text) = &cmd {
                post(Event::Sent(l.uid, answer(&address, l, text)));
                continue;
            }
            if let Cmd::Join(p) = &cmd {
                match connect(Some(p)) {
                    Ok(m) if keep_password(&address, p).is_ok() => {
                        open = Some((m, Instant::now()));
                        post(Event::Joined);
                    }
                    Ok(_) => {
                        post(Event::Trouble(Trouble::Other("Windows did not keep the password".into())));
                        continue;
                    }
                    Err(t) => {
                        post(Event::Trouble(t));
                        continue;
                    }
                }
            }
            // A connection that was left alone may have ended without a word: then once more with a new one.
            for turn in 0..2 {
                let old = open.take();
                let kept = old.is_some();
                let mut m = match old.map(|o| o.0).map_or_else(|| connect(None), Ok) {
                    Ok(m) => m,
                    Err(t) => {
                        post(Event::Trouble(t));
                        break;
                    }
                };
                let r = match &cmd {
                    Cmd::Join(_) | Cmd::Look => m.latest(LATEST).map(|l| post(Event::Letters(l))),
                    Cmd::Read(uid) => m.text(*uid).map(|t| post(Event::Text(*uid, t))),
                    Cmd::Mark(uid, seen) => m.mark(*uid, *seen),
                    Cmd::Answer(..) => Ok(()),
                };
                match r {
                    Err(Trouble::Offline) if kept && turn == 0 => continue,
                    Err(Trouble::Offline) => post(Event::Trouble(Trouble::Offline)),
                    r => {
                        match r {
                            Ok(()) => {
                                watching.get_or_insert_with(|| watch(address.clone(), host.clone(), post.clone()));
                            }
                            Err(t) => post(Event::Trouble(t)),
                        }
                        open = Some((m, Instant::now()));
                    }
                }
                break;
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_vault_keeps_and_forgets() {
        let who = format!("test-{}@myshell.example", std::process::id());
        assert_eq!(password(&who), None);
        keep_password(&who, "not a real one: żółw").unwrap();
        assert_eq!(password(&who).as_deref(), Some("not a real one: żółw"));
        forget_password(&who);
        assert_eq!(password(&who), None);
    }
    /// Goes online, but signs in nowhere.
    #[test]
    #[ignore]
    fn servers_answer_and_wrong_names_are_refused() {
        for host in ["imap.gmail.com", "imap.mail.me.com"] {
            let mut t = Tls::open(host, READ).unwrap();
            assert!(String::from_utf8_lossy(&t.get().unwrap()).starts_with("* OK"), "{host}");
            t.put(b"a LOGOUT\r\n").unwrap();
            assert!(String::from_utf8_lossy(&t.get().unwrap()).contains("BYE"), "{host}");
        }
        assert!(Tls::open("no-such-host.invalid", READ).is_err());
        let mut t = Tls::open("smtp.gmail.com", SEND).unwrap();
        assert!(String::from_utf8_lossy(&t.get().unwrap()).starts_with("220 "));
        t.put(b"EHLO localhost\r\n").unwrap();
        let can = String::from_utf8_lossy(&t.get().unwrap()).into_owned();
        assert!(can.lines().any(|l| l.contains("AUTH") && l.contains(" PLAIN")), "{can}");
        t.put(b"QUIT\r\n").unwrap();
    }
}
