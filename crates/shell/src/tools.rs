//! The helpers behind Win+Alt: workspaces, windows that share the screen, and the volume of one app.
//! What goes where is decided in `core/sets.rs` and `core/tile.rs`.
use crate::app::{file, App, Tick};
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Island, Layout, Tool};
use smooth_core::edit::TextBox;
use smooth_core::sets::{self, Set};
use smooth_core::store;
use smooth_core::tile::{self, Way};
use smooth_core::workspace::{Place, Shape, Spot};
use smooth_platform::{audio, keys, util, wins};
use std::collections::HashMap;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Between the windows that share a screen, in pixels at 100 %.
const GAP: f32 = 8.0;

/// Windows that share the screen.
#[derive(Default)]
pub struct Tiles {
    pub on: bool,
    /// By screen: whose turn it is.
    order: HashMap<isize, Vec<isize>>,
    /// Where each was before.
    back: Vec<(isize, Place, Shape)>,
    /// Where each was put.
    put: HashMap<isize, Place>,
    main: f32,
}

impl App {
    /// Tell the keyboard hook which keys are ours.
    pub fn tool_keys(&self, on: bool) -> bool {
        let t = &self.st.cfg.tools;
        let mut mask = 0;
        if on {
            for x in Tool::ALL.iter().filter(|x| t.on(**x)) {
                mask |= t.letter(*x).map_or(0, |c| keys::place(c as u16));
            }
            if t.on(Tool::Workspaces) {
                mask |= (1..=9).map(|n| keys::place(0x30 + n)).sum::<u64>();
            }
            if self.st.cfg.general.remember_apps {
                mask |= keys::place(0x30);
            }
        }
        keys::TOOLS.store(mask, std::sync::atomic::Ordering::Relaxed);
        let tiles = if on && t.tiling { 1 + u32::from(self.tiles.on) } else { 0 };
        keys::TILES.store(tiles, std::sync::atomic::Ordering::Relaxed);
        mask != 0 || tiles != 0
    }
    /// Win+Alt and a letter or number.
    pub fn tool_key(&mut self, vk: u16) -> Option<What> {
        match vk {
            0x30 => self.spaces_reopen(),
            0x31..=0x39 => self.set_open(vk as usize - 0x31),
            _ => {
                let t = &self.st.cfg.tools;
                return Tool::ALL.iter().copied().find(|x| t.on(*x) && t.letter(*x) == Some(vk as u8 as char)).map(What::Tool);
            }
        }
        None
    }
    pub fn do_it(&mut self, d: Do) {
        match d {
            Do::Tile => self.tile_toggle(),
            Do::Layout(l) => {
                self.set(|c| c.tools.layout = l);
                if self.tiles.on {
                    self.tile_all();
                } else {
                    self.tile_toggle();
                }
            }
            Do::SetOpen(i) => self.set_open(i),
            Do::SetMore(i) => {
                self.set_field(None);
                self.st.drafts.remove(&Field::SetPage);
                self.st.set_open = if self.st.set_open == Some(i) { None } else { Some(i) };
            }
            Do::SetSave => self.submit(Field::SetName),
            Do::SetUpdate(i) => {
                let spots = self.spots_now();
                let n = spots.len();
                if let Some(s) = self.st.sets.get_mut(i) {
                    s.spots = spots;
                    let name = s.name.clone();
                    self.sets_changed();
                    self.say(&format!("{name} is up to date"), &format!("{n} windows, each with its place"));
                }
            }
            Do::SetQuiet(i) => self.change_set(i, |s| s.quiet ^= true),
            Do::SetAlone(i) => self.change_set(i, |s| s.alone ^= true),
            Do::SetBar(i) => {
                self.change_set(i, |s| s.bar ^= true);
                self.dirty |= topic::APPS;
            }
            Do::SetPageDrop(i, k) => self.change_set(i, |s| {
                if k < s.pages.len() {
                    s.pages.remove(k);
                }
            }),
            Do::SetDrop(i, app) => self.change_set(i, |s| s.spots.retain(|x| x.app != app)),
            Do::SetDelete(i) => {
                if i < self.st.sets.len() {
                    self.st.sets.remove(i);
                    self.st.set_open = None;
                    self.sets_changed();
                }
            }
            Do::Letter(t) => {
                self.set_field(None);
                self.st.letter = if self.st.letter == Some(t) { None } else { Some(t) };
            }
            d => return self.desk_do(d),
        }
        self.dirty |= topic::TOOLS;
    }
    /// The letter that was asked for in the settings.
    pub fn letter_chosen(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some(t) = self.st.letter.take() else { return false };
        self.dirty |= topic::TOOLS;
        if (VK_A.0..=VK_Z.0).contains(&k.0) {
            let c = k.0 as u8 as char;
            // Whoever had it gets the one that is free now.
            self.set(|cfg| {
                let was = cfg.tools.letter(t);
                if let Some(other) = Tool::ALL.iter().copied().find(|x| *x != t && cfg.tools.letter(*x) == Some(c)) {
                    cfg.tools.letters.insert(other.id(), was.map(String::from).unwrap_or_default());
                }
                cfg.tools.letters.insert(t.id(), c.to_string());
            });
        }
        true
    }

