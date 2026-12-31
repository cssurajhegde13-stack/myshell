//! The panels of `more.rs`: programs, asking an assistant, the news and the terminal; and the lists below the alarms.
use super::home::ago;
use super::tools::head;
use crate::more::{asker, vital, Asking, Fetch, Said, LINES, SIGN};
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::config::{Asker, Tool};
use smooth_core::date::{clock, minutes};
use smooth_core::i18n::tr;
use smooth_core::term::{Cell, Ink};
use smooth_core::{ask, rect, rss, zones, Rect};
use smooth_platform::stats::{Process, Sort};
use std::rc::Rc;

// Programs.

const PROGRAM: f32 = 42.0;
const ENTRY: f32 = 46.0;
/// The buttons under the program that was clicked.
const MORE: f32 = 40.0;
/// One process of a program that was clicked, and how many of them are shown.
const PART: f32 = 26.0;
const PARTS: usize = 40;
/// How much higher a program is that more is shown of.
fn more(p: &Process) -> f32 {
    MORE + p.each.len().min(PARTS) as f32 * PART + if p.each.len() > PARTS { PART } else { 0.0 } + 6.0
}
/// The services the user looks for, or all of them.
fn services(st: &State) -> impl Iterator<Item = &smooth_platform::services::Service> {
    let q = st.draft(Field::Program).trim().to_lowercase();
    st.more.services.iter().filter(move |s| q.is_empty() || s.title.to_lowercase().contains(&q) || s.name.to_lowercase().contains(&q))
}
/// How wide the numbers are: processor, memory, reading and writing, graphics card, and the button at the end.
const COLUMNS: [f32; 5] = [68.0, 76.0, 84.0, 66.0, 34.0];

