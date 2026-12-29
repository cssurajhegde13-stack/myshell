//! The calculator, the clock and the calendar behind Win+Alt.
use crate::desk;
use crate::state::*;
use crate::ui::*;
use smooth_core::alarm;
use smooth_core::config::Tool;
use smooth_core::date::{clock, countdown, minutes, Date};
use smooth_core::i18n::{long_date, month_year, tr, weekday_short};
use smooth_core::store::{money, month_cost};
use smooth_core::{rect, Rect};

// The calculator.

const KEYS: [&str; 5] = ["C(%÷", "789×", "456-", "123+", "0.<="];

pub fn calculator(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut h = super::tools::head(ui, a, Tool::Calculator);
    if !st.desk.tape.is_empty() {
        h.cut_right(4.0);
        ui.icon_button(h.cut_right(30.0), g::DELETE, "Clear the tape", Act::Do(Do::CalcClear));
    }
    let mut keys = a.cut_bottom(5.0 * 48.0 - 6.0);
    a.cut_bottom(12.0);
    let field = a.cut_bottom(48.0);
    ui.field(field, Field::Calc, "0", None, 20.0);
    // What it comes to, while it is being typed.
    let comma = smooth_platform::util::decimal_comma();
    if let Some((s, about)) = crate::more::answer(st, st.draft(Field::Calc)) {
        if !about.is_empty() {
            let mut h = h;
            ui.right(&about, h.cut_right(260.0), 11.5, 400, c.faint);
        }
        let s = format!("= {s}");
        let w = ui.p.measure(&s, 14.0, 600) + 20.0;
        let long = ui.p.measure(st.draft(Field::Calc), 20.0, 400);
        if long + w + 30.0 < field.w {
            ui.right(&s, field.inset(14.0, 0.0), 14.0, 600, c.accent);
        }
    }
    a.cut_bottom(8.0);
    for line in KEYS {
        let cells = keys.cut_top(42.0).columns(4, 6.0);
        keys.cut_top(6.0);
        for (k, r) in line.chars().zip(cells) {
            let digit = k.is_ascii_digit() || k == '.';
            let (label, kind) = match k {
                '(' => ("( )".to_string(), Kind::Normal),
                '-' => ("−".into(), Kind::Normal),
                '.' if comma => (",".into(), Kind::Normal),
                '=' => ("=".into(), Kind::Primary),
                k => (k.to_string(), Kind::Normal),
            };
            let act = Act::Do(Do::Calc(if k == '.' && comma { ',' } else { k }));
            if k == '<' {
                ui.button(r, Some(g::ERASE), "", kind, act).label = "Take back".into();
                continue;
            }
            if digit {
                ui.p.fill(r, 14.0, c.card);
                ui.center(&label, r, 16.0, 600, c.text);
                ui.spot(r, &label, 14.0, act);
            } else {
                ui.button(r, None, &label, kind, act);
            }
        }
    }
    if st.desk.tape.is_empty() {
        return ui.empty(*a, g::CALC, "Type or click", "15% of 80,  5 km to miles,  100 usd to inr");
    }
    ui.out.body = Some((*a, st.desk.tape.len() as f32 * TAPE));
}
const TAPE: f32 = 32.0;
pub fn tape(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    // The latest is on top, where it is seen without scrolling.
    for (what, is) in st.desk.tape.iter().rev() {
        let mut r = a.cut_top(TAPE);
        ui.spot(r.inset(0.0, 1.0), &format!("{what} = {is}"), 9.0, Act::Do(Do::CalcUse(is.clone()))).tip = Some("Go on with this one".into());
        ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::COPY, tr("Copy"), Act::Copy(is.clone()));
        r = r.inset(8.0, 0.0);
        let w = (ui.p.measure(is, 14.0, 600) + 6.0).min(r.w * 0.6);
        ui.right(is, r.cut_right(w), 14.0, 600, c.text);
        r.cut_right(8.0);
        ui.text(what, r, 12.5, 400, c.dim);
    }
}

// The clock.

const ALARM: f32 = 92.0;

