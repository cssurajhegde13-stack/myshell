//! Reading a mailbox: talking IMAP over any connection, and what messages say. Answers go out over SMTP.
use crate::date::Date;

/// A mailbox provider: where it is, and where one gets a password for programs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Provider {
    pub name: &'static str,
    pub host: &'static str,
    pub password_page: &'static str,
    /// Its own page for reading mail.
    pub web: &'static str,
    /// Where letters are handed in, if that has been tried.
    pub post: Option<&'static str>,
}
const GMAIL: Provider = Provider { name: "Gmail", host: "imap.gmail.com", password_page: "https://myaccount.google.com/apppasswords", web: "https://mail.google.com/", post: Some("smtp.gmail.com") };
const ICLOUD: Provider = Provider { name: "iCloud", host: "imap.mail.me.com", password_page: "https://account.apple.com/account/manage", web: "https://www.icloud.com/mail", post: None };

pub fn provider(address: &str) -> Option<Provider> {
    let domain = address.rsplit_once('@')?.1.trim().to_lowercase();
    match domain.as_str() {
        "gmail.com" | "googlemail.com" => Some(GMAIL),
        "icloud.com" | "me.com" | "mac.com" => Some(ICLOUD),
        _ => None,
    }
}
/// Why a mailbox cannot be read here, if so.
pub fn closed(address: &str) -> Option<&'static str> {
    let d = address.rsplit_once('@').map_or(String::new(), |a| a.1.trim().to_lowercase());
    let one = |all: &[&str]| all.iter().any(|p| d.starts_with(p));
    if one(&["outlook.", "hotmail.", "live.", "msn."]) {
        Some("Microsoft does not let programs like this one read Outlook and Hotmail with a password.")
    } else if one(&["yahoo.", "ymail.", "rocketmail."]) {
        // The connection of Windows (0.0.26300) gives up right after the greeting of its server.
        Some("Yahoo does not work yet: Windows drops the encrypted connection to its server.")
    } else {
        None
    }
}
pub fn address(s: &str) -> bool {
    let s = s.trim();
    s.split_once('@').is_some_and(|(a, d)| !a.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.') && d.chars().all(|c| c.is_ascii_alphanumeric() || "-.".contains(c)))
        && !s.contains(|c: char| c.is_whitespace() || c.is_control())
}
/// Where the mailbox of an address is likely to be, if nobody says.
pub fn host(address: &str) -> String {
    provider(address).map_or_else(|| format!("imap.{}", address.rsplit_once('@').map_or("", |a| a.1).trim().to_lowercase()), |p| p.host.into())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Letter {
    pub uid: u32,
    pub from: String,
    pub address: String,
    /// Where answers should go; empty when that is not one plain address.
    pub answer_to: String,
    /// What the letter is called, and those it answers itself, so that a conversation stays together.
    pub id: String,
    pub before: String,
    pub subject: String,
    /// Seconds since 1970, in UTC.
    pub at: i64,
    pub seen: bool,
}

/// An encrypted connection. Receives something, or fails after a while.
pub trait Wire {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Trouble>;
    fn receive(&mut self) -> Result<Vec<u8>, Trouble>;
}
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// No connection.
    Offline,
    /// The name or the password was not accepted; with what the server says about it.
    Refused(String),
    /// The server has answered something else.
    Other(String),
}

/// Neither a message nor a list may fill the memory.
const MOST: usize = 6 << 20;

/// One answer: its text, with the parts that were sent by length apart.
#[derive(Debug, Default, PartialEq)]
struct Answer {
    text: String,
    parts: Vec<Vec<u8>>,
}

pub struct Mailbox<W: Wire> {
    wire: W,
    buf: Vec<u8>,
    turn: u32,
    /// How many messages there are.
    count: u32,
}
impl<W: Wire> Mailbox<W> {
    pub fn open(wire: W, user: &str, password: &str) -> Result<Self, Trouble> {
        let mut m = Mailbox { wire, buf: vec![], turn: 0, count: 0 };
        let hello = m.answer()?;
        if !hello.text.starts_with("* OK") {
            return Err(Trouble::Other(hello.text));
        }
        m.ask(&format!("LOGIN {} {}", quoted(user), quoted(password))).map_err(|t| match t {
            Trouble::Other(s) => Trouble::Refused(s),
            t => t,
        })?;
        for a in m.ask("SELECT INBOX")? {
            if let Some(n) = a.text.strip_prefix("* ").and_then(|t| t.strip_suffix(" EXISTS")).and_then(|n| n.parse().ok()) {
                m.count = n;
            }
        }
        Ok(m)
    }
    /// The latest ones, the newest first.
    pub fn latest(&mut self, most: u32) -> Result<Vec<Letter>, Trouble> {
        // Anything that has come since is told along with this.
        for a in self.ask("NOOP")? {
            if let Some(n) = a.text.strip_prefix("* ").and_then(|t| t.strip_suffix(" EXISTS")).and_then(|n| n.parse().ok()) {
                self.count = n;
            } else if a.text.ends_with(" EXPUNGE") {
                self.count = self.count.saturating_sub(1);
            }
        }
        if self.count == 0 {
            return Ok(vec![]);
        }
        let from = self.count.saturating_sub(most - 1).max(1);
        let all = self.ask(&format!("FETCH {from}:* (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM REPLY-TO SUBJECT MESSAGE-ID REFERENCES)])"))?;
        let mut out: Vec<Letter> = all.iter().filter_map(letter).collect();
        out.sort_by_key(|l| std::cmp::Reverse(l.uid));
        Ok(out)
    }
    /// What it says, as plain text. It stays unread.
    pub fn text(&mut self, uid: u32) -> Result<String, Trouble> {
        let all = self.ask(&format!("UID FETCH {uid} (BODY.PEEK[]<0.1500000>)"))?;
        let raw = all.into_iter().find_map(|a| a.parts.into_iter().next()).ok_or(Trouble::Other("The message is gone".into()))?;
        Ok(plain(&raw))
    }
    pub fn mark(&mut self, uid: u32, seen: bool) -> Result<(), Trouble> {
        self.ask(&format!("UID STORE {uid} {}FLAGS.SILENT (\\Seen)", if seen { '+' } else { '-' })).map(drop)
    }
    /// Wait until something has come in. Takes as long as the connection allows.
    pub fn wait(&mut self) -> Result<(), Trouble> {
        self.turn += 1;
        let tag = format!("a{}", self.turn);
        self.wire.send(format!("{tag} IDLE\r\n").as_bytes())?;
        loop {
            let a = self.answer()?.text;
            if a.starts_with(&tag) {
                return Err(Trouble::Other(reason(a[tag.len()..].trim_start())));
            }
            if a.starts_with("* BYE") {
                return Err(Trouble::Offline);
            }
            // Others go when a letter is deleted somewhere.
            if a.starts_with("* ") && a.ends_with(" EXISTS") {
                break;
            }
        }
        self.wire.send(b"DONE\r\n")?;
        while !self.answer()?.text.starts_with(&tag) {}
        Ok(())
    }
    pub fn wire(&mut self) -> &mut W {
        &mut self.wire
    }
    pub fn leave(mut self) {
        let _ = self.wire.send(b"zz LOGOUT\r\n");
    }

    fn ask(&mut self, what: &str) -> Result<Vec<Answer>, Trouble> {
        self.turn += 1;
        let tag = format!("a{}", self.turn);
        self.wire.send(format!("{tag} {what}\r\n").as_bytes())?;
        let (mut all, mut size) = (vec![], 0);
        loop {
            let a = self.answer()?;
            if let Some(end) = a.text.strip_prefix(&tag).and_then(|t| t.strip_prefix(' ')) {
                return if end.get(..2).is_some_and(|s| s.eq_ignore_ascii_case("OK")) { Ok(all) } else { Err(Trouble::Other(reason(end))) };
            }
            size += a.text.len() + a.parts.iter().map(Vec::len).sum::<usize>();
            if size > MOST {
                return Err(Trouble::Other("The answer is too long".into()));
            }
            all.push(a);
        }
    }
    fn answer(&mut self) -> Result<Answer, Trouble> {
        let mut out = Answer::default();
        loop {
            let line = self.line()?;
            let line = String::from_utf8_lossy(&line).into_owned();
            let n = line.strip_suffix('}').and_then(|l| l.rsplit_once('{')).and_then(|(_, n)| n.trim_end_matches('+').parse::<usize>().ok());
            out.text += &line;
            let Some(n) = n else { return Ok(out) };
            if n > MOST {
                return Err(Trouble::Other("The message is too long".into()));
            }
            while self.buf.len() < n {
                self.more()?;
            }
            out.parts.push(self.buf.drain(..n).collect());
        }
    }
    fn line(&mut self) -> Result<Vec<u8>, Trouble> {
        let mut from = 0;
        loop {
            if let Some(i) = self.buf[from..].windows(2).position(|w| w == b"\r\n") {
                let mut l: Vec<u8> = self.buf.drain(..from + i + 2).collect();
                l.truncate(from + i);
                return Ok(l);
            }
            if self.buf.len() > MOST {
                return Err(Trouble::Other("The answer is too long".into()));
            }
            from = self.buf.len().saturating_sub(1);
            self.more()?;
        }
    }
    fn more(&mut self) -> Result<(), Trouble> {
        let b = self.wire.receive()?;
        if b.is_empty() {
            return Err(Trouble::Offline);
        }
        self.buf.extend(b);
        Ok(())
    }
}
/// Nothing in it can end the line and begin a command of its own.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.chars().filter(|c| !c.is_control()).flat_map(|c| if c == '"' || c == '\\' { vec!['\\', c] } else { vec![c] }).collect::<String>())
}
/// `NO [AUTHENTICATIONFAILED] Invalid credentials` → `Invalid credentials`
fn reason(s: &str) -> String {
    let s = s.split_once(' ').map_or("", |x| x.1);
    let s = if s.starts_with('[') { s.split_once(']').map_or(s, |x| x.1) } else { s };
    s.trim().chars().take(160).collect()
}
fn letter(a: &Answer) -> Option<Letter> {
    let (head, raw) = (&a.text, a.parts.first()?);
    if !head.contains(" FETCH ") {
        return None;
    }
    let after = |k: &str| head.split_once(k).map(|x| x.1);
    let uid = after("UID ")?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
    let seen = after("FLAGS (").and_then(|f| f.split(')').next()).is_some_and(|f| f.split(' ').any(|f| f.eq_ignore_ascii_case("\\Seen")));
    let at = after("INTERNALDATE \"").and_then(|d| when(d.split('"').next()?)).unwrap_or(0);
    let h = headers(raw).0;
    let (from, address) = sender(&words(find(&h, "from")));
    let answer_to = match find(&h, "reply-to") {
        "" => address.clone(),
        // Several of them: whoever answers should see who gets it, and that is for a mail program.
        r if r.matches('@').count() > 1 && r.contains(',') => String::new(),
        r => sender(&words(r)).1,
    };
    let (id, before) = (find(&h, "message-id").trim().to_string(), find(&h, "references").to_string());
    Some(Letter { uid, from, address, answer_to, id, before, subject: words(find(&h, "subject")).trim().to_string(), at, seen })
}

