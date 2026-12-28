//! A mailbox: the encrypted connection, the password in the Windows vault, and a thread that asks now and then.
use crate::Post;
use smooth_core::mail::{Letter, Mailbox, Trouble, Wire};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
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

pub struct Tls {
    socket: StreamSocket,
    out: DataWriter,
    from: DataReader,
}
/// Wait for Windows, but not for ever.
macro_rules! wait {
    ($op:expr) => {{
        let op = $op?;
        let (tx, rx) = channel();
        op.when(move |r| drop(tx.send(r)))?;
        match rx.recv_timeout(WAIT) {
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
    pub fn open(host: &str) -> Result<Tls> {
        let socket = StreamSocket::new()?;
        wait!(socket.ConnectWithProtectionLevelAsync(&HostName::CreateHostName(&host.into())?, h!("993"), SocketProtectionLevel::Tls12));
        let from = DataReader::CreateDataReader(&socket.InputStream()?)?;
        from.SetInputStreamOptions(InputStreamOptions::Partial)?;
        Ok(Tls { out: DataWriter::CreateDataWriter(&socket.OutputStream()?)?, from, socket })
    }
    fn put(&mut self, b: &[u8]) -> Result<()> {
        self.out.WriteBytes(b)?;
        wait!(self.out.StoreAsync());
        Ok(())
    }
    fn get(&mut self) -> Result<Vec<u8>> {
        let n = wait!(self.from.LoadAsync(32768));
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
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Joined,
    Letters(Vec<Letter>),
    Text(u32, String),
    Trouble(Trouble),
}

/// Ends when the sender is dropped.
pub fn start(address: String, host: String, post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    crate::util::thread("mail", move || {
        let mut open: Option<(Mailbox<Tls>, Instant)> = None;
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
                Mailbox::open(Tls::open(&host).map_err(|_| Trouble::Offline)?, &address, &p)
            };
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
                };
                match r {
                    Err(Trouble::Offline) if kept && turn == 0 => continue,
                    Err(Trouble::Offline) => post(Event::Trouble(Trouble::Offline)),
                    r => {
                        if let Err(t) = r {
                            post(Event::Trouble(t));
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
            let mut t = Tls::open(host).unwrap();
            assert!(String::from_utf8_lossy(&t.get().unwrap()).starts_with("* OK"), "{host}");
            t.put(b"a LOGOUT\r\n").unwrap();
            assert!(String::from_utf8_lossy(&t.get().unwrap()).contains("BYE"), "{host}");
        }
        assert!(Tls::open("no-such-host.invalid").is_err());
    }
}
