use std::sync::mpsc::{channel, Receiver, Sender};
use windows::Devices::Enumeration::{DeviceInformation, DeviceWatcher};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Foundation::TypedEventHandler;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Wifi,
    Bluetooth,
}

pub enum Cmd {
    Refresh,
    Set(Kind, bool),
    Found,
}

pub struct Radios {
    pub commands: Sender<Cmd>,
    pub snapshots: Receiver<Snapshot>,
}

fn read_all() -> Vec<Radio> {
    let Some(list) = Radio::GetRadiosAsync().ok().and_then(|o| o.join().ok()) else { return vec![] };
    (0..list.Size().unwrap_or(0)).filter_map(|i| list.GetAt(i).ok()).collect()
}

fn snapshot(radios: &[Radio]) -> Snapshot {
    let state = |k: RadioKind| {
        radios
            .iter()
            .find(|r| r.Kind().ok() == Some(k))
            .map(|r| r.State().ok() == Some(RadioState::On))
    };
    Snapshot { wifi: state(RadioKind::WiFi), bluetooth: state(RadioKind::Bluetooth) }
}

struct Heard {
    radio: Radio,
    token: i64,
}

impl Drop for Heard {
    fn drop(&mut self) {
        let _ = self.radio.RemoveStateChanged(self.token);
    }
}

fn listen(radios: &[Radio], tx: &Sender<Cmd>) -> Vec<Heard> {
    radios
        .iter()
        .filter_map(|r| {
            let tx = tx.clone();
            let token = r
                .StateChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = tx.send(Cmd::Refresh);
                    Ok(())
                }))
                .ok()?;
            Some(Heard { radio: r.clone(), token })
        })
        .collect()
}

fn hotplug(tx: &Sender<Cmd>) -> Option<DeviceWatcher> {
    let w = DeviceInformation::CreateWatcherAqsFilter(&Radio::GetDeviceSelector().ok()?).ok()?;
    let (added, removed) = (tx.clone(), tx.clone());
    w.Added(&TypedEventHandler::new(move |_, _| {
        let _ = added.send(Cmd::Found);
        Ok(())
    }))
    .ok()?;
    w.Removed(&TypedEventHandler::new(move |_, _| {
        let _ = removed.send(Cmd::Found);
        Ok(())
    }))
    .ok()?;
    w.Start().ok()?;
    Some(w)
}

fn pretend(cmds: Receiver<Cmd>, snaps: Sender<Snapshot>, notify: impl Fn()) {
    let mut now = Snapshot { wifi: Some(true), bluetooth: Some(true) };
    loop {
        if snaps.send(now).is_err() {
            return;
        }
        notify();
        match cmds.recv() {
            Ok(Cmd::Set(Kind::Wifi, on)) => now.wifi = Some(on),
            Ok(Cmd::Set(Kind::Bluetooth, on)) => now.bluetooth = Some(on),
            Ok(_) => {}
            Err(_) => return,
        }
    }
}

pub fn spawn(notify: impl Fn() + Send + 'static) -> Radios {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (snap_tx, snap_rx) = channel::<Snapshot>();
    if std::env::var_os("NACRE_FAKE_WIFI").is_some() {
        std::thread::spawn(move || pretend(cmd_rx, snap_tx, notify));
        return Radios { commands: cmd_tx, snapshots: snap_rx };
    }
    let own_tx = cmd_tx.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let _ = Radio::RequestAccessAsync().ok().and_then(|o| o.join().ok());
        let mut radios = read_all();
        let mut heard = listen(&radios, &own_tx);
        let _plug = hotplug(&own_tx);
        let mut last = snapshot(&radios);
        let _ = snap_tx.send(last);
        notify();
        while let Ok(first) = cmd_rx.recv() {
            let mut batch = vec![first];
            batch.extend(cmd_rx.try_iter());
            let found = batch.iter().any(|c| matches!(c, Cmd::Found));
            let asked = batch.iter().any(|c| !matches!(c, Cmd::Found));
            if found {
                radios = read_all();
                heard.clear();
                heard = listen(&radios, &own_tx);
            }
            for cmd in batch {
                let Cmd::Set(kind, on) = cmd else { continue };
                let want = match kind {
                    Kind::Wifi => RadioKind::WiFi,
                    Kind::Bluetooth => RadioKind::Bluetooth,
                };
                for r in radios.iter().filter(|r| r.Kind().ok() == Some(want)) {
                    let st = if on { RadioState::On } else { RadioState::Off };
                    let res = r.SetStateAsync(st).ok().and_then(|o| o.join().ok());
                    crate::log::line("radio", &format!("{kind:?} -> {on}: {res:?}"));
                }
            }
            let state = snapshot(&radios);
            if asked || state != last {
                last = state;
                if snap_tx.send(state).is_err() {
                    break;
                }
                notify();
            }
        }
        drop(heard);
    });
    Radios { commands: cmd_tx, snapshots: snap_rx }
}
