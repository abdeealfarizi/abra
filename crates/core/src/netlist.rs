#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Network {
    pub ssid: String,
    pub signal: u8,
    pub secured: bool,
    pub connected: bool,
    pub profile: Option<String>,
}

impl Network {
    pub fn known(&self) -> bool {
        self.profile.is_some()
    }
}

pub fn merge(raw: Vec<Network>) -> Vec<Network> {
    let mut out: Vec<Network> = Vec::new();
    for n in raw {
        if n.ssid.trim().is_empty() {
            continue;
        }
        match out.iter_mut().find(|o| o.ssid == n.ssid) {
            Some(o) => {
                o.signal = o.signal.max(n.signal);
                o.secured |= n.secured;
                o.connected |= n.connected;
                if o.profile.is_none() {
                    o.profile = n.profile;
                }
            }
            None => out.push(n),
        }
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.known().cmp(&a.known())).then(b.signal.cmp(&a.signal)).then(a.ssid.cmp(&b.ssid)));
    out
}

pub fn follow(mut list: Vec<Network>, link: Option<(&str, u8)>) -> Vec<Network> {
    if link.is_some_and(|(name, _)| !list.iter().any(|n| n.ssid == name)) {
        return list;
    }
    for n in &mut list {
        n.connected = link.is_some_and(|(name, _)| n.ssid == name);
        if let Some((_, bars)) = link.filter(|_| n.connected) {
            n.signal = bars.min(5) * 20;
        }
    }
    merge(list)
}

