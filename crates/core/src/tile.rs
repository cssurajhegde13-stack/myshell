//! Windows that share the screen: who gets which part of it.
use crate::config::Layout;
use crate::workspace::Place;

/// How much of the screen the first window may have when there is a main one.
pub const MAIN: (f32, f32) = (0.3, 0.75);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// Places for `n` windows, the first one first. `main` is the share of the main one, where there is one.
pub fn places(kind: Layout, n: usize, area: Place, gap: i32, main: f32) -> Vec<Place> {
    if n == 0 {
        return vec![];
    }
    let [l, t, r, b] = area;
    let (l, t, r, b) = (l + gap, t + gap, r - gap, b - gap);
    // On a screen that stands upright everything is turned by a quarter.
    let turned = b - t > r - l;
    let (w, h) = if turned { (b - t, r - l) } else { (r - l, b - t) };
    let main = main.clamp(MAIN.0, MAIN.1);
    let flat = match kind {
        _ if n == 1 => vec![[0, 0, w, h]],
        Layout::Columns => split(w, n, gap).map(|(a, z)| [a, 0, z, h]).collect(),
        Layout::Main => {
            let x = ((w - gap) as f32 * main).round() as i32;
            let mut v = vec![[0, 0, x, h]];
            v.extend(split(h, n - 1, gap).map(|(a, z)| [x + gap, a, w, z]));
            v
        }
        Layout::Grid => {
            let cols = (n as f32).sqrt().ceil() as usize;
            let rows = n.div_ceil(cols);
            let mut v = vec![];
            for (row, (a, z)) in split(h, rows, gap).enumerate() {
                // The last row fills its width too.
                let here = (n - row * cols).min(cols);
                v.extend(split(w, here, gap).map(|(x, y)| [x, a, y, z]));
            }
            v
        }
        Layout::Spiral => {
            let (mut rest, mut v) = ([0, 0, w, h], vec![]);
            for i in 0..n {
                let [l, t, r, b] = rest;
                let share = if i == 0 { main } else { 0.5 };
                if i + 1 == n {
                    v.push(rest);
                } else if i % 2 == 0 {
                    let x = l + ((r - l - gap) as f32 * share).round() as i32;
                    v.push([l, t, x, b]);
                    rest = [x + gap, t, r, b];
                } else {
                    let y = t + (b - t - gap) / 2;
                    v.push([l, t, r, y]);
                    rest = [l, y + gap, r, b];
                }
            }
            v
        }
    };
    flat.into_iter().map(|[x0, y0, x1, y1]| if turned { [l + y0, t + x0, l + y1, t + x1] } else { [l + x0, t + y0, l + x1, t + y1] }).collect()
}

/// `n` equal parts of a length, with gaps between them and nothing left over at the end.
fn split(len: i32, n: usize, gap: i32) -> impl Iterator<Item = (i32, i32)> {
    let n = n as i32;
    let room = len - gap * (n - 1);
    (0..n).map(move |i| (room * i / n + gap * i, room * (i + 1) / n + gap * i))
}

fn middle(p: &Place) -> (i32, i32) {
    ((p[0] + p[2]) / 2, (p[1] + p[3]) / 2)
}

/// The place next to the `i`th in a direction.
pub fn beside(all: &[Place], i: usize, way: Way) -> Option<usize> {
    let me = all.get(i)?;
    let over = |a0: i32, a1: i32, b0: i32, b1: i32| a1.min(b1) - a0.max(b0);
    all.iter()
        .enumerate()
        .filter(|(k, _)| *k != i)
        .filter_map(|(k, p)| {
            let (far, side) = match way {
                Way::Left => (me[0] - p[2], over(me[1], me[3], p[1], p[3])),
                Way::Right => (p[0] - me[2], over(me[1], me[3], p[1], p[3])),
                Way::Up => (me[1] - p[3], over(me[0], me[2], p[0], p[2])),
                Way::Down => (p[1] - me[3], over(me[0], me[2], p[0], p[2])),
            };
            (far >= 0 && side > 0).then_some((k, far, -side))
        })
        .min_by_key(|x| (x.1, x.2))
        .map(|x| x.0)
}

/// The place a window that was let go of at `now` has been dropped on.
pub fn dropped_on(all: &[Place], now: &Place) -> Option<usize> {
    let (x, y) = middle(now);
    all.iter().position(|p| (p[0]..p[2]).contains(&x) && (p[1]..p[3]).contains(&y))
}

/// The order from before without those that are gone, and with the new ones at the end.
pub fn keep_order(order: &mut Vec<isize>, now: &[isize]) {
    order.retain(|h| now.contains(h));
    let new: Vec<isize> = now.iter().copied().filter(|h| !order.contains(h)).collect();
    order.extend(new);
}

