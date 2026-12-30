//! Connects Bluetooth headphones, speakers and phones, and lets go of them, the way the sound settings of Windows do it.
//! Mice, keyboards and the like have nothing for that: those come by themselves when they are switched on.
use windows::core::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VT_CLSID;

/// Every part a Bluetooth device plays or listens through, and which device it belongs to.
fn parts() -> Result<Vec<(u128, IKsControl)>> {
    const CONTAINER: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        // One that is not connected counts as unplugged.
        let all = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0))?;
        let mut out = vec![];
        for i in 0..all.GetCount()? {
            let part = || -> Result<(u128, IKsControl)> {
                let d = all.Item(i)?;
                let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
                let id = t.GetConnector(0)?.GetDeviceIdConnectedTo()?;
                let there = e.GetDevice(id);
                CoTaskMemFree(Some(id.0 as _));
                let c: IKsControl = there?.Activate(CLSCTX_ALL, None)?;
                // Others do not know this question.
                ask(&c, KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_BASICSUPPORT)?;
                let v = d.OpenPropertyStore(STGM_READ)?.GetValue(&CONTAINER)?;
                let at = v.Anonymous.Anonymous.Anonymous.puuid;
                if v.Anonymous.Anonymous.vt != VT_CLSID || at.is_null() {
                    return Err(Error::empty());
                }
                Ok(((*at).to_u128(), c))
            };
            out.extend(part());
        }
        Ok(out)
    }
}
fn ask(c: &IKsControl, what: KSPROPERTY_BTAUDIO, how: u32) -> Result<()> {
    let p = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: what.0 as u32, Flags: how } } };
    let (mut answer, mut n) = (0u32, 0);
    let len = if how == KSPROPERTY_TYPE_BASICSUPPORT { 4 } else { 0 };
    unsafe { c.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, &mut answer as *mut _ as _, len, &mut n) }
}
/// The devices that can be connected from here.
pub fn able() -> Vec<u128> {
    parts().unwrap_or_default().into_iter().map(|p| p.0).collect()
}
/// Ask for it. Windows says at once that it has heard, and needs a few seconds. `false`: there is nobody to ask.
pub fn join(device: u128, on: bool) -> bool {
    let what = if on { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT };
    let mut heard = false;
    for (_, c) in parts().unwrap_or_default().iter().filter(|p| p.0 == device) {
        heard |= ask(c, what, KSPROPERTY_TYPE_GET).is_ok();
    }
    heard
}
