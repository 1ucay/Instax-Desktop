use crate::{
    photo,
    protocol::{self, Info, Session, Target, Transport},
};
use image::RgbImage;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};
pub enum Command {
    Connect(
        Target,
        bool,
        Option<crate::wifi::Network>,
        Option<String>,
        bool,
    ),
    DiscoverUsb,
    ScanBle,
    ScanLinkSerial,
    ProbeLinkSerial(String),
    TestLinkSerial(String),
    BleDryRun(Arc<RgbImage>),
    Disconnect,
    Print(
        Arc<RgbImage>,
        bool,
        Option<crate::virtual_printer::Route>,
        Option<String>,
    ),
    Refresh,
    ReadPower,
    PowerOff,
    Probe(protocol::Probe),
    SharePreflight,
    ShareFlash(crate::share_live::Plan),
    ShareVerify,
}
pub enum Event {
    UsbDiscovered(Vec<(protocol::UsbDevice, Info)>),
    DetectedLinkUsb(Vec<crate::link_serial::Candidate>),
    LinkSerialCandidates(Result<Vec<crate::link_serial::Candidate>, String>),
    LinkSerialReport(Result<String, String>),
    BleCandidates(Result<Vec<crate::ble::Candidate>, String>),
    BleDryRunDone(Result<(), String>),
    Discovering(String),
    Connected(Info),
    Heartbeat(protocol::Response),
    PowerConfig(Result<protocol::PowerConfig, String>),
    PoweredOff(Result<(), String>),
    WakeAck(bool),
    Lost(String),
    Error(String),
    PrintFailed { message: String, uncertain: bool },
    Progress(f32, String),
    Printed,
    Disconnected,
    Diagnostics(String),
    ProbeUpdate(protocol::ProbeReport),
    ProbeDone(Result<protocol::ProbeReport, String>),
    SharePreflight(Result<crate::share_live::Plan, String>),
    ShareProgress(f32, String),
    ShareDone(Result<u16, String>),
    ShareVerified(Result<crate::share_live::Plan, String>),
}
pub struct Worker {
    pub tx: Sender<Command>,
    pub rx: Receiver<Event>,
    pub keep: Arc<AtomicBool>,
    pub auto_wifi: Arc<AtomicBool>,
}
// Retry only a read-only query on transient transport errors, never a print command.
fn transient(e: &anyhow::Error) -> bool {
    e.chain().any(|cause| {
        cause.downcast_ref::<std::io::Error>().is_some()
            || cause.downcast_ref::<serialport::Error>().is_some()
    })
}
fn verify(s: &Session, retry: bool) -> anyhow::Result<Info> {
    let started = Instant::now();
    loop {
        let r = s.info();
        match &r {
            Ok(_) => return r,
            Err(e) => {
                s.reset_link();
                protocol::trace(format!("Info failed: {e:#}"));
                if !retry || !transient(e) || started.elapsed() >= Duration::from_secs(20) {
                    return r;
                }
            }
        }
        thread::sleep(Duration::from_secs(1));
    }
}
impl Worker {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let (out, events) = mpsc::channel();
        let keep = Arc::new(AtomicBool::new(false));
        let enabled = keep.clone();
        let auto_wifi = Arc::new(AtomicBool::new(false));
        let auto_join = auto_wifi.clone();
        thread::spawn(move || {
            let send = |e| {
                let _ = out.send(e);
                let _ = out.send(Event::Diagnostics(protocol::trace_snapshot()));
                ctx.request_repaint();
            };
            let mut session: Option<Session> = None;
            let mut verified = false;
            let mut next = Instant::now();
            let mut failures = 0u32;
            let mut retry_allowed = true;
            let mut wifi: Option<crate::wifi::Network> = None;
            let mut wifi_attempted = false;
            let mut was_online = false;
            let mut previously_enabled = false;
            loop {
                match rx.recv_timeout(Duration::from_millis(250)) {
                    Ok(Command::DiscoverUsb) => {
                        let mut found = Vec::new();
                        if !crate::share_live::pending() {
                            for d in protocol::usb_devices().unwrap_or_default() {
                                if let Some(s) =
                                    session.as_ref().filter(|s| s.usb_key() == Some(d.key))
                                {
                                    if let Ok(i) = s.info() {
                                        found.push((d, i));
                                    }
                                } else {
                                    let candidate = Target {
                                        addr: protocol::DEFAULT_ADDRESS.parse().unwrap(),
                                        pin: 0,
                                        transport: Transport::Usb,
                                        usb_key: Some(d.key),
                                    }
                                    .session();
                                    if let Ok(i) = candidate.info() {
                                        found.push((d, i));
                                    }
                                }
                            }
                        }
                        send(Event::UsbDiscovered(found));
                    }
                    Ok(Command::Connect(t, retry, network, preferred_ble, wifi_valid)) => {
                        session = None;
                        wifi = None;
                        wifi_attempted = false;
                        was_online = false;
                        verified = false;
                        failures = 0;
                        retry_allowed = true;
                        if t.transport == Transport::Auto {
                            if let Ok(ports) = crate::link_serial::discover() {
                                let usb = ports
                                    .into_iter()
                                    .filter(|p| p.kind.starts_with("USB"))
                                    .collect::<Vec<_>>();
                                send(Event::DetectedLinkUsb(usb));
                            }
                            let mut errors = Vec::new();
                            for transport in [Transport::Usb, Transport::Wifi, Transport::Ble] {
                                send(Event::Discovering(format!(
                                    "Automatická detekce · {}",
                                    match transport {
                                        Transport::Usb => "USB",
                                        Transport::Wifi => "Wi-Fi",
                                        _ => "Bluetooth LE",
                                    }
                                )));
                                if transport == Transport::Wifi && !wifi_valid {
                                    errors
                                        .push("Wi-Fi přeskočena: neplatná adresa nebo PIN".into());
                                    continue;
                                }
                                if transport == Transport::Usb {
                                    match protocol::usb_ports() {
                                        Ok(p) if p.len() == 1 || t.usb_key.is_some() => {}
                                        Ok(p) if p.is_empty() => continue,
                                        Ok(_) => {
                                            errors
                                                .push("USB: více tiskáren; odpojte ostatní".into());
                                            break;
                                        }
                                        Err(e) => {
                                            errors.push(format!("USB: {e:#}"));
                                            continue;
                                        }
                                    }
                                }
                                let candidate = if transport == Transport::Usb {
                                    match (Target { transport, ..t }).resolve() {
                                        Ok(t) => t.session(),
                                        Err(e) => {
                                            errors.push(format!("{e:#}"));
                                            continue;
                                        }
                                    }
                                } else {
                                    Target {
                                        transport,
                                        usb_key: None,
                                        ..t
                                    }
                                    .session()
                                };
                                if transport == Transport::Ble {
                                    if let Some(id) = preferred_ble.as_ref() {
                                        if let Err(e) = candidate.select_ble(id.clone()) {
                                            errors.push(format!("BLE: {e:#}"));
                                            continue;
                                        }
                                    }
                                }
                                let mut result = verify(&candidate, false);
                                if transport == Transport::Wifi && result.is_err() {
                                    match crate::wifi::scan() {
                                        Ok(n) => {
                                            let joinable = n
                                                .into_iter()
                                                .filter(|n| n.can_join())
                                                .collect::<Vec<_>>();
                                            if joinable.len() == 1
                                                && auto_join.load(Ordering::Relaxed)
                                            {
                                                let n = joinable[0].clone();
                                                match crate::wifi::join(&n) {
                                                    Ok(()) => {
                                                        wifi = Some(n);
                                                        thread::sleep(Duration::from_secs(3));
                                                        result = verify(&candidate, true)
                                                    }
                                                    Err(e) => {
                                                        errors.push(format!("Wi-Fi join: {e:#}"))
                                                    }
                                                }
                                            } else {
                                                errors.push(format!("Wi-Fi: {} připojitelných sítí INSTAX; automatické přepnutí {}",joinable.len(),if auto_join.load(Ordering::Relaxed){"povoleno"}else{"zakázáno"}));
                                            }
                                        }
                                        Err(e) => errors.push(format!("Wi-Fi scan: {e:#}")),
                                    }
                                }
                                match result {
                                    Ok(info) => {
                                        verified = true;
                                        was_online = true;
                                        session = Some(candidate);
                                        send(Event::Connected(info));
                                        break;
                                    }
                                    Err(e) => {
                                        errors.push(format!("{transport:?}: {e:#}"));
                                        candidate.reset_link();
                                    }
                                }
                            }
                            if !verified {
                                retry_allowed = false;
                                send(Event::Error(format!(
                                    "Tiskárna nenalezena nebo neověřena. {}",
                                    errors.join(" | ")
                                )));
                            }
                        } else {
                            match t.resolve() {
                                Ok(t) => {
                                    if t.transport == Transport::Wifi {
                                        wifi = network;
                                    }
                                    let s = t.session();
                                    let selection = if t.transport == Transport::Ble {
                                        preferred_ble.map_or(Ok(()), |id| s.select_ble(id))
                                    } else {
                                        Ok(())
                                    };
                                    if let Err(e) = selection {
                                        retry_allowed = false;
                                        send(Event::Error(format!("{e:#}")));
                                        continue;
                                    }
                                    match verify(&s, retry) {
                                        Ok(info) => {
                                            verified = true;
                                            was_online = true;
                                            send(Event::Connected(info));
                                        }
                                        Err(e) => {
                                            retry_allowed = transient(&e)
                                                || t.transport == Transport::Usb
                                                || t.transport == Transport::Ble;
                                            send(Event::Error(format!("{e:#}")));
                                        }
                                    }
                                    session = Some(s);
                                }
                                Err(e) => {
                                    retry_allowed = false;
                                    send(Event::Error(format!("{e:#}")));
                                }
                            }
                        }
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::ScanLinkSerial) => {
                        if verified {
                            send(Event::LinkSerialCandidates(Err(
                                "Nejprve odpojte aktivní tiskárnu".into(),
                            )));
                        } else {
                            session = None;
                            retry_allowed = false;
                            send(Event::LinkSerialCandidates(
                                crate::link_serial::discover().map_err(|e| format!("{e:#}")),
                            ));
                        }
                    }
                    Ok(Command::ProbeLinkSerial(port)) => {
                        if verified {
                            send(Event::LinkSerialReport(Err(
                                "Nejprve odpojte aktivní tiskárnu".into(),
                            )));
                        } else {
                            session = None;
                            retry_allowed = false;
                            send(Event::LinkSerialReport(
                                crate::link_serial::inspect(&port).map_err(|e| format!("{e:#}")),
                            ));
                        }
                    }
                    Ok(Command::TestLinkSerial(port)) => {
                        if crate::share_live::pending() {
                            send(Event::LinkSerialReport(Err(
                                "Firmware review required".into()
                            )));
                            continue;
                        }
                        if verified {
                            send(Event::LinkSerialReport(Err(
                                "Nejprve odpojte aktivní tiskárnu".into(),
                            )));
                        } else {
                            session = None;
                            retry_allowed = false;
                            let _wake = SystemAwake::new();
                            let r=crate::link_serial::dry_run(&port,|p,status|send(Event::Progress(p,status))).map_err(|e|format!("{e:#}; příkaz fyzického tisku nebyl odeslán, před dalším pokusem vypněte a zapněte tiskárnu."));
                            send(Event::LinkSerialReport(r));
                        }
                    }
                    Ok(Command::ScanBle) => {
                        // Discovery does not disconnect the active printer.
                        let r = if crate::share_live::pending() {
                            Err("Firmware review required".into())
                        } else {
                            crate::ble::discover().map_err(|e| format!("{e:#}"))
                        };
                        send(Event::BleCandidates(r));
                    }
                    Ok(Command::BleDryRun(img)) => {
                        if crate::share_live::pending() {
                            send(Event::BleDryRunDone(Err("Firmware review required".into())));
                            continue;
                        }
                        let result = (|| -> anyhow::Result<()> {
                            let s = session
                                .as_ref()
                                .filter(|s| verified && s.transport() == Transport::Ble)
                                .ok_or_else(|| anyhow::anyhow!("BLE tiskárna není ověřená"))?;
                            let _wake = SystemAwake::new();
                            let i = s.info()?;
                            let p = i
                                .profile()
                                .ok_or_else(|| anyhow::anyhow!("Neznámý model"))?;
                            anyhow::ensure!(
                                p.printable() && img.dimensions() == p.dimensions(),
                                "Model nebo formát fotografie nesouhlasí"
                            );
                            s.dry_run_ble(&img, p, |v, status| send(Event::Progress(v, status)))
                        })()
                        .map_err(|e| format!("{e:#}"));
                        if result.is_err() {
                            verified = false;
                            retry_allowed = false;
                            if let Some(s) = session.as_ref() {
                                s.reset_link();
                            }
                            send(Event::Lost(
                                "Přenosový test selhal, ověřte spojení ručně.".into(),
                            ));
                        }
                        send(Event::BleDryRunDone(result));
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::Disconnect) => {
                        session = None;
                        wifi = None;
                        was_online = false;
                        verified = false;
                        retry_allowed = false;
                        send(Event::WakeAck(false));
                        protocol::trace("Disconnected by user");
                        send(Event::Disconnected);
                    }
                    Ok(Command::Refresh) => {
                        if let Some(s) = session.as_ref() {
                            retry_allowed = true;
                            match verify(s, false) {
                                Ok(i) => {
                                    verified = true;
                                    was_online = true;
                                    wifi_attempted = false;
                                    failures = 0;
                                    send(Event::Connected(i));
                                }
                                Err(e) => {
                                    verified = false;
                                    retry_allowed = transient(&e)
                                        || s.transport() == Transport::Usb
                                        || s.transport() == Transport::Ble;
                                    send(Event::Lost(format!("{e:#}")));
                                }
                            }
                        } else {
                            send(Event::Error("Nejprve připojte tiskárnu".into()));
                        }
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::ReadPower) => {
                        let result = session
                            .as_ref()
                            .filter(|_| verified)
                            .ok_or_else(|| "Tiskárna není ověřená".to_string())
                            .and_then(|s| s.power_config().map_err(|e| format!("{e:#}")));
                        if result.is_err()
                            && session
                                .as_ref()
                                .is_some_and(|s| s.transport() == Transport::Ble)
                        {
                            verified = false;
                            retry_allowed = true;
                            send(Event::Lost(
                                "Čtení Link časovačů selhalo; ověřuji spojení znovu.".into(),
                            ));
                        }
                        send(Event::PowerConfig(result));
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::PowerOff) => {
                        if crate::share_live::pending() {
                            send(Event::PoweredOff(Err(
                                "Firmware update requires review; power-off blocked".into(),
                            )));
                            continue;
                        }
                        let result = session
                            .as_ref()
                            .filter(|_| verified)
                            .ok_or_else(|| "Tiskárna není ověřená".to_string())
                            .and_then(|s| s.power_off().map_err(|e| format!("{e:#}")));
                        session = None;
                        verified = false;
                        wifi = None;
                        was_online = false;
                        retry_allowed = false;
                        send(Event::WakeAck(false));
                        send(Event::PoweredOff(result));
                    }
                    Ok(Command::Probe(kind)) => {
                        if crate::share_live::pending() && kind == protocol::Probe::Extend {
                            send(Event::ProbeDone(Err("Firmware review required".into())));
                            continue;
                        }
                        let result = session
                            .as_ref()
                            .filter(|_| verified)
                            .ok_or_else(|| "Nejprve ověřte spojení s tiskárnou".to_string())
                            .map(|s| s.probe(kind, |r| send(Event::ProbeUpdate(r))));
                        if result.as_ref().is_ok_and(|r| r.connection_invalid) {
                            verified = false;
                            retry_allowed = false;
                            send(Event::WakeAck(false));
                            send(Event::Lost(
                                "Diagnostika zjistila neplatné spojení; ověřte tiskárnu ručně."
                                    .into(),
                            ));
                        }
                        send(Event::ProbeDone(result));
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::SharePreflight) => {
                        let r = session
                            .as_ref()
                            .filter(|_| verified)
                            .ok_or_else(|| anyhow::anyhow!("Printer not connected"))
                            .and_then(|s| s.share_preflight());
                        send(Event::SharePreflight(r.map_err(|e| format!("{e:#}"))));
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::ShareFlash(plan)) => {
                        let _wake = SystemAwake::new();
                        let result = session
                            .as_ref()
                            .filter(|_| verified)
                            .ok_or_else(|| anyhow::anyhow!("Printer not connected"))
                            .and_then(|s| {
                                s.share_flash(&plan, |p, status| {
                                    let _ = out.send(Event::ShareProgress(p, status.into()));
                                    ctx.request_repaint();
                                })
                            });
                        // Do not automatically reconnect, send wake/status packets or retry the update.
                        if crate::share_live::pending() {
                            verified = false;
                            retry_allowed = false;
                            session = None;
                            wifi = None;
                            send(Event::WakeAck(false));
                        }
                        send(Event::ShareDone(result.map_err(|e| format!("{e:#}"))));
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::ShareVerify) => {
                        let result = session
                            .as_ref()
                            .filter(|_| verified)
                            .ok_or_else(|| anyhow::anyhow!("Reconnect the printer manually first"))
                            .and_then(|s| s.share_preflight())
                            .and_then(|p| {
                                crate::share_live::clear_verified(&p)?;
                                Ok(p)
                            });
                        send(Event::ShareVerified(result.map_err(|e| format!("{e:#}"))));
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Ok(Command::Print(img, off_after, route, expected_id)) => {
                        if crate::share_live::pending() {
                            send(Event::PrintFailed {
                                message: "Firmware update requires review; printing is blocked"
                                    .into(),
                                uncertain: false,
                            });
                            continue;
                        }
                        if let Some(s) = session.as_ref().filter(|_| verified) {
                            if route.is_some() || expected_id.is_some() {
                                let matched = s.info().is_ok_and(|info| {
                                    route.as_ref().is_none_or(|r| r.matches(&info, s.usb_key()))
                                        && expected_id
                                            .as_ref()
                                            .is_none_or(|id| info.identity().as_ref() == Some(id))
                                });
                                if !matched {
                                    send(Event::PrintFailed {
                                        message:
                                            "Selected printer identity changed; no print sent."
                                                .into(),
                                        uncertain: false,
                                    });
                                    continue;
                                }
                            }
                            let _wake = SystemAwake::new();
                            // No other protocol requests while the transfer is running. On USB use the same persistent handle.
                            let result = if s.transport() == Transport::Ble {
                                (|| -> anyhow::Result<_> {
                                    let info = s.info()?;
                                    let p = info
                                        .profile()
                                        .ok_or_else(|| anyhow::anyhow!("Neznámý BLE model"))?;
                                    anyhow::ensure!(
                                        p.printable() && img.dimensions() == p.dimensions(),
                                        "Model tiskárny se změnil nebo formát nesouhlasí"
                                    );
                                    Ok(p)
                                })()
                                .map_err(|e| protocol::PrintFailure {
                                    uncertain: false,
                                    message: format!("{e:#}"),
                                })
                                .and_then(|p| {
                                    s.print_ble(&img, p, |v, status| {
                                        let _ = out.send(Event::Progress(v, status));
                                        ctx.request_repaint();
                                    })
                                })
                            } else {
                                (||->anyhow::Result<_>{let info=s.info()?;let profile=info.profile().ok_or_else(||anyhow::anyhow!("Neznámý model"))?;anyhow::ensure!(profile.printable()&&img.dimensions()==profile.dimensions(),"Model tiskárny se změnil nebo formát nesouhlasí; připravte nový náhled");match s.extend_awake(){Ok(_)=>send(Event::WakeAck(true)),Err(e)=>{protocol::trace(format!("B8 preflight failed: {e:#}"));send(Event::WakeAck(false));}};Ok((photo::encode(&img)?,profile))})().map_err(|e|protocol::PrintFailure{uncertain:false,message:format!("{e:#}")}).and_then(|(data,profile)|s.print(&data,profile,|p,status|{let _=out.send(Event::Progress(p,status));ctx.request_repaint();}))
                            };
                            let mut drop_session = false;
                            match result {
                                Ok(()) => {
                                    if off_after && s.transport() != Transport::Ble {
                                        let result = s.power_off().map_err(|e| format!("{e:#}"));
                                        verified = false;
                                        wifi = None;
                                        was_online = false;
                                        retry_allowed = false;
                                        drop_session = true;
                                        send(Event::WakeAck(false));
                                        send(Event::Printed);
                                        send(Event::PoweredOff(result));
                                    } else {
                                        // Refresh film before exposing a completed job to the UI/REST clients.
                                        match verify(s, false) {
                                            Ok(i) => send(Event::Connected(i)),
                                            Err(e) => {
                                                verified = false;
                                                retry_allowed = transient(&e)
                                                    || s.transport() == Transport::Usb
                                                    || s.transport() == Transport::Ble;
                                                send(Event::Lost(format!("{e:#}")));
                                            }
                                        }
                                        send(Event::Printed);
                                    }
                                }
                                Err(e) => {
                                    protocol::trace(e.message.clone());
                                    verified = false;
                                    retry_allowed = !e.uncertain;
                                    send(Event::WakeAck(false));
                                    send(Event::PrintFailed {
                                        message: e.message,
                                        uncertain: e.uncertain,
                                    });
                                }
                            }
                            if drop_session {
                                session = None;
                            }
                        } else {
                            send(Event::PrintFailed {
                                message: "Tiskárna není ověřená. Připojte ji znovu.".into(),
                                uncertain: false,
                            });
                        }
                        next = Instant::now() + Duration::from_secs(10);
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                let active = enabled.load(Ordering::Relaxed);
                if active != previously_enabled {
                    previously_enabled = active;
                    next = Instant::now();
                    if !active {
                        send(Event::WakeAck(false));
                    }
                }
                // USB status polling continues even with keep-awake off; it never switches to Wi-Fi after a disconnect.
                let usb = session
                    .as_ref()
                    .is_some_and(|s| s.transport() == Transport::Usb);
                let ble = session
                    .as_ref()
                    .is_some_and(|s| s.transport() == Transport::Ble);
                if Instant::now() >= next && crate::share_live::pending() {
                    next = Instant::now() + Duration::from_secs(10);
                    continue;
                }
                if (active || usb || ble || verified) && retry_allowed && Instant::now() >= next {
                    if let Some(s) = session.as_ref() {
                        if ble {
                            match verify(s, false) {
                                Ok(i) => {
                                    verified = true;
                                    was_online = true;
                                    failures = 0;
                                    send(Event::Connected(i));
                                }
                                Err(e) => {
                                    verified = false;
                                    failures = failures.saturating_add(1);
                                    s.reset_link();
                                    send(Event::WakeAck(false));
                                    send(Event::Lost(format!("{e:#}")));
                                }
                            }
                        } else if verified {
                            let state = if active {
                                match s.extend_awake() {
                                    Ok(r) => {
                                        send(Event::WakeAck(true));
                                        Ok(r)
                                    }
                                    Err(e) => {
                                        protocol::trace(format!("B8/01 not acknowledged: {e:#}"));
                                        send(Event::WakeAck(false));
                                        s.heartbeat()
                                    }
                                }
                            } else {
                                s.heartbeat()
                            };
                            match state {
                                Ok(r) => {
                                    failures = 0;
                                    wifi_attempted = false;
                                    send(Event::Heartbeat(r));
                                }
                                Err(e) => {
                                    s.reset_link();
                                    protocol::trace(format!("Heartbeat failed: {e:#}"));
                                    verified = false;
                                    failures = 1;
                                    retry_allowed = transient(&e) || usb;
                                    send(Event::WakeAck(false));
                                    send(Event::Lost(format!("{e:#}")));
                                }
                            }
                        } else {
                            if !usb
                                && was_online
                                && failures >= 2
                                && !wifi_attempted
                                && auto_join.load(Ordering::Relaxed)
                            {
                                if let Some(n) = &wifi {
                                    wifi_attempted = true;
                                    match crate::wifi::join(n) {
                                        Ok(()) => {
                                            protocol::trace(
                                                "WLAN reconnect requested for selected INSTAX network",
                                            );
                                            thread::sleep(Duration::from_secs(3));
                                        }
                                        Err(e) => protocol::trace(format!("WLAN reconnect: {e:#}")),
                                    }
                                }
                            }
                            match verify(s, false) {
                                Ok(i) => {
                                    verified = true;
                                    was_online = true;
                                    wifi_attempted = false;
                                    failures = 0;
                                    send(Event::Connected(i));
                                }
                                Err(e) => {
                                    failures = failures.saturating_add(1);
                                    retry_allowed = transient(&e) || usb;
                                    send(Event::Lost(format!("{e:#}")));
                                }
                            }
                        }
                    }
                    next = Instant::now()
                        + Duration::from_secs(if failures == 0 {
                            10
                        } else {
                            (3u64 << failures.min(4)).min(48)
                        });
                }
            }
        });
        Self {
            tx,
            rx: events,
            keep,
            auto_wifi,
        }
    }
}
struct SystemAwake;
impl SystemAwake {
    fn new() -> Self {
        unsafe {
            windows_sys::Win32::System::Power::SetThreadExecutionState(0x80000001);
        }
        Self
    }
}
impl Drop for SystemAwake {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Power::SetThreadExecutionState(0x80000000);
        }
    }
}
pub fn load_async(
    path: PathBuf,
    ctx: egui::Context,
) -> Receiver<Result<(PathBuf, RgbImage), String>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = photo::load(&path)
            .map(|i| (path, i))
            .map_err(|e| format!("{e:#}"));
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}
