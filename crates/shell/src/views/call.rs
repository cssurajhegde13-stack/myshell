//! The call that goes on: in the pill, and as a panel.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

pub fn height(st: &State) -> f32 {
    let n = |k: usize| 28.0 + k as f32 * 44.0;
    if st.call.is_none() {
        150.0
    } else {
        2.0 * PAD + 48.0 + 66.0 + 14.0 + n(st.sound.mics.len()) + 8.0 + n(st.sound.devices.len()) + 14.0 + 40.0
    }
}
const PAD: f32 = 18.0;

/// `3 min`
pub fn long(c: &Call) -> String {
    format!("On a call · {}", smooth_core::date::span(c.since.elapsed().as_secs() as i64 / 60 * 60))
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let Some(k) = &st.call else { return ui.empty(a, g::MIC, "No call", "It shows up here while one goes on") };
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.picture(&IconRef::App(k.exe.clone()), h.cut_left(34.0).center(30.0, 30.0));
    h.cut_left(10.0);
    ui.text(k.name, rect(h.x, h.y, h.w, 19.0), 14.5, 600, c.text);
    ui.text(&long(k), rect(h.x, h.y + 19.0, h.w, 17.0), 12.0, 400, c.dim);
    let v = a.cut_top(66.0).columns(2, 8.0);
    let mic = st.sound.mic_muted.unwrap_or(false);
    super::quick::small(ui, v[0], if mic { g::MIC_OFF } else { g::MIC }, if mic { "Microphone off" } else { "Microphone on" }, Some(!mic), Act::Do(Do::CallMic));
    super::quick::small(ui, v[1], if k.deaf { g::MUTE } else { g::HEADPHONES }, if k.deaf { "Sound off" } else { "Sound on" }, Some(!k.deaf), Act::Do(Do::CallSound));
    a.cut_top(14.0);
    for (title, all, now) in [("Speak into", &st.sound.mics, &st.sound.mic), (tr("Play through"), &st.sound.devices, &st.sound.device)] {
        ui.text(title, a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        for d in all {
            super::quick::choice(ui, a.cut_top(44.0).inset(0.0, 2.0), &d.name, d.id == *now, Act::Output(d.id.clone()));
        }
        a.cut_top(8.0);
    }
    a.cut_top(6.0);
    let v = a.cut_top(40.0).columns(2, 8.0);
    ui.button(v[0], Some(g::WINDOW), "Go to the call", Kind::Normal, Act::Do(Do::CallGo));
    ui.p.fill(v[1], 14.0, c.warn.alpha(0.9));
    ui.center("Hang up", v[1], 13.0, 600, smooth_core::color::rgb(0x101014));
    ui.spot(v[1], "Hang up", 14.0, Act::Do(Do::CallEnd));
}
