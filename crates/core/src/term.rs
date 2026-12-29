//! What a terminal shows: programs write text and signs that move, colour and erase, and this keeps the picture.
use crate::color::{rgb, Color};
use std::collections::VecDeque;

/// Lines that have left at the top and can still be looked at.
const KEPT: usize = 1500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ink {
    /// Whatever text looks like here.
    #[default]
    Usual,
    Index(u8),
    Rgb(u32),
}
impl Ink {
    /// `dark`: for a dark background.
    pub fn color(self, dark: bool) -> Option<Color> {
        const DARK: [u32; 16] = [0x5b6078, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xcdd6f4, 0x7f849c, 0xff9db5, 0xb8f0b3, 0xffecb8, 0xa3c5ff, 0xffd2f0, 0xaaf2e6, 0xffffff];
        const LIGHT: [u32; 16] = [0x1e1e2e, 0xc01c3c, 0x2f7d28, 0x8f5a00, 0x1e58d8, 0x9b2fae, 0x0e7680, 0x5c5f77, 0x4c4f69, 0xd20f39, 0x388e2e, 0xa86a00, 0x2f6bea, 0xb347c4, 0x148a96, 0x2b2d3a];
        Some(rgb(match self {
            Ink::Usual => return None,
            Ink::Rgb(c) => c,
            Ink::Index(i @ 0..16) => (if dark { DARK } else { LIGHT })[i as usize],
            // A cube of colours, and then greys.
            Ink::Index(i @ 16..232) => {
                let i = i as u32 - 16;
                let v = |n: u32| if n == 0 { 0 } else { 55 + 40 * n };
                v(i / 36) << 16 | v(i / 6 % 6) << 8 | v(i % 6)
            }
            Ink::Index(i) => (8 + 10 * (i as u32 - 232)) * 0x010101,
        }))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    pub ink: Ink,
    pub paper: Ink,
    pub bold: bool,
    pub faint: bool,
    pub under: bool,
    /// Ink and paper have changed places.
    pub turned: bool,
}
/// `'\0'` is the second half of a wide sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub c: char,
    pub pen: Pen,
}
const BLANK: Cell = Cell { c: ' ', pen: Pen { ink: Ink::Usual, paper: Ink::Usual, bold: false, faint: false, under: false, turned: false } };
type Line = Vec<Cell>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mode {
    #[default]
    Text,
    Escape,
    /// After an escape and one of `( ) * +`: one sign more.
    Charset,
    Control,
    /// A title or a link, up to its end.
    Words,
    WordsEscape,
}

pub struct Term {
    pub w: usize,
    pub h: usize,
    lines: Vec<Line>,
    /// The usual screen, while a program has one of its own.
    other: Option<(Vec<Line>, (usize, usize))>,
    pub back: VecDeque<Line>,
    pub x: usize,
    pub y: usize,
    /// The line is full, and the next sign begins another.
    full: bool,
    pen: Pen,
    saved: (usize, usize, Pen),
    top: usize,
    bottom: usize,
    pub cursor: bool,
    /// The arrow keys are to be sent in their other form.
    pub app_keys: bool,
    pub paste_marks: bool,
    pub title: String,
    /// What a program has asked for and is to be sent back.
    pub reply: String,
    mode: Mode,
    args: String,
    words: String,
    /// The beginning of a sign that has not arrived whole.
    bytes: Vec<u8>,
}

