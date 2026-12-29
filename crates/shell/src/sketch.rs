//! Drawing on a picture in the open dock, and copying the words that are in one.
use crate::app::App;
use crate::jobs::{self, Copied};
use crate::overlay::Slot;
use crate::state::*;
use crate::views::{sketch, topic};
use crate::win;
use smooth_compose::Bitmap;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::sketch::Tool;
use smooth_core::stash::StashKind;
use smooth_core::Rect;
use smooth_platform::image::Pixels;
use smooth_platform::{apps, keys, util};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How long to wait for the part of the screen whose words are wanted.
const PATIENCE: Duration = Duration::from_secs(90);

/// What came of looking for words.
pub struct Words {
    pub found: Result<String, String>,
    /// The picture was only taken for them.
    pub from: Option<Copied>,
}

impl App {
    // Drawing.

    /// Get the picture; it opens once it is there.
    pub fn draw_on(&mut self, path: String, monitor: isize) {
        jobs::open_picture(&self.link, path, monitor);
    }
    pub fn picture_came(&mut self, path: String, monitor: isize, p: Option<Pixels>) {
        let Some(p) = p else { return self.say(tr("It is no longer there"), tr("The file was moved or deleted")) };
        // What was already drawn on this one goes on.
        match self.st.drawing.as_mut().filter(|d| d.path == path && (d.sketch.w, d.sketch.h) == (p.w as f32, p.h as f32)) {
            Some(d) => d.picture = Some(Bitmap::new(p.w, p.h, p.bgra)),
            None => {
                let mut d = Drawing::new(path, &p);
                if let Some(old) = &self.st.drawing {
                    (d.sketch.tool, d.sketch.color, d.sketch.thick) = (old.sketch.tool, old.sketch.color, old.sketch.thick);
                }
                d.picture = Some(Bitmap::new(p.w, p.h, p.bgra));
                self.st.drawing = Some(d);
            }
        }
        self.drop_shot();
        self.open(What::Sketch, Some(monitor), None);
    }
    /// The panel is gone. The large picture goes too, but not what was drawn.
    pub fn sketch_leave(&mut self) {
        if let Some(d) = &mut self.st.drawing {
            d.sketch.lift();
            d.picture = None;
        }
    }
    pub fn draw_outside(&mut self, path: String) {
        self.expect();
        self.close(false);
        self.drop_shot();
        util::thread("edit", move || {
            apps::draw_on(&path);
        });
    }

