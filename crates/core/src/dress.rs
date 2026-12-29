//! Ready-made looks: several settings of the appearance at once. Everything else stays as it is.
use crate::config::{Glass, Look, MotionStyle, Theme};

pub struct Dress(pub &'static str, Theme, Glass, f32, &'static str, MotionStyle);

pub const ALL: [Dress; 6] = [
    Dress("Glass", Theme::Dark, Glass::Clear, 0.08, "", MotionStyle::Springy),
    Dress("Frost", Theme::Dark, Glass::Frosted, 0.25, "", MotionStyle::Springy),
    Dress("Night", Theme::Dark, Glass::Live, 0.88, "#7aa2f7", MotionStyle::Calm),
    Dress("Violet", Theme::Dark, Glass::Live, 0.7, "#a78bfa", MotionStyle::Springy),
    Dress("Ember", Theme::Dark, Glass::Live, 0.78, "#fb923c", MotionStyle::Springy),
    Dress("Paper", Theme::Light, Glass::Live, 0.86, "#2dd4bf", MotionStyle::Calm),
];

pub fn wear(l: &mut Look, d: &Dress) {
    (l.theme, l.glass, l.accent, l.style) = (d.1, d.2, d.4.into(), d.5);
    *match d.2 {
        Glass::Clear => &mut l.smoke,
        Glass::Frosted => &mut l.frost,
        _ => &mut l.tint,
    } = d.3;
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
            assert!(c == was && c.look.font == "Mine", "{}", d.0);
            assert_eq!(ALL.iter().position(|d| wears(&c.look, d)), Some(i));
        }
    }
}
