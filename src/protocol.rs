//! SP-3 protocol ported from the supplied instax_api (MIT, James Sutton).
//! One worker owns all sockets; no status packets interleave with image transfer.
use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
pub const DEFAULT_ADDRESS: &str = "192.168.0.251:8080";
pub const IMAGE_BYTES: usize = 800 * 800 * 3;
pub const SEGMENT: usize = 60_000;
pub const USB_SEGMENT: usize = 1600;
/// Logical portrait dimensions; SP-2 support is experimental (reference Python, no local physical print).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelProfile {
    Sp1,
    Sp2,
    Sp3,
    LinkMini,
    LinkMini3,
    LinkSquare,
    LinkWide,
    LinkMiniPlus,
    LinkWide2,
    LinkMiniUnknown,
    LinkWideUnknown,
    LinkSquareUnknown,
}
impl ModelProfile {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_uppercase().as_str() {
            "SP-1" => Some(Self::Sp1),
            "SP-2" => Some(Self::Sp2),
            "SP-3" => Some(Self::Sp3),
            "MINI LINK 1/2" | "MINI LINK 1" | "MINI LINK 2" => Some(Self::LinkMini),
            "MINI LINK 3" => Some(Self::LinkMini3),
            "SQUARE LINK" => Some(Self::LinkSquare),
            "LINK WIDE" => Some(Self::LinkWide),
            "MINI LINK+" => Some(Self::LinkMiniPlus),
            "LINK WIDE 2" => Some(Self::LinkWide2),
            "MINI LINK (NEURČENO)" => Some(Self::LinkMiniUnknown),
            "LINK WIDE (NEURČENO)" => Some(Self::LinkWideUnknown),
            "SQUARE LINK (NEURČENO)" => Some(Self::LinkSquareUnknown),
            _ => None,
        }
    }
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            Self::Sp1 => (480, 640),
            Self::Sp2 => (600, 800),
            Self::Sp3 | Self::LinkSquare | Self::LinkSquareUnknown => (800, 800),
            Self::LinkMini | Self::LinkMini3 | Self::LinkMiniPlus | Self::LinkMiniUnknown => {
                (600, 800)
            }
            Self::LinkWide | Self::LinkWide2 | Self::LinkWideUnknown => (1260, 840),
        }
    }
    pub fn rgb_bytes(self) -> usize {
        let (w, h) = self.dimensions();
        w as usize * h as usize * 3
    }
    pub fn printable(self) -> bool {
        !matches!(
            self,
            Self::Sp1
                | Self::LinkMiniPlus
                | Self::LinkWide2
                | Self::LinkMiniUnknown
                | Self::LinkWideUnknown
                | Self::LinkSquareUnknown
        )
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Sp1 => "SP-1",
            Self::Sp2 => "SP-2",
            Self::Sp3 => "SP-3",
            Self::LinkMini => "Mini Link 1/2",
            Self::LinkMini3 => "Mini Link 3",
            Self::LinkSquare => "Square Link",
            Self::LinkWide => "Link WIDE",
            Self::LinkMiniPlus => "Mini Link+",
            Self::LinkWide2 => "Link WIDE 2",
            Self::LinkMiniUnknown => "Mini Link (neurčeno)",
            Self::LinkWideUnknown => "Link WIDE (neurčeno)",
            Self::LinkSquareUnknown => "Square Link (neurčeno)",
        }
    }
}

