//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::chats::Chats;
use smooth_core::gear::{self, Gear, Notice};
use smooth_core::gone::Gone;
use smooth_core::looks::Looks;
use smooth_core::store;
use smooth_core::toast::{face, launch, lines, link, reply, Face, Reply};
use smooth_core::told::{Tale, Told};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// What the same chat said before and nobody has read yet, oldest first.
    pub earlier: Vec<String>,
    /// How many its app says are unread there, 0 when it does not say. It can be more than we have seen.
    pub unread: u32,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
    /// How to answer it without opening its app, if that is possible.
    pub reply: Option<Reply>,
}
impl Note {
    /// How many messages this one stands for.
    pub fn count(&self) -> usize {
        (1 + self.earlier.len()).max(self.unread as usize)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
/// Quick messages replace each other, and one that is gone before the next look is lost.
const TURN: Duration = Duration::from_millis(500);
/// So many turns something may take to be written down.
const LATE: u32 = 15;
type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

struct Read {
    notes: Vec<Note>,
    /// When each of them came, with those that are gone.
    came: HashMap<u32, i64>,
    /// Those that are only told again.
    again: HashSet<u32>,
    /// Those of them that are left out because the user is done with them.
    done: HashSet<u32>,
    /// Those that only the pop-up of Windows can answer.
    asks: HashSet<u32>,
}
/// Tells the thread below that it is time for a look.
static NUDGE: Mutex<Option<Sender<Cmd>>> = Mutex::new(None);
/// Before the sender is dropped: this one would keep the thread alive.
pub fn stop() {
    *NUDGE.lock().unwrap() = None;
}
pub(crate) fn look() {
    if let Some(to) = NUDGE.lock().unwrap().as_ref() {
        let _ = to.send(Cmd::Look);
    }
}
/// Is what has come since the last look only old? `None` when nothing has.
fn only_old(before: &HashMap<u32, i64>, now: &HashMap<u32, i64>, old: impl Fn(&u32) -> bool) -> Option<bool> {
    let mut fresh = now.iter().filter(|(i, at)| before.get(i) != Some(at)).peekable();
    fresh.peek()?;
    Some(fresh.all(|(i, _)| old(i)))
}
/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time, and those that are `gone` are left out.
fn read(ids: &[u32], known: &[Note], chats: &mut Chats, told: &mut Told, gone: &Gone) -> Option<Read> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime, ifnull(n.Tag, '') || '/' || ifnull(n.\"Group\", '') FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = Db::open(&database()?)?;
    let (mut out, mut there, mut came, mut again, mut asks, mut done) = (vec![], vec![], HashMap::new(), HashSet::new(), HashSet::new(), HashSet::new());
    for id in ids {
        let Some([xml, sender, at, tag]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 4]>::try_from(r).ok()) else { continue };
        let moment = at.parse::<i64>().unwrap_or(0);
        came.insert(*id, moment);
        if gone.has(*id, moment) {
            continue;
        }
        let call = smooth_core::toast::asks(&sender, &xml);
        if call {
            asks.insert(*id);
        }
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        let (body, reply) = (lines.join("\n"), reply(&xml));
        let words = lines.iter().chain([&title]).map(String::as_str).collect::<Vec<_>>().join("\n");
        let number = smooth_core::chats::count(&body).1;
        let first = match told.again(&sender, tag.trim_matches('/'), &launch(&xml), &words, number, *id, moment) {
            // WhatsApp brings some messages every few minutes, for hours.
            Tale::Done if !call => {
                done.insert(*id);
                continue;
            }
            Tale::New => moment,
            Tale::Again(first) => {
                again.insert(*id);
                first
            }
            Tale::Done => moment,
        };
        // Without a tag nothing can be replaced, and two of them would look like one.
        let key = format!("{sender} {tag}");
        let earlier = if tag == "/" || there.contains(&key) {
            vec![]
        } else {
            let heard = chats.look(&key, *id, moment, &title, &body, reply.is_some());
            there.push(key);
            if heard.again {
                again.insert(*id);
            }
            heard.earlier
        };
        let (body, unread) = match smooth_core::chats::count(&body) {
            (words, Some(n)) if reply.is_some() => (words.to_string(), n),
            _ => (body, 0),
        };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            title,
            body,
            earlier,
            unread,
            at: seconds(first),
            face: face(&xml),
            link: link(&xml),
            reply: reply.filter(|_| crate::answer::possible(&sender)),
            aumid: sender,
        });
    }
    chats.tidy(&there.iter().map(String::as_str).collect::<Vec<_>>(), Instant::now());
    Some(Read { notes: out, came, again, done, asks })
}
/// Windows counts in ten-millionths of a second since 1601.
fn seconds(moment: i64) -> i64 {
    moment / 10_000_000 - 11_644_473_600
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        earlier: vec![],
        unread: 0,
        at: seconds(n.CreationTime()?.UniversalTime),
        face: None,
        link: None,
        reply: None,
    })
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    *NUDGE.lock().unwrap() = Some(tx.clone());
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        let mut late = 0;
        let mut seen: Option<HashSet<(u32, i64)>> = None;
        // The ones the user removed or cleared. Windows may still list them after a restart.
        let file = crate::util::data_dir().join("cleared.json");
        let mut gone: Gone = store::load(&file);
        let keep = |g: &Gone| drop(store::save(&file, g));
        // When those came that Windows listed the last time.
        let mut came: HashMap<u32, i64> = HashMap::new();
        let mut looks = Looks::default();
        // Bluetooth devices that come and go, and what they are called.
        let (mut gear, mut paired) = (Gear::default(), vec![]);
        let mut under: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut chats = Chats::default();
        let notebook = crate::util::data_dir().join("told.json");
        let mut told: Told = store::load(&notebook);
        told.clear(gone.before());
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(TURN) {
                Ok(Cmd::Remove(id)) => {
                    // Those below it would come up in its place.
                    for id in under.remove(&id).into_iter().flatten().chain([id]) {
                        let _ = l.RemoveNotification(id);
                        if let Some(at) = came.get(&id) {
                            gone.remove(id, *at);
                            keep(&gone);
                        }
                    }
                    chats.done(id);
                    told.done(id);
                    let _ = store::save(&notebook, &told);
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    chats.clear();
                    // Not those that came since the last look: nobody has seen them yet.
                    gone.clear(came.values().copied().max().unwrap_or(0));
                    keep(&gone);
                    told.clear(gone.before());
                    let _ = store::save(&notebook, &told);
                    looks.again();
                }
                Ok(Cmd::Look) => looks.again(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            if !allowed(l.GetAccessStatus()) {
                looks.again();
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                looks.again();
                continue;
            };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            let (mut again, mut asks, mut done) = (HashSet::new(), None, HashSet::new());
            let (before, there) = (told.clone(), came.clone());
            let mut now = match read(&ids, &last, &mut chats, &mut told, &gone) {
                Some(r) => {
                    again = r.again;
                    asks = Some(r.asks);
                    done = r.done;
                    // One that is not written down yet is there the next time. If it never is, that is that.
                    late = if r.came.len() < ids.len() && late < LATE { late + 1 } else { 0 };
                    came = r.came;
                    r.notes
                }
                None if late < LATE => {
                    late += 1;
                    looks.again();
                    continue;
                }
                None => {
                    late = 0;
                    came = (&list).into_iter().filter_map(|n| Some((n.Id().ok()?, n.CreationTime().ok()?.UniversalTime))).collect();
                    let old = |n: &UserNotification| n.Id().is_ok_and(|i| came.get(&i).is_some_and(|at| gone.has(i, *at)));
                    list.into_iter().filter(|n| !old(n)).filter_map(|n| ask(&n).ok()).collect()
                }
            };
            if late > 0 {
                looks.again();
            }
            if told != before {
                let _ = store::save(&notebook, &told);
            }
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            if now.iter().any(|n| gear::about(&n.aumid) && !last.iter().any(|o| o.id == n.id)) {
                paired = crate::net::paired_names();
            }
            let words: Vec<String> = now.iter().map(|n| format!("{}\n{}", n.title, n.body)).collect();
            let mut about = vec![];
            for (n, words) in now.iter().zip(&words) {
                about.push(Notice { id: n.id, sender: &n.aumid, words, asks: asks.as_ref().is_none_or(|a| a.contains(&n.id)), at: n.at });
            }
            let fold = gear.look(&about, &paired);
            again.extend(fold.quiet);
            under = fold.under;
            // What was there before we started has been heard.
            let old = only_old(&there, &came, |i| again.contains(i) || done.contains(i)).filter(|_| seen.is_some());
            if let Some(old) = old.filter(|_| crate::popups::hidden()) {
                crate::hush::heard(old);
            }
            // A chat may put its next message under the same number.
            let ids: HashSet<(u32, i64)> = now.iter().map(|n| (n.id, if n.reply.is_some() { n.at } else { 0 })).collect();
            // What was there before we started is not news.
            let mut new: Vec<u32> = seen.as_ref().map_or(vec![], |s| ids.difference(s).map(|i| i.0).filter(|i| !again.contains(i)).collect());
            // With those that are not listed: when the newest goes away, the one below it is not news either.
            seen = Some(ids);
            now.retain(|n| !under.values().flatten().any(|i| *i == n.id));
            new.retain(|i| now.iter().any(|n| n.id == *i));
            // When nobody could look, it might be a call.
            if new.iter().any(|i| asks.as_ref().is_none_or(|a| a.contains(i))) {
                crate::popups::needed();
            }
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_all_old_may_come_without_a_sound() {
        let m = |v: &[(u32, i64)]| v.iter().copied().collect::<HashMap<_, _>>();
        let ask = |a: &[(u32, i64)], b: &[(u32, i64)]| only_old(&m(a), &m(b), |i| *i < 10);
        assert_eq!((ask(&[(1, 5)], &[(1, 5)]), ask(&[(1, 5)], &[])), (None, None));
        assert_eq!((ask(&[(1, 5)], &[(2, 6)]), ask(&[(1, 5)], &[(1, 7)])), (Some(true), Some(true)));
        assert_eq!((ask(&[(1, 5)], &[(2, 6), (11, 6)]), ask(&[(11, 5)], &[(11, 5), (2, 6)])), (Some(false), Some(true)));
    }

    /// Some programs tell the same message again and again, with the number of unread ones below it.
    #[test]
    #[ignore]
    fn a_message_told_again_is_no_new_one() {
        let program: &HSTRING = h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe");
        let (tx, rx) = channel();
        let _to = start(std::sync::Arc::new(move |e| drop(tx.send(e))));
        std::thread::sleep(Duration::from_secs(2));
        let from = ToastNotificationManager::CreateToastNotifierWithId(program).unwrap();
        for (text, n) in [("one", 10), ("one", 10), ("one", 10), ("two", 11)] {
            let xml = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
            let words = format!("<text>MyShell test</text><text>{text}</text><text>\u{1f4e7} {n} unread messages</text>");
            let answer = "<actions><input id='t' type='text'/><action content='Send' arguments='x'/></actions><audio silent='true'/>";
            xml.LoadXml(&HSTRING::from(format!("<toast><visual><binding template='ToastGeneric'>{words}</binding></visual>{answer}</toast>"))).unwrap();
            let t = ToastNotification::CreateToastNotification(&xml).unwrap();
            t.SetTag(h!("myshell-again")).unwrap();
            t.SetGroup(h!("test")).unwrap();
            t.SetSuppressPopup(true).unwrap();
            from.Show(&t).unwrap();
            std::thread::sleep(Duration::from_millis(1100));
        }
        std::thread::sleep(Duration::from_secs(1));
        let (mut news, mut last) = (0, None);
        for e in rx.try_iter() {
            let Event::All(v, new) = e else { continue };
            if let Some(n) = v.into_iter().find(|n| n.title == "MyShell test") {
                news += new.contains(&n.id) as usize;
                last = Some((n.body, n.unread, n.earlier));
            }
        }
        ToastNotificationManager::History().unwrap().RemoveGroupedTagWithId(h!("myshell-again"), h!("test"), program).unwrap();
        println!("news {news}, last {last:?}");
        assert_eq!((news, last), (2, Some(("two".into(), 11, vec!["one".into()]))));
    }

    /// As Windows does for a device with a bad connection. Wants a `MYSHELL_HOME` of its own.
    #[test]
    #[ignore]
    fn a_device_that_comes_and_goes_is_one() {
        std::env::var_os("MYSHELL_HOME").expect("a folder for this test");
        let windows: &HSTRING = h!("Windows.SystemToast.Devices");
        let (tx, rx) = channel();
        let _to = start(std::sync::Arc::new(move |e| drop(tx.send(e))));
        std::thread::sleep(Duration::from_secs(2));
        let from = ToastNotificationManager::CreateToastNotifierWithId(windows).unwrap();
        let tags = [h!("myshell-1"), h!("myshell-2"), h!("myshell-3")];
        for tag in tags {
            let xml = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
            let words = "<text>MyShell test device</text><text>Connected</text>";
            xml.LoadXml(&HSTRING::from(format!("<toast><visual><binding template='ToastGeneric'>{words}</binding></visual><audio silent='true'/></toast>"))).unwrap();
            let t = ToastNotification::CreateToastNotification(&xml).unwrap();
            t.SetTag(tag).unwrap();
            t.SetGroup(h!("test")).unwrap();
            t.SetSuppressPopup(true).unwrap();
            from.Show(&t).unwrap();
            std::thread::sleep(Duration::from_millis(1500));
        }
        let (mut news, mut most) = (0, 0);
        for e in rx.try_iter() {
            let Event::All(v, new) = e else { continue };
            let mine: Vec<u32> = v.iter().filter(|n| n.title == "MyShell test device").map(|n| n.id).collect();
            news += mine.iter().filter(|i| new.contains(i)).count();
            most = most.max(mine.len());
        }
        for tag in tags {
            ToastNotificationManager::History().unwrap().RemoveGroupedTagWithId(tag, h!("test"), windows).unwrap();
        }
        assert_eq!((news, most), (1, 1));
    }

    /// Taken away and shown again a while later, as WhatsApp does. Wants a `MYSHELL_HOME` of its own.
    #[test]
    #[ignore]
    fn one_that_comes_back_is_no_news() {
        std::env::var_os("MYSHELL_HOME").expect("a folder for this test");
        let program: &HSTRING = h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe");
        let (tx, rx) = channel();
        let _to = start(std::sync::Arc::new(move |e| drop(tx.send(e))));
        std::thread::sleep(Duration::from_secs(2));
        let from = ToastNotificationManager::CreateToastNotifierWithId(program).unwrap();
        let away = || ToastNotificationManager::History().unwrap().RemoveGroupedTagWithId(h!("myshell-back"), h!("test"), program).unwrap();
        for (key, n) in [(1, 11), (1, 11), (2, 12)] {
            let xml = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
            let words = format!("<text>MyShell test</text><text>one</text><text>\u{1f4e7} {n} unread messages</text>");
            let answer = "<actions><input id='t' type='text'/><action content='Send' arguments='x'/></actions><audio silent='true'/>";
            xml.LoadXml(&HSTRING::from(format!("<toast launch='key={key}'><visual><binding template='ToastGeneric'>{words}</binding></visual>{answer}</toast>"))).unwrap();
            let t = ToastNotification::CreateToastNotification(&xml).unwrap();
            t.SetTag(h!("myshell-back")).unwrap();
            t.SetGroup(h!("test")).unwrap();
            t.SetSuppressPopup(true).unwrap();
            from.Show(&t).unwrap();
            std::thread::sleep(Duration::from_millis(1500));
            away();
            // Longer than a chat is remembered without a notification.
            std::thread::sleep(Duration::from_millis(7500));
        }
        let (mut news, mut listed) = (0, 0);
        for e in rx.try_iter() {
            let Event::All(v, new) = e else { continue };
            for n in v.iter().filter(|n| n.title == "MyShell test") {
                listed += 1;
                news += new.contains(&n.id) as usize;
            }
        }
        println!("listed {listed}, news {news}");
        assert_eq!((listed, news), (3, 2));
    }

    /// The user removes one, and its program shows it again and again. Wants a `MYSHELL_HOME` of its own.
    #[test]
    #[ignore]
    fn a_removed_one_stays_away_when_it_is_shown_again() {
        std::env::var_os("MYSHELL_HOME").expect("a folder for this test");
        let program: &HSTRING = h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe");
        let (tx, rx) = channel();
        let to = start(std::sync::Arc::new(move |e| drop(tx.send(e))));
        std::thread::sleep(Duration::from_secs(2));
        let from = ToastNotificationManager::CreateToastNotifierWithId(program).unwrap();
        let away = || ToastNotificationManager::History().unwrap().RemoveGroupedTagWithId(h!("myshell-stay"), h!("test"), program).unwrap();
        let mut listed = vec![];
        for (key, remove) in [(1, false), (2, true), (2, false), (2, false), (3, false)] {
            let xml = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
            let words = format!("<text>MyShell stay</text><text>one</text><text>\u{1f4e7} {} unread messages</text>", key + 1);
            let answer = "<actions><input id='t' type='text'/><action content='Send' arguments='x'/></actions><audio silent='true'/>";
            xml.LoadXml(&HSTRING::from(format!("<toast launch='key={key}'><visual><binding template='ToastGeneric'>{words}</binding></visual>{answer}</toast>"))).unwrap();
            let t = ToastNotification::CreateToastNotification(&xml).unwrap();
            t.SetTag(h!("myshell-stay")).unwrap();
            t.SetGroup(h!("test")).unwrap();
            t.SetSuppressPopup(true).unwrap();
            from.Show(&t).unwrap();
            std::thread::sleep(Duration::from_millis(2500));
            let own = rx.try_iter().filter_map(|e| if let Event::All(v, _) = e { v.into_iter().find(|n| n.title == "MyShell stay").map(|n| n.id) } else { None }).last();
            listed.push(own.is_some());
            if let Some(id) = own.filter(|_| remove) {
                to.send(Cmd::Remove(id)).unwrap();
                std::thread::sleep(Duration::from_millis(1500));
                rx.try_iter().for_each(drop);
            }
            away();
            std::thread::sleep(Duration::from_millis(1500));
        }
        println!("listed {listed:?}");
        assert_eq!(listed, [true, true, false, false, true]);
    }

    /// What Windows still lists stays away when the next one comes. Wants a `MYSHELL_HOME` of its own.
    #[test]
    #[ignore]
    fn cleared_ones_do_not_come_back_with_the_next() {
        std::env::var_os("MYSHELL_HOME").expect("a folder for this test");
        let l = UserNotificationListener::Current().unwrap();
        let listed = || l.GetNotificationsAsync(NotificationKinds::Toast).unwrap().join().unwrap().into_iter().filter_map(|n| n.Id().ok()).collect::<Vec<_>>();
        let there = listed();
        let came = read(&there, &[], &mut Chats::default(), &mut Told::default(), &Gone::default()).unwrap().came;
        let mut gone = Gone::default();
        gone.clear(came.values().copied().max().unwrap_or(0));
        store::save(&crate::util::data_dir().join("cleared.json"), &gone).unwrap();
        let (tx, rx) = channel();
        let _to = start(std::sync::Arc::new(move |e| drop(tx.send(e))));
        std::thread::sleep(Duration::from_secs(2));
        let program: &HSTRING = h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe");
        let xml = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
        xml.LoadXml(h!("<toast><visual><binding template='ToastGeneric'><text>MyShell test</text><text>next</text></binding></visual><audio silent='true'/></toast>")).unwrap();
        let t = ToastNotification::CreateToastNotification(&xml).unwrap();
        t.SetTag(h!("myshell-next")).unwrap();
        t.SetGroup(h!("test")).unwrap();
        t.SetSuppressPopup(true).unwrap();
        ToastNotificationManager::CreateToastNotifierWithId(program).unwrap().Show(&t).unwrap();
        std::thread::sleep(Duration::from_secs(3));
        let still = listed().iter().filter(|i| there.contains(i)).count();
        let shown: Vec<(usize, usize)> = rx.try_iter().map(|e| if let Event::All(v, _) = e { (v.iter().filter(|n| n.title == "MyShell test").count(), v.len()) } else { (0, 0) }).collect();
        ToastNotificationManager::History().unwrap().RemoveGroupedTagWithId(h!("myshell-next"), h!("test"), program).unwrap();
        println!("{} were there, {still} still are, shown (own, all): {shown:?}", there.len());
        assert_eq!(shown.last(), Some(&(1, 1)));
    }

    /// Really tells Windows something, silently, and takes it back.
    #[test]
    #[ignore]
    fn messages_that_replace_each_other_are_all_there() {
        let program: &HSTRING = h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe");
        let (tx, rx) = channel();
        let _to = start(std::sync::Arc::new(move |e| drop(tx.send(e))));
        std::thread::sleep(Duration::from_secs(2));
        let from = ToastNotificationManager::CreateToastNotifierWithId(program).unwrap();
        for text in ["one", "two", "three", "four"] {
            let xml = windows::Data::Xml::Dom::XmlDocument::new().unwrap();
            let words = format!("<toast><visual><binding template='ToastGeneric'><text>MyShell test</text><text>{text}</text></binding></visual><audio silent='true'/></toast>");
            xml.LoadXml(&HSTRING::from(words)).unwrap();
            let t = ToastNotification::CreateToastNotification(&xml).unwrap();
            t.SetTag(h!("myshell-test")).unwrap();
            t.SetGroup(h!("test")).unwrap();
            t.SetSuppressPopup(true).unwrap();
            from.Show(&t).unwrap();
            std::thread::sleep(Duration::from_millis(900));
        }
        std::thread::sleep(Duration::from_secs(2));
        let own = |e: Event| match e {
            Event::All(v, _) => v.into_iter().filter(|n| n.title == "MyShell test").map(|n| (n.id, n.body, n.earlier)).collect(),
            _ => vec![],
        };
        let seen: Vec<_> = rx.try_iter().map(own).collect();
        ToastNotificationManager::History().unwrap().RemoveGroupedTagWithId(h!("myshell-test"), h!("test"), program).unwrap();
        println!("{seen:?}");
        let last = seen.last().unwrap();
        assert_eq!((last.len(), last[0].1.as_str(), last[0].2.join(" ")), (1, "four", "one two three".into()));
    }
}