/// Those the user looks for, or all of them.
fn wanted(st: &State) -> impl Iterator<Item = &Process> {
    let q = st.draft(Field::Program).trim().to_lowercase();
    st.top.iter().filter(move |p| q.is_empty() || st.app_name(&p.exe).to_lowercase().contains(&q) || p.exe.rsplit('\\').next().unwrap_or("").to_lowercase().contains(&q))
}
pub fn tasks(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let m = &st.more;
    let mut h = head(ui, a, Tool::Tasks);
    let items = [("Programs", TaskPage::Running), ("Performance", TaskPage::Numbers), ("At startup", TaskPage::Starts), ("Services", TaskPage::Services)]
        .map(|(l, p)| (l.to_string(), m.page == p, Act::Do(Do::TasksPage(p))));
    ui.segments(h.cut_right(420.0).inset(0.0, -1.0), &items);
    match m.page {
        TaskPage::Starts => {
            ui.button(a.cut_bottom(36.0), None, "Store apps are in Windows Settings", Kind::Normal, Act::Url("ms-settings:startupapps".into()));
            a.cut_bottom(10.0);
            if m.entries.is_empty() {
                return ui.empty(*a, g::ROCKET, "Nothing starts by itself", "");
            }
            ui.out.body = Some((*a, m.entries.len() as f32 * ENTRY));
            return;
        }
        TaskPage::Numbers => return numbers(ui, a),
        TaskPage::Services => {
            let mut top = a.cut_top(38.0);
            ui.button(top.cut_right(150.0), None, "Windows' own", Kind::Normal, Act::Url("services.msc".into())).tip = Some("There they can be started and stopped, as administrator".into());
            top.cut_right(8.0);
            ui.field(top, Field::Program, "Find a service", Some(g::SEARCH), 13.5);
            a.cut_top(8.0);
            let (n, runs) = services(st).fold((0, 0), |(n, r), s| (n + 1, r + s.runs as usize));
            if n == 0 {
                return ui.empty(*a, g::SEARCH, "No service of that name", "");
            }
            ui.text(&format!("{n} services, {runs} of them running"), a.cut_top(22.0).inset(12.0, 0.0), 12.0, 400, c.dim);
            a.cut_top(4.0);
            ui.out.body = Some((*a, n as f32 * ENTRY));
            return;
        }
        TaskPage::Running => {}
    }
    let mut top = a.cut_top(38.0);
    if m.typing {
        ui.icon_button(top.cut_right(38.0), g::CLOSE, "Do not run anything", Act::Do(Do::TaskNew(false)));
        let any = !st.draft(Field::Launch).trim().is_empty();
        ui.button(top.cut_right(70.0), None, "Run", if any { Kind::Primary } else { Kind::Normal }, Act::Do(Do::TaskRun(false)));
        top.cut_right(6.0);
        ui.button(top.cut_right(136.0), None, "As administrator", Kind::Normal, Act::Do(Do::TaskRun(true)));
        top.cut_right(8.0);
        ui.field(top, Field::Launch, "A program, folder, document or web page", Some(g::TERMINAL), 13.5);
    } else {
        ui.button(top.cut_right(116.0), None, "Windows' own", Kind::Normal, Act::Url("taskmgr.exe".into())).tip =
            Some("Opens the Task Manager of Windows, which may also end what runs with more rights".into());
        top.cut_right(6.0);
        ui.button(top.cut_right(136.0), Some(g::ADD), "Run new task", Kind::Normal, Act::Do(Do::TaskNew(true)));
        top.cut_right(8.0);
        ui.field(top, Field::Program, "Find a program", Some(g::SEARCH), 13.5);
    }
    a.cut_top(8.0);
    // The whole computer above the columns, which sort the list.
    let s = &st.stats;
    let mem = s.mem_used as f32 / s.mem_total.max(1) as f32;
    let busy = s.disks.iter().map(|d| d.busy).fold(0.0, f32::max);
    let mut r = a.cut_top(44.0).inset(12.0, 0.0);
    r.cut_right(COLUMNS[4]);
    let whole = [("Graphics", st.whole.gpu, Sort::Gpu), ("Disk", Some(busy), Sort::Disk), ("Memory", Some(mem), Sort::Memory), (tr("Processor"), Some(s.cpu), Sort::Cpu)];
    for ((name, v, by), w) in whole.into_iter().zip(COLUMNS[..4].iter().rev()) {
        let q = r.cut_right(*w);
        let on = m.by == by;
        ui.right(&v.map_or("–".into(), share), rect(q.x, q.y + 3.0, q.w, 20.0), 15.0, 600, if v.is_some_and(|v| v > 0.9) { c.warn } else { c.text });
        ui.right(name, rect(q.x, q.y + 22.0, q.w, 16.0), 11.5, if on { 600 } else { 400 }, if on { c.accent } else { c.dim });
        let s = ui.spot(rect(q.x + 8.0, q.y, q.w - 2.0, q.h), &format!("Sort by {}", name.to_lowercase()), 11.0, Act::Do(Do::TasksBy(by)));
        s.role = Role::Radio(on);
        s.detail = v.map(share).unwrap_or_default();
    }
    let on = m.by == Sort::Name;
    ui.text(&format!("{} programs", st.top.len()), rect(r.x, r.y + 3.0, r.w, 20.0), 13.0, 600, c.text);
    ui.text("Name", rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, if on { 600 } else { 400 }, if on { c.accent } else { c.dim });
    ui.spot(rect(r.x - 6.0, r.y, 120.0, r.h), "Sort by name", 11.0, Act::Do(Do::TasksBy(Sort::Name))).role = Role::Radio(on);
    a.cut_top(4.0);
    if st.top.is_empty() {
        return ui.empty(*a, g::PULSE, "Looking…", "");
    }
    let n = wanted(st).count();
    if n == 0 {
        return ui.empty(*a, g::SEARCH, "Nothing of that name runs", "");
    }
    let open = wanted(st).find(|p| m.open.as_ref() == Some(&p.exe)).map_or(0.0, more);
    ui.out.body = Some((*a, n as f32 * PROGRAM + open));
}
/// The last minute of everything, and what kind of a computer this is.
fn numbers(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    let full = |mut v: Vec<f32>| {
        while v.len() < 60 {
            v.insert(0, 0.0);
        }
        v
    };
    let load = |i: usize| full(st.loads.iter().map(|l| l[i]).collect());
    let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
    let busy = s.disks.iter().map(|d| d.busy).fold(0.0, f32::max);
    let free: Vec<String> = s.disks.iter().take(2).map(|d| format!("{}: {} free", d.letter, bytes(d.free))).collect();
    let cards = [
        (tr("Processor"), share(s.cpu), st.more.processor.clone(), vec![full(st.cpu.iter().copied().collect())]),
        ("Memory", share(s.mem_used as f32 / s.mem_total.max(1) as f32), format!("{} of {}", bytes(s.mem_used), bytes(s.mem_total)), vec![load(0)]),
        ("Graphics", st.whole.gpu.map_or("–".into(), share), if st.whole.gpu.is_some() { String::new() } else { "This PC does not tell".into() }, vec![load(2)]),
        ("Disk", share(busy), free.join(", "), vec![load(1)]),
        (
            tr("Network"),
            format!("{}/s", bytes(s.down as u64)),
            format!("Sending {}/s", bytes(s.up as u64)),
            vec![full(st.traffic.iter().map(|t| t.0 / peak).collect()), full(st.traffic.iter().map(|t| t.1 / peak).collect())],
        ),
    ];
    let high = (a.h - 20.0) / 3.0;
    let mut places = vec![];
    for i in 0..3 {
        places.extend(a.cut_top(high).columns(2, 10.0));
        if i < 2 {
            a.cut_top(10.0);
        }
    }
    let last = places.pop();
    for ((name, now, about, lines), r) in cards.into_iter().zip(places) {
        ui.card(r);
        let q = r.inset(14.0, 0.0);
        ui.right(&now, rect(q.x + q.w / 2.0, r.y + 10.0, q.w / 2.0, 22.0), 17.0, 600, c.text);
        ui.text(name, rect(q.x, r.y + 11.0, q.w / 2.0, 19.0), 13.5, 600, c.text);
        ui.text(&about, rect(q.x, r.y + 32.0, q.w, 16.0), 11.5, 400, c.dim);
        for (i, l) in lines.iter().enumerate() {
            ui.p.chart(rect(q.x, r.y + 58.0, q.w, r.h - 70.0), l, 2.0, if i == 0 { c.accent } else { c.good }, i == 0);
        }
    }
    let Some(r) = last else { return };
    ui.card(r);
    let mut q = r.inset(14.0, 12.0);
    let w = &st.whole;
    let up = match w.up_for / 60 {
        m if m < 60 => format!("{m} min"),
        m if m < 48 * 60 => format!("{} h {} min", m / 60, m % 60),
        m => format!("{} days", m / 1440),
    };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    for (l, v) in [
        ("Running for", up),
        ("Processes", w.processes.to_string()),
        ("Threads", w.threads.to_string()),
        ("Processor threads", cores.to_string()),
        ("Reading and writing", format!("{}/s", bytes(w.moved as u64))),
    ] {
        let mut r = q.cut_top((r.h - 24.0) / 5.0);
        ui.right(&v, r.cut_right(90.0), 13.0, 600, c.text);
        ui.text(l, r, 12.5, 400, c.dim);
    }
}
fn share(v: f32) -> String {
    smooth_core::i18n::percent(format!("{:.0}", v * 100.0))
}
pub fn tasks_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if st.more.page == TaskPage::Starts {
        for (i, e) in st.more.entries.iter().enumerate() {
            let mut r = a.cut_top(ENTRY).inset(0.0, 2.0);
            ui.p.fill(r, 13.0, c.card);
            r = r.inset(12.0, 0.0);
            ui.picture(&IconRef::File(e.path.clone()), r.cut_left(24.0).center(22.0, 22.0));
            r.cut_left(11.0);
            if e.everybody {
                let q = r.cut_right(74.0);
                ui.right(if e.on { tr("On") } else { tr("Off") }, q, 12.5, 600, c.dim);
                ui.spot(q, "Set for everybody on this PC", 10.0, Act::Url("ms-settings:startupapps".into())).tip = Some("Set for everybody on this PC, so only Windows can change it".into());
            } else {
                ui.toggle(r.cut_right(48.0), 0.0, 12.0, e.on, &e.name, Act::Do(Do::StartOn(i)));
            }
            r.cut_right(8.0);
            ui.text(&e.name, rect(r.x, r.y + 4.0, r.w, 18.0), 13.0, 600, if e.on { c.text } else { c.dim });
            ui.text(e.path.rsplit('\\').next().unwrap_or(""), rect(r.x, r.y + 21.0, r.w, 16.0), 11.5, 400, c.dim);
        }
        return;
    }
    if st.more.page == TaskPage::Services {
        for s in services(st) {
            let r = a.cut_top(ENTRY).inset(0.0, 2.0);
            ui.p.fill(r, 13.0, c.card);
            let mut r = r.inset(14.0, 0.0);
            ui.p.fill(r.cut_left(8.0).center(8.0, 8.0), 4.0, if s.runs { c.good } else { c.track });
            r.cut_left(12.0);
            let q = r.cut_right(110.0);
            ui.right(if s.runs { "Running" } else { "Stopped" }, rect(q.x, r.y + 4.0, q.w, 18.0), 12.5, 600, if s.runs { c.text } else { c.dim });
            if s.pid != 0 {
                ui.right(&format!("PID {}", s.pid), rect(q.x, r.y + 21.0, q.w, 16.0), 11.5, 400, c.dim);
            }
            ui.text(&s.title, rect(r.x, r.y + 4.0, r.w, 18.0), 13.0, 600, if s.runs { c.text } else { c.dim });
            ui.text(&s.name, rect(r.x, r.y + 21.0, r.w, 16.0), 11.5, 400, c.dim);
        }
        return;
    }
    // In front of whoever takes a lot, the number stands out.
    let shade = |v: f32| c.accent.alpha((v * 0.9).clamp(0.0, 0.5));
    for p in wanted(st) {
        let ending = st.more.ending.as_ref() == Some(&p.exe);
        let open = st.more.open.as_ref() == Some(&p.exe);
        let all = a.cut_top(PROGRAM + if open { more(p) } else { 0.0 }).inset(0.0, 1.5);
        ui.p.fill(all, 12.0, if ending { c.warn.alpha(0.18) } else { c.card });
        let mut r = rect(all.x, all.y, all.w, PROGRAM - 3.0);
        let name = st.app_name(&p.exe);
        let locked = vital(&p.exe);
        let looked = p.exe.contains('\\');
        let why = if looked { "Windows needs it" } else { "Runs with more rights than MyShell" };
        if !ending {
            let s = ui.spot(r, &name, 12.0, Act::Do(Do::TaskOpen(p.exe.clone())));
            s.detail = format!("{}, {}", share(p.cpu), bytes(p.memory));
        }
        r = r.inset(12.0, 0.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(24.0).center(22.0, 22.0));
        r.cut_left(11.0);
        if ending {
            ui.button(r.cut_right(72.0).inset(0.0, 5.0), None, "End it", Kind::Primary, Act::Do(Do::TaskEndNow(p.exe.clone())));
            r.cut_right(6.0);
            ui.button(r.cut_right(72.0).inset(0.0, 5.0), None, tr("Keep"), Kind::Normal, Act::Do(Do::TaskEnd(None)));
            r.cut_right(8.0);
            ui.right("Unsaved work will be lost", r.cut_right(180.0), 12.0, 400, c.dim);
            ui.text(&name, r, 13.0, 600, c.text);
            continue;
        }
        let q = r.cut_right(COLUMNS[4]);
        let q = rect(q.right() - 28.0, q.y, 28.0, q.h).center(28.0, 28.0);
        if locked {
            ui.p.icon(g::LOCK, q, 12.0, c.faint);
            ui.spot(q, why, 14.0, Act::None).tip = Some(why.into());
        } else {
            ui.icon_button(q, g::CLOSE, &format!("End {name}"), Act::Do(Do::TaskEnd(Some(p.exe.clone())))).tip = Some("End this program".into());
        }
        let total = st.stats.mem_total.max(1) as f32;
        let moved = if p.moved < 1024.0 { "0".to_string() } else { format!("{}/s", bytes(p.moved as u64)) };
        let numbers = [(share(p.gpu), p.gpu, Sort::Gpu), (moved, (p.moved / 2e8) as f32, Sort::Disk), (bytes(p.memory), p.memory as f32 / total * 2.0, Sort::Memory), (share(p.cpu), p.cpu, Sort::Cpu)];
        for ((text, much, by), w) in numbers.into_iter().zip(COLUMNS[..4].iter().rev()) {
            let q = r.cut_right(*w);
            if much > 0.02 {
                ui.p.fill(rect(q.x + 10.0, q.y + 6.0, q.w - 4.0, q.h - 12.0), 8.0, shade(much));
            }
            let on = st.more.by == by;
            ui.right(&text, q, 12.5, if on { 600 } else { 400 }, if on || much > 0.02 { c.text } else { c.dim });
        }
        r.cut_right(6.0);
        if p.saving > 0 {
            let q = r.cut_right(24.0);
            ui.p.icon(g::LEAF, q, 13.0, c.good);
            r.cut_right(4.0);
        }
        let name = if p.parts > 1 { format!("{name} ({})", p.parts) } else { name };
        ui.text(&name, r, 13.0, 600, c.text);
        if !open {
            continue;
        }
        let mut under = rect(all.x + 47.0, all.y + PROGRAM - 4.0, all.w - 59.0, all.h - PROGRAM);
        let mut q = under.cut_top(MORE - 5.0);
        if !looked {
            ui.text("Belongs to Windows or a service, so it keeps the rest to itself", q, 12.0, 400, c.dim);
        } else {
            ui.button(q.cut_right(118.0).inset(0.0, 2.0), None, tr("Show in folder"), Kind::Normal, Act::Reveal(p.exe.clone()));
            q.cut_right(6.0);
            if st.window_of(&p.exe).is_some() {
                ui.button(q.cut_right(74.0).inset(0.0, 2.0), None, "Go to it", Kind::Normal, Act::Do(Do::TaskWindow(p.exe.clone())));
                q.cut_right(6.0);
            }
            if !locked {
                let on = p.saving < p.parts;
                let (label, tip) = if on { ("Efficiency mode", "It uses less power and lets others go first, so it may react more slowly") } else { ("Normal speed", "Ends efficiency mode") };
                ui.button(q.cut_right(152.0).inset(0.0, 2.0), Some(g::LEAF), label, Kind::Normal, Act::Do(Do::TaskSaving(p.exe.clone(), on))).tip = Some(tip.into());
                q.cut_right(8.0);
            }
            ui.text(&p.exe, q, 11.5, 400, c.dim);
        }
        under.cut_top(4.0);
        // Its processes, in the columns of the program.
        for x in p.each.iter().take(PARTS) {
            let mut r = under.cut_top(PART);
            let q = r.cut_right(COLUMNS[4]);
            let q = rect(all.right() - 40.0, q.y, 28.0, q.h).center(24.0, 24.0);
            let id = format!("Process {}", x.pid);
            if st.more.ending_part == Some(x.pid) {
                ui.button(rect(all.right() - 78.0, r.y + 1.0, 66.0, PART - 2.0), None, "End it", Kind::Primary, Act::Do(Do::TaskEndPartNow(p.exe.clone(), x.pid)));
                ui.button(rect(all.right() - 150.0, r.y + 1.0, 66.0, PART - 2.0), None, tr("Keep"), Kind::Normal, Act::Do(Do::TaskEndPart(None)));
                ui.text(&format!("{id}: unsaved work may be lost"), r, 12.0, 500, c.text);
                continue;
            }
            if !locked && p.each.len() > 1 {
                ui.icon_button(q, g::CLOSE, &format!("End process {}", x.pid), Act::Do(Do::TaskEndPart(Some(x.pid)))).tip = Some("End only this process".into());
            }
            let right = all.right() - 12.0 - COLUMNS[4];
            ui.right(&share(x.cpu), rect(right - COLUMNS[..4].iter().sum::<f32>(), r.y, COLUMNS[0], r.h), 12.0, 400, c.dim);
            ui.right(&bytes(x.memory), rect(right - COLUMNS[1..4].iter().sum::<f32>(), r.y, COLUMNS[1], r.h), 12.0, 400, c.dim);
            ui.text(&id, r, 12.0, 400, c.dim);
        }
        if p.each.len() > PARTS {
            ui.text(&format!("and {} more", p.each.len() - PARTS), under.cut_top(PART), 12.0, 400, c.dim);
        }
    }
}