const USB_INIT: u8 = 0xBE;
// Bounded, shared protocol trace: never records the PIN or image payload.
static TRACE: std::sync::Mutex<std::collections::VecDeque<String>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
pub fn trace(message: impl Into<String>) {
    let mut q = TRACE.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= 512 {
        q.pop_front();
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    q.push_back(format!("{now} | {}", message.into()));
}
pub fn trace_snapshot() -> String {
    TRACE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
}
// Verified by static analysis of INSTAX SHARE Android 3.4.10:
// W/n.a() sends 0xB8 with a 12-byte payload, mode 1 (ExtendAutoPowerOffTime).
// Do not use mode 3 here: that changes the printer's stored power-off settings.
const AUTO_SLEEP: u8 = 0xB8;
const EXTEND_SLEEP: [u8; 12] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const POWER_OFF: u8 = 0xB4;
const VERSION: u8 = 192;
const MODEL: u8 = 194;
const SPEC: u8 = 79;
const COUNT: u8 = 193;
const LOCK: u8 = 179;
const RESET: u8 = 80;
const PREP: u8 = 81;
const SEND: u8 = 82;
const TRANSFER_END: u8 = 0x53;
const PRINT_START: u8 = 0xB0;
const POLL: u8 = 195;
fn checksum(data: &[u8]) -> u16 {
    !data
        .iter()
        .fold(0u16, |sum, &x| sum.wrapping_add(u16::from(x)))
}
pub fn packet(cmd: u8, session: u32, pin: u16, payload: &[u8]) -> Result<Vec<u8>> {
    let len = u16::try_from(16 + payload.len()).context("Příliš dlouhý paket")?;
    let mut b = vec![36, cmd];
    b.extend(len.to_be_bytes());
    b.extend(session.to_be_bytes());
    b.extend(pin.to_be_bytes());
    b.extend([0, 0]);
    b.extend(payload);
    b.extend(checksum(&b).to_be_bytes());
    b.extend([13, 10]);
    Ok(b)
}
#[derive(Clone, Debug)]
pub struct Response {
    pub code: u8,
    pub battery: u8,
    pub film: u8,
    pub ejecting: bool,
    pub status_bytes: [u8; 2],
    pub payload: Vec<u8>,
}
impl Response {
    pub(crate) fn parse(b: &[u8], cmd: u8, session: u32) -> Result<Self> {
        ensure!(b.len() >= 20, "Krátká odpověď");
        ensure!(
            b[0] == 42 && b[1] == cmd,
            "Neočekávaná odpověď: {:02x}/{:02x}",
            b[0],
            b[1]
        );
        ensure!(
            usize::from(u16::from_be_bytes([b[2], b[3]])) == b.len(),
            "Neplatná délka odpovědi"
        );
        ensure!(
            b[4..8] == session.to_be_bytes(),
            "Odpověď patří jiné relaci (očekáváno {session:08X})"
        );
        let end = b.len() - 4;
        ensure!(
            b[end + 2..] == [13, 10]
                && checksum(&b[..end]) == u16::from_be_bytes([b[end], b[end + 1]]),
            "Neplatný checksum odpovědi"
        );
        Ok(Self {
            code: b[12],
            battery: (b[15] >> 4) & 7,
            film: b[15] & 15,
            ejecting: b[14] & 0x04 != 0,
            status_bytes: [b[14], b[15]],
            payload: b[16..end].to_vec(),
        })
    }
    fn ok(self) -> Result<Self> {
        ensure!(
            self.code == 0,
            "{} (0x{:02X})",
            code_message(self.code),
            self.code
        );
        Ok(self)
    }
}
pub fn code_message(code: u8) -> &'static str {
    match code {
        0 => "OK",
        247 => "Nesprávný PIN",
        243 => "Stav F3 (po tisku ověřte počítadlo)",
        244 => "Došel film",
        162 => "Vybitá baterie",
        160 => "Tiskárnu používá jiné zařízení",
        161 => "Chybí obrazová data",
        163 => "Probíhá tisk",
        164 => "Vysouvání filmu",
        245 => "Chyba polohy mechanismu",
        246 => "Chyba motoru",
        248 => "Chyba senzoru",
        180 => "Nabíjení",
        127 => "Tiskárna zaneprázdněna",
        _ => "Tiskárna odmítla příkaz",
    }
}
#[derive(Clone, Debug)]
pub struct Info {
    pub ble_key: Option<String>,
    pub usb_key: Option<[u8; 32]>,
    pub connection: String,
    pub model: String,
    pub firmware: String,
    pub film: u8,
    pub battery: u8,
    pub total: u32,
    pub status_bytes: [u8; 2],
    pub ejecting: bool,
    pub spec: Vec<u8>,
}
pub fn device_id(kind: &str, key: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(kind.as_bytes());
    h.update([0]);
    h.update(key);
    format!("{:x}", h.finalize())
}
impl Info {
    pub fn identity(&self) -> Option<String> {
        if self.connection.starts_with("USB") {
            self.usb_key.map(|k| device_id("usb", &k))
        } else if self.connection.starts_with("Bluetooth") {
            self.ble_key
                .as_ref()
                .map(|k| device_id("ble", k.as_bytes()))
        } else if self.connection.starts_with("Wi-Fi") {
            Some(device_id("wifi", self.connection.as_bytes()))
        } else {
            None
        }
    }
    pub fn profile(&self) -> Option<ModelProfile> {
        ModelProfile::from_name(&self.model)
    }
    pub fn battery_level(&self) -> u8 {
        self.battery & 3
    }
    pub fn charging(&self) -> bool {
        self.battery & 4 != 0
    }
    // Cover bit reported by fork but not physically verified. Never gate on it alone.
    pub fn cover_open_hint(&self) -> bool {
        if self.connection.starts_with("Bluetooth") {
            self.status_bytes[1] & 1 != 0
        } else {
            self.status_bytes[1] & 0x80 != 0
        }
    }
    pub fn link_status_blocked(&self) -> bool {
        self.connection.starts_with("Bluetooth") && self.status_bytes[1] & 7 != 0
    }
    pub fn ready(&self) -> bool {
        self.profile().is_some_and(|p| {
            p.printable()
                && !(p == ModelProfile::LinkWide && crate::ble::firmware_0100(&self.firmware))
        }) && (1..=10).contains(&self.film)
            && self.battery_level() > 0
            && !self.ejecting
            && !self.link_status_blocked()
            && (!self.connection.starts_with("Bluetooth") || crate::ble::jpeg_supported(&self.spec))
    }
}
#[derive(Clone, Debug)]
pub struct PowerConfig {
    pub reported: [u16; 4],
    pub configured: [u16; 4],
    pub link_modes: Option<[Option<[u16; 4]>; 3]>,
}
impl PowerConfig {
    pub fn describe(&self) -> String {
        if let Some(modes) = self.link_modes {
            ["Aktuální", "Dočasné", "Výchozí"]
                .iter()
                .zip(modes)
                .map(|(label, value)| {
                    format!(
                        "{label}: {}",
                        value.map_or("nepodporováno / nezískáno".into(), |v| format!("{v:?}"))
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            format!(
                "B8: hlášené {:?}; uložené {:?}",
                self.reported, self.configured
            )
        }
    }
    fn parse(payload: &[u8]) -> Result<Self> {
        ensure!(
            payload.len() >= 16,
            "B8/00: neúplná konfigurace ({} B)",
            payload.len()
        );
        let mut values = [0u16; 8];
        for (i, p) in payload[..16].chunks_exact(2).enumerate() {
            values[i] = u16::from_be_bytes([p[0], p[1]]);
        }
        Ok(Self {
            reported: values[..4].try_into().unwrap(),
            configured: values[4..].try_into().unwrap(),
            link_modes: None,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Auto,
    Usb,
    Wifi,
    Ble,
}
// Only the observed SP-3 USB VID/PID; never open a generic COM port.
#[derive(Clone, Debug)]
pub struct UsbDevice {
    pub port: String,
    pub key: [u8; 32],
}
pub fn usb_devices() -> Result<Vec<UsbDevice>> {
    use sha2::{Digest, Sha256};
    let mut devices = Vec::new();
    for p in serialport::available_ports()? {
        if let serialport::SerialPortType::UsbPort(i) = p.port_type {
            if i.vid != 0x04CB || i.pid != 0x5015 {
                continue;
            }
            if let Some(serial) = i.serial_number.filter(|v| !v.trim().is_empty()) {
                let serial = serial.trim().to_ascii_uppercase();
                let key: [u8; 32] = Sha256::digest(format!("04CB:5015:{serial}").as_bytes()).into();
                devices.push(UsbDevice {
                    port: p.port_name,
                    key,
                });
            }
        }
    }
    devices.sort_by(|a, b| a.port.cmp(&b.port));
    // Duplicate serials cannot safely identify a physical printer.
    let keys = devices.iter().map(|d| d.key).collect::<Vec<_>>();
    devices.retain(|d| keys.iter().filter(|k| **k == d.key).count() == 1);
    Ok(devices)
}
pub fn usb_for_key(key: [u8; 32]) -> Result<String> {
    usb_devices()?
        .into_iter()
        .find(|d| d.key == key)
        .map(|d| d.port)
        .context("Selected USB printer is not connected or its identity is ambiguous")
}
pub fn usb_ports() -> Result<Vec<String>> {
    let mut ports = serialport::available_ports()?
        .into_iter()
        .filter_map(|p| match p.port_type {
            serialport::SerialPortType::UsbPort(i) if i.vid == 0x04CB && i.pid == 0x5015 => {
                Some(p.port_name)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    ports.sort();
    ports.dedup();
    Ok(ports)
}
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub addr: SocketAddr,
    pub pin: u16,
    pub transport: Transport,
    pub usb_key: Option<[u8; 32]>,
}
impl Target {
    pub fn resolve(mut self) -> Result<Self> {
        if matches!(self.transport, Transport::Auto | Transport::Usb) {
            let ports = usb_ports()?;
            if let Some(key) = self.usb_key {
                usb_for_key(key)?;
                self.transport = Transport::Usb;
            } else if ports.len() == 1 {
                self.transport = Transport::Usb;
                self.usb_key = usb_devices()?
                    .into_iter()
                    .find(|d| d.port == ports[0])
                    .map(|d| d.key);
            } else if ports.len() > 1 {
                anyhow::bail!("Multiple USB printers: select a specific device");
            } else if self.transport == Transport::Auto {
                self.transport = Transport::Wifi;
            }
            // Explicit USB remains selected even while unplugged; the worker may reconnect later.
        }
        Ok(self)
    }
    pub fn session(self) -> Session {
        Session {
            target: self,
            id: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u32,
            usb: Default::default(),
            port_name: Default::default(),
            ble: Default::default(),
        }
    }
}
/// Deliberately closed list of non-printing diagnostic operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Status,
    Capabilities,
    Timers,
    Extend,
    FirmwareResult,
}
impl Probe {
    pub fn label(self) -> &'static str {
        match self {
            Self::Status => "Stav a spojení",
            Self::Capabilities => "Schopnosti tiskárny",
            Self::Timers => "Časovače B8/00",
            Self::Extend => "Prodloužení B8/01",
            Self::FirmwareResult => "C6 · Výsledek aktualizace",
        }
    }
}
#[derive(Clone, Debug)]
pub struct ProbeRow {
    pub command: String,
    pub passed: bool,
    pub elapsed_ms: u128,
    pub detail: String,
}
#[derive(Clone, Debug)]
pub struct ProbeReport {
    pub kind: Probe,
    pub address: String,
    pub rows: Vec<ProbeRow>,
    pub connection_invalid: bool,
}
impl ProbeReport {
    pub fn text(&self) -> String {
        let mut out = format!("{} | {}\n", self.kind.label(), self.address);
        for r in &self.rows {
            out.push_str(&format!(
                "{} | {} | {} ms | {}\n",
                r.command,
                if r.passed { "OK" } else { "NEPOTVRZENO" },
                r.elapsed_ms,
                r.detail
            ));
        }
        out
    }
}
/// OS route selection without sending a datagram. Not proof of Wi-Fi association.
pub fn local_route(addr: SocketAddr) -> std::io::Result<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind(if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })?;
    s.connect(addr)?;
    Ok(s.local_addr()?.ip())
}
fn hex_preview(p: &[u8]) -> String {
    let mut s = p
        .iter()
        .take(32)
        .map(|v| format!("{v:02X}"))
        .collect::<Vec<_>>()
        .join(" ");
    if p.len() > 32 {
        s.push_str(" …");
    }
    s
}
fn word(p: &[u8], offset: usize) -> Option<u16> {
    let b = p.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}
trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}
type Serial = std::rc::Rc<std::cell::RefCell<Box<dyn Stream>>>;
enum Wire {
    Tcp(TcpStream),
    Usb(Serial),
}
impl Read for Wire {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.read(b),
            Self::Usb(s) => s.borrow_mut().read(b),
        }
    }
}
impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Tcp(s) => s.write(b),
            Self::Usb(s) => s.borrow_mut().write(b),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Tcp(s) => s.flush(),
            Self::Usb(s) => s.borrow_mut().flush(),
        }
    }
}
#[cfg(windows)]
struct ShareWire<'a> {
    session: &'a Session,
    wire: Option<Wire>,
}
#[cfg(windows)]
impl ShareWire<'_> {
    fn socket(&mut self) -> Result<&mut TcpStream> {
        match self.wire.as_mut() {
            Some(Wire::Tcp(s)) => Ok(s),
            _ => bail!("Missing SHARE TCP connection"),
        }
    }
    fn read_response(&mut self, cmd: u8) -> Result<Response> {
        let id = self.session.id;
        let s = self.socket()?;
        let mut h = [0; 4];
        s.read_exact(&mut h).context("Firmware response header")?;
        let n = u16::from_be_bytes([h[2], h[3]]) as usize;
        ensure!(
            h[0] == 0x2a && h[1] == cmd && (20..=4096).contains(&n),
            "Invalid firmware response header/length"
        );
        let mut b = vec![0; n];
        b[..4].copy_from_slice(&h);
        s.read_exact(&mut b[4..])
            .context("Firmware response payload")?;
        Response::parse(&b, cmd, id)
    }
}
#[cfg(windows)]
impl crate::share_update::Exchange for ShareWire<'_> {
    fn request(&mut self, cmd: u8, payload: &[u8]) -> Result<Response> {
        let frame = packet(cmd, self.session.id, self.session.target.pin, payload)?;
        let s = self.socket()?;
        s.set_read_timeout(Some(Duration::from_secs(if matches!(cmd, 0xa6 | 0xa7) {
            180
        } else {
            5
        })))?;
        s.write_all(&frame)
            .with_context(|| format!("Firmware command {cmd:02X}"))?;
        self.read_response(cmd)
    }
    fn receive(&mut self, cmd: u8) -> Result<Response> {
        self.socket()?
            .set_read_timeout(Some(Duration::from_secs(30)))?;
        self.read_response(cmd)
    }
    fn programming_connection(&mut self) -> Result<()> {
        drop(self.wire.take());
        self.wire = Some(self.session.open()?);
        Ok(())
    }
}
pub struct Session {
    target: Target,
    id: u32,
    usb: std::cell::RefCell<Option<Serial>>,
    port_name: std::cell::RefCell<Option<String>>,
    ble: std::cell::RefCell<Option<crate::ble::Ble>>,
}
impl Session {
    pub fn select_ble(&self, id: String) -> Result<()> {
        ensure!(self.transport() == Transport::Ble, "Není BLE transport");
        let mut b = self.ble.borrow_mut();
        if b.is_none() {
            *b = Some(crate::ble::Ble::new()?);
        }
        b.as_mut().unwrap().set_preferred(id);
        Ok(())
    }
    pub fn ble_metadata(&self) -> Result<Vec<(u8, Option<String>)>> {
        self.ble
            .borrow_mut()
            .as_mut()
            .context("BLE spojení není otevřeno")?
            .metadata()
    }
    pub fn ble_additional(&self) -> Result<Vec<(u8, Option<String>)>> {
        self.ble
            .borrow_mut()
            .as_mut()
            .context("BLE spojení není otevřeno")?
            .read_additional()
    }
    pub fn usb_key(&self) -> Option<[u8; 32]> {
        self.target.usb_key
    }
    pub fn transport(&self) -> Transport {
        self.target.transport
    }
    pub fn connection(&self) -> String {
        if self.transport() == Transport::Ble {
            "Bluetooth LE".into()
        } else if self.transport() == Transport::Usb {
            format!(
                "USB · {}",
                self.port_name.borrow().as_deref().unwrap_or("SP-3")
            )
        } else {
            format!("Wi-Fi · {}", self.target.addr)
        }
    }
    pub fn reset_link(&self) {
        self.usb.borrow_mut().take();
        if let Some(b) = self.ble.borrow_mut().as_mut() {
            b.reset();
        }
    }
    pub fn dry_run_ble(
        &self,
        img: &image::RgbImage,
        p: ModelProfile,
        progress: impl FnMut(f32, String),
    ) -> Result<()> {
        self.ble
            .borrow_mut()
            .as_mut()
            .context("BLE spojení není otevřeno")?
            .dry_run(img, p, progress)
    }
    pub fn print_ble(
        &self,
        img: &image::RgbImage,
        p: ModelProfile,
        progress: impl FnMut(f32, String),
    ) -> std::result::Result<(), PrintFailure> {
        self.ble
            .borrow_mut()
            .as_mut()
            .ok_or_else(|| PrintFailure {
                uncertain: false,
                message: "BLE není připojeno".into(),
            })?
            .print(img, p, progress)
    }
    fn open(&self) -> Result<Wire> {
        if self.transport() == Transport::Usb {
            if let Some(port) = self.usb.borrow().as_ref() {
                if let Some(key) = self.target.usb_key {
                    let name = usb_for_key(key)?;
                    ensure!(
                        self.port_name.borrow().as_deref() == Some(name.as_str()),
                        "USB port changed; reconnect before using the printer"
                    );
                }
                return Ok(Wire::Usb(port.clone()));
            }
            let name = if let Some(key) = self.target.usb_key {
                usb_for_key(key)?
            } else {
                let ports = usb_ports()?;
                ensure!(ports.len() == 1, "Select one USB printer");
                ports[0].clone()
            };
            trace(format!("USB open {name} · 115200 8N1 · VID 04CB PID 5015"));
            let mut p = serialport::new(name.as_str(), 115200)
                .data_bits(serialport::DataBits::Eight)
                .parity(serialport::Parity::None)
                .stop_bits(serialport::StopBits::One)
                .flow_control(serialport::FlowControl::None)
                .timeout(Duration::from_secs(2))
                .open()
                .with_context(|| format!("Otevření {name}"))?;
            p.write_data_terminal_ready(true)?;
            p.write_request_to_send(true)?;
            let port: Serial = std::rc::Rc::new(std::cell::RefCell::new(Box::new(p)));
            let mut wire = Wire::Usb(port.clone());
            self.cmd(&mut wire, USB_INIT, &[])?.ok()?;
            trace("USB BE handshake acknowledged");
            *self.port_name.borrow_mut() = Some(name.clone());
            *self.usb.borrow_mut() = Some(port);
            return Ok(wire);
        }
        ensure!(
            self.transport() == Transport::Wifi,
            "Transport nebyl vybrán"
        );
        trace(format!("TCP connect {}", self.target.addr));
        let s=TcpStream::connect_timeout(&self.target.addr,Duration::from_secs(3)).with_context(|| {
        let source=local_route(self.target.addr).map(|a|a.to_string()).unwrap_or_else(|_|"nezjištěna".into());
        let msg=format!("Nelze navázat TCP spojení s {} (lokální IP pro tuto trasu: {}). Pro přímé spojení připojte Wi-Fi INSTAX, použijte DHCP. Domácí LAN není Wi-Fi tiskárny.",self.target.addr,source);trace(msg.clone());msg
    })?;
        trace(format!(
            "TCP local {:?} -> {}",
            s.local_addr().ok(),
            self.target.addr
        ));
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        s.set_write_timeout(Some(Duration::from_secs(5)))?;
        s.set_nodelay(true)?;
        Ok(Wire::Tcp(s))
    }
    fn cmd(&self, s: &mut Wire, cmd: u8, payload: &[u8]) -> Result<Response> {
        let result = self.exchange(s, cmd, payload);
        if result.is_err() && self.transport() == Transport::Usb {
            self.reset_link();
        }
        result
    }
    fn exchange(&self, s: &mut Wire, cmd: u8, payload: &[u8]) -> Result<Response> {
        let start = Instant::now();
        let block_index = if cmd == SEND {
            payload
                .get(..4)
                .map(|p| u32::from_be_bytes(p.try_into().unwrap()))
        } else {
            None
        };
        let log_packet = block_index
            .is_none_or(|i| self.transport() != Transport::Usb || i % 100 == 0 || i == 1199);
        if log_packet {
            trace(format!(
                "TX 24 {cmd:02X} | {} B | session {:08X} | block {block_index:?}",
                16 + payload.len(),
                self.id
            ));
        }
        let frame = packet(
            cmd,
            self.id,
            if self.transport() == Transport::Usb {
                0
            } else {
                self.target.pin
            },
            payload,
        )?;
        if self.transport() == Transport::Usb {
            // Deliberately one write for the entire frame. A short write is an error, not a retry.
            let written = s
                .write(&frame)
                .with_context(|| format!("USB zápis {cmd:02X}"))?;
            ensure!(
                written == frame.len(),
                "Neúplný USB zápis {written}/{} B",
                frame.len()
            );
        } else {
            s.write_all(&frame)
                .with_context(|| format!("Odeslání příkazu {cmd:02X}"))?;
        }
        let mut h = [0; 4];
        s.read_exact(&mut h)
            .with_context(|| format!("Čekání na odpověď {cmd:02X}"))?;
        let len = u16::from_be_bytes([h[2], h[3]]) as usize;
        ensure!(h[0] == 0x2a && h[1] == cmd, "Neplatná hlavička odpovědi");
        let limit = if self.transport() == Transport::Usb {
            5119
        } else {
            65535
        };
        ensure!(
            (20..=limit).contains(&len),
            "Neplatná délka odpovědi: {len}"
        );
        let mut b = vec![0; len];
        b[..4].copy_from_slice(&h);
        s.read_exact(&mut b[4..])
            .context("Neúplná odpověď tiskárny")?;
        let r = Response::parse(&b, cmd, self.id);
        match &r {
            Ok(v) if log_packet || v.code != 0 => trace(format!(
                "RX 2A {cmd:02X} | {len} B | code {:02X} | film {} | battery {} | flags {:02X?} | {} ms",
                v.code,
                v.film,
                v.battery,
                v.status_bytes,
                start.elapsed().as_millis()
            )),
            Ok(_) => {}
            Err(e) => trace(format!("RX invalid {cmd:02X}: {e:#}")),
        };
        r
    }
    fn ok(&self, s: &mut Wire, cmd: u8, payload: &[u8]) -> Result<Response> {
        self.cmd(s, cmd, payload)?.ok()
    }
    pub fn info(&self) -> Result<Info> {
        if self.transport() == Transport::Ble {
            let mut b = self.ble.borrow_mut();
            if b.is_none() {
                *b = Some(crate::ble::Ble::new()?);
            }
            return b.as_mut().unwrap().info();
        }
        let mut s = self.open()?;
        let v = self.ok(&mut s, VERSION, &[])?;
        let m = self.ok(&mut s, MODEL, &[])?;
        let spec = self.ok(&mut s, SPEC, &[])?;
        let count = self.ok(&mut s, COUNT, &[])?;
        let model = String::from_utf8_lossy(m.payload.get(..4).unwrap_or(&m.payload))
            .trim_matches(|c: char| c == '\0' || c.is_whitespace())
            .to_ascii_uppercase();
        let profile =
            ModelProfile::from_name(&model).with_context(|| format!("Neznámý model {model}"))?;
        let (w, h) = profile.dimensions();
        ensure!(
            word(&spec.payload, 0) == Some(w as u16) && word(&spec.payload, 2) == Some(h as u16),
            "Model {model}: 4F nepotvrdil {w} × {h}"
        );
        ensure!(
            self.transport() != Transport::Usb || profile == ModelProfile::Sp3,
            "USB tohoto modelu dosud není ověřeno"
        );
        let firmware = v
            .payload
            .get(2..4)
            .map(|p| format!("{:02X}.{:02X}", p[0], p[1]))
            .unwrap_or_else(|| "?".into());
        let total = print_count(&count)?;
        if self.transport() == Transport::Usb {
            ensure!(
                word(&spec.payload, 12) == Some(USB_SEGMENT as u16),
                "USB 4F: neočekávaná velikost bloku"
            );
        }
        trace(format!(
            "4F image parameters: {}",
            spec.payload
                .iter()
                .take(32)
                .map(|v| format!("{v:02X}"))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        Ok(Info {
            ble_key: None,
            usb_key: self.target.usb_key,
            connection: self.connection(),
            model,
            firmware,
            film: count.film,
            battery: count.battery,
            total,
            status_bytes: count.status_bytes,
            ejecting: count.ejecting,
            spec: spec.payload,
        })
    }
    /// Read-only SHARE identity, actual C0 hardware word, status and C6 baseline.
    #[cfg(windows)]
    pub(crate) fn share_preflight(&self) -> Result<crate::share_live::Plan> {
        use crate::share_live::{Counters, Plan, target_version};
        ensure!(
            matches!(self.transport(), Transport::Wifi | Transport::Usb),
            "Firmware check requires a SHARE connection"
        );
        let mut wire = self.open()?;
        let v = self.ok(&mut wire, VERSION, &[])?;
        let m = self.ok(&mut wire, MODEL, &[])?;
        let spec = self.ok(&mut wire, SPEC, &[])?;
        let count = self.ok(&mut wire, COUNT, &[])?;
        let model = std::str::from_utf8(m.payload.get(..4).unwrap_or(&m.payload))?
            .trim_matches(|c: char| c == '\0' || c.is_whitespace())
            .to_ascii_uppercase();
        ensure!(
            crate::share_live::read_supported(&model, &self.connection()),
            "Firmware check is not supported on this model/connection"
        );
        let target = target_version(&model).context("Unsupported SHARE firmware model")?;
        let profile = ModelProfile::from_name(&model).context("Unknown model")?;
        let (w, h) = profile.dimensions();
        ensure!(
            word(&spec.payload, 0) == Some(w as u16) && word(&spec.payload, 2) == Some(h as u16),
            "Model dimensions mismatch"
        );
        let installed = word(&v.payload, 2).context("C0 firmware word missing")?;
        let hardware = word(&v.payload, 4).context("C0 hardware word missing")?;
        ensure!(!count.ejecting, "Printer mechanism is active");
        let baseline = Counters::parse(
            &self
                .ok(&mut wire, 0xc6, &[])
                .with_context(|| {
                    format!(
                        "{} | {} | FW {} | HW {} | C6 read-only firmware result was not confirmed",
                        model,
                        self.connection(),
                        crate::share_live::version(installed),
                        crate::share_live::version(hardware)
                    )
                })?
                .payload,
        )?;
        drop(wire);
        let (report, image) = crate::firmware_bundle::load_share(&model)?;
        crate::share_update::validate_image(&model, &image)?;
        Ok(Plan {
            model,
            connection: self.connection(),
            installed,
            target,
            hardware,
            battery_level: count.battery & 3,
            charging: count.battery & 4 != 0,
            ejecting: count.ejecting,
            baseline,
            image_sha256: report.sha_image,
        })
    }
    /// Explicit experimental operation; all mutations use the worker-owned session.
    /// The durable journal is created BEFORE the first update request. It is not
    /// removed on any error or A7 ACK. A later manual read-only verification does that.
    #[cfg(windows)]
    pub(crate) fn share_flash(
        &self,
        approved: &crate::share_live::Plan,
        progress: impl FnMut(f32, &'static str),
    ) -> Result<u16> {
        use crate::share_live as live;
        ensure!(
            self.transport() == Transport::Wifi,
            "USB firmware programming is not verified"
        );
        ensure!(live::enabled(), "Experimental updates are disabled");
        ensure!(
            !live::pending(),
            "A firmware update already requires review"
        );
        let fresh = self.share_preflight()?;
        fresh.check()?;
        ensure!(
            approved.matches(&fresh),
            "Printer identity or preflight changed; prepare again"
        );
        let (_, image) = crate::firmware_bundle::load_share(&fresh.model)?;
        crate::share_update::validate_image(&fresh.model, &image)?;
        // B8/01 is the same temporary keep-awake request as the vendor transfer.
        self.extend_awake()?;
        let wire = self.open()?;
        live::start(fresh)?;
        let mut peer = ShareWire {
            session: self,
            wire: Some(wire),
        };
        let (number, _) = crate::share_update::stage_and_program(&image, &mut peer, progress)?;
        live::record_program(number)?;
        Ok(number)
    }
    pub fn power_config(&self) -> Result<PowerConfig> {
        if self.transport() == Transport::Ble {
            let modes = self
                .ble
                .borrow_mut()
                .as_mut()
                .context("BLE spojení není otevřeno")?
                .read_timers()?;
            return Ok(PowerConfig {
                reported: [0; 4],
                configured: [0; 4],
                link_modes: Some(modes),
            });
        }
        let mut s = self.open()?;
        let r = self.ok(&mut s, AUTO_SLEEP, &[0; 12])?;
        let config = PowerConfig::parse(&r.payload)?;
        trace(format!(
            "B8/00 reported {:?}, configured {:?}",
            config.reported, config.configured
        ));
        Ok(config)
    }
    // Explicit, one-shot operation. No automatic retries even if the printer closes TCP before ACK.
    pub fn power_off(&self) -> Result<()> {
        ensure!(
            self.transport() != Transport::Ble,
            "BLE vzdálené vypnutí zatím není podporované"
        );
        let mut s = self.open()?;
        self.ok(&mut s, POWER_OFF, &[0; 4])?;
        trace("B4 power-off acknowledged");
        Ok(())
    }
    pub fn extend_awake(&self) -> Result<Response> {
        ensure!(
            self.transport() != Transport::Ble,
            "BLE nemá ověřený wake-lock"
        );
        let mut s = self.open()?;
        let r = self.ok(&mut s, AUTO_SLEEP, &EXTEND_SLEEP)?;
        trace("Auto power-off timer extension acknowledged (B8/01)");
        Ok(r)
    }
    pub fn heartbeat(&self) -> Result<Response> {
        let mut s = self.open()?;
        self.ok(&mut s, VERSION, &[])
    }
    /// Each operation uses an explicit command/payload, never arbitrary raw user input.
    /// A failed probe is recorded without retry. No lock, reset, image upload or print.
    pub fn probe(&self, kind: Probe, mut update: impl FnMut(ProbeReport)) -> ProbeReport {
        let mut report = ProbeReport {
            kind,
            address: self.connection(),
            rows: Vec::new(),
            connection_invalid: false,
        };
        let started = Instant::now();
        if kind == Probe::FirmwareResult {
            // Read-only query recovered from W/i.m in SHARE 3.4.10.
            // USB SP-3 uses existing framing; actual C6 support is not yet confirmed.
            // Do not probe a different model or assume the counters prove a new flash.
            let result = (|| -> Result<String> {
                ensure!(
                    matches!(self.transport(), Transport::Wifi | Transport::Usb),
                    "C6 requires a SHARE connection"
                );
                let info = self.info()?;
                ensure!(
                    matches!(
                        (self.transport(), info.profile()),
                        (Transport::Wifi, Some(ModelProfile::Sp2 | ModelProfile::Sp3))
                            | (Transport::Usb, Some(ModelProfile::Sp3))
                    ) && !info.ejecting,
                    "C6 requires an idle supported SHARE printer"
                );
                let mut wire = self.open()?;
                let r = self.cmd(&mut wire, 0xC6, &[])?;
                let mut text = format!(
                    "{} | FW {} | response 0x{:02X} | payload {}",
                    info.model,
                    info.firmware,
                    r.code,
                    hex_preview(&r.payload)
                );
                if r.code != 0 {
                    bail!("{text}");
                }
                ensure!(r.payload.len() >= 6, "Incomplete C6 result: {text}");
                text.push_str(&format!(
                    " | RewriteNum={} | NotWrite={} | RetryNum={} | ProgramNo={}",
                    u16::from_be_bytes([r.payload[0], r.payload[1]]),
                    r.payload[2],
                    r.payload[3],
                    u16::from_be_bytes([r.payload[4], r.payload[5]])
                ));
                Ok(text)
            })();
            // Report the query alone; no automatic retry or write. A TCP error cannot prove a flash failure.
            report.rows.push(ProbeRow {
                command: "C6 · GetFirmwareUpdateResult".into(),
                passed: result.is_ok(),
                elapsed_ms: started.elapsed().as_millis(),
                detail: result.unwrap_or_else(|e| format!("{e:#}")),
            });
            update(report.clone());
            return report;
        }
        if self.transport() == Transport::Ble {
            if kind == Probe::Timers {
                let result = self.power_config();
                let (passed, detail) = match result {
                    Ok(c) => (c.link_modes.is_some_and(|m| m[0].is_some()), c.describe()),
                    Err(e) => {
                        report.connection_invalid = true;
                        (false, format!("{e:#}"))
                    }
                };
                report.rows.push(ProbeRow {
                    command: "0102 · čtení Link".into(),
                    passed,
                    elapsed_ms: started.elapsed().as_millis(),
                    detail,
                });
                update(report.clone());
                return report;
            }
            if kind == Probe::Extend {
                let result = self
                    .ble
                    .borrow_mut()
                    .as_mut()
                    .context("BLE spojení není otevřeno")
                    .and_then(|b| b.extend_wide_timer_once());
                let (passed, detail) = match result {
                    Ok(v) => v,
                    Err(e) => {
                        report.connection_invalid = true;
                        (false, format!("{e:#}; režim 03 se automaticky neopakuje"))
                    }
                };
                report.rows.push(ProbeRow {
                    command: "0102/03 · experimentální Link WIDE".into(),
                    passed,
                    elapsed_ms: started.elapsed().as_millis(),
                    detail,
                });
                update(report.clone());
                return report;
            }
            let r = self.info();
            report.rows.push(ProbeRow {
                command: "BLE · GATT status".into(),
                passed: r.is_ok(),
                elapsed_ms: started.elapsed().as_millis(),
                detail: match r {
                    Ok(i) => format!(
                        "{} | film {} | total {} | FW {} | {}",
                        i.model,
                        i.film,
                        i.total,
                        i.firmware,
                        crate::ble::describe_image_support(&i.spec)
                    ),
                    Err(e) => {
                        report.connection_invalid = true;
                        format!("{e:#}")
                    }
                },
            });
            update(report.clone());
            if kind == Probe::Capabilities && !report.connection_invalid {
                let t = Instant::now();
                let metadata = self.ble_metadata();
                match metadata {
                    Ok(items) => {
                        for (selector, value) in items {
                            let available = value.is_some();
                            report.rows.push(ProbeRow {
                                command: format!("0001/{selector:02X} · Device Info"),
                                passed: available,
                                elapsed_ms: t.elapsed().as_millis(),
                                detail: value.unwrap_or_else(|| "Zařízení údaj neposkytlo".into()),
                            });
                        }
                    }
                    Err(e) => {
                        report.connection_invalid = true;
                        report.rows.push(ProbeRow {
                            command: "0001 · Device Info".into(),
                            passed: false,
                            elapsed_ms: t.elapsed().as_millis(),
                            detail: format!("{e:#}"),
                        });
                    }
                }
                update(report.clone());
                if !report.connection_invalid {
                    let t = Instant::now();
                    match self.ble_additional() {
                        Ok(items) => {
                            for (selector, value) in items {
                                let available = value.is_some();
                                report.rows.push(ProbeRow {
                                    command: format!(
                                        "3010/{selector:02X} · Additional Printer Info"
                                    ),
                                    passed: available,
                                    elapsed_ms: t.elapsed().as_millis(),
                                    detail: value
                                        .unwrap_or_else(|| "Zařízení údaj neposkytlo".into()),
                                });
                            }
                        }
                        Err(e) => {
                            report.connection_invalid = true;
                            report.rows.push(ProbeRow {
                                command: "3010 · Additional Printer Info".into(),
                                passed: false,
                                elapsed_ms: t.elapsed().as_millis(),
                                detail: format!("{e:#}"),
                            });
                        }
                    }
                    update(report.clone());
                }
            }
            return report;
        }
        if self.transport() == Transport::Usb {
            let check = self.open();
            report.rows.push(ProbeRow {
                command: "USB · BE".into(),
                passed: check.is_ok(),
                elapsed_ms: started.elapsed().as_millis(),
                detail: match check {
                    Ok(_) => self.connection(),
                    Err(e) => {
                        report.connection_invalid = true;
                        format!("{e:#}")
                    }
                },
            });
        } else {
            let route = local_route(self.target.addr);
            report.rows.push(ProbeRow {
                command: "Lokální trasa".into(),
                passed: route.is_ok(),
                elapsed_ms: started.elapsed().as_millis(),
                detail: match route {
                    Ok(ip) => format!(
                        "{ip} → {} (výběr trasy OS, nikoli ověření SSID)",
                        self.target.addr
                    ),
                    Err(e) => e.to_string(),
                },
            });
        }
        update(report.clone());
        if report.connection_invalid {
            return report;
        }
        let commands: Vec<(String, u8, Vec<u8>)> = match kind {
            Probe::Status => vec![
                ("C0 · Firmware".into(), VERSION, vec![]),
                ("C2 · Model".into(), MODEL, vec![]),
                ("C1 · Počítadlo".into(), COUNT, vec![]),
                ("C3 · Stav".into(), POLL, vec![]),
            ],
            Probe::Capabilities => {
                let mut v = vec![("4F · Parametry obrazu".into(), SPEC, vec![])];
                for n in 1u32..=8 {
                    v.push((format!("C4 · Funkce {n}"), 0xC4, n.to_be_bytes().to_vec()));
                }
                v
            }
            Probe::Timers => vec![("B8/00 · Čtení".into(), AUTO_SLEEP, vec![0; 12])],
            Probe::FirmwareResult => Vec::new(), // handled above
            Probe::Extend => vec![
                ("B8/00 · Před".into(), AUTO_SLEEP, vec![0; 12]),
                (
                    "B8/01 · Prodloužení".into(),
                    AUTO_SLEEP,
                    EXTEND_SLEEP.to_vec(),
                ),
                ("B8/00 · Po".into(), AUTO_SLEEP, vec![0; 12]),
            ],
        };
        for (name, cmd, payload) in commands {
            let start = Instant::now();
            let result = self
                .open()
                .and_then(|mut s| self.cmd(&mut s, cmd, &payload));
            let (passed, detail, stop) = match result {
                Ok(r) => {
                    let mut d = format!(
                        "0x{:02X} {} | film {} | baterie {} | flags {:02X?}",
                        r.code,
                        code_message(r.code),
                        r.film,
                        r.battery,
                        r.status_bytes
                    );
                    if r.code == 0xF7 {
                        report.connection_invalid = true;
                    }
                    let mut valid = r.code == 0;
                    if valid {
                        match cmd {
                            VERSION => {
                                if let (Some(f), Some(h)) =
                                    (word(&r.payload, 2), word(&r.payload, 4))
                                {
                                    d.push_str(&format!(
                                        " | FW {:02X}.{:02X}, HW {:02X}.{:02X}",
                                        f >> 8,
                                        f & 255,
                                        h >> 8,
                                        h & 255
                                    ));
                                } else {
                                    valid = false;
                                    d.push_str(" | neúplná verze");
                                }
                            }
                            MODEL => {
                                let model = String::from_utf8_lossy(
                                    r.payload.get(..4).unwrap_or(&r.payload),
                                );
                                valid = ModelProfile::from_name(
                                    model.trim_matches(|c: char| c == '\0' || c.is_whitespace()),
                                )
                                .is_some();
                                if !valid {
                                    report.connection_invalid = true;
                                }
                                d.push_str(&format!(" | model {model}"));
                            }
                            COUNT => {
                                if let Some(b) = r.payload.get(..4) {
                                    d.push_str(&format!(
                                        " | celkem {}",
                                        u32::from_be_bytes(b.try_into().unwrap())
                                    ));
                                } else {
                                    valid = false;
                                    d.push_str(" | neúplné počítadlo");
                                }
                            }
                            SPEC => {
                                if let (Some(w), Some(h)) =
                                    (word(&r.payload, 0), word(&r.payload, 2))
                                {
                                    d.push_str(&format!(
                                        " | {w} × {h}, maxMsgSize {:?} B",
                                        word(&r.payload, 12)
                                    ));
                                } else {
                                    valid = false;
                                }
                                d.push_str(&format!(" | {}", hex_preview(&r.payload)));
                            }
                            0xC4 => {
                                let expected = word(&payload, 2);
                                let actual = word(&r.payload, 0);
                                let version = word(&r.payload, 2);
                                valid = expected == actual && version.is_some();
                                d.push_str(&format!(
                                    " | index {actual:?}, verze {version:?} (význam neověřen)"
                                ));
                            }
                            AUTO_SLEEP if payload.first() == Some(&0) => {
                                match PowerConfig::parse(&r.payload) {
                                    Ok(c) => d.push_str(&format!(
                                        " | hlášené {:?}; uložené {:?}",
                                        c.reported, c.configured
                                    )),
                                    Err(e) => {
                                        valid = false;
                                        d.push_str(&format!(" | {e:#}"));
                                    }
                                }
                            }
                            AUTO_SLEEP => {
                                d.push_str(" | ACK, nikoli důkaz skutečného oddálení vypnutí")
                            }
                            _ => {}
                        }
                    }
                    // Do not continue after a PIN rejection or evidence of another active client.
                    (
                        valid,
                        d,
                        matches!(r.code, 0xF7 | 0xA0 | 0xA3 | 0xA4 | 0x7F)
                            || (cmd == MODEL && !valid),
                    )
                }
                Err(e) => {
                    report.connection_invalid = true;
                    (false, format!("{e:#}"), true)
                }
            };
            report.rows.push(ProbeRow {
                command: name,
                passed,
                elapsed_ms: start.elapsed().as_millis(),
                detail,
            });
            update(report.clone());
            if stop {
                break;
            }
        }
        trace(format!(
            "Diagnostic {}: {} / {} steps acknowledged",
            kind.label(),
            report.rows.iter().filter(|r| r.passed).count(),
            report.rows.len()
        ));
        report
    }
    /// One continuous CDC session; sequence reproduced from the successful physical print capture.
    fn print_usb(
        &self,
        image: &[u8],
        mut progress: impl FnMut(f32, String),
    ) -> std::result::Result<(), PrintFailure> {
        let mut locked = false;
        let mut dirty = false;
        let mut committed = false;
        let mut confirmed = false;
        let result = (|| -> Result<()> {
            ensure!(image.len() == IMAGE_BYTES, "Nesprávná délka RGB dat");
            let mut s = self.open()?;
            let model = self.ok(&mut s, MODEL, &[])?;
            ensure!(
                model.payload.get(..4) == Some(b"SP-3".as_slice()),
                "USB model není SP-3"
            );
            let before = self.ok(&mut s, COUNT, &[])?;
            let before_count = print_count(&before)?;
            let spec = self.ok(&mut s, SPEC, &[])?;
            ensure!(
                spec.payload.get(..4) == Some([3, 32, 3, 32].as_slice())
                    && word(&spec.payload, 12) == Some(USB_SEGMENT as u16),
                "USB 4F nepotvrdil 800 × 800 a 1600 B"
            );
            ensure!(
                (1..=10).contains(&before.film) && before.battery & 3 != 0 && !before.ejecting,
                "Tiskárna není připravena (film, baterie nebo vysouvání)"
            );
            progress(0.05, "USB · rezervace tiskárny".into());
            self.ok(&mut s, LOCK, &[1, 0, 0, 0])?;
            locked = true;
            // Recheck the counter under lock. Refuse concurrent changes before replacing the image buffer.
            let locked_count = self.ok(&mut s, COUNT, &[])?;
            ensure!(
                print_count(&locked_count)? == before_count
                    && locked_count.film == before.film
                    && !locked_count.ejecting
                    && locked_count.battery & 3 != 0,
                "Stav tiskárny se změnil během rezervace"
            );
            self.ok(&mut s, RESET, &[])?;
            dirty = true;
            let mut prep = vec![16, 0];
            prep.extend((IMAGE_BYTES as u32).to_be_bytes());
            prep.extend([0; 6]);
            let reply = self.ok(&mut s, PREP, &prep)?;
            ensure!(
                word(&reply.payload, 2) == Some(USB_SEGMENT as u16),
                "USB 51 nepotvrdil blok 1600 B"
            );
            let start = Instant::now();
            let blocks = image.len() / USB_SEGMENT;
            let mut body = vec![0; 4 + USB_SEGMENT];
            for (i, chunk) in image.chunks_exact(USB_SEGMENT).enumerate() {
                ensure!(
                    start.elapsed() < Duration::from_secs(120),
                    "USB přenos překročil časový limit"
                );
                body[..4].copy_from_slice(&(i as u32).to_be_bytes());
                body[4..].copy_from_slice(chunk);
                let ack = self.ok(&mut s, SEND, &body)?;
                ensure!(
                    ack.payload.len() == 4,
                    "USB ACK nemá čtyřbajtové číslo bloku"
                );
                validate_ack(&ack, i)?;
                if i % 10 == 0 || i + 1 == blocks {
                    progress(
                        0.12 + 0.63 * (i + 1) as f32 / blocks as f32,
                        format!("USB · přenos {} / {blocks}", i + 1),
                    );
                }
            }
            trace(format!(
                "USB upload: {blocks} blocks, {} ms",
                start.elapsed().as_millis()
            ));
            self.ok(&mut s, TRANSFER_END, &[])?;
            let mut ready = false;
            for _ in 0..12 {
                let r = self.cmd(&mut s, VERSION, &[])?;
                if r.code == 0 && !r.ejecting && r.film == before.film {
                    ready = true;
                    break;
                }
                ensure!(
                    matches!(r.code, 0 | 0xA3 | 0xA4 | 0x7F),
                    "USB C0: {}",
                    code_message(r.code)
                );
                thread::sleep(Duration::from_millis(500));
            }
            ensure!(ready, "Tiskárna po přenosu nepotvrdila připravenost");
            thread::sleep(Duration::from_secs(1));
            // Mark uncertain BEFORE sending B0; never replay it, including on reconnect.
            committed = true;
            let r = self.ok(&mut s, PRINT_START, &[])?;
            let estimate = r
                .payload
                .get(..4)
                .map(|p| u32::from_be_bytes(p.try_into().unwrap()) as f32 / 10.)
                .unwrap_or(20.);
            let timeout = Duration::from_secs_f32((estimate * 3.).clamp(35., 90.));
            let start = Instant::now();
            progress(0.8, "USB · tisk zahájen, čekám na film".into());
            while start.elapsed() < timeout {
                thread::sleep(Duration::from_secs(1));
                let r = self.cmd(&mut s, POLL, &[])?;
                // F3 occurred after a successful physical print; do not treat it alone as failure or success.
                if (r.code == 0 && !r.ejecting) || matches!(r.code, 0xF3 | 0xF4) {
                    let count = self.ok(&mut s, COUNT, &[])?;
                    if print_count(&count)?
                        == before_count.checked_add(1).context("Přetečení počítadla")?
                        && count.film == before.film - 1
                        && !count.ejecting
                    {
                        confirmed = true;
                        dirty = false;
                        trace(format!(
                            "USB print confirmed: counter {} -> {}, film {} -> {}",
                            before_count,
                            before_count + 1,
                            before.film,
                            count.film
                        ));
                        progress(1., "Tisk dokončen · potvrzeno počítadlem a filmem".into());
                        return Ok(());
                    }
                } else {
                    ensure!(
                        matches!(r.code, 0 | 0xA3 | 0xA4 | 0x7F),
                        "USB C3: {} (0x{:02X})",
                        code_message(r.code),
                        r.code
                    );
                }
                progress(
                    0.8 + 0.18 * (start.elapsed().as_secs_f32() / timeout.as_secs_f32()).min(1.),
                    "USB · tisk a vysouvání filmu".into(),
                );
            }
            bail!("USB: výsledek tisku nepotvrzen počítadlem a filmem")
        })();
        // Never send cleanup after ambiguous physical print or a broken stream. Never reopen for cleanup.
        if locked && (!committed || confirmed) && self.usb.borrow().is_some() {
            if let Ok(mut s) = self.open() {
                let cleanup = (|| -> Result<()> {
                    if dirty && !committed {
                        self.ok(&mut s, RESET, &[])?;
                    }
                    self.ok(&mut s, LOCK, &[0; 4])?;
                    Ok(())
                })();
                if let Err(e) = cleanup {
                    trace(format!(
                        "USB cleanup/unlock failed: {e:#}; zkontrolujte tiskárnu"
                    ));
                    self.reset_link();
                }
            }
        }
        if result.is_err() {
            self.reset_link();
        }
        result.map_err(|e| PrintFailure {
            uncertain: committed && !confirmed,
            message: if committed && !confirmed {
                format!("USB: tisk mohl začít. Zkontrolujte výtisk, neopakujte automaticky: {e:#}")
            } else {
                format!("USB: tisk nebyl zahájen: {e:#}")
            },
        })
    }
    pub fn print(
        &self,
        image: &[u8],
        profile: ModelProfile,
        mut progress: impl FnMut(f32, String),
    ) -> std::result::Result<(), PrintFailure> {
        if self.transport() == Transport::Ble {
            return Err(PrintFailure {
                uncertain: false,
                message: "BLE vyžaduje JPEG transport".into(),
            });
        }
        if self.transport() == Transport::Usb {
            if profile != ModelProfile::Sp3 {
                return Err(PrintFailure {
                    uncertain: false,
                    message: "USB je ověřeno pouze pro SP-3".into(),
                });
            }
            return self.print_usb(image, progress);
        }
        let mut locked = false;
        let mut committed = false;
        let result = (|| -> Result<()> {
            ensure!(
                profile.printable() && image.len() == profile.rgb_bytes(),
                "Nesprávný model nebo délka RGB dat"
            );
            if profile == ModelProfile::Sp2 {
                let info = self.info()?;
                ensure!(
                    info.profile() == Some(profile) && info.ready(),
                    "SP-2: tiskárna nebo formát se změnil"
                );
                // Preserve the eight preparation queries and pacing in upstream sp2.py.
                let mut s = self.open()?;
                for n in 1u32..=8 {
                    self.ok(&mut s, 0xC4, &n.to_be_bytes())?;
                }
                drop(s);
                thread::sleep(Duration::from_secs(1));
            }
            // Same session across TCP connections.
            progress(0.05, "Rezervace tiskárny".into());
            {
                let mut s = self.open()?;
                self.ok(&mut s, LOCK, &[1, 0, 0, 0])?;
                locked = true;
            }
            let info = self.info()?;
            ensure!(
                info.profile() == Some(profile),
                "Tiskárna se změnila; připravte nový náhled"
            );
            ensure!(
                (1..=10).contains(&info.film),
                "V tiskárně není film nebo hlásí neznámý počet: {}",
                info.film
            );
            ensure!(info.battery_level() > 0, "Baterie je vybitá");
            ensure!(!info.ejecting, "Tiskárna právě vysouvá film");
            if info.cover_open_hint() {
                trace("Status bit 7: možná otevřený kryt (neověřeno)");
            }
            progress(0.16, "Příprava tiskárny".into());
            if profile == ModelProfile::Sp2 {
                thread::sleep(Duration::from_secs(1));
            }
            {
                let mut s = self.open()?;
                self.ok(&mut s, RESET, &[])?;
            }
            if profile == ModelProfile::Sp2 {
                thread::sleep(Duration::from_secs(1));
            }
            {
                let mut s = self.open()?;
                let mut p = vec![16, 0];
                p.extend((image.len() as u32).to_be_bytes());
                p.extend([0; 6]);
                let reply = self.ok(&mut s, PREP, &p)?;
                ensure!(reply.payload.len() >= 4, "Chybí limit velikosti bloku");
                let max = u16::from_be_bytes([reply.payload[2], reply.payload[3]]) as usize;
                let block = if profile == ModelProfile::Sp2 {
                    ensure!(max >= SEGMENT, "SP-2 51 nepotvrdil 60000 B blok");
                    SEGMENT
                } else {
                    transfer_block(max)?
                };
                let blocks = image.len().div_ceil(block);
                trace(format!(
                    "Transfer negotiated max {max} B; using {block} B, {blocks} blocks"
                ));
                for (i, chunk) in image.chunks(block).enumerate() {
                    let mut p = (i as u32).to_be_bytes().to_vec();
                    p.extend(chunk);
                    p.resize(4 + block, 0);
                    let reply = self.ok(&mut s, SEND, &p)?;
                    validate_ack(&reply, i)?;
                    progress(
                        0.23 + 0.52 * (i + 1) as f32 / blocks as f32,
                        format!("Přenos fotografie · {} / {blocks}", i + 1),
                    );
                }
                self.ok(&mut s, TRANSFER_END, &[])?;
            }
            let transfer_end = Instant::now();
            // 53 completes the upload, B0 is the physical print trigger. Never resend B0.
            let estimate = {
                let mut s = self.open()?;
                let start = Instant::now();
                loop {
                    let r = self.cmd(&mut s, VERSION, &[])?;
                    if r.code == 0 && !r.ejecting {
                        break;
                    }
                    ensure!(
                        matches!(r.code, 0 | 163 | 164 | 127),
                        "{}",
                        code_message(r.code)
                    );
                    ensure!(
                        start.elapsed() < Duration::from_secs(30),
                        "Tiskárna zůstává zaneprázdněná"
                    );
                    thread::sleep(Duration::from_secs(1));
                }
                thread::sleep(Duration::from_secs(1).saturating_sub(transfer_end.elapsed()));
                committed = true;
                let r = self.ok(&mut s, PRINT_START, &[])?;
                r.payload
                    .get(..4)
                    .map(|p| u32::from_be_bytes(p.try_into().unwrap()) as f32 / 10.)
                    .unwrap_or(20.)
            };
            let timeout = Duration::from_secs_f32((estimate * 3.).clamp(30., 180.));
            trace(format!(
                "B0 print estimate {estimate:.1}s; timeout {}s",
                timeout.as_secs()
            ));
            progress(0.80, "Tisk zahájen · čekání na vysunutí".into());
            let start = Instant::now();
            while start.elapsed() < timeout {
                thread::sleep(Duration::from_secs(1));
                let mut s = self.open()?;
                let r = self.cmd(&mut s, POLL, &[])?;
                if profile == ModelProfile::Sp3 && r.code == 0 && !r.ejecting {
                    progress(1.0, "Tisk dokončen".into());
                    return Ok(());
                }
                if profile == ModelProfile::Sp2
                    && ((r.code == 0 && !r.ejecting) || matches!(r.code, 0xF3 | 0xF4))
                {
                    let count = self.ok(&mut s, COUNT, &[])?;
                    if print_count(&count)?
                        == info.total.checked_add(1).context("Přetečení počítadla")?
                        && count.film == info.film - 1
                        && !count.ejecting
                    {
                        progress(1.0, "Tisk potvrzen počítadlem a filmem".into());
                        return Ok(());
                    }
                }
                // F4 after the final sheet is not verified: report uncertain rather than falsely confirm.
                ensure!(
                    matches!(r.code, 0 | 163 | 164 | 127)
                        || (profile == ModelProfile::Sp2 && matches!(r.code, 0xF3 | 0xF4)),
                    "{}",
                    code_message(r.code)
                );
                progress(
                    0.80 + 0.18 * (start.elapsed().as_secs_f32() / timeout.as_secs_f32()).min(1.0),
                    "Tisk a vysouvání filmu".into(),
                );
            }
            bail!("Vypršel čas čekání na potvrzení tisku")
        })();
        if locked {
            match self
                .open()
                .and_then(|mut s| self.ok(&mut s, LOCK, &[0, 0, 0, 0]))
            {
                Ok(_) => trace("B3/00 lock released"),
                Err(e) => trace(format!(
                    "B3/00 unlock failed: {e:#}; lock may expire after 60s"
                )),
            };
        }
        result.map_err(|error| PrintFailure {
            uncertain: committed,
            message: if committed {
                format!(
                    "Tisk mohl již začít. Zkontrolujte výtisk, neopakujte automaticky: {error:#}"
                )
            } else {
                format!("Tisk nebyl zahájen: {error:#}")
            },
        })
    }
}
fn print_count(r: &Response) -> Result<u32> {
    let b = r.payload.get(..4).context("C1: neúplné počítadlo")?;
    Ok(u32::from_be_bytes(b.try_into().unwrap()))
}
#[derive(Debug)]
pub struct PrintFailure {
    pub uncertain: bool,
    pub message: String,
}
fn transfer_block(max: usize) -> Result<usize> {
    ensure!(
        max >= IMAGE_BYTES.div_ceil(256),
        "Neplatný limit obrazového bloku: {max}"
    );
    Ok(max.min(SEGMENT))
}
fn validate_ack(reply: &Response, i: usize) -> Result<()> {
    let ack = reply
        .payload
        .get(..4)
        .map(|p| u32::from_be_bytes(p.try_into().unwrap()) as usize);
    ensure!(
        ack == Some(i),
        "Chybí nebo nesouhlasí potvrzení bloku {i}: {ack:?}"
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_flags() {
        let i = Info {
            ble_key: None,
            usb_key: None,
            connection: "test".into(),
            model: "SP-3".into(),
            firmware: "01.02".into(),
            film: 8,
            battery: 5,
            total: 0,
            status_bytes: [0, 0xd8],
            ejecting: false,
            spec: vec![],
        };
        assert_eq!(i.battery_level(), 1);
        assert!(i.charging());
        assert!(i.cover_open_hint());
        assert!(i.ready());
        let mut flat = i.clone();
        flat.battery = 4;
        assert!(!flat.ready());
        flat.battery = 3;
        flat.film = 15;
        assert!(!flat.ready());
    }
    #[test]
    fn captured_preprint_responses() {
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 1, 0, 2, 252,
                    175, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 2, 0, 2, 252,
                    174, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 3, 0, 2, 252,
                    173, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 4, 0, 1, 252,
                    173, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 5, 0, 1, 252,
                    172, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 6, 0, 0, 252,
                    172, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 7, 0, 0, 252,
                    171, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
        assert!(
            Response::parse(
                &[
                    42, 196, 0, 24, 99, 251, 74, 107, 0, 0, 0, 0, 0, 0, 0, 52, 0, 8, 0, 0, 252,
                    170, 13, 10
                ],
                196,
                0x63fb4a6b
            )
            .is_ok()
        );
    }
    #[test]
    fn extend_awake_packet() {
        let p = packet(AUTO_SLEEP, 0x63fb4a6b, 1111, &EXTEND_SLEEP).unwrap();
        assert_eq!(
            p,
            [
                0x24, 0xb8, 0, 0x1c, 0x63, 0xfb, 0x4a, 0x6b, 4, 0x57, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0xfc, 0x98, 13, 10
            ]
        );
    }
    #[test]
    fn extend_awake_loopback() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let t = Target {
            addr: l.local_addr().unwrap(),
            pin: 1111,
            transport: Transport::Wifi,
            usb_key: None,
        };
        let server = thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut b = [0; 28];
            s.read_exact(&mut b).unwrap();
            assert_eq!(&b[..4], &[0x24, 0xb8, 0, 28]);
            assert_eq!(&b[12..24], &EXTEND_SLEEP);
            let mut r = vec![0x2a, 0xb8, 0, 20];
            r.extend(&b[4..8]);
            r.extend([0, 0, 0, 0, 0, 0, 0, 0x38]);
            r.extend(checksum(&r).to_be_bytes());
            r.extend([13, 10]);
            s.write_all(&r).unwrap();
        });
        let r = t.session().extend_awake().unwrap();
        assert_eq!((r.battery, r.film), (3, 8));
        server.join().unwrap();
    }
    #[test]
    fn power_commands_and_config() {
        let p = packet(POWER_OFF, 1, 1111, &[0; 4]).unwrap();
        assert_eq!(&p[..4], &[0x24, 0xb4, 0, 20]);
        assert_eq!(&p[12..16], &[0; 4]);
        let b = [0, 1, 0, 2, 0, 3, 0, 4, 1, 44, 0, 180, 2, 88, 0, 0];
        let c = PowerConfig::parse(&b).unwrap();
        assert_eq!(c.reported, [1, 2, 3, 4]);
        assert_eq!(c.configured, [300, 180, 600, 0]);
        assert!(PowerConfig::parse(&b[..15]).is_err());
    }
    #[test]
    fn negotiated_blocks() {
        assert_eq!(transfer_block(65535).unwrap(), 60000);
        assert_eq!(transfer_block(30000).unwrap(), 30000);
        assert!(transfer_block(0).is_err());
        let r = Response {
            code: 0,
            battery: 3,
            film: 8,
            ejecting: false,
            status_bytes: [0, 0x38],
            payload: 255u32.to_be_bytes().to_vec(),
        };
        assert!(validate_ack(&r, 255).is_ok());
        assert!(validate_ack(&r, 0).is_err());
    }
    #[test]
    fn missing_or_wrong_ack() {
        let mut r = Response {
            code: 0,
            battery: 3,
            film: 8,
            ejecting: false,
            status_bytes: [0, 0x38],
            payload: vec![],
        };
        assert!(validate_ack(&r, 0).is_err());
        r.payload = vec![0, 0, 0, 1];
        assert!(validate_ack(&r, 0).is_err());
        assert!(validate_ack(&r, 1).is_ok());
    }
    #[test]
    fn reference_command() {
        assert_eq!(
            packet(196, 0x63fb4a6b, 1111, &[0, 0, 0, 1]).unwrap(),
            [
                0x24, 0xc4, 0, 0x14, 0x63, 0xfb, 0x4a, 0x6b, 4, 0x57, 0, 0, 0, 0, 0, 1, 0xfc, 0x94,
                13, 10
            ]
        );
    }
    #[test]
    fn reference_response() {
        let b = [
            0x2a, 0xc4, 0, 0x18, 0x63, 0xfb, 0x4a, 0x6b, 0, 0, 0, 0, 0, 0, 0, 0x34, 0, 1, 0, 2,
            0xfc, 0xaf, 13, 10,
        ];
        assert!(Response::parse(&b, 196, 0x63fb4a6c).is_err());
        let r = Response::parse(&b, 196, 0x63fb4a6b).unwrap();
        assert_eq!((r.battery, r.film), (3, 4));
        let mut bad = b;
        bad[15] ^= 1;
        assert!(Response::parse(&bad, 196, 0x63fb4a6b).is_err());
    }
}
#[cfg(test)]
mod transaction_tests {
    use super::*;
    use std::net::TcpListener;
    fn response(cmd: u8, id: &[u8], code: u8, payload: &[u8]) -> Vec<u8> {
        let mut b = vec![42, cmd];
        b.extend(((20 + payload.len()) as u16).to_be_bytes());
        b.extend(id);
        b.extend([0; 4]);
        b.extend([code, 0, 0, 0x3a]);
        b.extend(payload);
        b.extend(checksum(&b).to_be_bytes());
        b.extend([13, 10]);
        b
    }
    #[test]
    fn read_power_and_shutdown_loopback() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = Target {
            addr: listener.local_addr().unwrap(),
            pin: 1111,
            transport: Transport::Wifi,
            usb_key: None,
        };
        let server = thread::spawn(move || {
            for (cmd, body, reply) in [
                (
                    AUTO_SLEEP,
                    vec![0; 12],
                    vec![0, 1, 0, 2, 0, 3, 0, 4, 1, 44, 0, 180, 2, 88, 0, 0],
                ),
                (POWER_OFF, vec![0; 4], vec![]),
            ] {
                let (mut s, _) = listener.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let mut b = vec![0; 16 + body.len()];
                s.read_exact(&mut b).unwrap();
                assert_eq!(b[1], cmd);
                assert_eq!(&b[12..b.len() - 4], body.as_slice());
                s.write_all(&response(cmd, &b[4..8], 0, &reply)).unwrap();
            }
        });
        assert_eq!(
            target.session().power_config().unwrap().configured,
            [300, 180, 600, 0]
        );
        target.session().power_off().unwrap();
        server.join().unwrap();
    }
    #[test]
    fn share_firmware_result_is_read_only() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = Target {
            addr: l.local_addr().unwrap(),
            pin: 1111,
            transport: Transport::Wifi,
            usb_key: None,
        };
        let server = thread::spawn(move || {
            for group in [vec![VERSION, MODEL, SPEC, COUNT], vec![0xc6]] {
                let (mut s, _) = l.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                for cmd in group {
                    let mut b = [0; 16];
                    s.read_exact(&mut b).unwrap();
                    assert_eq!(&b[..4], &[0x24, cmd, 0, 16]);
                    let body = match cmd {
                        VERSION => vec![0, 0, 1, 2, 0, 0, 0, 0],
                        MODEL => b"SP-3".to_vec(),
                        SPEC => vec![3, 32, 3, 32],
                        COUNT => vec![0, 0, 0, 10],
                        0xc6 => vec![0, 1, 2, 3, 0x12, 0x34],
                        _ => unreachable!(),
                    };
                    s.write_all(&response(cmd, &b[4..8], 0, &body)).unwrap();
                }
            }
        });
        let r = target.session().probe(Probe::FirmwareResult, |_| {});
        assert_eq!(r.rows.len(), 1);
        assert!(r.rows[0].passed);
        assert!(r.rows[0].detail.contains("ProgramNo=4660"));
        server.join().unwrap();
    }
    #[test]
    fn read_only_capability_probe() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = Target {
            addr: l.local_addr().unwrap(),
            pin: 1111,
            transport: Transport::Wifi,
            usb_key: None,
        };
        let server = thread::spawn(move || {
            for n in 0u32..=8 {
                let (mut s, _) = l.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut head = [0; 4];
                s.read_exact(&mut head).unwrap();
                let len = u16::from_be_bytes([head[2], head[3]]) as usize;
                let mut b = vec![0; len];
                b[..4].copy_from_slice(&head);
                s.read_exact(&mut b[4..]).unwrap();
                let cmd = if n == 0 { SPEC } else { 0xC4 };
                assert_eq!(b[1], cmd);
                let body = if n == 0 {
                    assert_eq!(len, 16);
                    vec![3, 32, 3, 32]
                } else {
                    assert_eq!(&b[12..16], &n.to_be_bytes());
                    vec![0, n as u8, 0, 2]
                };
                s.write_all(&response(cmd, &b[4..8], 0, &body)).unwrap();
            }
        });
        let r = target.session().probe(Probe::Capabilities, |_| {});
        assert_eq!(r.rows.len(), 10);
        assert!(r.rows.iter().all(|r| r.passed));
        server.join().unwrap();
    }
    #[test]
    fn probe_stops_on_pin_rejection() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = Target {
            addr: l.local_addr().unwrap(),
            pin: 1111,
            transport: Transport::Wifi,
            usb_key: None,
        };
        let server = thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut b = [0; 16];
            s.read_exact(&mut b).unwrap();
            assert_eq!(b[1], VERSION);
            s.write_all(&response(VERSION, &b[4..8], 0xF7, &[]))
                .unwrap();
        });
        let r = target.session().probe(Probe::Status, |_| {});
        assert_eq!(r.rows.len(), 2);
        assert!(!r.rows[1].passed);
        server.join().unwrap();
    }
    #[test]
    fn complete_sp3_transaction_on_loopback() {
        simulate_transaction(60000, ModelProfile::Sp3);
    }
    #[test]
    fn smaller_blocks_on_loopback() {
        simulate_transaction(31000, ModelProfile::Sp3);
    }
    #[test]
    fn sp2_experimental_loopback() {
        simulate_transaction(60000, ModelProfile::Sp2);
    }
    fn simulate_transaction(block: usize, profile: ModelProfile) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let target = Target {
            addr: listener.local_addr().unwrap(),
            pin: 1111,
            transport: Transport::Wifi,
            usb_key: None,
        };
        let server = thread::spawn(move || {
            let mut groups = if profile == ModelProfile::Sp2 {
                vec![
                    vec![VERSION, MODEL, SPEC, COUNT],
                    vec![0xC4; 8],
                    vec![LOCK],
                    vec![VERSION, MODEL, SPEC, COUNT],
                    vec![RESET],
                ]
            } else {
                vec![vec![LOCK], vec![VERSION, MODEL, SPEC, COUNT], vec![RESET]]
            };
            let bytes = profile.rgb_bytes();
            let blocks = bytes.div_ceil(block);
            let mut image = vec![PREP];
            image.extend(std::iter::repeat_n(SEND, blocks));
            image.push(TRANSFER_END);
            groups.push(image);
            groups.push(vec![VERSION, PRINT_START]);
            groups.push(vec![POLL]);
            groups.push(if profile == ModelProfile::Sp2 {
                vec![POLL, COUNT]
            } else {
                vec![POLL]
            });
            groups.push(vec![LOCK]);
            let mut segment = 0u32;
            let mut polls = 0;
            let mut session = None;
            for group in groups {
                let (mut s, _) = listener.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
                for expected in group {
                    let mut head = [0; 4];
                    s.read_exact(&mut head).unwrap();
                    let len = u16::from_be_bytes([head[2], head[3]]) as usize;
                    let mut b = vec![0; len];
                    b[..4].copy_from_slice(&head);
                    s.read_exact(&mut b[4..]).unwrap();
                    assert_eq!(b[0], 36);
                    assert_eq!(b[1], expected);
                    assert_eq!(&b[8..10], &1111u16.to_be_bytes());
                    let id = u32::from_be_bytes(b[4..8].try_into().unwrap());
                    if let Some(old) = session {
                        assert_eq!(old, id);
                    } else {
                        session = Some(id);
                    }
                    assert_eq!(
                        checksum(&b[..len - 4]),
                        u16::from_be_bytes(b[len - 4..len - 2].try_into().unwrap())
                    );
                    if expected == LOCK {
                        assert_eq!(b[12], if segment == 0 { 1 } else { 0 });
                    }
                    let mut code = 0;
                    let payload = match expected {
                        VERSION => vec![0, 0, 1, 19, 0, 0, 0, 0],
                        MODEL => {
                            if profile == ModelProfile::Sp2 {
                                b"SP-2".to_vec()
                            } else {
                                b"SP-3".to_vec()
                            }
                        }
                        SPEC => {
                            let (w, h) = profile.dimensions();
                            [(w as u16).to_be_bytes(), (h as u16).to_be_bytes()].concat()
                        }
                        COUNT => {
                            if polls > 0 {
                                22u32.to_be_bytes().to_vec()
                            } else {
                                21u32.to_be_bytes().to_vec()
                            }
                        }
                        PREP => {
                            assert_eq!(b[12], 16);
                            assert_eq!(
                                u32::from_be_bytes(b[14..18].try_into().unwrap()) as usize,
                                bytes
                            );
                            {
                                let mut p = vec![0, 0];
                                p.extend((block as u16).to_be_bytes());
                                p
                            }
                        }
                        SEND => {
                            assert_eq!(len, 20 + block);
                            assert_eq!(u32::from_be_bytes(b[12..16].try_into().unwrap()), segment);
                            let valid = bytes.saturating_sub(segment as usize * block).min(block);
                            assert!(b[16..16 + valid].iter().all(|v| *v == 0x7f));
                            assert!(b[16 + valid..len - 4].iter().all(|v| *v == 0));
                            let p = segment.to_be_bytes().to_vec();
                            segment += 1;
                            p
                        }
                        PRINT_START => 140u32.to_be_bytes().to_vec(),
                        POLL => {
                            if polls == 0 {
                                code = 127;
                            }
                            polls += 1;
                            vec![]
                        }
                        _ => vec![],
                    };
                    let mut r = response(expected, &b[4..8], code, &payload);
                    if profile == ModelProfile::Sp2 && polls >= 2 && expected == COUNT {
                        r[15] = (r[15] & 0xf0) | 9;
                        let e = r.len() - 4;
                        let c = checksum(&r[..e]);
                        r[e..e + 2].copy_from_slice(&c.to_be_bytes());
                    }
                    s.write_all(&r[..2]).unwrap();
                    s.write_all(&r[2..]).unwrap();
                }
            }
            assert_eq!(segment as usize, blocks);
        });
        let mut last = 0.;
        target
            .session()
            .print(&vec![0x7f; profile.rgb_bytes()], profile, |p, _| {
                assert!(p >= last);
                last = p;
            })
            .unwrap();
        assert_eq!(last, 1.);
        server.join().unwrap();
    }
}

