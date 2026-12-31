//! Icons of the bar that are moved along it, or put onto one another.

use crate::app::{App, Tick};
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::Poke;
use crate::views::topic;
use smooth_core::config::Island;
use smooth_core::groups;
use smooth_core::layout::drop_index;
use std::time::Duration;

/// How long an icon has to be held over another one before they become a group.
const REST: u64 = 220;
/// After this time an app that shows no window may be started once more.
const PATIENCE: Duration = Duration::from_secs(15);

impl App {
    /// Ask before an app is started: is it on its way already? Whoever clicks again only sees that it is.
    pub fn on_its_way(&mut self, id: &str) -> bool {
        let open = self.st.owner.values().any(|o| o == id);
        if !open && self.launched.iter().any(|l| l.0 == id && l.1.elapsed() < PATIENCE) {
            return true;
        }
        self.launched.retain(|l| l.0 != id);
        if !open {
            self.launched.push((id.into(), std::time::Instant::now()));
        }
        false
    }

    pub fn drag_app(&mut self, n: usize, x: f32) {
        let crate::input::Grab::App(id, _) = &self.grab else { return };
        let id = id.clone();
        let scale = self.screens[n].scale;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| {
            s.page.held = Some(id.clone());
            s.page.carry(&id, x - s.rect.x, scale)
        });
        self.dragged_to = x;
        let centres = self.app_centres(n);
        let Some(from) = centres.iter().position(|c| c.0 == id) else { return };
        let at: Vec<f32> = centres.iter().map(|c| c.1).collect();
        // Right on another icon it may be meant to join that one, so nothing gives way there.
        if let Some(i) = groups::under(&at, from, x, self.st.cfg.bar.slot() * 0.3) {
            let on = &centres[i].0;
            if self.joining.as_ref() != Some(on) {
                self.unjoin();
                self.joining = Some(on.clone());
                self.after(Tick::Join, REST);
            }
            return;
        }
        self.unjoin();
        self.make_room(&id, &centres, from, x);
    }
    fn app_centres(&self, n: usize) -> Vec<(String, f32)> {
        let Some(s) = self.screens[n].surface(Slot::Bar(Island::Apps)) else { return vec![] };
        s.page.out.spots.iter().filter_map(|p| Some((p.drag.clone()?, p.r.cx() + s.rect.x))).collect()
    }
    /// The others make room.
    fn make_room(&mut self, id: &str, centres: &[(String, f32)], from: usize, x: f32) {
        let to = drop_index(&centres.iter().map(|c| c.1).collect::<Vec<_>>(), from, x);
        if to != from {
            let g = &self.st.cfg.bar.groups;
            let (what, target) = (groups::members(g, id), groups::members(g, &centres[to].0));
            groups::shift(&mut self.st.order, &what, &target, to > from);
            self.windows();
        }
    }
    /// It has been over the other one long enough.
    pub fn join_ready(&mut self) {
        if let (crate::input::Grab::App(..), Some(on)) = (&self.grab, self.joining.clone()) {
            self.poke(&on, Poke::Down);
            self.st.onto = Some(on);
            self.dirty |= topic::APPS;
        }
    }
    pub fn unjoin(&mut self) {
        self.cancel(Tick::Join);
        self.joining = None;
        if let Some(on) = self.st.onto.take() {
            self.poke(&on, Poke::Up);
            self.dirty |= topic::APPS;
        }
    }
    pub fn drop_app(&mut self, n: usize, id: &str) {
        let onto = self.st.onto.clone();
        self.unjoin();
        match onto {
            Some(on) => self.group_join(id, &on),
            None => {
                let centres = self.app_centres(n);
                if let Some(from) = centres.iter().position(|c| c.0 == id) {
                    self.make_room(id, &centres, from, self.dragged_to);
                }
            }
        }
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Bar(Island::Apps), |_, s| s.page.held = None);
        self.dirty |= topic::APPS;
        let pins: Vec<String> = self.st.order.iter().filter(|o| self.st.pins().contains(o)).cloned().collect();
        if pins != self.st.pins() {
            self.set(|c| c.bar.pins = Some(pins));
        }
    }
    /// Both stay on the bar from now on, or the group would come and go with their windows.
    fn group_join(&mut self, what: &str, onto: &str) {
        let g = &self.st.cfg.bar.groups;
        let (new, old) = (groups::members(g, what), groups::members(g, onto));
        groups::shift(&mut self.st.order, &new, &old, true);
        let mut pins = self.st.pins().to_vec();
        for a in old.iter().chain(&new) {
            if !pins.contains(a) {
                pins.push(a.clone());
            }
        }
        self.set(|c| {
            c.bar.pins = Some(pins);
            groups::join(&mut c.bar.groups, onto, what);
        });
        self.windows();
    }

    /// Open the group, or close it if it is open.
    pub fn group_toggle(&mut self, key: &str, monitor: isize) {
        let Some(id) = groups::find(&self.st.cfg.bar.groups, key).map(|g| g.id) else { return };
        let what = What::Group(id);
        if self.is_open(&what, monitor) {
            return self.close(true);
        }
        let from = self.screen(monitor).and_then(|s| {
            let s = s.surface(Slot::Bar(Island::Apps))?;
            let p = s.page.out.spots.iter().find(|p| p.drag.as_deref() == Some(key))?;
            Some(p.r.offset(s.rect.x, s.rect.y))
        });
        self.open(what, Some(monitor), from);
    }
    pub fn group_do(&mut self, d: Do) {
        match d {
            Do::GroupLeave(app) => self.set(|c| groups::leave(&mut c.bar.groups, &app)),
            Do::GroupEnd(id) => self.set(|c| c.bar.groups.retain(|g| g.id != id)),
            Do::GroupName(id) => {
                let key = format!("group:{id}");
                let monitor = self.shown.panel.as_ref().map_or_else(|| self.here(), |p| p.monitor);
                if self.panel() != Some(&What::Group(id)) {
                    self.group_toggle(&key, monitor);
                }
                return self.set_field(Some(Field::Group));
            }
            Do::GroupOpen(id) => {
                let mut apps = groups::members(&self.st.cfg.bar.groups, &format!("group:{id}"));
                apps.retain(|a| !self.st.owner.values().any(|o| o == a));
                for a in apps {
                    self.launch(a, false);
                }
                return self.close(false);
            }
            _ => return,
        }
        self.windows();
        self.dirty |= topic::APPS;
    }
    pub fn group_named(&mut self) {
        let Some(What::Group(id)) = self.panel().cloned() else { return };
        let name = self.st.draft(Field::Group).trim().to_string();
        self.set(|c| {
            if let Some(g) = c.bar.groups.iter_mut().find(|g| g.id == id) {
                g.name = name;
            }
        });
        self.dirty |= topic::APPS;
    }
}
