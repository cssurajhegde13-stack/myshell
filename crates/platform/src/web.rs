//! Fetching documents, and new versions of the program.
use std::ffi::c_void;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// A request that is ended from outside when nothing comes for too long. The time limits of Windows itself are kept
/// about five seconds late.
struct Watched {
    open: Arc<Mutex<Option<usize>>>,
    more: Option<Sender<u64>>,
}
impl Watched {
    /// `wait`: milliseconds until the first sign of life; without it nobody watches.
    fn new(h: Handle, wait: Option<i32>) -> Watched {
        let open = Arc::new(Mutex::new(Some(h.0 as usize)));
        std::mem::forget(h);
        let more = wait.map(|w| {
            let (tx, rx) = channel();
            let open = open.clone();
            crate::util::thread("patience", move || {
                let mut wait = w as u64;
                loop {
                    match rx.recv_timeout(Duration::from_millis(wait)) {
                        Ok(w) => wait = w,
                        Err(RecvTimeoutError::Disconnected) => return,
                        // Closing it is the documented way to end a call that waits for it.
                        Err(RecvTimeoutError::Timeout) => return Watched::close(&open),
                    }
                }
            });
            tx
        });
        Watched { open, more }
    }
    fn close(open: &Mutex<Option<usize>>) {
        if let Some(h) = open.lock().unwrap_or_else(|e| e.into_inner()).take() {
            drop(Handle(h as *mut c_void));
        }
    }
    /// Something came. The next has `wait` milliseconds.
    fn alive(&self, wait: i32) {
        if let Some(m) = &self.more {
            let _ = m.send(wait as u64);
        }
    }
}
impl Drop for Watched {
    fn drop(&mut self) {
        self.more = None;
        Watched::close(&self.open);
    }
}

const LIMIT: usize = 8 << 20;

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}
/// Why there was no answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    /// There is no such thing.
    Missing,
    /// Too many have asked: not again for so many seconds.
    Busy(u32),
    /// Silence, or something else that may be over the next time.
    Silent,
}
/// Ask somebody who is sometimes slow: the answer has to begin within `wait` milliseconds, and then may not stop for long.
pub fn ask(url: &str, wait: i32) -> std::result::Result<String, Trouble> {
    let mut busy = 0;
    match fetch_within(url, LIMIT, (wait, Some(3000)), &mut busy, |_| {}) {
        Ok(b) => Ok(String::from_utf8_lossy(&b).into_owned()),
        Err(e) if missing(&e) => Err(Trouble::Missing),
        Err(e) if e.code() == status(429) => Err(Trouble::Busy(busy.max(1))),
        Err(_) => Err(Trouble::Silent),
    }
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    fetch_within(url, limit, (10_000, None), &mut 0, so_far)
}
/// `wait`: milliseconds until an answer has to begin, and for how long it may pause if that is to be watched. `busy`: how many seconds the server
/// wants to be left alone, if it says so.
fn fetch_within(url: &str, limit: usize, wait: (i32, Option<i32>), busy: &mut u32, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("MyShell/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, wait.0)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let request = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let r = request.0;
        let watch = Watched::new(request, wait.1.map(|_| wait.0));
        WinHttpSendRequest(r, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            let _ = WinHttpQueryHeaders(r, WINHTTP_QUERY_RETRY_AFTER | WINHTTP_QUERY_FLAG_NUMBER, None, Some(busy as *mut _ as _), &mut n, std::ptr::null_mut());
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        watch.alive(wait.1.unwrap_or(0));
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > limit {
                break;
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
            watch.alive(wait.1.unwrap_or(0));
        }
        Ok(out)
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    /// Asks lrclib.net about a few songs and tells only how much there is.
    #[test]
    #[ignore]
    fn lyrics_are_found() {
        use smooth_core::lyrics::{choose, exact, searches, versions, Lyrics};
        let songs = [
            ("OneRepublic - Counting Stars", "OneRepublicVEVO", 283.0),
            ("Blinding Lights", "The Weeknd", 200.0),
            ("Tum Hi Ho", "Arijit Singh", 261.0),
            ("JAŸ-Z - Young Forever ft. Mr Hudson", "JayZVEVO", 334.3),
            ("Future - Life Is Good (Official Music Video) ft. Drake", "FutureVEVO", 315.0),
            ("O.T. Genasis - CoCo [Official Music Video]", "O.T. Genasis", 240.0),
        ];
        let look = |(title, artist, long): (&'static str, &'static str, f64)| {
            std::thread::spawn(move || {
                let t = std::time::Instant::now();
                let mut all = exact(title, artist, long).and_then(|u| get(&u).ok()).map_or(vec![], |j| versions(&j, title, artist, long));
                let quick = (all.len(), t.elapsed().as_millis());
                let found = ask(&searches(title, artist)[0], 25_000).map(|j| versions(&j, title, artist, long));
                let answered = found.is_ok();
                all.extend(found.unwrap_or_default());
                let Lyrics::Timed(l) = choose(&all, long) else { return format!("{title}: quick {quick:?}, answered {answered}, no times") };
                let with = l.iter().filter(|l| !l.words.is_empty()).count();
                let ordered = l.iter().all(|l| l.words.windows(2).all(|w| w[0].at <= w[1].at && w[0].to <= w[1].from));
                format!(
                    "{title}: quick {quick:?}, {} versions, {} by word, {} lines, {with} with words, in order {ordered}, {} ms",
                    all.len(),
                    all.iter().filter(|v| v.by_word()).count(),
                    l.iter().filter(|l| !l.text.is_empty()).count(),
                    t.elapsed().as_millis()
                )
            })
        };
        // One question at a time, as lrclib.net wishes.
        songs.into_iter().for_each(|s| println!("{}", look(s).join().unwrap()));
    }
    #[test]
    #[ignore]
    fn one_that_hangs_is_left() {
        let one = |(u, w): (&str, i32)| {
            let t = std::time::Instant::now();
            let r = ask(&format!("https://httpbin.org/{u}"), w).map(|x| x.len());
            println!("{u}: {r:?} {} ms", t.elapsed().as_millis());
            (r, t.elapsed().as_millis())
        };
        let (r, t) = one(("delay/9", 3000));
        assert!(r == Err(Trouble::Silent) && (2900..3500).contains(&t));
        // It begins, and then stops for longer than it may.
        let (r, t) = one(("drip?duration=9&numbytes=2&delay=0", 6000));
        assert!(r == Err(Trouble::Silent) && t < 6000);
        assert!(one(("delay/1", 6000)).0.is_ok());
        assert_eq!(one(("status/429", 6000)).0, Err(Trouble::Busy(1)));
        assert_eq!(one(("status/404", 6000)).0, Err(Trouble::Missing));
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch("", 10, |_| {}).is_err());
    }
}
