use crate::btbattery;
use nacre_core::airwaves::Alarms;
use nacre_core::netlist::{bt_addr_from_path, kind_from_appearance, kind_from_cod, merge_devices, Device};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceWatcher};
use windows::Foundation::TypedEventHandler;
use windows::Win32::Media::Audio::{eAll, IDeviceTopology, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE};
use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0, KSPROPERTY_ONESHOT_DISCONNECT, KSPROPERTY_ONESHOT_RECONNECT, KSPROPERTY_TYPE_GET, KSPROPSETID_BtAudio};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};

const SETTLE_MS: u64 = 300;
const BATTERY_MS: u64 = 30_000;
const AUDIO_CHECKS_MS: [u64; 3] = [2_500, 7_000, 12_500];

pub enum Cmd {
    Watch(bool),
    Audio(u64, bool),
    Changed,
}

pub struct Watcher {
    pub commands: Sender<Cmd>,
    pub lists: Receiver<Vec<Device>>,
}

fn ids(selector: windows_core::Result<windows_core::HSTRING>) -> Vec<windows_core::HSTRING> {
    let Ok(sel) = selector else { return vec![] };
    let Some(list) = DeviceInformation::FindAllAsyncAqsFilter(&sel).ok().and_then(|o| o.join().ok()) else { return vec![] };
    (0..list.Size().unwrap_or(0)).filter_map(|i| list.GetAt(i).ok()).filter_map(|d| d.Id().ok()).collect()
}

fn audio_filters() -> Vec<(u64, IKsControl)> {
    let dbg = std::env::var_os("NACRE_DEBUG_BTAUDIO").is_some();
    let mut out: Vec<(u64, IKsControl)> = Vec::new();
    unsafe {
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return out };
        let Ok(col) = en.EnumAudioEndpoints(eAll, DEVICE_STATE(1 | 8)) else { return out };
        for i in 0..col.GetCount().unwrap_or(0) {
            let Ok(dev) = col.Item(i) else { continue };
            let Ok(topo) = dev.Activate::<IDeviceTopology>(CLSCTX_ALL, None) else { continue };
            let Ok(conn) = topo.GetConnector(0) else { continue };
            let Ok(pid) = conn.GetDeviceIdConnectedTo() else { continue };
            let path = pid.to_string().unwrap_or_default();
            let Some(addr) = bt_addr_from_path(&path) else {
                CoTaskMemFree(Some(pid.0 as *const _));
                continue;
            };
            if out.iter().any(|(a, _)| *a == addr) {
                CoTaskMemFree(Some(pid.0 as *const _));
                continue;
            }
            let ks = en.GetDevice(windows::core::PCWSTR(pid.0)).and_then(|f| f.Activate::<IKsControl>(CLSCTX_ALL, None));
            CoTaskMemFree(Some(pid.0 as *const _));
            match ks {
                Ok(k) => out.push((addr, k)),
                Err(e) => {
                    if dbg {
                        crate::log::line("bt-audio", &format!("#{i} IKsControl gagal: {e}"));
                    }
                }
            }
        }
    }
    if dbg {
        crate::log::line("bt-audio", &format!("{} filter audio Bluetooth siap", out.len()));
    }
    out
}

fn set_audio(addr: u64, connect: bool) -> bool {
    let Some((_, ks)) = audio_filters().into_iter().find(|(a, _)| *a == addr) else { return false };
    let id = if connect { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT };
    let prop = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: id.0 as u32, Flags: KSPROPERTY_TYPE_GET } } };
    let mut returned = 0u32;
    unsafe { ks.KsProperty(&prop, std::mem::size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut returned) }.is_ok()
}

