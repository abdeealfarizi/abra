use nacre_core::about::{cpu, gpu, memory, model, real, windows as windows_name, Specs};
use serde::Deserialize;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;
use wmi::{COMLibrary, WMIConnection};

const BIOS: &str = r"HARDWARE\DESCRIPTION\System\BIOS";
const PROCESSOR: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

fn text(path: &str, name: &str) -> String {
    let (p, n) = (HSTRING::from(path), HSTRING::from(name));
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &p, &n, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.is_ok();
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    if ok { String::from_utf16_lossy(&buf[..end]) } else { String::new() }
}

fn adapter() -> String {
    for i in 0..16 {
        let mut d = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut d, 0) }.as_bool() {
            break;
        }
        if d.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) {
            let end = d.DeviceString.iter().position(|c| *c == 0).unwrap_or(d.DeviceString.len());
            return String::from_utf16_lossy(&d.DeviceString[..end]);
        }
    }
    String::new()
}

#[derive(Deserialize)]
struct BiosRow {
    #[serde(rename = "SerialNumber")]
    serial: Option<String>,
}

fn serial() -> String {
    let read = || -> Option<String> {
        let con = WMIConnection::new(COMLibrary::new().ok()?).ok()?;
        let rows: Vec<BiosRow> = con.raw_query("SELECT SerialNumber FROM Win32_BIOS").ok()?;
        rows.into_iter().find_map(|r| r.serial).and_then(|s| real(&s))
    };
    read().unwrap_or_default()
}

pub fn specs() -> Specs {
    let (name, code) = model(&text(BIOS, "SystemManufacturer"), &text(BIOS, "SystemProductName"));
    let mut kb = 0u64;
    let known = unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) }.is_ok();
    Specs {
        model: name,
        code,
        cpu: cpu(&text(PROCESSOR, "ProcessorNameString")),
        memory: if known { memory(kb) } else { String::new() },
        gpu: gpu(&adapter()),
        serial: serial(),
        windows: windows_name(&text(VERSION, "ProductName"), text(VERSION, "CurrentBuild").parse().unwrap_or(0), &text(VERSION, "DisplayVersion")),
        laptop: crate::sys::battery().is_some(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_machine_reports_its_parts() {
        let s = super::specs();
        assert!(!s.model.is_empty() && !s.cpu.is_empty() && !s.memory.is_empty(), "model, prosesor, atau memori kosong");
        assert!(!s.cpu.contains('@') && !s.cpu.contains("(R)"));
        assert!(s.windows.starts_with("11") || s.windows.starts_with("10"));
    }
}
