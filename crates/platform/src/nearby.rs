use windows::core::w;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Off,
    Mine,
    Everyone,
}

pub fn reach() -> Option<Reach> {
    let mut v = 0u32;
    let mut size = 4u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CDP");
    let name = w!("NearShareChannelUserAuthzPolicy");
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) }.ok().ok()?;
    match v {
        0 => Some(Reach::Off),
        1 => Some(Reach::Mine),
        2 => Some(Reach::Everyone),
        _ => None,
    }
}