// Asking.

const TALK: f32 = 13.5;

/// Each thing that was said: its height, and the text as it is shown.
fn said(ui: &Ui, w: f32) -> Vec<(f32, String)> {
    let one = |s: &Said| match s {
        Said::Me(t) => (ui.p.height(t, TALK, 400, w - 90.0) + 18.0 + 10.0, t.clone()),
        Said::It(t) => {
            let t = ask::plain(t);
            (ui.p.height(&t, TALK, 400, w - 8.0) + 14.0, t)
        }
        Said::Wrong(t) => (ui.p.height(t, 12.5, 400, w - 28.0) + 20.0 + 10.0, t.clone()),
    };
    ui.st.more.chat.iter().map(one).collect()
}
const WAIT: f32 = 30.0;
pub fn asking(ui: &mut Ui, a: &mut Rect) {
    let st = ui.st;
    let (m, who) = (&st.more, st.cfg.tools.asker);
    let mut h = head(ui, a, Tool::Ask);
    let items: Vec<_> = [Asker::Claude, Asker::Codex].map(|x| (asker(x).to_string(), x == who, Act::Do(Do::Asker(x)))).into();
    ui.segments(h.cut_right(150.0).inset(0.0, -1.0), &items);
    if !m.chat.is_empty() {
        h.cut_right(6.0);
        ui.icon_button(h.cut_right(30.0), g::EDIT, "New chat", Act::Do(Do::AskNew)).tip = Some("New chat".into());
    }
    let mut foot = a.cut_bottom(42.0);
    a.cut_bottom(10.0);
    let b = foot.cut_right(42.0);
    foot.cut_right(8.0);
    ui.field(foot, Field::Ask, &format!("Ask {}", asker(who)), None, 14.0);
    if m.asking.is_some() {
        ui.button(b, Some(g::STOP), "", Kind::Normal, Act::Do(Do::AskStop)).label = "Stop".into();
    } else {
        let any = !st.draft(Field::Ask).trim().is_empty();
        ui.button(b, Some(g::SEND), "", if any { Kind::Primary } else { Kind::Normal }, Act::Submit(Field::Ask)).label = "Send".into();
    }
    if m.chat.is_empty() {
        let sub = match who {
            Asker::Claude => "Uses your Claude Code account and its limits",
            Asker::Codex => "Uses your Codex account and its limits",
        };
        return ui.empty(*a, g::CHAT, "What would you like to know?", sub);
    }
    let long: f32 = said(ui, a.w).iter().map(|s| s.0).sum::<f32>() + if m.asking.is_some() { WAIT } else { 0.0 };
    ui.out.body = Some((*a, long));
}
pub fn talk(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let all = a;
    for (s, (h, t)) in st.more.chat.iter().zip(said(ui, a.w)) {
        let r = a.cut_top(h);
        match s {
            Said::Me(_) => {
                let w = ui.p.shared().measure(&t, TALK, 400, Some(r.w - 90.0)).0.min(r.w - 90.0).ceil() + 1.0;
                let b = rect(r.right() - w - 26.0, r.y, w + 26.0, r.h - 10.0);
                ui.p.fill(b, 15.0, c.accent.alpha(0.24));
                ui.p.text(&t, b.inset(13.0, 8.0), TextStyle { size: TALK, weight: 400, align: Align::Left, color: c.text, wrap: true });
            }
            Said::It(_) => {
                ui.p.text(&t, rect(r.x + 4.0, r.y, r.w - 8.0, r.h), TextStyle { size: TALK, weight: 400, align: Align::Left, color: c.text, wrap: true });
                // The whole answer, as nothing in it can be marked.
                let s = ui.spot(rect(r.x, r.y - 4.0, r.w, r.h - 4.0), &t, 12.0, Act::Do(Do::AskCopy(t.clone())));
                s.tip = Some("Click to copy".into());
            }
            Said::Wrong(_) => {
                let b = rect(r.x, r.y, r.w, r.h - 10.0);
                ui.p.fill(b, 14.0, c.warn.alpha(0.16));
                ui.p.text(&t, b.inset(14.0, 10.0), TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.text, wrap: true });
            }
        }
    }
    if let Some(w) = st.more.asking {
        let r = a.cut_top(WAIT);
        ui.text(if w == Asking::Looking { "Searching the web…" } else { "Thinking…" }, r.inset(4.0, 0.0), 12.5, 400, c.dim);
    }
    // The end of it is what one wants to see.
    ui.out.centre = Some(rect(0.0, all.bottom().max(a.y), all.w, 1.0));
}

