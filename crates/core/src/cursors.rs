//! Mouse pointers, drawn from shapes in a square of 32 by 32, at any size, and each as large in it as the one of Windows. Each shape says how far a point is from its
//! edge, which is all that outlines, shadows and smooth edges need.
use crate::color::Color;
use crate::config::Cursor;

/// The pointers Windows knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Arrow,
    Hand,
    Text,
    /// Busy, and the arrow with it.
    Wait,
    Starting,
    Cross,
    Up,
    Help,
    No,
    SizeAll,
    SizeWe,
    SizeNs,
    SizeNwse,
    SizeNesw,
}
pub const ROLES: [Role; 14] =
    [Role::Arrow, Role::Hand, Role::Text, Role::Wait, Role::Starting, Role::Cross, Role::Up, Role::Help, Role::No, Role::SizeAll, Role::SizeWe, Role::SizeNs, Role::SizeNwse, Role::SizeNesw];
/// Pictures in one turn of what spins, and how long each is seen, in sixtieths of a second.
const FRAMES: usize = 30;
const PACE: u32 = 2;

type P = (f32, f32);
enum Part {
    /// Corners, and how round they are.
    Poly(Vec<P>, f32),
    /// From, to, and half the width.
    Line(P, P, f32),
    /// Middle, radius, half the width, and where it starts and how far it goes, in turns.
    Arc(P, f32, f32, f32, f32),
}
impl Part {
    /// Left, top, right, bottom. What spins counts as a whole circle, or it would wobble.
    fn bounds(&self) -> [f32; 4] {
        let around = |c: &[P], r: f32| c.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0 - r), b[1].min(p.1 - r), b[2].max(p.0 + r), b[3].max(p.1 + r)]);
        match self {
            Part::Poly(c, r) => around(c, *r),
            Part::Line(a, b, r) => around(&[*a, *b], *r),
            Part::Arc(m, radius, r, ..) => around(&[*m], radius + r),
        }
    }
    /// How far away the edge is; less than 0 inside.
    fn far(&self, p: P) -> f32 {
        match self {
            Part::Poly(c, r) => {
                let (mut d, mut inside) = (f32::MAX, false);
                for (i, a) in c.iter().enumerate() {
                    let b = c[(i + 1) % c.len()];
                    d = d.min(line(p, *a, b));
                    if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                (if inside { -d } else { d }) - r
            }
            Part::Line(a, b, r) => line(p, *a, *b) - r,
            Part::Arc(m, radius, r, from, turn) => {
                let (x, y) = (p.0 - m.0, p.1 - m.1);
                let at = (y.atan2(x) / std::f32::consts::TAU - from).rem_euclid(1.0);
                if at <= *turn {
                    return (x.hypot(y) - radius).abs() - r;
                }
                let end = |t: f32| {
                    let (s, c) = (t * std::f32::consts::TAU).sin_cos();
                    (x - radius * c).hypot(y - radius * s)
                };
                end(*from).min(end(from + turn)) - r
            }
        }
    }
}
fn line(p: P, a: P, b: P) -> f32 {
    let (d, q) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((q.0 * d.0 + q.1 * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0);
    (q.0 - d.0 * t).hypot(q.1 - d.1 * t)
}

/// The shapes of a pointer, and the point that does the pointing. `turn` is for what spins: 0–1.
fn shapes(style: Cursor, role: Role, turn: f32) -> (Vec<Part>, P) {
    const MIDDLE: P = (16.0, 16.0);
    let arrow = || match style {
        Cursor::Dot => (vec![Part::Arc(MIDDLE, 0.0, 6.5, 0.0, 1.0)], MIDDLE),
        Cursor::Dark | Cursor::Light => {
            let c = vec![(5.0, 3.6), (5.0, 22.4), (9.6, 18.4), (12.8, 25.8), (15.6, 24.6), (12.5, 17.3), (18.6, 16.7)];
            (vec![Part::Poly(c, 0.8)], (4.6, 2.8))
        }
        _ => (vec![Part::Poly(vec![(5.6, 5.0), (11.2, 24.0), (14.6, 16.0), (22.6, 12.6)], 1.6)], (4.6, 3.8)),
    };
    // Both ways, at an angle in turns.
    let both = |angle: f32, half: f32| {
        let (s, c) = (angle * std::f32::consts::TAU).sin_cos();
        let at = |x: f32, y: f32| (16.0 + x * c - y * s, 16.0 + x * s + y * c);
        let head = |k: f32| Part::Poly(vec![at(k * half, 0.0), at(k * (half - 4.4), -4.2), at(k * (half - 4.4), 4.2)], 0.7);
        vec![Part::Line(at(4.0 - half, 0.0), at(half - 4.0, 0.0), 1.2), head(1.0), head(-1.0)]
    };
    match role {
        Role::Arrow => arrow(),
        Role::Hand if style == Cursor::Dot => (vec![Part::Arc(MIDDLE, 9.0, 1.5, 0.0, 1.0), Part::Arc(MIDDLE, 0.0, 3.2, 0.0, 1.0)], MIDDLE),
        Role::Hand => {
            let palm = vec![(11.8, 18.0), (24.6, 18.6), (24.4, 22.6), (22.2, 26.8), (14.8, 26.8), (10.0, 21.6)];
            let v = vec![
                Part::Line((12.9, 6.6), (12.9, 19.0), 2.1),
                Part::Line((17.0, 13.0), (17.0, 19.0), 1.9),
                Part::Line((20.7, 14.2), (20.7, 19.0), 1.8),
                Part::Line((24.0, 16.0), (24.0, 20.0), 1.6),
                Part::Line((8.3, 18.2), (12.0, 23.0), 1.8),
                Part::Poly(palm, 1.2),
            ];
            (v, (12.9, 4.6))
        }
        Role::Text => (vec![Part::Line((16.0, 6.4), (16.0, 25.6), 0.8), Part::Line((13.2, 6.0), (18.8, 6.0), 0.8), Part::Line((13.2, 26.0), (18.8, 26.0), 0.8)], MIDDLE),
        Role::Wait => (vec![Part::Arc(MIDDLE, 9.0, 1.8, turn, 0.72)], MIDDLE),
        Role::Starting => {
            let (mut v, hot) = arrow();
            v.push(Part::Arc((25.0, 24.6), 3.7, 1.1, turn, 0.72));
            (v, hot)
        }
        Role::Cross => (vec![Part::Line((16.0, 5.0), (16.0, 27.0), 0.7), Part::Line((5.0, 16.0), (27.0, 16.0), 0.7)], MIDDLE),
        Role::Up => (vec![Part::Line((16.0, 10.0), (16.0, 26.0), 1.4), Part::Poly(vec![(16.0, 5.0), (10.8, 11.4), (21.2, 11.4)], 0.8)], (16.0, 4.0)),
        Role::Help => {
            let (mut v, hot) = arrow();
            v.extend([Part::Arc((25.4, 6.8), 2.7, 0.9, 0.5, 0.72), Part::Line((25.4, 11.2), (25.4, 11.8), 0.9), Part::Arc((25.4, 15.2), 0.0, 1.2, 0.0, 1.0)]);
            (v, hot)
        }
        Role::No => (vec![Part::Arc(MIDDLE, 8.6, 1.5, 0.0, 1.0), Part::Line((10.2, 10.2), (21.8, 21.8), 1.5)], MIDDLE),
        Role::SizeAll => (both(0.0, 11.0).into_iter().chain(both(0.25, 11.0)).collect(), MIDDLE),
        Role::SizeWe => (both(0.0, 11.0), MIDDLE),
        Role::SizeNs => (both(0.25, 11.0), MIDDLE),
        Role::SizeNwse => (both(0.125, 11.0), MIDDLE),
        Role::SizeNesw => (both(-0.125, 11.0), MIDDLE),
    }
}

fn bounds(parts: &[Part]) -> [f32; 4] {
    parts.iter().map(Part::bounds).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}
/// The longer side, with its outline. These are the sizes of the pointers of Windows.
fn long(style: Cursor, role: Role) -> f32 {
    match (style, role) {
        (Cursor::Dot, Role::Arrow) => 11.0,
        (Cursor::Dot, Role::Hand) => 17.0,
        // Wider than the one of Windows, so it is a little shorter to look as large.
        (Cursor::Glass | Cursor::Accent | Cursor::Neon, Role::Arrow) => 17.0,
        (_, Role::Arrow | Role::Up) => 19.0,
        (_, Role::Hand | Role::Cross) => 23.0,
        (_, Role::Text) => 17.0,
        (_, Role::Wait) => 20.0,
        (_, Role::No) => 16.0,
        (_, Role::SizeAll | Role::SizeWe | Role::SizeNs) => 23.0,
        (_, Role::SizeNwse | Role::SizeNesw) => 17.0,
        // These are an arrow with something beside it.
        (_, Role::Starting | Role::Help) => long(style, Role::Arrow),
    }
}

/// How a style is painted. Colours are red, green, blue and how solid, 0–1.
struct Paint {
    top: [f32; 4],
    bottom: [f32; 4],
    /// A bright line just inside of the edge.
    rim: f32,
    line: [f32; 4],
    width: f32,
    /// Around it: colour, how far it reaches, and how far down it is moved.
    glow: [f32; 4],
    reach: f32,
    drop: f32,
}
fn paint(style: Cursor, accent: Color) -> Paint {
    let a = |k: f32, o: f32| {
        // More than 1 goes towards white.
        let c = |v: f32| if k > 1.0 { v + (1.0 - v) * (k - 1.0) } else { v * k };
        [c(accent.r), c(accent.g), c(accent.b), o]
    };
    let (white, ink) = ([1.0, 1.0, 1.0, 1.0], [0.06, 0.06, 0.08, 1.0]);
    let shade = Paint { top: ink, bottom: ink, rim: 0.0, line: white, width: 1.0, glow: [0.0, 0.0, 0.0, 0.34], reach: 2.0, drop: 0.8 };
    match style {
        Cursor::Windows | Cursor::Light => Paint { top: white, bottom: [0.93, 0.93, 0.95, 1.0], line: ink, ..shade },
        Cursor::Dark => shade,
        Cursor::Accent => Paint { top: a(1.18, 1.0), bottom: a(0.86, 1.0), ..shade },
        Cursor::Neon => Paint { top: [0.04, 0.04, 0.08, 0.92], bottom: [0.04, 0.04, 0.08, 0.92], line: a(1.3, 1.0), glow: a(1.0, 0.6), reach: 2.4, drop: 0.0, ..shade },
        Cursor::Glass | Cursor::Dot => Paint { top: [1.0, 1.0, 1.0, 0.5], bottom: [1.0, 1.0, 1.0, 0.16], rim: 0.95, line: [0.0, 0.0, 0.0, 0.5], width: 0.7, ..shade },
    }
}

/// A picture with its colours as they are, not multiplied: blue, green, red, how solid.
pub struct Image {
    pub size: u32,
    pub hot: (u32, u32),
    pub bgra: Vec<u8>,
}
impl Image {
    pub fn premultiplied(mut self) -> Vec<u8> {
        for p in self.bgra.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            p[..3].iter_mut().for_each(|c| *c = (*c as u32 * a / 255) as u8);
        }
        self.bgra
    }
}
pub fn draw(style: Cursor, role: Role, accent: Color, size: u32, turn: f32) -> Image {
    let size = size.clamp(16, 256);
    let k = size as f32 / 32.0;
    let (parts, hot) = shapes(style, role, turn);
    let p = paint(style, accent);
    // As large as it should be, and in the middle.
    let side = |b: [f32; 4]| (b[2] - b[0]).max(b[3] - b[1]);
    let of = if matches!(role, Role::Starting | Role::Help) { bounds(&shapes(style, Role::Arrow, 0.0).0) } else { bounds(&parts) };
    let zoom = (long(style, role) - 2.0 * p.width) / side(of);
    let b = bounds(&parts);
    let mid = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    // A thin line in the middle of a pixel is sharp, between two of them it is not.
    let to = 16.0 + if matches!(role, Role::Text | Role::Cross) { 0.5 / k } else { 0.0 };
    let hot = ((hot.0 - mid.0) * zoom + to, (hot.1 - mid.1) * zoom + to);
    let far = |x: f32, y: f32| {
        let at = ((x - to) / zoom + mid.0, (y - to) / zoom + mid.1);
        parts.iter().map(|s| s.far(at)).fold(f32::MAX, f32::min) * zoom
    };
    // How much of a pixel is inside.
    let cover = |d: f32| (0.5 - d * k).clamp(0.0, 1.0);
    let mut bgra = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (x, y) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
            let d = far(x, y);
            let mut c = [0.0f32; 4];
            let mut over = |q: [f32; 4], o: f32| {
                let a = q[3] * o;
                (0..3).for_each(|i| c[i] = c[i] * (1.0 - a) + q[i] * a);
                c[3] = c[3] * (1.0 - a) + a;
            };
            let near = (1.0 - (if p.drop > 0.0 { far(x, y - p.drop) } else { d } - p.width).max(0.0) / p.reach).clamp(0.0, 1.0);
            // Under what one can look through there is no shadow, or it would look dirty.
            let open = if p.top[3] < 0.9 { 1.0 - cover(d) } else { 1.0 };
            over(p.glow, near * near * open);
            over(p.line, (cover(d - p.width) - cover(d)).max(0.0));
            let t = ((y - 6.0) / 20.0).clamp(0.0, 1.0);
            let body = std::array::from_fn(|i| p.top[i] + (p.bottom[i] - p.top[i]) * t);
            over(body, cover(d));
            if p.rim > 0.0 {
                over([1.0, 1.0, 1.0, p.rim], cover(d) - cover(d + 0.9));
            }
            let a = c[3];
            let v = |i: usize| if a > 0.0 { (c[i] / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            bgra.extend([v(2), v(1), v(0), (a * 255.0).round() as u8]);
        }
    }
    let at = |v: f32| ((v * k) as u32).min(size - 1);
    Image { size, hot: (at(hot.0), at(hot.1)), bgra }
}

