//! The folder windows of File Explorer, made of the same glass when the user wants it. This is the one place where the
//! program puts code of its own into another one, so it is off unless it is asked for, and goes off by itself when
//! Explorer crashes soon after or again. What to do is decided in `core/folders.rs`; the texts are English for now.
use crate::app::App;
use crate::jobs::Msg;
use smooth_core::config::Folders;
use smooth_core::folders;
use smooth_platform::pane::{Event, Panes};
use smooth_platform::{letters, pane, util, wins};

impl App {
    /// The title bars of all windows. Those of folders belong to their glass.
    fn frames(&mut self) {
        if !self.st.cfg.look.frames || self.run.trial {
            return self.frames_leave();
        }
        let now: Vec<isize> = self.st.wins.iter().map(|w| w.hwnd).filter(|h| self.st.cfg.look.folders == Folders::Off || pane::a_view(*h) != Some(false)).collect();
        now.iter().filter(|h| !self.framed.contains(h)).for_each(|h| wins::frame(*h, true));
        self.framed = now.into_iter().collect();
    }
    fn frames_leave(&mut self) {
        self.framed.drain().for_each(|h| wins::frame(h, false));
    }
    /// The list of windows, the settings or the looks of Windows are new.
    pub fn folders(&mut self) {
        self.frames();
        let want = self.st.cfg.look.folders;
        let to = self.menus_to();
        if self.run.hands_off || (want == Folders::Off && to == 0 && !self.st.cfg.look.rooms && self.lettered != Some(true) && self.folders.is_none()) {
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
    }
    /// Windows has to know our letters before Explorer can write in them.
    fn letters(&mut self) {
        let l = &self.st.cfg.look;
        let want = l.rooms || (l.folders_letters && l.folders != Folders::Off);
        if self.run.trial || self.lettered.replace(want) == Some(want) {
            return;
        }
        if !want {
            return letters::take_back(&util::data_dir());
        }
        if let Err(why) = letters::lend(&util::data_dir(), smooth_compose::painter::inter()) {
            self.set(|c| (c.look.folders_letters, c.look.rooms) = (false, false));
            self.say("Windows keeps its letters", &why);
        }
    }
    pub fn folders_event(&mut self, e: Event) {
        if let Event::RoomsEnded(code, had) = e {
            if folders::rooms_fell(code, had) && self.st.cfg.look.rooms {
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
        self.frames_leave();
        if let Some(p) = self.folders.take() {
            p.leave();
        }
        if self.lettered.take() == Some(true) {
            letters::take_back(&util::data_dir());
        }
    }
}
