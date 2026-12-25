use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::*;

pub fn ssid() -> Option<String> {
    unsafe {
        let mut ver = 0u32;
        let mut h = HANDLE::default();
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return None;
        }
        let mut result = None;
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
            let l = &*list;
            for i in 0..l.dwNumberOfItems as usize {
                let info = &*l.InterfaceInfo.as_ptr().add(i);
                if info.isState != wlan_interface_state_connected {
                    continue;
                }
                let mut size = 0u32;
                let mut data: *mut std::ffi::c_void = std::ptr::null_mut();
                let rc = WlanQueryInterface(h, &info.InterfaceGuid, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None);
                if rc == 0 && !data.is_null() {
                    let attrs = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let s = &attrs.wlanAssociationAttributes.dot11Ssid;
                    let n = (s.uSSIDLength as usize).min(32);
                    let name = String::from_utf8_lossy(&s.ucSSID[..n]).to_string();
                    if !name.is_empty() {
                        result = Some(name);
                    }
                    WlanFreeMemory(data);
                }
                if result.is_some() {
                    break;
                }
            }
            WlanFreeMemory(list as *const _);
        }
        let _ = WlanCloseHandle(h, None);
        result
    }
}

use crate::consent::{self, Access, Consent};
use nacre_core::airwaves::{wlan_pulse, Pace, Pulse, Task};
use nacre_core::netlist::{merge, Network};
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub networks: Vec<Network>,
    pub denied: bool,
    pub adapter: bool,
    pub current: Option<String>,
    pub connected: bool,
}

pub type Link = Option<(String, u8)>;

#[derive(Clone, Debug)]
pub enum Report {
    Link(Link),
    Scan(Scan),
}

type Tell = Box<dyn Fn() + Send>;

enum Cmd {
    Join(Sender<Report>, Tell),
    Watch(bool),
    Connect(Network),
    Pulse(Pulse),
    Consent,
}

static HUB: OnceLock<Sender<Cmd>> = OnceLock::new();

const ERROR_ACCESS_DENIED: u32 = 5;

fn wide_to_string(w: &[u16]) -> String {
    let n = w.iter().position(|c| *c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..n])
}

fn interfaces(h: HANDLE) -> Vec<windows::core::GUID> {
    interfaces_state(h).into_iter().map(|(g, _)| g).collect()
}

fn interfaces_state(h: HANDLE) -> Vec<(windows::core::GUID, bool)> {
    let mut out = Vec::new();
    unsafe {
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if WlanEnumInterfaces(h, None, &mut list) == 0 && !list.is_null() {
            let l = &*list;
            for i in 0..l.dwNumberOfItems as usize {
                let info = &*l.InterfaceInfo.as_ptr().add(i);
                out.push((info.InterfaceGuid, info.isState == wlan_interface_state_connected));
            }
            WlanFreeMemory(list as *const _);
        }
    }
    out
}

fn blocked() -> bool {
    matches!(consent::check(Access::Wifi), Consent::Ask | Consent::Denied)
}

fn read(h: HANDLE) -> Scan {
    let blocked = blocked();
    let state = interfaces_state(h);
    let guids: Vec<_> = state.iter().map(|(g, _)| *g).collect();
    let mut scan = Scan { adapter: !guids.is_empty(), connected: state.iter().any(|(_, c)| *c), denied: blocked, ..Default::default() };
    let mut raw = Vec::new();
    for g in guids.iter().filter(|_| !blocked) {
        unsafe {
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            let rc = WlanGetAvailableNetworkList(h, g, 0, None, &mut list);
            if rc == ERROR_ACCESS_DENIED {
                scan.denied = true;
            }
            if rc != 0 || list.is_null() {
                continue;
            }
            let l = &*list;
            for i in 0..l.dwNumberOfItems as usize {
                let n = &*l.Network.as_ptr().add(i);
                let len = (n.dot11Ssid.uSSIDLength as usize).min(32);
                let profile = wide_to_string(&n.strProfileName);
                raw.push(Network {
                    ssid: String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..len]).to_string(),
                    signal: n.wlanSignalQuality.min(100) as u8,
                    secured: n.bSecurityEnabled.as_bool(),
                    connected: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    profile: (n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0 && !profile.is_empty()).then_some(profile),
                });
            }
            WlanFreeMemory(list as *const _);
        }
    }
    let live = link();
    if scan.denied {
        let cur = live.as_ref().map(|l| l.0.clone());
        let sig = live.as_ref().map(|l| l.1 * 20).unwrap_or(0);
        raw = saved_profiles()
            .into_iter()
            .map(|p| Network { connected: cur.as_deref() == Some(p.as_str()), signal: if cur.as_deref() == Some(p.as_str()) { sig } else { 0 }, ssid: p.clone(), secured: true, profile: Some(p) })
            .collect();
    }
    scan.networks = merge(raw);
    if let Some((name, bars)) = &live {
        if let Some(n) = scan.networks.iter_mut().find(|n| n.connected || n.ssid == *name) {
            n.connected = true;
            n.signal = n.signal.max(bars * 20);
        }
    }
    scan.current = scan.networks.iter().find(|n| n.connected).map(|n| n.ssid.clone()).or_else(|| live.map(|l| l.0)).or_else(|| if scan.denied { None } else { ssid() });
    scan
}