fn read() -> Vec<Device> {
    let audio: Vec<u64> = audio_filters().into_iter().map(|(a, _)| a).collect();
    let batteries = btbattery::read();
    let battery = |addr: u64, on: bool| batteries.iter().find(|(a, _)| on && *a == addr).map(|(_, p)| *p);
    let mut raw = Vec::new();
    for id in ids(BluetoothDevice::GetDeviceSelectorFromPairingState(true)) {
        if let Some(d) = BluetoothDevice::FromIdAsync(&id).ok().and_then(|o| o.join().ok()) {
            let addr = d.BluetoothAddress().unwrap_or(0);
            let connected = d.ConnectionStatus().ok() == Some(BluetoothConnectionStatus::Connected);
            raw.push(Device {
                name: d.Name().map(|s| s.to_string()).unwrap_or_default(),
                connected,
                kind: d.ClassOfDevice().and_then(|c| c.RawValue()).map(kind_from_cod).unwrap_or_default(),
                addr,
                audio: addr != 0 && audio.contains(&addr),
                battery: battery(addr, connected),
            });
        }
    }
    for id in ids(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)) {
        if let Some(d) = BluetoothLEDevice::FromIdAsync(&id).ok().and_then(|o| o.join().ok()) {
            let addr = d.BluetoothAddress().unwrap_or(0);
            let connected = d.ConnectionStatus().ok() == Some(BluetoothConnectionStatus::Connected);
            raw.push(Device {
                name: d.Name().map(|s| s.to_string()).unwrap_or_default(),
                connected,
                kind: d.Appearance().and_then(|a| a.RawValue()).map(kind_from_appearance).unwrap_or_default(),
                addr,
                audio: false,
                battery: battery(addr, connected),
            });
        }
    }
    let list = merge_devices(raw);
    crate::log::line("bluetooth", &format!("{} perangkat terpasang, {} bisa disambung langsung (audio), {} melaporkan baterai", list.len(), list.iter().filter(|d| d.audio).count(), list.iter().filter(|d| d.battery.is_some()).count()));
    list
}

fn fake(connected_headphone: bool) -> Vec<Device> {
    use nacre_core::netlist::DevKind;
    let d = |n: &str, c: bool, k: DevKind, addr: u64, audio: bool| Device { name: n.into(), connected: c, kind: k, addr, audio, battery: c.then_some(80) };
    merge_devices(vec![d("Headphone Uji", connected_headphone, DevKind::Headphones, 1, true), d("Keyboard Uji", false, DevKind::Keyboard, 2, false), d("Mouse Uji", false, DevKind::Mouse, 3, false)])
}

fn observe(tx: &Sender<Cmd>) -> Vec<DeviceWatcher> {
    let on = BluetoothConnectionStatus::Connected;
    [
        BluetoothDevice::GetDeviceSelectorFromPairingState(true),
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(on),
        BluetoothLEDevice::GetDeviceSelectorFromPairingState(true),
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(on),
    ]
    .into_iter()
    .filter_map(|selector| {
        let w = DeviceInformation::CreateWatcherAqsFilter(&selector.ok()?).ok()?;
        let (added, removed) = (tx.clone(), tx.clone());
        w.Added(&TypedEventHandler::new(move |_, _| {
            let _ = added.send(Cmd::Changed);
            Ok(())
        }))
        .ok()?;
        w.Removed(&TypedEventHandler::new(move |_, _| {
            let _ = removed.send(Cmd::Changed);
            Ok(())
        }))
        .ok()?;
        w.Start().ok()?;
        Some(w)
    })
    .collect()
}

pub fn spawn(notify: impl Fn() + Send + 'static) -> Watcher {
    let (tx, rx) = channel::<Cmd>();
    let (list_tx, list_rx) = channel::<Vec<Device>>();
    let fake_mode = std::env::var_os("NACRE_FAKE_WIFI").is_some();
    let own_tx = tx.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let start = Instant::now();
        let now = || start.elapsed().as_millis() as u64;
        let _watchers = if fake_mode { vec![] } else { observe(&own_tx) };
        let (mut fake_on, mut open) = (true, false);
        let mut alarms = Alarms::default();
        loop {
            let nap = alarms.wait(now()).map_or(Duration::MAX, Duration::from_millis);
            match rx.recv_timeout(nap) {
                Ok(Cmd::Watch(on)) => {
                    open = on;
                    alarms.clear();
                    if on {
                        alarms.set(now());
                    }
                }
                Ok(Cmd::Changed) => {
                    if open && alarms.wait(now()).is_none_or(|w| w > SETTLE_MS) {
                        alarms.set(now() + SETTLE_MS);
                    }
                }
                Ok(Cmd::Audio(addr, on)) => {
                    if fake_mode {
                        fake_on = on;
                    } else {
                        let ok = set_audio(addr, on);
                        crate::log::line("bluetooth", &format!("{} perangkat audio: {}", if on { "sambung" } else { "putus" }, if ok { "perintah terkirim" } else { "filter tidak ditemukan" }));
                    }
                    for wait in AUDIO_CHECKS_MS {
                        alarms.set(now() + wait);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if alarms.due(now()) && open {
                if list_tx.send(if fake_mode { fake(fake_on) } else { read() }).is_err() {
                    break;
                }
                notify();
                if alarms.wait(now()).is_none() {
                    alarms.set(now() + BATTERY_MS);
                }
            }
        }
    });
    Watcher { commands: tx, lists: list_rx }
}