pub fn clock_height(st: &State) -> f32 {
    let ring = if st.desk.ringing.is_some() || st.desk.snooze.is_some() { 62.0 } else { 0.0 };
    let laps = st.desk.watch.laps.len().min(3) as f32 * 22.0;
    // Below the alarms are other places and what focus time puts away.
    let list = st.desk.alarms.len() as f32 * (ALARM + 6.0) + 340.0;
    ring + 52.0 + 10.0 + 52.0 + laps + 14.0 + 38.0 + 10.0 + list
}
pub fn clock_panel(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    super::tools::head(ui, a, Tool::Clock);
    let name = |t: &str| if t.is_empty() { "Alarm".to_string() } else { t.to_string() };
    if let Some((t, title)) = &st.desk.ringing {
        let r = a.cut_top(52.0);
        a.cut_top(10.0);
        ui.p.fill(r, 16.0, c.accent);
        let mut q = r.inset(14.0, 9.0);
        let b = q.cut_right(70.0);
        ui.p.fill(b, 12.0, c.on_accent.alpha(0.18));
        ui.center("Stop", b, 13.0, 600, c.on_accent);
        ui.spot(b, "Stop", 12.0, Act::Do(Do::AlarmStop(false)));
        q.cut_right(6.0);
        let b = q.cut_right(110.0);
        ui.p.fill(b, 12.0, c.on_accent.alpha(0.18));
        ui.center("5 more minutes", b, 12.5, 600, c.on_accent);
        ui.spot(b, "5 more minutes", 12.0, Act::Do(Do::AlarmStop(true)));
        ui.text(&format!("{}  {}", clock(minutes(*t), st.h24()), name(title)), q, 14.0, 600, c.on_accent);
    } else if let Some((t, title)) = &st.desk.snooze {
        let r = a.cut_top(52.0);
        a.cut_top(10.0);
        ui.card(r);
        ui.text(&format!("{} rings again at {}", name(title), clock(minutes(*t), st.h24())), r.inset(14.0, 0.0), 13.0, 400, c.text);
    }
    super::home::timer(ui, a.cut_top(52.0));
    a.cut_top(10.0);
    // The stopwatch.
    let w = &st.desk.watch;
    let laps = w.laps.len().min(3);
    let card = a.cut_top(52.0 + laps as f32 * 22.0);
    ui.card(card);
    let mut inner = card;
    let mut r = inner.cut_top(52.0).inset(10.0, 9.0);
    ui.p.icon(g::CLOCK, r.cut_left(34.0), 16.0, c.dim);
    let (t, runs) = (w.time(), w.since.is_some());
    let label = if runs { "Stop" } else { "Start" };
    ui.button(r.cut_right(78.0), None, label, if runs { Kind::Normal } else { Kind::Primary }, Act::Do(Do::Watch));
    if !t.is_zero() {
        r.cut_right(6.0);
        ui.button(r.cut_right(70.0), None, if runs { "Lap" } else { "Reset" }, Kind::Normal, Act::Do(Do::WatchLap));
    }
    let exact = |t: std::time::Duration| format!("{}.{:02}", countdown(t.as_secs() as i64), t.subsec_millis() / 10);
    if t.is_zero() {
        ui.text("Stopwatch", r, 13.0, 400, c.dim);
    } else {
        ui.text(&if runs { countdown(t.as_secs() as i64) } else { exact(t) }, r, 20.0, 600, c.text);
    }
    for (i, l) in w.laps.iter().enumerate().rev().take(3) {
        let r = inner.cut_top(22.0).inset(14.0, 0.0);
        let before = if i > 0 { w.laps[i - 1] } else { Default::default() };
        ui.text(&format!("Lap {}", i + 1), r, 12.0, 400, c.dim);
        ui.center(&exact(*l - before), r, 12.0, 600, c.text);
        ui.right(&exact(*l), r, 12.0, 400, c.dim);
    }
    a.cut_top(14.0);
    ui.field(a.cut_top(38.0), Field::Alarm, "New alarm: 7:30 wake up weekdays", Some(g::BELL), 13.5);
    a.cut_top(10.0);
    let long = st.desk.alarms.len() as f32 * (ALARM + 6.0) + super::more::clock_more_height(ui, a.w);
    ui.out.body = Some((*a, long));
}
pub fn alarms(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (i, x) in st.desk.alarms.iter().enumerate() {
        let r = a.cut_top(ALARM);
        a.cut_top(6.0);
        ui.card(r);
        let mut q = r.inset(14.0, 0.0);
        let mut top = q.cut_top(54.0);
        let time = clock(x.at, st.h24());
        ui.toggle(top.cut_right(54.0).inset(-6.0, 8.0), 6.0, 12.0, x.on, &time, Act::Do(Do::AlarmOn(i)));
        ui.icon_button(top.cut_right(38.0).center(28.0, 28.0), g::DELETE, tr("Delete"), Act::Do(Do::AlarmDelete(i)));
        let w = ui.p.measure(&time, 22.0, 600) + 14.0;
        ui.text(&time, top.cut_left(w), 22.0, 600, if x.on { c.text } else { c.faint });
        let until = desk::until(x, st.now);
        if x.title.is_empty() {
            ui.text(&until, top, 12.5, 400, c.dim);
        } else {
            ui.text(&x.title, rect(top.x, top.y + 9.0, top.w, 19.0), 13.0, 600, c.text);
            ui.text(&until, rect(top.x, top.y + 28.0, top.w, 17.0), 12.0, 400, c.dim);
        }
        for (d, r) in q.cut_top(28.0).columns(7, 6.0).into_iter().enumerate() {
            let on = x.days >> d & 1 == 1;
            ui.p.fill(r, 10.0, if on { c.accent } else { c.track });
            let name = weekday_short(d).trim_end_matches('.');
            ui.center(name, r, 11.5, 600, if on { c.on_accent } else { c.dim });
            ui.spot(r, name, 10.0, Act::Do(Do::AlarmDay(i, d))).role = Role::Toggle(on);
        }
    }
    super::more::clock_more(ui, &mut a);
}