fn connect(h: HANDLE, n: &Network) {
    let Some(g) = interfaces(h).into_iter().next() else { return };
    let bytes = n.ssid.as_bytes();
    let mut dot = DOT11_SSID { uSSIDLength: bytes.len().min(32) as u32, ucSSID: [0; 32] };
    dot.ucSSID[..bytes.len().min(32)].copy_from_slice(&bytes[..bytes.len().min(32)]);
    let prof: Vec<u16> = n.profile.clone().unwrap_or_default().encode_utf16().chain(std::iter::once(0)).collect();
    let params = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: if n.profile.is_some() { wlan_connection_mode_profile } else { wlan_connection_mode_discovery_unsecure },
        strProfile: if n.profile.is_some() { windows::core::PCWSTR(prof.as_ptr()) } else { windows::core::PCWSTR::null() },
        pDot11Ssid: if n.profile.is_some() { std::ptr::null_mut() } else { &mut dot },
        pDesiredBssidList: std::ptr::null_mut(),
        dot11BssType: dot11_BSS_type_infrastructure,
        dwFlags: 0,
    };
    let rc = unsafe { WlanConnect(h, &g, &params, None) };
    crate::log::line("wifi", &format!("sambung ({}): {rc}", if n.profile.is_some() { "profil" } else { "terbuka" }));
}

fn fake(round: u32) -> Scan {
    let n = |s: &str, sig: u8, sec: bool, con: bool, known: bool| Network { ssid: s.into(), signal: sig, secured: sec, connected: con, profile: known.then(|| s.to_string()) };
    let mut raw = vec![n("Jaringan Uji", 90, true, true, true), n("Kantor Uji", 55, true, false, true), n("Kafe Uji", 70, false, false, false), n("Tetangga Uji", 25, true, false, false)];
    if round > 1 {
        raw.push(n("Muncul Belakangan", 60, true, false, true));
    }
    Scan { networks: merge(raw), denied: false, adapter: true, current: Some("Jaringan Uji".into()), connected: true }
}

struct Air {
    handle: HANDLE,
    signal_events: bool,
}

unsafe extern "system" fn heard(data: *mut L2_NOTIFICATION_DATA, _: *mut c_void) {
    let Some(d) = data.as_ref() else { return };
    if let (Some(p), Some(hub)) = (wlan_pulse(d.NotificationSource.0, d.NotificationCode), HUB.get()) {
        let _ = hub.send(Cmd::Pulse(p));
    }
}

impl Air {
    fn open() -> Option<Air> {
        let (mut handle, mut ver) = (HANDLE::default(), 0u32);
        if unsafe { WlanOpenHandle(2, None, &mut ver, &mut handle) } != 0 {
            return None;
        }
        let mut air = Air { handle, signal_events: false };
        air.listen();
        Some(air)
    }

    fn listen(&mut self) {
        let register = |source: WLAN_NOTIFICATION_SOURCES| unsafe { WlanRegisterNotification(self.handle, source, true, Some(heard), None, None, None) };
        let all = WLAN_NOTIFICATION_SOURCES(WLAN_NOTIFICATION_SOURCE_ACM.0 | WLAN_NOTIFICATION_SOURCE_MSM.0);
        self.signal_events = !blocked() && register(all) == 0;
        let ok = self.signal_events || register(WLAN_NOTIFICATION_SOURCE_ACM) == 0;
        crate::log::line("wifi", &format!("kabar langsung: {ok}, kabar sinyal: {}", self.signal_events));
    }

    fn scan(&self) {
        for g in interfaces(self.handle) {
            unsafe {
                let _ = WlanScan(self.handle, &g, None, None, None);
            }
        }
    }
}

impl Drop for Air {
    fn drop(&mut self) {
        unsafe {
            let _ = WlanCloseHandle(self.handle, None);
        }
    }
}

struct Worker {
    air: Option<Air>,
    fake: bool,
    rounds: u32,
    pace: Pace,
    members: Vec<(Sender<Report>, Tell)>,
    link: Link,
    scan: Option<Scan>,
}

impl Worker {
    fn share(&mut self, r: Report) {
        self.members.retain(|(to, tell)| {
            let alive = to.send(r.clone()).is_ok();
            if alive {
                tell();
            }
            alive
        });
    }