// Answering.

/// Where to hand in an answer to this letter; `None` when it cannot be answered from here.
pub fn post(own: &str, l: &Letter) -> Option<&'static str> {
    let to = l.answer_to.to_lowercase();
    let deaf = to.split('@').next().is_some_and(|n| {
        let n: String = n.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        n.contains("noreply") || n.contains("donotreply")
    });
    provider(own)?.post.filter(|_| address(&to) && to.is_ascii() && !to.contains(['<', '>', ',', ';', '"']) && !deaf)
}
fn to_base64(b: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ALL[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}
/// Words for a header, whatever letters they have; nothing in them can begin another header.
fn header_words(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.is_ascii() && s.len() < 60 && !s.contains("=?") {
        return s;
    }
    let mut parts = vec![String::new()];
    for c in s.chars() {
        // Such a word may have 75 signs at most, and no letter may be torn.
        if parts.last().is_some_and(|p| p.len() + c.len_utf8() > 42) {
            parts.push(String::new());
        }
        if let Some(p) = parts.last_mut() {
            p.push(c);
        }
    }
    parts.iter().map(|p| format!("=?utf-8?B?{}?=", to_base64(p.as_bytes()))).collect::<Vec<_>>().join("\r\n ")
}
/// `<a@b>` and nothing else.
fn ids(s: &str) -> impl DoubleEndedIterator<Item = &str> {
    s.split_whitespace().filter(|i| i.starts_with('<') && i.ends_with('>') && i.len() < 300 && i.is_ascii() && !i[1..i.len() - 1].contains(['<', '>']))
}
/// `Tue, 29 Dec 2026 05:40:00 +0000`
fn date(at: i64) -> String {
    let d = Date::of(at);
    let day = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d.weekday() % 7];
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(d.m as usize).clamp(1, 12) - 1];
    let s = at.rem_euclid(86400);
    format!("{day}, {} {month} {} {:02}:{:02}:{:02} +0000", d.d, d.y, s / 3600, s / 60 % 60, s % 60)
}
/// The whole answer, ready to be handed in. `name` tells it from every other letter.
pub fn compose(own: &str, l: &Letter, text: &str, now: i64, name: &str) -> String {
    let subject = if l.subject.get(..3).is_some_and(|s| s.eq_ignore_ascii_case("re:")) { l.subject.clone() } else { format!("Re: {}", l.subject) };
    let domain = own.rsplit_once('@').map_or("", |x| x.1);
    let mut h = format!("From: <{own}>\r\nTo: <{}>\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: <{name}@{domain}>\r\n", l.answer_to, header_words(subject.trim()), date(now));
    if let Some(id) = ids(&l.id).next() {
        h += &format!("In-Reply-To: {id}\r\n");
        // The first one and the last few are enough to find the rest.
        let all: Vec<&str> = ids(&l.before).filter(|i| *i != id).collect();
        let some = all.iter().take(1).chain(all.iter().skip(1.max(all.len().saturating_sub(8)))).copied().chain([id]);
        h += &format!("References: {}\r\n", some.collect::<Vec<_>>().join("\r\n "));
    }
    h += "MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n";
    let body = to_base64(text.replace("\r\n", "\n").replace('\n', "\r\n").as_bytes());
    for line in body.as_bytes().chunks(76) {
        h += &String::from_utf8_lossy(line);
        h += "\r\n";
    }
    h
}
#[derive(Clone, Debug, PartialEq)]
pub enum Sent {
    Yes,
    /// It was not taken, and why.
    No(String),
    /// The connection ended before the server said so.
    Unknown,
}
/// Hand in a letter. The connection has to be encrypted already.
pub fn hand_in(wire: &mut impl Wire, own: &str, password: &str, to: &str, letter: &str) -> Sent {
    let mut buf = vec![];
    let mut say = |what: Option<&str>, want: &str| -> Result<(), String> {
        const LOST: &str = "The connection was lost";
        if let Some(w) = what {
            wire.send(format!("{w}\r\n").as_bytes()).map_err(|_| LOST.to_string())?;
        }
        let mut words = String::new();
        loop {
            while let Some(i) = buf.windows(2).position(|w: &[u8]| w == b"\r\n") {
                let line = String::from_utf8_lossy(&buf.drain(..i + 2).collect::<Vec<u8>>()).trim_end().to_string();
                if words.len() < 400 {
                    words = format!("{words} {}", line.get(4..).unwrap_or("")).trim().to_string();
                }
                // `250-` goes on, `250 ` was the last line.
                if line.as_bytes().get(3) != Some(&b'-') {
                    return if line.starts_with(want) { Ok(()) } else { Err(words.chars().take(160).collect()) };
                }
            }
            if buf.len() > 1 << 16 {
                return Err("The answer is too long".into());
            }
            match wire.receive() {
                Ok(b) if !b.is_empty() => buf.extend(b),
                _ => return Err(LOST.into()),
            }
        }
    };
    let begin = (|| {
        say(None, "220")?;
        say(Some("EHLO localhost"), "250")?;
        say(Some(&format!("AUTH PLAIN {}", to_base64(format!("\0{own}\0{password}").as_bytes()))), "235")?;
        say(Some(&format!("MAIL FROM:<{own}>")), "250")?;
        say(Some(&format!("RCPT TO:<{to}>")), "25")?;
        say(Some("DATA"), "354")
    })();
    if let Err(e) = begin {
        return Sent::No(e);
    }
    // No line may be a single dot: that is the end.
    let safe = letter.split("\r\n").map(|l| if l.starts_with('.') { format!(".{l}") } else { l.to_string() }).collect::<Vec<_>>().join("\r\n");
    let r = match say(Some(&format!("{}\r\n.", safe.trim_end_matches("\r\n"))), "250") {
        Ok(()) => Sent::Yes,
        // From here on it may have been taken, unless the server says it was not.
        Err(e) if e == "The connection was lost" => Sent::Unknown,
        Err(e) => Sent::No(e),
    };
    let _ = wire.send(b"QUIT\r\n");
    r
}
/// `17-Jul-1996 02:44:25 -0700`
fn when(s: &str) -> Option<i64> {
    let mut p = s.split_whitespace();
    let (d, t, z) = (p.next()?, p.next()?, p.next()?);
    let mut d = d.split('-');
    let day = d.next()?.parse().ok()?;
    let month = d.next()?.to_lowercase();
    let month = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|m| *m == month)? as u8 + 1;
    let date = Date::new(d.next()?.parse().ok()?, month, day);
    let t: Vec<i64> = t.split(':').filter_map(|x| x.parse().ok()).collect();
    let z: i64 = z.parse().ok()?;
    let zone = (z.abs() / 100 * 60 + z.abs() % 100) * z.signum();
    Some(date.at(t.first()? * 60 + t.get(1)?) + t.get(2)? - zone * 60)
}
/// The name and the address of `Name <address>`.
fn sender(s: &str) -> (String, String) {
    let s = s.trim();
    let (name, address) = match s.rsplit_once('<') {
        Some((n, a)) => (n.trim().trim_matches('"').replace("\\\"", "\""), a.split('>').next().unwrap_or("").trim().to_string()),
        None => (String::new(), s.to_string()),
    };
    (if name.is_empty() { address.clone() } else { name }, address)
}