    /// The button went down on the picture, which is at `r`.
    pub fn sketch_press(&mut self, r: Rect, x: f32, y: f32) {
        let Some(d) = &mut self.st.drawing else { return };
        d.sketch.press(on(d, r, x, y));
        let writes = d.sketch.tool == Tool::Text;
        self.st.drafts.insert(Field::Sketch, TextBox::default());
        self.set_field(writes.then_some(Field::Sketch));
        self.dirty |= topic::VIEW;
    }
    pub fn sketch_drag(&mut self, r: Rect, x: f32, y: f32) {
        let Some(d) = &mut self.st.drawing else { return };
        d.sketch.drag(on(d, r, x, y));
        self.dirty |= topic::VIEW;
    }
    /// The button is up. Words go on until something else is done.
    pub fn sketch_lift(&mut self) {
        if let Some(d) = self.st.drawing.as_mut().filter(|d| d.sketch.writing().is_none()) {
            d.sketch.lift();
            self.dirty |= topic::VIEW;
        }
    }
    pub fn sketch_written(&mut self) {
        let text = self.st.draft(Field::Sketch).to_string();
        if let Some(d) = &mut self.st.drawing {
            d.sketch.write(&text);
            self.dirty |= topic::VIEW;
        }
    }
    /// The words that are being written are done.
    fn sketch_rest(&mut self) {
        if let Some(d) = &mut self.st.drawing {
            d.sketch.lift();
        }
        self.set_field(None);
        self.dirty |= topic::VIEW;
    }
    pub fn sketch_do(&mut self, a: Draw) {
        self.sketch_rest();
        let Some(d) = &mut self.st.drawing else { return };
        let s = &mut d.sketch;
        match a {
            Draw::Here => {}
            Draw::With(t) => s.tool = t,
            Draw::Color(i) => s.color = i,
            Draw::Thick(i) => s.thick = i,
            Draw::Undo => s.undo(),
            Draw::Redo => s.redo(),
            Draw::Copy | Draw::Save | Draw::Words => self.sketch_done(a),
        }
    }
    /// The keyboard while drawing; `false` when the key means nothing here.
    pub fn sketch_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if self.panel() != Some(&What::Sketch) {
            return false;
        }
        let writes = self.st.field == Some(Field::Sketch);
        match k {
            VK_ESCAPE | VK_RETURN if writes => self.sketch_rest(),
            // While words are written these belong to them.
            VK_C if ctrl && !writes => self.sketch_do(Draw::Copy),
            VK_S if ctrl => self.sketch_do(Draw::Save),
            VK_Z if ctrl => self.sketch_do(if shift { Draw::Redo } else { Draw::Undo }),
            VK_Y if ctrl => self.sketch_do(Draw::Redo),
            _ => return false,
        }
        true
    }

    /// The picture with everything on it.
    fn sketched(&self, d: &Drawing, only_hidden: bool) -> Option<Pixels> {
        let b = d.picture.as_ref()?;
        let s = if only_hidden { d.sketch.only_hidden() } else { d.sketch.clone() };
        if s.marks.is_empty() {
            return Some(Pixels { w: b.w, h: b.h, bgra: b.bgra.clone() });
        }
        let bgra = self.gfx.offscreen(b.w, b.h, 1.0, |p| {
            p.image(b, p.area(), 0.0, 1.0);
            sketch::marks(p, &s, &d.squares);
        });
        Some(Pixels { w: b.w, h: b.h, bgra: bgra.ok()? })
    }
    fn sketch_done(&mut self, how: Draw) {
        let Some(p) = self.st.drawing.as_ref().and_then(|d| self.sketched(d, how == Draw::Words)) else {
            return self.say(tr("That did not work"), "");
        };
        self.close(true);
        match how {
            Draw::Words => jobs::read_words(&self.link, jobs::Source::Pixels(p), None),
            Draw::Save => jobs::save_picture(&self.link, p, self.run.hands_off),
            _ => jobs::drawn(&self.link, p),
        }
    }
    /// The finished picture is in a file: copy it, and have it in the pill to be dragged somewhere.
    pub fn drawn(&mut self, c: Option<Copied>) {
        let Some(c) = c else { return self.say(tr("That did not work"), "") };
        if !self.put(&c.kind) {
            return;
        }
        self.keep_as(c.kind, c.picture);
        let id = self.st.stash.items.first().map(|i| i.id);
        if let (Some(id), Some(p)) = (id, c.small) {
            self.offer(id, p);
        }
        if self.st.shot.map(|s| s.id) != id {
            self.say(tr("Copied"), "");
        }
    }
    pub fn picture_saved(&mut self, r: Result<String, String>) {
        match r {
            Ok(p) => {
                self.say("Saved", "With your screenshots. Click to show it");
                if let Some(t) = &mut self.st.toast {
                    t.to = To::File(p);
                }
            }
            Err(e) => self.say(tr("That did not work"), &e),
        }
    }

    // The words in a picture.

    pub fn read_words(&mut self, path: String) {
        self.close(true);
        jobs::read_words(&self.link, jobs::Source::File(path), None);
    }
    /// Let the user choose a part of the screen, for the words in it.
    pub fn read_screen(&mut self, at: crate::acts::At) {
        self.reading = Some(Instant::now());
        self.act(Act::Url("ms-screenclip:".into()), at);
    }
    /// Whether this screenshot was only taken for its words.
    pub fn for_words(&mut self) -> bool {
        let Some(t) = self.reading.take() else { return false };
        // The keys for a screenshot were pressed since then: that one is meant to be a picture.
        let changed = keys::since_snip().is_some_and(|s| s < t.elapsed().as_secs());
        let yes = t.elapsed() < PATIENCE && !changed;
        if yes {
            self.read = Some(Instant::now());
        }
        yes
    }
    pub fn words_came(&mut self, w: Words) {
        let found = w.found.as_ref().is_ok_and(|t| !t.is_empty());
        if let Some(c) = w.from {
            if let StashKind::Image(p) = &c.kind {
                let known = self.st.stash.items.iter().any(|i| i.face() == Some(p));
                if (found || !self.st.cfg.feeds.clipboard) && !known {
                    // Nobody asked for the picture itself.
                    self.forget_pictures(vec![p.clone()]);
                } else if !found {
                    self.keep_as(c.kind, c.picture);
                }
            }
        }
        match w.found {
            Ok(t) if t.is_empty() => self.say("No words found", "There seems to be no text in this picture"),
            Ok(t) => {
                let k = StashKind::Text(t.clone());
                if self.put(&k) {
                    if self.st.cfg.feeds.clipboard {
                        self.keep(k);
                    }
                    self.say("Text copied", &t.split_whitespace().collect::<Vec<_>>().join(" "));
                }
            }
            Err(e) => self.say("Windows could not read it", &e),
        }
    }
}

/// A place on the desktop as one on the picture.
fn on(d: &Drawing, r: Rect, x: f32, y: f32) -> (f32, f32) {
    ((x - r.x) / r.w.max(1.0) * d.sketch.w, (y - r.y) / r.h.max(1.0) * d.sketch.h)
}

/// What the pointer looks like over it.
pub fn shape(a: &Act) -> win::Shape {
    match a {
        Act::Draw(Draw::Here) => win::Shape::Cross,
        _ => win::Shape::Arrow,
    }
}
/// Where the drawing panel can be: only over the pill.
pub fn is_canvas(slot: Slot, a: &Act) -> bool {
    !matches!(slot, Slot::Menu) && matches!(a, Act::Draw(Draw::Here))
}
