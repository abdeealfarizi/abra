use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::HSTRING;
use windows::Devices::WiFi::{WiFiAccessStatus, WiFiAdapter};
use windows::Foundation::TypedEventHandler;
use windows::Security::Authorization::AppCapabilityAccess::{AppCapability, AppCapabilityAccessStatus};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Wifi,
    Radios,
    Calendar,
    Notices,
}

pub const ALL: [Access; 4] = [Access::Wifi, Access::Radios, Access::Calendar, Access::Notices];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Allowed,
    Ask,
    Denied,
    Unknown,
}

pub struct Watch {
    cap: AppCapability,
    token: i64,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.cap.RemoveAccessChanged(self.token);
    }
}

impl Access {
    pub fn page(self) -> &'static str {
        match self {
            Access::Wifi => "ms-settings:privacy-location",
            Access::Radios => "ms-settings:privacy-radios",
            Access::Calendar => "ms-settings:privacy-calendar",
            Access::Notices => "ms-settings:privacy-notifications",
        }
    }

    fn capability(self) -> Option<AppCapability> {
        let name = match self {
            Access::Wifi => "wiFiControl",
            Access::Radios => "radios",
            Access::Calendar => "appointments",
            Access::Notices => "userNotificationListener",
        };
        AppCapability::Create(&HSTRING::from(name)).ok()
    }
}

pub fn check(a: Access) -> Consent {
    match a.capability().and_then(|c| c.CheckAccess().ok()) {
        Some(AppCapabilityAccessStatus::Allowed) => Consent::Allowed,
        Some(AppCapabilityAccessStatus::UserPromptRequired) => Consent::Ask,
        Some(AppCapabilityAccessStatus::DeniedByUser | AppCapabilityAccessStatus::DeniedBySystem) => Consent::Denied,
        _ => Consent::Unknown,
    }
}

pub fn on_change(a: Access, tell: impl Fn() + Send + 'static) -> Option<Watch> {
    let cap = a.capability()?;
    let token = cap
        .AccessChanged(&TypedEventHandler::new(move |_, _| {
            tell();
            Ok(())
        }))
        .ok()?;
    Some(Watch { cap, token })
}

pub fn ask_wifi(done: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let answer = WiFiAdapter::RequestAccessAsync().ok().and_then(|o| o.join().ok());
        crate::log::line("izin", &format!("Wi-Fi diizinkan: {}", answer == Some(WiFiAccessStatus::Allowed)));
        done();
    });
}

pub type States = [Consent; ALL.len()];

pub struct Board {
    pub states: Receiver<States>,
    ping: Sender<bool>,
}

impl Board {
    pub fn recheck(&self) {
        let _ = self.ping.send(true);
    }

    pub fn ask_wifi(&self) {
        let ping = self.ping.clone();
        ask_wifi(move || {
            let _ = ping.send(true);
        });
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.ping.send(false);
    }
}

pub fn board(tell: impl Fn() + Send + 'static) -> Board {
    let (tx, states) = channel();
    let (ping, pong) = channel::<bool>();
    let own = ping.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let _watches: Vec<Option<Watch>> = ALL
            .iter()
            .map(|a| {
                let ping = own.clone();
                on_change(*a, move || {
                    let _ = ping.send(true);
                })
            })
            .collect();
        loop {
            if tx.send(ALL.map(check)).is_err() {
                return;
            }
            tell();
            if pong.recv() != Ok(true) {
                return;
            }
        }
    });
    Board { states, ping }
}
