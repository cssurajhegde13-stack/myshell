//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color};
use smooth_core::config::{Agents, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{notes, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [thin] [liquid] [dusk] [en|pl|ru|…] [scale=1.5] [parts] [wall=picture.jpg] [accent=#rrggbb]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        gfx.shared.set_bold(!has("thin"));
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| !matches!(a.as_str(), "light" | "dusk") && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                if has("dusk") {
                    dusk(&gfx, &mut st, !has("light"));
                }
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        if has("liquid") {
            st.cfg.look.glass = smooth_core::config::Glass::Liquid;
            st.cfg.look.folders = smooth_core::config::Folders::Liquid;
            (st.pal, st.bar_pal) = (st.cfg.look.palette(!has("light"), st.accent), st.cfg.bar_palette(!has("light"), st.accent));
        }
        if has("dusk") {
            dusk(&gfx, &mut st, !has("light"));
        }
        let number = |k: &str| val(k).and_then(|v| v.parse::<f32>().ok());
        if let Some(v) = number("spacing") {
            st.cfg.bar.spacing = v;
        }
        if let Some(v) = number("shade") {
            st.cfg.bar.shade = Some(v);
            st.bar_pal = st.cfg.bar_palette(!has("light"), st.accent);
        }
        if let Some(v) = number("unread") {
            st.notes[0].unread = v as u32;
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        match list.first().filter(|w| has("parts") && views::parted(w)) {
            Some(w) => outline(&gfx, &st, w, scale, &out),
            None => Ok(()),
        }
    }
}

/// The look "Dusk" with its own letters and signs.
fn dusk(gfx: &Gfx, st: &mut State, dark: bool) {
    if let Some(d) = smooth_core::dress::ALL.iter().find(|d| d.0 == "Dusk") {
        smooth_core::dress::wear(&mut st.cfg.look, d);
    }
    st.accent = rgb(0x4cc2ff);
    (st.pal, st.bar_pal) = (st.cfg.look.palette(dark, st.accent), st.cfg.bar_palette(dark, st.accent));
    gfx.shared.set_family(&st.cfg.look.font);
    gfx.shared.set_signs(Some(crate::lines::sign));
}

/// Frames around the parts in which a page comes in, and how many pixels of it would be missing meanwhile.
fn outline(gfx: &Rc<Gfx>, st: &State, w: &What, k: f32, out: &str) -> Result<()> {
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let mut body = None;
    for list in [false, true] {
        let (pw, ph) = match body {
            Some::<(Rect, f32)>((a, h)) if list => (a.w, h),
            _ if list => return Ok(()),
            _ => views::size(st, &gfx.shared, ctx, w),
        };
        let (iw, ih) = ((pw * k).ceil() as u32, (ph * k).ceil() as u32);
        let draw = |p: &mut Painter| {
            let mut ui = Ui::new(p, st, ctx);
            if list {
                views::body(&mut ui, w);
            } else {
                views::draw(&mut ui, w);
            }
            ui.out.body
        };
        let (px, log) = gfx.shared.logged(|| gfx.offscreen(iw, ih, k, |p| body = draw(p)));
        let px = px?;
        let all = smooth_core::cascade::parts(&log.marks, rect(0.0, 0.0, iw as f32, ih as f32), k);
        let lost = (0..iw * ih).filter(|i| px[*i as usize * 4 + 3] > 6 && !all.iter().any(|r| r.contains((i % iw) as f32 + 0.5, (i / iw) as f32 + 0.5))).count();
        let name = if list { "list" } else { "page" };
        eprintln!("{name}: {} parts, {} rings, {lost} pixels missing", all.len(), log.rings.len());
        let framed = gfx.offscreen(iw, ih, k, |p| {
            p.fill(p.area(), 0.0, rgb(0x202024));
            draw(p);
            for r in &all {
                p.stroke(rect(r.x / k, r.y / k, r.w / k, r.h / k), 0.0, 1.0, rgb(0xff4080));
            }
        })?;
        os::image::save_png(std::path::Path::new(&out.replace(".png", &format!("-{name}.png"))), &Pixels { w: iw, h: ih, bgra: framed })?;
    }
    Ok(())
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    // The pictures of messages with their words.
    st.cfg.alerts.icons = !["kept", "pill-", "home-news", "start-news", "tool-news", "bar-card"].iter().any(|n| name.starts_with(n));
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "bar-sets" => {
            crate::views::tools::demo(st, "workspaces");
            return Some(vec![]);
        }
        "home" => What::Home,
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "mail-reply" | "mail-refused" | "pill-mail" => {
            crate::views::tools::demo(st, "mail-list");
            let l = st.post.letters[0].clone();
            let mut note = st.post.note("someone@gmail.com", &l);
            (st.code, st.shot) = (None, None);
            if name == "pill-mail" {
                st.toast = Some(Toast { note, until: Instant::now() + Duration::from_secs(60), to: To::Mail(l.uid), full: String::new() });
                What::Island(Island::Pill)
            } else {
                note.body = "Hi!\n\nThe weather looks good, so let us meet at the north entrance at ten.\n\nZoë".into();
                let bad = name == "mail-refused";
                let stage = if bad { Handing::Failed(os::answer::Outcome::Refused) } else { Handing::Writing };
                st.answering = Some(Answering { note, stage, letter: Some(l), why: "The connection was lost".into(), late: false });
                st.field = Some(Field::Reply);
                st.drafts.insert(Field::Reply, TextBox::new("See you at ten!"));
                What::Reply
            }
        }
        "glance" | "glance-long" | "glance-mail" | "kept" | "kept-mail" | "peek" | "peek-long" | "peek-mail" | "peek-plain" => {
            let mut n = st.notes[0].clone();
            let mut t = Toast { note: n.clone(), until: Instant::now(), to: To::Sender, full: String::new() };
            if name.ends_with("mail") {
                crate::views::tools::demo(st, "mail-list");
                let l = st.post.letters[0].clone();
                t.note = st.post.note("someone@gmail.com", &l);
                (t.to, t.full) =
                    (To::Mail(l.uid), "Hi!\n\nThe weather looks good, so let us meet at the north entrance at ten. Bring the big umbrella anyway, one never knows.\n\nSee you\nZoë".into());
            } else if name != "peek-plain" {
                n.reply = Some(smooth_core::toast::Reply { input: "box".into(), hint: "Type a reply".into(), arguments: String::new() });
                n.body = [n.body.as_str()]
                    .repeat(if name == "peek-long" {
                        25
                    } else if name == "glance-long" {
                        200
                    } else {
                        3
                    })
                    .join(" ");
                t.note = n;
            }
            (st.code, st.shot) = (None, None);
            st.kept = Some(Kept { toast: t.clone() });
            let glance = name.starts_with("glance");
            (st.peek, st.glance) = (Some(t.clone()), Some(t));
            if name.starts_with("kept") {
                What::Island(Island::Pill)
            } else if glance {
                What::Glance
            } else {
                What::Peek
            }
        }
        "reply" | "reply-long" | "reply-failed" | "pill-reply" | "home-news" | "start-news" | "tool-news" | "notes-reply" => {
            let n = &mut st.notes[0];
            n.reply = Some(smooth_core::toast::Reply { input: "box".into(), hint: "Type a reply".into(), arguments: String::new() });
            if name == "reply-long" {
                n.body = [n.body.as_str(); 9].join(" ");
            }
            (st.code, st.shot) = (None, None);
            match name {
                "pill-reply" | "home-news" | "start-news" | "tool-news" => {
                    st.toast = Some(Toast { note: n.clone(), until: Instant::now() + Duration::from_secs(60), to: To::Sender, full: String::new() });
                    match name {
                        "home-news" => What::Home,
                        "start-news" => What::Start,
                        "tool-news" => What::Tool(smooth_core::config::Tool::Calculator),
                        _ => What::Island(Island::Pill),
                    }
                }
                "notes-reply" => {
                    st.tab = Tab::Notes;
                    What::Home
                }
                _ => {
                    let stage = if name == "reply-failed" { Handing::Failed(os::answer::Outcome::Unknown) } else { Handing::Writing };
                    st.answering = Some(Answering { note: n.clone(), stage, letter: None, why: String::new(), late: false });
                    st.field = Some(Field::Reply);
                    if name != "reply" {
                        st.drafts.insert(Field::Reply, TextBox::new("Yes, see you at noon"));
                    }
                    What::Reply
                }
            }
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "find" | "find-time" | "find-question" | "find-bar" => {
            let q = match name {
                "find-time" => "what is the time in istambul",
                "find-question" => "how tall is the eiffel tower",
                "find-bar" => "eiffel",
                _ => "",
            };
            st.cfg.bar.order.insert(0, Island::Search);
            st.drafts.insert(Field::Search, TextBox::new(q));
            (st.field, st.finding) = (Some(Field::Search), Some(1));
            st.results = crate::search::results(st, q);
            if name == "find-question" {
                let a = |title: &str| {
                    crate::jobs::Learnt::Article(smooth_core::online::Article {
                    title: title.into(),
                    text: "The Eiffel Tower is a lattice tower in Paris, France. It is named after the engineer whose company designed and built it from 1887 to 1889. With its antennas it is 330 metres tall.".into(),
                    url: "https://en.wikipedia.org/".into(),
                })
                };
                st.results.extend(crate::search::beyond_hits(st, &[a("Eiffel Tower"), a("List of tallest towers")], true));
                crate::search::sort(&mut st.results);
                st.selected = 1;
            }
            if name == "find-bar" {
                return Some(vec![]);
            }
            What::Widget(Island::Search)
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        _ if name.starts_with("switcher-") => {
            use smooth_core::config::Switch;
            st.cfg.tools.switcher = Switch::ALL.iter().copied().find(|s| format!("{s:?}").to_lowercase() == name[9..])?;
            for (i, h) in st.switch.iter().enumerate() {
                st.stands.insert(*h, [[0, 0, 1920, 1040], [100, 90, 1100, 800], [960, 0, 1920, 1040], [700, 300, 1500, 900]][i % 4]);
            }
            st.selected = 1;
            What::Switcher
        }
        _ if name.starts_with("tool-") => {
            let t = smooth_core::config::Tool::ALL.iter().copied().find(|t| name[5..].starts_with(&t.id()))?;
            crate::views::tools::demo(st, &name[5..]);
            What::Tool(t)
        }
        "picture" => {
            st.cfg.look.picture = r"C:\Windows\Web\Wallpaper\Windows\img0.jpg".into();
            What::Home
        }
        "bar-stack" => {
            (st.code, st.shot, st.toast) = (None, None, None);
            let n = st.notes[0].clone();
            let ids: Vec<_> = st.tasks.iter().map(|t| t.id.clone()).take(6).collect();
            st.notes = ids.iter().zip([1, 27, 9, 128, 3, 4]).enumerate().map(|(i, (a, u))| os::notify::Note { id: i as u32, app: a.clone(), aumid: a.clone(), unread: u, ..n.clone() }).collect();
            return Some(vec![]);
        }
        "unread" | "handed" | "windows-unread" | "closed-unread" | "bar-unread" | "bar-news" | "bar-kept" | "bar-card" => {
            (st.code, st.shot) = (None, None);
            st.notes[0].reply = Some(smooth_core::toast::Reply { input: "box".into(), hint: "Type a reply".into(), arguments: String::new() });
            st.notes[0].earlier = vec!["Hello!".into(), "I have the prints from last week, all twelve of them, and the big one turned out really well".into()];
            st.notes[0].unread = 5;
            let mut more = st.notes[0].clone();
            more.earlier.clear();
            more.unread = 0;
            (more.id, more.title, more.reply) = (3, "Somebody with a rather long name".into(), None);
            more.body = "A longer message, to see that all of it is there and that nothing is cut off. ".repeat(5).trim().into();
            st.notes.push(more);
            match name {
                "unread" => What::Unread,
                "handed" => {
                    let n = st.notes[0].clone();
                    st.hand(&n, "Yes, see you at noon".into(), n.at);
                    What::Unread
                }
                "bar-unread" | "bar-news" | "bar-kept" | "bar-card" => {
                    let t = Toast { note: st.notes[0].clone(), until: Instant::now() + Duration::from_secs(60), to: To::Sender, full: String::new() };
                    if name != "bar-unread" {
                        use smooth_core::lyrics::{Line, Lyrics};
                        st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Search, Island::Pill, Island::Apps, Island::Ai, Island::Status];
                        (st.cfg.tools.lyrics, st.cfg.tools.lyrics_pill) = (true, true);
                        st.lyrics.song = st.track.as_ref().map(|t| (t.title.clone(), t.artist.clone())).unwrap_or_default();
                        st.lyrics.now = Lyrics::Timed(vec![Line { at: 0.0, text: "The words of the song stay here".into(), ..Default::default() }]);
                    }
                    match name {
                        "bar-news" => st.toast = Some(t),
                        "bar-kept" | "bar-card" => st.kept = Some(Kept { toast: t }),
                        _ => (),
                    }
                    return Some(vec![]);
                }
                "windows-unread" => {
                    st.owner.insert(401, "MSEdge".into());
                    st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights".into(), aumid: "MSEdge".into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
                    What::Windows("MSEdge".into())
                }
                _ => What::Windows(st.sender(&st.notes[1])),
            }
        }
        "windows" => What::Windows("Notes".into()),
        "group" | "group-named" | "group-menu" | "group-bar" | "group-onto" => {
            let id = |i: usize| st.apps[i].id.clone();
            let two = smooth_core::groups::Group { id: 2, name: String::new(), apps: vec![id(5), id(6)] };
            let four = smooth_core::groups::Group { id: 1, name: if name == "group" { String::new() } else { "Work".into() }, apps: vec![id(1), id(2), id(3), id(4)] };
            st.cfg.bar.groups = vec![four, two];
            st.drafts.insert(Field::Group, TextBox::new(&st.cfg.bar.groups[0].name));
            (st.code, st.shot) = (None, None);
            match name {
                "group-bar" => return Some(vec![]),
                "group-onto" => {
                    st.onto = Some(id(0));
                    return Some(vec![]);
                }
                "group-menu" => What::Menu(Menu::Group(1)),
                _ => What::Group(1),
            }
        }
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "quick-awake" => {
            st.awake = Some(smooth_core::awake::Awake::new(4, os::util::now()));
            What::Quick(Quick::Main)
        }
        "power-awake" => {
            st.awake = Some(smooth_core::awake::Awake::new(1, os::util::now()));
            What::Quick(Quick::Power)
        }
        "sketch" | "sketch-hide" => {
            sketch(st, name == "sketch-hide");
            What::Sketch
        }
        "tray-quick" | "tray-pins" | "tray-bar" | "tray-hidden" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                "tray-hidden" => {
                    let key = st.tray[1].pin_key.clone();
                    st.cfg.bar.toggle_tray_hidden(&key);
                    What::Quick(Quick::Tray)
                }
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" | "wifi-joining" => {
            st.net.scanning = name == "wifi-refreshing";
            if name == "wifi-joining" {
                (st.net.going, st.net.failed, st.wifi_ask) = (Some(("Harbour Guest".into(), true)), None, None);
            }
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "call" | "pill-call" => {
            st.code = None;
            st.sound.mics = vec![smooth_platform::audio::Device { id: "m".into(), name: "Microphone (USB Audio)".into(), headphones: false }];
            st.sound.mic = "m".into();
            st.sound.mic_muted = Some(name == "pill-call");
            st.call = Some(Call { exe: "Notes".into(), name: "Discord", since: Instant::now() - std::time::Duration::from_secs(200), deaf: false, quiet: false });
            if name == "pill-call" {
                What::Island(Island::Pill)
            } else {
                What::Quick(Quick::Call)
            }
        }
        "pill-watch" => {
            (st.code, st.timer) = (None, None);
            st.desk.watch.since = Some(std::time::Instant::now());
            What::Island(Island::Pill)
        }
        "pill-download" => {
            (st.code, st.timer, st.track) = (None, None, None);
            st.own.clear();
            st.events.clear();
            st.downloads = vec![smooth_core::downloads::Item { name: "A Large Game".into(), have: 3_400_000_000, total: Some(9_000_000_000), speed: 21_000_000.0, key: "steam:1".into() }];
            What::Island(Island::Pill)
        }
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-tray" => {
            st.called = Some(called_tray());
            What::Menu(Menu::Shell(1))
        }
        "menu-file" | "menu-desktop" | "menu-more" => {
            st.called = Some(called(name == "menu-desktop"));
            What::Menu(if name == "menu-more" { Menu::Under(1, crate::called::MORE) } else { Menu::Shell(1) })
        }
        "ask" | "ask-file" | "ask-long" => {
            st.ask = Some(asked(name));
            What::Ask
        }
        "work" | "work-small" | "work-paused" | "work-two" | "work-halt" | "work-same" => {
            st.work = Some(crate::work::Worked::new(worked(name), None));
            What::Work
        }
        "picks" | "picks-one" => {
            st.picks = Some(picked(if name == "picks" { 7 } else { 1 }));
            What::Picks
        }
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-wifi" => What::Menu(Menu::Wifi("Lighthouse".into())),
        "menu-wifi-forget" => What::Menu(Menu::WifiForget("Lighthouse".into())),
        "menu-device" => What::Menu(Menu::Device(1)),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode.starts_with("sung") {
                    use smooth_core::lyrics::{Line, Lyrics};
                    let text = match mode.strip_prefix("sung").unwrap_or("") {
                        "-long" => "A longer line of a made-up song that has to be written smaller",
                        "-longer" => "A line of a made-up song that is so long that it cannot be written small enough by any means",
                        "-break" => "",
                        _ => "A line of a made-up song",
                    };
                    st.near = mode.starts_with("sung-near");
                    st.held = st.near;
                    st.track.iter_mut().for_each(|t| t.playing = !mode.ends_with("paused"));
                    (st.cfg.tools.lyrics, st.cfg.tools.lyrics_pill) = (true, true);
                    if let Some(t) = &st.track {
                        st.lyrics.song = (t.title.clone(), t.artist.clone());
                    }
                    st.lyrics.now = Lyrics::Timed(vec![Line { at: 0.0, text: text.into(), ..Default::default() }]);
                } else if mode.starts_with("music") {
                    st.near = mode == "music-near";
                } else {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender, full: String::new() }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "light" => {
                        st.light.is(0.7, Instant::now());
                        st.light_until = Some(soon);
                    }
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// One of the pictures that come with Windows, or for a film the one of that name in another folder.
fn web(name: &str) -> String {
    match std::env::var("MYSHELL_PICTURES") {
        Ok(dir) => format!(r"{dir}\{}.jpg", name.rsplit('\\').next().unwrap_or(name)),
        _ => format!(r"C:\Windows\Web\{name}.jpg"),
    }
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = web(name);
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// A picture with one of everything on it.
fn sketch(st: &mut State, hide: bool) {
    use smooth_core::sketch::Tool;
    let path = web(r"Screen\img104");
    let Ok(p) = os::image::load(&path, 1920) else { return };
    let mut d = Drawing::new(path, &p);
    let s = &mut d.sketch;
    let (w, h) = (s.w, s.h);
    for (tool, color, a, b) in
        [(Tool::Box, 0, (0.08, 0.12), (0.34, 0.4)), (Tool::Arrow, 0, (0.55, 0.55), (0.36, 0.42)), (Tool::Marker, 2, (0.1, 0.8), (0.4, 0.82)), (Tool::Hide, 0, (0.62, 0.1), (0.9, 0.38))]
    {
        (s.tool, s.color) = (tool, color);
        s.press((a.0 * w, a.1 * h));
        s.drag((b.0 * w, b.1 * h));
        s.lift();
    }
    (s.tool, s.color) = (Tool::Pen, 4);
    s.press((w * 0.62, h * 0.8));
    for i in 1..60 {
        let t = i as f32 / 60.0;
        s.drag((w * (0.62 + 0.28 * t), h * (0.8 + 0.06 * (t * 18.0).sin())));
    }
    s.lift();
    if hide {
        s.tool = Tool::Hide;
    } else {
        (s.tool, s.color) = (Tool::Text, 0);
        s.press((w * 0.56, h * 0.57));
        s.write("Look here");
        st.drafts.insert(Field::Sketch, TextBox::new("Look here"));
        st.field = Some(Field::Sketch);
    }
    d.picture = Some(Bitmap::new(p.w, p.h, p.bgra));
    st.drawing = Some(d);
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            // What is typed on the bar, and what is found meanwhile.
            ("find" | "find-bar", _) if !value.is_empty() => {
                st.now = os::util::local_now();
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            ("reply", _) if !value.is_empty() => drop(st.drafts.insert(Field::Reply, TextBox::new(value))),
            // Without the words, for a film that sings them itself.
            ("tool-music-timed", Some(_)) => {
                st.lyrics.now = smooth_core::lyrics::Lyrics::Timed(vec![smooth_core::lyrics::Line { at: 0.0, text: " ".into(), ..Default::default() }]);
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                        // What lies under the page has to be painted first, and then the page once again.
                        if out.pieces.iter().any(|x| x.under) {
                            out.pieces.iter().filter(|x| x.under).for_each(|x| x.draw.paint(p, x.r));
                            views::draw(&mut Ui::new(p, &st, ctx), &what);
                        }
                        out.pieces.iter().filter(|x| !x.under).for_each(|x| x.draw.paint(p, x.r));
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let notes = notes(
        "## In short\nMyShell now keeps itself up to date, and tells you what each new version is about before you install it.\n\
        ## New\n- MyShell updates itself: the pill tells when there is a new version, one click brings it.\n- Windows can be moved to another screen by dragging their preview.\n\
        ## Improved\n- Alt+Tab lays windows out wider than tall.\n\
        ## Fixed\n- Notifications show the picture of whoever wrote.\n- The bar stays where it is after a new screen is plugged in.\n\
        ## Removed\n- The button for Dolby Atmos.",
    );
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, versions: if newer { 2 } else { 1 }, url: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

/// What a program could ask.
fn asked(name: &str) -> crate::ask::Asked {
    use smooth_platform::asks::{Button, Question};
    let disc = |n: i32, c: [u8; 4]| {
        let bgra = (0..n * n).flat_map(|i| if (i % n * 2 - n).pow(2) + (i / n * 2 - n).pow(2) < n * n { c } else { [0; 4] }).collect();
        Some(smooth_platform::image::Pixels { w: n as u32, h: n as u32, bgra })
    };
    let presses = |all: &[&str], main: usize| all.iter().enumerate().map(|(i, l)| Button { id: i as isize + 1, label: l.to_string(), main: i == main, enabled: true }).collect();
    let text = |all: &[&str]| all.iter().map(|t| t.to_string()).collect();
    crate::ask::Asked::new(match name {
        "ask" => Question {
            title: "Delete Multiple Items".into(),
            text: text(&["Are you sure you want to permanently delete all of these items?"]),
            sign: disc(32, [40, 180, 250, 255]),
            buttons: presses(&["Yes", "No"], 0),
            ..Default::default()
        },
        "ask-file" => Question {
            title: "Delete File".into(),
            text: text(&["Are you sure you want to permanently delete this file?", "Garden plan.txt", "Type: Text Document\nSize: 2.1 KB"]),
            picture: disc(60, [230, 200, 170, 255]),
            buttons: presses(&["Yes", "No"], 1),
            ..Default::default()
        },
        _ => Question {
            title: "Notes".into(),
            text: text(&["Do you want to save the changes to the plan for the garden before it is closed?", "What is not saved is gone."]),
            buttons: presses(&["Save them in the folder with the other plans", "Close it without saving them", "Cancel"], 0),
            ticks: Some((Button { id: 9, label: "Do this for all of them".into(), main: false, enabled: true }, true)),
            ..Default::default()
        },
    })
}

/// Files that are there already.
fn picked(n: usize) -> smooth_platform::picks::Picks {
    use smooth_platform::asks::Button;
    use smooth_platform::picks::{Pair, Picks, Side};
    let names = ["Garden plan.txt", "Terrace in the evening.jpg", "Seeds.xlsx", "Letter to the neighbours.docx", "Pond.png", "Roses.jpg", "Watering.txt"];
    let side = |date: &str, size: &str, on| Side { path: String::new(), date: date.into(), size: size.into(), on };
    let pair = |(i, name): (usize, &&str)| Some(Pair { name: name.to_string(), sides: [side("14-05-2026 04:00 PM", "2.1 KB", i != 1), side("02-05-2026 11:20 AM", "1.8 KB", i == 2)] });
    let button = |id, label: &str| Button { id, label: label.into(), main: false, enabled: true };
    Picks {
        window: 1,
        title: if n == 1 { "1 File Conflict".into() } else { format!("{n} Total File Conflicts") },
        ask: vec!["Which files do you want to keep?".into(), "If you select both versions, the copied file will have a number added to its name.".into()],
        heads: [("Files from Pictures".into(), false), ("Files already in Backup".into(), false)],
        pairs: names.iter().take(n).enumerate().map(pair).collect(),
        same: (n > 1).then(|| ("Skip 2 files with the same date and size".into(), true, false)),
        buttons: vec![button(1, "Continue"), button(2, "Cancel")],
        front: true,
        ..Default::default()
    }
}

/// What Windows could be doing with files.
fn worked(name: &str) -> smooth_platform::works::Work {
    use smooth_platform::works::{Halt, Job, Press, Work};
    let press = |id: &str, label: &str| Press { id: id.into(), label: label.into(), focus: false, enabled: true };
    let runs = |id: &str, about: &str, p: u32, paused: bool| Job {
        id: id.into(),
        about: about.into(),
        summary: format!("{}{p}% complete", if paused { "Paused - " } else { "" }),
        done: Some(p as f32 / 100.0),
        speed: if paused { String::new() } else { "48.2 MB/s".into() },
        rows: [("Name:", "Garden in spring.jpg"), ("Time remaining:", "About 20 seconds"), ("Items remaining:", "312 (964 MB)")].map(|(a, b)| (a.into(), b.into())).to_vec(),
        pause: Some(press("pause", "Pause")),
        cancel: Some(press("cancel", "Cancel")),
        paused,
        ..Default::default()
    };
    let asks = |about: &str, text: &[&str], all: &[&str], tick: bool| Job {
        id: "a".into(),
        about: about.into(),
        halt: Some(Halt {
            text: text.iter().map(|t| t.to_string()).collect(),
            picture: tick.then(|| smooth_platform::image::Pixels { w: 44, h: 56, bgra: [235, 235, 235, 255].repeat(44 * 56) }),
            buttons: all.iter().map(|l| press(l, l)).collect(),
            tick: tick.then(|| (press("all", "Do this for all current items"), false)),
        }),
        ..Default::default()
    };
    let one = runs("a", "Copying 1,204 items from Pictures to Backup", 39, name == "work-paused");
    let (title, jobs) = match name {
        "work-two" => ("39% complete", vec![one, runs("b", "Deleting 80 items from Downloads", 72, false)]),
        "work-halt" => {
            let text = [
                "The action can't be completed because the file is open in Notes\n\nClose the file and try again.",
                "Garden plan.txt",
                "Type: Text Document\nSize: 2.1 KB\nDate modified: 14-05-2026 04:00 PM",
                "Deleting 3 items from Documents",
            ];
            ("File In Use", vec![asks("", &text, &["Try Again", "Skip", "Cancel"], true)])
        }
        "work-same" => {
            let text = ["The destination has 2 files with the same names", "Copying 2 items from Pictures to Backup"];
            ("Replace or Skip Files", vec![asks("", &text, &["Replace the files in the destination", "Skip these files", "Let me decide for each file"], false)])
        }
        _ => ("39% complete", vec![one]),
    };
    Work { window: 1, title: title.into(), jobs, front: name != "work-small", ..Default::default() }
}

/// What a background app could have sent.
fn called_tray() -> crate::called::Called {
    use smooth_core::entries::{Entry, Sheet};
    let all = "Add a device|!Allow a device to connect|Show devices|-|*Start with Windows|>Send to|-|Open settings|-|Quit".split('|').enumerate();
    let one = |(i, s): (usize, &str)| {
        let (label, i) = (s.trim_start_matches(['>', '*', '!']).to_string(), i as u32 + 1);
        match s.as_bytes()[0] {
            b'-' => Entry::default(),
            b'>' => Entry { sub: i as u64, label, ..Default::default() },
            c => Entry { id: i, label, off: c == b'!', ticked: c == b'*', ..Default::default() },
        }
    };
    crate::called::Called::tray(Sheet { turn: 1, all: all.map(one).collect(), ..Default::default() })
}
/// What Explorer could have sent.
fn called(desktop: bool) -> crate::called::Called {
    use smooth_core::entries::{Entry, Icon, Sheet};
    let disc = || {
        let px = (0..256).flat_map(|i| if (i % 16 - 8i32).pow(2) + (i / 16 - 8i32).pow(2) < 52 { [60, 150, 250, 255] } else { [0; 4] }).collect();
        Icon { w: 16, h: 16, px }
    };
    const FILE: &str = "Open:open|Edit:edit|Print:print|>*Pack|Open with...:openas|Copy as path:copyaspath|Share:windows.modernshare|Restore previous versions:previousversions|-|>Send to|-|Cut:cut|Copy:copy|-|Create shortcut:link|Delete:delete|Rename:rename|-|Properties:properties";
    const DESKTOP: &str = ">View:view|>Sort by:arrange|>Group by:groupby|Refresh:refresh|-|!Paste:paste|-|>New:new|-|Display settings:display|Personalize:personalize";
    let one = |(i, s): (usize, &str)| {
        let (label, verb) = s.trim_start_matches(['>', '*', '!']).split_once(':').unwrap_or((s.trim_start_matches(['>', '*', '!']), ""));
        let (line, sub) = (s == "-", s.starts_with('>'));
        let id = if line || sub { 0 } else { i as u32 + 1 };
        Entry { id, sub: if sub { i as u64 + 1 } else { 0 }, label: label.into(), verb: verb.into(), off: s.starts_with('!'), icon: s.contains('*').then(disc), ..Default::default() }
    };
    let all = if desktop { DESKTOP } else { FILE }.split('|').enumerate().map(one).collect();
    crate::called::Called::new(Sheet { turn: 1, things: !desktop, all, ..Default::default() }, desktop)
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, w: &What, r: Rect, radius: f32) {
    let tint = st.ink(w).tint;
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, tint.0), (1.0, tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        // What lies under the page has to be painted first, and then the page once again.
        if out.pieces.iter().any(|x| x.under) {
            out.pieces.iter().filter(|x| x.under).for_each(|x| x.draw.paint(p, x.r));
            views::draw(&mut Ui::new(p, st, ctx), w);
        }
        out.pieces.iter().filter(|x| !x.under).for_each(|x| x.draw.paint(p, x.r));
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some((r, t, s, _)) = &out.verse {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(l) = o.sung {
                    l.still(p);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, &what, r, views::radius(&what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, x, r, views::radius(x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    (st.pal, st.bar_pal) = (st.cfg.look.palette(dark, st.accent), st.cfg.bar_palette(dark, st.accent));
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        shuffle: Some(true),
        repeat: Some(os::media::Repeat::Nothing),
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        atmos: os::audio::Atmos::On,
        app: None,
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
        ..Default::default()
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |id, n: &str, connected, battery| os::net::Bluetooth { id, name: n.into(), able: id < 4, connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        going: None,
        failed: Some("Harbour Guest".into()),
        kept: None,
        devices: vec![bt(1, "Headphones", true, Some(80)), bt(2, "Speaker", false, None), bt(3, "Earbuds", false, None), bt(4, "Keyboard", false, None)],
        joining: Some((2, true)),
        lost: Some(3),
    };
    st.wifi_ask = Some("Library".into());
    st.how = Some(4);
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.whole = os::stats::Whole { gpu: Some(0.18), processes: 284, threads: 4310, moved: 5.2e6, up_for: 93_000 };
    st.loads = (0..60).map(|i| [0.8 + 0.02 * (i as f32 * 0.2).sin(), 0.1 + 0.1 * (i as f32 * 0.9).sin().abs(), 0.18 + 0.1 * (i as f32 * 0.4).cos()]).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process {
            exe: format!(r"C:\Windows\{}.exe", p.0),
            cpu: p.1,
            memory: p.2 << 20,
            moved: p.1 as f64 * 4e7,
            gpu: p.1 / 2.0,
            parts: 1 + (p.2 / 200) as u32,
            saving: (p.0 == "regedit") as u32,
            each: (0..1 + (p.2 / 200) as u32).map(|i| os::stats::Part { pid: 4100 + i, cpu: p.1 / (i + 1) as f32, memory: (p.2 << 20) / (i as u64 + 2) }).collect(),
        })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        earlier: vec![],
        unread: 0,
        at: utc - ago,
        face: None,
        link: None,
        reply: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false, link: String::new() };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent::new("Call the bank", day.at(17 * 60 + 30))];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "ChatGPT", "ChatGPT", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