impl Term {
    pub fn new(w: usize, h: usize) -> Term {
        let (w, h) = (w.max(2), h.max(2));
        Term {
            w,
            h,
            lines: vec![vec![BLANK; w]; h],
            other: None,
            back: VecDeque::new(),
            x: 0,
            y: 0,
            full: false,
            pen: Pen::default(),
            saved: Default::default(),
            top: 0,
            bottom: h - 1,
            cursor: true,
            app_keys: false,
            paste_marks: false,
            title: String::new(),
            reply: String::new(),
            mode: Mode::Text,
            args: String::new(),
            words: String::new(),
            bytes: vec![],
        }
    }
    /// A program uses the whole screen for itself.
    pub fn own_screen(&self) -> bool {
        self.other.is_some()
    }
    /// All that can be looked at: what has left at the top, and then the screen.
    pub fn count(&self) -> usize {
        self.above() + self.h
    }
    fn above(&self) -> usize {
        if self.own_screen() {
            0
        } else {
            self.back.len()
        }
    }
    pub fn line(&self, i: usize) -> &[Cell] {
        let n = self.above();
        if i < n {
            &self.back[i]
        } else {
            self.lines.get(i - n).map_or(&[], |l| l)
        }
    }
    /// In which of these lines the cursor is.
    pub fn cursor_line(&self) -> usize {
        self.above() + self.y
    }
    /// The text of a line without the spaces at its end.
    pub fn text(&self, i: usize) -> String {
        self.line(i).iter().filter(|c| c.c != '\0').map(|c| c.c).collect::<String>().trim_end().to_string()
    }