    // Workspaces.

    pub fn sets_changed(&mut self) {
        if store::save(&file("workspaces.json"), &self.st.sets).is_err() {
            self.say("Workspaces could not be saved", "");
        }
        self.dirty |= topic::TOOLS | topic::APPS;
    }
    fn change_set(&mut self, i: usize, f: impl FnOnce(&mut Set)) {
        if let Some(s) = self.st.sets.get_mut(i) {
            f(s);
            self.sets_changed();
        }
    }
    pub fn set_save(&mut self, name: String) {
        if name.is_empty() {
            return;
        }
        if self.st.sets.len() >= sets::MOST {
            return self.say("There are nine already", "Delete one to make room, one for each number key");
        }
        let spots = self.spots_now();
        self.st.sets.push(Set { name, spots, ..Default::default() });
        self.st.set_open = Some(self.st.sets.len() - 1);
        self.st.drafts.insert(Field::SetName, TextBox::default());
        self.set_field(None);
        self.sets_changed();
    }
    pub fn set_page(&mut self, text: &str) {
        let Some(i) = self.st.set_open else { return };
        match sets::page(text) {
            Some(p) => {
                self.change_set(i, |s| {
                    if !s.pages.contains(&p) {
                        s.pages.push(p)
                    }
                });
                self.st.drafts.insert(Field::SetPage, TextBox::default());
                self.dirty |= topic::EDIT;
            }
            None if !text.is_empty() => self.say("That is not a web address", "Something like youtube.com"),
            None => {}
        }
    }
    /// The app that opens web pages, and its program.
    fn browser(&self) -> Option<(String, String)> {
        let exe = smooth_platform::apps::browser()?;
        let same = |a: &str| a.eq_ignore_ascii_case(&exe);
        let id = self.st.wins.iter().find(|w| same(&w.exe)).and_then(|w| self.st.owner.get(&w.hwnd).cloned());
        let id = id.or_else(|| self.st.apps.iter().find(|a| same(&a.target)).map(|a| a.id.clone()));
        Some((id.unwrap_or_else(|| exe.clone()), exe))
    }
    /// Open one: what is there goes to its place, the rest is started.
    pub fn set_open(&mut self, i: usize) {
        let Some(set) = self.st.sets.get(i).cloned() else {
            return self.say("There is no workspace with this number", "Press Win+Alt+W to make one");
        };
        self.close(false);
        if self.run.hands_off {
            return;
        }
        // The two would pull the windows in different directions.
        if self.tiles.on {
            self.tile_toggle();
        }
        let browser = self.browser();
        let open: Vec<(isize, &str)> = self.st.wins.iter().filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.as_str()))).collect();
        let plan = sets::plan(&set, &open, browser.as_ref().map(|b| b.0.as_str()));
        if set.alone {
            for h in &plan.rest {
                wins::minimize(*h);
            }
        }
        // The first is to be in front in the end.
        for (h, s) in plan.go.iter().rev() {
            wins::put(*h, s.place, s.shape);
            if s.shape != Shape::Minimized {
                wins::activate(*h);
            }
        }
        let pages = (!set.pages.is_empty()).then(|| (browser.unwrap_or_default(), set.pages.clone()));
        if self.st.quiet_set != set.quiet {
            // Only what a workspace has silenced is given a voice again by the next one.
            if set.quiet && self.st.cfg.alerts.do_not_disturb {
            } else {
                self.st.quiet_set = set.quiet;
                self.set(|c| c.alerts.do_not_disturb = set.quiet);
            }
        }
        self.spaces_start(plan.start, pages);
        let more = if set.quiet { "Notifications are silent" } else { "" };
        self.say(&set.name, more);
    }

    // Windows that share the screen.

    pub fn tile_key(&mut self, vk: u16) {
        let k = VIRTUAL_KEY(vk);
        let way = match k {
            VK_LEFT => Way::Left,
            VK_RIGHT => Way::Right,
            VK_UP => Way::Up,
            VK_DOWN => Way::Down,
            VK_G => return self.tile_toggle(),
            VK_L => {
                let i = Layout::ALL.iter().position(|l| *l == self.st.cfg.tools.layout).unwrap_or(0);
                let next = Layout::ALL[(i + 1) % Layout::ALL.len()];
                self.set(|c| c.tools.layout = next);
                self.say(layout_name(next), "Ctrl+Alt+L for the next one");
                return self.tile_all();
            }
            VK_OEM_PLUS | VK_OEM_MINUS => {
                let by = if k == VK_OEM_PLUS { 0.05 } else { -0.05 };
                self.tiles.main = (self.tiles.main + by).clamp(tile::MAIN.0, tile::MAIN.1);
                return self.tile_all();
            }
            _ => return,
        };
        let h = wins::foreground();
        let Some((m, i)) = self.tiles.order.iter().find_map(|(m, v)| Some((*m, v.iter().position(|x| *x == h)?))) else { return };
        let all = self.tile_places(m);
        if let Some(k) = tile::beside(&all, i, way) {
            if let Some(v) = self.tiles.order.get_mut(&m) {
                v.swap(i, k);
            }
            self.tile_all();
        }
    }
    pub fn tile_toggle(&mut self) {
        if self.run.hands_off {
            return;
        }
        self.close(false);
        self.tiles.on ^= true;
        self.st.tiling = self.tiles.on;
        self.dirty |= topic::TOOLS;
        if self.tiles.on {
            if self.tiles.main == 0.0 {
                self.tiles.main = 0.55;
            }
            self.tile_all();
            self.say("Windows share the screen", "Drag one onto another to swap. Ctrl+Alt+G ends it");
        } else {
            self.tiles_return();
            self.tiles.order.clear();
            self.tiles.put.clear();
            self.say("Windows are free again", "Each is back where it was");
        }
        self.take_keys();
    }
    /// Every window goes back to where it was before they shared the screen.
    pub fn tiles_return(&mut self) {
        for (h, place, shape) in std::mem::take(&mut self.tiles.back) {
            if wins::exists(h) {
                wins::put(h, place, shape);
            }
        }
    }
    fn tile_places(&self, monitor: isize) -> Vec<Place> {
        let n = self.tiles.order.get(&monitor).map_or(0, Vec::len);
        let Some(mut area) = wins::work(monitor) else { return vec![] };
        let scale = self.screens.iter().find(|s| s.m.id == monitor).map_or(1.0, |s| s.m.scale);
        let bar = &self.st.cfg.bar;
        if bar.hide == smooth_core::config::Hide::Never && !bar.reserve_space && self.screens.iter().any(|s| s.m.id == monitor) {
            let strip = (crate::layout::STRIP * scale) as i32;
            if bar.edge == smooth_core::config::Edge::Bottom {
                area[3] -= strip;
            } else {
                area[1] += strip;
            }
        }
        tile::places(self.st.cfg.tools.layout, n, area, (GAP * scale) as i32, self.tiles.main)
    }
    /// Give every window its part.
    pub fn tile_all(&mut self) {
        let old = std::mem::take(&mut self.tiles.put);
        let mut now: HashMap<isize, Vec<isize>> = HashMap::new();
        for w in &self.st.wins {
            // One that the user has made large since is left alone until it is small again.
            let large = old.contains_key(&w.hwnd) && wins::maximized(w.hwnd);
            if !w.minimized && !large && wins::sizable(w.hwnd) && wins::fullscreen(w.hwnd).is_none() && !wins::elevated(w.pid) {
                now.entry(w.monitor).or_default().push(w.hwnd);
            }
        }
        self.tiles.order.retain(|m, _| now.contains_key(m));
        for (m, v) in &now {
            tile::keep_order(self.tiles.order.entry(*m).or_default(), v);
        }
        let screens: Vec<isize> = self.tiles.order.keys().copied().collect();
        for m in screens {
            let all = self.tile_places(m);
            for (h, p) in self.tiles.order[&m].clone().into_iter().zip(all) {
                if !self.tiles.back.iter().any(|b| b.0 == h) {
                    if let Some((place, shape)) = wins::stands(h) {
                        self.tiles.back.push((h, place, shape));
                    }
                }
                if wins::seen(h) != Some(p) || wins::maximized(h) {
                    wins::tile(h, p);
                }
                self.tiles.put.insert(h, p);
            }
        }
    }
    /// The list of windows is new, or one was dropped somewhere.
    pub fn tile_windows(&mut self) {
        if !self.tiles.on {
            return;
        }
        self.tiles.back.retain(|b| wins::exists(b.0));
        // While the button is down it is still being dragged.
        if win_button() {
            return self.later(Tick::Tile, 150);
        }
        let screens: Vec<isize> = self.tiles.order.keys().copied().collect();
        for m in screens {
            let all = self.tile_places(m);
            let v = &self.tiles.order[&m];
            let moved = v.iter().enumerate().find_map(|(i, h)| {
                let seen = wins::seen(*h)?;
                let (was, k) = (self.tiles.put.get(h)?, tile::dropped_on(&all, &seen)?);
                // One that does not get as small as it should has only grown, not moved.
                (k != i && (seen[0] - was[0]).abs().max((seen[1] - was[1]).abs()) > 40).then_some((i, k))
            });
            if let (Some((i, k)), Some(v)) = (moved, self.tiles.order.get_mut(&m)) {
                v.swap(i, k);
            }
        }
        self.tile_all();
    }

    // The volume of one app.

    /// The wheel over an app on the bar. `false` when it is not about an app.
    pub fn app_wheel(&mut self, n: usize, slot: Slot, place: Option<crate::surface::Place>, delta: i32) -> bool {
        if slot != Slot::Bar(Island::Apps) || !self.st.cfg.tools.wheel {
            return false;
        }
        let Some(Act::App(id)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|s| s.0.act.clone()) else { return false };
        self.turned += delta;
        let steps = self.turned / 60;
        if steps != 0 {
            self.turned -= steps * 60;
            let mut exes: Vec<String> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.exe.clone()).collect();
            exes.dedup();
            let _ = self.to.audio.send(audio::Cmd::AppStep(exes, steps * 2));
        }
        true
    }
    /// Show how loud it is now, above its icon.
    pub fn app_volume_shown(&mut self) {
        let (Some((exe, v)), Some((win, slot, Some(place)))) = (self.st.sound.app.clone(), self.hover) else { return };
        let Some(n) = self.index(win).filter(|_| slot == Slot::Bar(Island::Apps)) else { return };
        let Some((Act::App(id), r)) = self.screens[n].spot(slot, place).map(|(s, r)| (s.act.clone(), r)) else { return };
        if !self.st.wins.iter().any(|w| w.exe.eq_ignore_ascii_case(&exe) && self.st.owner.get(&w.hwnd) == Some(&id)) {
            return;
        }
        self.cancel(Tick::Tip);
        if self.soft {
            self.close(false);
        }
        let what = What::Tip(format!("{}  {:.0} %", self.st.app_name(&id), v * 100.0));
        self.shown.tip = Some(Panel { what, monitor: self.screens[n].m.id, from: r });
        self.dirty |= topic::VIEW;
    }
}

fn win_button() -> bool {
    util::down(VK_LBUTTON)
}

pub fn layout_name(l: Layout) -> &'static str {
    match l {
        Layout::Main => "One large",
        Layout::Columns => "Side by side",
        Layout::Grid => "Grid",
        Layout::Spiral => "Spiral",
    }
}

/// What a workspace is made of, by app: how many windows each has.
pub fn apps_of(s: &Set) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = vec![];
    for Spot { app, .. } in &s.spots {
        match out.iter_mut().find(|x| x.0 == *app) {
            Some(x) => x.1 += 1,
            None => out.push((app.clone(), 1)),
        }
    }
    out
}
