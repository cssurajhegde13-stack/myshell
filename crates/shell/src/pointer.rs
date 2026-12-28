//! The mouse pointer of one's own choice. How it looks is drawn in `core/cursors.rs`.
use crate::app::App;
use smooth_compose::Bitmap;
use smooth_core::color::Color;
use smooth_core::config::Cursor;
use smooth_core::cursors::{draw, Role};
use smooth_platform::{cursor, util};
use std::rc::Rc;

pub type Faces = Vec<(Cursor, Rc<Bitmap>)>;

/// Every style with its picture, for the settings.
pub fn faces(accent: Color) -> Faces {
    [Cursor::Glass, Cursor::Dark, Cursor::Light, Cursor::Accent, Cursor::Neon, Cursor::Dot]
        .into_iter()
        .map(|s| {
            let i = draw(s, Role::Arrow, accent, 128, 0.0);
            (s, Bitmap::new(i.size, i.size, i.premultiplied()))
        })
        .collect()
}

impl App {
    /// The settings, the accent colour or the screens are new.
    pub fn skin(&mut self) {
        let want = (self.st.cfg.look.cursor, self.st.pal.accent, cursor::size());
        // Only two of the styles have the accent colour in them.
        let same = |a: &(Cursor, Color, u32)| a.0 == want.0 && a.2 == want.2 && (a.1 == want.1 || !matches!(want.0, Cursor::Accent | Cursor::Neon));
        if self.run.hands_off || self.skin.as_ref().is_some_and(same) || (self.skin.is_none() && want.0 == Cursor::Windows) {
            return;
        }
        self.skin = Some(want);
        util::thread("pointer", move || {
            if let Err(e) = cursor::set(want.0, want.1, want.2) {
                eprintln!("no pointer: {e}");
                cursor::restore();
            }
        });
    }
    /// Windows has read its own pointers again.
    pub fn skin_lost(&mut self) {
        if self.skin.take().is_some() {
            self.skin();
        }
    }
    pub fn skin_leave(&mut self) {
        self.skin = None;
        cursor::restore();
    }
}