    pub fn write(&mut self, bytes: &[u8]) {
        let mut all = std::mem::take(&mut self.bytes);
        all.extend_from_slice(bytes);
        let mut rest = &all[..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(s) => {
                    s.chars().for_each(|c| self.sign(c));
                    return;
                }
                Err(e) => {
                    let (good, bad) = rest.split_at(e.valid_up_to());
                    std::str::from_utf8(good).unwrap_or("").chars().for_each(|c| self.sign(c));
                    match e.error_len() {
                        // The rest of it is still to come.
                        None => {
                            self.bytes = bad.to_vec();
                            return;
                        }
                        Some(n) => {
                            self.sign('\u{fffd}');
                            rest = &bad[n..];
                        }
                    }
                }
            }
        }
    }

    fn sign(&mut self, c: char) {
        match self.mode {
            Mode::Text => match c {
                '\x1b' => self.mode = Mode::Escape,
                _ if c < ' ' || c == '\x7f' => self.command(c),
                _ => self.put(c),
            },
            Mode::Escape => {
                self.mode = Mode::Text;
                match c {
                    '[' => {
                        self.args.clear();
                        self.mode = Mode::Control;
                    }
                    ']' | 'P' | '_' | '^' | 'X' => {
                        self.words.clear();
                        self.mode = Mode::Words;
                    }
                    '(' | ')' | '*' | '+' | '#' | '%' => self.mode = Mode::Charset,
                    '7' => self.saved = (self.x, self.y, self.pen),
                    '8' => self.restore(),
                    'D' => self.down(),
                    'E' => {
                        self.x = 0;
                        self.down();
                    }
                    'M' => {
                        self.full = false;
                        if self.y == self.top {
                            self.scroll_down(self.top, 1)
                        } else {
                            self.y = self.y.saturating_sub(1)
                        }
                    }
                    'c' => {
                        let back = std::mem::take(&mut self.back);
                        *self = Term { back, ..Term::new(self.w, self.h) };
                    }
                    _ => {}
                }
            }
            Mode::Charset => self.mode = Mode::Text,
            Mode::Control => match c {
                '\x1b' => self.mode = Mode::Escape,
                '\x18' | '\x1a' => self.mode = Mode::Text,
                _ if c < ' ' => self.command(c),
                '@'..='~' => {
                    self.mode = Mode::Text;
                    let args = std::mem::take(&mut self.args);
                    self.control(c, &args);
                }
                _ if self.args.len() < 200 => self.args.push(c),
                _ => {}
            },
            Mode::Words => match c {
                '\x07' => self.words_end(),
                '\x1b' => self.mode = Mode::WordsEscape,
                _ if self.words.len() < 2000 => self.words.push(c),
                _ => {}
            },
            Mode::WordsEscape => {
                self.words_end();
                if c != '\\' {
                    self.mode = Mode::Escape;
                    self.sign(c);
                }
            }
        }
    }
    fn words_end(&mut self) {
        self.mode = Mode::Text;
        if let Some(t) = self.words.strip_prefix("0;").or(self.words.strip_prefix("2;")) {
            self.title = t.chars().filter(|c| !c.is_control()).take(100).collect();
        }
    }
    fn command(&mut self, c: char) {
        match c {
            '\r' => (self.x, self.full) = (0, false),
            '\n' | '\x0b' | '\x0c' => self.down(),
            '\x08' => (self.x, self.full) = (self.x.saturating_sub(1), false),
            '\t' => (self.x, self.full) = (((self.x / 8 + 1) * 8).min(self.w - 1), false),
            _ => {}
        }
    }
    fn blank(&self) -> Cell {
        // What is erased takes on the paper in use.
        Cell { c: ' ', pen: Pen { paper: self.pen.paper, ..Pen::default() } }
    }
    fn put(&mut self, c: char) {
        let wide = match width(c) {
            0 => return,
            n => n == 2,
        };
        if self.full || wide && self.x + 1 >= self.w {
            self.x = 0;
            self.down();
        }
        let (x, y) = (self.x, self.y);
        let line = &mut self.lines[y];
        // Half of a wide sign is none.
        if line[x].c == '\0' && x > 0 {
            line[x - 1].c = ' ';
        }
        let end = x + 1 + wide as usize;
        if line.get(end).is_some_and(|n| n.c == '\0') {
            line[end].c = ' ';
        }
        line[x] = Cell { c, pen: self.pen };
        if wide {
            line[x + 1] = Cell { c: '\0', pen: self.pen };
        }
        self.full = end >= self.w;
        self.x = end.min(self.w - 1);
    }
    fn down(&mut self) {
        self.full = false;
        if self.y == self.bottom {
            self.scroll_up(self.top, 1, true);
        } else if self.y + 1 < self.h {
            self.y += 1;
        }
    }
    /// `keep`: what leaves at the very top can still be looked at.
    fn scroll_up(&mut self, from: usize, n: usize, keep: bool) {
        for _ in 0..n.min(self.bottom + 1 - from) {
            let gone = self.lines.remove(from);
            self.lines.insert(self.bottom, vec![self.blank(); self.w]);
            if keep && from == 0 && self.other.is_none() {
                self.back.push_back(gone);
                if self.back.len() > KEPT {
                    self.back.pop_front();
                }
            }
        }
    }
    fn scroll_down(&mut self, from: usize, n: usize) {
        for _ in 0..n.min(self.bottom + 1 - from) {
            self.lines.remove(self.bottom);
            self.lines.insert(from, vec![self.blank(); self.w]);
        }
    }
    fn restore(&mut self) {
        (self.x, self.y, self.pen) = self.saved;
        self.full = false;
    }
    fn go(&mut self, x: usize, y: usize) {
        (self.x, self.y, self.full) = (x.min(self.w - 1), y.min(self.h - 1), false);
    }

    fn control(&mut self, c: char, args: &str) {
        let private = args.starts_with(['?', '>', '=', '<']);
        let all: Vec<usize> = args.trim_start_matches(['?', '>', '=', '<']).split(';').map(|a| a.trim_end_matches([' ', '!', '"', '$']).parse::<usize>().unwrap_or(0).min(9999)).collect();
        let n = |i: usize| all.get(i).copied().unwrap_or(0);
        let some = |i: usize| n(i).max(1);
        let (x, y) = (self.x, self.y);
        let blank = self.blank();
        match c {
            'h' | 'l' if private => all.iter().for_each(|m| self.switch(*m, c == 'h')),
            'c' if args.is_empty() || args == "0" => self.reply += "\x1b[?1;2c",
            'n' if args == "6" => self.reply += &format!("\x1b[{};{}R", y + 1, x + 1),
            'n' if args == "5" => self.reply += "\x1b[0n",
            _ if private => {}
            'A' => self.go(x, if y >= self.top { y.saturating_sub(some(0)).max(self.top) } else { y.saturating_sub(some(0)) }),
            'B' | 'e' => self.go(x, if y <= self.bottom { (y + some(0)).min(self.bottom) } else { y + some(0) }),
            'C' | 'a' => self.go(x + some(0), y),
            'D' => self.go(x.saturating_sub(some(0)), y),
            'E' => self.go(0, (y + some(0)).min(self.bottom)),
            'F' => self.go(0, y.saturating_sub(some(0))),
            'G' | '`' => self.go(some(0) - 1, y),
            'd' => self.go(x, some(0) - 1),
            'H' | 'f' => self.go(some(1) - 1, some(0) - 1),
            'J' => {
                let (from, to) = match n(0) {
                    0 => (y * self.w + x, self.h * self.w),
                    1 => (0, y * self.w + x + 1),
                    2 => (0, self.h * self.w),
                    3 => {
                        self.back.clear();
                        return;
                    }
                    _ => return,
                };
                (from..to).for_each(|i| self.lines[i / self.w][i % self.w] = blank);
                self.full = false;
            }
            'K' => {
                let r = match n(0) {
                    0 => x..self.w,
                    1 => 0..x + 1,
                    _ => 0..self.w,
                };
                self.lines[y][r].fill(blank);
                self.full = false;
            }
            'X' => {
                let to = (x + some(0)).min(self.w);
                self.lines[y][x..to].fill(blank);
            }
            '@' => {
                let k = some(0).min(self.w - x);
                self.lines[y][x..].rotate_right(k);
                self.lines[y][x..x + k].fill(blank);
            }
            'P' => {
                let k = some(0).min(self.w - x);
                self.lines[y][x..].rotate_left(k);
                let from = self.w - k;
                self.lines[y][from..].fill(blank);
            }
            'L' if (self.top..=self.bottom).contains(&y) => self.scroll_down(y, some(0)),
            'M' if (self.top..=self.bottom).contains(&y) => self.scroll_up(y, some(0), false),
            'S' => self.scroll_up(self.top, some(0), true),
            'T' => self.scroll_down(self.top, some(0)),
            'r' => {
                let (a, b) = (some(0) - 1, if n(1) == 0 { self.h } else { n(1).min(self.h) } - 1);
                (self.top, self.bottom) = if a < b { (a, b) } else { (0, self.h - 1) };
                self.go(0, 0);
            }
            's' => self.saved = (x, y, self.pen),
            'u' => self.restore(),
            'm' => self.colour(args),
            _ => {}
        }
    }
    fn switch(&mut self, mode: usize, on: bool) {
        match mode {
            1 => self.app_keys = on,
            25 => self.cursor = on,
            2004 => self.paste_marks = on,
            47 | 1047 | 1049 if on && self.other.is_none() => {
                let lines = std::mem::replace(&mut self.lines, vec![vec![BLANK; self.w]; self.h]);
                self.other = Some((lines, (self.x, self.y)));
            }
            47 | 1047 | 1049 if !on => {
                if let Some((lines, (x, y))) = self.other.take() {
                    self.lines = lines;
                    (self.top, self.bottom) = (0, self.h - 1);
                    self.go(x, y);
                }
            }
            _ => {}
        }
    }
    fn colour(&mut self, args: &str) {
        // Some write the parts of one colour with colons.
        let all: Vec<u32> = args.split([';', ':']).map(|a| a.parse().unwrap_or(0)).collect();
        let mut i = 0;
        while i < all.len() {
            let p = &mut self.pen;
            match all[i] {
                0 => *p = Pen::default(),
                1 => p.bold = true,
                2 => p.faint = true,
                4 => p.under = true,
                7 => p.turned = true,
                22 => (p.bold, p.faint) = (false, false),
                24 => p.under = false,
                27 => p.turned = false,
                n @ 30..=37 => p.ink = Ink::Index(n as u8 - 30),
                n @ 40..=47 => p.paper = Ink::Index(n as u8 - 40),
                n @ 90..=97 => p.ink = Ink::Index(n as u8 - 82),
                n @ 100..=107 => p.paper = Ink::Index(n as u8 - 92),
                39 => p.ink = Ink::Usual,
                49 => p.paper = Ink::Usual,
                n @ (38 | 48) => {
                    let (ink, used) = match all.get(i + 1) {
                        Some(5) => (all.get(i + 2).map(|c| Ink::Index((*c).min(255) as u8)), 2),
                        Some(2) => (all.get(i + 2..i + 5).map(|c| Ink::Rgb(c[0].min(255) << 16 | c[1].min(255) << 8 | c[2].min(255))), 4),
                        _ => (None, 0),
                    };
                    if let Some(ink) = ink {
                        *(if n == 38 { &mut p.ink } else { &mut p.paper }) = ink;
                    }
                    i += used;
                }
                _ => {}
            }
            i += 1;
        }
    }
}

