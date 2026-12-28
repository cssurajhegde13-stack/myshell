//! `cursors <file.bmp> [size]`: all pointers of all styles on a dark and a light ground.
use smooth_core::{color::Color, config::Cursor, cursors};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n: usize = a.get(2).map_or(64, |s| s.parse().unwrap());
    let styles = [Cursor::Glass, Cursor::Dark, Cursor::Light, Cursor::Accent, Cursor::Neon, Cursor::Dot];
    let (w, h) = (n * cursors::ROLES.len(), n * styles.len() * 2);
    let mut px = vec![0u8; w * h * 4];
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        *p = if i / w < h / 2 { [58, 36, 30, 255] } else { [250, 246, 244, 255] };
    }
    for half in 0..2 {
        for (s, style) in styles.iter().enumerate() {
            for (r, role) in cursors::ROLES.iter().enumerate() {
                let i = cursors::draw(*style, *role, Color::parse("#e07a5f").unwrap(), n as u32, 0.1);
                for (k, c) in i.bgra.as_chunks::<4>().0.iter().enumerate() {
                    let at = (((half * styles.len() + s) * n + k / n) * w + r * n + k % n) * 4;
                    for j in 0..3 {
                        px[at + j] = ((c[j] as u32 * c[3] as u32 + px[at + j] as u32 * (255 - c[3] as u32)) / 255) as u8;
                    }
                }
            }
        }
    }
    let mut f = b"BM".to_vec();
    for v in [54 + px.len() as u32, 0, 54, 40, w as u32, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        f.extend(v.to_le_bytes());
    }
    f.extend(px);
    std::fs::write(&a[1], f).unwrap();
}
