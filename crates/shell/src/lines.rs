//! The same signs drawn with thin, round lines, by their place in the Lucide font.
use crate::ui::g;
use smooth_compose::Sign;

#[rustfmt::skip]
const ALL: &[(char, char)] = &[
    (g::WIFI[0], '\u{e1af}'), // wifi-off
    (g::WIFI[1], '\u{e5f9}'), // wifi-zero
    (g::WIFI[2], '\u{e5f8}'), // wifi-low
    (g::WIFI[3], '\u{e5f7}'), // wifi-high
    (g::WIFI[4], '\u{e1ae}'), // wifi
    (g::VOLUME[0], '\u{e1a9}'), // volume
    (g::VOLUME[1], '\u{e1aa}'), // volume-1
    (g::VOLUME[2], '\u{e1ab}'), // volume-2
    (g::VOLUME[3], '\u{e1ab}'), // volume-2
    (g::SETTINGS, '\u{e154}'), // settings
    (g::SEARCH, '\u{e151}'), // search
    (g::REFRESH, '\u{e145}'), // refresh-cw
    (g::ETHERNET, '\u{e620}'), // ethernet-port
    (g::OFFLINE, '\u{e1af}'), // wifi-off
    (g::BLUETOOTH, '\u{e05c}'), // bluetooth
    (g::MUTE, '\u{e1ac}'), // volume-x
    (g::POWER, '\u{e140}'), // power
    (g::LOCK, '\u{e10b}'), // lock
    (g::MOON, '\u{e11e}'), // moon
    (g::RESTART, '\u{e149}'), // rotate-cw
    (g::SIGN_OUT, '\u{e10e}'), // log-out
    (g::PLAY, '\u{e13c}'), // play
    (g::PAUSE, '\u{e12e}'), // pause
    (g::NEXT, '\u{e160}'), // skip-forward
    (g::PREV, '\u{e15f}'), // skip-back
    (g::BELL, '\u{e059}'), // bell
    (g::CALENDAR, '\u{e063}'), // calendar
    (g::ADD, '\u{e13d}'), // plus
    (g::DOWNLOAD, '\u{e0b2}'), // download
    (g::DELETE, '\u{e18e}'), // trash-2
    (g::PIN, '\u{e259}'), // pin
    (g::UNPIN, '\u{e2b6}'), // pin-off
    (g::CLOSE, '\u{e1b2}'), // x
    (g::CHECK, '\u{e06c}'), // check
    (g::RIGHT, '\u{e06f}'), // chevron-right
    (g::LEFT, '\u{e06e}'), // chevron-left
    (g::DOWN, '\u{e06d}'), // chevron-down
    (g::UP, '\u{e070}'), // chevron-up
    (g::BACK, '\u{e048}'), // arrow-left
    (g::FOLDER, '\u{e0d7}'), // folder
    (g::FILE, '\u{e0cc}'), // file-text
    (g::GLOBE, '\u{e0e8}'), // globe
    (g::CALC, '\u{e1bc}'), // calculator
    (g::COPY, '\u{e09e}'), // copy
    (g::PASTE, '\u{e085}'), // clipboard
    (g::CAMERA, '\u{e064}'), // camera
    (g::MIC, '\u{e118}'), // mic
    (g::SUN, '\u{e178}'), // sun
    (g::NIGHT, '\u{e410}'), // moon-star
    (g::TIMER, '\u{e1e0}'), // timer
    (g::CLOCK, '\u{e087}'), // clock
    (g::CPU, '\u{e0a9}'), // cpu
    (g::MEMORY, '\u{e445}'), // memory-stick
    (g::DISK, '\u{e0ed}'), // hard-drive
    (g::NETWORK, '\u{e125}'), // network
    (g::HEADPHONES, '\u{e0f1}'), // headphones
    (g::SPEAKER, '\u{e166}'), // speaker
    (g::KEYBOARD, '\u{e284}'), // keyboard
    (g::PERSON, '\u{e19f}'), // user
    (g::BRUSH, '\u{e2e7}'), // paintbrush
    (g::APPS, '\u{e0ff}'), // layout-grid
    (g::INFO, '\u{e0f9}'), // info
    (g::LINK, '\u{e102}'), // link
    (g::SHIELD, '\u{e158}'), // shield
    (g::PICTURE, '\u{e0f6}'), // image
    (g::TEXT, '\u{e198}'), // type
    (g::MORE, '\u{e0b6}'), // ellipsis
    (g::LEAF, '\u{e2de}'), // leaf
    (g::SPEED, '\u{e1bf}'), // gauge
    (g::CODE, '\u{e093}'), // code
    (g::HOME, '\u{e0f5}'), // house
    (g::HIDE, '\u{e0bb}'), // eye-off
    (g::WINDOW, '\u{e426}'), // app-window
    (g::SWAP, '\u{e24a}'), // arrow-left-right
    (g::SPACES, '\u{e529}'), // layers
    (g::PAD, '\u{e303}'), // sticky-note
    (g::FOCUS, '\u{e29e}'), // focus
    (g::TODO, '\u{e4c3}'), // list-todo
    (g::STASH, '\u{e041}'), // archive
    (g::BOLT, '\u{e1b4}'), // zap
    (g::SCREEN, '\u{e11d}'), // monitor
    (g::PLACE, '\u{e111}'), // map-pin
    (g::CAST, '\u{e066}'), // cast
    (g::PICKER, '\u{e13b}'), // pipette
    (g::ACCESS, '\u{e297}'), // accessibility
    (g::MIC_OFF, '\u{e119}'), // mic-off
    (g::MAIL, '\u{e10f}'), // mail
    (g::NOTE, '\u{e122}'), // music
    (g::ERASE, '\u{e28f}'), // eraser
    (g::EDIT, '\u{e1f9}'), // pencil
    (g::PEN, '\u{e12f}'), // pen
    (g::MARKER, '\u{e0f4}'), // highlighter
    (g::UNDO, '\u{e2a1}'), // undo-2
    (g::REDO, '\u{e2a0}'), // redo-2
    (g::SAVE, '\u{e14d}'), // save
    (g::CUP, '\u{e096}'), // coffee
    (g::KEY, '\u{e4a3}'), // key-round
    (g::CHAT, '\u{e116}'), // message-circle
    (g::NEWS, '\u{e348}'), // newspaper
    (g::TERMINAL, '\u{e20a}'), // square-terminal
    (g::PULSE, '\u{e038}'), // activity
    (g::ROCKET, '\u{e286}'), // rocket
    (g::SHUFFLE, '\u{e15e}'), // shuffle
    (g::REPEAT, '\u{e146}'), // repeat
    (g::REPEAT_ONE, '\u{e1fd}'), // repeat-1
    (g::QUOTE, '\u{e572}'), // message-square-quote
    (g::STOP, '\u{e167}'), // square
    (g::SEND, '\u{e152}'), // send
    (g::CUT, '\u{e14e}'), // scissors
    (g::RENAME, '\u{e265}'), // text-cursor-input
    (g::SORT, '\u{e37d}'), // arrow-up-down
    (g::EYE, '\u{e0ba}'), // eye
    (g::SHARE, '\u{e156}'), // share-2
    (g::OUT, '\u{e0b9}'), // external-link
    (g::OPEN, '\u{e247}'), // folder-open
    (g::STAR, '\u{e176}'), // star
    (g::PALETTE, '\u{e1dd}'), // palette
    (g::PRINT, '\u{e141}'), // printer
    (g::PAST, '\u{e1f5}'), // history
    (g::PACK, '\u{e30d}'), // file-archive
];

pub fn sign(c: char) -> Option<Sign> {
    let level = |all: &[char; 11]| all.iter().position(|x| *x == c).map(|i| i as f32 / 10.0);
    if let Some(l) = level(&g::BATTERY) {
        return Some(Sign::Battery(l, false));
    }
    if let Some(l) = level(&g::CHARGING) {
        return Some(Sign::Battery(l, true));
    }
    ALL.iter().find(|x| x.0 == c).map(|x| Sign::Letter(x.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sign_has_one_made_of_lines() {
        // The list of signs is read from the source, so that a new one is not forgotten.
        let all: Vec<char> =
            include_str!("ui.rs").split("'\\u{").skip(1).filter_map(|x| char::from_u32(u32::from_str_radix(x.split_once('}')?.0, 16).ok()?)).filter(|c| ('\u{E000}'..'\u{F900}').contains(c)).collect();
        assert!(all.len() > 90);
        for c in all {
            assert!(sign(c).is_some(), "{:x}", c as u32);
        }
        let fonts = smooth_compose::Gfx::fonts().unwrap();
        for (_, line) in ALL {
            assert!(fonts.has_line(*line), "{:x}", *line as u32);
        }
    }
}