/// How many places a sign takes.
fn width(c: char) -> usize {
    match c as u32 {
        0x300..=0x36f | 0x200b..=0x200f | 0x20d0..=0x20ff | 0xfe00..=0xfe0f | 0xfeff | 0xe0100..=0xe01ef => 0,
        0x1100..=0x115f
        | 0x2e80..=0x303e
        | 0x3041..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f
        | 0xff00..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1f64f
        | 0x1f680..=0x1f6ff
        | 0x1f900..=0x1f9ff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
}
/// What a program is sent for a key that is not a sign. `mods`: Shift, Alt and Ctrl.
pub fn key(k: Key, mods: (bool, bool, bool), app: bool) -> String {
    let m = 1 + mods.0 as u8 + 2 * mods.1 as u8 + 4 * mods.2 as u8;
    let letter = |l: char| {
        if m > 1 {
            format!("\x1b[1;{m}{l}")
        } else if app {
            format!("\x1bO{l}")
        } else {
            format!("\x1b[{l}")
        }
    };
    let tilde = |n: u8| if m > 1 { format!("\x1b[{n};{m}~") } else { format!("\x1b[{n}~") };
    match k {
        Key::Up => letter('A'),
        Key::Down => letter('B'),
        Key::Right => letter('C'),
        Key::Left => letter('D'),
        Key::Home => letter('H'),
        Key::End => letter('F'),
        Key::Insert => tilde(2),
        Key::Delete => tilde(3),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F(n @ 1..=4) => {
            let l = (b'O' + n) as char;
            if m > 1 {
                format!("\x1b[1;{m}{l}")
            } else {
                format!("\x1bO{l}")
            }
        }
        Key::F(n) => tilde(match n {
            5 => 15,
            6..=10 => 11 + n,
            11 | 12 => 12 + n,
            _ => return String::new(),
        }),
    }
}
/// Pasted text: lines end the way the Enter key does, and nothing in it can pretend to be a key.
pub fn paste(text: &str, marks: bool) -> String {
    let t: String = text.replace("\r\n", "\r").replace('\n', "\r").chars().filter(|c| !c.is_control() || matches!(c, '\r' | '\t')).collect();
    if marks {
        format!("\x1b[200~{t}\x1b[201~")
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn after(w: usize, h: usize, s: &str) -> Term {
        let mut t = Term::new(w, h);
        t.write(s.as_bytes());
        t
    }
    fn screen(t: &Term) -> Vec<String> {
        (0..t.count()).map(|i| t.text(i)).collect()
    }
    #[test]
    fn text_wraps_and_scrolls_and_stays_to_be_read() {
        let t = after(5, 2, "hello!\r\nab");
        assert_eq!(screen(&t), ["hello", "!", "ab"]);
        assert_eq!((t.back.len(), t.x, t.y, t.cursor_line()), (1, 2, 1, 2));
        // A line that is just full does not begin the next one yet.
        assert_eq!(screen(&after(5, 2, "hello\r\nx")), ["hello", "x"]);
    }
    #[test]
    fn moving_and_erasing() {
        assert_eq!(screen(&after(8, 2, "abcdef\x1b[3D\x1b[K")), ["abc", ""]);
        assert_eq!(screen(&after(8, 2, "abcdef\x1b[1;2H\x1b[2P")), ["adef", ""]);
        assert_eq!(screen(&after(8, 2, "abc\x1b[1G\x1b[2@")), ["  abc", ""]);
        assert_eq!(screen(&after(8, 2, "abc\r\ndef\x1b[2J\x1b[Hx")), ["x", ""]);
        assert_eq!(screen(&after(8, 3, "a\r\nb\r\nc\x1b[1;2r\x1b[2;1H\n")), ["a", "b", "", "c"]);
        assert_eq!(screen(&after(8, 3, "a\r\nb\r\nc\x1b[1;1H\x1b[L")), ["", "a", "b"]);
        assert_eq!(screen(&after(8, 3, "a\r\nb\r\nc\x1b[1;1H\x1b[M")), ["b", "c", ""]);
    }
    #[test]
    fn colours() {
        let t = after(9, 1, "\x1b[1;31ma\x1b[38;5;200mb\x1b[48;2;1;2;3mc\x1b[0md\x1b[7;97me");
        let p: Vec<Pen> = t.line(0).iter().map(|c| c.pen).collect();
        assert_eq!((p[0].bold, p[0].ink, p[1].ink, p[2].paper), (true, Ink::Index(1), Ink::Index(200), Ink::Rgb(0x010203)));
        assert_eq!((p[3], p[4].turned, p[4].ink), (Pen::default(), true, Ink::Index(15)));
        assert_eq!(Ink::Usual.color(true), None);
        assert_eq!(Ink::Index(16).color(true), Some(rgb(0)));
        assert_eq!(Ink::Index(231).color(true), Some(rgb(0xffffff)));
        assert_eq!(Ink::Index(255).color(false), Some(rgb(0xeeeeee)));
    }
    #[test]
    fn a_program_with_a_screen_of_its_own_leaves_no_trace() {
        let mut t = after(6, 2, "shell\r\n$ \x1b[?1049h\x1b[?25lfull\r\n\r\n\r\nx");
        assert!(t.own_screen() && !t.cursor && t.count() == 2 && t.back.is_empty());
        t.write(b"\x1b[?1049l\x1b[?25hls");
        assert_eq!(screen(&t), ["shell", "$ ls"]);
    }
    #[test]
    fn questions_are_answered_and_titles_kept() {
        let t = after(9, 3, "\x1b]0;My \x07ab\x1b[6n\x1b[c\x1b]8;;https://a.b\x1b\\c");
        assert_eq!((t.title.as_str(), t.reply.as_str(), t.text(0).as_str()), ("My ", "\x1b[1;3R\x1b[?1;2c", "abc"));
    }
    #[test]
    fn signs_in_pieces_and_wide_ones() {
        let mut t = Term::new(5, 2);
        for b in "é日本x".as_bytes() {
            t.write(&[*b]);
        }
        assert_eq!(screen(&t), ["é日本", "x"]);
        t.write(b"\x1b[1;3H.");
        assert_eq!(t.text(0), "é .本");
        t.write(&[0xff, b'y']);
        assert_eq!(t.text(0), "é .\u{fffd}y");
    }
    #[test]
    fn garbage_does_no_harm() {
        let mut x = 12345u32;
        let mut t = Term::new(7, 4);
        let some = b"\x1b[]?;0123456789HJKLMPSTXrmhl@ABCDEFG\r\n\t\x08abc\xe6\x97\xa5\x07\\78cM(";
        for _ in 0..200_000 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            t.write(&[some[(x >> 16) as usize % some.len()]]);
            assert!(t.x < t.w && t.y < t.h && t.lines.len() == t.h && t.back.len() <= KEPT);
        }
        assert!(t.lines.iter().chain(&t.back).all(|l| l.len() == t.w));
    }
    #[test]
    fn keys_and_pasting() {
        let no = (false, false, false);
        assert_eq!((key(Key::Up, no, false), key(Key::Up, no, true), key(Key::Left, (false, false, true), true)), ("\x1b[A".into(), "\x1bOA".into(), "\x1b[1;5D".into()));
        assert_eq!(
            (key(Key::F(1), no, false), key(Key::F(5), no, false), key(Key::F(12), no, false), key(Key::Delete, no, false)),
            ("\x1bOP".into(), "\x1b[15~".into(), "\x1b[24~".into(), "\x1b[3~".into())
        );
        assert_eq!(paste("a\r\nb\x1b[201~\n", true), "\x1b[200~a\rb[201~\r\x1b[201~");
        assert_eq!(paste("a", false), "a");
    }
}
