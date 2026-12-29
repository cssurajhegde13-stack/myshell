//! Mail: joining a mailbox, its letters, and one that is read.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::config::Tool;
use smooth_core::i18n::tr;
use smooth_core::mail::{self, Letter, Trouble};
use smooth_core::{rect, Rect};

const ROW: f32 = 58.0;
const SIZE: f32 = 13.5;

pub fn height(st: &State) -> f32 {
    if st.cfg.tools.mail.is_empty() {
        296.0
    } else {
        520.0
    }
}
fn trouble(t: &Trouble) -> String {
    match t {
        Trouble::Offline => "The mailbox could not be reached".into(),
        Trouble::Refused(s) if s.is_empty() => "The password is missing. Disconnect in Settings and connect again".into(),
        Trouble::Refused(s) => format!("The password was not accepted: {s}"),
        Trouble::Other(s) => s.clone(),
    }
}
pub fn draw(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.post;
    let mut h = super::tools::head(ui, a, Tool::Mail);
    if st.cfg.tools.mail.is_empty() {
        return join(ui, a);
    }
    h.cut_right(4.0);
    if let Some((uid, text)) = &p.open {
        ui.icon_button(h.cut_right(30.0), g::BACK, "Back to the list", Act::Do(Do::MailBack));
        let Some(l) = p.letter(*uid) else { return ui.empty(*a, g::MAIL, "The message is gone", "") };
        return read(ui, a, l, text.as_deref());
    }
    ui.icon_button(h.cut_right(30.0), g::REFRESH, "Look for new mail", Act::Do(Do::MailLook));
    if let Some(m) = mail::provider(&st.cfg.tools.mail) {
        ui.icon_button(h.cut_right(30.0), g::GLOBE, "Open in the browser", Act::Url(m.web.into()));
    }
    let n = p.unread();
    if n > 0 {
        ui.right(&format!("{n} unread"), h.cut_right(90.0), 12.0, 400, c.dim);
    }
    if let Some(t) = &p.trouble {
        let r = a.cut_top(36.0);
        a.cut_top(6.0);
        ui.p.fill(r, 12.0, c.warn.alpha(0.16));
        ui.text(&trouble(t), r.inset(12.0, 0.0), 12.0, 400, c.text);
    }
    if p.letters.is_empty() {
        let (t, s) = if p.busy { ("Looking…", "") } else { ("No mail", "New messages show up here") };
        return ui.empty(*a, g::MAIL, t, s);
    }
    ui.out.body = Some((*a, p.letters.len() as f32 * ROW));
}
fn join(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let who = st.draft(Field::Mail).trim();
    let known = mail::provider(who);
    ui.para("Reads and answers your mail on this PC, straight from your provider. The password is kept in the Windows vault.", a.cut_top(38.0), 12.5, c.dim);
    a.cut_top(8.0);
    ui.field(a.cut_top(38.0), Field::Mail, "Your mail address", Some(g::PERSON), SIZE);
    a.cut_top(8.0);
    ui.field(a.cut_top(38.0), Field::MailKey, if known.is_some() { "App password" } else { tr("Password") }, Some(g::KEY), SIZE);
    a.cut_top(8.0);
    let mut foot = a.cut_bottom(36.0);
    let hint = match (&st.post.trouble, mail::closed(who), known) {
        _ if st.post.joining => "Connecting…".to_string(),
        (_, Some(why), _) => why.into(),
        (Some(t), ..) => trouble(t),
        (_, _, Some(p)) => format!("{} wants an app password here, not your usual one. Its page makes one for you; paste it above.", p.name),
        _ => "Gmail, iCloud and other IMAP mailboxes".into(),
    };
    ui.para(&hint, *a, 12.0, if st.post.trouble.is_some() || mail::closed(who).is_some() { c.warn } else { c.dim });
    let ready = mail::address(who) && !st.draft(Field::MailKey).trim().is_empty() && !st.post.joining && mail::closed(who).is_none();
    ui.button(foot.cut_right(110.0), None, tr("Connect"), if ready { Kind::Primary } else { Kind::Normal }, Act::Do(Do::MailJoin));
    foot.cut_right(8.0);
    if let Some(p) = known {
        ui.button(foot.cut_right(170.0), Some(g::KEY), "Get an app password", Kind::Normal, Act::Url(p.password_page.into()));
    }
}
fn read(ui: &mut Ui, a: &mut Rect, l: &Letter, text: Option<&str>) {
    let c = ui.c;
    let subject = if l.subject.is_empty() { "No subject" } else { &l.subject };
    ui.text(subject, a.cut_top(24.0), 15.0, 600, c.text);
    let mut r = a.cut_top(20.0);
    ui.right(&super::home::ago(ui.st, l.at), r.cut_right(70.0), 12.0, 400, c.dim);
    ui.text(&if l.from == l.address { l.from.clone() } else { format!("{} · {}", l.from, l.address) }, r, 12.0, 400, c.dim);
    a.cut_top(8.0);
    let mut foot = a.cut_bottom(36.0);
    a.cut_bottom(8.0);
    let mailto = format!("mailto:{}?subject={}", smooth_core::search::encode(&l.address), smooth_core::search::encode(&format!("Re: {}", l.subject)));
    let reply = if mail::post(&ui.st.cfg.tools.mail, l).is_some() { Act::MailReply(l.uid) } else { Act::Url(mailto) };
    ui.button(foot.cut_left(110.0), Some(g::EDIT), "Reply", Kind::Primary, reply);
    foot.cut_left(8.0);
    ui.button(foot.cut_left(140.0), None, "Mark as unread", Kind::Normal, Act::Do(Do::MailSeen(l.uid, false)));
    match text {
        Some("") => ui.empty(*a, g::MAIL, "No text", "Only pictures or attachments; open it in the browser"),
        Some(t) => ui.out.body = Some((*a, ui.p.shared().measure(t, SIZE, 400, Some(a.w - 24.0)).1 + 30.0)),
        None => match &ui.st.post.trouble {
            Some(t) => ui.center(&trouble(t), *a, 13.0, 400, c.warn),
            None => ui.center("Loading…", *a, 13.0, 400, c.dim),
        },
    }
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if let Some((_, Some(t))) = &st.post.open {
        ui.card(a);
        return ui.p.text(t, a.inset(12.0, 12.0), TextStyle { size: SIZE, weight: 400, align: Align::Left, color: c.text, wrap: true });
    }
    for l in &st.post.letters {
        let mut r = a.cut_top(ROW);
        let subject = if l.subject.is_empty() { "No subject" } else { &l.subject };
        let s = ui.spot(r.inset(0.0, 1.0), &format!("{}: {subject}", l.from), 12.0, Act::Do(Do::MailRead(l.uid)));
        s.detail = if l.seen { String::new() } else { "unread".into() };
        let dot = r.cut_left(20.0);
        if !l.seen {
            ui.p.circle(dot.cx(), r.y + 19.0, 3.5, c.accent);
        }
        r.cut_right(10.0);
        let mut top = rect(r.x, r.y + 9.0, r.w, 20.0);
        ui.right(&super::home::ago(st, l.at), top.cut_right(62.0), 11.5, 400, c.dim);
        ui.text(&l.from, top, 13.0, if l.seen { 400 } else { 600 }, c.text);
        ui.text(subject, rect(r.x, r.y + 29.0, r.w, 18.0), 12.0, 400, c.dim);
    }
}