pub fn bars(signal: u8) -> u8 {
    match signal {
        0..=39 => 1,
        40..=69 => 2,
        _ => 3,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DevKind {
    Headphones,
    Keyboard,
    Mouse,
    #[default]
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Device {
    pub name: String,
    pub connected: bool,
    pub kind: DevKind,
    pub addr: u64,
    pub audio: bool,
    pub battery: Option<u8>,
}

pub fn bt_addr_from_instance(id: &str) -> Option<u64> {
    let upper = id.to_ascii_uppercase();
    if let Some(dev) = upper.strip_prefix("BTHLE\\DEV_").or_else(|| upper.strip_prefix("BTHENUM\\DEV_")) {
        return address(dev.get(..12)?);
    }
    if !upper.starts_with("BTHENUM\\") {
        return None;
    }
    let end = upper.find("_C00000000")?;
    address(upper.get(end.checked_sub(12)?..end)?)
}

fn address(hex: &str) -> Option<u64> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(hex, 16).ok().filter(|a| *a != 0)
}

pub fn bt_addr_from_path(path: &str) -> Option<u64> {
    let l = path.to_ascii_lowercase();
    if !l.contains("bthenum") {
        return None;
    }
    let end = l.find("_c00000000")?;
    address(l.get(end.checked_sub(12)?..end)?)
}

pub fn kind_from_cod(cod: u32) -> DevKind {
    let major = (cod >> 8) & 0x1F;
    let minor = (cod >> 2) & 0x3F;
    match major {
        4 => DevKind::Headphones,
        5 if minor & 0x10 != 0 => DevKind::Keyboard,
        5 if minor & 0x20 != 0 => DevKind::Mouse,
        _ => DevKind::Other,
    }
}

pub fn kind_from_appearance(raw: u16) -> DevKind {
    let (cat, sub) = (raw >> 6, raw & 0x3F);
    match cat {
        0x21 | 0x25 => DevKind::Headphones,
        0x0F if sub == 1 => DevKind::Keyboard,
        0x0F if sub == 2 => DevKind::Mouse,
        _ => DevKind::Other,
    }
}

pub fn merge_devices(raw: Vec<Device>) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::new();
    for d in raw {
        if d.name.trim().is_empty() {
            continue;
        }
        match out.iter_mut().find(|o| o.name == d.name) {
            Some(o) => {
                o.connected |= d.connected;
                if o.kind == DevKind::Other {
                    o.kind = d.kind;
                }
                if o.addr == 0 || (d.audio && !o.audio) {
                    o.addr = d.addr;
                }
                o.audio |= d.audio;
                o.battery = o.battery.or(d.battery);
            }
            None => out.push(d),
        }
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str, signal: u8, connected: bool, profile: Option<&str>) -> Network {
        Network { ssid: ssid.into(), signal, secured: true, connected, profile: profile.map(Into::into) }
    }

    #[test]
    fn merge_joins_duplicates_and_sorts() {
        let raw = vec![net("Cafe", 80, false, None), net("Rumah", 40, false, None), net("Rumah", 45, true, Some("Rumah")), net("", 99, false, None), net("Kantor", 60, false, Some("Kantor"))];
        let m = merge(raw);
        let names: Vec<&str> = m.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, ["Rumah", "Kantor", "Cafe"]);
        assert_eq!(m[0].signal, 45);
        assert!(m[0].connected && m[0].known());
    }

    #[test]
    fn the_list_follows_the_live_connection() {
        let start = || merge(vec![net("Rumah", 80, true, Some("Rumah")), net("Kantor", 60, false, Some("Kantor")), net("Cafe", 90, false, None)]);
        let state = |l: Vec<Network>| l.into_iter().map(|n| (n.ssid, n.connected, n.signal)).collect::<Vec<_>>();
        let weaker = state(follow(start(), Some(("Rumah", 2))));
        assert_eq!(weaker[0], ("Rumah".into(), true, 40));
        let moved = state(follow(start(), Some(("Kantor", 4))));
        assert_eq!(moved[0], ("Kantor".into(), true, 80));
        assert_eq!(moved.iter().filter(|n| n.1).count(), 1);
        assert!(state(follow(start(), None)).iter().all(|n| !n.1));
        assert_eq!(state(follow(start(), Some(("Profil Lain", 3))))[0], ("Rumah".into(), true, 80), "nama profil yang tidak ada di daftar tidak mengubah apa pun");
    }

    #[test]
    fn bars_thresholds() {
        assert_eq!(bars(0), 1);
        assert_eq!(bars(39), 1);
        assert_eq!(bars(40), 2);
        assert_eq!(bars(70), 3);
        assert_eq!(bars(100), 3);
    }

    #[test]
    fn instance_ids_carry_the_bluetooth_address() {
        let classic = "BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_LOCALMFG&0000\\7&1A2B3C4D&0&00112233AABB_C00000000";
        assert_eq!(bt_addr_from_instance(classic), Some(0x0011_2233_AABB));
        assert_eq!(bt_addr_from_instance("BTHENUM\\DEV_00112233AABB\\7&1A2B3C4D&0&BLUETOOTHDEVICE_00112233AABB"), Some(0x0011_2233_AABB));
        assert_eq!(bt_addr_from_instance("BTHLE\\DEV_A1B2C3D4E5F6\\8&1A2B&0&A1B2C3D4E5F6"), Some(0xA1B2_C3D4_E5F6));
        assert_eq!(bt_addr_from_instance("BTHLE\\DEV_A1B2"), None);
        assert_eq!(bt_addr_from_instance("USB\\VID_1234&PID_5678\\00112233AABB_C00000000"), None);
        assert_eq!(bt_addr_from_instance("BTHLE\\DEV_ééééééé"), None);
    }

    #[test]
    fn merging_keeps_whichever_battery_is_known() {
        let d = |battery| Device { name: "Headphone Uji".into(), battery, ..Default::default() };
        assert_eq!(merge_devices(vec![d(None), d(Some(80))])[0].battery, Some(80));
        assert_eq!(merge_devices(vec![d(Some(55)), d(None)])[0].battery, Some(55));
    }

    #[test]
    fn device_kinds() {
        assert_eq!(kind_from_cod(0x240404), DevKind::Headphones);
        assert_eq!(kind_from_cod(0x002540), DevKind::Keyboard);
        assert_eq!(kind_from_cod(0x002580), DevKind::Mouse);
        assert_eq!(kind_from_cod(0x5A020C), DevKind::Other);
        assert_eq!(kind_from_appearance(0x0941), DevKind::Headphones);
        assert_eq!(kind_from_appearance(0x03C1), DevKind::Keyboard);
        assert_eq!(kind_from_appearance(0x03C2), DevKind::Mouse);
        assert_eq!(kind_from_appearance(0), DevKind::Other);
    }

    #[test]
    fn devices_merge_by_name() {
        let d = |n: &str, c: bool, k: DevKind| Device { name: n.into(), connected: c, kind: k, ..Default::default() };
        let m = merge_devices(vec![d("buds", false, DevKind::Other), d("Mouse", false, DevKind::Mouse), d("buds", true, DevKind::Headphones), d(" ", true, DevKind::Other)]);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0], d("buds", true, DevKind::Headphones));
        assert_eq!(m[1].name, "Mouse");
        let le = Device { addr: 0x1111, ..d("buds", false, DevKind::Headphones) };
        let classic = Device { addr: 0x2222, audio: true, ..d("buds", false, DevKind::Headphones) };
        let m = merge_devices(vec![le, classic]);
        assert_eq!((m[0].addr, m[0].audio), (0x2222, true));
    }

    #[test]
    fn address_from_filter_path() {
        let p = r"{2}.\\?\bthenum#{0000110b-0000-1000-8000-00805f9b34fb}_vid&0001004c_pid&200e_ver&0300#8&2f1c8c4d&0&9C3E53ABCDEF_C00000000#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\wavespeaker";
        assert_eq!(bt_addr_from_path(p), Some(0x9C3E53ABCDEF));
        assert_eq!(bt_addr_from_path(r"{2}.\?\bthhfenum#bthhfpaudio#8&1234&0&97#{6994ad04}"), None, "hands-free tanpa alamat");
        assert_eq!(bt_addr_from_path(r"{2}.\?\hdaudio#func_01&ven_10ec#4&0&0001#{6994ad04}\speaker"), None);
        assert_eq!(bt_addr_from_path("bthenum#x_C00000000"), None, "terlalu pendek");
    }
}
