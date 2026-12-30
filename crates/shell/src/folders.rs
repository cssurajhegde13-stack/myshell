//! The folder windows of File Explorer, made of the same glass when the user wants it. This is the one place where the
//! program puts code of its own into another one, so it is off unless it is asked for, and goes off by itself when
//! Explorer crashes soon after or again. What to do is decided in `core/folders.rs`; the texts are English for now.
use crate::app::App;
use crate::jobs::Msg;
use smooth_core::config::Folders;
use smooth_core::folders;
use smooth_platform::buttons::{self, Bar};
use smooth_platform::pane::{Event, Panes, Who};
use smooth_platform::{letters, pane, rooms, util, wins};

impl App {
    /// The title bars of all windows. Those of folders belong to their glass.
    fn frames(&mut self) {
        if !self.st.cfg.look.frames || self.run.trial {
            return self.frames_leave();
        }
        // Notepad in light colours stays light.
        let ours = |h: &isize| (self.st.cfg.look.folders == Folders::Off || pane::a_view(*h) != Some(false)) && rooms::notepad(*h) != Some(false);
        let now: Vec<isize> = self.st.wins.iter().map(|w| w.hwnd).filter(ours).collect();
        self.framed.retain(|h, _| {
            let stay = now.contains(h);
            if !stay {
                wins::frame(*h, false);
            }
            stay
        });
        for h in now {
            self.framed.entry(h).or_insert_with(|| wins::frame(h, true));
        }
    }
    fn frames_leave(&mut self) {
        self.framed.drain().for_each(|(h, _)| _ = wins::frame(h, false));
    }
    /// Round buttons for all windows.
    fn buttons(&mut self) {
        let l = &self.st.cfg.look;
        if !l.buttons || self.run.trial {
            self.buttons = None;
            return;
        }
        let bar = |h: isize| {
            if pane::a_view(h) == Some(false) {
                return Some(Bar::Glass);
            }
            if let Some(dark) = rooms::notepad(h) {
                return Some(if dark && l.notepad { Bar::Black } else { Bar::Own });
            }
            let black = self.framed.get(&h) == Some(&true) && buttons::plain(h) || l.rooms && rooms::framed_in(h);
            // The others are asked where their buttons are. Who does not say keeps them.
            Some(if black { Bar::Black } else { Bar::Own })
        };
        let all = self.st.wins.iter().filter_map(|w| Some((w.hwnd, bar(w.hwnd)?))).collect();
        self.buttons.get_or_insert_default().set(all);
    }
    /// The list of windows, the settings or the looks of Windows are new.
    pub fn folders(&mut self) {
        self.frames();
        self.buttons();
        let want = self.st.cfg.look.folders;
        let to = self.menus_to();
        if self.run.hands_off || (want == Folders::Off && to == 0 && !self.st.cfg.look.rooms && !self.st.cfg.look.notepad && self.lettered != Some(true) && self.folders.is_none()) {
            return;
        }
        self.letters();
        let look = folders::look(&self.st.cfg.look, util::dark_apps(), self.st.look.transparency);
        let panes = self.folders.get_or_insert_with(|| Panes::new(util::data_dir(), self.link.post(Msg::Folders)));
        panes.look(look);
        panes.menus(to);
        // Its letters are light, but it is dark whatever Windows is.
        if self.st.cfg.look.rooms {
            panes.rooms();
        }
        if self.st.cfg.look.notepad {
            panes.notes();
        }
    }
    /// Windows has to know our letters before Explorer can write in them.
    fn letters(&mut self) {
        let l = &self.st.cfg.look;
        let want = l.rooms || l.notepad || (l.folders_letters && l.folders != Folders::Off);
        if self.run.trial || self.lettered.replace(want) == Some(want) {
            return;
        }
        if !want {
            return letters::take_back(&util::data_dir());
        }
        if let Err(why) = letters::lend(&util::data_dir(), smooth_compose::painter::inter()) {
            self.set(|c| (c.look.folders_letters, c.look.rooms, c.look.notepad) = (false, false, false));
            self.say("Windows keeps its letters", &why);
        }
    }
    pub fn folders_event(&mut self, e: Event) {
        if let Event::RoomsEnded(who, code, had) = e {
            if !folders::rooms_fell(code, had) {
                return;
            }
            if who == Who::Apps && self.st.cfg.look.notepad {
                self.set(|c| c.look.notepad = false);
                self.say("An app of Windows has crashed", "To be safe, Notepad, Paint and the like keep their own look from now on. You can switch it on again in Settings, Appearance.");
            } else if who == Who::Settings && self.st.cfg.look.rooms {
                self.set(|c| c.look.rooms = false);
                self.say("The Settings of Windows have crashed", "To be safe, they keep their own look from now on. You can switch it on again in Settings, Appearance.");
            }
            return;
        }
        let l = &self.st.cfg.look;
        if l.folders == Folders::Off && !l.menus {
            return;
        }
        match e {
            Event::Ended(code, had) if folders::counts(code, had) => {
                let before = self.fell.replace(std::time::Instant::now()).map(|t| t.elapsed());
                if !folders::too_much(code, had, before) {
                    return;
                }
                self.set(|c| (c.look.folders, c.look.menus) = (Folders::Off, false));
                self.say("File Explorer has crashed", "To be safe, its glass and the right-click menu are off now. You can switch them on again in Settings, Appearance.");
            }
            Event::Ended(..) | Event::RoomsEnded(..) => {}
            Event::Taken(m) => self.say("File Explorer keeps its look", &format!("The Windhawk mod \u{201c}{m}\u{201d} changes it as well. Turn that off for Explorer first.")),
            Event::Failed(why) => self.say("File Explorer stays as it is", &why),
        }
    }
    pub fn folders_leave(&mut self) {
        self.buttons = None;
        self.frames_leave();
        if let Some(p) = self.folders.take() {
            p.leave();
        }
        if self.lettered.take() == Some(true) {
            letters::take_back(&util::data_dir());
        }
    }
}
