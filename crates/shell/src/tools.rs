//! The helpers behind Win+Alt: workspaces, windows that share the screen, and the volume of one app.
//! What goes where is decided in `core/sets.rs` and `core/tile.rs`.
use crate::app::{file, App, Tick};
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::views::topic;
use serde::{Deserialize, Serialize};
use smooth_core::config::{Island, Layout, Tool};
use smooth_core::edit::TextBox;
use smooth_core::sets::{self, Set};
use smooth_core::store;
use smooth_core::tile::{self, Way};
use smooth_core::workspace::{Place, Shape, Spot};
use smooth_platform::{audio, keys, util, wins};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How much of the screen the first one has until the user says otherwise.
const MAIN: f32 = 0.55;
/// A program may make its window large right after showing it. That is not the user's doing.
const SETTLED: Duration = Duration::from_millis(1500);

/// Windows that share the screen.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tiles {
    #[serde(skip)]
    pub on: bool,
    /// Which sign-in the windows belong to.
    id: i64,
    /// By screen: whose turn it is.
    order: HashMap<isize, Vec<isize>>,
    /// Where each was before.
    back: Vec<(isize, Place, Shape)>,
    /// Where each was put.
    put: HashMap<isize, Place>,
    /// By screen: those that have a part of it, in turn.
    shown: HashMap<isize, Vec<isize>>,
    /// Those the user has moved or resized. They stay where they are, and the others share the screen without them.
    free: Vec<isize>,
    /// Since when each has been here.
    #[serde(skip)]
    since: HashMap<isize, Instant>,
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
            Do::Notes => self.key(smooth_platform::keys::Key::Notifications),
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
            // Where windows share the screen, that decides who stands where.
            if self.tiles.on && s.shape != Shape::Minimized {
                wins::activate(*h);
                continue;
            }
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
        if self.tiles.free.contains(&h) {
            // It takes part again.
            self.tiles.free.retain(|f| *f != h);
            return self.tile_all();
        }
        let Some((m, i)) = self.tiles.shown.iter().find_map(|(m, v)| Some((*m, v.iter().position(|x| *x == h)?))) else { return };
        let v = self.tiles.shown[&m].clone();
        if let Some(k) = tile::beside(&self.tile_places(m, v.len()), i, way) {
            self.tile_swap(m, v[i], v[k]);
            self.tile_all();
        }
    }
    fn tile_swap(&mut self, monitor: isize, a: isize, b: isize) {
        for v in [&mut self.tiles.order, &mut self.tiles.shown].into_iter().filter_map(|x| x.get_mut(&monitor)) {
            if let (Some(i), Some(k)) = (v.iter().position(|h| *h == a), v.iter().position(|h| *h == b)) {
                v.swap(i, k);
            }
        }
    }
    /// They did when the program ended, so they still do.
    pub fn tiles_begin(&mut self) {
        let kept = file("tiles.json");
        let was: Tiles = store::load(&kept);
        let _ = std::fs::remove_file(kept);
        let t = &self.st.cfg.tools;
        if !t.tiling || !t.sharing || self.run.hands_off {
            return;
        }
        // The numbers of windows mean something else after the next sign-in.
        self.tiles = if was.id == util::signed_in() { was } else { Tiles::default() };
        // They are not new: one that is large is so because the user wants it.
        let long = Instant::now().checked_sub(SETTLED * 2).unwrap_or_else(Instant::now);
        self.tiles.since = self.tiles.order.values().flatten().map(|h| (*h, long)).collect();
        self.tiles.on = true;
        self.st.tiling = true;
        if self.tiles.main == 0.0 {
            self.tiles.main = MAIN;
        }
        self.take_keys();
        self.later(Tick::Tile, 1500);
    }
    /// The program ends. Whoever stands somewhere stays there, for the next time.
    pub fn tiles_leave(&mut self) {
        if self.tiles.on {
            self.tiles.put.keys().for_each(|h| wins::corners(*h, false));
            self.tiles.id = util::signed_in();
            let _ = store::save(&file("tiles.json"), &self.tiles);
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
        let on = self.tiles.on;
        self.set(|c| c.tools.sharing = on);
        if self.tiles.on {
            if self.tiles.main == 0.0 {
                self.tiles.main = MAIN;
            }
            self.tile_all();
            self.say("Windows share the screen", "Drag one onto another to swap. Ctrl+Alt+G ends it");
        } else {
            self.tiles_return();
            self.tiles = Tiles { main: self.tiles.main, ..Default::default() };
            self.say("Windows are free again", "Each is back where it was");
        }
        self.take_keys();
    }
    /// Every window goes back to where it was before they shared the screen.
    fn tiles_return(&mut self) {
        self.tiles.put.keys().for_each(|h| wins::corners(*h, false));
        for (h, place, shape) in std::mem::take(&mut self.tiles.back) {
            // One that has been put away since stays there.
            match self.st.wins.iter().find(|w| w.hwnd == h) {
                Some(w) if w.minimized => drop(wins::put(h, place, Shape::Minimized)),
                Some(_) => drop(wins::put(h, place, shape)),
                None => {}
            }
        }
    }
    /// The parts of a screen for so many windows. They touch each other and the edges.
    fn tile_places(&self, monitor: isize, n: usize) -> Vec<Place> {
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
        tile::places(self.st.cfg.tools.layout, n, area, 0, self.tiles.main)
    }
    /// The windows that share a screen, front to back, and whether each fills all of it because the user wants it so.
    fn tile_seen(&mut self) -> HashMap<isize, Vec<(isize, bool)>> {
        let mut now: HashMap<isize, Vec<(isize, bool)>> = HashMap::new();
        self.tiles.since.retain(|h, _| self.st.wins.iter().any(|w| w.hwnd == *h));
        for w in self.st.wins.iter().filter(|w| !w.minimized) {
            let full = wins::fullscreen(w.hwnd).is_some();
            if !full && !wins::sizable(w.hwnd) || wins::elevated(w.pid) {
                continue;
            }
            if self.tiles.free.contains(&w.hwnd) {
                // It only counts when it fills the screen.
                if full || wins::maximized(w.hwnd) {
                    now.entry(w.monitor).or_default().push((w.hwnd, true));
                }
                continue;
            }
            let known = self.tiles.order.values().any(|v| v.contains(&w.hwnd));
            let settled = self.tiles.since.entry(w.hwnd).or_insert_with(Instant::now).elapsed() > SETTLED;
            let large = known && wins::maximized(w.hwnd) && (settled || !self.tiles.put.contains_key(&w.hwnd));
            now.entry(w.monitor).or_default().push((w.hwnd, full || large));
        }
        now
    }
    /// Give every window its part.
    pub fn tile_all(&mut self) {
        let now = self.tile_seen();
        self.tile_give(&now);
    }
    fn tile_give(&mut self, now: &HashMap<isize, Vec<(isize, bool)>>) {
        self.tiles.order.retain(|m, _| now.contains_key(m));
        self.tiles.shown.retain(|m, _| now.contains_key(m));
        for (m, v) in now {
            let Some(list) = tile::turn(self.tiles.order.entry(*m).or_default(), v) else { continue };
            for (h, p) in list.iter().copied().zip(self.tile_places(*m, list.len())) {
                if !self.tiles.back.iter().any(|b| b.0 == h) {
                    if let Some((place, shape)) = wins::stands(h) {
                        self.tiles.back.push((h, place, shape));
                    }
                }
                if wins::seen(h) != Some(p) || wins::maximized(h) {
                    wins::tile(h, p);
                }
                if self.tiles.put.insert(h, p).is_none() {
                    wins::corners(h, true);
                }
            }
            self.tiles.shown.insert(*m, list);
        }
    }
    /// The list of windows is new, or one was dropped somewhere.
    pub fn tile_windows(&mut self) {
        if !self.tiles.on {
            return;
        }
        self.tiles.back.retain(|b| wins::exists(b.0));
        self.tiles.put.retain(|h, _| wins::exists(*h));
        self.tiles.free.retain(|h| wins::exists(*h));
        // While the button is down it is still being dragged.
        if win_button() || wins::held() {
            return self.later(Tick::Tile, 150);
        }
        let now = self.tile_seen();
        for (m, seen) in &now {
            // Nobody has dropped anything while something fills the screen.
            if seen.first().is_none_or(|w| w.1) {
                continue;
            }
            let Some(v) = self.tiles.shown.get(m).cloned() else { continue };
            let all = self.tile_places(*m, v.len());
            let moved = v.iter().enumerate().filter(|(_, h)| seen.contains(&(**h, false))).find_map(|(i, h)| {
                let seen = wins::seen(*h)?;
                let (was, k) = (self.tiles.put.get(h)?, tile::dropped_on(&all, &seen)?);
                // One that does not get as small as it should has only grown, not moved.
                (k != i && (seen[0] - was[0]).abs().max((seen[1] - was[1]).abs()) > 40).then_some((*h, v[k]))
            });
            if let Some((a, b)) = moved {
                self.tile_swap(*m, a, b);
            }
        }
        self.tile_give(&now);
    }

    /// Whether a place is one of those on another screen than this.
    fn tile_beyond(&self, monitor: isize, now: &Place) -> bool {
        self.tiles.shown.iter().any(|(m, v)| *m != monitor && tile::dropped_on(&self.tile_places(*m, v.len()), now).is_some())
    }
    /// The user has moved a window or changed its size.
    pub fn tile_dropped(&mut self, h: isize, was: Option<Place>, now: Place) {
        if !self.tiles.on || self.tiles.free.contains(&h) {
            return;
        }
        let at = self.tiles.shown.iter().find_map(|(m, v)| Some((*m, v.iter().position(|x| *x == h)?)));
        let (all, v) = at.map(|(m, _)| (m, self.tiles.shown[&m].clone())).map_or_else(Default::default, |(m, v)| (self.tile_places(m, v.len()), v));
        match tile::dropped(self.st.cfg.tools.layout, &all, at.map(|a| a.1), was, &now) {
            tile::Drop::Swap(k) => {
                if let Some((m, _)) = at {
                    self.tile_swap(m, h, v[k]);
                }
            }
            tile::Drop::Main(share) => self.tiles.main = share,
            // Onto the windows of another screen: it is one of them now.
            tile::Drop::Free if was.is_some_and(|w| tile::moved(&w, &now)) && at.is_some_and(|a| self.tile_beyond(a.0, &now)) => {}
            tile::Drop::Free => {
                self.tiles.free.push(h);
                for v in self.tiles.order.values_mut().chain(self.tiles.shown.values_mut()) {
                    v.retain(|x| *x != h);
                }
                // Nobody brings it back to where it was before all this.
                self.tiles.back.retain(|b| b.0 != h);
                if self.tiles.put.remove(&h).is_some() {
                    wins::corners(h, false);
                }
            }
        }
    }

    // The volume of one app.

    /// The wheel over an app on the bar. `false` when it is not about an app.
    pub fn app_wheel(&mut self, n: usize, slot: Slot, place: Option<crate::surface::Place>, delta: i32) -> bool {
        if slot != Slot::Bar(Island::Apps) || !self.st.cfg.tools.wheel {
            return false;
        }
        let Some(Act::App(id)) = place.and_then(|p| self.screens[n].spot(slot, p)).map(|s| s.0.act.clone()) else { return false };
        if self.st.group(&id).is_some() {
            return false;
        }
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
