//! Ready-made looks: several settings of the appearance at once. Everything else stays as it is.
use crate::config::{Glass, Look, MotionStyle, Theme};

pub struct Dress(pub &'static str, Theme, Glass, f32, &'static str, MotionStyle);

/// This one comes with its own letters and signs. The others leave those as they are.
const DUSK: &str = "Dusk";

pub const ALL: [Dress; 17] = [
    Dress(DUSK, Theme::Dark, Glass::Deep, 0.1, "#4cc2ff", MotionStyle::Springy),
    Dress("Glass", Theme::Dark, Glass::Clear, 0.08, "", MotionStyle::Springy),
    Dress("Frost", Theme::Dark, Glass::Frosted, 0.25, "", MotionStyle::Springy),
    Dress("Night", Theme::Dark, Glass::Live, 0.88, "#7aa2f7", MotionStyle::Calm),
    Dress("Violet", Theme::Dark, Glass::Live, 0.7, "#a78bfa", MotionStyle::Springy),
    Dress("Ember", Theme::Dark, Glass::Live, 0.78, "#fb923c", MotionStyle::Springy),
    Dress("Paper", Theme::Light, Glass::Live, 0.86, "#2dd4bf", MotionStyle::Calm),
    Dress("Water", Theme::Dark, Glass::Liquid, 0.4, "", MotionStyle::Springy),
    Dress("Ocean", Theme::Dark, Glass::Frosted, 0.5, "#38bdf8", MotionStyle::Calm),
    Dress("Forest", Theme::Dark, Glass::Live, 0.8, "#4ade80", MotionStyle::Calm),
    Dress("Rose", Theme::Dark, Glass::Live, 0.72, "#fb7185", MotionStyle::Springy),
    Dress("Candy", Theme::Dark, Glass::Liquid, 0.55, "#f472b6", MotionStyle::Springy),
    Dress("Gold", Theme::Dark, Glass::Live, 0.9, "#facc15", MotionStyle::Calm),
    Dress("Ink", Theme::Dark, Glass::Solid, 0.95, "#cbd5e1", MotionStyle::Calm),
    Dress("Snow", Theme::Light, Glass::Frosted, 0.45, "#3b82f6", MotionStyle::Calm),
    Dress("Lilac", Theme::Light, Glass::Live, 0.8, "#a78bfa", MotionStyle::Springy),
    Dress("Dew", Theme::Light, Glass::Liquid, 0.5, "#0ea5e9", MotionStyle::Springy),
];

pub fn wear(l: &mut Look, d: &Dress) {
    (l.theme, l.glass, l.accent, l.style) = (d.1, d.2, d.4.into(), d.5);
    *match d.2 {
        Glass::Clear => &mut l.smoke,
        Glass::Frosted => &mut l.frost,
        Glass::Liquid => &mut l.liquid,
        Glass::Deep => &mut l.deep,
        _ => &mut l.tint,
    } = d.3;
    if d.0 == DUSK {
        (l.font, l.lines, l.bold) = ("Inter".into(), true, true);
    }
}
/// Is this how it looks now?
pub fn wears(l: &Look, d: &Dress) -> bool {
    let mut x = l.clone();
    wear(&mut x, d);
    x == *l
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    #[test]
    fn each_is_different_and_survives_the_settings_file() {
        for (i, d) in ALL.iter().enumerate() {
            let mut c = Config::default();
            c.look.font = "Mine".into();
            wear(&mut c.look, d);
            let was = c.clone();
            c.repair();
            assert!(c == was, "{}", d.0);
            assert_eq!(c.look.font, if d.0 == DUSK { "Inter" } else { "Mine" });
            assert_eq!(ALL.iter().position(|d| wears(&c.look, d)), Some(i));
        }
    }
}
