//! How a page comes in: not all at once, but one part after another, beginning at the edge the panel grows from.
//! Which parts there are is found out from what was painted, so that no view has to say it.
use smooth_shapes::{rect, Rect};

/// Where the first part comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
}

/// More than these cannot be told apart, and each of them costs something.
const MOST: usize = 44;
/// How far the wave gets in a millisecond, in units of the interface.
const PACE: f32 = 4.3;
/// It never takes longer than this from one end to the other, in milliseconds.
const SPREAD: f32 = 150.0;
/// What is on the right comes a little later than what is on the left.
const ACROSS: f32 = 14.0;

fn both(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}
/// The room between two, across and down. Below zero they overlap.
fn room(a: Rect, b: Rect) -> (f32, f32) {
    (a.x.max(b.x) - a.right().min(b.right()), a.y.max(b.y) - a.bottom().min(b.bottom()))
}
/// Whether two belong together: things on top of each other, and lines of text below each other.
fn together(a: Rect, b: Rect, near: f32) -> bool {
    let (x, y) = room(a, b);
    let small = |r: Rect| r.h < 30.0 * near;
    let (across, down) = if small(a) && small(b) { (15.0, 8.0) } else { (6.0, 5.0) };
    x < across * near && y < down * near
}
fn join(mut all: Vec<Rect>, near: f32) -> Vec<Rect> {
    // Those before `i` have nothing to do with each other. One that grows may reach any of them.
    let mut i = 0;
    while i < all.len() {
        match (0..all.len()).find(|j| *j != i && together(all[i], all[*j], near)) {
            Some(j) => {
                let b = all.remove(j);
                i -= (j < i) as usize;
                all[i] = both(all[i], b);
            }
            None => i += 1,
        }
    }
    all
}

/// The parts of a page on which something was painted at `marks`. No two of them overlap, and together they cover all of
/// it. `k` is the size of a unit. Nothing if the page is one picture, which can only come in as a whole.
pub fn parts(marks: &[Rect], page: Rect, k: f32) -> Vec<Rect> {
    let marks: Vec<Rect> = marks.iter().copied().filter(|m| m.w > 0.0 && m.h > 0.0).collect();
    if marks.iter().any(|m| m.w * m.h > page.w * page.h * 0.9) {
        return vec![];
    }
    let mut near = k;
    let mut all = join(marks, near);
    while all.len() > MOST {
        near *= 1.5;
        all = join(all, near);
    }
    // Soft edges reach a little further than what was asked for.
    let (r, b) = (page.right(), page.bottom());
    let mut all: Vec<Rect> = all
        .into_iter()
        .map(|a| {
            let (x, y) = ((a.x - k).floor().max(page.x), (a.y - k).floor().max(page.y));
            rect(x, y, (a.right() + k).ceil().min(r) - x, (a.bottom() + k).ceil().min(b) - y)
        })
        .filter(|a| a.w > 0.0 && a.h > 0.0)
        .collect();
    all.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    all
}

/// How many milliseconds after the first one a part sets out. All in units of the interface.
pub fn cue(part: Rect, page: Rect, from: Side) -> f32 {
    let far = match from {
        Side::Top => part.y - page.y,
        Side::Bottom => page.bottom() - part.bottom(),
    };
    let pace = PACE.max(page.h / SPREAD);
    (far / pace).clamp(0.0, SPREAD) + (part.cx() - page.x) / page.w.max(1.0) * ACROSS
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAGE: Rect = Rect { x: 0.0, y: 0.0, w: 400.0, h: 600.0 };

    #[test]
    fn a_card_and_what_is_on_it_are_one_part() {
        let card = rect(20.0, 100.0, 360.0, 60.0);
        let marks = [card, rect(30.0, 110.0, 20.0, 20.0), rect(60.0, 110.0, 90.0, 16.0), rect(20.0, 170.0, 175.0, 60.0), rect(205.0, 170.0, 175.0, 60.0)];
        let p = parts(&marks, PAGE, 1.0);
        assert_eq!(p.len(), 3, "{p:?}");
        assert!(p[0].contains(card.x, card.y) && p[0].h < 64.0);
    }
    #[test]
    fn two_lines_of_text_stay_together() {
        let p = parts(&[rect(20.0, 20.0, 180.0, 22.0), rect(20.0, 47.0, 120.0, 14.0), rect(330.0, 22.0, 50.0, 30.0)], PAGE, 1.0);
        assert_eq!(p.len(), 2, "{p:?}");
    }
    #[test]
    fn everything_is_covered_once() {
        // Many small things all over the place.
        let marks: Vec<Rect> = (0..400).map(|i| rect((i * 37 % 380) as f32, (i * 91 % 580) as f32, 3.0 + (i % 5) as f32, 4.0)).collect();
        for k in [1.0, 1.5, 2.0] {
            let marks: Vec<Rect> = marks.iter().map(|m| rect(m.x * k, m.y * k, m.w * k, m.h * k)).collect();
            let page = rect(0.0, 0.0, 400.0 * k, 600.0 * k);
            let p = parts(&marks, page, k);
            assert!(!p.is_empty() && p.len() <= MOST);
            for m in &marks {
                assert_eq!(p.iter().filter(|a| a.x <= m.x && a.y <= m.y && a.right() >= m.right() && a.bottom() >= m.bottom()).count(), 1);
            }
            for (i, a) in p.iter().enumerate() {
                assert!(p[i + 1..].iter().all(|b| room(*a, *b).0.max(room(*a, *b).1) >= 0.0));
            }
        }
        assert!(parts(&[PAGE, rect(5.0, 5.0, 20.0, 20.0)], PAGE, 1.0).is_empty(), "a picture behind everything");
    }
    #[test]
    fn the_wave_starts_at_its_side_and_is_soon_over() {
        let row = |y: f32| cue(rect(20.0, y, 100.0, 40.0), PAGE, Side::Bottom);
        assert!(row(550.0) < row(400.0) && row(400.0) < row(20.0));
        assert!(cue(rect(20.0, 20.0, 50.0, 40.0), PAGE, Side::Top) < 10.0);
        assert!(cue(rect(20.0, 20.0, 50.0, 40.0), PAGE, Side::Bottom) < cue(rect(320.0, 20.0, 50.0, 40.0), PAGE, Side::Bottom));
        let tall = rect(0.0, 0.0, 900.0, 3000.0);
        assert!(cue(rect(800.0, 0.0, 100.0, 10.0), tall, Side::Bottom) <= SPREAD + ACROSS);
    }
}
