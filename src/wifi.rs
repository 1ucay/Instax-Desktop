//! No shell/netsh dependency. Windows handles Wi-Fi credentials and permissions.
use anyhow::{Result, ensure};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
pub fn settings() -> Result<()> {
    let uri: Vec<u16> = "ms-settings:network-wifi"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let verb: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    ensure!(result as isize > 32, "Nelze otevřít nastavení Wi-Fi");
    Ok(())
}

use std::{
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::{
    Win32::{Foundation::HANDLE, NetworkManagement::WiFi::*},
    core::GUID,
};
#[derive(Clone)]
pub struct Network {
    pub ssid: String,
    pub signal: u32,
    interface: GUID,
    raw: DOT11_SSID,
    profile: Vec<u16>,
    secure: bool,
    connectable: bool,
}
impl Network {
    pub fn can_join(&self) -> bool {
        self.connectable && (!self.secure || self.profile.len() > 1)
    }
}
struct Client(HANDLE);
impl Client {
    fn open() -> Result<Self> {
        let mut version = 0;
        let mut handle = null_mut();
        let code = unsafe { WlanOpenHandle(2, null(), &mut version, &mut handle) };
        ensure!(code == 0, "WLAN API: {code}");
        Ok(Self(handle))
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, null());
        }
    }
}
struct Buffer(*mut std::ffi::c_void);
impl Drop for Buffer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WlanFreeMemory(self.0);
            }
        }
    }
}
pub fn scan() -> Result<Vec<Network>> {
    let c = Client::open()?;
    let mut raw: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
    let code = unsafe { WlanEnumInterfaces(c.0, null(), &mut raw) };
    ensure!(code == 0 && !raw.is_null(), "WlanEnumInterfaces: {code}");
    let _interfaces = Buffer(raw.cast());
    let count = unsafe { (*raw).dwNumberOfItems };
    ensure!(count <= 64, "Neplatný počet Wi-Fi adaptérů");
    let list = unsafe {
        std::slice::from_raw_parts(
            std::ptr::addr_of!((*raw).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
            count as usize,
        )
    };
    ensure!(!list.is_empty(), "Počítač nemá aktivní Wi-Fi adaptér");
    for i in list {
        unsafe {
            WlanScan(c.0, &i.InterfaceGuid, null(), null(), null());
        }
    }
    std::thread::sleep(Duration::from_secs(3));
    let mut result = Vec::new();
    let mut last_error = None;
    for i in list {
        let mut networks: *mut WLAN_AVAILABLE_NETWORK_LIST = null_mut();
        let code =
            unsafe { WlanGetAvailableNetworkList(c.0, &i.InterfaceGuid, 0, null(), &mut networks) };
        if code != 0 || networks.is_null() {
            last_error = Some(code);
            continue;
        }
        let _networks = Buffer(networks.cast());
        let n = unsafe { (*networks).dwNumberOfItems };
        if n > 4096 {
            continue;
        }
        let rows = unsafe {
            std::slice::from_raw_parts(
                std::ptr::addr_of!((*networks).Network).cast::<WLAN_AVAILABLE_NETWORK>(),
                n as usize,
            )
        };
        for row in rows {
            let len = (row.dot11Ssid.uSSIDLength as usize).min(32);
            let name = String::from_utf8_lossy(&row.dot11Ssid.ucSSID[..len]).into_owned();
            if !name.to_ascii_uppercase().starts_with("INSTAX") {
                continue;
            }
            let mut profile = row
                .strProfileName
                .iter()
                .copied()
                .take_while(|x| *x != 0)
                .collect::<Vec<_>>();
            profile.push(0);
            result.push(Network {
                ssid: name,
                signal: row.wlanSignalQuality,
                interface: i.InterfaceGuid,
                raw: row.dot11Ssid,
                profile,
                secure: row.bSecurityEnabled != 0,
                connectable: row.bNetworkConnectable != 0,
            });
        }
    }
    if result.is_empty() {
        if let Some(code) = last_error {
            ensure!(
                code == 0,
                "WLAN scan: {code}. Zkontrolujte oprávnění k poloze ve Windows nebo použijte Wi-Fi nastavení."
            );
        }
    }
    result.sort_by_key(|r| std::cmp::Reverse(r.signal));
    Ok(result)
}
pub fn join(network: &Network) -> Result<()> {
    ensure!(
        network.can_join(),
        "Zabezpečenou síť bez uloženého profilu připojte přes Windows"
    );
    let c = Client::open()?;
    let mut ssid = network.raw;
    let mut p: WLAN_CONNECTION_PARAMETERS = unsafe { std::mem::zeroed() };
    p.dot11BssType = dot11_BSS_type_infrastructure;
    if network.profile.len() > 1 {
        p.wlanConnectionMode = wlan_connection_mode_profile;
        p.strProfile = network.profile.as_ptr();
    } else {
        p.wlanConnectionMode = wlan_connection_mode_discovery_unsecure;
        p.pDot11Ssid = &mut ssid;
    }
    let code = unsafe { WlanConnect(c.0, &network.interface, &p, null()) };
    ensure!(code == 0, "WlanConnect: {code}");
    Ok(())
}