// The calendar.

const DAY: f32 = 36.0;

fn costs(st: &State) -> String {
    month_cost(&st.own, st.day).iter().map(|(s, v)| money(s, *v)).collect::<Vec<_>>().join(" + ")
}
pub fn calendar_height(st: &State) -> f32 {
    let bills = if costs(st).is_empty() { 0.0 } else { 42.0 };
    let list = st.agenda(st.day).len().clamp(1, 3) as f32 * ENTRY;
    22.0 + 6.0 * DAY + 10.0 + bills + 24.0 + 20.0 + 8.0 + list + 10.0 + 38.0 + 20.0
}
pub fn calendar(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    // The month is the title: that it is a calendar can be seen.
    let mut h = a.cut_top(30.0);
    a.cut_top(14.0);
    ui.icon_button(h.cut_right(30.0), g::RIGHT, tr("Later"), Act::Day(st.day.add_months(1)));
    ui.icon_button(h.cut_right(30.0), g::LEFT, tr("Earlier"), Act::Day(st.day.add_months(-1)));
    if st.day != today {
        ui.button(h.cut_right(68.0).inset(2.0, 1.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    ui.text(&month_year(st.day), h, 15.0, 600, c.text);
    let first = Date::new(st.day.y, st.day.m, 1).week_start(st.cfg.general.week_starts_monday);
    for (i, r) in a.cut_top(22.0).columns(7, 0.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..6 {
        for (i, r) in a.cut_top(DAY).columns(7, 0.0).into_iter().enumerate() {
            let d = first.add(week * 7 + i as i64);
            let on = d == st.day;
            let q = r.center(40.0, DAY - 2.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            let n = st.agenda(d).len().min(3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(10.0);
    let costs = costs(st);
    if !costs.is_empty() {
        let r = a.cut_top(34.0);
        a.cut_top(8.0);
        ui.card(r);
        ui.text("Bills this month", r.inset(12.0, 0.0), 12.5, 400, c.dim);
        ui.right(&costs, r.inset(12.0, 0.0), 13.0, 600, c.text);
    }
    // The day.
    ui.text(&smooth_core::i18n::capital(&long_date(st.day)), a.cut_top(24.0), 15.0, 600, c.text);
    let list = st.agenda(st.day);
    let line = a.cut_top(20.0);
    // Something without an end takes an hour.
    let busy: Vec<(i64, i64)> = list.iter().filter(|e| e.1 - e.0 < 86400 && minutes(e.0) != 0).map(|e| (e.0, if e.1 > e.0 { e.1 } else { e.0 + 3600 })).collect();
    if !busy.is_empty() {
        let from = if st.day == today { st.now.max(st.day.at(9 * 60)) } else { st.day.at(9 * 60) };
        let free = alarm::free(&busy, from, st.day.at(18 * 60), 30 * 60);
        let s = if free.is_empty() { "No free time until 18:00".to_string() } else { format!("Free: {}", free.iter().map(|f| alarm::hours(*f, st.h24())).collect::<Vec<_>>().join(", ")) };
        ui.text(&s, line, 12.0, 400, c.dim);
    }
    a.cut_top(8.0);
    ui.text("Also: rent ₹12000 every month", a.cut_bottom(20.0).inset(6.0, 0.0), 11.5, 400, c.faint);
    ui.field(a.cut_bottom(38.0), Field::Agenda, "Add: lunch 13:00", Some(g::ADD), 13.0);
    a.cut_bottom(10.0);
    if list.is_empty() {
        return ui.empty(*a, g::CALENDAR, tr("Nothing planned"), "");
    }
    ui.out.body = Some((*a, list.len() as f32 * ENTRY));
}
const ENTRY: f32 = 52.0;
pub fn day(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (start, end, title, place, own) in st.agenda(st.day) {
        let mut r = a.cut_top(ENTRY).inset(0.0, 2.0);
        ui.p.fill(r, 12.0, c.card);
        let all_day = end - start >= 86400 || minutes(start) == 0;
        ui.p.fill(rect(r.x + 7.0, r.y + 10.0, 3.0, r.h - 20.0), 1.5, c.accent);
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            let again = st.own.get(k).is_some_and(|e| e.every != Default::default());
            let s = ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(k));
            if again {
                s.tip = Some("Delete it for every day".into());
            }
        }
        if let Some(l) = st.join(start, &title) {
            r.cut_right(8.0);
            ui.button(r.cut_right(58.0).center(58.0, 30.0), None, "Join", Kind::Primary, Act::Url(l.clone())).tip = Some(smooth_core::meet::name(&l).into());
            r.cut_right(8.0);
        }
        if place.is_empty() {
            ui.text(&title, r, 13.0, 400, c.text);
        } else {
            ui.text(&title, rect(r.x, r.y + 6.0, r.w, 19.0), 13.0, 600, c.text);
            ui.text(&place, rect(r.x, r.y + 25.0, r.w, 17.0), 12.0, 400, c.dim);
        }
    }
}