/// What Windows reads as a `.cur` file.
fn still(i: &Image) -> Vec<u8> {
    let (n, row) = (i.size, i.size.div_ceil(32) * 4);
    let bytes = 40 + n * n * 4 + row * n;
    let mut v = vec![];
    // One picture, which is a pointer. A size of 0 stands for 256.
    v.extend([0, 0, 2, 0, 1, 0, n as u8, n as u8, 0, 0]);
    v.extend((i.hot.0 as u16).to_le_bytes());
    v.extend((i.hot.1 as u16).to_le_bytes());
    v.extend(bytes.to_le_bytes());
    v.extend(22u32.to_le_bytes());
    // The height counts twice, for the old mask below, which nobody looks at any more.
    for h in [40, n, n * 2, 1 | 32 << 16, 0, n * n * 4, 0, 0, 0, 0] {
        v.extend(h.to_le_bytes());
    }
    i.bgra.chunks((n * 4) as usize).rev().for_each(|l| v.extend(l));
    v.resize(v.len() + (row * n) as usize, 0);
    v
}
/// A pointer as a file for Windows: `.ani` when it moves, else `.cur`.
pub fn file(style: Cursor, role: Role, accent: Color, size: u32) -> (&'static str, Vec<u8>) {
    if !matches!(role, Role::Wait | Role::Starting) {
        return ("cur", still(&draw(style, role, accent, size, 0.0)));
    }
    let chunk = |name: &[u8; 4], body: &[u8]| {
        let mut v = name.to_vec();
        v.extend((body.len() as u32).to_le_bytes());
        v.extend(body);
        if body.len() % 2 == 1 {
            v.push(0);
        }
        v
    };
    // The last 1: the pictures are files like the one above.
    let head: Vec<u8> = [36, FRAMES as u32, FRAMES as u32, 0, 0, 0, 0, PACE, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
    let mut frames = b"fram".to_vec();
    for f in 0..FRAMES {
        frames.extend(chunk(b"icon", &still(&draw(style, role, accent, size, f as f32 / FRAMES as f32))));
    }
    let mut all = b"ACON".to_vec();
    all.extend(chunk(b"anih", &head));
    all.extend(chunk(b"LIST", &frames));
    ("ani", chunk(b"RIFF", &all))
}

#[cfg(test)]
mod tests {
    use super::*;
    const STYLES: [Cursor; 6] = [Cursor::Glass, Cursor::Dark, Cursor::Light, Cursor::Accent, Cursor::Neon, Cursor::Dot];
    fn accent() -> Color {
        Color::parse("#7aa2f7").unwrap()
    }
    #[test]
    fn every_pointer_can_be_seen_and_points_at_itself() {
        for s in STYLES {
            for r in ROLES {
                let i = draw(s, r, accent(), 48, 0.3);
                assert_eq!(i.bgra.len(), 48 * 48 * 4);
                let alpha = |x: u32, y: u32| i.bgra[((y * 48 + x) * 4 + 3) as usize];
                assert!((0..48 * 48).filter(|n| alpha(n % 48, n / 48) > 120).count() > 60, "{s:?} {r:?}");
                // What spins has its middle free; everything else is there where it points, give or take a pixel.
                if r != Role::Wait {
                    let (x, y) = i.hot;
                    let near = (x.saturating_sub(1)..=x + 1).flat_map(|x| (y.saturating_sub(1)..=y + 1).map(move |y| (x, y)));
                    assert!(near.map(|(x, y)| alpha(x, y)).max().unwrap() > 60, "{s:?} {r:?} {:?}", i.hot);
                }
            }
        }
    }
    #[test]
    fn as_large_as_the_ones_of_windows() {
        // Measured on Windows 11 at the usual size: the longer side.
        let windows = [(Role::Arrow, 19), (Role::Hand, 24), (Role::Wait, 20), (Role::Up, 19), (Role::No, 16), (Role::SizeAll, 23), (Role::SizeWe, 23), (Role::SizeNwse, 17)];
        for s in STYLES {
            for (r, want) in windows {
                let i = draw(s, r, accent(), 32, 0.0);
                // The glow and the shadow do not count.
                let solid: Vec<_> = (0..32 * 32u32).filter(|n| i.bgra[(n * 4 + 3) as usize] > 170).map(|n| (n % 32, n / 32)).collect();
                let span = |v: Vec<u32>| v.iter().max().unwrap() - v.iter().min().unwrap() + 1;
                let (w, h) = (span(solid.iter().map(|p| p.0).collect()), span(solid.iter().map(|p| p.1).collect()));
                assert!(w.max(h) <= want + 1, "{s:?} {r:?}: {w} by {h}, Windows {want}");
                assert!(w.max(h) + 4 >= want || s == Cursor::Dot || r == Role::Wait || s == Cursor::Glass, "{s:?} {r:?}: {w} by {h}, Windows {want}");
            }
        }
    }
    #[test]
    fn can_be_seen_on_white_and_on_black() {
        for s in STYLES {
            for r in ROLES {
                let i = draw(s, r, accent(), 32, 0.0);
                for ground in [0.0, 255.0] {
                    let off = i.bgra.as_chunks::<4>().0.iter().filter(|p| {
                        let a = p[3] as f32 / 255.0;
                        p[..3].iter().any(|c| ((*c as f32 * a + ground * (1.0 - a)) - ground).abs() > 70.0)
                    });
                    assert!(off.count() > 20, "{s:?} {r:?} on {ground}");
                }
            }
        }
    }
    #[test]
    fn files_say_how_long_they_are() {
        let (kind, f) = file(Cursor::Glass, Role::Arrow, accent(), 32);
        assert_eq!((kind, f.len()), ("cur", 22 + 40 + 32 * 32 * 4 + 4 * 32));
        let (kind, f) = file(Cursor::Neon, Role::Wait, accent(), 48);
        assert_eq!((kind, &f[..4], &f[8..12]), ("ani", &b"RIFF"[..], &b"ACON"[..]));
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize, f.len() - 8);
    }
    #[test]
    fn strange_sizes_do_no_harm() {
        for size in [0, 1, 17, 33, 9999] {
            let i = draw(Cursor::Dark, Role::Hand, accent(), size, 7.0);
            assert!((16..=256).contains(&i.size) && i.hot.0 < i.size && i.hot.1 < i.size);
        }
    }
}
