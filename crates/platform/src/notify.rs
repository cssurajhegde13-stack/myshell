//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::chats::Chats;
use smooth_core::looks::Looks;
use smooth_core::toast::{face, lines, link, reply, Face, Reply};
use std::collections::HashSet;
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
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
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
    /// How to answer it without opening its app, if that is possible.
    pub reply: Option<Reply>,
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

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note], chats: &mut Chats) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime, ifnull(n.Tag, '') || '/' || ifnull(n.\"Group\", '') FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = Db::open(&database()?)?;
    let (mut out, mut there) = (vec![], vec![]);
    for id in ids {
        let Some([xml, sender, at, tag]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 4]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        let (body, reply) = (lines.join("\n"), reply(&xml));
        // Without a tag nothing can be replaced, and two of them would look like one.
        let key = format!("{sender} {tag}");
        let earlier = if tag == "/" || there.contains(&key) {
            vec![]
        } else {
            let earlier = chats.look(&key, *id, at.parse().unwrap_or(0), &title, &body, reply.is_some());
            there.push(key);
            earlier
        };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            title,
            body,
            earlier,
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
            reply: reply.filter(|_| crate::answer::possible(&sender)),
            aumid: sender,
        });
    }
    chats.tidy(&there.iter().map(String::as_str).collect::<Vec<_>>(), Instant::now());
    Some(out)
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
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
        reply: None,
    })
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows drops them for good. `present` are the ids it lists now; `cleared` means the user just
/// cleared everything.
fn still_gone(gone: &mut HashSet<u32>, present: &[u32], cleared: bool) {
    if cleared {
        gone.extend(present.iter().copied());
    }
    // Once Windows forgets one, so do we, so a later notification may reuse its id.
    gone.retain(|id| present.contains(id));
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        let mut late = 0;
        let mut seen: Option<HashSet<(u32, i64)>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let mut gone: HashSet<u32> = HashSet::new();
        // Still to be done, if the look right after it fails.
        let mut cleared = false;
        let mut looks = Looks::default();
        let mut chats = Chats::default();
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(TURN) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    gone.insert(id);
                    chats.done(id);
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    chats.clear();
                    cleared = true;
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
            still_gone(&mut gone, &ids, cleared);
            cleared = false;
            let mut now = match read(&ids, &last, &mut chats) {
                Some(v) => v,
                None if late < LATE => {
                    late += 1;
                    looks.again();
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < LATE { late + 1 } else { 0 };
            if late > 0 {
                looks.again();
            }
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !gone.contains(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            // A chat may put its next message under the same number.
            let ids: HashSet<(u32, i64)> = now.iter().map(|n| (n.id, if n.reply.is_some() { n.at } else { 0 })).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).map(|i| i.0).collect());
            seen = Some(ids);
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
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        let mut gone = HashSet::new();
        // The user clears while 1, 2 and 3 are listed: all are remembered.
        still_gone(&mut gone, &[1, 2, 3], true);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &[3, 2, 1], false);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows finally drops 2: forgotten, the other two stay out.
        still_gone(&mut gone, &[1, 3], false);
        assert_eq!(gone, HashSet::from([1, 3]));
        // A genuinely new notification is not held back.
        still_gone(&mut gone, &[1, 3, 4], false);
        assert!(!gone.contains(&4));
        // Once they all leave, nothing is remembered and an id may be reused.
        still_gone(&mut gone, &[], false);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        // The user dismissed 7 while 7 and 8 were listed.
        let mut gone = HashSet::from([7]);
        still_gone(&mut gone, &[7, 8], false);
        assert!(gone.contains(&7), "held back while Windows still lists it");
        still_gone(&mut gone, &[8], false);
        assert!(gone.is_empty(), "forgotten once Windows drops it");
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
