//! What is drawn on a picture: strokes, arrows, boxes, words, and places nobody is to see.
//! All places are in pixels of the picture, whatever size it is shown in.
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Marker,
    Arrow,
    Box,
    Text,
    /// Covers what is there with large squares.
    Hide,
}
impl Tool {
    pub const ALL: [Tool; 6] = [Tool::Pen, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Text, Tool::Hide];
}

pub const COLORS: [u32; 7] = [0xff3b30, 0xff9500, 0xffd60a, 0x34c759, 0x0a84ff, 0xffffff, 0x000000];
/// Thin, middle, thick.
pub const SIZES: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    /// One of `COLORS`.
    pub color: usize,
    /// Of the line, or the height of the letters.
    pub size: f32,
    /// All of a stroke, both ends of the others, the top left corner of a text.
    pub points: Vec<(f32, f32)>,
    pub text: String,
}
impl Mark {
    /// The box around its first and its last point.
    pub fn span(&self) -> Rect {
        let (Some(a), Some(b)) = (self.points.first(), self.points.last()) else { return Rect::default() };
        rect(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
    }
    /// What it covers, in whole pixels, so that nothing shines through at the edges.
    pub fn cover(&self) -> Rect {
        let s = self.span();
        let (x, y) = (s.x.floor(), s.y.floor());
        rect(x, y, s.right().ceil() - x, s.bottom().ceil() - y)
    }
    /// The two ends of the head of an arrow, on both sides of its tip.
    pub fn head(&self) -> Option<[(f32, f32); 2]> {
        let (a, b) = (self.points.first()?, self.points.last()?);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if len <= 0.0 {
            return None;
        }
        // Not longer than half of a short arrow.
        let h = (self.size * 4.5).min(len * 0.5);
        let (ux, uy) = (dx / len * h, dy / len * h);
        let (s, c) = 0.55f32.sin_cos();
        Some([(b.0 - ux * c + uy * s, b.1 - uy * c - ux * s), (b.0 - ux * c - uy * s, b.1 - uy * c + ux * s)])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sketch {
    /// The size of the picture.
    pub w: f32,
    pub h: f32,
    pub marks: Vec<Mark>,
    undone: Vec<Mark>,
    pub tool: Tool,
    pub color: usize,
    pub thick: usize,
    /// The last mark is still being made: under the pointer, or by the keyboard.
    live: bool,
}

impl Sketch {
    pub fn new(w: u32, h: u32) -> Self {
        Self { w: w as f32, h: h as f32, marks: vec![], undone: vec![], tool: Tool::Arrow, color: 0, thick: 1, live: false }
    }
    /// Lines look the same on large and on small pictures.
    fn unit(&self) -> f32 {
        (self.w.max(self.h) / 1100.0).clamp(1.0, 6.0)
    }
    fn size(&self) -> f32 {
        let k = [0.6, 1.0, 1.8][self.thick.min(SIZES - 1)];
        k * self.unit()
            * match self.tool {
                Tool::Pen | Tool::Arrow | Tool::Box | Tool::Hide => 4.5,
                Tool::Marker => 20.0,
                Tool::Text => 26.0,
            }
    }
    /// How large the squares are that hide something: larger than letters usually are.
    pub fn square(&self) -> f32 {
        (self.w.max(self.h) / 60.0).max(24.0).round()
    }
    /// How many squares the picture is wide and high.
    pub fn squares(&self) -> (u32, u32) {
        ((self.w / self.square()).ceil().max(1.0) as u32, (self.h / self.square()).ceil().max(1.0) as u32)
    }
    fn inside(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x.clamp(0.0, self.w), y.clamp(0.0, self.h))
    }

    pub fn press(&mut self, at: (f32, f32)) {
        self.lift();
        let p = self.inside(at);
        self.marks.push(Mark { tool: self.tool, color: self.color.min(COLORS.len() - 1), size: self.size(), points: vec![p], text: String::new() });
        self.live = true;
    }
    pub fn drag(&mut self, at: (f32, f32)) {
        let (p, near) = (self.inside(at), self.unit() * 1.5);
        let Some(m) = self.marks.last_mut().filter(|_| self.live) else { return };
        match m.tool {
            Tool::Text => {}
            Tool::Pen | Tool::Marker => {
                if m.points.last().is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) >= near) {
                    m.points.push(p);
                }
            }
            _ => {
                m.points.truncate(1);
                m.points.push(p);
            }
        }
    }
    /// The mark is finished. One that is too small to have been meant is gone again.
    pub fn lift(&mut self) {
        if !std::mem::take(&mut self.live) {
            return;
        }
        let least = self.unit() * 4.0;
        let meant = self.marks.last().is_some_and(|m| match m.tool {
            Tool::Pen | Tool::Marker => true,
            Tool::Text => !m.text.trim().is_empty(),
            Tool::Arrow | Tool::Box => m.span().w.hypot(m.span().h) >= least,
            Tool::Hide => m.span().w >= least && m.span().h >= least,
        });
        if meant {
            self.undone.clear();
        } else {
            self.marks.pop();
        }
    }
    /// The words that are being written, while they are.
    pub fn writing(&self) -> Option<&Mark> {
        self.marks.last().filter(|m| self.live && m.tool == Tool::Text)
    }
    pub fn write(&mut self, text: &str) {
        if self.writing().is_some() {
            if let Some(m) = self.marks.last_mut() {
                m.text = text.into();
            }
        }
    }

