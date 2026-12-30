//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let mut order = st.cfg.bar.order.clone();
    order.retain(|i| *i != Island::News);
    if let Some(at) = order.iter().position(|i| *i == Island::Pill).filter(|_| st.aside()) {
        order.insert(at + 1, Island::News);
    }
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // Its panel may be open on another screen, with nothing left to tell here.
    items.retain(|i| i.kind != Island::News || i.w > 0.0 || grown.is_some_and(|g| g.0 == Island::News));
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    let slot = st.cfg.bar.slot();
    let sets = st.sets.iter().filter(|s| s.bar).count() as f32 * slot;
    // The search field gives way before anything has to go.
    let all: f32 = items.iter().map(|i| i.w + GAP).sum::<f32>() - GAP + 10.0 + (1 + n) as f32 * slot + sets;
    if let Some(i) = items.iter_mut().find(|i| i.kind == Island::Search) {
        i.w -= (all - (ctx.w - MARGIN * 2.0)).clamp(0.0, bar::FIND - bar::FIND_LEAST).ceil();
    }
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        // Next to them stand the sets that have a button.
        let (least, room) = (10.0 + slot, ctx.w - MARGIN * 2.0 - others - sets);
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, GAP);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if matches!(p.kind, Island::Pill | Island::News) { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ => bar::height(st, p.kind),
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::height(st, Island::Pill).max(if st.apart() { bar::height(st, Island::News) } else { 0.0 }) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// Beside a panel, level with one of its rows and clear of the bar. `row` is as wide as the panel.
/// Where there is no room on either side, over it.
pub fn beside(st: &State, ctx: Ctx, row: Rect, s: (f32, f32)) -> Rect {
    let gap = 10.0;
    let x = if row.right() + gap + s.0 <= ctx.w - MARGIN {
        row.right() + gap
    } else if row.x - gap - s.0 >= MARGIN {
        row.x - gap - s.0
    } else {
        return above(st, ctx, row, s, gap);
    };
    let (top, bottom) = if st.cfg.bar.edge == Edge::Bottom { (MARGIN, ctx.h - STRIP - 4.0) } else { (STRIP + 4.0, ctx.h - MARGIN) };
    rect(x.round(), (row.cy() - s.1 / 2.0).min(bottom - s.1).max(top).round(), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu that opens from a row of another one: level with it, on the side where there is room.
pub fn next_to(ctx: Ctx, row: Rect, s: (f32, f32)) -> Rect {
    // Beyond the edge of the menu the row is in.
    let gap = 12.0;
    let right = row.right() + gap;
    let x = if right + s.0 <= ctx.w - MARGIN { right } else { row.x - gap - s.0 };
    rect(x.max(MARGIN).round(), (row.y - 7.0).clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)).round(), s.0, s.1)
}
/// With its middle there, as far as there is room.
pub fn around(ctx: Ctx, p: Rect, s: (f32, f32)) -> Rect {
    let along = |at: f32, size: f32, all: f32| (at - size / 2.0).min(all - size - MARGIN).max(MARGIN).round();
    rect(along(p.cx(), s.0, ctx.w), along(p.cy(), s.1, ctx.h), s.0, s.1)
}
/// Out of the way, above the end of the bar.
pub fn corner(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let gap = 10.0 + MARGIN + bar::PILL_H;
    rect(ctx.w - s.0 - MARGIN, if st.cfg.bar.edge == Edge::Bottom { ctx.h - gap - s.1 } else { gap }, s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn a_menu_opens_where_there_is_room_for_it() {
        let ctx = screen(1000.0, 800.0).0;
        let s = (200.0, 300.0);
        let r = next_to(ctx, rect(100.0, 100.0, 220.0, 36.0), s);
        assert_eq!((r.x, r.y), (332.0, 93.0));
        let r = next_to(ctx, rect(700.0, 700.0, 220.0, 36.0), s);
        assert_eq!(r.right(), 688.0);
        assert!(r.bottom() <= 800.0);
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn what_is_beside_a_panel_does_not_cover_it() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0)] {
            let (ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                // In the middle, and at either side.
                for x in [(w - 456.0) / 2.0, MARGIN, w - 456.0 - MARGIN] {
                    for (y, tall) in [(h - 80.0, 120.0), (300.0, 120.0), (MARGIN, 600.0), (h - 80.0, 600.0)] {
                        let row = rect(x, y, 456.0, 62.0);
                        let r = beside(&st, ctx, row, (420.0, tall));
                        assert!(r.x >= row.right() || r.right() <= row.x, "{r:?} covers {row:?}");
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        assert!(if edge == Edge::Bottom { r.bottom() < h - STRIP } else { r.y > STRIP });
                    }
                }
            }
            // No room on either side.
            let r = beside(&st, ctx, rect(100.0, 300.0, w - 200.0, 62.0), (420.0, 120.0));
            assert!(r.x >= MARGIN && r.right() <= w - MARGIN);
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn a_message_stands_next_to_the_pill_and_covers_nothing() {
        use crate::state::{Kept, To, Toast};
        use std::time::{Duration, Instant};
        let sh = shared();
        for w in [1100.0, 1366.0, 1920.0, 2560.0] {
            let (mut ctx, mut st) = screen(w, 900.0);
            let mut at = |st: &State, grown| islands(st, &sh, &mut ctx, grown);
            let place = |v: &[(Island, Rect)], i| v.iter().find(|p| p.0 == i).map(|p| p.1);
            st.cfg.alerts.icons = false;
            st.desk.watch.since = Some(Instant::now());
            let alone = at(&st, None);
            assert!(place(&alone, Island::News).is_none());
            let note = smooth_platform::notify::Note {
                id: 5,
                app: "Chat".into(),
                aumid: "chat".into(),
                title: "Olek".into(),
                body: "Hello! ".repeat(20),
                earlier: vec![],
                unread: 3,
                at: 0,
                face: None,
                link: None,
                reply: None,
            };
            let toast = Toast { note: note.clone(), until: Instant::now() + Duration::from_secs(60), to: To::Sender, full: String::new() };
            st.notes = vec![note];
            // Only how many wait.
            let few = place(&at(&st, None), Island::News).unwrap();
            st.kept = Some(Kept { toast: toast.clone() });
            let stays = place(&at(&st, None), Island::News).unwrap();
            assert!(few.w < 90.0 && stays.w > few.w && stays.h == bar::PILL_H);
            // As an icon it is small, but a new one can be read for a while.
            st.cfg.alerts.icons = true;
            let small = place(&at(&st, None), Island::News).unwrap();
            assert!(small.w < 76.0 && small.h == bar::PILL_H, "{small:?}");
            st.toast = Some(toast.clone());
            let new = place(&at(&st, None), Island::News).unwrap();
            assert!(new.w > 200.0 && new.h > bar::PILL_H, "{new:?}");
            st.cfg.alerts.icons = false;
            st.toast = Some(toast);
            let v = at(&st, None);
            let (pill, news) = (place(&v, Island::Pill).unwrap(), place(&v, Island::News).unwrap());
            assert_eq!((pill.w, pill.h), place(&alone, Island::Pill).map(|r| (r.w, r.h)).unwrap());
            assert!(news.x == pill.right() + GAP && news.h > pill.h && news.bottom() == pill.bottom());
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            assert!(v[0].1.x >= MARGIN && v[v.len() - 1].1.right() <= w - MARGIN && v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 1.0));
            // An answer is written there too.
            st.beside = true;
            assert_eq!(crate::overlay::panel_owner(&st, &crate::state::What::Reply), Some(Island::News));
            let v = at(&st, Some((Island::News, (456.0, 300.0))));
            assert_eq!((place(&v, Island::News).unwrap().w, place(&v, Island::Pill).map(|p| p.w)), (456.0, Some(pill.w)));
        }
    }
    #[test]
    fn the_search_field_shrinks_before_anything_goes() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Search, Island::Pill, Island::Apps, Island::Status];
        let at = |w: f32| {
            let v = islands(&st, &sh, &mut screen(w, 1080.0).0, None);
            let field = v.iter().find(|i| i.0 == Island::Search).map(|i| i.1.w);
            (v.len(), field, v[v.len() - 1].1.right() - v[0].1.x + 2.0 * MARGIN)
        };
        let (all, wide, full) = at(4000.0);
        assert_eq!(all, 7);
        let (n, field, _) = at(full - 50.0);
        assert_eq!(n, 7);
        assert!((wide.unwrap() - field.unwrap() - 50.0).abs() <= 1.5, "{wide:?} {field:?}");
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