#[cfg(test)]
mod usb_tests {
    use super::*;
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};
    #[test]
    fn capture_control_frames() {
        let frames: &[(&[u8], &[u8])] = &[
            (
                &[
                    0x24, 0xbe, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x03, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xbe, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0xfe, 0x84, 0x0d, 0x0a,
                ],
            ), // BE
            (
                &[
                    0x24, 0xc2, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xfe,
                    0xff, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xc2, 0x00, 0x18, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0x53, 0x50, 0x2d, 0x33, 0xfd, 0x79, 0x0d, 0x0a,
                ],
            ), // C2
            (
                &[
                    0x24, 0xc1, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x00, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xc1, 0x00, 0x24, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0x00, 0x00, 0x00, 0x0f, 0x01, 0x04, 0xcf, 0x78, 0x00, 0x61,
                    0x02, 0x61, 0x00, 0x1e, 0x00, 0x00, 0xfc, 0x34, 0x0d, 0x0a,
                ],
            ), // C1-before
            (
                &[
                    0x24, 0x4f, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x72, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0x4f, 0x00, 0x30, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0x03, 0x20, 0x03, 0x20, 0x01, 0x00, 0x00, 0x0a, 0x00, 0x00,
                    0x00, 0x00, 0x06, 0x40, 0x12, 0x00, 0x00, 0x02, 0x59, 0xe0, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x00, 0x00, 0x00, 0xfc, 0xf3, 0x0d, 0x0a,
                ],
            ), // 4F
            (
                &[
                    0x24, 0xb3, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x01,
                    0x00, 0x00, 0x00, 0xff, 0x09, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xb3, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0xfe, 0x8f, 0x0d, 0x0a,
                ],
            ), // B3-lock
            (
                &[
                    0x24, 0x50, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x71, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0x50, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0xfe, 0xf2, 0x0d, 0x0a,
                ],
            ), // 50-reset
            (
                &[
                    0x24, 0x51, 0x00, 0x1c, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x10,
                    0x00, 0x00, 0x1d, 0x4c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xfe, 0xeb,
                    0x0d, 0x0a,
                ],
                &[
                    0x2a, 0x51, 0x00, 0x18, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0x00, 0x00, 0x06, 0x40, 0xfe, 0xa7, 0x0d, 0x0a,
                ],
            ), // 51-prep
            (
                &[
                    0x24, 0x53, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x6e, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0x53, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0xfe, 0xef, 0x0d, 0x0a,
                ],
            ), // 53-end
            (
                &[
                    0x24, 0xb0, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x11, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xb0, 0x00, 0x18, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x75, 0x00, 0x00, 0x00, 0x78, 0xfe, 0x16, 0x0d, 0x0a,
                ],
            ), // B0-print-once
            (
                &[
                    0x24, 0xc3, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xfe,
                    0xfe, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xc3, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xf3,
                    0x00, 0x00, 0x74, 0xfd, 0x8d, 0x0d, 0x0a,
                ],
            ), // print-poll-12
            (
                &[
                    0x24, 0xc1, 0x00, 0x10, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0xff,
                    0x00, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xc1, 0x00, 0x24, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x74, 0x00, 0x00, 0x00, 0x10, 0x01, 0x05, 0xcf, 0x80, 0x00, 0x61,
                    0x02, 0x61, 0x00, 0x1e, 0x00, 0x00, 0xfc, 0x2b, 0x0d, 0x0a,
                ],
            ), // count-poll-12
            (
                &[
                    0x24, 0xb3, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x00, 0xff, 0x0a, 0x0d, 0x0a,
                ],
                &[
                    0x2a, 0xb3, 0x00, 0x14, 0x01, 0x02, 0x03, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
                    0x00, 0x00, 0x74, 0xfe, 0x90, 0x0d, 0x0a,
                ],
            ), // B3-unlock
        ];
        for (tx, rx) in frames {
            assert_eq!(
                packet(tx[1], 0x01020304, 0, &tx[12..tx.len() - 4])
                    .unwrap()
                    .as_slice(),
                *tx
            );
            assert!(Response::parse(rx, tx[1], 0x01020304).is_ok());
        }
    }
    #[derive(Default)]
    struct State {
        commands: Vec<u8>,
        blocks: u32,
        printed: bool,
        bad_ack: bool,
        lost_b0: bool,
        lost_c6: bool,
    }
    struct Fake {
        state: Rc<RefCell<State>>,
        rx: VecDeque<u8>,
    }
    impl Read for Fake {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.rx.is_empty() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "mock timeout",
                ));
            }
            let n = out.len().min(self.rx.len());
            for v in &mut out[..n] {
                *v = self.rx.pop_front().unwrap();
            }
            Ok(n)
        }
    }
    impl Write for Fake {
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            let mut st = self.state.borrow_mut();
            let cmd = b[1];
            st.commands.push(cmd);
            assert!(self.rx.is_empty());
            assert_eq!(
                b,
                packet(
                    cmd,
                    u32::from_be_bytes(b[4..8].try_into().unwrap()),
                    0,
                    &b[12..b.len() - 4]
                )
                .unwrap()
                .as_slice()
            );
            let mut code = 0;
            let payload = match cmd {
                USB_INIT => vec![],
                MODEL => b"SP-3".to_vec(),
                VERSION => vec![1, 0, 1, 2, 0, 1, 0, 0],
                0xc6 => {
                    assert_eq!(b.len(), 16);
                    if st.lost_c6 {
                        return Ok(b.len());
                    }
                    vec![0, 1, 0, 0, 0x12, 0x34]
                }
                COUNT => (if st.printed { 16u32 } else { 15 }).to_be_bytes().to_vec(),
                SPEC => {
                    let mut p = vec![0; 28];
                    p[..4].copy_from_slice(&[3, 32, 3, 32]);
                    p[12..14].copy_from_slice(&1600u16.to_be_bytes());
                    p
                }
                PREP => {
                    assert_eq!(&b[12..24], &[16, 0, 0, 29, 76, 0, 0, 0, 0, 0, 0, 0]);
                    vec![0, 0, 6, 64]
                }
                SEND => {
                    assert_eq!(b.len(), 1620);
                    assert_eq!(&b[12..16], &st.blocks.to_be_bytes());
                    assert!(b[16..1616].iter().all(|v| *v == 0x7f));
                    let n = if st.bad_ack && st.blocks == 256 {
                        255
                    } else {
                        st.blocks
                    };
                    st.blocks += 1;
                    n.to_be_bytes().to_vec()
                }
                TRANSFER_END => {
                    assert_eq!(st.blocks, 1200);
                    vec![]
                }
                PRINT_START => {
                    assert_eq!(st.blocks, 1200);
                    assert!(!st.printed);
                    st.printed = true;
                    if st.lost_b0 {
                        return Ok(b.len());
                    }
                    120u32.to_be_bytes().to_vec()
                }
                POLL => {
                    assert!(st.printed);
                    code = 0xF3;
                    vec![]
                }
                LOCK | RESET => vec![],
                _ => panic!("unexpected command {cmd:02x}"),
            };
            let mut r = vec![0x2a, cmd];
            r.extend(((20 + payload.len()) as u16).to_be_bytes());
            r.extend(&b[4..8]);
            r.extend([0; 4]);
            r.extend([code, 0, 0, if st.printed { 0x74 } else { 0x75 }]);
            r.extend(payload);
            r.extend(checksum(&r).to_be_bytes());
            r.extend([13, 10]);
            self.rx.extend(r);
            Ok(b.len())
        }
    }
    fn scenario(bad_ack: bool, lost_b0: bool) {
        let t = Target {
            addr: DEFAULT_ADDRESS.parse().unwrap(),
            pin: 1111,
            transport: Transport::Usb,
            usb_key: None,
        };
        let s = t.session();
        let state = Rc::new(RefCell::new(State {
            bad_ack,
            lost_b0,
            ..Default::default()
        }));
        let port: Serial = Rc::new(RefCell::new(Box::new(Fake {
            state: state.clone(),
            rx: VecDeque::new(),
        })));
        let mut wire = Wire::Usb(port.clone());
        assert!(s.ok(&mut wire, USB_INIT, &[]).is_ok());
        *s.usb.borrow_mut() = Some(port);
        let mut last = 0.;
        let result = s.print(&vec![0x7f; IMAGE_BYTES], ModelProfile::Sp3, |p, _| {
            assert!(p >= last);
            last = p;
        });
        let st = state.borrow();
        let b0 = st.commands.iter().filter(|&&c| c == PRINT_START).count();
        if bad_ack {
            assert_eq!(st.blocks, 257);
            assert_eq!(b0, 0);
            assert!(!result.unwrap_err().uncertain);
            assert_eq!(*st.commands.last().unwrap(), LOCK);
        } else if lost_b0 {
            assert_eq!(st.blocks, 1200);
            assert_eq!(b0, 1);
            assert!(result.unwrap_err().uncertain);
            assert_eq!(*st.commands.last().unwrap(), PRINT_START);
        } else {
            assert!(result.is_ok());
            assert_eq!(last, 1.);
            assert_eq!(st.blocks, 1200);
            assert_eq!(b0, 1);
            assert_eq!(*st.commands.last().unwrap(), LOCK);
        }
    }
    #[test]
    fn usb_firmware_result_only_reads() {
        for lost_c6 in [false, true] {
            let t = Target {
                addr: DEFAULT_ADDRESS.parse().unwrap(),
                pin: 1111,
                transport: Transport::Usb,
                usb_key: None,
            };
            let s = t.session();
            let state = Rc::new(RefCell::new(State {
                lost_c6,
                ..Default::default()
            }));
            let port: Serial = Rc::new(RefCell::new(Box::new(Fake {
                state: state.clone(),
                rx: VecDeque::new(),
            })));
            *s.usb.borrow_mut() = Some(port);
            let r = s.probe(Probe::FirmwareResult, |_| {});
            assert_eq!(r.rows[0].passed, !lost_c6);
            if !lost_c6 {
                assert!(r.rows[0].detail.contains("ProgramNo=4660"));
            }
            assert_eq!(
                state.borrow().commands,
                vec![VERSION, MODEL, SPEC, COUNT, 0xc6]
            );
        }
    }
    #[cfg(windows)]
    #[test]
    fn usb_preflight_cannot_authorize_programming() {
        let t = Target {
            addr: DEFAULT_ADDRESS.parse().unwrap(),
            pin: 1111,
            transport: Transport::Usb,
            usb_key: None,
        };
        let s = t.session();
        let state = Rc::new(RefCell::new(State::default()));
        let port: Serial = Rc::new(RefCell::new(Box::new(Fake {
            state: state.clone(),
            rx: VecDeque::new(),
        })));
        *s.usb.borrow_mut() = Some(port);
        *s.port_name.borrow_mut() = Some("COM5".into());
        let plan = s.share_preflight().unwrap();
        assert_eq!(plan.model, "SP-3");
        assert_eq!(plan.hardware, 1);
        assert_eq!(plan.baseline.program_no, 4660);
        assert!(plan.check().is_err());
        assert!(s.share_flash(&plan, |_, _| {}).is_err());
        assert_eq!(
            state.borrow().commands,
            vec![VERSION, MODEL, SPEC, COUNT, 0xc6]
        );
    }
    #[test]
    fn usb_full_print_and_f3() {
        scenario(false, false);
    }
    #[test]
    fn usb_wrong_ack_stops_before_print() {
        scenario(true, false);
    }
    #[test]
    fn usb_lost_b0_is_never_replayed() {
        scenario(false, true);
    }
}

#[cfg(test)]
mod official_link_status_tests {
    use super::*;
    #[test]
    fn status_blocks_link_not_share() {
        let mut i = Info {
            ble_key: None,
            usb_key: None,
            connection: "Bluetooth · test".into(),
            model: "Mini Link 1/2".into(),
            firmware: "0100".into(),
            film: 5,
            battery: 3,
            total: 0,
            status_bytes: [0, 0],
            ejecting: false,
            spec: vec![],
        };
        assert!(i.ready());
        for status in [1, 2, 4, 7] {
            i.status_bytes[1] = status;
            assert!(!i.ready());
        }
        i.connection = "USB".into();
        i.model = "SP-3".into();
        assert!(i.ready());
    }
}
