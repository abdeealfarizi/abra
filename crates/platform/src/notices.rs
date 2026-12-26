use crate::wins::{banner, toast};
use nacre_core::notch::alerts::Toast;
use nacre_core::notices::{wording, Notice};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::Result;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

const EPOCH_GAP: i64 = 11_644_473_600;
const TICKS: i64 = 10_000_000;
const FAKE: [(&str, &str, &[&str], i64); 7] = [
    ("Pesan", "uji.pesan", &["Kreativa", "Still on for 7 tonight? I'll bring the laptop so we can finish the design."], 40),
    ("Kalender", "uji.kalender", &["Weekly sync", "Starts in 15 minutes"], 130),
    ("Surat", "uji.surat", &["Corner Bookshop", "Your order is on its way"], 5400),
    ("Surat", "uji.surat", &["City Library", "Your book is due back on Friday"], 9000),
    ("Surat", "uji.surat", &["Campus", "The new semester schedule is out"], 20_000),
    ("Surat", "uji.surat", &["Old friend", "Hey, how have you been?"], 90_000),
    ("Musik", "uji.musik", &["New album", "Ready to play"], 30_000),
];

pub struct Report {
    pub allowed: bool,
    pub list: Vec<Notice>,
    pub toast: Option<Toast>,
}

enum Ask {
    Look,
    Drop(Vec<u32>),
    Press(Notice),
    Reply,
    Shut,
}

pub struct Feed {
    pub reports: Receiver<Report>,
    ask: Sender<Ask>,
}

impl Feed {
    pub fn look(&self) {
        let _ = self.ask.send(Ask::Look);
    }

    pub fn dismiss(&self, ids: Vec<u32>) {
        let _ = self.ask.send(Ask::Drop(ids));
    }

    pub fn press(&self, notice: Notice) {
        let _ = self.ask.send(Ask::Press(notice));
    }

    pub fn reply(&self) {
        let _ = self.ask.send(Ask::Reply);
    }

    pub fn shut(&self) {
        let _ = self.ask.send(Ask::Shut);
    }
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn fakes() -> Option<Vec<Notice>> {
    std::env::var_os("NACRE_TEST_NOTICES")?;
    let now = unix_now();
    let make = |(i, (app, source, texts, ago)): (usize, &(&str, &str, &[&str], i64))| {
        let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
        let (title, body) = wording(app, &texts);
        Notice { id: i as u32, app: app.to_string(), source: source.to_string(), title, body, at: now - ago }
    };
    Some(FAKE.iter().enumerate().map(make).collect())
}

fn read(n: &UserNotification) -> Result<Notice> {
    let info = n.AppInfo()?;
    let app = info.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
    let source = info.AppUserModelId()?.to_string();
    let words = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let texts: Vec<String> = words.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string()).collect();
    let (title, body) = wording(&app, &texts);
    Ok(Notice { id: n.Id()?, app, source, title, body, at: n.CreationTime()?.UniversalTime / TICKS - EPOCH_GAP })
}

fn allowed(listener: &UserNotificationListener) -> bool {
    use UserNotificationListenerAccessStatus as Status;
    match listener.GetAccessStatus() {
        Ok(Status::Allowed) => true,
        Ok(Status::Denied) | Err(_) => false,
        Ok(_) => listener.RequestAccessAsync().and_then(|o| o.join()).is_ok_and(|s| s == Status::Allowed),
    }
}

fn look() -> Report {
    let ask = || -> Result<Report> {
        let listener = UserNotificationListener::Current()?;
        if !allowed(&listener) {
            return Ok(Report { allowed: false, list: Vec::new(), toast: None });
        }
        let found = listener.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
        let all = found.Size()?;
        let list: Vec<Notice> = found.into_iter().filter_map(|n| read(&n).ok()).collect();
        if list.len() != all as usize {
            crate::log::line("notifikasi", &format!("{} dari {all} terbaca", list.len()));
        }
        Ok(Report { allowed: true, list, toast: None })
    };
    ask().unwrap_or_else(|e| {
        crate::log::line("notifikasi", &format!("tidak terbaca: {:#x}", e.code().0));
        Report { allowed: false, list: Vec::new(), toast: None }
    })
}

pub fn feed(tell: impl Fn() + Send + 'static) -> Feed {
    let (ask, asked) = channel();
    let (tx, reports) = channel();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut fake = fakes();
        while let Ok(a) = asked.recv() {
            match &a {
                Ask::Press(n) => {
                    if !toast::press(&n.title) {
                        crate::launch::app(&n.source);
                    }
                }
                Ask::Reply => {
                    banner::give_back();
                    toast::focus();
                }
                Ask::Shut => {
                    toast::dismiss();
                }
                Ask::Look | Ask::Drop(_) => {}
            }
            let gone = match &a {
                Ask::Drop(ids) => ids.clone(),
                Ask::Press(n) => vec![n.id],
                _ => Vec::new(),
            };
            if !gone.is_empty() {
                match &mut fake {
                    Some(list) => list.retain(|n| !gone.contains(&n.id)),
                    None => {
                        if let Ok(listener) = UserNotificationListener::Current() {
                            for id in &gone {
                                let _ = listener.RemoveNotification(*id);
                            }
                        }
                    }
                }
            }
            let mut report = fake.clone().map_or_else(look, |list| Report { allowed: true, list, toast: None });
            report.toast = toast::look();
            if tx.send(report).is_err() {
                return;
            }
            tell();
        }
    });
    Feed { reports, ask }
}
