use nacre_core::netlist::bt_addr_from_instance;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW, CM_Locate_DevNodeW, CM_GETIDLIST_FILTER_ENUMERATOR,
    CM_GETIDLIST_FILTER_PRESENT, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::DEVPROPKEY;

const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const FILTER: u32 = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;

fn instances(enumerator: &str) -> Vec<String> {
    let name = HSTRING::from(enumerator);
    let mut len = 0u32;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, &name, FILTER) } != CR_SUCCESS || len == 0 {
        return vec![];
    }
    let mut buf = vec![0u16; len as usize];
    if unsafe { CM_Get_Device_ID_ListW(&name, &mut buf, FILTER) } != CR_SUCCESS {
        return vec![];
    }
    buf.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

fn percent(instance: &str) -> Option<u8> {
    let id: Vec<u16> = instance.encode_utf16().chain(std::iter::once(0)).collect();
    let (mut node, mut kind, mut value, mut size) = (0u32, DEVPROPTYPE::default(), 0u8, 1u32);
    unsafe {
        if CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return None;
        }
        if CM_Get_DevNode_PropertyW(node, &BATTERY, &mut kind, Some(&mut value), &mut size, 0) != CR_SUCCESS {
            return None;
        }
    }
    (size == 1 && value <= 100).then_some(value)
}

pub fn read() -> Vec<(u64, u8)> {
    ["BTHENUM", "BTHLE"].iter().flat_map(|e| instances(e)).filter_map(|id| Some((bt_addr_from_instance(&id)?, percent(&id)?))).collect()
}
