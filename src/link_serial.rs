//! Explicit Link serial diagnostics and staged synthetic transfers. No physical print or firmware commands.
use crate::{
    ble::{extract, frame},
    protocol::trace,
};
use anyhow::{Context, Result, bail, ensure};
use serialport::{SerialPort, SerialPortType};
use std::{
    io::{ErrorKind, Read, Write},
    time::{Duration, Instant},
};
#[derive(Clone, Debug)]
pub struct Candidate {
    pub port: String,
    pub kind: &'static str,
}
impl Candidate {
    pub fn service_model(&self) -> Option<&'static str> {
        if self.kind.starts_with("USB Link 04CB:5019") {
            Some("SP-4")
        } else if self.kind.starts_with("USB Link 04CB:501C") {
            Some("FI023")
        } else if self.kind.starts_with("USB Link 04CB:0309") {
            Some("FI033")
        } else {
            None
        }
    }
    pub fn allows_service_transfer(&self) -> bool {
        matches!(self.service_model(), Some("SP-4" | "FI023"))
    }
    pub fn allows_transfer_test(&self) -> bool {
        self.allows_service_transfer() || self.allows_link_transfer()
    }
    pub fn allows_link_transfer(&self) -> bool {
        self.kind.starts_with("Bluetooth Classic")
    }
    pub fn probe_label(&self) -> &'static str {
        if self.service_model().is_some() {
            "Ověřit USB BE"
        } else if self.allows_link_transfer() {
            "Ověřit Link COM"
        } else {
            "USB inventář"
        }
    }
}

