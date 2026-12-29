//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Switch;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

/// How the windows are laid out in one of the other styles: how large it all is, and for each window that
/// can be seen its number, its place, and whether it shows its picture.
fn row(style: Switch, n: usize, on: usize, ctx: Ctx) -> ((f32, f32), Vec<(usize, Rect)>) {
    match style {
        Switch::Ribbon => {
            let w = 236.0;
            let fit = (((ctx.w * 0.9 - 2.0 * PAD) / w) as usize).clamp(1, n);
            // The chosen one stays in the middle until there is no more at the end.
            let from = on.saturating_sub(fit / 2).min(n - fit);
            let h = w / 1.6 + HEAD;
            ((fit as f32 * w, h), (from..from + fit).map(|i| (i, rect((i - from) as f32 * w, 0.0, w, h))).collect())
        }
        Switch::Icons => {
            let w = 92.0;
            let fit = (((ctx.w * 0.9 - 2.0 * PAD) / w) as usize).clamp(1, n);
            let from = on.saturating_sub(fit / 2).min(n - fit);
            ((fit as f32 * w, w + 30.0), (from..from + fit).map(|i| (i, rect((i - from) as f32 * w, 0.0, w, w))).collect())
        }
        // Names below each other; the chosen one is shown beside them.
        _ => {
            let fit = (((ctx.h * 0.7) / LINE) as usize).clamp(1, n);
            let from = on.saturating_sub(fit / 2).min(n - fit);
            ((NAMES + 16.0 + BESIDE, (fit as f32 * LINE).max(BESIDE / 1.6)), (from..from + fit).map(|i| (i, rect(0.0, (i - from) as f32 * LINE, NAMES, LINE))).collect())
        }
    }
}
const LINE: f32 = 40.0;

/// The deck: a card in front and up to three behind it on both sides, each a little smaller and darker, and less
/// and less of it is seen. Below it are a name and dots. `deck.rs` moves it.
pub const CARD: (f32, f32) = (368.0, 230.0);
/// Where a card infinitely far away would be, and how much of the way there is left after each one.
pub const SPREAD: f32 = 372.0;
pub const NARROW: f32 = 0.39;
pub const SIDE: f32 = 0.36;
pub const DARK: f32 = 0.66;
/// More windows than this get no dots.
pub const FEW: usize = 40;
const DECK: (f32, f32) = (880.0, 300.0);
/// The first place at the side where a card cannot be seen any more.
pub fn far() -> f32 {
    4.0
}
/// How far a card is from the middle that is `d` places from the one in front, and how large it is.
pub fn near(d: f32) -> (f32, f32) {
    let a = d.abs();
    let s = 1.0 / (1.0 + SIDE * a);
    (d.signum() * SPREAD * (1.0 - NARROW.powf(a)), s)
}
pub fn is_deck(st: &State, w: &What) -> bool {
    *w == What::Switcher && st.cfg.tools.switcher == Switch::Carousel
}
/// Only where to click: the pictures are not on glass.
fn deck(ui: &mut Ui) {
    let (n, on) = (ui.st.switch.len(), ui.st.selected);
    // What is painted later lies above.
    for d in (0..far() as usize).rev() {
        for i in [on.checked_sub(d), (d > 0).then_some(on + d)].into_iter().flatten().filter(|i| *i < n) {
            let (x, s) = near(i as f32 - on as f32);
            let (w, h) = (CARD.0 * s, CARD.1 * s);
            choice(ui, i, rect(DECK.0 / 2.0 + x - w / 2.0, (CARD.1 - h) / 2.0, w, h), 18.0 * s);
        }
    }
}
const NAMES: f32 = 330.0;
const BESIDE: f32 = 520.0;
/// The desktop of the map, and the row below it for windows that are put away.
const MAP: f32 = 760.0;
const AWAY: f32 = 54.0;

