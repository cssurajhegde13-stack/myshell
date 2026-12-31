//! Connection, Wi-Fi networks, Bluetooth.
use crate::Post;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Networking::Connectivity::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wifi {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub known: bool,
    pub connected: bool,
    /// What Windows calls it; not always the name of the network.
    pub profile: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bluetooth {
    /// Two can have the same name.
    pub id: u128,
    pub name: String,
    /// It can be connected from here; others come by themselves when they are switched on.
    pub able: bool,
    pub connected: bool,
    pub battery: Option<u8>,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub online: bool,
    /// Name of the connection; the network's name on Wi-Fi.
    pub name: String,
    pub wireless: bool,
    /// 0–4.
    pub bars: u8,
    /// `None`: this computer has no such radio.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub networks: Vec<Wifi>,
    pub scanning: bool,
    /// Windows wants the location permission before it lists networks.
    pub blocked: bool,
    /// The network that is being joined, or with `false` left.
    pub going: Option<(String, bool)>,
    /// The network that could not be joined last time.
    pub failed: Option<String>,
    /// The one that Windows would not forget.
    pub kept: Option<String>,
    pub devices: Vec<Bluetooth>,
    /// The Bluetooth device that is being connected, or with `false` let go of.
    pub joining: Option<(u128, bool)>,
    /// The one with which that did not work last time.
    pub lost: Option<u128>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    /// Look around for Wi-Fi networks.
    Scan,
    Scanned(Instant),
    /// List paired Bluetooth devices.
    Devices,
    WifiPower(bool),
    BluetoothPower(bool),
    /// Connect this Bluetooth device, or let go of it.
    Join(u128, bool),
    /// See whether that has worked; so many looks are left.
    Joined(u128, bool, u8),
    Connect(String, Option<String>),
    /// See whether joining or leaving has worked. Which attempt it was, and how many looks are left.
    Check(u32, u8),
    Disconnect(String),
    /// Leave this network, and forget its password.
    Forget(String),
}

fn radio(kind: RadioKind) -> Option<Radio> {
    Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|k| k == kind))
}
fn power(kind: RadioKind, on: bool) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    if let Some(r) = radio(kind) {
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
    }
}

fn status(n: &mut Net) {
    (n.online, n.name, n.wireless, n.bars) = (false, String::new(), false, 0);
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return };
    n.online = p.GetNetworkConnectivityLevel().is_ok_and(|l| l == NetworkConnectivityLevel::InternetAccess);
    n.wireless = p.IsWlanConnectionProfile().unwrap_or(false);
    n.name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
    n.bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4).min(4);
}