    pub fn undo(&mut self) {
        self.lift();
        self.undone.extend(self.marks.pop());
    }
    pub fn redo(&mut self) {
        self.lift();
        self.marks.extend(self.undone.pop());
    }
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
    /// The same picture with nothing on it but what is hidden: that must not be read either.
    pub fn only_hidden(&self) -> Sketch {
        let mut s = self.clone();
        s.marks.retain(|m| m.tool == Tool::Hide);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draw(s: &mut Sketch, t: Tool, from: (f32, f32), to: (f32, f32)) {
        s.tool = t;
        s.press(from);
        s.drag(((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0));
        s.drag(to);
        s.lift();
    }
    #[test]
    fn marks_come_and_go() {
        let mut s = Sketch::new(800, 600);
        draw(&mut s, Tool::Pen, (10.0, 10.0), (50.0, 60.0));
        draw(&mut s, Tool::Box, (100.0, 90.0), (40.0, 20.0));
        assert_eq!((s.marks[0].points.len(), s.marks[1].points.len()), (3, 2));
        assert_eq!(s.marks[1].span(), rect(40.0, 20.0, 60.0, 70.0));
        // A click that slipped is no box, but it is a dot.
        draw(&mut s, Tool::Box, (10.0, 10.0), (11.0, 11.0));
        draw(&mut s, Tool::Hide, (10.0, 10.0), (200.0, 11.0));
        assert_eq!(s.marks.len(), 2);
        draw(&mut s, Tool::Pen, (10.0, 10.0), (10.0, 10.0));
        assert_eq!(s.marks.len(), 3);
        s.undo();
        s.undo();
        assert!(s.marks.len() == 1 && s.can_redo());
        s.redo();
        assert_eq!(s.marks[1].tool, Tool::Box);
        // Something new, and there is nothing left to bring back.
        draw(&mut s, Tool::Arrow, (0.0, 0.0), (90.0, 0.0));
        assert!(!s.can_redo() && s.marks.len() == 3);
        for _ in 0..9 {
            s.undo();
        }
        assert!(s.marks.is_empty());
    }
    #[test]
    fn a_slip_does_not_lose_what_can_be_brought_back() {
        let mut s = Sketch::new(800, 600);
        draw(&mut s, Tool::Pen, (10.0, 10.0), (50.0, 60.0));
        s.undo();
        draw(&mut s, Tool::Box, (10.0, 10.0), (11.0, 11.0));
        assert!(s.can_redo());
    }
    #[test]
    fn nothing_leaves_the_picture() {
        let mut s = Sketch::new(100, 50);
        draw(&mut s, Tool::Hide, (-20.0, -9.0), (500.0, 500.0));
        assert_eq!(s.marks[0].cover(), rect(0.0, 0.0, 100.0, 50.0));
        s.press((40.4, 10.2));
        s.drag((60.1, 30.7));
        assert_eq!(s.marks[1].cover(), rect(40.0, 10.0, 21.0, 21.0));
    }
    #[test]
    fn words_are_kept_only_if_there_are_any() {
        let mut s = Sketch::new(800, 600);
        s.tool = Tool::Text;
        s.write("nowhere");
        s.press((10.0, 10.0));
        assert!(s.writing().is_some());
        s.write("  ");
        s.press((90.0, 90.0));
        s.write("Here");
        s.drag((300.0, 300.0));
        s.lift();
        assert!(s.writing().is_none());
        s.write("too late");
        assert_eq!(s.marks.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Here"]);
        assert_eq!(s.marks[0].points, [(90.0, 90.0)]);
    }
    #[test]
    fn the_head_of_an_arrow_points_the_right_way() {
        let mut s = Sketch::new(800, 600);
        draw(&mut s, Tool::Arrow, (0.0, 100.0), (200.0, 100.0));
        let [a, b] = s.marks[0].head().unwrap();
        assert!(a.0 < 200.0 && a.0 > 150.0 && (a.0 - b.0).abs() < 0.01);
        assert!((a.1 + b.1 - 200.0).abs() < 0.01 && (a.1 - b.1).abs() > 5.0);
        assert_eq!(Mark { points: vec![(5.0, 5.0)], ..s.marks[0].clone() }.head(), None);
    }
    #[test]
    fn squares_cover_letters_and_the_whole_picture() {
        for (w, h) in [(1, 1), (300, 20), (1920, 1080), (3840, 2160), (9000, 400)] {
            let s = Sketch::new(w, h);
            let (x, y) = s.squares();
            assert!(s.square() >= 24.0 && x as f32 * s.square() >= s.w && y as f32 * s.square() >= s.h, "{w}x{h}");
        }
    }
    #[test]
    fn reading_does_not_look_behind_what_is_hidden() {
        let mut s = Sketch::new(800, 600);
        draw(&mut s, Tool::Hide, (10.0, 10.0), (90.0, 90.0));
        draw(&mut s, Tool::Box, (10.0, 10.0), (90.0, 90.0));
        assert_eq!(s.only_hidden().marks, s.marks[..1]);
    }
}