/// The part of the desktop that the windows are on: left, top, right, bottom.
fn desktop(st: &State) -> [i32; 4] {
    let mut all = st.switch.iter().filter(|h| !st.wins.iter().any(|w| w.hwnd == **h && w.minimized)).filter_map(|h| st.stands.get(h));
    let first = all.next().copied().unwrap_or([0, 0, 1600, 900]);
    all.fold(first, |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}
fn map_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let [l, t, r, b] = desktop(st);
    let shape = (b - t).max(1) as f32 / (r - l).max(1) as f32;
    let w = MAP.min(ctx.w * 0.8).min(ctx.h * 0.6 / shape);
    let away = st.wins.iter().any(|w| w.minimized && st.switch.contains(&w.hwnd));
    (w.max(300.0), (w * shape).max(120.0) + if away { AWAY } else { 0.0 })
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if is_deck(st, &What::Switcher) {
        return DECK;
    }
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let around = |(w, h): (f32, f32)| (w + 2.0 * PAD, h + 2.0 * PAD + filter);
    match st.cfg.tools.switcher {
        Switch::Grid => {}
        Switch::Map => return around(map_size(st, ctx)),
        s => return around(row(s, n, st.selected.min(n - 1), ctx).0),
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    if is_deck(ui.st, &What::Switcher) {
        return deck(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    match st.cfg.tools.switcher {
        Switch::Grid => {}
        Switch::Map => return map(ui, a),
        s => {
            let (_, v) = row(s, st.switch.len(), st.selected.min(st.switch.len() - 1), ui.ctx);
            for (i, r) in v {
                let r = r.offset(a.x, a.y);
                match s {
                    Switch::Icons => icon(ui, a, i, r),
                    Switch::List => line(ui, a, i, r),
                    _ => tile(ui, i, r.inset(4.0, 4.0)),
                }
            }
            return;
        }
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    for i in 0..st.switch.len() {
        let (x, y) = cell(i, st.switch.len(), cols);
        tile(ui, i, rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0));
    }
}

/// The app of a window in the list, and its title.
fn who(st: &State, i: usize) -> Option<(isize, String, String, bool)> {
    let hwnd = *st.switch.get(i)?;
    let win = st.wins.iter().find(|x| x.hwnd == hwnd)?;
    Some((hwnd, st.owner.get(&hwnd).cloned().unwrap_or_default(), win.title.clone(), win.minimized))
}
fn choice(ui: &mut Ui, i: usize, r: Rect, radius: f32) -> bool {
    let Some((hwnd, _, title, _)) = who(ui.st, i) else { return false };
    let on = i == ui.st.selected;
    if on {
        ui.out.ring = Some((r, radius));
    }
    let s = ui.spot(r, &title, radius, Act::Window(hwnd));
    s.role = Role::Radio(on);
    s.glow = None;
    on
}
fn picture(ui: &mut Ui, i: usize, shot: Rect) {
    let Some((hwnd, id, _, minimized)) = who(ui.st, i) else { return };
    ui.p.fill(shot, 11.0, ui.c.card);
    if minimized {
        // The window manager keeps the last picture of it, which covers this. One that was never open has none.
        ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
    }
    ui.out.thumbs.push((hwnd, shot));
}
/// Its name, and its picture below.
fn tile(ui: &mut Ui, i: usize, r: Rect) {
    let c = ui.c;
    let Some((_, id, title, _)) = who(ui.st, i) else { return };
    let on = choice(ui, i, r, 16.0);
    let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
    ui.picture(&IconRef::App(id), t.cut_left(18.0).center(17.0, 17.0));
    t.cut_left(7.0);
    if i < 9 {
        ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
    }
    ui.text(&title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    picture(ui, i, rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0));
}
/// Large icons in a row, and the title of the chosen one below.
fn icon(ui: &mut Ui, a: Rect, i: usize, r: Rect) {
    let Some((_, id, title, _)) = who(ui.st, i) else { return };
    let on = choice(ui, i, r.inset(3.0, 3.0), 18.0);
    ui.picture(&IconRef::App(id), r.center(56.0, 56.0));
    if on {
        ui.center(&title, rect(a.x, a.bottom() - 26.0, a.w, 24.0), 13.0, 600, ui.c.text);
    }
}
fn line(ui: &mut Ui, a: Rect, i: usize, r: Rect) {
    let c = ui.c;
    let Some((_, id, title, _)) = who(ui.st, i) else { return };
    let on = choice(ui, i, r.inset(0.0, 2.0), 12.0);
    let mut t = r.inset(10.0, 0.0);
    ui.picture(&IconRef::App(id), t.cut_left(22.0).center(21.0, 21.0));
    t.cut_left(10.0);
    if i < 9 {
        ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
    }
    ui.text(&title, t, 13.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    if on {
        picture(ui, i, rect(a.right() - BESIDE, a.y, BESIDE, BESIDE / 1.6));
    }
}
/// The desktop from above: every window where it stands, the chosen one with its picture.
fn map(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let hidden: Vec<bool> = (0..st.switch.len()).map(|i| who(st, i).is_none_or(|w| w.3)).collect();
    let mut away = if hidden.contains(&true) { a.cut_bottom(AWAY) } else { rect(a.x, a.bottom(), a.w, 0.0) };
    let [l, t, r, b] = desktop(st);
    let k = (a.w / (r - l).max(1) as f32).min(a.h / (b - t).max(1) as f32);
    let area = a.center((r - l) as f32 * k, (b - t) as f32 * k);
    ui.p.fill(a, 14.0, c.well);
    // Spots keep the order of the list. What is painted later lies above, so the chosen one comes last.
    let places: Vec<Rect> = (0..st.switch.len())
        .map(|i| {
            if hidden[i] {
                let r = away.cut_left(46.0);
                return rect(r.x, r.y + 10.0, 40.0, 40.0);
            }
            let p = st.stands.get(&st.switch[i]).copied().unwrap_or([l, t, r, b]);
            rect(area.x + (p[0] - l) as f32 * k, area.y + (p[1] - t) as f32 * k, (p[2] - p[0]) as f32 * k, (p[3] - p[1]) as f32 * k).inset(3.0, 3.0)
        })
        .collect();
    let mut order: Vec<usize> = (0..places.len()).rev().filter(|i| *i != st.selected).collect();
    order.push(st.selected);
    // Where several have the same place, their icons still stand beside each other.
    let mut taken: Vec<(f32, f32)> = vec![];
    for &i in &order {
        let (Some((_, id, title, _)), Some(r)) = (who(st, i), places.get(i).copied()) else { continue };
        if hidden[i] {
            ui.p.fill(r, 12.0, c.card);
            ui.picture(&IconRef::App(id), r.center(26.0, 26.0));
            continue;
        }
        if i == st.selected {
            ui.p.fill(r, 10.0, c.raised);
            picture(ui, i, r);
            let w = (ui.p.measure(&title, 12.5, 600) + 54.0).min(area.w - 20.0);
            let mut tag = rect(r.cx() - w / 2.0, r.bottom() - 40.0, w, 30.0);
            tag.x = tag.x.clamp(area.x + 6.0, (area.right() - w - 6.0).max(area.x + 6.0));
            taken.push((tag.cx(), tag.cy()));
            continue;
        }
        ui.p.stroke(r, 10.0, 1.0, c.line);
        let mut at = (r.x + 24.0, r.y + 24.0);
        while taken.iter().any(|t| (t.0 - at.0).abs() < 34.0 && (t.1 - at.1).abs() < 34.0) {
            at.0 += 36.0;
        }
        taken.push(at);
        ui.picture(&IconRef::App(id), rect(at.0 - 14.0, at.1 - 14.0, 28.0, 28.0));
    }
    for (i, r) in places.into_iter().enumerate() {
        choice(ui, i, r, if hidden[i] { 12.0 } else { 10.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn gfx() -> std::rc::Rc<smooth_compose::Gfx> {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread, as long as the thread lives.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        std::mem::forget(unsafe { CreateDispatcherQueueController(queue) }.unwrap());
        smooth_compose::Gfx::new().unwrap()
    }
    #[test]
    fn minimized_windows_have_a_picture_too() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (hwnd, minimized) in [(1, false), (2, true)] {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.switch.push(hwnd);
        }
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut shown = vec![];
        gfx()
            .offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, &st, ctx);
                    draw(&mut ui);
                    shown = ui.out.thumbs.iter().map(|t| t.0).collect();
                })
            })
            .unwrap();
        assert_eq!(shown, [1, 2]);
    }

    #[test]
    fn a_click_meets_the_card_that_is_seen() {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.cfg.tools.switcher = Switch::Carousel;
        for hwnd in 1..=9 {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 0 });
            st.switch.push(hwnd);
        }
        st.selected = 4;
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut spots = vec![];
        gfx()
            .offscreen(w as u32, h as u32, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                spots = std::mem::take(&mut ui.out.spots);
            })
            .unwrap();
        let at = |x: f32| spots.iter().rev().find(|s| s.r.contains(x, CARD.1 / 2.0)).and_then(|s| if let Act::Window(h) = s.act { Some(h) } else { None });
        // In front, right beside it, and the narrow edges of those behind.
        assert_eq!(at(w / 2.0), Some(5));
        assert_eq!(at(w / 2.0 + 200.0), Some(6));
        assert_eq!(at(w / 2.0 - 200.0), Some(4));
        assert_eq!(at(w / 2.0 + 400.0), Some(7));
        assert_eq!(at(w / 2.0 - 430.0), Some(2));
        assert!(spots.iter().all(|s| s.r.x >= 0.0 && s.r.right() <= w));
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