struct Entry {
    wifi: Wifi,
    auth: DOT11_AUTH_ALGORITHM,
    cipher: DOT11_CIPHER_ALGORITHM,
}
struct Wlan {
    handle: HANDLE,
    interface: GUID,
}
impl Wlan {
    fn open() -> Option<Wlan> {
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut l = std::ptr::null_mut();
            let mut w = Wlan { handle: h, interface: GUID::zeroed() };
            if WlanEnumInterfaces(h, None, &mut l) != 0 || l.is_null() {
                return None;
            }
            let ifaces = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize);
            let picked = ifaces
                .iter()
                .find(|i| i.isState == wlan_interface_state_connected)
                .or_else(|| ifaces.iter().find(|i| i.isState != wlan_interface_state_not_ready))
                .or_else(|| ifaces.first())
                .map(|i| i.InterfaceGuid);
            WlanFreeMemory(l as _);
            picked.map(|interface| {
                w.interface = interface;
                w
            })
        }
    }
    fn entries(&self) -> std::result::Result<Vec<Entry>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(self.handle, &self.interface, 0, None, &mut l);
            if r != 0 || l.is_null() {
                return Err(r);
            }
            let mut out: Vec<Entry> = vec![];
            for n in std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) {
                let s = &n.dot11Ssid;
                let ssid = String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let w = Wifi {
                    ssid,
                    signal: n.wlanSignalQuality,
                    secure: n.bSecurityEnabled.as_bool(),
                    known: n.dwFlags & 2 != 0,
                    connected: n.dwFlags & 1 != 0,
                    profile: crate::util::text(&n.strProfileName),
                };
                match out.iter_mut().find(|o| o.wifi.ssid == w.ssid) {
                    Some(o) => {
                        if (!o.wifi.secure && w.secure) || (w.secure == o.wifi.secure && w.signal > o.wifi.signal) {
                            o.auth = n.dot11DefaultAuthAlgorithm;
                            o.cipher = n.dot11DefaultCipherAlgorithm;
                        }
                        o.wifi.signal = o.wifi.signal.max(w.signal);
                        o.wifi.known |= w.known;
                        // Two different ones can have the same name. Better to ask for a password in vain.
                        o.wifi.secure |= w.secure;
                        if o.wifi.profile.is_empty() {
                            o.wifi.profile = w.profile;
                        }
                        o.wifi.connected |= w.connected;
                    }
                    None => out.push(Entry { wifi: w, auth: n.dot11DefaultAuthAlgorithm, cipher: n.dot11DefaultCipherAlgorithm }),
                }
            }
            WlanFreeMemory(l as _);
            out.sort_by_key(|e| (!e.wifi.connected, !e.wifi.known, std::cmp::Reverse(e.wifi.signal)));
            Ok(out)
        }
    }
    fn read(&self, net: &mut Net) {
        match self.list() {
            Ok(l) => (net.networks, net.blocked) = (l, false),
            Err(e) => net.blocked = e == ERROR_ACCESS_DENIED.0,
        }
    }
    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        self.entries().map(|v| v.into_iter().map(|e| e.wifi).collect())
    }
    /// `Some(forget_on_fail)` when a connection attempt started.
    fn connect(&self, ssid: &str, password: Option<&str>) -> Option<bool> {
        let entries = self.entries().unwrap_or_default();
        // Gone since the list was shown.
        let e = entries.iter().find(|e| e.wifi.ssid == ssid)?;
        let save = |xml: String, replace: bool| unsafe {
            let mut why = 0;
            WlanSetProfile(self.handle, &self.interface, 0, &HSTRING::from(xml), None, replace, None, &mut why) == 0
        };
        let (name, forget_on_fail) = match password {
            Some(p) => {
                let xml = profile_for(ssid, p, e.auth, e.cipher)?;
                if !save(xml, true) {
                    return None;
                }
                (ssid, !e.wifi.known)
            }
            None if e.wifi.known => (e.wifi.profile.as_str(), false),
            None if !e.wifi.secure => {
                let xml = profile_for(ssid, "", e.auth, e.cipher)?;
                if !save(xml, false) {
                    return None;
                }
                (ssid, false)
            }
            None => return None,
        };
        let name = HSTRING::from(name);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        if unsafe { WlanConnect(self.handle, &self.interface, &c, None) } != 0 {
            if forget_on_fail {
                self.forget(ssid);
            }
            return None;
        }
        Some(forget_on_fail)
    }
    fn forget(&self, profile: &str) -> bool {
        unsafe { WlanDeleteProfile(self.handle, &self.interface, &HSTRING::from(profile), None) == 0 }
    }
    fn leave(&self) {
        unsafe {
            WlanDisconnect(self.handle, &self.interface, None);
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, None);
        }
    }
}