// The news.

const STORY: f32 = 70.0;
pub fn news(ui: &mut Ui, a: &mut Rect) {
    let st = ui.st;
    let m = &st.more;
    let mut h = head(ui, a, Tool::News);
    if m.news_state == Fetch::Busy {
        ui.right("Looking…", h.cut_right(100.0), 12.5, 400, ui.c.dim);
    } else {
        ui.icon_button(h.cut_right(30.0), g::REFRESH, tr("Refresh"), Act::Do(Do::NewsAgain));
    }
    let items: Vec<_> = rss::TOPICS.iter().enumerate().map(|(i, t)| (t.0.to_string(), m.subject == i, Act::Do(Do::NewsAbout(i)))).collect();
    ui.segments(a.cut_top(34.0), &items);
    a.cut_top(10.0);
    if m.news.is_empty() {
        return match m.news_state {
            Fetch::Busy => ui.empty(*a, g::NEWS, "Looking for the news…", ""),
            _ => ui.empty(*a, g::NEWS, "No news could be fetched", "Is the PC connected?"),
        };
    }
    ui.out.body = Some((*a, m.news.len() as f32 * STORY));
}
pub fn stories(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for s in &st.more.news {
        let r = a.cut_top(STORY).inset(0.0, 2.0);
        ui.p.fill(r, 14.0, c.card);
        ui.spot(r, &s.title, 14.0, Act::Url(s.link.clone()));
        let q = r.inset(14.0, 0.0);
        let two = ui.p.height(&s.title, 13.0, 600, q.w).min(36.0);
        let high = two + 18.0;
        let top = r.cy() - high / 2.0;
        ui.p.text(&s.title, rect(q.x, top, q.w, two + 1.0), TextStyle { size: 13.0, weight: 600, align: Align::Left, color: c.text, wrap: true });
        let when = if s.at > 0 { format!("{} · {}", s.from, ago(st, s.at)) } else { s.from.clone() };
        ui.text(&when, rect(q.x, top + two + 2.0, q.w, 16.0), 11.5, 400, c.dim);
    }
}

