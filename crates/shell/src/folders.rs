//! The folder windows of File Explorer, made of the same glass when the user wants it. This is the one place where the
//! program puts code of its own into another one, so it is off unless it is asked for, and goes off by itself when
//! Explorer crashes soon after or again. What to do is decided in `core/folders.rs`; the texts are English for now.
use crate::app::App;
use crate::jobs::Msg;
use smooth_core::config::Folders;
use smooth_core::folders;
use smooth_platform::pane::{Event, Panes};
use smooth_platform::util;

impl App {
    /// The list of windows, the settings or the looks of Windows are new.
    pub fn folders(&mut self) {
        let want = self.st.cfg.look.folders;
        let to = self.menus_to();
        if self.run.hands_off || (want == Folders::Off && to == 0 && self.folders.is_none()) {
            return;
        }
        let look = folders::look(&self.st.cfg.look, util::dark_apps(), self.st.look.transparency);
        let panes = self.folders.get_or_insert_with(|| Panes::new(util::data_dir(), self.link.post(Msg::Folders)));
        panes.look(look);
        panes.menus(to);
    }
    pub fn folders_event(&mut self, e: Event) {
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
            Event::Ended(..) => {}
            Event::Taken(m) => self.say("File Explorer keeps its look", &format!("The Windhawk mod \u{201c}{m}\u{201d} changes it as well. Turn that off for Explorer first.")),
            Event::Failed(why) => self.say("File Explorer stays as it is", &why),
        }
    }
    pub fn folders_leave(&mut self) {
        if let Some(p) = self.folders.take() {
            p.leave();
        }
    }
}
