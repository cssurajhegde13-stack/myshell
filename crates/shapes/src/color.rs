//! Colours: the accent taken from the wallpaper and the palettes built from it.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: ((hex >> 16) & 255) as f32 / 255.0, g: ((hex >> 8) & 255) as f32 / 255.0, b: (hex & 255) as f32 / 255.0, a: 1.0 }
}

impl Color {
    pub const WHITE: Color = rgb(0xffffff);
    pub const BLACK: Color = rgb(0);
    pub const fn alpha(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color { r: m(self.r, o.r), g: m(self.g, o.g), b: m(self.b, o.b), a: m(self.a, o.a) }
    }
    pub fn luminance(self) -> f32 {
        let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(self.r) + 0.7152 * f(self.g) + 0.0722 * f(self.b)
    }
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn hsl(self) -> (f32, f32, f32) {
        let (mx, mn) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (l, d) = ((mx + mn) / 2.0, mx - mn);
        if d < 1e-5 {
            return (0.0, 0.0, l);
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let h = if mx == self.r {
            ((self.g - self.b) / d).rem_euclid(6.0)
        } else if mx == self.g {
            (self.b - self.r) / d + 2.0
        } else {
            (self.r - self.g) / d + 4.0
        };
        (h * 60.0, s.min(1.0), l)
    }
    pub fn from_hsl(h: f32, s: f32, l: f32) -> Color {
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
        let (r, g, b) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Color { r: r + m, g: g + m, b: b + m, a: 1.0 }
    }
    pub fn hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", q(self.r), q(self.g), q(self.b))
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.trim().trim_start_matches('#');
        (h.len() == 6).then(|| u32::from_str_radix(h, 16).ok()).flatten().map(rgb)
    }
}

/// The hue covering the most of an image, weighted towards colours that read as colours.
/// `None` for a grey image.
pub fn accent(rgba: &[u8]) -> Option<Color> {
    let mut w = [0f32; 36];
    let mut sum = [(0f32, 0f32, 0f32); 36];
    let mut n = 0f32;
    for p in rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 128) {
        let c = Color { r: p[0] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[2] as f32 / 255.0, a: 1.0 };
        let (h, s, l) = c.hsl();
        n += 1.0;
        let k = s * (1.0 - (2.0 * l - 1.0).abs()).powf(0.7);
        if k < 0.06 {
            continue;
        }
        let i = (h / 10.0) as usize % 36;
        w[i] += k;
        sum[i].0 += c.r * k;
        sum[i].1 += c.g * k;
        sum[i].2 += c.b * k;
    }
    let smooth = |i: usize| w[i] + 0.6 * (w[(i + 1) % 36] + w[(i + 35) % 36]);
    let i = (0..36).max_by(|&a, &b| smooth(a).total_cmp(&smooth(b)))?;
    if w[i] < n * 0.004 || w[i] == 0.0 {
        return None;
    }
    let c = Color { r: sum[i].0 / w[i], g: sum[i].1 / w[i], b: sum[i].2 / w[i], a: 1.0 };
    Some(vivid(c))
}