// WlanScan returns before Windows has a new list. Keep the handle until the
// answer, without holding up requests to join a network or switch Wi-Fi off.
struct Scan {
    // Dropped first: WlanCloseHandle waits for callbacks using `notice`.
    wlan: Wlan,
    notice: Arc<Notice>,
}
struct Notice {
    interface: GUID,
    until: Instant,
    tx: Sender<Cmd>,
}
unsafe extern "system" fn scanned(data: *mut L2_NOTIFICATION_DATA, context: *mut std::ffi::c_void) {
    let (Some(d), Some(n)) = (unsafe { data.as_ref() }, unsafe { context.cast::<Notice>().as_ref() }) else { return };
    if d.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM || d.InterfaceGuid != n.interface {
        return;
    }
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    if code == wlan_notification_acm_scan_complete || code == wlan_notification_acm_scan_fail {
        let _ = n.tx.send(Cmd::Scanned(n.until));
    }
}
impl Scan {
    fn start(wlan: Wlan, tx: Sender<Cmd>) -> Option<Self> {
        let notice = Arc::new(Notice { interface: wlan.interface, until: Instant::now() + Duration::from_secs(4), tx });
        let scan = Self { wlan, notice };
        let w = &scan.wlan;
        unsafe {
            // If notifications are unavailable the deadline still gives us one fresh read.
            WlanRegisterNotification(w.handle, WLAN_NOTIFICATION_SOURCE_ACM, false, Some(scanned), Some(Arc::as_ptr(&scan.notice).cast()), None, None);
            (WlanScan(w.handle, &w.interface, None, None, None) == 0).then_some(scan)
        }
    }
    fn next(rx: &Receiver<Cmd>, until: Option<Instant>) -> Option<Cmd> {
        let Some(until) = until else { return rx.recv().ok() };
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => Some(Cmd::Scanned(until)),
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

fn profile_for(ssid: &str, password: &str, auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM) -> Option<String> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let enc = if cipher == DOT11_CIPHER_ALGO_TKIP { "TKIP" } else { "AES" };
    let (auth_name, enc_name, mode, has_key) = match auth {
        DOT11_AUTH_ALGO_80211_OPEN => ("open", "none", "manual", false),
        DOT11_AUTH_ALGO_WPA3_SAE => ("WPA3SAE", "AES", "auto", true),
        DOT11_AUTH_ALGO_RSNA_PSK => ("WPA2PSK", enc, "auto", true),
        DOT11_AUTH_ALGO_WPA_PSK => ("WPAPSK", enc, "auto", true),
        _ => return None,
    };
    if has_key && password.is_empty() {
        return None;
    }
    let key = if has_key { format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", esc(password)) } else { String::new() };
    // Anybody can put up an open network with the same name, so those are never joined unasked.
    let s = esc(ssid);
    Some(format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{s}</name><SSIDConfig><SSID><name>{s}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security><authEncryption><authentication>{auth_name}</authentication><encryption>{enc_name}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>"))
}

/// What the paired Bluetooth devices are called.
pub(crate) fn paired_names() -> Vec<String> {
    paired().into_iter().map(|d| d.name).collect()
}
fn paired() -> Vec<Bluetooth> {
    const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
    const CONTAINER: &HSTRING = h!("System.Devices.Aep.ContainerId");
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let ask = |selector: Result<HSTRING>| -> Result<Vec<Bluetooth>> {
        let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone(), CONTAINER.clone()].into();
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &props)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let on = d.Properties().ok()?.Lookup(CONNECTED).ok().and_then(|v| v.cast::<windows::Foundation::IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
                let id = d.Properties().ok()?.Lookup(CONTAINER).ok().and_then(|v| v.cast::<windows::Foundation::IReference<GUID>>().ok()?.Value().ok());
                Some(Bluetooth { id: id.map_or(0, |g| g.to_u128()), name: d.Name().ok()?.to_string(), connected: on, ..Default::default() })
            })
            .collect())
    };
    let mut out = ask(BluetoothDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default();
    for d in ask(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        match out.iter_mut().find(|o| o.name == d.name) {
            Some(o) => o.connected |= d.connected,
            None => out.push(d),
        }
    }
    let able = crate::joins::able();
    for d in &mut out {
        d.able = d.id != 0 && able.contains(&d.id);
    }
    // Battery levels hang on a driver-level device with a similar name.
    if out.iter().any(|d| d.connected) {
        let levels = || -> Result<Vec<(String, u8)>> {
            let props: windows_collections::IIterable<HSTRING> = vec![BATTERY.clone()].into();
            let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(h!("System.Devices.DeviceInstanceId:~<\"BTH\""), &props, DeviceInformationKind::Device)?.join()?;
            Ok(all
                .into_iter()
                .filter_map(|d| {
                    let v = d.Properties().ok()?.Lookup(BATTERY).ok()?.cast::<windows::Foundation::IReference<u8>>().ok()?.Value().ok()?;
                    Some((d.Name().ok()?.to_string(), v))
                })
                .collect())
        };
        for (name, v) in levels().unwrap_or_default() {
            if let Some(d) = out.iter_mut().find(|d| d.connected && name.starts_with(&d.name)) {
                d.battery = Some(v.min(100));
            }
        }
    }
    out.retain(|d| !d.name.is_empty());
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

/// Whether this network has been joined, or left.
fn arrived(all: &[Wifi], ssid: &str, on: bool) -> bool {
    all.iter().any(|w| w.ssid == ssid && w.connected) == on
}
/// How often to look whether something has worked, and for how long: about a quarter of a minute.
const LOOK: u64 = 400;
const LOOKS: u8 = 40;

/// Whether it has worked, once that is known.
fn so_far(all: &[Bluetooth], id: u128, on: bool, left: u8) -> Option<bool> {
    match all.iter().find(|d| d.id == id) {
        Some(d) if d.connected == on => Some(true),
        // Not even paired any more.
        None => Some(!on),
        _ => (left == 0).then_some(false),
    }
}

pub fn start(post: Post<Net>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("network", move || {
        let send = own.clone();
        let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
            let _ = send.send(Cmd::Refresh);
            Ok(())
        }));
        for kind in [RadioKind::WiFi, RadioKind::Bluetooth] {
            if let Some(r) = radio(kind) {
                let send = own.clone();
                let _ = r.StateChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                    let _ = send.send(Cmd::Refresh);
                    Ok(())
                }));
                // Keep it: the event dies with the object.
                std::mem::forget(r);
            }
        }
        let mut net = Net::default();
        let mut pending: Option<Scan> = None;
        let mut last = None;
        let mut cmd = Cmd::Refresh;
        // Counts the attempts to join or leave a network, so that nobody waits for an earlier one.
        let mut turn = 0u32;
        // Saved with a password that has yet to prove right.
        let mut unsure: Option<String> = None;
        loop {
            let scan = matches!(cmd, Cmd::Scan);
            let devices = matches!(cmd, Cmd::Devices | Cmd::Join(..) | Cmd::Joined(..));
            let mut look = None;
            match cmd {
                Cmd::Scanned(until) => {
                    // An answer can arrive just after its timeout, even during another scan.
                    if let Some(done) = pending.take_if(|s| s.notice.until == until) {
                        done.wlan.read(&mut net);
                    }
                }
                Cmd::WifiPower(on) => {
                    turn += 1;
                    net.going = None;
                    power(RadioKind::WiFi, on);
                }
                Cmd::BluetoothPower(on) => power(RadioKind::Bluetooth, on),
                Cmd::Join(id, on) => {
                    (net.joining, net.lost) = (Some((id, on)), None);
                    // Said right away, so that a second failure is news as well.
                    last = Some(net.clone());
                    post(net.clone());
                    if crate::joins::join(id, on) {
                        later(&own, LOOK, Cmd::Joined(id, on, LOOKS));
                    } else {
                        (net.joining, net.lost) = (None, Some(id));
                    }
                }
                Cmd::Joined(id, on, left) => look = Some((id, on, left)),
                Cmd::Connect(ssid, pw) => {
                    turn += 1;
                    (net.going, net.failed, net.kept) = (Some((ssid.clone(), true)), None, None);
                    // Said right away, so that nobody wonders whether the click was heard.
                    last = Some(net.clone());
                    post(net.clone());
                    let w = Wlan::open();
                    // Somebody changed their mind before the password of another one was tried.
                    if let (Some(w), Some(other)) = (&w, unsure.take_if(|u| *u != ssid)) {
                        if w.list().is_ok_and(|l| !arrived(&l, &other, true)) {
                            w.forget(&other);
                        }
                    }
                    match w.as_ref().and_then(|w| w.connect(&ssid, pw.as_deref())) {
                        Some(new) => {
                            if new {
                                unsure = Some(ssid);
                            }
                            later(&own, LOOK, Cmd::Check(turn, LOOKS));
                        }
                        None => {
                            (net.going, net.failed) = (None, Some(ssid));
                            later(&own, 0, Cmd::Scan);
                        }
                    }
                }
                Cmd::Check(t, left) if t == turn => {
                    if let Some((ssid, on)) = net.going.clone() {
                        match Wlan::open() {
                            Some(w) if w.list().is_ok_and(|l| arrived(&l, &ssid, on)) => {
                                net.going = None;
                                if on {
                                    unsure = None;
                                }
                                w.read(&mut net);
                            }
                            Some(_) if left > 0 => later(&own, LOOK, Cmd::Check(t, left - 1)),
                            w => {
                                net.going = None;
                                if let Some(w) = w {
                                    // A wrong password must not stay, or nobody would be asked for the right one.
                                    if on && unsure.take_if(|u| *u == ssid).is_some() {
                                        w.forget(&ssid);
                                    }
                                    w.read(&mut net);
                                }
                                if on {
                                    net.failed = Some(ssid);
                                }
                                later(&own, 0, Cmd::Scan);
                            }
                        }
                    }
                }
                Cmd::Disconnect(ssid) => {
                    turn += 1;
                    if let Some(w) = Wlan::open() {
                        net.going = Some((ssid, false));
                        w.leave();
                        later(&own, LOOK / 2, Cmd::Check(turn, LOOKS));
                    }
                }
                Cmd::Forget(ssid) => {
                    (net.failed, net.kept) = (None, None);
                    if let Some(w) = Wlan::open() {
                        let e = w.list().ok().and_then(|l| l.into_iter().find(|e| e.ssid == ssid));
                        // Gone from the list means out of reach, and then there is nothing to say its name by.
                        if e.as_ref().is_some_and(|e| e.known && w.forget(&e.profile)) {
                            unsure.take_if(|u| *u == ssid);
                            if e.is_some_and(|e| e.connected) || net.going.as_ref().is_some_and(|g| g.0 == ssid) {
                                turn += 1;
                                net.going = Some((ssid, false));
                                w.leave();
                                later(&own, LOOK / 2, Cmd::Check(turn, LOOKS));
                            }
                        } else {
                            net.kept = Some(ssid);
                        }
                        w.read(&mut net);
                    }
                }
                _ => {}
            }
            status(&mut net);
            let on = |k| radio(k).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
            (net.wifi, net.bluetooth) = (on(RadioKind::WiFi), on(RadioKind::Bluetooth));
            if net.wifi != Some(true) {
                pending = None;
            } else if scan && pending.is_none() {
                if let Some(w) = Wlan::open() {
                    w.read(&mut net);
                    if !net.blocked {
                        pending = Scan::start(w, own.clone());
                    }
                }
            }
            net.scanning = pending.is_some();
            if devices {
                net.devices = if net.bluetooth == Some(true) { paired() } else { vec![] };
            }
            // Another one may have been asked for since.
            if let Some((id, on, left)) = look.filter(|l| net.joining == Some((l.0, l.1))) {
                match so_far(&net.devices, id, on, left) {
                    Some(fine) => (net.joining, net.lost) = (None, (!fine).then_some(id)),
                    None => later(&own, LOOK, Cmd::Joined(id, on, left - 1)),
                }
            }
            if last.as_ref() != Some(&net) {
                last = Some(net.clone());
                post(net.clone());
            }
            let Some(c) = Scan::next(&rx, pending.as_ref().map(|s| s.notice.until)) else { break };
            cmd = c;
        }
    });
    tx
}
fn later(tx: &Sender<Cmd>, ms: u64, c: Cmd) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(c);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_again_only_when_our_adapter_finishes_scanning() {
        let (tx, rx) = channel();
        let n = Notice { interface: GUID::from_u128(1), until: Instant::now(), tx };
        let notify = |interface, code: WLAN_NOTIFICATION_ACM| {
            let mut data = L2_NOTIFICATION_DATA { NotificationSource: WLAN_NOTIFICATION_SOURCE_ACM, NotificationCode: code.0 as u32, InterfaceGuid: interface, ..Default::default() };
            unsafe { scanned(&mut data, std::ptr::from_ref(&n).cast_mut().cast()) };
        };
        notify(GUID::from_u128(2), wlan_notification_acm_scan_complete);
        notify(n.interface, wlan_notification_acm_connection_complete);
        assert!(rx.try_recv().is_err());
        for code in [wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail] {
            notify(n.interface, code);
            assert!(matches!(rx.try_recv(), Ok(Cmd::Scanned(t)) if t == n.until));
        }
    }

    #[test]
    fn a_missing_notification_leaves_other_requests_free_and_still_updates_the_list() {
        let (tx, rx) = channel();
        tx.send(Cmd::Disconnect(String::new())).unwrap();
        assert!(matches!(Scan::next(&rx, Some(Instant::now() + Duration::from_secs(4))), Some(Cmd::Disconnect(_))));
        let until = Instant::now();
        assert!(matches!(Scan::next(&rx, Some(until)), Some(Cmd::Scanned(t)) if t == until));
    }
    #[test]
    fn a_network_is_joined_once_it_says_so_and_left_once_it_does_not() {
        let w = |ssid: &str, connected| Wifi { ssid: ssid.into(), connected, ..Default::default() };
        let all = [w("Lighthouse", true), w("Library", false)];
        assert!(arrived(&all, "Lighthouse", true) && !arrived(&all, "Lighthouse", false));
        assert!(!arrived(&all, "Library", true) && arrived(&all, "Library", false));
        // Out of reach meanwhile.
        assert!(!arrived(&all, "Harbour", true) && arrived(&all, "Harbour", false));
    }
    #[test]
    fn a_device_is_waited_for_but_not_forever() {
        let d = |id, connected| Bluetooth { id, connected, ..Default::default() };
        let all = [d(1, false), d(2, true)];
        assert_eq!((so_far(&all, 1, true, 5), so_far(&all, 1, true, 0)), (None, Some(false)));
        assert_eq!((so_far(&all, 2, true, 5), so_far(&all, 1, false, 5), so_far(&all, 2, false, 0)), (Some(true), Some(true), Some(false)));
        // Removed meanwhile.
        assert_eq!((so_far(&all, 3, true, 5), so_far(&all, 3, false, 5)), (Some(false), Some(true)));
    }
    /// Changes nothing: which of the paired devices can be connected from here.
    #[test]
    #[ignore]
    fn who_can_be_connected() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        for _ in 0..2 {
            let t = Instant::now();
            println!("able {:x?} after {:?}", crate::joins::able(), t.elapsed());
        }
        let t = Instant::now();
        for d in paired() {
            println!("{:x} {:<22} connected {:<5} able {}", d.id >> 96, d.name, d.connected, d.able);
        }
        println!("after {:?}", t.elapsed());
    }
    #[test]
    fn open_profile() {
        let p = profile_for("open", "", DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_NONE).unwrap();
        assert!(
            p.contains("<authentication>open</authentication>") && p.contains("<encryption>none</encryption>") && p.contains("<connectionMode>manual</connectionMode>") && !p.contains("sharedKey")
        );
    }
    #[test]
    fn wpa2_and_wpa_profiles() {
        let wpa2_aes = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            wpa2_aes.contains("<authentication>WPA2PSK</authentication>")
                && wpa2_aes.contains("<encryption>AES</encryption>")
                && wpa2_aes.contains("<connectionMode>auto</connectionMode>")
                && wpa2_aes.contains("<keyMaterial>secret</keyMaterial>")
        );
        let wpa2_tkip = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa2_tkip.contains("<authentication>WPA2PSK</authentication>") && wpa2_tkip.contains("<encryption>TKIP</encryption>"));
        let wpa_aes = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(wpa_aes.contains("<authentication>WPAPSK</authentication>") && wpa_aes.contains("<encryption>AES</encryption>"));
        let wpa_tkip = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa_tkip.contains("<authentication>WPAPSK</authentication>") && wpa_tkip.contains("<encryption>TKIP</encryption>"));
    }
    #[test]
    fn wpa3_sae_profile() {
        let p = profile_for("modern", "secret", DOT11_AUTH_ALGO_WPA3_SAE, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            p.contains("<authentication>WPA3SAE</authentication>") && p.contains("<encryption>AES</encryption>") && p.contains("<connectionMode>auto</connectionMode>") && p.contains("<sharedKey>")
        );
    }
    #[test]
    fn names_cannot_break_the_profile() {
        let p = profile_for("a<b>&\"c", "p&<w\">", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(p.contains("<name>a&lt;b&gt;&amp;&quot;c</name>") && p.contains("<keyMaterial>p&amp;&lt;w&quot;&gt;</keyMaterial>"));
    }
    #[test]
    fn enterprise_and_empty_password_rejected() {
        for auth in [DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3, DOT11_AUTH_ALGO_WPA3_ENT, DOT11_AUTH_ALGO_WPA3_ENT_192] {
            assert!(profile_for("corp", "secret", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
        for auth in [DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA_PSK, DOT11_AUTH_ALGO_WPA3_SAE] {
            assert!(profile_for("home", "", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
    }
}