// The terminal.

const ROW: f32 = 16.0;
/// Between the signs and the edge of their field.
pub const EDGE: f32 = 8.0;
pub fn terminal_height() -> f32 {
    LINES as f32 * ROW + 2.0 * EDGE
}
pub fn terminal(ui: &mut Ui, a: &mut Rect) {
    let st = ui.st;
    let mut h = head(ui, a, Tool::Terminal);
    ui.icon_button(h.cut_right(30.0), g::RESTART, "Begin again", Act::Do(Do::TermNew)).tip = Some("Begin again".into());
    ui.icon_button(h.cut_right(30.0), g::PASTE, tr("Paste"), Act::Do(Do::TermPaste)).tip = Some("Paste · Ctrl + V".into());
    ui.icon_button(h.cut_right(30.0), g::COPY, "Copy all", Act::Do(Do::TermCopy)).tip = Some("Copy all".into());
    ui.p.fill(*a, 14.0, ui.c.well);
    match &st.more.term {
        Some(t) => ui.out.body = Some((a.inset(EDGE, EDGE), t.count() as f32 * ROW)),
        None => ui.empty(*a, g::TERMINAL, "It has ended", "Begin again above"),
    }
}
pub fn screen(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.more.term else { return };
    let a = ui.p.area();
    let w = ui.p.shared().mono_width(SIGN);
    // For those who listen: what came last.
    let last: Vec<String> = (0..t.count()).map(|i| t.text(i)).filter(|l| !l.trim().is_empty()).collect();
    ui.spot(a, &format!("Terminal: {}", last[last.len().saturating_sub(4)..].join("\n")), 0.0, Act::None).glow = None;
    for i in 0..t.count() {
        let r = rect(a.x, a.y + i as f32 * ROW, a.w, ROW);
        if !ui.p.sees(r) {
            continue;
        }
        let line = t.line(i);
        let mut x = 0;
        while x < line.len() {
            // As many as look alike. A sign that may come from another typeface stands alone, so that it keeps its place.
            let odd = |c: &Cell| !c.c.is_ascii() && c.c != '\0' && !('\u{2500}'..='\u{259f}').contains(&c.c);
            let pen = line[x].pen;
            let mut end = x + 1;
            if odd(&line[x]) {
                while end < line.len() && line[end].c == '\0' {
                    end += 1;
                }
            } else {
                while end < line.len() && line[end].pen == pen && !odd(&line[end]) && line[end].c != '\0' {
                    end += 1;
                }
            }
            let q = rect(r.x + x as f32 * w, r.y, (end - x) as f32 * w, ROW);
            let bold = |i: Ink| if let (true, Ink::Index(n @ 0..=7)) = (pen.bold, i) { Ink::Index(n + 8) } else { i };
            let (mut ink, mut paper) = (bold(pen.ink).color(c.dark), pen.paper.color(c.dark));
            if pen.turned {
                (ink, paper) = (Some(paper.unwrap_or(c.solid)), Some(ink.unwrap_or(c.text)));
            }
            if let Some(p) = paper {
                ui.p.fill(q, 0.0, p);
            }
            let ink = ink.unwrap_or(c.text);
            let s: String = line[x..end].iter().filter(|c| c.c != '\0').map(|c| c.c).collect();
            ui.p.mono(&s, rect(q.x, q.y, q.w + 40.0, q.h), SIGN, if pen.bold { 700 } else { 400 }, if pen.faint { ink.alpha(ink.a * 0.6) } else { ink });
            if pen.under {
                ui.p.fill(rect(q.x, q.bottom() - 2.0, q.w, 1.0), 0.0, ink);
            }
            x = end;
        }
    }
    let y = a.y + t.cursor_line() as f32 * ROW;
    if t.cursor {
        ui.out.caret = Some(rect(a.x + t.x as f32 * w, y + 1.0, 2.0, ROW - 2.0));
    }
    ui.out.centre = Some(rect(a.x, y, 1.0, ROW));
}