/// Who gets a part of the screen now, in turn. `now` are the windows on it, front to back, and whether each fills all
/// of it because the user wants it so. While such a one is in front nobody is moved, whatever else comes or goes, and it
/// has its turn again when it is small.
pub fn turn(order: &mut Vec<isize>, now: &[(isize, bool)]) -> Option<Vec<isize>> {
    keep_order(order, &now.iter().map(|w| w.0).collect::<Vec<_>>());
    if now.first().is_none_or(|w| w.1) {
        return None;
    }
    Some(order.iter().copied().filter(|h| now.contains(&(*h, false))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: Place = [0, 0, 1920, 1000];

    #[test]
    fn nothing_overlaps_and_all_is_on_the_screen() {
        for area in [SCREEN, [-1080, 40, 0, 1900], [1920, 0, 5360, 1400]] {
            for kind in Layout::ALL {
                for n in 1..=9 {
                    let v = places(*kind, n, area, 8, 0.55);
                    assert_eq!(v.len(), n, "{kind:?}");
                    for (i, p) in v.iter().enumerate() {
                        assert!(p[0] >= area[0] + 8 && p[1] >= area[1] + 8 && p[2] <= area[2] - 8 && p[3] <= area[3] - 8, "{kind:?} {n}: {p:?}");
                        assert!(p[2] - p[0] > 30 && p[3] - p[1] > 30, "{kind:?} {n}: {p:?}");
                        for q in &v[..i] {
                            assert!(p[0] >= q[2] + 8 || q[0] >= p[2] + 8 || p[1] >= q[3] + 8 || q[1] >= p[3] + 8, "{kind:?} {n}: {p:?} {q:?}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn the_main_one_is_on_the_left_and_on_top_of_an_upright_screen() {
        let v = places(Layout::Main, 3, SCREEN, 10, 0.5);
        assert_eq!(v, [[10, 10, 955, 990], [965, 10, 1910, 495], [965, 505, 1910, 990]]);
        let v = places(Layout::Main, 2, [0, 0, 1000, 2000], 0, 0.6);
        assert_eq!(v, [[0, 0, 1000, 1200], [0, 1200, 1000, 2000]]);
    }
    #[test]
    fn neighbours() {
        let v = places(Layout::Main, 3, SCREEN, 10, 0.5);
        assert_eq!((beside(&v, 0, Way::Right), beside(&v, 1, Way::Left), beside(&v, 1, Way::Down), beside(&v, 2, Way::Up)), (Some(1), Some(0), Some(2), Some(1)));
        assert_eq!((beside(&v, 0, Way::Left), beside(&v, 0, Way::Up), beside(&v, 9, Way::Up)), (None, None, None));
    }
    #[test]
    fn where_it_was_dropped() {
        let v = places(Layout::Columns, 3, SCREEN, 0, 0.5);
        assert_eq!(dropped_on(&v, &[1300, 100, 1900, 700]), Some(2));
        assert_eq!(dropped_on(&v, &[3000, 0, 3100, 100]), None);
    }
    #[test]
    fn windows_keep_their_turn() {
        let mut o = vec![1, 2, 3];
        keep_order(&mut o, &[4, 3, 1]);
        assert_eq!(o, [1, 3, 4]);
    }
    #[test]
    fn one_that_fills_the_screen_is_left_alone() {
        let mut o = vec![];
        assert_eq!(turn(&mut o, &[(1, false), (2, false), (3, false)]), Some(vec![1, 2, 3]));
        // The user makes the second one large. Whatever happens then, again and again, nothing moves.
        for _ in 0..3 {
            assert_eq!(turn(&mut o, &[(2, true), (1, false), (3, false)]), None);
            assert_eq!(turn(&mut o, &[(2, true), (9, false), (1, false), (3, false)]), None);
        }
        // Another one comes to the front: those that are not large share the screen.
        assert_eq!(turn(&mut o, &[(3, false), (2, true), (1, false)]), Some(vec![1, 3]));
        // Small again, it is where it was before.
        assert_eq!(turn(&mut o, &[(2, false), (3, false), (1, false)]), Some(vec![1, 2, 3]));
        assert_eq!(turn(&mut o, &[]), None);
    }
    #[test]
    fn without_a_gap_they_touch() {
        for kind in Layout::ALL {
            for n in 1..=9 {
                let v = places(*kind, n, SCREEN, 0, 0.55);
                let filled: i64 = v.iter().map(|p| (p[2] - p[0]) as i64 * (p[3] - p[1]) as i64).sum();
                assert_eq!(filled, 1920 * 1000, "{kind:?} {n}: nothing of the screen is left over");
            }
        }
    }
}
