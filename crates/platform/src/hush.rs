//! Windows plays its sound for every notification, also when a program only tells an old message again. For those the
//! sounds of Windows are silent for a moment. The mute in its volume mixer is used for that, and always taken back.
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

/// The sound starts about a second after the notification has come, and lasts one or two.
const MOMENT: Duration = Duration::from_millis(3500);

/// The switches of the sounds of Windows, on every output.
fn switches() -> Result<Vec<ISimpleAudioVolume>> {
    let mut out = vec![];
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..all.GetCount()? {
            let of = || -> Result<Vec<ISimpleAudioVolume>> {
                let m: IAudioSessionManager2 = all.Item(i)?.Activate(CLSCTX_ALL, None)?;
                let l = m.GetSessionEnumerator()?;
                let ours = |c: &IAudioSessionControl2| c.IsSystemSoundsSession().0 == 0;
                Ok((0..l.GetCount()?).filter_map(|i| l.GetSession(i).ok()?.cast().ok()).filter(ours).filter_map(|c| c.cast().ok()).collect())
            };
            out.extend(of().into_iter().flatten());
        }
    }
    Ok(out)
}
/// Remembers that it was us, for the next copy of the program in case this one does not get to it.
fn note() -> std::path::PathBuf {
    crate::util::data_dir().join("hushed")
}
/// Those that were not silent already, which is up to the user.
fn silence() -> Vec<ISimpleAudioVolume> {
    let loud: Vec<_> = switches().unwrap_or_default().into_iter().filter(|s| unsafe { s.GetMute() }.is_ok_and(|m| !m.as_bool())).collect();
    if loud.is_empty() || std::fs::write(note(), "").is_err() {
        return vec![];
    }
    loud.iter().for_each(|s| drop(unsafe { s.SetMute(true, std::ptr::null()) }));
    loud
}
fn speak(held: &mut Vec<ISimpleAudioVolume>) {
    if held.is_empty() {
        return;
    }
    let mut fine = true;
    for s in held.drain(..) {
        fine &= unsafe { s.SetMute(false, std::ptr::null()) }.is_ok();
    }
    if fine {
        let _ = std::fs::remove_file(note());
    }
}
/// Something has come: only an old message again, or news, which may be heard.
pub(crate) fn heard(old: bool) {
    static KEEPER: OnceLock<Sender<bool>> = OnceLock::new();
    let keeper = KEEPER.get_or_init(|| {
        let (tx, rx) = channel();
        crate::util::thread("hush", move || {
            let (mut held, mut until) = (vec![], None::<Instant>);
            loop {
                let next = match until {
                    Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                    None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                until = match next {
                    Ok(true) => {
                        if held.is_empty() {
                            held = silence();
                        }
                        Some(Instant::now() + MOMENT)
                    }
                    _ => None,
                };
                if until.is_none() {
                    speak(&mut held);
                }
                if next == Err(RecvTimeoutError::Disconnected) {
                    break;
                }
            }
        });
        tx
    });
    let _ = keeper.send(old);
}
/// Give Windows its sounds back when a copy that is gone still had them silent. From any process.
pub(crate) fn restore() {
    if note().exists() {
        speak(&mut switches().unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes the sounds of Windows silent for some seconds. Wants a `MYSHELL_HOME` of its own.
    #[test]
    #[ignore]
    fn silent_for_a_moment_only() {
        std::env::var_os("MYSHELL_HOME").expect("a folder for this test");
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let loud = || switches().unwrap().iter().filter(|s| !unsafe { s.GetMute() }.unwrap().as_bool()).count();
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let before = loud();
        assert!(before > 0, "the user has them silent");
        let t = Instant::now();
        heard(true);
        while loud() > 0 && t.elapsed() < MOMENT {
            wait(2);
        }
        println!("{before} silent after {:?}", t.elapsed());
        assert!(loud() == 0 && note().exists());
        // One more keeps it so.
        wait(2000);
        heard(true);
        wait(2500);
        assert_eq!(loud(), 0);
        wait(1500);
        assert!(loud() == before && !note().exists());
        // News are heard at once.
        heard(true);
        wait(300);
        assert_eq!(loud(), 0);
        heard(false);
        wait(200);
        assert_eq!(loud(), before);
        // Left behind by a copy that was ended.
        let held = silence();
        assert_eq!(loud(), 0);
        drop(held);
        restore();
        assert!(loud() == before && !note().exists());
    }
}