// Below the alarms: other places, and what is put away during focus time.

const CITY: f32 = 48.0;
const TITLE: f32 = 32.0;
const CHIP: f32 = 34.0;

/// Which words stand in which line, and where.
fn chips(ui: &Ui, w: f32) -> Vec<(usize, f32, f32)> {
    let (mut line, mut x) = (0, 0.0);
    let mut out = vec![];
    for d in &ui.st.cfg.tools.distractions {
        let own = (ui.p.measure(d, 12.5, 600) + 42.0).min(w);
        if x > 0.0 && x + own > w {
            (line, x) = (line + 1, 0.0);
        }
        out.push((line, x, own));
        x += own + 6.0;
    }
    out
}
pub fn clock_more_height(ui: &Ui, w: f32) -> f32 {
    let t = &ui.st.cfg.tools;
    let away = if t.focus_away { chips(ui, w).last().map_or(0.0, |c| (c.0 + 1) as f32 * CHIP) + 46.0 } else { 0.0 };
    TITLE + t.cities.len() as f32 * CITY + 46.0 + TITLE + 44.0 + away
}
pub fn clock_more(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let t = &st.cfg.tools;
    ui.text("World clock", a.cut_top(TITLE), 13.0, 600, c.dim);
    let now = super::bar::utc(st);
    for (i, city) in t.cities.iter().enumerate() {
        let mut r = a.cut_top(CITY).inset(0.0, 2.0);
        ui.p.fill(r, 13.0, c.card);
        ui.icon_button(r.cut_right(38.0).center(26.0, 26.0), g::CLOSE, &format!("Remove {city}"), Act::Do(Do::CityDrop(i)));
        let r = r.inset(14.0, 0.0);
        let Some(there) = zones::zone(city).and_then(|z| smooth_platform::util::zone_time(z, now)) else { continue };
        ui.right(&clock(minutes(there), st.h24()), r, 19.0, 600, c.text);
        ui.text(city, rect(r.x, r.y + 5.0, r.w - 90.0, 18.0), 13.5, 600, c.text);
        ui.text(&zones::apart(smooth_platform::util::to_local(now), there), rect(r.x, r.y + 23.0, r.w - 90.0, 16.0), 11.5, 400, c.dim);
    }
    ui.field(a.cut_top(46.0).inset(0.0, 5.0), Field::City, "Add a city: London", Some(g::GLOBE), 13.0);
    ui.text("Focus", a.cut_top(TITLE), 13.0, 600, c.dim);
    let r = a.cut_top(44.0).inset(0.0, 3.0);
    ui.p.fill(r, 13.0, c.card);
    ui.text("Put these away while the focus timer runs", r.inset(14.0, 0.0), 13.0, 400, c.text);
    ui.toggle(r, 10.0, 13.0, t.focus_away, "Put distractions away while the focus timer runs", Act::Set(Rc::new(|c| c.tools.focus_away ^= true)));
    if !t.focus_away {
        return;
    }
    let all = chips(ui, a.w);
    let lines = all.last().map_or(0, |x| x.0 + 1);
    let area = a.cut_top(lines as f32 * CHIP);
    for (i, (d, (line, x, w))) in t.distractions.iter().zip(all).enumerate() {
        let r = rect(area.x + x, area.y + line as f32 * CHIP + 3.0, w, CHIP - 6.0);
        ui.p.fill(r, 14.0, c.track);
        ui.text(d, rect(r.x + 12.0, r.y, r.w - 36.0, r.h), 12.5, 600, c.text);
        let q = rect(r.right() - 26.0, r.y + 2.0, 24.0, 24.0);
        ui.p.icon(g::CLOSE, q, 9.0, c.dim);
        ui.spot(q, &format!("Allow {d}"), 12.0, Act::Do(Do::AwayDrop(i)));
    }
    ui.field(a.cut_top(46.0).inset(0.0, 5.0), Field::Away, "Add an app or a website: reddit.com", Some(g::FOCUS), 13.0);
}