/// Same hue, in the range where it works as an accent on dark and light glass.
pub fn vivid(c: Color) -> Color {
    let (h, s, l) = c.hsl();
    readable(Color::from_hsl(h, s.clamp(0.55, 0.85), l.clamp(0.58, 0.68)))
}
/// Same colour, only lighter where it would be lost on dark glass. A grey one stays grey.
pub fn readable(mut out: Color) -> Color {
    // Blues and violets look darker than their lightness says.
    for _ in 0..8 {
        if out.contrast(rgb(0x131318)) >= 5.0 {
            break;
        }
        out = out.mix(Color::WHITE, 0.08);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub text: Color,
    pub dim: Color,
    pub faint: Color,
    pub card: Color,
    /// Buttons and the empty part of sliders, rings and switches.
    pub track: Color,
    /// What fields and pickers sit in, and what lies on top there: the chosen item.
    pub well: Color,
    pub raised: Color,
    /// Under the pointer.
    pub glow: Color,
    pub line: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Glass tint, top and bottom.
    pub tint: (Color, Color),
    /// The opaque fallback when Windows' transparency effects are off.
    pub solid: Color,
    pub rim: Color,
    /// Around text, where the glass is too clear to read on.
    pub halo: Option<Color>,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
}

/// How strong the tint of liquid glass is, from 0, clear, to 1, tinted. A little is always there, and it grows fastest
/// at first, where it helps the letters most.
pub fn veil(more: f32) -> f32 {
    0.12 + 0.82 * (1.0 - (1.0 - more.clamp(0.0, 1.0)).powf(1.6))
}

impl Palette {
    pub fn new(dark: bool, accent: Color, strength: f32) -> Self {
        let (h, _, _) = accent.hsl();
        let strength = strength.clamp(0.3, 0.95);
        let on_accent = if accent.contrast(rgb(0x101014)) >= accent.contrast(Color::WHITE) { rgb(0x101014) } else { Color::WHITE };
        if dark {
            let base = Color::from_hsl(h, 0.16, 0.075);
            let deep = Color::from_hsl(h, 0.20, 0.055);
            Self {
                dark,
                text: rgb(0xf6f6f8),
                dim: Color::WHITE.alpha(0.66),
                faint: Color::WHITE.alpha(0.42),
                card: Color::WHITE.alpha(0.065),
                track: Color::WHITE.alpha(0.12),
                well: Color::WHITE.alpha(0.065),
                raised: Color::WHITE.alpha(0.17),
                glow: Color::WHITE.alpha(0.065),
                line: Color::WHITE.alpha(0.09),
                accent,
                on_accent,
                tint: (base.alpha(strength), deep.alpha((strength + 0.08).min(0.97))),
                solid: Color::from_hsl(h, 0.10, 0.09),
                rim: Color::WHITE.alpha(0.16),
                halo: None,
                good: rgb(0x4ade80),
                warn: rgb(0xfbbf24),
                bad: rgb(0xf87171),
            }
        } else {
            // White glass needs more body than black, or a dark wallpaper makes it look dirty.
            let strength = 1.0 - (1.0 - strength) * 0.62;
            let base = Color::from_hsl(h, 0.30, 0.97);
            let mut accent = accent;
            while accent.contrast(Color::WHITE) < 4.5 {
                accent = accent.mix(Color::BLACK, 0.06);
            }
            Self {
                dark,
                text: rgb(0x16161a),
                dim: Color::BLACK.alpha(0.62),
                faint: Color::BLACK.alpha(0.44),
                card: Color::WHITE.alpha(0.46),
                track: Color::BLACK.alpha(0.08),
                well: Color::BLACK.alpha(0.055),
                raised: Color::WHITE.alpha(0.88),
                glow: Color::BLACK.alpha(0.045),
                line: Color::BLACK.alpha(0.08),
                accent,
                on_accent: Color::WHITE,
                tint: (base.alpha(strength), base.mix(Color::from_hsl(h, 0.35, 0.9), 0.6).alpha((strength + 0.06).min(0.97))),
                solid: Color::from_hsl(h, 0.16, 0.95),
                rim: Color::WHITE.alpha(0.7),
                halo: None,
                good: rgb(0x16a34a),
                warn: rgb(0xb45309),
                bad: rgb(0xdc2626),
            }
        }
    }
    /// For glass that hides nothing of what is behind it. `smoke` is how much of a tint is left, 0 for none.
    pub fn clear(self, smoke: f32) -> Self {
        let (smoke, w) = (smoke.clamp(0.0, 0.6), |a| Color::WHITE.alpha(a));
        let own = if self.dark { Color::BLACK } else { Color::WHITE };
        let p = Self { tint: (own.alpha(smoke), own.alpha(smoke)), rim: w(0.62), halo: Some(own.alpha(0.85)), ..self };
        if p.dark {
            // On a picture, grey is harder to read than on dark glass.
            Self { dim: w(0.86), faint: w(0.68), card: w(0.09), track: w(0.22), well: w(0.10), raised: w(0.26), glow: w(0.13), line: w(0.18), ..p }
        } else {
            let b = |a| Color::BLACK.alpha(a);
            Self { dim: b(0.8), faint: b(0.62), card: w(0.3), track: b(0.16), well: w(0.26), raised: w(0.8), glow: w(0.3), line: b(0.14), ..p }
        }
    }
    /// For glass that lets through what is behind it, hardly blurred: from 0, clear, to 1, tinted.
    pub fn liquid(self, more: f32) -> Self {
        let more = more.clamp(0.0, 1.0);
        let a = veil(more);
        let own = if self.dark { rgb(0x17171b) } else { rgb(0xf8f8fa) };
        let p = self.clear(0.0);
        let halo = if self.dark { Color::BLACK } else { Color::WHITE }.alpha(0.85 * (1.0 - more).powi(2));
        Self { tint: (own.alpha(a), own.alpha(a)), halo: (halo.a > 0.03).then_some(halo), ..p }
    }
    /// For glass that takes the colours of what is behind it and darkens them: from 0, just enough to read on a white
    /// page, to 1, nearly black. In a light theme it is the other way round.
    pub fn deep(self, more: f32) -> Self {
        let w = |a| Color::WHITE.alpha(a);
        let a = 0.46 + 0.48 * more.clamp(0.0, 1.0);
        if self.dark {
            Self {
                tint: (Color::BLACK.alpha(a), Color::BLACK.alpha(a)),
                rim: w(0.09),
                dim: w(0.72),
                faint: w(0.5),
                card: w(0.09),
                track: w(0.14),
                well: w(0.09),
                raised: w(0.2),
                glow: w(0.09),
                line: w(0.1),
                ..self
            }
        } else {
            let t = Color::WHITE.alpha((a + 0.1).min(0.96));
            Self { tint: (t, t), dim: Color::BLACK.alpha(0.7), faint: Color::BLACK.alpha(0.54), ..self }
        }
    }
    /// For glass that blurs what is behind it and keeps its colours. White letters have to be readable on a white page
    /// too, so some of the tint stays: `more` goes from 0, that little, to 1, nearly solid.
    pub fn frosted(self, more: f32) -> Self {
        let w = |a| Color::WHITE.alpha(a);
        let least = if self.dark { 0.54 } else { 0.56 };
        let a = least + (0.95 - least) * more.clamp(0.0, 1.0);
        if self.dark {
            Self {
                tint: (rgb(0x25252a).alpha(a), rgb(0x16161a).alpha(a)),
                rim: w(0.6),
                dim: w(0.78),
                faint: w(0.56),
                card: w(0.08),
                track: w(0.17),
                well: w(0.09),
                raised: w(0.22),
                glow: w(0.10),
                line: w(0.13),
                ..self
            }
        } else {
            Self { tint: (rgb(0xffffff).alpha(a), rgb(0xf1f1f5).alpha(a)), rim: w(0.9), dim: Color::BLACK.alpha(0.7), faint: Color::BLACK.alpha(0.54), ..self }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frosted_glass_can_be_read_on_whatever_is_behind_it() {
        for dark in [true, false] {
            let was = Palette::new(dark, vivid(rgb(0x3366cc)), 0.62);
            let worst = if dark { Color::WHITE } else { Color::BLACK };
            for more in [0.0, 0.25, 1.0] {
                let p = was.frosted(more);
                for t in [p.tint.0, p.tint.1] {
                    let seen = worst.mix(t.alpha(1.0), t.a);
                    assert!(p.text.contrast(seen) >= 3.0, "{dark} {more}: {}", p.text.contrast(seen));
                }
            }
            assert!(was.frosted(0.0).tint.0.a < was.frosted(0.5).tint.0.a && was.frosted(9.0) == was.frosted(1.0));
        }
    }
    #[test]
    fn deep_glass_can_be_read_on_whatever_is_behind_it() {
        for dark in [true, false] {
            let was = Palette::new(dark, vivid(rgb(0x3366cc)), 0.62);
            let worst = if dark { Color::WHITE } else { Color::BLACK };
            for more in [0.0, 0.1, 1.0] {
                let p = was.deep(more);
                let seen = worst.mix(p.tint.0.alpha(1.0), p.tint.0.a);
                assert!(p.text.contrast(seen) >= 3.0, "{dark} {more}: {}", p.text.contrast(seen));
            }
            assert!(was.deep(0.0).tint.0.a < was.deep(0.5).tint.0.a && was.deep(9.0) == was.deep(1.0));
        }
    }
    #[test]
    fn liquid_glass_goes_from_clear_to_tinted() {
        for dark in [true, false] {
            let was = Palette::new(dark, vivid(rgb(0x3366cc)), 0.62);
            let all: Vec<_> = (0..=10).map(|i| was.liquid(i as f32 / 10.0)).collect();
            assert!(all.windows(2).all(|w| w[0].tint.0.a < w[1].tint.0.a));
            assert!(all[0].tint.0.a < 0.15 && all[10].tint.0.a < 0.96);
            // While it is clear, something around the letters helps them; tinted, they need nothing.
            assert!(all[0].halo.unwrap().a > 0.8 && all[10].halo.is_none());
            let worst = if dark { Color::WHITE } else { Color::BLACK };
            let t = all[6].tint.0;
            assert!(all[6].text.contrast(worst.mix(t.alpha(1.0), t.a)) >= 4.5);
            assert!(was.liquid(7.0) == was.liquid(1.0));
        }
    }
    #[test]
    fn hsl_round_trip() {
        for c in [0x336699, 0xffcc00, 0x10ff80, 0x7f7f7f, 0xd76689] {
            let (h, s, l) = rgb(c).hsl();
            assert_eq!(Color::from_hsl(h, s, l).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn a_dull_colour_becomes_readable_and_keeps_its_hue() {
        let c = readable(rgb(0x7b797d));
        assert!(c.contrast(rgb(0x131318)) >= 5.0);
        assert!(c.hsl().1 < 0.1, "grey stays grey");
        assert_eq!(readable(Color::WHITE), Color::WHITE);
    }
    #[test]
    fn accent_follows_the_image() {
        let img = |hex: u32, n: usize| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255].repeat(n);
        let mut px = img(0x808080, 600);
        px.extend(img(0xd05070, 300));
        px.extend(img(0x3060c0, 100));
        let (h, ..) = accent(&px).unwrap().hsl();
        assert!(!(20.0..=330.0).contains(&h), "{h}");
        assert_eq!(accent(&img(0x404040, 100)), None);
        assert_eq!(accent(&[]), None);
    }
    #[test]
    fn clear_glass_hides_nothing_and_helps_the_text() {
        for dark in [true, false] {
            let was = Palette::new(dark, vivid(rgb(0x3366cc)), 0.62);
            assert!(was.halo.is_none());
            let p = was.clear(0.0);
            assert_eq!((p.tint.0.a, p.tint.1.a), (0.0, 0.0));
            // What is around the text is its opposite.
            assert!(p.text.contrast(p.halo.unwrap().alpha(1.0)) > 15.0);
            assert_eq!(was.clear(9.0).tint.0.a, 0.6);
        }
    }
    #[test]
    fn text_is_readable_on_every_accent() {
        for h in (0..360).step_by(15) {
            for dark in [true, false] {
                let p = Palette::new(dark, vivid(Color::from_hsl(h as f32, 0.9, 0.4)), 0.7);
                assert!(p.text.contrast(p.solid) > 7.0);
                assert!(p.on_accent.contrast(p.accent) > 3.0, "hue {h} dark {dark}: {}", p.on_accent.contrast(p.accent));
            }
        }
    }
}