    fn handle(&mut self, cmd: Cmd, now: u64) {
        match cmd {
            Cmd::Join(to, tell) => {
                if to.send(Report::Link(self.link.clone())).is_ok() {
                    tell();
                    self.members.push((to, tell));
                }
            }
            Cmd::Watch(true) => self.pace.open(now),
            Cmd::Watch(false) => self.pace.close(),
            Cmd::Connect(n) => {
                if let Some(a) = &self.air {
                    connect(a.handle, &n);
                }
            }
            Cmd::Pulse(p) => self.pace.pulse(p, now),
            Cmd::Consent => {
                if let Some(a) = self.air.as_mut() {
                    a.listen();
                }
                self.pace.pulse(Pulse::Link, now);
            }
        }
    }

    fn perform(&mut self, task: Task) {
        if self.air.is_none() && !self.fake {
            self.air = Air::open();
        }
        match task {
            Task::Link => {
                let now = if self.fake { Some(("Jaringan Uji".to_string(), 4)) } else { link() };
                if now != self.link {
                    self.link = now.clone();
                    self.share(Report::Link(now));
                }
            }
            Task::Read => {
                let scan = match &self.air {
                    _ if self.fake => fake(self.rounds),
                    Some(a) => read(a.handle),
                    None => Scan::default(),
                };
                if self.scan.as_ref() != Some(&scan) {
                    self.scan = Some(scan.clone());
                    self.share(Report::Scan(scan));
                }
            }
            Task::Scan => {
                self.rounds += 1;
                let denied = self.scan.as_ref().is_some_and(|s| s.denied);
                if let Some(a) = self.air.as_ref().filter(|_| !denied) {
                    a.scan();
                }
            }
        }
    }
}

fn run(rx: Receiver<Cmd>) {
    let start = Instant::now();
    let now = || start.elapsed().as_millis() as u64;
    let _consent = consent::on_change(Access::Wifi, || {
        if let Some(hub) = HUB.get() {
            let _ = hub.send(Cmd::Consent);
        }
    });
    let fake = std::env::var_os("NACRE_FAKE_WIFI").is_some();
    let mut w = Worker { air: None, fake, rounds: 0, pace: Pace::new(now()), members: vec![], link: None, scan: None };
    loop {
        match rx.recv_timeout(Duration::from_millis(w.pace.wait(now()))) {
            Ok(cmd) => w.handle(cmd, now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while let Ok(cmd) = rx.try_recv() {
            w.handle(cmd, now());
        }
        while let Some(task) = w.pace.due(now()) {
            w.perform(task);
        }
    }
}

fn hub() -> &'static Sender<Cmd> {
    HUB.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::spawn(move || run(rx));
        tx
    })
}

pub fn join(tell: impl Fn() + Send + 'static) -> Receiver<Report> {
    let (tx, rx) = channel();
    let _ = hub().send(Cmd::Join(tx, Box::new(tell)));
    rx
}

pub fn watch(on: bool) {
    let _ = hub().send(Cmd::Watch(on));
}

pub fn join_network(n: Network) {
    let _ = hub().send(Cmd::Connect(n));
}

pub fn link() -> Link {
    use windows::Networking::Connectivity::{ConnectionProfile, NetworkInformation};
    let read = |p: &ConnectionProfile| -> Link {
        if !p.IsWlanConnectionProfile().ok()? {
            return None;
        }
        let bars = p.GetSignalBars().ok().and_then(|r| r.Value().ok())?;
        let name = p.ProfileName().map(|h| h.to_string()).unwrap_or_default();
        Some((name, bars.min(5)))
    };
    if let Some(found) = NetworkInformation::GetInternetConnectionProfile().ok().and_then(|p| read(&p)) {
        return Some(found);
    }
    let all = NetworkInformation::GetConnectionProfiles().ok()?;
    (0..all.Size().unwrap_or(0)).filter_map(|i| all.GetAt(i).ok()).find_map(|p| read(&p))
}

pub fn saved_profiles() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    unsafe {
        let mut ver = 0u32;
        let mut h = HANDLE::default();
        if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
            return out;
        }
        for g in interfaces(h) {
            let mut list: *mut WLAN_PROFILE_INFO_LIST = std::ptr::null_mut();
            if WlanGetProfileList(h, &g, None, &mut list) == 0 && !list.is_null() {
                let l = &*list;
                for i in 0..l.dwNumberOfItems as usize {
                    let info = &*l.ProfileInfo.as_ptr().add(i);
                    let name = wide_to_string(&info.strProfileName);
                    if !name.is_empty() && !out.contains(&name) {
                        out.push(name);
                    }
                }
                WlanFreeMemory(list as *const _);
            }
        }
        let _ = WlanCloseHandle(h, None);
    }
    out
}