// What a message is made of.

type Headers = Vec<(String, String)>;
fn headers(raw: &[u8]) -> (Headers, &[u8]) {
    let mut out: Headers = vec![];
    let mut rest = raw;
    while !rest.is_empty() {
        let n = rest.iter().position(|b| *b == b'\n').map_or(rest.len(), |i| i + 1);
        let line = String::from_utf8_lossy(&rest[..n]).trim_end_matches(['\r', '\n']).to_string();
        rest = &rest[n..];
        if line.is_empty() {
            break;
        }
        if line.starts_with([' ', '\t']) {
            if let Some(l) = out.last_mut() {
                l.1.push(' ');
                l.1.push_str(line.trim_start());
            }
        } else if let Some((k, v)) = line.split_once(':') {
            out.push((k.trim().to_lowercase(), v.trim().to_string()));
        }
    }
    (out, rest)
}
fn find<'a>(h: &'a Headers, k: &str) -> &'a str {
    h.iter().find(|x| x.0 == k).map_or("", |x| &x.1)
}
/// `text/html; charset="utf-8"` → the value of `charset`
fn parameter(v: &str, k: &str) -> Option<String> {
    let mut rest = v.split_once(';')?.1;
    loop {
        let (name, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('"') {
            Some(q) => q.split_once('"').unwrap_or((q, "")),
            None => after.split_at(after.find(';').unwrap_or(after.len())),
        };
        if name.trim().trim_start_matches(';').trim().eq_ignore_ascii_case(k) {
            return Some(value.trim().to_string());
        }
        rest = next;
    }
}
fn base64(s: &[u8]) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for b in s {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}
fn quoted_printable(s: &[u8], header: bool) -> Vec<u8> {
    let hex = |b: Option<&u8>| b.and_then(|b| (*b as char).to_digit(16)).map(|d| d as u8);
    let (mut out, mut i) = (Vec::with_capacity(s.len()), 0);
    while i < s.len() {
        match s[i] {
            b'=' => {
                if let (Some(a), Some(b)) = (hex(s.get(i + 1)), hex(s.get(i + 2))) {
                    out.push(a << 4 | b);
                    i += 3;
                    continue;
                }
                // The line goes on.
                let end = s[i..].iter().position(|b| *b == b'\n').map_or(i + 1, |n| i + n + 1);
                if s[i + 1..end.max(i + 1)].iter().all(|b| b.is_ascii_whitespace()) && end > i + 1 {
                    i = end;
                    continue;
                }
                out.push(b'=');
            }
            b'_' if header => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    out
}
fn letters(bytes: &[u8], charset: &str) -> String {
    let c = charset.to_lowercase();
    if c.starts_with("iso-8859-1") || c == "windows-1252" || c == "cp1252" || c == "latin1" {
        const HIGH: [char; 32] =
            ['€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ'];
        return bytes.iter().map(|b| if (0x80..0xa0).contains(b) { HIGH[*b as usize - 0x80] } else { *b as char }).collect();
    }
    String::from_utf8_lossy(bytes).into_owned()
}
/// Words that were written as `=?utf-8?B?…?=`.
fn words(s: &str) -> String {
    let mut out = String::new();
    // Bytes of one letter may be spread over two such words.
    let mut held: Option<(String, Vec<u8>)> = None;
    let mut rest = s;
    let flush = |held: &mut Option<(String, Vec<u8>)>, out: &mut String| {
        if let Some((c, b)) = held.take() {
            *out += &letters(&b, &c);
        }
    };
    while let Some(i) = rest.find("=?") {
        let between = &rest[..i];
        let word = (|| {
            let mut p = rest[i + 2..].splitn(3, '?');
            let (charset, how, after) = (p.next()?, p.next()?, p.next()?);
            let (body, next) = after.split_once("?=")?;
            let bytes = match how {
                "B" | "b" => base64(body.as_bytes()),
                "Q" | "q" => quoted_printable(body.as_bytes(), true),
                _ => return None,
            };
            Some((charset.split('*').next().unwrap_or("").to_lowercase(), bytes, next))
        })();
        let Some((charset, bytes, next)) = word else {
            flush(&mut held, &mut out);
            out += &rest[..i + 2];
            rest = &rest[i + 2..];
            continue;
        };
        if held.is_none() || !between.trim().is_empty() {
            flush(&mut held, &mut out);
            out += between;
        }
        match &mut held {
            Some((c, b)) if *c == charset => b.extend(bytes),
            _ => {
                flush(&mut held, &mut out);
                held = Some((charset, bytes));
            }
        }
        rest = next;
    }
    flush(&mut held, &mut out);
    out + rest
}

/// The text of a whole message.
pub fn plain(raw: &[u8]) -> String {
    let mut best = [None, None];
    collect(raw, 0, &mut best);
    let [text, html] = best;
    let t = text.filter(|t| !t.trim().is_empty()).or(html.map(|h| without_tags(&h))).unwrap_or_default();
    tidy(&t)
}
fn collect(raw: &[u8], depth: usize, best: &mut [Option<String>; 2]) {
    let (h, body) = headers(raw);
    let kind = find(&h, "content-type");
    let k = kind.split(';').next().unwrap_or("").trim().to_lowercase();
    if k.starts_with("multipart/") {
        let Some(b) = parameter(kind, "boundary").filter(|b| !b.is_empty() && depth < 8) else { return };
        for p in pieces(body, &b) {
            collect(p, depth + 1, best);
        }
        return;
    }
    let at = match k.as_str() {
        "" | "text/plain" => 0,
        "text/html" => 1,
        _ => return,
    };
    if best[at].is_some() || find(&h, "content-disposition").to_lowercase().starts_with("attachment") {
        return;
    }
    let bytes = match find(&h, "content-transfer-encoding").to_lowercase().as_str() {
        "base64" => base64(body),
        "quoted-printable" => quoted_printable(body, false),
        _ => body.to_vec(),
    };
    best[at] = Some(letters(&bytes, &parameter(kind, "charset").unwrap_or_default()));
}
fn pieces<'a>(body: &'a [u8], boundary: &str) -> Vec<&'a [u8]> {
    let mark = format!("--{boundary}");
    let (mut out, mut from, mut at) = (vec![], None, 0);
    while at < body.len() {
        let end = body[at..].iter().position(|b| *b == b'\n').map_or(body.len(), |i| at + i + 1);
        if body[at..end].starts_with(mark.as_bytes()) {
            if let Some(f) = from {
                out.push(&body[f..at]);
            }
            from = Some(end);
            if body[at + mark.len()..end].starts_with(b"--") {
                return out;
            }
        }
        at = end;
    }
    out.extend(from.map(|f| &body[f..]));
    out
}
fn entity(e: &str) -> Option<char> {
    Some(match e {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "rsquo" => '’',
        "lsquo" => '‘',
        "ldquo" => '“',
        "rdquo" => '”',
        "bull" => '•',
        "euro" => '€',
        "copy" => '©',
        "zwnj" | "zwj" | "shy" => '\u{200b}',
        _ => {
            let n = e.strip_prefix('#')?;
            char::from_u32(match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            })?
        }
    })
}
pub(crate) fn without_tags(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(c) = rest.chars().next() {
        if let Some(t) = rest.strip_prefix("<!--") {
            rest = t.split_once("-->").map_or("", |x| x.1);
        } else if c == '<' && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c)) {
            let (tag, after) = rest[1..].split_once('>').unwrap_or((&rest[1..], ""));
            let name = tag.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("").to_lowercase();
            rest = after;
            match name.as_str() {
                "style" | "script" | "head" | "title" if !tag.starts_with('/') => {
                    // Nothing in there is meant to be read.
                    let low = rest.to_ascii_lowercase();
                    rest = low.find(&format!("</{name}")).map_or("", |i| &rest[i..]);
                }
                "br" | "p" | "div" | "tr" | "li" | "h1" | "h2" | "h3" | "h4" | "table" | "blockquote" => {
                    if !out.ends_with('\n') || name == "br" {
                        out.push('\n');
                    }
                    if name == "li" && !tag.starts_with('/') {
                        out += "• ";
                    }
                }
                "td" | "th" => out.push(' '),
                _ => {}
            }
        } else if c == '&' {
            match rest[1..].split_once(';').filter(|(e, _)| e.len() < 9).and_then(|(e, after)| Some((entity(e)?, after))) {
                Some((c, after)) => {
                    out.push(c);
                    rest = after;
                }
                None => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        } else {
            // A new line in the source is only a space.
            if c.is_whitespace() {
                if !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
            } else {
                out.push(c);
            }
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut empty = 0;
    for l in s.replace("\r\n", "\n").lines() {
        let l: String = l.chars().filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{ad}' | '\u{34f}' | '\u{202a}'..='\u{202e}') && (!c.is_control() || *c == '\t')).collect();
        let l = l.replace(['\u{a0}', '\t'], " ");
        let l = l.trim_end();
        empty = if l.trim().is_empty() { empty + 1 } else { 0 };
        if empty < 2 && !(out.is_empty() && empty > 0) {
            out += l;
            out.push('\n');
        }
    }
    let end = out.trim_end().len();
    out.truncate(end);
    // More than anybody reads in a panel.
    if out.len() > 40_000 {
        let cut = (0..=40_000).rev().find(|i| out.is_char_boundary(*i)).unwrap_or(0);
        out.truncate(cut);
        out += "…";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Plays the server: expects a command, answers with bytes in small pieces.
    struct Script(VecDeque<(&'static str, String)>, VecDeque<Vec<u8>>);
    impl Script {
        fn new(hello: &str, s: Vec<(&'static str, String)>) -> Self {
            let mut t = Script(s.into(), VecDeque::new());
            t.say(hello);
            t
        }
        fn say(&mut self, s: &str) {
            self.1.extend(s.as_bytes().chunks(7).map(<[u8]>::to_vec));
        }
    }
    impl Wire for Script {
        fn send(&mut self, b: &[u8]) -> Result<(), Trouble> {
            let (want, answer) = self.0.pop_front().expect("nothing more was expected");
            assert_eq!(String::from_utf8_lossy(b), format!("{want}\r\n"));
            self.say(&answer);
            Ok(())
        }
        fn receive(&mut self) -> Result<Vec<u8>, Trouble> {
            self.1.pop_front().ok_or(Trouble::Offline)
        }
    }

    #[test]
    fn a_visit() {
        let head = |f: &str, s: &str| {
            let h = format!("From: {f}\r\nSubject: {s}\r\n\r\n");
            format!("{{{}}}\r\n{h}", h.len())
        };
        let list = format!(
            "* 2 FETCH (UID 11 FLAGS (\\Seen) INTERNALDATE \"17-Jul-2026 02:44:25 +0200\" BODY[HEADER.FIELDS (FROM SUBJECT)] {})\r\n* 3 FETCH (UID 14 FLAGS () INTERNALDATE \"18-Jul-2026 00:00:00 +0000\" BODY[HEADER.FIELDS (FROM SUBJECT)] {})\r\na4 OK done\r\n",
            head("\"Shop\" <news@shop.example>", "Sale"),
            head("=?UTF-8?Q?Zo=C3=AB?= <zoe@a.example>", "=?utf-8?B?SGk=?=\r\n =?utf-8?B?IHRoZXJl?=")
        );
        let body = "Subject: x\r\n\r\nHello\r\n";
        let s = Script::new(
            "* OK ready\r\n",
            vec![
                (r#"a1 LOGIN "me@a.example" "pa\"ss""#, "* CAPABILITY IMAP4rev1\r\na1 OK in\r\n".into()),
                ("a2 SELECT INBOX", "* 2 EXISTS\r\n* FLAGS (\\Seen)\r\na2 OK [READ-WRITE] done\r\n".into()),
                ("a3 NOOP", "* 3 EXISTS\r\na3 OK\r\n".into()),
                ("a4 FETCH 2:* (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM REPLY-TO SUBJECT MESSAGE-ID REFERENCES)])", list),
                ("a5 UID FETCH 14 (BODY.PEEK[]<0.1500000>)", format!("* 3 FETCH (UID 14 BODY[]<0> {{{}}}\r\n{body})\r\na5 OK\r\n", body.len())),
                ("a6 UID STORE 14 +FLAGS.SILENT (\\Seen)", "a6 OK\r\n".into()),
                ("zz LOGOUT", String::new()),
            ],
        );
        let mut m = Mailbox::open(s, "me@a.example", "pa\"ss\r\n").unwrap();
        let l = m.latest(2).unwrap();
        assert_eq!((l[0].uid, l[0].from.as_str(), l[0].address.as_str(), l[0].subject.as_str(), l[0].seen), (14, "Zoë", "zoe@a.example", "Hi there", false));
        assert_eq!((l[1].from.as_str(), l[1].seen, l[1].at), ("Shop", true, Date::new(2026, 7, 17).at(44) + 25));
        assert_eq!(m.text(14).unwrap(), "Hello");
        m.mark(14, true).unwrap();
        m.leave();
    }
    #[test]
    fn waits_for_a_new_letter() {
        let begin = || vec![(r#"a1 LOGIN "a" "b""#, "a1 OK\r\n".to_string()), ("a2 SELECT INBOX", "* 2 EXISTS\r\na2 OK\r\n".into())];
        let mut s = begin();
        s.extend([("a3 IDLE", "+ idling\r\n* OK still here\r\n* 1 EXPUNGE\r\n* 2 EXISTS\r\n".to_string()), ("DONE", "* 1 RECENT\r\na3 OK\r\n".into())]);
        assert_eq!(Mailbox::open(Script::new("* OK\r\n", s), "a", "b").unwrap().wait(), Ok(()));
        for (say, then) in [("a3 BAD what\r\n", Trouble::Other("what".into())), ("* BYE\r\n", Trouble::Offline), ("+ idling\r\n", Trouble::Offline)] {
            let mut s = begin();
            s.push(("a3 IDLE", say.into()));
            assert_eq!(Mailbox::open(Script::new("* OK\r\n", s), "a", "b").unwrap().wait(), Err(then));
        }
    }
    fn asked() -> Letter {
        Letter { answer_to: "zoe@a.example".into(), id: "<3@a.example>".into(), before: "<1@a.example> <2@a.example>".into(), subject: "Saturday?".into(), ..Default::default() }
    }
    #[test]
    fn an_answer_as_it_is_sent() {
        let text = "Yes, żółw!\nSee you";
        let m = compose("me@gmail.com", &asked(), text, 1_798_522_800, "x1");
        let (h, body) = headers(m.as_bytes());
        for (k, v) in [
            ("from", "<me@gmail.com>"),
            ("to", "<zoe@a.example>"),
            ("subject", "Re: Saturday?"),
            ("message-id", "<x1@gmail.com>"),
            ("in-reply-to", "<3@a.example>"),
            ("references", "<1@a.example> <2@a.example> <3@a.example>"),
        ] {
            assert_eq!(find(&h, k), v, "{k}");
        }
        assert!(!body.is_empty() && m.is_ascii() && m.split("\r\n").all(|l| l.len() < 200));
        assert_eq!(plain(m.as_bytes()), text);
        assert_eq!(date(0), "Thu, 1 Jan 1970 00:00:00 +0000");
        // Whatever a stranger wrote in a header stays one header.
        let odd = Letter {
            subject: "re: a\r\nBcc: x@y.example ąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąą".into(), id: "<a\r\nBcc:x>".into(), before: "x <b> \r\nCc: <c>".into(), ..asked()
        };
        let m = compose("me@gmail.com", &odd, "", 0, "x");
        let h = headers(m.as_bytes()).0;
        assert!(h.iter().all(|x| x.0 != "bcc" && x.0 != "cc"), "{m}");
        assert_eq!(words(find(&h, "subject")), "re: a  Bcc: x@y.example ąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąąą");
    }
    #[test]
    fn who_can_be_answered() {
        let to = |a: &str| Letter { answer_to: a.into(), ..Default::default() };
        assert_eq!(post("me@gmail.com", &asked()), Some("smtp.gmail.com"));
        assert_eq!(post("me@icloud.com", &asked()), None);
        for a in ["", "no-reply@shop.example", "DoNotReply@shop.example", "noreply+7@x.example", "a@b.example>,<c@d.example", "zoë@a.example", "a,b@c.example"] {
            assert_eq!(post("me@gmail.com", &to(a)), None, "{a}");
        }
        let of = |h: &str| letter(&Answer { text: "* 2 FETCH (UID 1 FLAGS () BODY[] {9}".into(), parts: vec![h.as_bytes().to_vec()] }).unwrap().answer_to;
        assert_eq!(of("From: Zoe <z@a.example>\r\n\r\n"), "z@a.example");
        assert_eq!(of("From: Zoe <z@a.example>\r\nReply-To: \"List, the\" <l@a.example>\r\n\r\n"), "l@a.example");
        assert_eq!(of("From: Zoe <z@a.example>\r\nReply-To: a@b.example, c@d.example\r\n\r\n"), "");
    }
    #[test]
    fn handing_in_a_letter() {
        let to = |last: Vec<(&'static str, String)>| {
            let mut s = vec![
                ("EHLO localhost", "250-smtp.example\r\n250-SIZE 1\r\n250 AUTH PLAIN\r\n".to_string()),
                // \0me@a.example\0pass
                ("AUTH PLAIN AG1lQGEuZXhhbXBsZQBwYXNz", "235 in\r\n".into()),
                ("MAIL FROM:<me@a.example>", "250 ok\r\n".into()),
                ("RCPT TO:<z@a.example>", "250 ok\r\n".into()),
            ];
            s.extend(last);
            hand_in(&mut Script::new("220 hello\r\n", s), "me@a.example", "pass", "z@a.example", "A: b\r\n\r\n.\r\n..x\r\n")
        };
        let data = || ("DATA", "354 go\r\n".to_string());
        const ALL: &str = "A: b\r\n\r\n..\r\n...x\r\n.";
        assert_eq!(to(vec![data(), (ALL, "250 taken\r\n".into()), ("QUIT", String::new())]), Sent::Yes);
        assert_eq!(to(vec![data(), (ALL, "552-too\r\n552 big\r\n".into()), ("QUIT", String::new())]), Sent::No("too big".into()));
        assert_eq!(to(vec![data(), (ALL, String::new()), ("QUIT", String::new())]), Sent::Unknown);
        assert_eq!(to(vec![("DATA", "550 nobody\r\n".into())]), Sent::No("nobody".into()));
        let s = Script::new("220 x\r\n", vec![("EHLO localhost", "250 x\r\n".into()), ("AUTH PLAIN AGEAYg==", "535-5.7.8 Wrong\r\n535 password\r\n".into())]);
        assert_eq!(hand_in(&mut { s }, "a", "b", "c", ""), Sent::No("5.7.8 Wrong password".into()));
    }
    #[test]
    fn base64_both_ways() {
        for s in ["", "a", "ab", "abc", "żółw?~"] {
            assert_eq!(base64(to_base64(s.as_bytes()).as_bytes()), s.as_bytes());
        }
        assert_eq!((to_base64(b"a"), to_base64(b"ab"), to_base64(b"abc")), ("YQ==".into(), "YWI=".into(), "YWJj".into()));
    }
    #[test]
    fn a_wrong_password_and_a_lost_connection() {
        let s = Script::new("* OK\r\n", vec![(r#"a1 LOGIN "a" "b""#, "a1 NO [AUTHENTICATIONFAILED] Invalid credentials\r\n".into())]);
        assert_eq!(Mailbox::open(s, "a", "b").err(), Some(Trouble::Refused("Invalid credentials".into())));
        assert_eq!(Mailbox::open(Script::new("* O", vec![]), "a", "b").err(), Some(Trouble::Offline));
    }
    #[test]
    fn messages_become_text() {
        let m = "Content-Type: multipart/mixed; charset=x; boundary=\"b b\"\r\n\r\nskip\r\n--b b\r\nContent-Type: multipart/alternative; boundary=in\r\n\r\n--in\r\nContent-Type: text/html\r\n\r\n<p>no</p>\r\n--in\r\nContent-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\ncaf=E9 is=\r\n open\r\n--in--\r\n--b b\r\nContent-Type: text/plain\r\nContent-Disposition: attachment\r\n\r\nfile\r\n--b b--\r\n";
        assert_eq!(plain(m.as_bytes()), "café is open");
        let h = "Content-Type: text/html; charset=utf-8\r\n\r\n<html><head><title>T</title><style>p{}</style></head><body><p>One &amp; two</p>\n<p>3 &lt; 4&nbsp;&#8364;<br>x</p><ul><li>a</li></ul><!-- no --></body>";
        assert_eq!(plain(h.as_bytes()), "One & two\n3 < 4 €\nx\n• a");
        assert_eq!(plain(b""), "");
    }
    #[test]
    fn words_in_headers() {
        // One letter spread over two words.
        assert_eq!(words("=?utf-8?B?w7M=?= =?utf-8?Q?=C5?= =?utf-8?Q?=82?= x"), "ół x");
        assert_eq!((words("a =?x"), words("=?utf-8?Z?a?=")), ("a =?x".into(), "=?utf-8?Z?a?=".into()));
        assert_eq!(sender("a@b.example"), ("a@b.example".into(), "a@b.example".into()));
    }
    #[test]
    fn addresses() {
        assert!(address("a.b@gmail.com") && !address("a@b") && !address("a b@c.de") && !address("a@c.de\r\nX") && !address("a@evil.example/x"));
        assert_eq!((host("A@Gmail.com"), host("a@firm.example")), ("imap.gmail.com".into(), "imap.firm.example".into()));
        assert!(closed("a@hotmail.co.uk").is_some() && closed("a@yahoo.co.in").is_some() && closed("a@gmail.com").is_none());
    }
    #[test]
    fn garbage_does_no_harm() {
        const SIGNS: &[u8] = b"=?&;<>/!-{}\"\r\n\t aB9:#*(\xff\xc3";
        let mut x = 7u32;
        for n in 0..3000 {
            let b: Vec<u8> = (0..n % 90)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    SIGNS[(x >> 16) as usize % SIGNS.len()]
                })
                .collect();
            let s = String::from_utf8_lossy(&b).into_owned();
            let _ = (plain(&b), words(&s), without_tags(&s), when(&s), sender(&s), parameter(&s, "a"), quoted_printable(&b, true));
            let _ = plain(&[b"Content-Type: text/html\r\n\r\n", &b[..]].concat());
        }
    }
}