pub fn discover() -> Result<Vec<Candidate>> {
    let mut list = serialport::available_ports()?
        .into_iter()
        .filter_map(|p| {
            let kind = match p.port_type {
                SerialPortType::UsbPort(i) if i.vid == 0x04cb => match i.pid {
                    0x5019 => "USB Link 04CB:5019 (BOD)",
                    0x501c => "USB Link 04CB:501C (BO23)",
                    0x0309 => "USB Link 04CB:0309 (Mini Link 3, STM/RX)",
                    0x501b => "USB Link 04CB:501B (Link WIDE, pasivní inventář)",
                    0x0318 => "USB Link 04CB:0318 (Mini Link+, pasivní inventář)",
                    _ => return None,
                },
                SerialPortType::BluetoothPort => "Bluetooth Classic COM (ruční výběr)",
                _ => return None,
            };
            Some(Candidate {
                port: p.port_name,
                kind,
            })
        })
        .collect::<Vec<_>>();
    list.sort_by(|a, b| a.port.cmp(&b.port));
    Ok(list)
}
fn exchange(port: &mut dyn SerialPort, buf: &mut Vec<u8>, op: u16, data: &[u8]) -> Result<Vec<u8>> {
    // Explicit allowlist: this module cannot commit a print or write firmware.
    ensure!(
        matches!(op, 1 | 2 | 0x1000 | 0x1001 | 0x1002 | 0x1003)
            || (op == 0x3010 && data.len() == 1 && data[0] <= 1)
            || (op == 0x0102
                && data.len() == 12
                && data[0] <= 2
                && data[1..].iter().all(|b| *b == 0)),
        "Link COM: nepovolený příkaz"
    );
    let packet = frame(op, data)?;
    port.write_all(&packet)?;
    port.flush()?;
    trace(format!("Link COM TX {op:04X} | {} B", packet.len()));
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut chunk = [0u8; 1024];
    while Instant::now() < deadline {
        while let Some((code, p)) = extract(buf)? {
            if code != op {
                continue;
            }
            if matches!(op, 1 | 2 | 0x3010) && p.first() == Some(&0) && p.get(1) != data.first() {
                continue;
            }
            if op == 0x1001 && !crate::ble::data_ack_matches(&p, &data[..4]) {
                trace("Link COM: stale indexed ACK");
                continue;
            }
            trace(format!(
                "Link COM RX {op:04X} | {} B | {:02X?}",
                p.len(),
                &p[..p.len().min(24)]
            ));
            return Ok(p);
        }
        match port.read(&mut chunk) {
            Ok(n) => {
                ensure!(buf.len() + n <= 16384, "Link COM receive overflow");
                buf.extend_from_slice(&chunk[..n]);
            }
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {}
            Err(e) => return Err(e.into()),
        }
    }
    bail!("Link COM {op:04X}: timeout")
}
fn query(port: &mut dyn SerialPort, buf: &mut Vec<u8>, op: u16, selector: u8) -> Result<Vec<u8>> {
    let p = exchange(port, buf, op, &[selector])?;
    ensure!(
        p.len() >= 2 && p[0] == 0 && p[1] == selector,
        "Link COM {op:04X}/{selector:02X}: odmítnuto {p:02X?}"
    );
    Ok(p[2..].to_vec())
}
fn ack(
    port: &mut dyn SerialPort,
    buf: &mut Vec<u8>,
    op: u16,
    data: &[u8],
    success: u8,
) -> Result<()> {
    let p = exchange(port, buf, op, data)?;
    ensure!(
        p.first().is_some_and(|c| *c == 0 || *c == success),
        "Link COM {op:04X}: odmítnuto {p:02X?} ({})",
        p.first()
            .map_or("prázdná odpověď", |c| crate::ble::result_message(*c))
    );
    Ok(())
}
fn text_field(b: &[u8]) -> Result<String> {
    ensure!(
        !b.is_empty() && b.len() == 1 + b[0] as usize,
        "Link COM: neplatná délka textu"
    );
    Ok(std::str::from_utf8(&b[1..])?
        .trim_matches(|c: char| c.is_ascii_whitespace() || c == '\0')
        .into())
}
fn selected(name: &str) -> Result<Candidate> {
    discover()?
        .into_iter()
        .find(|c| c.port.eq_ignore_ascii_case(name))
        .context("Port už není dostupný nebo nepatří mezi vybrané Link/Bluetooth porty")
}
fn open_selected(item: Candidate) -> Result<(Candidate, Box<dyn SerialPort>)> {
    let mut port = serialport::new(&item.port, 115200)
        .timeout(Duration::from_millis(100))
        .open()?;
    if item.kind.starts_with("USB") {
        port.write_data_terminal_ready(true)?;
        port.write_request_to_send(true)?;
    }
    Ok((item, port))
}
const SERVICE_SESSION: u32 = 0x01020304;
const SERVICE_BLOCK: usize = 1200;
const SERVICE_IMAGE_BYTES: usize = 600 * 800 * 3;
const SERVICE_TEST_BLOCKS: usize = 257;
fn service_read<T: Read + ?Sized>(
    port: &mut T,
    out: &mut [u8],
    deadline: Instant,
    received: &mut Vec<u8>,
) -> Result<()> {
    let mut offset = 0;
    while offset < out.len() {
        ensure!(Instant::now() < deadline, "USB service: timeout");
        match port.read(&mut out[offset..]) {
            Ok(0) => std::thread::sleep(Duration::from_millis(2)),
            Ok(n) => {
                received.extend_from_slice(&out[offset..offset + n]);
                offset += n;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
// Explicit shape allowlist. Even the staged diagnostic cannot emit B0 or write firmware.
fn service_allowed(op: u8, data: &[u8], staged: bool) -> bool {
    if matches!(op, 0xBE | 0xC2 | 0xC0 | 0xC1 | 0x4F) && data.is_empty() {
        return true;
    }
    if !staged {
        return false;
    }
    match op {
        0xB3 => data == [1, 0, 0, 0] || data == [0, 0, 0, 0],
        0x50 => data.is_empty(),
        0x51 => data == service_prep().as_slice(),
        0x52 => {
            data.len() == 4 + SERVICE_BLOCK
                && u32::from_be_bytes(data[..4].try_into().unwrap()) < SERVICE_TEST_BLOCKS as u32
        }
        _ => false,
    }
}
fn service_prep() -> Vec<u8> {
    let mut p = vec![16, 0];
    p.extend((SERVICE_IMAGE_BYTES as u32).to_be_bytes());
    p.extend([0; 6]);
    p
}
fn service_exchange_payload<T: Read + Write + ?Sized>(
    port: &mut T,
    op: u8,
    data: &[u8],
    staged: bool,
    lines: &mut Vec<String>,
) -> Result<crate::protocol::Response> {
    ensure!(
        service_allowed(op, data, staged),
        "USB service: nepovolený příkaz/payload"
    );
    let tx = crate::protocol::packet(op, SERVICE_SESSION, 0, data)?;
    if op == 0x52 {
        lines.push(format!(
            "TX 52: blok {}, {} B, checksum {:02X?}",
            u32::from_be_bytes(data[..4].try_into().unwrap()),
            tx.len(),
            &tx[tx.len() - 4..tx.len() - 2]
        ));
    } else {
        lines.push(format!("TX {op:02X}: {tx:02X?}"));
    }
    let start = Instant::now();
    let deadline = start + Duration::from_millis(1800);
    port.write_all(&tx)?;
    port.flush()?;
    let mut h = [0u8; 4];
    let mut received = Vec::new();
    let result = (|| -> Result<crate::protocol::Response> {
        service_read(port, &mut h, deadline, &mut received)?;
        ensure!(h[0] == 0x2A && h[1] == op, "Neočekávaná hlavička {h:02X?}");
        let len = u16::from_be_bytes([h[2], h[3]]) as usize;
        ensure!(
            (20..=512).contains(&len),
            "Neočekávaná délka odpovědi {len}"
        );
        let mut tail = vec![0; len - 4];
        service_read(port, &mut tail, deadline, &mut received)?;
        let r = crate::protocol::Response::parse(&received, op, SERVICE_SESSION)?;
        ensure!(r.code == 0, "USB service {op:02X}: kód {:02X}", r.code);
        Ok(r)
    })();
    lines.push(format!(
        "RX {op:02X} ({} ms, {} B): {received:02X?}",
        start.elapsed().as_millis(),
        received.len()
    ));
    result
}
fn service_exchange<T: Read + Write + ?Sized>(
    port: &mut T,
    op: u8,
    lines: &mut Vec<String>,
) -> Result<crate::protocol::Response> {
    service_exchange_payload(port, op, &[], false, lines)
}
#[derive(Debug)]
struct ServiceSpec {
    width: u16,
    height: u16,
    levels: u16,
    channels: u16,
    extra: u32,
    block: u16,
}
impl ServiceSpec {
    fn parse(p: &[u8]) -> Result<Self> {
        ensure!(p.len() >= 14, "4F: neúplný payload ({} B)", p.len());
        let w = |i: usize| u16::from_be_bytes([p[i], p[i + 1]]);
        Ok(Self {
            width: w(0),
            height: w(2),
            levels: w(4),
            channels: w(6),
            extra: u32::from_be_bytes(p[8..12].try_into().unwrap()),
            block: w(12),
        })
    }
    fn permits_test(&self) -> bool {
        self.width == 600
            && self.height == 800
            && self.levels == 256
            && self.channels == 3
            && self.extra == 0
            && self.block == SERVICE_BLOCK as u16
    }
}
struct ServiceFacts {
    count: crate::protocol::Response,
    spec: ServiceSpec,
}
fn service_probe<T: Read + Write + ?Sized>(
    port: &mut T,
    expected: &str,
    lines: &mut Vec<String>,
) -> Result<ServiceFacts> {
    let be = service_exchange(port, 0xBE, lines)?;
    ensure!(be.payload.is_empty(), "BE: neočekávaný payload");
    let id = service_exchange(port, 0xC2, lines)?;
    let model = std::str::from_utf8(&id.payload)?
        .trim_matches(|c: char| c == '\0' || c.is_ascii_whitespace());
    lines.push(format!("Model C2: {model}"));
    ensure!(
        model.eq_ignore_ascii_case(expected),
        "Model nesouhlasí s očekávaným {expected}"
    );
    let fw = service_exchange(port, 0xC0, lines)?;
    lines.push(format!("Firmware C0: {:02X?}", fw.payload));
    let count = service_exchange(port, 0xC1, lines)?;
    lines.push(format!(
        "Počítadlo C1: {:02X?}; stav {:02X?}",
        count.payload, count.status_bytes
    ));
    let r = service_exchange(port, 0x4F, lines)?;
    let spec = ServiceSpec::parse(&r.payload)?;
    lines.push(format!(
        "4F: {} × {}, úrovně {}, kanály {}, extra {}, blok {} B (interpretace dle firmwaru)",
        spec.width, spec.height, spec.levels, spec.channels, spec.extra, spec.block
    ));
    if !spec.permits_test() {
        lines.push(
            "4F neodpovídá očekávanému RGB profilu 600 × 800 / 1200 B; přenos zakázán.".into(),
        );
    }
    Ok(ServiceFacts { count, spec })
}
fn service_ready(r: &crate::protocol::Response) -> bool {
    r.payload.len() == 4 && (1..=10).contains(&r.film) && r.battery & 3 != 0 && !r.ejecting
}
fn service_transfer<T: Read + Write + ?Sized>(
    port: &mut T,
    expected: &str,
    lines: &mut Vec<String>,
    mut progress: impl FnMut(f32, String),
) -> Result<()> {
    ensure!(
        matches!(expected, "SP-4" | "FI023"),
        "Model nemá povolený ani experimentální RGB test"
    );
    let facts = service_probe(port, expected, lines)?;
    ensure!(
        facts.spec.permits_test(),
        "4F nepotvrdil přesný testovací profil"
    );
    ensure!(
        service_ready(&facts.count),
        "C1 nepotvrdil připravenost, film, baterii nebo čtyřbajtové počítadlo"
    );
    let mut command = |op, data: &[u8]| service_exchange_payload(port, op, data, true, lines);
    command(0xB3, &[1, 0, 0, 0])?;
    let locked = command(0xC1, &[])?;
    if !service_ready(&locked)
        || locked.payload != facts.count.payload
        || locked.film != facts.count.film
    {
        // A valid reply was received, so releasing an acquired reservation is safe here.
        command(0xB3, &[0; 4])?;
        bail!("Stav se při rezervaci změnil; buffer nebyl upraven");
    }
    command(0x50, &[])?;
    let prep = command(0x51, &service_prep())?;
    ensure!(
        prep.payload.get(2..4) == Some((SERVICE_BLOCK as u16).to_be_bytes().as_slice()),
        "51 nepotvrdil blok 1200 B"
    );
    let start = Instant::now();
    let mut body = vec![0u8; 4 + SERVICE_BLOCK];
    for i in 0..SERVICE_TEST_BLOCKS {
        ensure!(
            start.elapsed() < Duration::from_secs(20),
            "Rozpočet 20 s pro RGB bloky vypršel"
        );
        let index = (i as u32).to_be_bytes();
        body[..4].copy_from_slice(&index);
        // Synthetic RGB, no personal image, orientation not tested. No finish/print command.
        for (j, pixel) in body[4..].chunks_exact_mut(3).enumerate() {
            pixel.copy_from_slice(&[(i % 256) as u8, (j % 256) as u8, 96]);
        }
        let ack = command(0x52, &body)?;
        ensure!(
            ack.payload.as_slice() == index.as_slice(),
            "52: chybné 32bitové potvrzení bloku {i}"
        );
        if i % 10 == 0 || i + 1 == SERVICE_TEST_BLOCKS {
            progress(
                (i + 1) as f32 / SERVICE_TEST_BLOCKS as f32 * 0.9,
                format!("USB RGB · blok {} / {SERVICE_TEST_BLOCKS}", i + 1),
            );
        }
    }
    command(0x50, &[])?;
    command(0xB3, &[0; 4])?;
    let after = command(0xC1, &[])?;
    ensure!(
        after.payload == facts.count.payload && after.film == facts.count.film,
        "Po testu se změnilo počítadlo nebo film"
    );
    progress(1., "USB RGB · test potvrzen".into());
    Ok(())
}
pub fn inspect(name: &str) -> Result<String> {
    let item = selected(name)?;
    if let Some(expected) = item.service_model() {
        let mut lines = vec![
            format!("{} · {}", item.port, item.kind),
            "Experimentální servisní USB 24 / BE; žádný obraz ani tisk. PIN 0000, relace 01020304."
                .into(),
        ];
        let (_, mut port) = open_selected(item)?;
        match service_probe(&mut *port, expected, &mut lines) {
            Ok(_) => lines.push("Všechny čtecí dotazy prošly; fyzický tisk není ověřen.".into()),
            Err(e) => lines.push(format!(
                "STOP: {e:#}; žádné další dotazy ani automatický retry."
            )),
        };
        drop(port);
        lines.push(
            "Port uzavřen. BE může změnit dočasný režim; po testu tiskárnu vypněte a zapněte."
                .into(),
        );
        return Ok(lines.join("\n"));
    }
    if !item.allows_link_transfer() {
        return Ok(format!(
            "{} · {}\nPouze pasivní inventář. USB parser této varianty není ověřen; port nebyl otevřen.",
            item.port, item.kind
        ));
    }
    let (item, mut port) = open_selected(item)?;
    let mut buf = Vec::new();
    // Manufacturer must match before issuing any further command. User selects paired INSTAX only.
    let manufacturer = text_field(&query(&mut *port, &mut buf, 1, 0)?)?;
    ensure!(
        manufacturer.eq_ignore_ascii_case("FUJIFILM"),
        "Zařízení se neidentifikovalo jako FUJIFILM"
    );
    let model = text_field(&query(&mut *port, &mut buf, 1, 1)?)?;
    let mut lines = vec![
        format!("{} · {}", item.port, item.kind),
        format!("Výrobce: {manufacturer}"),
        format!("Model (interní): {model}"),
    ];
    let mut clean = true;
    for (op, selector, label) in [
        (1, 5, "Firmware"),
        (2, 0, "Image support"),
        (2, 1, "Baterie"),
        (2, 2, "Film"),
        (2, 3, "Počítadlo"),
    ] {
        match query(&mut *port, &mut buf, op, selector) {
            Ok(data) => {
                let value = if op == 1 {
                    text_field(&data).unwrap_or_else(|_| format!("{data:02X?}"))
                } else if selector == 0 {
                    crate::ble::describe_image_support(&data)
                } else if selector == 2 {
                    crate::ble::describe_printer_function(&data)
                } else {
                    format!("{data:02X?}")
                };
                lines.push(format!("{label}: {value}"));
            }
            Err(e) => {
                lines.push(format!("{label}: {e:#}; další dotazy zastaveny"));
                clean = false;
                break;
            }
        }
    }
    if clean {
        for selector in [0, 1] {
            let result = exchange(&mut *port, &mut buf, 0x3010, &[selector])
                .and_then(|p| crate::ble::additional_info(selector, &p));
            match result {
                Ok(Some(v)) => lines.push(format!("3010/{selector}: {v}")),
                Ok(None) => lines.push(format!("3010/{selector}: nepodporováno")),
                Err(e) => {
                    lines.push(format!("3010/{selector}: {e:#}; další dotazy zastaveny"));
                    clean = false;
                    break;
                }
            }
        }
    }
    if clean {
        for mode in 0..=2 {
            let result = exchange(
                &mut *port,
                &mut buf,
                0x0102,
                &crate::ble::timer_read_request(mode)?,
            )
            .and_then(|p| crate::ble::parse_timer_reply(&p));
            match result {
                Ok(Some(values)) => lines.push(format!("0102/{mode}: {values:?} (raw)")),
                Ok(None) => {
                    lines.push(format!("0102/{mode}: nepodporováno"));
                    if mode == 0 {
                        break;
                    }
                }
                Err(e) => {
                    lines.push(format!("0102/{mode}: {e:#}; další dotazy zastaveny"));
                    break;
                }
            }
        }
    }
    lines.push("Pouze diagnostika; port uzavřen, žádný obraz ani příkaz tisku.".into());
    Ok(lines.join("\n"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn length_prefixed() {
        assert_eq!(text_field(b"\x08FUJIFILM").unwrap(), "FUJIFILM");
        assert!(text_field(b"\x09FUJIFILM").is_err());
        assert!(text_field(&[]).is_err());
    }
}

// Manual synthetic image test. Strict model/firmware and film checks; never sends 1080.
pub fn dry_run(name: &str, mut progress: impl FnMut(f32, String)) -> Result<String> {
    use crate::{ble, protocol::ModelProfile};
    let item = selected(name)?;
    if item.allows_service_transfer() {
        let expected = item.service_model().context("Chybí model USB")?;
        let mut lines=vec![format!("{} · {}",item.port,item.kind),"Experimentální test 257 syntetických RGB bloků; může přepsat předchozí obraz v tiskárně. Bez 53/B0, bez opakování.".into()];
        let (_, mut port) = open_selected(item)?;
        let result = service_transfer(&mut *port, expected, &mut lines, &mut progress);
        drop(port);
        match result {
            Ok(()) => lines.push(
                "257/257 potvrzeno, film a počítadlo beze změny. Fyzický tisk není ověřen.".into(),
            ),
            Err(e) => lines.push(format!(
                "STOP: {e:#}; další příkazy zastaveny. Rezervace/buffer mohou zůstat aktivní."
            )),
        }
        lines.push(
            "Port uzavřen; tiskárnu vypněte a zapněte. Příkaz fyzického tisku nebyl odeslán."
                .into(),
        );
        return Ok(lines.join("\n"));
    }
    ensure!(
        item.allows_link_transfer(),
        "USB Link3: pouze čtecí BE diagnostika"
    );
    let (item, mut port) = open_selected(item)?;
    let mut buf = Vec::new();
    let manufacturer = text_field(&query(&mut *port, &mut buf, 1, 0)?)?;
    ensure!(
        manufacturer.eq_ignore_ascii_case("FUJIFILM"),
        "Zařízení se neidentifikovalo jako FUJIFILM"
    );
    let model = text_field(&query(&mut *port, &mut buf, 1, 1)?)?;
    let fw = text_field(&query(&mut *port, &mut buf, 1, 5)?)?;
    let spec = query(&mut *port, &mut buf, 2, 0)?;
    ensure!(spec.len() >= 4, "Chybí rozlišení");
    ensure!(
        ble::jpeg_supported(&spec),
        "Link COM: zařízení nehlásí podporu JPEG"
    );
    let profile = ble::model(
        u16::from_be_bytes([spec[0], spec[1]]),
        u16::from_be_bytes([spec[2], spec[3]]),
        &model,
    )?;
    let (block, cap, delay, _, success) = ble::params(profile)?;
    ensure!(
        profile != ModelProfile::LinkWide || !ble::firmware_0100(&fw),
        "WIDE FW 0100: aktualizujte oficiální aplikací"
    );
    let battery = query(&mut *port, &mut buf, 2, 1)?;
    ensure!(
        battery.get(1).is_some_and(|b| (1..=100).contains(b)),
        "Neplatný stav baterie"
    );
    let film = query(&mut *port, &mut buf, 2, 2)?;
    let (film_flags, status) = ble::printer_flags(&film)?;
    ensure!(
        status & 7 == 0,
        "Link COM: otevřený kryt, chyba nebo probíhá tisk"
    );
    let film = film_flags & 15;
    ensure!((1..=10).contains(&film), "Neověřený stav kazety");
    let counter = query(&mut *port, &mut buf, 2, 3)?;
    ensure!(matches!(counter.len(), 2 | 8), "Neznámý formát počítadla");
    let (w, h) = profile.dimensions();
    let image = image::RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([
            if x < w / 2 { 220 } else { 40 },
            if y < h / 2 { 180 } else { 60 },
            if x > w / 3 && y < h / 4 { 230 } else { 90 },
        ])
    });
    let image = if profile == ModelProfile::LinkMini3 {
        image::imageops::flip_vertical(&image)
    } else {
        image
    };
    let jpeg = ble::jpeg_encode(&image, ble::jpeg_limit(&spec, cap))?;
    let start = Instant::now();
    let count = jpeg.len().div_ceil(block);
    ack(
        &mut *port,
        &mut buf,
        0x1000,
        &ble::image_start(jpeg.len())?,
        success,
    )?;
    for (i, payload) in ble::image_blocks(&jpeg, block).enumerate() {
        ensure!(
            start.elapsed() < Duration::from_secs(120),
            "Časový rozpočet testu vypršel; uzavírám port, tisk nebyl vyžádán"
        );
        ack(&mut *port, &mut buf, 0x1001, &payload, success)?;
        progress(
            (i + 1) as f32 / count as f32 * 0.8,
            format!("Link COM · blok {} / {count}", i + 1),
        );
        std::thread::sleep(Duration::from_millis(delay.max(30)));
    }
    ack(&mut *port, &mut buf, 0x1002, &[], success)?;
    ack(&mut *port, &mut buf, 0x1003, &[], success)?;
    let after_film = query(&mut *port, &mut buf, 2, 2)?;
    let after_count = query(&mut *port, &mut buf, 2, 3)?;
    let after_film = *after_film.first().context("Chybí stav filmu")? & 15;
    let counter_width = if counter.len() == 8 { 4 } else { 2 };
    ensure!(
        after_film == film
            && after_count.len() == counter.len()
            && after_count[..counter_width] == counter[..counter_width],
        "Stav filmu nebo počítadla se změnil"
    );
    progress(1., "Link COM · test potvrzen".into());
    Ok(format!(
        "{} · {} · {} · FW {}\nJPEG {} B, {} bloků, {} B/blok\nFilm a počítadlo beze změny. Bez příkazu 1080.\nPort uzavřen.",
        item.port,
        item.kind,
        profile.name(),
        fw,
        jpeg.len(),
        count,
        block
    ))
}

#[cfg(test)]
mod service_tests {
    use super::*;
    struct Mock {
        rx: std::io::Cursor<Vec<u8>>,
        tx: Vec<u8>,
    }
    impl Read for Mock {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.rx.read(b)
        }
    }
    impl Write for Mock {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.tx.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn reply(op: u8, p: &[u8]) -> Vec<u8> {
        let mut r = vec![0x2a, op];
        r.extend(((20 + p.len()) as u16).to_be_bytes());
        r.extend(SERVICE_SESSION.to_be_bytes());
        r.extend([0; 8]);
        r.extend(p);
        let c = !r.iter().fold(0u16, |a, b| a.wrapping_add(*b as u16));
        r.extend(c.to_be_bytes());
        r.extend([13, 10]);
        r
    }
    fn mock(frames: Vec<Vec<u8>>) -> Mock {
        Mock {
            rx: std::io::Cursor::new(frames.concat()),
            tx: vec![],
        }
    }
    #[test]
    fn read_only_sequence() {
        let mut m = mock(vec![
            reply(0xbe, &[]),
            reply(0xc2, b"SP-4"),
            reply(0xc0, b"0104"),
            reply(0xc1, &[0, 0]),
            reply(0x4f, &[2, 88, 3, 32, 1, 0, 0, 3, 0, 0, 0, 0, 4, 176]),
        ]);
        service_probe(&mut m, "SP-4", &mut vec![]).unwrap();
        assert_eq!(
            m.tx.chunks_exact(16).map(|p| p[1]).collect::<Vec<_>>(),
            [0xbe, 0xc2, 0xc0, 0xc1, 0x4f]
        );
    }
    #[test]
    fn wrong_model_stops() {
        let mut m = mock(vec![reply(0xbe, &[]), reply(0xc2, b"FI023")]);
        assert!(service_probe(&mut m, "SP-4", &mut vec![]).is_err());
        assert_eq!(m.tx.len(), 32);
    }
    #[test]
    fn corrupt_be_stops() {
        let mut r = reply(0xbe, &[]);
        r[16] ^= 1;
        let mut m = mock(vec![r]);
        assert!(service_probe(&mut m, "SP-4", &mut vec![]).is_err());
        assert_eq!(m.tx.len(), 16);
    }
    #[test]
    fn print_forbidden() {
        let mut m = mock(vec![]);
        assert!(service_exchange(&mut m, 0xb0, &mut vec![]).is_err());
        assert!(m.tx.is_empty());
    }
    const SPEC: [u8; 14] = [2, 88, 3, 32, 1, 0, 0, 3, 0, 0, 0, 0, 4, 176];
    fn ready_reply(op: u8, p: &[u8]) -> Vec<u8> {
        let mut r = reply(op, p);
        r[15] = 0x35;
        let n = r.len() - 4;
        let c = !r[..n].iter().fold(0u16, |a, b| a.wrapping_add(*b as u16));
        r[n..n + 2].copy_from_slice(&c.to_be_bytes());
        r
    }
    fn preflight(model: &[u8], spec: &[u8]) -> Vec<Vec<u8>> {
        vec![
            reply(0xbe, &[]),
            reply(0xc2, model),
            reply(0xc0, b"0100"),
            ready_reply(0xc1, &[0, 0, 0, 15]),
            reply(0x4f, spec),
        ]
    }
    fn ops(tx: &[u8]) -> Vec<(u8, usize)> {
        let mut rest = tx;
        let mut result = vec![];
        while !rest.is_empty() {
            let n = u16::from_be_bytes([rest[2], rest[3]]) as usize;
            assert!(n >= 16 && n <= rest.len());
            result.push((rest[1], n));
            rest = &rest[n..];
        }
        result
    }
    #[test]
    fn link3_read_only() {
        let mut m = mock(preflight(b"FI033", &SPEC));
        assert!(service_probe(&mut m, "FI033", &mut vec![]).is_ok());
        let mut m = mock(vec![]);
        assert!(service_transfer(&mut m, "FI033", &mut vec![], |_, _| {}).is_err());
        assert!(m.tx.is_empty());
    }
    #[test]
    fn service_stage_shape_guard() {
        assert!(service_allowed(0x51, &service_prep(), true));
        assert!(!service_allowed(0x51, &service_prep(), false));
        assert!(!service_allowed(0x53, &[], true));
        assert!(!service_allowed(0xb0, &[], true));
        assert!(!service_allowed(0x51, &[0; 12], true));
        assert!(!service_allowed(0x52, &[0; 4], true));
        let mut b = vec![0; 1204];
        b[..4].copy_from_slice(&257u32.to_be_bytes());
        assert!(!service_allowed(0x52, &b, true));
    }
    #[test]
    fn stage_257_blocks() {
        let mut frames = preflight(b"FI023", &SPEC);
        frames.extend([
            reply(0xb3, &[]),
            ready_reply(0xc1, &[0, 0, 0, 15]),
            reply(0x50, &[]),
            reply(0x51, &[0, 0, 4, 176]),
        ]);
        for i in 0..257u32 {
            frames.push(reply(0x52, &i.to_be_bytes()));
        }
        frames.extend([
            reply(0x50, &[]),
            reply(0xb3, &[]),
            ready_reply(0xc1, &[0, 0, 0, 15]),
        ]);
        let mut m = mock(frames);
        service_transfer(&mut m, "FI023", &mut vec![], |_, _| {}).unwrap();
        let sent = ops(&m.tx);
        assert_eq!(sent.iter().filter(|x| x.0 == 0x52).count(), 257);
        assert!(sent.iter().filter(|x| x.0 == 0x52).all(|x| x.1 == 1220));
        assert!(!sent.iter().any(|x| matches!(x.0, 0x53 | 0xb0)));
        assert_eq!(sent[sent.len() - 3..], [(0x50, 16), (0xb3, 20), (0xc1, 16)]);
    }
    #[test]
    fn wrong_spec_stops_before_lock() {
        let mut spec = SPEC;
        spec[13] = 0;
        let mut m = mock(preflight(b"FI023", &spec));
        assert!(service_transfer(&mut m, "FI023", &mut vec![], |_, _| {}).is_err());
        assert_eq!(ops(&m.tx).len(), 5);
    }
    #[test]
    fn wrong_ack_stops_without_retry() {
        let mut frames = preflight(b"FI023", &SPEC);
        frames.extend([
            reply(0xb3, &[]),
            ready_reply(0xc1, &[0, 0, 0, 15]),
            reply(0x50, &[]),
            reply(0x51, &[0, 0, 4, 176]),
            reply(0x52, &1u32.to_be_bytes()),
        ]);
        let mut m = mock(frames);
        assert!(service_transfer(&mut m, "FI023", &mut vec![], |_, _| {}).is_err());
        let sent = ops(&m.tx);
        assert_eq!(sent.last(), Some(&(0x52, 1220)));
        assert_eq!(sent.iter().filter(|x| x.0 == 0x52).count(), 1);
    }
    #[test]
    fn changed_counter_releases_without_buffer_reset() {
        let mut frames = preflight(b"FI023", &SPEC);
        frames.extend([
            reply(0xb3, &[]),
            ready_reply(0xc1, &[0, 0, 0, 16]),
            reply(0xb3, &[]),
        ]);
        let mut m = mock(frames);
        assert!(service_transfer(&mut m, "FI023", &mut vec![], |_, _| {}).is_err());
        let sent = ops(&m.tx);
        assert_eq!(sent.last(), Some(&(0xb3, 20)));
        assert!(
            !sent
                .iter()
                .any(|x| matches!(x.0, 0x50 | 0x51 | 0x52 | 0x53 | 0xb0))
        );
    }
}

#[cfg(test)]
mod new_models_tests {
    use super::*;
    #[test]
    fn new_models_are_passive_only() {
        for kind in [
            "USB Link 04CB:501B (Link WIDE, pasivní inventář)",
            "USB Link 04CB:0318 (Mini Link+, pasivní inventář)",
        ] {
            let c = Candidate {
                port: "COM5".into(),
                kind,
            };
            assert!(c.service_model().is_none());
            assert!(!c.allows_transfer_test());
            assert_eq!(c.probe_label(), "USB inventář");
        }
    }
}
