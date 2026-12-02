//! Independent Link-family GATT implementation; SHARE framing is never sent over BLE.
//! Protocol references: InstantLink (MIT), javl/InstaxBLE (MIT), see BLE-REVIEW.md.
use crate::protocol::{Info, ModelProfile, PrintFailure, trace};
use anyhow::{Context, Result, anyhow, bail, ensure};
use btleplug::{
    api::{
        Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _, ScanFilter,
        ValueNotification, WriteType,
    },
    platform::{Manager, Peripheral},
};
use futures::{Stream, StreamExt};
use std::{pin::Pin, time::Duration};
use uuid::Uuid;
const SERVICE: Uuid = Uuid::from_u128(0x70954782_2d83_473d_9e5f_81e1d02d5273);
const WRITE: Uuid = Uuid::from_u128(0x70954783_2d83_473d_9e5f_81e1d02d5273);
const NOTIFY: Uuid = Uuid::from_u128(0x70954784_2d83_473d_9e5f_81e1d02d5273);
const DIS_MODEL: Uuid = Uuid::from_u128(0x00002a24_0000_1000_8000_00805f9b34fb);
const DIS_FW: Uuid = Uuid::from_u128(0x00002a26_0000_1000_8000_00805f9b34fb);
pub(crate) fn frame(op: u16, data: &[u8]) -> Result<Vec<u8>> {
    let len = u16::try_from(
        data.len()
            .checked_add(7)
            .context("BLE: délka rámce přetekla")?,
    )?;
    let mut v = vec![0x41, 0x62];
    v.extend(len.to_be_bytes());
    v.extend(op.to_be_bytes());
    v.extend(data);
    v.push(!v.iter().fold(0u8, |s, b| s.wrapping_add(*b)));
    Ok(v)
}
pub(crate) fn extract(buf: &mut Vec<u8>) -> Result<Option<(u16, Vec<u8>)>> {
    if buf.len() < 4 {
        return Ok(None);
    }
    ensure!(buf[..2] == [0x61, 0x42], "BLE: neplatná hlavička");
    let n = u16::from_be_bytes([buf[2], buf[3]]) as usize;
    ensure!((7..=8192).contains(&n), "BLE: neplatná délka {n}");
    if buf.len() < n {
        return Ok(None);
    }
    let b: Vec<_> = buf.drain(..n).collect();
    ensure!(
        b.iter().fold(0u8, |s, b| s.wrapping_add(*b)) == 255,
        "BLE: checksum"
    );
    Ok(Some((
        u16::from_be_bytes([b[4], b[5]]),
        b[6..n - 1].to_vec(),
    )))
}
pub(crate) fn model(w: u16, h: u16, hint: &str) -> Result<ModelProfile> {
    use ModelProfile::*;
    match (w, h, hint.trim()) {
        (600, 800, "FI033") => Ok(LinkMini3),
        (800, 800, "FI017") => Ok(LinkSquare),
        (_, _, s) if s.contains("FI033") || s.contains("FI017") => {
            bail!("BLE: rozporná identita {s}")
        }
        (600, 800, "FI046" | "FI046W") => Ok(LinkMiniPlus),
        (1260, 840, "WIDE2" | "FI049" | "FI049W") => Ok(LinkWide2),
        (_, _, s) if s.contains("FI046") || s.contains("FI049") || s == "WIDE2" => {
            bail!("BLE: rozporná identita {s}")
        }
        (600, 800, "FI031" | "FI032" | "FI023" | "SP-4") => Ok(LinkMini),
        (1260, 840, "FI022" | "BO-22") => Ok(LinkWide),
        (_, _, "FI031" | "FI032" | "FI023" | "FI022" | "BO-22" | "SP-4") => {
            bail!("BLE: rozpor identifikace a rozlišení")
        }
        (600, 800, _) => Ok(LinkMiniUnknown),
        (800, 800, _) => Ok(LinkSquareUnknown),
        (1260, 840, _) => Ok(LinkWideUnknown),
        _ => bail!("BLE: nepodporovaný rastr {w} × {h}, DIS {hint}"),
    }
}
pub(crate) fn params(p: ModelProfile) -> Result<(usize, usize, u64, u64, u8)> {
    use ModelProfile::*;
    Ok(match p {
        LinkMini => (900, 105000, 0, 0, 0),
        LinkMini3 => (900, 55000, 75, 1000, 16),
        LinkSquare => (1808, 105000, 150, 1000, 12),
        LinkWide => (900, 225000, 150, 0, 15),
        _ => bail!("BLE: tento profil je pouze diagnostický"),
    })
}
// The reported buffer is not necessarily a usable JPEG size on all firmware.
// Only lower the conservative model cap; never enlarge it from this field.
pub(crate) fn jpeg_limit(spec: &[u8], cap: usize) -> usize {
    if matches!(spec.len(), 10 | 11) {
        let n = u32::from_be_bytes(spec[6..10].try_into().unwrap()) as usize;
        if n > 0 {
            return cap.min(n);
        }
    }
    cap
}
// Only interpret picture flags for the complete layouts confirmed in official DEX.
// JPEG=2; do not infer permission to enable optional print/LUT flags.
pub(crate) fn jpeg_supported(spec: &[u8]) -> bool {
    !matches!(spec.len(), 10 | 11) || spec[4] & 2 != 0
}
fn describe_picture_flags(flags: u8) -> String {
    let mut names = Vec::new();
    for (mask, name) in [(1, "BMP"), (2, "JPEG"), (4, "PNG"), (16, "LINEORDER")] {
        if flags & mask != 0 {
            names.push(name);
        }
    }
    if names.is_empty() {
        names.push("žádný známý");
    }
    format!(
        "{}; neznámé bity 0x{:02X}",
        names.join(" / "),
        flags & !0x17
    )
}
fn describe_picture_options(flags: u8) -> String {
    let mut names = Vec::new();
    for (mask, name) in [
        (8, "3DLUT"),
        (16, "1_STPRT"),
        (32, "FORCED_PRT"),
        (64, "ONLY_ONE"),
        (128, "NOSAVE"),
    ] {
        if flags & mask != 0 {
            names.push(name);
        }
    }
    if names.is_empty() {
        names.push("žádná známá");
    }
    format!(
        "{}; neznámé bity 0x{:02X}; pouze diagnostika",
        names.join(" / "),
        flags & !0xf8
    )
}
// Mini Link 7.1.1 DEX: InstaxInfo.is3DLutAvailable and
// isDoubleDensityPrintAvailable. Missing/unknown layouts must stay unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PrintCapabilities {
    rich: Option<bool>,
    double_density: Option<bool>,
}
fn print_capabilities(spec: &[u8]) -> PrintCapabilities {
    PrintCapabilities {
        rich: matches!(spec.len(), 10 | 11).then(|| spec[5] & 0x08 != 0),
        double_density: (spec.len() == 11).then(|| spec[10] & 0x01 != 0),
    }
}
fn describe_print_capabilities(spec: &[u8]) -> String {
    fn label(v: Option<bool>) -> &'static str {
        match v {
            Some(true) => "ano",
            Some(false) => "ne",
            None => "nezjištěno",
        }
    }
    let c = print_capabilities(spec);
    format!(
        "Rich (hlášená podpora): {}; Double Density (hlášená podpora): {}; pouze diagnostika",
        label(c.rich),
        label(c.double_density)
    )
}
pub(crate) fn describe_image_support(spec: &[u8]) -> String {
    if spec.len() < 4 {
        return format!("Neúplný image support: {spec:02X?}");
    }
    let w = u16::from_be_bytes([spec[0], spec[1]]);
    let h = u16::from_be_bytes([spec[2], spec[3]]);
    if matches!(spec.len(), 10 | 11) {
        format!(
            "{w} × {h}; picture flags {:02X} ({}); option {:02X} ({}); buffer {} B; option2 {}; JPEG {}; {}",
            spec[4],
            describe_picture_flags(spec[4]),
            spec[5],
            describe_picture_options(spec[5]),
            u32::from_be_bytes(spec[6..10].try_into().unwrap()),
            spec.get(10).map_or("n/a".into(), |x| format!("{x:02X}")),
            if jpeg_supported(spec) { "ano" } else { "ne" },
            describe_print_capabilities(spec)
        )
    } else {
        format!("{w} × {h}; starší/neznámý formát: {spec:02X?}")
    }
}
// Official AUTO_SLEEP_SETTINGS: read modes only. No mode 3/4/5 here.
pub(crate) fn timer_read_request(mode: u8) -> Result<[u8; 12]> {
    ensure!(mode <= 2, "Link: povoleny pouze režimy čtení 0–2");
    let mut data = [0; 12];
    data[0] = mode;
    Ok(data)
}
fn wide_extend_request() -> [u8; 12] {
    let mut data = [0; 12];
    data[0] = 3;
    data
}
pub(crate) fn parse_timer_reply(p: &[u8]) -> Result<Option<[u16; 4]>> {
    let code = *p.first().context("Link: prázdná odpověď časovače")?;
    if matches!(code, 0x80 | 0x81) {
        return Ok(None);
    }
    ensure!(
        code == 0,
        "Link 0102: {} (0x{code:02X})",
        result_message(code)
    );
    ensure!(
        p.len() == 9,
        "Link 0102: očekáván result a 8 B časovačů, získáno {} B",
        p.len()
    );
    let mut values = [0; 4];
    for (i, b) in p[1..].chunks_exact(2).enumerate() {
        values[i] = u16::from_be_bytes([b[0], b[1]]);
    }
    Ok(Some(values))
}
// 3010/00 and /01: official Lj3/t read-only additional printer info.
pub(crate) fn additional_info(selector: u8, p: &[u8]) -> Result<Option<String>> {
    let code = *p.first().context("Link 3010: prázdná odpověď")?;
    if matches!(code, 0x80 | 0x81) {
        return Ok(None);
    }
    ensure!(
        code == 0,
        "Link 3010: {} (0x{code:02X})",
        result_message(code)
    );
    ensure!(
        p.get(1) == Some(&selector),
        "Link 3010: nesouhlasí selector"
    );
    let d = &p[2..];
    let description = match selector {
        0 => {
            ensure!(d.len() == 4, "Link 3010/00: neznámá délka");
            format!(
                "Napětí baterie raw {}; teplota raw {}",
                u16::from_be_bytes(d[..2].try_into().unwrap()),
                i16::from_be_bytes(d[2..4].try_into().unwrap())
            )
        }
        1 => {
            ensure!(d.len() == 8, "Link 3010/01: neznámá délka");
            format!(
                "Pokusy o tisk {}; typ baterie 0x{:02X}; barevná varianta 0x{:02X}; film PI 0x{:02X}; CPU {} (0x{:02X})",
                u32::from_be_bytes(d[..4].try_into().unwrap()),
                d[4],
                d[5],
                d[6],
                match d[7] {
                    0 => "STM",
                    1 => "Renesas",
                    _ => "neznámý",
                },
                d[7]
            )
        }
        _ => bail!("Link 3010: neověřený selector"),
    };
    Ok(Some(description))
}
pub(crate) fn describe_printer_function(data: &[u8]) -> String {
    if data.len() != 8 {
        return format!("Starší/neznámá odpověď: {data:02X?}");
    }
    format!(
        "film {}; baterie (raw) {}; nabíjení {}; kryt {}; operace {}; chyba {}; operation info 0x{:X}; print result 0x{:02X}; wait raw {}; error type 0x{:08X}",
        data[0] & 15,
        (data[0] >> 4) & 7,
        data[0] & 128 != 0,
        data[1] & 1 != 0,
        data[1] & 2 != 0,
        data[1] & 4 != 0,
        data[1] >> 4,
        data[2],
        data[3],
        u32::from_be_bytes(data[4..8].try_into().unwrap())
    )
}
pub(crate) fn data_ack_matches(p: &[u8], index: &[u8]) -> bool {
    p.len() == 1 || (p.len() == 5 && &p[1..] == index)
}
// Derived from official Mini Link 6.0.0 DEX Ll3/c0; no hardware claim.
pub(crate) fn result_message(code: u8) -> &'static str {
    match code {
        0x00 => "OK",
        0x01 => "tiskárna zaneprázdněna",
        0x02 => "fotoaparát zaneprázdněn",
        0x7f => "čeká na dokončení",
        0x80 => "nepodporovaný příkaz",
        0x81 => "neplatný parametr",
        0x82 => "neplatná posloupnost",
        0x83 => "zařízení používá jiný klient",
        0x84 => "chybný bezpečnostní kód",
        0x85 => "timeout",
        0x90 => "nízká baterie",
        0x91 => "chybí baterie",
        0x92 => "přehřátá baterie",
        0x93 => "chyba nabíjení",
        0xa0..=0xa3 => "chyba aktualizace firmwaru",
        0xb0 => "otevřený kryt",
        0xb1 => "chybí film",
        0xb2 => "chybí papír nebo je nutné zkontrolovat kazetu/krycí list",
        0xb3 => "chyba obrazu",
        0xb4 => "zaseknutý mechanismus",
        0xb5 => "chyba tisku",
        0xc0 => "plná paměť",
        0xc1 => "chyba post-view tisku",
        0xc2 => "probíhá tisk",
        0xf0 => "softwarová chyba",
        0xf1 => "hardwarová chyba",
        0xf2 => "mechanická chyba",
        _ => "neznámý stav",
    }
}
// Full official PRINTER_FUNCTION_INFO: film byte, status byte, print result, wait time, BE u32 error.
// Legacy shorter replies remain readable. Preserve status bits whenever present.
pub(crate) fn printer_flags(data: &[u8]) -> Result<(u8, u8)> {
    ensure!(!data.is_empty(), "Link: chybí informace o filmu");
    Ok((data[0], data.get(1).copied().unwrap_or(0)))
}
pub(crate) fn firmware_0100(s: &str) -> bool {
    matches!(s.trim(), "0100" | "01.00" | "1.00")
}
pub(crate) fn jpeg_encode(img: &image::RgbImage, limit: usize) -> Result<Vec<u8>> {
    jpeg_encode_with_quality(img, limit).map(|(bytes, _)| bytes)
}
pub(crate) fn jpeg_encode_with_quality(
    img: &image::RgbImage,
    limit: usize,
) -> Result<(Vec<u8>, u8)> {
    // Fresh buffer per attempt (#18); include quality 1, and never send oversized JPEG.
    let mut lo = 1u8;
    let mut hi = 100u8;
    let mut best = None;
    while lo <= hi {
        let q = lo + (hi - lo) / 2;
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, q).encode_image(img)?;
        if bytes.len() <= limit {
            best = Some((bytes, q));
            if q == 100 {
                break;
            }
            lo = q + 1;
        } else {
            if q == 1 {
                break;
            }
            hi = q - 1;
        }
    }
    best.context(format!(
        "JPEG se nevejde do limitu {limit} B ani při nízké kvalitě"
    ))
}
// Build exactly the same payloads for dry run and print. Index is 32-bit BE; final block is padded.
pub(crate) fn image_start(len: usize) -> Result<Vec<u8>> {
    ensure!(len > 0, "BLE: empty JPEG");
    let mut data = vec![2, 0, 0, 0];
    data.extend(u32::try_from(len)?.to_be_bytes());
    Ok(data)
}
pub(crate) fn image_blocks(jpeg: &[u8], size: usize) -> impl Iterator<Item = Vec<u8>> + '_ {
    jpeg.chunks(size).enumerate().map(move |(i, chunk)| {
        let mut data = (i as u32).to_be_bytes().to_vec();
        data.extend(chunk);
        data.resize(size + 4, 0);
        data
    })
}
struct Link {
    device: Peripheral,
    write: Characteristic,
    notify: Pin<Box<dyn Stream<Item = ValueNotification> + Send>>,
    buf: Vec<u8>,
    name: String,
    hint: String,
    firmware: String,
    fragment: usize,
    gap_ms: u64,
    profile: Option<ModelProfile>,
    identity_checked: bool,
}
#[derive(Clone, Debug)]
pub struct Candidate {
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
    pub service: bool,
}
async fn discover_candidates() -> Result<Vec<(Peripheral, Candidate)>> {
    let manager = Manager::new().await?;
    let adapters = manager.adapters().await?;
    ensure!(!adapters.is_empty(), "Bluetooth adaptér není dostupný");
    let mut candidates = Vec::new();
    let mut scanned = false;
    for a in adapters {
        match tokio::time::timeout(Duration::from_secs(3), a.start_scan(ScanFilter::default()))
            .await
        {
            Ok(Ok(())) => scanned = true,
            other => {
                trace(format!("BLE scan: {other:?}"));
                let _ = tokio::time::timeout(Duration::from_secs(1), a.stop_scan()).await;
                continue;
            }
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
        let list = tokio::time::timeout(Duration::from_secs(3), a.peripherals()).await;
        let _ = tokio::time::timeout(Duration::from_secs(2), a.stop_scan()).await;
        let list = match list {
            Ok(Ok(x)) => x,
            _ => {
                trace("BLE adapter: device enumeration failed or timed out");
                continue;
            }
        };
        for p in list {
            let props = match tokio::time::timeout(Duration::from_secs(1), p.properties()).await {
                Ok(Ok(Some(x))) => x,
                _ => continue,
            };
            let name = props.local_name.unwrap_or_default();
            let upper = name.to_ascii_uppercase();
            let id = format!("{:?}", p.id());
            let service = props.services.contains(&SERVICE);
            if (service || upper.starts_with("INSTAX")) && !upper.contains("ANDROID") {
                trace(format!(
                    "BLE candidate: {name} service={service} RSSI={:?}",
                    props.rssi
                ));
                candidates.push((
                    p,
                    Candidate {
                        id,
                        name,
                        rssi: props.rssi,
                        service,
                    },
                ));
            }
        }
    }
    ensure!(scanned, "Žádný Bluetooth adaptér nepovolil vyhledávání");
    candidates.sort_by(|a, b| a.1.id.cmp(&b.1.id));
    candidates.dedup_by(|a, b| a.1.id == b.1.id);
    Ok(candidates)
}
pub fn discover() -> Result<Vec<Candidate>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let found = rt.block_on(async {
        tokio::time::timeout(Duration::from_secs(35), discover_candidates()).await
    })??;
    Ok(found.into_iter().map(|(_, c)| c).collect())
}
impl Link {
    async fn connect(preferred: Option<&str>, conservative: bool) -> Result<Self> {
        let mut candidates = discover_candidates().await?;
        if let Some(id) = preferred {
            candidates.retain(|(_, c)| c.id == id);
        }
        ensure!(
            candidates.len() == 1,
            "BLE: {} kandidátů. Použijte Vyhledat Bluetooth a vyberte konkrétní tiskárnu; zavřete mobilní aplikaci.",
            candidates.len()
        );
        let (device, candidate) = candidates.pop().unwrap();
        let name = candidate.name;
        let result=tokio::time::timeout(Duration::from_secs(16),async{device.connect().await?;device.discover_services().await?;let chars=device.characteristics();for c in &chars{trace(format!("BLE GATT {} / {} {:?}",c.service_uuid,c.uuid,c.properties));}let write=chars.iter().find(|c|c.uuid==WRITE&&c.service_uuid==SERVICE).cloned().context("Chybí Instax GATT write; vyberte IOS/BLE, nikoli ANDROID/RFCOMM; odpojte telefon")?;ensure!(write.properties.intersects(CharPropFlags::WRITE|CharPropFlags::WRITE_WITHOUT_RESPONSE),"BLE write není podporován");let notify_char=chars.iter().find(|c|c.uuid==NOTIFY&&c.service_uuid==SERVICE).context("Chybí Instax GATT notify")?;ensure!(notify_char.properties.intersects(CharPropFlags::NOTIFY|CharPropFlags::INDICATE),"BLE: charakteristika nepodporuje notifikace");let notify=device.notifications().await?;device.subscribe(notify_char).await?;let hint=if let Some(c)=chars.iter().find(|c|c.uuid==DIS_MODEL){String::from_utf8_lossy(&device.read(c).await.unwrap_or_default()).trim().to_owned()}else{String::new()};let firmware=if let Some(c)=chars.iter().find(|c|c.uuid==DIS_FW){String::from_utf8_lossy(&device.read(c).await.unwrap_or_default()).trim().to_owned()}else{"?".into()};Ok(Self{device:device.clone(),write,notify,buf:Vec::new(),name,hint,firmware,fragment:if conservative{20}else{182},gap_ms:if conservative{15}else{8},profile:None,identity_checked:false})}).await.unwrap_or_else(|_|Err(anyhow!("BLE: GATT inicializace vypršela")));
        if result.is_err() {
            let _ = tokio::time::timeout(Duration::from_secs(2), device.disconnect()).await;
        }
        result
    }
    async fn write_frame(&self, packet: &[u8]) -> Result<()> {
        let mode = if self
            .write
            .properties
            .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE)
        {
            WriteType::WithoutResponse
        } else {
            WriteType::WithResponse
        };
        for chunk in packet.chunks(self.fragment) {
            self.device.write(&self.write, chunk, mode.clone()).await?;
            tokio::time::sleep(Duration::from_millis(self.gap_ms)).await;
        }
        Ok(())
    }
    async fn receive(&mut self, op: u16, data: &[u8]) -> Result<Vec<u8>> {
        loop {
            while let Some((code, p)) = extract(&mut self.buf)? {
                if code != op {
                    trace(format!(
                        "BLE unrelated opcode {code:04X} while waiting {op:04X}"
                    ));
                    continue;
                }
                if matches!(op, 1 | 2 | 0x3010) && p.first() == Some(&0) && p.get(1) != data.first()
                {
                    continue;
                }
                // Square: legacy single-byte replies are allowed; stale indexed ACKs cannot advance the block. Other models have unverified response tails.
                if op == 0x1001
                    && (self.profile == Some(ModelProfile::LinkSquare) || p.len() == 5)
                    && !data_ack_matches(&p, &data[..4])
                {
                    trace(format!("BLE ignored mismatched Data ACK {p:02X?}"));
                    continue;
                }
                trace(format!(
                    "BLE RX {op:04X} | {} B | {:02X?}",
                    p.len(),
                    &p[..p.len().min(32)]
                ));
                return Ok(p);
            }
            let n = self
                .notify
                .next()
                .await
                .context("BLE notifikace skončily")?;
            if n.uuid == NOTIFY {
                ensure!(
                    self.buf.len() + n.value.len() <= 16384,
                    "BLE buffer overflow"
                );
                self.buf.extend(n.value);
            }
        }
    }
    async fn exchange(&mut self, op: u16, data: &[u8]) -> Result<Vec<u8>> {
        let packet = frame(op, data)?;
        trace(format!(
            "BLE TX {op:04X} | {} B | fragment={} gap={}ms",
            packet.len(),
            self.fragment,
            self.gap_ms
        ));
        tokio::time::timeout(Duration::from_secs(if op == 1 { 3 } else { 10 }), async {
            self.write_frame(&packet).await?;
            // Retry only the read-only capability probe after a missing response, not a write failure.
            if op == 2 && data == [0] {
                match tokio::time::timeout(Duration::from_secs(1), self.receive(op, data)).await {
                    Ok(result) => return result,
                    Err(_) => {
                        ensure!(self.buf.is_empty(), "BLE: neúplná odpověď na image support");
                        trace("BLE: retry read-only image support once");
                        self.write_frame(&packet).await?;
                    }
                }
            }
            self.receive(op, data).await
        })
        .await
        .context("BLE timeout (odpojte telefon, ověřte firmware a Bluetooth adaptér)")?
    }
    async fn query(&mut self, selector: u8) -> Result<Vec<u8>> {
        let p = self.exchange(2, &[selector]).await?;
        ensure!(
            p.len() >= 2 && p[0] == 0 && p[1] == selector,
            "BLE status {selector}: {p:02X?}"
        );
        Ok(p[2..].to_vec())
    }
    async fn device_info(&mut self, selector: u8) -> Result<Option<String>> {
        let p = self.exchange(1, &[selector]).await?;
        if p.first().is_some_and(|c| *c != 0) {
            return Ok(None);
        }
        ensure!(
            p.len() >= 3 && p[1] == selector && p.len() == 3 + p[2] as usize,
            "BLE: neplatný formát device info"
        );
        let value = std::str::from_utf8(&p[3..])?
            .trim_matches(|c: char| c.is_ascii_whitespace() || c == '\0')
            .to_owned();
        Ok((!value.is_empty()).then_some(value))
    }
    async fn info(&mut self) -> Result<Info> {
        // DIS may be absent, but Link also provides model and firmware via read-only device info.
        if !self.identity_checked {
            if self.hint.trim().is_empty() {
                match self.device_info(1).await {
                    Ok(Some(v)) => self.hint = v,
                    Ok(None) => {}
                    Err(e) => {
                        ensure!(self.buf.is_empty(), "BLE: neúplná identifikace");
                        trace(format!("BLE model query unavailable: {e:#}"));
                    }
                }
            }
            if self.firmware.trim().is_empty() || self.firmware == "?" {
                match self.device_info(5).await {
                    Ok(Some(v)) => self.firmware = v,
                    Ok(None) => {}
                    Err(e) => {
                        ensure!(self.buf.is_empty(), "BLE: neúplná identifikace firmware");
                        trace(format!("BLE firmware query unavailable: {e:#}"));
                    }
                }
            }
            self.identity_checked = true;
        }
        let dimensions = self.query(0).await?;
        ensure!(dimensions.len() >= 4, "BLE: krátký image support");
        let label = self.name.to_ascii_uppercase();
        let hint = if self.hint.is_empty() && (label.contains("WIDE 2") || label.contains("WIDE2"))
        {
            "WIDE2"
        } else if self.hint.is_empty() && (label.contains("LINK+") || label.contains("LINK PLUS")) {
            "FI046"
        } else {
            self.hint.as_str()
        };
        let p = model(
            u16::from_be_bytes([dimensions[0], dimensions[1]]),
            u16::from_be_bytes([dimensions[2], dimensions[3]]),
            hint,
        )?;
        let model_name = match hint {
            "SP-4" => "Mini Link 1",
            "FI023" => "Mini Link 2",
            _ => p.name(),
        };
        self.profile = Some(p);
        trace(format!(
            "BLE identity: DIS={:?} FW={:?} image support={:02X?}",
            self.hint, self.firmware, dimensions
        ));
        if p == ModelProfile::LinkWide && firmware_0100(&self.firmware) {
            trace(
                "BLE WIDE: FW 0100 – upstream hlásí přetečení BLE bufferu; doporučena aktualizace v oficiální aplikaci",
            );
        }
        if !p.printable() {
            trace(
                "BLE: DIS model number missing/unknown; diagnostics only to avoid wrong model-specific transfer",
            );
        }
        let b = self.query(1).await?;
        ensure!(b.len() >= 2 && b[1] <= 100, "BLE: neplatná baterie");
        let f = self.query(2).await?;
        let (film_flags, status) = printer_flags(&f)?;
        trace(format!(
            "BLE printer function: {}",
            describe_printer_function(&f)
        ));
        let c = self.query(3).await?;
        let total = match c.len() {
            2 => u16::from_be_bytes(c[..2].try_into()?) as u32,
            8 => u32::from_be_bytes(c[..4].try_into()?),
            _ => bail!("BLE: neznámý formát počítadla"),
        };
        let battery = if b[1] == 0 {
            0
        } else if b[1] <= 33 {
            1
        } else if b[1] <= 66 {
            2
        } else {
            3
        };
        Ok(Info {
            ble_key: Some(format!("{:?}", self.device.id())),
            usb_key: None,
            connection: format!("Bluetooth · {}", self.name),
            model: model_name.into(),
            firmware: self.firmware.clone(),
            film: film_flags & 15,
            battery: battery | if film_flags & 128 != 0 { 4 } else { 0 },
            total,
            status_bytes: [film_flags, status],
            ejecting: status & 2 != 0,
            spec: dimensions,
        })
    }
    async fn ack(&mut self, op: u16, data: &[u8], success: u8) -> Result<()> {
        let p = self.exchange(op, data).await?;
        let code = *p.first().context("BLE: prázdné ACK")?;
        ensure!(
            code == 0 || code == success,
            "BLE {op:04X}: odmítnuto {code} ({})",
            result_message(code)
        );
        Ok(())
    }
    async fn print(
        &mut self,
        img: &image::RgbImage,
        p: ModelProfile,
        progress: &mut impl FnMut(f32, String),
        committed: &mut bool,
        dry_run: bool,
    ) -> Result<()> {
        let before = self.info().await?;
        ensure!(
            before.profile() == Some(p) && before.ready() && img.dimensions() == p.dimensions(),
            "BLE: model nebo stav se změnil"
        );
        let (size, limit, delay, pre, success) = params(p)?;
        ensure!(
            p != ModelProfile::LinkWide || !firmware_0100(&before.firmware),
            "Link WIDE FW 0100: hlášený problém s BLE bufferem; aktualizujte firmware oficiální aplikací a znovu ověřte spojení"
        );
        let image = if p == ModelProfile::LinkMini3 {
            image::imageops::flip_vertical(img)
        } else {
            img.clone()
        };
        ensure!(
            jpeg_supported(&before.spec),
            "Link: zařízení nehlásí podporu JPEG"
        );
        let limit = jpeg_limit(&before.spec, limit);
        let jpeg = jpeg_encode(&image, limit)?;
        trace(format!(
            "BLE JPEG {} B, limit {limit}, block {size}",
            jpeg.len()
        ));
        let start = image_start(jpeg.len())?;
        self.ack(0x1000, &start, success).await?;
        let count = jpeg.len().div_ceil(size);
        for (i, data) in image_blocks(&jpeg, size).enumerate() {
            self.ack(0x1001, &data, success).await?;
            progress(
                0.1 + 0.7 * (i + 1) as f32 / count as f32,
                format!("BLE · blok {} / {count}", i + 1),
            );
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
        self.ack(0x1002, &[], success).await?;
        if dry_run {
            // No physical print command (1080) on this path. Cancel the staged image explicitly.
            progress(0.9, "BLE · ruším testovací obraz".into());
            self.ack(0x1003, &[], success).await?;
            let after = self.info().await?;
            ensure!(
                after.total == before.total && after.film == before.film,
                "BLE: během testu se změnil stav filmu nebo počítadlo"
            );
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(pre)).await;
        *committed = true;
        self.ack(0x1080, &[], success).await?;
        progress(0.9, "BLE · čekám na potvrzení výtisku".into());
        tokio::time::sleep(Duration::from_secs(15)).await;
        for _ in 0..8 {
            let after = self.info().await?;
            if after.total == before.total.saturating_add(1)
                && after.film.checked_add(1) == Some(before.film)
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        bail!("BLE: tisk přijat, ale počítadlo a film nepotvrdily dokončení")
    }
}
pub struct Ble {
    rt: tokio::runtime::Runtime,
    link: Option<Link>,
    preferred: Option<String>,
    conservative: bool,
    retired: Option<Peripheral>,
}
impl Ble {
    pub fn new() -> Result<Self> {
        Ok(Self {
            rt: tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?,
            link: None,
            preferred: None,
            conservative: false,
            retired: None,
        })
    }
    pub fn info(&mut self) -> Result<Info> {
        if self.link.is_none() {
            if let Some(d) = self.retired.as_ref() {
                let disconnected = self.rt.block_on(async {
                    let _ = tokio::time::timeout(Duration::from_secs(3), d.disconnect()).await;
                    matches!(
                        tokio::time::timeout(Duration::from_secs(2), d.is_connected()).await,
                        Ok(Ok(false))
                    )
                });
                ensure!(
                    disconnected,
                    "BLE: předchozí spojení stále aktivní nebo jeho stav není známý; vypněte a zapněte tiskárnu"
                );
                self.retired = None;
            }
            let l = self.rt.block_on(async {
                tokio::time::timeout(
                    Duration::from_secs(40),
                    Link::connect(self.preferred.as_deref(), self.conservative),
                )
                .await
            })??;
            self.preferred = Some(format!("{:?}", l.device.id()));
            self.link = Some(l);
        }
        let result = self.rt.block_on(self.link.as_mut().unwrap().info());
        if result.is_err() {
            self.conservative = true;
            self.reset();
        }
        result
    }
    pub fn reset(&mut self) {
        if let Some(l) = self.link.take() {
            let d = l.device.clone();
            drop(l);
            let disconnected = self.rt.block_on(async {
                let _ = tokio::time::timeout(Duration::from_secs(3), d.disconnect()).await;
                matches!(
                    tokio::time::timeout(Duration::from_secs(2), d.is_connected()).await,
                    Ok(Ok(false))
                )
            });
            if !disconnected {
                trace("BLE teardown uncertain; require verified disconnect before reconnect");
                self.retired = Some(d);
            }
        }
    }
    pub fn print(
        &mut self,
        img: &image::RgbImage,
        p: ModelProfile,
        mut progress: impl FnMut(f32, String),
    ) -> std::result::Result<(), PrintFailure> {
        let mut committed = false;
        let r = if let Some(l) = self.link.as_mut() {
            self.rt
                .block_on(l.print(img, p, &mut progress, &mut committed, false))
        } else {
            Err(anyhow!("BLE spojení není otevřeno"))
        };
        if r.is_err() {
            self.conservative = true;
            self.reset();
        }
        r.map_err(|e| PrintFailure {
            uncertain: committed,
            message: format!(
                "BLE: {e:#}{}",
                if committed {
                    "; tisk mohl začít, neopakovat automaticky"
                } else {
                    ""
                }
            ),
        })
    }
    pub fn dry_run(
        &mut self,
        img: &image::RgbImage,
        p: ModelProfile,
        mut progress: impl FnMut(f32, String),
    ) -> Result<()> {
        let mut committed = false;
        let result = if let Some(l) = self.link.as_mut() {
            self.rt
                .block_on(l.print(img, p, &mut progress, &mut committed, true))
        } else {
            Err(anyhow!("BLE spojení není otevřeno"))
        };
        if result.is_err() {
            self.conservative = true;
            self.reset();
        }
        result
    }
    pub fn set_preferred(&mut self, id: String) {
        self.preferred = Some(id);
    }
    pub fn metadata(&mut self) -> Result<Vec<(u8, Option<String>)>> {
        let link = self.link.as_mut().context("BLE spojení není otevřeno")?;
        let result = self.rt.block_on(async {
            let mut items = Vec::new();
            for selector in [0, 1, 4, 5] {
                items.push((selector, link.device_info(selector).await?));
            }
            Ok::<_, anyhow::Error>(items)
        });
        if result.is_err() {
            self.reset();
        }
        result
    }
    pub fn read_additional(&mut self) -> Result<Vec<(u8, Option<String>)>> {
        let link = self.link.as_mut().context("BLE spojení není otevřeno")?;
        let result = self.rt.block_on(async {
            let mut items = Vec::new();
            for selector in [0, 1] {
                let p = link.exchange(0x3010, &[selector]).await?;
                items.push((selector, additional_info(selector, &p)?));
            }
            Ok::<_, anyhow::Error>(items)
        });
        if result.is_err() {
            self.reset();
        }
        result
    }
    // Official WIDE 2.0.0 DEX builds 0102/03 as mode + 11 zero bytes.
    // Explicit diagnostic only; not a persistent setting or automatic keep-alive.
    pub fn extend_wide_timer_once(&mut self) -> Result<(bool, String)> {
        let link = self.link.as_mut().context("BLE spojení není otevřeno")?;
        let result=self.rt.block_on(async {
            let info=link.info().await?;
            if info.profile()!=Some(ModelProfile::LinkWide) || !matches!(link.hint.trim(),"BO-22"|"FI022") {
                return Ok((false,"Test je zatím povolen pouze pro identifikovaný Link WIDE.".into()));
            }
            if info.ejecting||info.link_status_blocked()||info.battery_level()==0 {
                return Ok((false,"Tiskárna není v klidovém stavu; příkaz nebyl odeslán.".into()));
            }
            let Some(before)=parse_timer_reply(&link.exchange(0x0102,&timer_read_request(0)?).await?)? else {
                return Ok((false,"Čtení časovače není podporováno; režim 03 nebyl odeslán.".into()));
            };
            let payload=wide_extend_request();
            let Some(ack)=parse_timer_reply(&link.exchange(0x0102,&payload).await?)? else {
                return Ok((false,"Tiskárna odmítla režim 03. Žádné automatické opakování.".into()));
            };
            Ok((true,format!("Před: {before:?}; ACK 03: {ack:?} (raw). Potvrzení příkazu není měření času do vypnutí.")))
        });
        if result.is_err() {
            self.reset();
        }
        result
    }
    pub fn read_timers(&mut self) -> Result<[Option<[u16; 4]>; 3]> {
        let link = self.link.as_mut().context("BLE spojení není otevřeno")?;
        let result = self.rt.block_on(async {
            let mut values = [None; 3];
            for mode in 0..=2u8 {
                let request = timer_read_request(mode)?;
                let reply = link.exchange(0x0102, &request).await?;
                values[mode as usize] = parse_timer_reply(&reply)?;
                trace(format!("Link 0102/{mode}: {:?}", values[mode as usize]));
                // No evidence of timer support; do not continue on a rejected first read.
                if mode == 0 && values[0].is_none() {
                    break;
                }
            }
            Ok::<_, anyhow::Error>(values)
        });
        if result.is_err() {
            self.reset();
        }
        result
    }
    // BLE power-off guard retained until an independently verified command is available.
    #[allow(dead_code)]
    pub fn power_off(&mut self) -> Result<()> {
        bail!("BLE vypnutí zatím není ověřeno; použijte tlačítko tiskárny")
    }
}
impl Drop for Ble {
    fn drop(&mut self) {
        self.reset();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing() {
        assert_eq!(frame(2, &[0]).unwrap(), [0x41, 0x62, 0, 8, 0, 2, 0, 0x52]);
        let mut reply = vec![0x61, 0x42, 0, 9, 0, 2, 0, 0];
        reply.push(!reply.iter().fold(0u8, |s, b| s.wrapping_add(*b)));
        let mut b = reply[..3].to_vec();
        assert!(extract(&mut b).unwrap().is_none());
        b.extend(&reply[3..]);
        assert_eq!(extract(&mut b).unwrap().unwrap(), (2, vec![0, 0]));
    }
    #[test]
    fn profiles() {
        assert_eq!(model(600, 800, "FI033").unwrap(), ModelProfile::LinkMini3);
        assert!(model(800, 800, "FI033").is_err());
        assert!(params(ModelProfile::LinkMiniPlus).is_err());
        assert_eq!(model(600, 800, "").unwrap(), ModelProfile::LinkMiniUnknown);
        assert!(!ModelProfile::LinkMiniUnknown.printable());
        assert_eq!(model(1260, 840, "FI049W").unwrap(), ModelProfile::LinkWide2);
        assert_eq!(model(1260, 840, "").unwrap(), ModelProfile::LinkWideUnknown);
        assert!(!ModelProfile::LinkWideUnknown.printable());
        assert!(model(800, 800, "FI049").is_err());
        assert_eq!(
            model(800, 800, "").unwrap(),
            ModelProfile::LinkSquareUnknown
        );
        assert_eq!(model(600, 800, "SP-4").unwrap(), ModelProfile::LinkMini);
        assert!(model(800, 800, "SP-4").is_err());
        assert!(!ModelProfile::LinkSquareUnknown.printable());
    }
}

#[cfg(test)]
mod regression {
    use super::*;
    #[test]
    fn indexed_ack() {
        assert!(data_ack_matches(&[0], &[0, 0, 0, 3]));
        assert!(data_ack_matches(&[12, 0, 0, 0, 3], &[0, 0, 0, 3]));
        assert!(!data_ack_matches(&[12, 0, 0, 0, 2], &[0, 0, 0, 3]));
        assert!(!data_ack_matches(&[12, 0], &[0, 0, 0, 3]));
        assert!(!data_ack_matches(&[], &[0, 0, 0, 3]));
    }
    #[test]
    fn cap_only_downwards() {
        let mut b = vec![3, 32, 3, 32, 2, 0, 0, 6, 64, 0];
        assert_eq!(jpeg_limit(&b, 105000), 105000);
        b[6..].copy_from_slice(&50000u32.to_be_bytes());
        assert_eq!(jpeg_limit(&b, 105000), 50000);
        assert_eq!(jpeg_limit(&b[..9], 105000), 105000);
        b[6..].fill(0);
        assert_eq!(jpeg_limit(&b, 105000), 105000);
    }
    #[test]
    fn jpeg_is_single_image() {
        let img = image::RgbImage::from_pixel(100, 100, image::Rgb([30, 60, 90]));
        let b = jpeg_encode(&img, 4000).unwrap();
        assert!(b.len() <= 4000);
        assert_eq!(&b[..2], &[0xff, 0xd8]);
        assert_eq!(&b[b.len() - 2..], &[0xff, 0xd9]);
        assert!(jpeg_encode(&img, 10).is_err());
    }
    #[test]
    fn square_reported_buffer_vector() {
        let mut b = vec![
            0x61, 0x42, 0, 0x13, 0, 2, 0, 0, 3, 0x20, 3, 0x20, 2, 0, 0, 6, 0x40, 0, 0xb9,
        ];
        let mut corrupt = b.clone();
        corrupt[18] ^= 1;
        assert!(extract(&mut corrupt).is_err());
        let (op, p) = extract(&mut b).unwrap().unwrap();
        assert_eq!(op, 2);
        assert_eq!(&p[..2], &[0, 0]);
        assert_eq!(jpeg_limit(&p[2..], 105000), 105000);
        assert!(b.is_empty());
    }
    #[test]
    fn firmware_warning() {
        assert!(firmware_0100("01.00"));
        assert!(!firmware_0100("0101"));
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;
    #[test]
    fn every_split_and_coalesced() {
        let reply = [0x61, 0x42, 0, 9, 0, 2, 0, 0, 0x51];
        assert_eq!(reply.iter().fold(0u8, |s, b| s.wrapping_add(*b)), 255);
        for cut in 0..reply.len() {
            let mut b = reply[..cut].to_vec();
            assert!(extract(&mut b).unwrap().is_none());
            b.extend_from_slice(&reply[cut..]);
            b.extend_from_slice(&reply);
            assert_eq!(extract(&mut b).unwrap().unwrap(), (2, vec![0, 0]));
            assert_eq!(extract(&mut b).unwrap().unwrap(), (2, vec![0, 0]));
            assert!(b.is_empty());
        }
    }
}

#[cfg(test)]
mod payload_tests {
    use super::*;
    #[test]
    fn block_payloads() {
        for size in [900, 1808] {
            let raw = vec![0xab; size * 256 + 3];
            let start = image_start(raw.len()).unwrap();
            assert_eq!(&start[..4], &[2, 0, 0, 0]);
            assert_eq!(
                u32::from_be_bytes(start[4..].try_into().unwrap()) as usize,
                raw.len()
            );
            let blocks = image_blocks(&raw, size).collect::<Vec<_>>();
            assert_eq!(blocks.len(), 257);
            assert!(blocks.iter().all(|x| x.len() == size + 4));
            assert_eq!(&blocks[256][..4], &[0, 0, 1, 0]);
            assert_eq!(&blocks[256][4..7], &[0xab; 3]);
            assert!(blocks[256][7..].iter().all(|b| *b == 0));
        }
        assert!(image_start(0).is_err());
    }
}

#[cfg(test)]
mod transfer_simulation {
    use super::*;
    fn simulated_reply(op: u16, data: &[u8]) -> Vec<u8> {
        let mut r = vec![0x61, 0x42];
        r.extend(((data.len() + 7) as u16).to_be_bytes());
        r.extend(op.to_be_bytes());
        r.extend(data);
        r.push(!r.iter().fold(0u8, |s, b| s.wrapping_add(*b)));
        r
    }
    #[test]
    fn complete_model_transfers_without_radio() {
        for profile in [
            ModelProfile::LinkMini,
            ModelProfile::LinkMini3,
            ModelProfile::LinkSquare,
            ModelProfile::LinkWide,
        ] {
            let (w, h) = profile.dimensions();
            let (block, limit, _, _, code) = params(profile).unwrap();
            let image = image::RgbImage::from_fn(w, h, |x, y| {
                image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8])
            });
            let jpeg = jpeg_encode(&image, limit).unwrap();
            let begin = image_start(jpeg.len()).unwrap();
            assert_eq!(
                u32::from_be_bytes(begin[4..8].try_into().unwrap()) as usize,
                jpeg.len()
            );
            let mut assembled = Vec::new();
            let mut commands = vec![0x1000];
            for (i, payload) in image_blocks(&jpeg, block).enumerate() {
                let request = frame(0x1001, &payload).unwrap();
                assert_eq!(request.iter().fold(0u8, |a, b| a.wrapping_add(*b)), 255);
                assert_eq!(request.len(), block + 11);
                assert_eq!(&payload[..4], &(i as u32).to_be_bytes());
                assembled.extend_from_slice(&payload[4..]);
                commands.push(0x1001);
                let mut ack = vec![code];
                ack.extend(&(i as u32).to_be_bytes());
                let reply = simulated_reply(0x1001, &ack);
                let mut buf = Vec::new();
                for fragment in reply.chunks(3) {
                    buf.extend(fragment);
                    if let Some((op, data)) = extract(&mut buf).unwrap() {
                        assert_eq!(op, 0x1001);
                        assert!(data_ack_matches(&data, &payload[..4]));
                    }
                }
                assert!(buf.is_empty());
            }
            assert_eq!(&assembled[..jpeg.len()], jpeg.as_slice());
            assert!(assembled[jpeg.len()..].iter().all(|b| *b == 0));
            commands.extend([0x1002, 0x1003]);
            assert!(!commands.contains(&0x1080));
        }
    }
    #[test]
    fn rejects_malformed_and_stale_ack() {
        let mut b = simulated_reply(0x1001, &[12, 0, 0, 0, 1]);
        let (_, p) = extract(&mut b).unwrap().unwrap();
        assert!(!data_ack_matches(&p, &[0, 0, 0, 2]));
        let mut b = simulated_reply(0x1001, &[12]);
        let n = b.len();
        b[n - 1] ^= 1;
        assert!(extract(&mut b).is_err());
        assert!(frame(1, &vec![0; 65535]).is_err());
    }
}

#[cfg(test)]
mod official_minilink_600_tests {
    use super::*;
    #[test]
    fn official_model_id() {
        assert_eq!(model(600, 800, "FI023").unwrap(), ModelProfile::LinkMini);
        assert!(model(800, 800, "FI023").is_err());
    }
    #[test]
    fn extended_image_support() {
        let mut v = vec![2, 88, 3, 32, 2, 0, 0, 0, 0xc3, 0x50];
        assert_eq!(jpeg_limit(&v, 105000), 50000);
        v.push(1);
        assert_eq!(jpeg_limit(&v, 105000), 50000);
        assert_eq!(jpeg_limit(&v, 40000), 40000);
    }
    #[test]
    fn official_flags() {
        assert_eq!(
            printer_flags(&[0x95, 0x06, 0, 0, 0, 0, 0, 0]).unwrap(),
            (0x95, 6)
        );
        assert_eq!(printer_flags(&[5]).unwrap(), (5, 0));
        assert!(printer_flags(&[]).is_err());
        assert_eq!(result_message(0xb3), "chyba obrazu");
        assert_eq!(result_message(0xb4), "zaseknutý mechanismus");
    }
}

#[cfg(test)]
mod research_030 {
    use super::*;
    #[test]
    fn timers_only_reads() {
        for mode in 0..=2 {
            let data = timer_read_request(mode).unwrap();
            assert_eq!(data[0], mode);
            assert_eq!(&data[1..], &[0; 11]);
            assert_eq!(frame(0x0102, &data).unwrap().len(), 19);
        }
        for mode in 3..=255 {
            assert!(timer_read_request(mode).is_err());
        }
    }
    #[test]
    fn timer_reply() {
        assert_eq!(
            parse_timer_reply(&[0, 0, 1, 1, 0, 0, 0, 255, 255]).unwrap(),
            Some([1, 256, 0, 65535])
        );
        assert_eq!(parse_timer_reply(&[0x80]).unwrap(), None);
        assert!(parse_timer_reply(&[0, 0]).is_err());
        assert!(parse_timer_reply(&[0x85]).is_err());
    }
    #[test]
    fn jpeg_flags() {
        assert!(jpeg_supported(&[2, 88, 3, 32]));
        let mut spec = [2, 88, 3, 32, 2, 0, 0, 1, 0, 0, 0];
        assert!(jpeg_supported(&spec));
        spec[4] = 1;
        assert!(!jpeg_supported(&spec));
        spec[4] = 3;
        assert!(jpeg_supported(&spec));
        assert!(describe_image_support(&spec).contains("65536 B"));
    }
}

#[cfg(test)]
mod additional_tests {
    use super::*;
    #[test]
    fn official_additional() {
        assert_eq!(
            additional_info(0, &[0, 0, 1, 0, 255, 255])
                .unwrap()
                .unwrap(),
            "Napětí baterie raw 256; teplota raw -1"
        );
        assert!(
            additional_info(1, &[0, 1, 0, 0, 0, 42, 2, 3, 1, 1])
                .unwrap()
                .unwrap()
                .contains("Renesas")
        );
        assert_eq!(additional_info(0, &[0x80]).unwrap(), None);
        assert!(additional_info(0, &[0, 1, 0, 0, 0, 0]).is_err());
        assert!(additional_info(1, &[0, 1, 0]).is_err());
    }
}

#[cfg(test)]
mod wide_research_tests {
    use super::*;
    #[test]
    fn wide_timer_vector() {
        let data = wide_extend_request();
        assert_eq!(data, [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            frame(0x0102, &data).unwrap(),
            [
                0x41, 0x62, 0, 19, 1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x43
            ]
        );
        assert!(timer_read_request(3).is_err());
    }
    #[test]
    fn wide_alias_and_flags() {
        assert_eq!(model(1260, 840, "BO-22").unwrap(), ModelProfile::LinkWide);
        assert!(model(600, 800, "BO-22").is_err());
        let text = describe_image_support(&[4, 236, 3, 72, 0x12, 8, 0, 3, 0, 0]);
        assert!(text.contains("JPEG / LINEORDER"));
        assert!(text.contains("3DLUT"));
        assert!(text.contains("pouze diagnostika"));
        assert!(params(ModelProfile::LinkWide2).is_err());
        assert!(params(ModelProfile::LinkMiniPlus).is_err());
    }
}

#[cfg(test)]
mod print_capability_tests {
    use super::*;
    #[test]
    fn rich_and_density_are_independent() {
        for (rich, density) in [(false, false), (true, false), (false, true), (true, true)] {
            let spec = [
                2,
                88,
                3,
                32,
                2,
                if rich { 8 } else { 0 },
                0,
                1,
                0,
                0,
                if density { 1 } else { 0 },
            ];
            assert_eq!(
                print_capabilities(&spec),
                PrintCapabilities {
                    rich: Some(rich),
                    double_density: Some(density)
                }
            );
        }
        assert_eq!(
            print_capabilities(&[2, 88, 3, 32, 2, 8, 0, 1, 0, 0]),
            PrintCapabilities {
                rich: Some(true),
                double_density: None
            }
        );
        for len in [0, 4, 9, 12] {
            assert_eq!(
                print_capabilities(&vec![255; len]),
                PrintCapabilities {
                    rich: None,
                    double_density: None
                }
            );
        }
        assert_eq!(
            print_capabilities(&[2, 88, 3, 32, 2, 0xF0, 0, 1, 0, 0, 0xFE]),
            PrintCapabilities {
                rich: Some(false),
                double_density: Some(false)
            }
        );
        assert!(!ModelProfile::LinkMiniPlus.printable());
        assert_eq!(image_start(256).unwrap(), [2, 0, 0, 0, 0, 0, 1, 0]);
    }
}