/// The room the panels take between their edges.
pub fn height(t: Tool) -> f32 {
    match t {
        Tool::Tasks => 620.0,
        Tool::Ask => 520.0,
        Tool::News => 570.0,
        _ => terminal_height(),
    }
}

/// Something to look at in the pictures of the tests.
pub fn demo(st: &mut State, name: &str) {
    use smooth_platform::startup::Entry;
    let now = smooth_platform::util::now();
    let m = &mut st.more;
    st.cfg.tools.cities = vec!["London".into(), "New York".into(), "Tokyo".into()];
    m.rates = smooth_core::units::Rates::read(r#"{"base":"USD","date":"2026-12-28","rates":{"EUR":0.85,"INR":88.0,"GBP":0.74}}"#, now).unwrap_or_default();
    match name {
        "calculator-money" => drop(st.drafts.insert(Field::Calc, smooth_core::edit::TextBox::new("100 usd to inr"))),
        "tasks-open" => m.open = st.top.get(1).map(|p| p.exe.clone()),
        "tasks-new" => m.typing = true,
        "tasks-part" => {
            m.open = st.top.first().map(|p| p.exe.clone());
            m.ending_part = Some(4101);
        }
        "tasks-services" => {
            m.page = TaskPage::Services;
            m.services = [
                ("Audiosrv", "Windows Audio", 2300),
                ("Dhcp", "DHCP Client", 1804),
                ("Fax", "Fax", 0),
                ("long", "A service with a rather long name that somebody has written without thinking of small panels", 0),
            ]
            .map(|(n, t, pid)| smooth_platform::services::Service { name: n.into(), title: t.into(), runs: pid != 0, pid })
            .to_vec();
        }
        "tasks-numbers" => m.page = TaskPage::Numbers,
        "tasks-end" => m.ending = st.top.get(1).map(|p| p.exe.clone()),
        "tasks-starts" => {
            m.page = TaskPage::Starts;
            m.entries = [("Chat", true, false), ("A program with a rather long name that has to be cut", false, false), ("Sound driver", true, true)]
                .map(|(n, on, everybody)| Entry::example(n, r"C:\Windows\notepad.exe", on, everybody))
                .to_vec();
        }
        "ask-chat" | "ask-long" => {
            m.chat = vec![
                Said::Me("How far is the moon?".into()),
                Said::It("About **384,400 km** on average.\n\n- Closest: 363,300 km\n- Farthest: 405,500 km".into()),
                Said::Me("And how long would it take to walk there, if there were a road and one never had to sleep or eat?".into()),
            ];
            if name == "ask-long" {
                m.chat.push(Said::It("A steady walk is about 5 km an hour, so it takes a while. ".repeat(20)));
                m.chat.push(Said::Wrong("The limit has been reached".into()));
            } else {
                m.asking = Some(Asking::Looking);
            }
        }
        "news-list" => {
            let one = |t: &str, f: &str, ago| rss::Story { title: t.into(), link: "https://news.example/1".into(), from: f.into(), at: now - ago };
            m.news = vec![
                one("A headline that is short", "The Example", 300),
                one("A longer headline about something that has happened, with so many words that it takes two lines and is cut off after them because no more fit here", "Another Paper", 7000),
                one("Rain for the weekend", "Weather Post", 90_000),
            ];
        }
        "terminal" => {
            let mut t = smooth_core::term::Term::new(60, LINES);
            t.write("Windows PowerShell\r\n\r\nPS C:\\Users\\me> dir\r\n\r\n\x1b[32;1mMode   LastWriteTime      Name\x1b[0m\r\n\x1b[44;1mdocs\x1b[0m   \x1b[7mturned\x1b[0m \x1b[4munder\x1b[0m \x1b[33myellow\x1b[0m 日本 ok ┌──┐\r\nPS C:\\Users\\me> echo ".as_bytes());
            m.term = Some(t);
        }
        _ => {}
    }
}
