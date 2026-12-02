//! Local Windows IPP virtual printer. A completed spool job means delivery to
//! the photo editor, not a physical print. No printer protocol calls here.
use anyhow::{Context, Result, ensure};
use image::{Rgb, RgbImage};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::Read,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
pub const NAME: &str = "INSTAX Desktop";

const URI: &str = "ipp://127.0.0.1:6319/printers/instax";
const PATH: &str = "/printers/instax";
const MAX_BODY: usize = 96 * 1024 * 1024;
const MAX_PAGE_PIXELS: usize = 16_000_000;
const MAX_DECODED: usize = 64 * 1024 * 1024;
const MAX_PAGES: usize = 16;
const MAX_EDGE: usize = 1800;
const FORMAT: &str = "image/pwg-raster";
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub name: String,
    pub model: String,
    pub usb_key: Option<[u8; 32]>,
}
impl Route {
    fn new(info: &crate::protocol::Info, key: Option<[u8; 32]>) -> Option<Self> {
        use sha2::{Digest, Sha256};
        let profile = info.profile().filter(|p| p.printable())?;
        let model = profile.name().to_owned();
        let mut h = Sha256::new();
        h.update(model.as_bytes());
        if let Some(key) = key {
            h.update(key);
        }
        let id = h.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Some(Self {
            id,
            name: format!("INSTAX {}", model.replace("1/2", "1-2")),
            model,
            usb_key: key,
        })
    }
    pub fn usb_key(info: &crate::protocol::Info) -> Option<[u8; 32]> {
        info.usb_key
    }
    pub fn from_info(info: &crate::protocol::Info) -> Option<Self> {
        let key = Self::usb_key(info);
        if info.connection.starts_with("USB") && key.is_none() {
            return None;
        }
        Self::new(info, key)
    }
    pub fn from_usb(info: &crate::protocol::Info, d: &crate::protocol::UsbDevice) -> Option<Self> {
        Self::new(info, Some(d.key))
    }
    pub fn profile(&self) -> Option<crate::protocol::ModelProfile> {
        crate::protocol::ModelProfile::from_name(&self.model)
    }
    pub fn matches(&self, info: &crate::protocol::Info, key: Option<[u8; 32]>) -> bool {
        info.profile() == self.profile() && self.usb_key.is_none_or(|k| key == Some(k))
    }
    fn valid(&self) -> bool {
        self.id.len() == 32
            && self.id.bytes().all(|c| c.is_ascii_hexdigit())
            && self
                .profile()
                .is_some_and(|p| p.printable() && p.name() == self.model)
            && (self.name == format!("INSTAX {}", self.model.replace("1/2", "1-2"))
                || self.name
                    == format!(
                        "INSTAX {} ({})",
                        self.model.replace("1/2", "1-2"),
                        &self.id[..8]
                    ))
    }
    fn uri(&self) -> String {
        format!("ipp://127.0.0.1:6319/printers/{}", self.id)
    }
    fn path(&self) -> String {
        format!("/printers/{}", self.id)
    }
    fn uuid(&self) -> String {
        let s = &self.id;
        format!(
            "urn:uuid:{}-{}-{}-{}-{}",
            &s[..8],
            &s[8..12],
            &s[12..16],
            &s[16..20],
            &s[20..]
        )
    }
}
type Catalog = Arc<Mutex<BTreeMap<String, Route>>>;
fn registry() -> Result<winreg::RegKey> {
    Ok(winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey("Software\\Instax Desktop\\IppQueues")?
        .0)
}
fn catalog() -> BTreeMap<String, Route> {
    registry()
        .ok()
        .into_iter()
        .flat_map(|r| {
            r.enum_values()
                .filter_map(|v| v.ok().map(|(n, _)| n))
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(move |id| {
                    let v: String = r.get_value(&id).ok()?;
                    let route: Route = serde_json::from_str(&v).ok()?;
                    (route.valid() && route.id == id).then_some((id, route))
                })
        })
        .take(32)
        .collect()
}
fn disabled_key() -> Result<winreg::RegKey> {
    Ok(winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .create_subkey(r"Software\Instax Desktop\IppDisabled")?
        .0)
}
fn disabled_routes() -> BTreeSet<String> {
    disabled_key()
        .ok()
        .into_iter()
        .flat_map(|k| {
            k.enum_values()
                .filter_map(|v| v.ok().map(|(id, _)| id))
                .collect::<Vec<_>>()
        })
        .collect()
}
fn set_disabled(id: &str, value: bool) -> Result<()> {
    let key = disabled_key()?;
    if value {
        key.set_value(id, &1u32)?;
    } else if let Err(e) = key.delete_value(id) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e.into());
        }
    }
    Ok(())
}
pub fn wake_routes() -> Vec<(String, String)> {
    let disabled = disabled_routes();
    let mut names = vec![(NAME.to_owned(), "INSTAX photo editor".to_owned())];
    names.extend(
        catalog()
            .into_values()
            .filter(|r| !disabled.contains(&r.id))
            .map(|r| (r.name, format!("Instax Desktop route:{}", r.id))),
    );
    names
}
pub struct Document {
    pub route: Option<Route>,
    pub name: String,
    pub pages: Vec<RgbImage>,
    pub received_at: Instant,
    pub submitted_at: Option<std::time::SystemTime>,
}
pub struct VirtualPrinter {
    rx: Receiver<Document>,
    running: Arc<AtomicBool>,
    arrival: Arc<AtomicBool>,
    install_rx: Option<Receiver<Result<String, String>>>,
    pub status: String,
    catalog: Catalog,
    attempted: BTreeSet<String>,
    disabled: BTreeSet<String>,
    removing: Option<(String, bool)>,
    pending: VecDeque<(Option<Route>, bool)>,
    remove_pending: VecDeque<String>,
    remove_failures: Vec<String>,
    queue_states: Option<BTreeMap<String, crate::spooler::QueueState>>,
    queue_check: Option<Receiver<std::io::Result<BTreeMap<String, crate::spooler::QueueState>>>>,
    queue_check_at: Instant,
}
impl VirtualPrinter {
    pub fn start(ctx: egui::Context) -> Result<Self> {
        let server =
            Server::http("127.0.0.1:6319").map_err(|e| anyhow::anyhow!("IPP 6319: {e}"))?;
        let running = Arc::new(AtomicBool::new(true));
        let flag = running.clone();
        let arrival = Arc::new(AtomicBool::new(false));
        let signal = arrival.clone();
        let (tx, rx) = mpsc::sync_channel(2);
        let catalog = Arc::new(Mutex::new(catalog()));
        let server_catalog = catalog.clone();
        std::thread::Builder::new()
            .name("instax-ipp".into())
            .spawn(move || {
                let mut states = BTreeMap::new();
                states.insert(PATH.to_owned(), State::new(tx.clone()));
                while flag.load(Ordering::Acquire) {
                    match server.recv_timeout(Duration::from_millis(250)) {
                        Ok(Some(req)) => {
                            let path = req.url().to_owned();
                            let route = server_catalog
                                .lock()
                                .ok()
                                .and_then(|c| c.values().find(|r| r.path() == path).cloned());
                            if path == PATH || route.is_some() {
                                let state = states
                                    .entry(path)
                                    .or_insert_with(|| State::with_route(tx.clone(), route));
                                if handle(req, state) {
                                    signal.store(true, Ordering::Release);
                                }
                            } else {
                                let _ = req.respond(Response::empty(StatusCode(404)));
                            }
                            ctx.request_repaint();
                        }
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
                flag.store(false, Ordering::Release);
                ctx.request_repaint();
            })?;
        Ok(Self {
            rx,
            running,
            arrival,
            install_rx: None,
            status: "IPP ready".into(),
            catalog,
            attempted: BTreeSet::new(),
            disabled: disabled_routes(),
            removing: None,
            pending: VecDeque::new(),
            remove_pending: VecDeque::new(),
            remove_failures: Vec::new(),
            queue_states: None,
            queue_check: None,
            queue_check_at: Instant::now(),
        })
    }
    pub fn alive(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }
    pub fn take_arrival(&self) -> bool {
        self.arrival.swap(false, Ordering::AcqRel)
    }
    pub fn take(&self) -> Option<Document> {
        self.rx.try_recv().ok()
    }
    pub fn register(&mut self, ctx: &egui::Context) {
        let routes = self
            .catalog
            .lock()
            .map(|c| c.values().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        if routes.is_empty() {
            self.status = "Connect a printer first".into();
        }
        for route in routes {
            if self.disabled.contains(&route.id) {
                continue;
            }
            self.enqueue(Some(route), ctx, true);
        }
    }
    pub fn offer(&mut self, mut route: Route, ctx: &egui::Context, force: bool) {
        if let Ok(mut c) = self.catalog.lock() {
            if let Some(old) = c.get(&route.id) {
                route = old.clone();
            } else {
                if c.len() >= 32 {
                    return;
                }
                if c.values().any(|r| r.name == route.name) {
                    route.name = format!(
                        "INSTAX {} ({})",
                        route.model.replace("1/2", "1-2"),
                        &route.id[..8]
                    );
                }
                if registry()
                    .and_then(|r| {
                        r.set_value(&route.id, &serde_json::to_string(&route)?)?;
                        Ok(())
                    })
                    .is_err()
                {
                    self.status = "Cannot save printer identity".into();
                    return;
                }
                c.insert(route.id.clone(), route.clone());
            }
        } else {
            return;
        }
        if self.disabled.contains(&route.id) || self.removing.is_some() || !self.remove_pending.is_empty() {
            return;
        }
        self.enqueue(Some(route), ctx, force);
    }
    pub fn rows(&self) -> Vec<(Route, bool)> {
        self.catalog
            .lock()
            .map(|c| {
                c.values()
                    .map(|r| (r.clone(), self.disabled.contains(&r.id)))
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn changing(&self) -> bool {
        self.install_rx.is_some() || !self.pending.is_empty() || !self.remove_pending.is_empty()
    }
    pub fn enable_route(&mut self, id: &str, ctx: &egui::Context) {
        if self.changing() {
            return;
        }
        let route = self.catalog.lock().ok().and_then(|c| c.get(id).cloned());
        let Some(route) = route else {
            return;
        };
        if let Err(e) = set_disabled(id, false) {
            self.status = e.to_string();
            return;
        }
        self.disabled.remove(id);
        self.enqueue(Some(route), ctx, true);
    }
    pub fn remove_route(&mut self, id: &str, ctx: &egui::Context) {
        if self.changing() { return; }
        self.remove_failures.clear();
        self.start_remove(id, ctx);
    }
    fn start_remove(&mut self, id: &str, ctx: &egui::Context) {
        if id.is_empty() {
            self.removing = Some((String::new(), true));
            self.status = format!("Removing {NAME}...");
            let (tx, rx) = mpsc::channel();
            self.install_rx = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = unregister_windows_named(NAME, "INSTAX photo editor").map_err(|e| format!("{e:#}"));
                let _ = tx.send(result);
                ctx.request_repaint();
            });
            return;
        }
        let route = self.catalog.lock().ok().and_then(|c| c.get(id).cloned());
        let Some(route) = route else {
            return;
        };
        // Save suppression first, so an unplug/replug or restart cannot silently re-add it.
        if let Err(e) = set_disabled(id, true) {
            self.remove_failures.push(format!("{}: {e}", route.name));
            self.status = e.to_string();
            return;
        }
        let was_disabled = !self.disabled.insert(id.to_owned());
        self.removing = Some((id.to_owned(), was_disabled));
        self.status = format!("Removing {}...", route.name);
        let (tx, rx) = mpsc::channel();
        self.install_rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = unregister_windows(&route).map_err(|e| format!("{e:#}"));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    fn finish_remove(&mut self, success: bool) {
        if let Some((id, was_disabled)) = self.removing.take() {
            if !success {
                self.remove_failures.push(format!("{}: {}", if id.is_empty() { NAME } else { id.as_str() }, self.status));
                if was_disabled { return; }
                if set_disabled(&id, false).is_ok() {
                    self.disabled.remove(&id);
                } else {
                    self.status
                        .push_str("; automatic registration remains disabled");
                }
            }
        }
    }
    pub fn remove_all(&mut self, ctx: &egui::Context) {
        if self.changing() { return; }
        self.remove_failures.clear();
        self.remove_pending = self.rows().into_iter().map(|(r, _)| r.id).collect();
        // The pre-model legacy queue may still exist after upgrading.
        if matches!(self.queue_state(NAME), None | Some(crate::spooler::QueueState::Owned { .. })) { self.remove_pending.push_back(String::new()); }
        self.next_remove(ctx);
    }
    fn next_remove(&mut self, ctx: &egui::Context) {
        if self.install_rx.is_some() { return; }
        while let Some(id) = self.remove_pending.pop_front() {
            self.start_remove(&id, ctx);
            if self.install_rx.is_some() { return; }
        }
        if !self.remove_failures.is_empty() {
            self.status = format!("Removal issues: {}", std::mem::take(&mut self.remove_failures).join("; "));
        }
    }
    pub fn queue_state(&self, name: &str) -> Option<&crate::spooler::QueueState> {
        self.queue_states.as_ref()?.get(name)
    }
    pub fn poll_queue_states(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.queue_check {
            match rx.try_recv() {
                Ok(r) => { self.queue_states = r.ok(); self.queue_check = None; }
                Err(TryRecvError::Disconnected) => { self.queue_states = None; self.queue_check = None; }
                Err(TryRecvError::Empty) => return,
            }
        }
        if Instant::now() < self.queue_check_at { ctx.request_repaint_after(Duration::from_secs(2)); return; }
        self.queue_check_at = Instant::now() + Duration::from_secs(5);
        let mut routes = self.rows().into_iter().map(|(r, _)| (r.name, format!("Instax Desktop route:{}", r.id))).collect::<Vec<_>>();
        routes.push((NAME.to_owned(), "INSTAX photo editor".to_owned()));
        let (tx, rx) = mpsc::channel();
        self.queue_check = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(crate::spooler::snapshot(&routes)); ctx.request_repaint(); });
    }
    fn enqueue(&mut self, route: Option<Route>, ctx: &egui::Context, force: bool) {
        let key = route.as_ref().map(|r| r.id.clone()).unwrap_or_default();
        if force {
            self.attempted.remove(&key);
        }
        if self.attempted.insert(key) {
            self.pending.push_back((route, force));
        }
        self.next_install(ctx);
    }
    fn next_install(&mut self, ctx: &egui::Context) {
        if !self.alive() || self.install_rx.is_some() {
            return;
        }
        let Some((route, refresh)) = self.pending.pop_front() else {
            return;
        };
        self.status = format!(
            "Registering {}...",
            route.as_ref().map(|r| r.name.as_str()).unwrap_or(NAME)
        );
        let (tx, rx) = mpsc::channel();
        self.install_rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = register_windows(route.as_ref(), refresh).map_err(|e| format!("{e:#}"));
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }
    pub fn tick(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.install_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.install_rx = None;
                    let success = r.is_ok();
                    self.status = r.unwrap_or_else(|e| format!("Windows: {e}"));
                    self.finish_remove(success);
                    self.queue_check_at = Instant::now();
                }
                Err(TryRecvError::Disconnected) => {
                    self.install_rx = None;
                    self.status = "Registration interrupted".into();
                    self.finish_remove(false);
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        self.next_remove(ctx);
        self.next_install(ctx);
    }
}
impl Drop for VirtualPrinter {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
    }
}
fn unregister_windows(route: &Route) -> Result<String> {
    ensure!(route.valid(), "Invalid printer identity");
    unregister_windows_named(&route.name, &format!("Instax Desktop route:{}", route.id))
}
fn unregister_windows_named(name: &str, marker: &str) -> Result<String> {
    let quote = |v: &str| format!("'{}'", v.replace("'", "''"));
    let script = format!(
        r#"$ErrorActionPreference='Stop'
$n={};$marker={}
$p=Get-Printer -Name $n -ErrorAction SilentlyContinue
if(!$p){{'Printer already absent';return}}
if($p.DriverName -ne 'Microsoft IPP Class Driver' -or $p.Comment -ne $marker){{throw 'Printer ownership mismatch; not removed'}}
if(@(Get-PrintJob -PrinterName $n -ErrorAction Stop).Count -ne 0){{throw 'Printer has pending documents; not removed'}}
# Recheck ownership immediately before removing this named queue.
$p=Get-Printer -Name $n -ErrorAction Stop
if($p.DriverName -ne 'Microsoft IPP Class Driver' -or $p.Comment -ne $marker){{throw 'Printer ownership changed; not removed'}}
if(@(Get-PrintJob -PrinterName $n -ErrorAction Stop).Count -ne 0){{throw 'Printer has pending documents; not removed'}}
Remove-Printer -Name $n -ErrorAction Stop
if(Get-Printer -Name $n -ErrorAction SilentlyContinue){{throw 'Printer removal not verified'}}
'Printer removed'"#,
        quote(name),
        quote(marker)
    );
    match crate::windows_wake::powershell(&script) {
        Ok(v) => Ok(v),
        Err(e)
            if {
                let m = e.to_string().to_ascii_lowercase();
                m.contains("0x80070005")
                    || m.contains("permissiondenied")
                    || m.contains("accessdenied")
                    || m.contains("unauthorizedaccess")
            } =>
        {
            crate::windows_wake::powershell_admin(&script)
        }
        Err(e) => Err(e),
    }
}
fn register_windows(route: Option<&Route>, refresh: bool) -> Result<String> {
    let route = route.context("A verified printer is required")?;
    let name = &route.name;
    let url = format!("http://127.0.0.1:6319{}", route.path());
    let marker = format!("Instax Desktop route:{}", route.id);
    let quote = |v: &str| format!("'{}'", v.replace("'", "''"));
    let script = format!(
        r#"$ErrorActionPreference='Stop'
$n={};$url={};$marker={};$refresh={};$width={};$height={}
Add-Type -AssemblyName System.Printing
function Read-Media($queueName){{
 $srv=New-Object System.Printing.LocalPrintServer
 $queue=$srv.GetPrintQueue($queueName)
 $stream=$queue.GetPrintCapabilitiesAsXml()
 $reader=New-Object IO.StreamReader($stream)
 try{{ $x=[xml]$reader.ReadToEnd() }}finally{{ $reader.Dispose();$queue.Dispose();$srv.Dispose() }}
 @($x.SelectNodes("//*[local-name()='Feature' and contains(@name,'PageMediaSize')]/*[local-name()='Option']"))
}}
function Media-Matches($options){{
 if(@($options).Count -ne 1){{return $false}}
 $option=@($options)[0]
 $w=$option.SelectSingleNode("*[local-name()='ScoredProperty' and contains(@name,'MediaSizeWidth')]/*[local-name()='Value']")
 $h=$option.SelectSingleNode("*[local-name()='ScoredProperty' and contains(@name,'MediaSizeHeight')]/*[local-name()='Value']")
 if(!$w -or !$h){{return $false}}
 return ([int]$w.InnerText -eq $width -and [int]$h.InnerText -eq $height) -or ([int]$w.InnerText -eq $height -and [int]$h.InnerText -eq $width)
}}
function Set-DefaultMedia($queueName){{
 $options=@(Read-Media $queueName)
 if(!(Media-Matches $options)){{throw 'Windows still reports old media capabilities; existing queue retained.'}}
 $ticket=[xml](Get-PrintConfiguration -PrinterName $queueName -ErrorAction Stop).PrintTicketXML
 $feature=$ticket.SelectSingleNode("//*[local-name()='Feature' and contains(@name,'PageMediaSize')]")
 if(!$feature){{throw 'Default media feature unavailable'}}
 $opt=$feature.SelectSingleNode("*[local-name()='Option']")
 if(!(Media-Matches @($opt))){{
   $replacement=$ticket.ImportNode($options[0],$true)
   # PrintCapabilities option names can use a driver namespace declared above
   # the node. Copy the QName namespace to the imported PrintTicket node.
   $qname=$options[0].GetAttribute('name')
   if($qname.Contains(':')){{
     $prefix=$qname.Split(':')[0];$ns=$options[0].GetNamespaceOfPrefix($prefix)
     if($ns){{$replacement.SetAttribute("xmlns:$prefix",$ns)}}
   }}
   if($replacement.HasAttribute('constrained')){{$replacement.RemoveAttribute('constrained')}}
   foreach($child in @($replacement.SelectNodes("*[local-name()='Property']"))){{[void]$replacement.RemoveChild($child)}}
   if($opt){{[void]$feature.ReplaceChild($replacement,$opt)}}else{{[void]$feature.AppendChild($replacement)}}
   Set-PrintConfiguration -PrinterName $queueName -PrintTicketXml $ticket.OuterXml -ErrorAction Stop
 }}
 $verified=[xml](Get-PrintConfiguration -PrinterName $queueName -ErrorAction Stop).PrintTicketXML
 $option=$verified.SelectSingleNode("//*[local-name()='Feature' and contains(@name,'PageMediaSize')]/*[local-name()='Option']")
 if(!(Media-Matches @($option))){{throw 'Windows did not apply the correct default media'}}
}}
function Set-DefaultQueue($queueName){{
 $target=Get-CimInstance Win32_Printer | Where-Object Name -eq $queueName | Select-Object -First 1
 if(!$target){{throw 'Refreshed printer missing'}}
 $result=Invoke-CimMethod -InputObject $target -MethodName SetDefaultPrinter
 if($result.ReturnValue -ne 0){{throw 'Cannot restore default printer'}}
}}
$p=Get-Printer -Name $n -ErrorAction SilentlyContinue
if($p){{
 if($p.DriverName -ne 'Microsoft IPP Class Driver' -or $p.Comment -ne $marker){{throw 'Existing printer belongs to another queue; not changed.'}}
}}
if($p -and !(Media-Matches @(Read-Media $n))){{
 if(!$refresh){{'Refresh Windows printer media in Settings';return}}
 if(@(Get-PrintJob -PrinterName $n -ErrorAction Stop).Count -ne 0){{throw 'Queue contains pending documents; not changed.'}}
 $wasDefault=[bool](Get-CimInstance Win32_Printer | Where-Object {{$_.Name -eq $n -and $_.Default}})
 $suffix=[Guid]::NewGuid().ToString('N').Substring(0,8)
 $temp=$n+' (refresh '+$suffix+')'
 $old=$n+' (backup '+$suffix+')'
 Add-Printer -Name $temp -IppURL $url -ErrorAction Stop
 $oldRenamed=$false;$newRenamed=$false
 try {{
   Set-Printer -Name $temp -Comment $marker -ErrorAction Stop
   Set-DefaultMedia $temp
   if(@(Get-PrintJob -PrinterName $n -ErrorAction Stop).Count -ne 0){{throw 'Queue contains pending documents; not changed.'}}
   if(@(Get-PrintJob -PrinterName $temp -ErrorAction Stop).Count -ne 0){{throw 'Temporary queue has pending documents; not changed.'}}
   Rename-Printer -Name $n -NewName $old -ErrorAction Stop
   $oldRenamed=$true
   Rename-Printer -Name $temp -NewName $n -ErrorAction Stop
   $newRenamed=$true
   if(!(Media-Matches @(Read-Media $n))){{throw 'Refreshed capabilities not verified'}}
   if($wasDefault){{Set-DefaultQueue $n}}
 }} catch {{
   # Restore the original name if possible; never delete a nonempty queue.
   if($oldRenamed){{
     if($newRenamed -and @(Get-PrintJob -PrinterName $n -ErrorAction Stop).Count -eq 0){{
       Rename-Printer -Name $n -NewName $temp -ErrorAction Stop
     }}
     if(!(Get-Printer -Name $n -ErrorAction SilentlyContinue)){{
       Rename-Printer -Name $old -NewName $n -ErrorAction Stop
       if($wasDefault){{Set-DefaultQueue $n}}
     }}
   }}
   if((Get-Printer -Name $n -ErrorAction SilentlyContinue) -and (Get-Printer -Name $temp -ErrorAction SilentlyContinue) -and @(Get-PrintJob -PrinterName $temp -ErrorAction Stop).Count -eq 0){{Remove-Printer -Name $temp -ErrorAction SilentlyContinue}}
   throw
 }}
 if(@(Get-PrintJob -PrinterName $old -ErrorAction Stop).Count -eq 0){{Remove-Printer -Name $old -ErrorAction Stop}}else{{'Old queue retained: pending documents'}}
 $p=Get-Printer -Name $n
}}
if(!$p){{
 Add-Printer -Name $n -IppURL $url -ErrorAction Stop
 Set-Printer -Name $n -Comment $marker -ErrorAction Stop
 Set-DefaultMedia $n
}} elseif($refresh){{
 Set-DefaultMedia $n
}}
$p=Get-Printer -Name $n
if($p.DriverName -ne 'Microsoft IPP Class Driver' -or $p.Comment -ne $marker){{throw 'Named queue not verified'}}
# Migrate only the exact legacy queue created by Instax 1.0.5.
# Do not delete unknown queues or pending documents.
$legacy=Get-Printer -Name 'INSTAX Desktop' -ErrorAction SilentlyContinue
if($legacy -and $legacy.DriverName -eq 'Microsoft IPP Class Driver' -and $legacy.Comment -eq 'INSTAX photo editor'){{
 if(@(Get-PrintJob -PrinterName $legacy.Name -ErrorAction Stop).Count -eq 0){{
   $default=Get-CimInstance Win32_Printer | Where-Object Default | Select-Object -First 1
   if($default.Name -eq $legacy.Name){{
     $target=Get-CimInstance Win32_Printer | Where-Object Name -eq $n | Select-Object -First 1
     if(!$target){{throw 'Named printer missing from Win32_Printer'}}
     $result=Invoke-CimMethod -InputObject $target -MethodName SetDefaultPrinter
     if($result.ReturnValue -ne 0){{throw 'Cannot migrate default printer'}}
     for($i=0;$i -lt 5;$i++){{
       $default=Get-CimInstance Win32_Printer | Where-Object Default | Select-Object -First 1
       if($default.Name -eq $n){{break}}
       Start-Sleep -Milliseconds 300
     }}
     if($default.Name -ne $n){{throw 'Cannot verify default printer'}}
   }}
   if(@(Get-PrintJob -PrinterName $legacy.Name -ErrorAction Stop).Count -eq 0){{Remove-Printer -Name $legacy.Name -ErrorAction Stop}}
 }} else {{'Legacy queue retained: pending documents'}}
}}
'Printer ready'"#,
        quote(name),
        quote(&url),
        quote(&marker),
        if refresh { "$true" } else { "$false" },
        profile_media(route.profile().context("Unknown model")?).1 * 10,
        profile_media(route.profile().context("Unknown model")?).2 * 10
    );
    let out = match crate::windows_wake::powershell(&script) {
        Ok(s) => s,
        Err(e)
            if {
                let m = e.to_string().to_ascii_lowercase();
                m.contains("0x80070005")
                    || m.contains("permissiondenied")
                    || m.contains("accessdenied")
            } =>
        {
            crate::windows_wake::powershell_admin(&script)?
        }
        Err(e) => return Err(e),
    };
    Ok(format!("{name}: {}", out.trim()))
}
fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    ensure!(input.len() >= n, "Truncated stream");
    let (a, b) = input.split_at(n);
    *input = b;
    Ok(a)
}
fn byte(input: &mut &[u8]) -> Result<u8> {
    Ok(take(input, 1)?[0])
}
fn word(input: &mut &[u8]) -> Result<usize> {
    Ok(u16::from_be_bytes(take(input, 2)?.try_into().unwrap()) as usize)
}
fn u32_at(h: &[u8], i: usize) -> usize {
    u32::from_be_bytes(h[i..i + 4].try_into().unwrap()) as usize
}
#[cfg(test)]
pub fn decode_pwg(data: &[u8]) -> Result<Vec<RgbImage>> {
    decode_pwg_oriented(data, None, None)
}
// Normalize the print-oriented raster for the on-screen document viewer.
// Header 1 means pixels were rotated CCW; 3 means CW. Undo that rotation.
// If there is no header rotation, an explicit landscape request and a
// portrait-shaped raster are the only fallback evidence we use.
fn preview_turn(header: usize, requested: Option<i32>, w: usize, h: usize) -> u8 {
    match header {
        1 => 1,
        2 => 2,
        3 => 3,
        0 if w < h && requested == Some(4) => 1,
        0 if w < h && requested == Some(5) => 3,
        _ => 0,
    }
}
fn orient_preview(img: RgbImage, turn: u8) -> RgbImage {
    match turn {
        1 => image::imageops::rotate90(&img),
        2 => image::imageops::rotate180(&img),
        3 => image::imageops::rotate270(&img),
        _ => img,
    }
}
fn decode_pwg_oriented(
    mut data: &[u8],
    requested: Option<i32>,
    media: Option<Media>,
) -> Result<Vec<RgbImage>> {
    ensure!(take(&mut data, 4)? == b"RaS2", "Expected PWG Raster");
    let mut pages = Vec::new();
    let mut total = 0usize;
    while !data.is_empty() {
        ensure!(
            pages.len() < MAX_PAGES,
            "Too many document pages (16 maximum)"
        );
        let h = take(&mut data, 1796)?;
        ensure!(h.starts_with(b"PwgRaster\0"), "Invalid PWG header");
        let (w, height, bpc, bpp, stride, order, space) = (
            u32_at(h, 372),
            u32_at(h, 376),
            u32_at(h, 384),
            u32_at(h, 388),
            u32_at(h, 392),
            u32_at(h, 396),
            u32_at(h, 400),
        );
        ensure!(
            w > 0
                && height > 0
                && w <= 10000
                && height <= 10000
                && w.checked_mul(height).is_some_and(|p| p <= MAX_PAGE_PIXELS),
            "Page too large"
        );
        ensure!(
            order == 0
                && matches!(
                    (space, bpc, bpp),
                    (19, 8, 24) | (18, 8, 8) | (3, 1, 1) | (18, 1, 1) | (3, 8, 8)
                ),
            "Unsupported PWG colors"
        );
        ensure!(stride == (w * bpp).div_ceil(8), "Invalid row size");
        let scale = (MAX_EDGE as f64 / w.max(height) as f64).min(1.0);
        let ow = (w as f64 * scale).round().max(1.0) as usize;
        let oh = (height as f64 * scale).round().max(1.0) as usize;
        total += ow * oh * 3;
        ensure!(total <= MAX_DECODED, "Document memory limit");
        let group = if bpp == 24 { 3 } else { 1 };
        let white = if space == 3 { 0 } else { 255 };
        let mut row = vec![0u8; stride];
        let mut img = RgbImage::new(ow as u32, oh as u32);
        let mut y = 0;
        let mut dest_y = 0;
        while y < height {
            let reps = byte(&mut data)? as usize + 1;
            ensure!(y + reps <= height, "Too many repeated rows");
            let mut pos = 0;
            while pos < stride {
                let c = byte(&mut data)?;
                if c == 128 {
                    row[pos..].fill(white);
                    break;
                }
                if c < 128 {
                    let n = c as usize + 1;
                    ensure!(pos + n * group <= stride, "Row overrun");
                    let p = take(&mut data, group)?;
                    for _ in 0..n {
                        row[pos..pos + group].copy_from_slice(p);
                        pos += group;
                    }
                } else {
                    let n = (257 - c as usize) * group;
                    ensure!(pos + n <= stride, "Literal row overrun");
                    row[pos..pos + n].copy_from_slice(take(&mut data, n)?);
                    pos += n;
                }
            }
            // Sampling during decode bounds memory even for A4 at 300dpi.
            while dest_y < oh && dest_y * height / oh < y + reps {
                for x in 0..ow {
                    let sx = x * w / ow;
                    let rgb = if bpp == 24 {
                        [row[sx * 3], row[sx * 3 + 1], row[sx * 3 + 2]]
                    } else {
                        let v = if bpp == 1 {
                            if row[sx / 8] & (0x80 >> (sx % 8)) != 0 {
                                255
                            } else {
                                0
                            }
                        } else {
                            row[sx]
                        };
                        let v = if space == 3 { 255 - v } else { v };
                        [v; 3]
                    };
                    img.put_pixel(x as u32, dest_y as u32, Rgb(rgb));
                }
                dest_y += 1;
            }
            y += reps;
        }
        ensure!(dest_y == oh, "Incomplete page");
        let orientation = u32_at(h, 344);
        let turn = preview_turn(orientation, requested, w, height);
        crate::protocol::trace(format!(
            "IPP page {}: raster {}x{}; orientation={} requested={:?}; preview rotation={} deg",
            pages.len() + 1,
            w,
            height,
            orientation,
            requested,
            turn as u16 * 90
        ));
        let bounds = [464, 468, 472, 476].map(|i| u32_at(h, i));
        let dpi = [u32_at(h, 276), u32_at(h, 280)];
        crate::protocol::trace(format!(
            "IPP geometry: dpi={dpi:?}; image-box={bounds:?}; media={media:?}"
        ));
        let img = if let Some((_, mw, mh)) = media {
            extract_photo_box(img, w, height, bounds, mw, mh)
        } else {
            img
        };
        pages.push(orient_preview(img, turn));
    }
    ensure!(!pages.is_empty(), "Empty document");
    Ok(pages)
}
fn extract_photo_box(
    img: RgbImage,
    w: usize,
    h: usize,
    b: [usize; 4],
    mw: i32,
    mh: i32,
) -> RgbImage {
    let [l, t, r, d] = b;
    if !(l < r && t < d && r <= w && d <= h) {
        return img;
    }
    let ratio = (r - l) as f64 / (d - t) as f64;
    let target = mw as f64 / mh as f64;
    if (ratio / target - 1.).abs() > 0.015 && (ratio * target - 1.).abs() > 0.015 {
        return img;
    }
    let x = (l * img.width() as usize / w) as u32;
    let y = (t * img.height() as usize / h) as u32;
    let x2 = (r * img.width() as usize)
        .div_ceil(w)
        .min(img.width() as usize) as u32;
    let y2 = (d * img.height() as usize)
        .div_ceil(h)
        .min(img.height() as usize) as u32;
    if x >= x2 || y >= y2 || (x == 0 && y == 0 && x2 == img.width() && y2 == img.height()) {
        return img;
    }
    if !img
        .enumerate_pixels()
        .all(|(px, py, p)| (px >= x && px < x2 && py >= y && py < y2) || p.0 == [255; 3])
    {
        return img;
    }
    image::imageops::crop_imm(&img, x, y, x2 - x, y2 - y).to_image()
}
/// For the model-specific photo queues, display the full source with the
/// ordinary cover crop. No additional white canvas is manufactured.
pub fn editor_page(img: &RgbImage, tw: u32, th: u32, photo_queue: bool) -> RgbImage {
    if photo_queue {
        img.clone()
    } else {
        fit_page(img, tw, th)
    }
}
/// Keep the entire document visible in the existing cover-crop editor.
pub fn fit_page(img: &RgbImage, tw: u32, th: u32) -> RgbImage {
    let w = img.width();
    let h = img.height();
    let (cw, ch) = if u64::from(w) * u64::from(th) > u64::from(h) * u64::from(tw) {
        (
            w,
            ((u64::from(w) * u64::from(th)).div_ceil(u64::from(tw))) as u32,
        )
    } else {
        (
            ((u64::from(h) * u64::from(tw)).div_ceil(u64::from(th))) as u32,
            h,
        )
    };
    let mut out = RgbImage::from_pixel(cw, ch, Rgb([255; 3]));
    image::imageops::replace(&mut out, img, ((cw - w) / 2) as i64, ((ch - h) / 2) as i64);
    out
}
struct Ipp<'a> {
    version: [u8; 2],
    op: u16,
    id: [u8; 4],
    attrs: BTreeMap<String, Vec<u8>>,
    data: &'a [u8],
}
impl<'a> Ipp<'a> {
    fn parse(mut b: &'a [u8]) -> Result<Self> {
        let header = take(&mut b, 8)?;
        let version = [header[0], header[1]];
        ensure!(
            matches!(version, [1, 0] | [1, 1] | [2, 0] | [2, 1] | [2, 2]),
            "IPP version"
        );
        let op = u16::from_be_bytes([header[2], header[3]]);
        let id = header[4..8].try_into().unwrap();
        let mut attrs = BTreeMap::new();
        let mut group = 0;
        let mut depth = 0u32;
        let mut media_col = false;
        let mut member = String::new();
        loop {
            let tag = byte(&mut b)?;
            if tag == 3 && depth == 0 {
                break;
            }
            if tag < 0x10 {
                ensure!(depth == 0, "Invalid delimiter");
                group = tag;
                continue;
            }
            let n = word(&mut b)?;
            let name = take(&mut b, n)?;
            let n = word(&mut b)?;
            let val = take(&mut b, n)?;
            if tag == 0x34 && depth == 0 {
                media_col = (group == 1 || group == 2) && name == b"media-col";
            }
            if media_col && depth > 0 {
                if tag == 0x4a {
                    member = std::str::from_utf8(val)?.to_owned();
                } else if depth == 2
                    && tag == 0x21
                    && matches!(member.as_str(), "x-dimension" | "y-dimension")
                {
                    attrs.insert(format!("media-col/{member}"), val.to_vec());
                } else if depth == 1 && tag == 0x44 && member == "media-size-name" {
                    attrs.insert("media-col/media-size-name".into(), val.to_vec());
                }
            }
            if tag == 0x34 {
                depth += 1;
                ensure!(depth <= 16, "Collection nesting");
            }
            if tag == 0x37 {
                ensure!(depth > 0, "Invalid collection");
                depth -= 1;
            }
            if depth == 0 && (group == 1 || group == 2) && !name.is_empty() && tag != 0x37 {
                let key = std::str::from_utf8(name)?;
                ensure!(attrs.len() < 256, "Too many attributes");
                attrs.entry(key.to_owned()).or_insert_with(|| val.to_vec());
            }
        }
        Ok(Self {
            version,
            op,
            id,
            attrs,
            data: b,
        })
    }
    fn text(&self, key: &str) -> Option<&str> {
        std::str::from_utf8(self.attrs.get(key)?).ok()
    }
    fn number(&self, key: &str) -> Option<i32> {
        Some(i32::from_be_bytes(
            self.attrs.get(key)?.as_slice().try_into().ok()?,
        ))
    }
}
struct Reply(Vec<u8>);
impl Reply {
    fn new(q: &Ipp, status: u16) -> Self {
        let mut b = Vec::new();
        b.extend(q.version);
        b.extend(status.to_be_bytes());
        b.extend(q.id);
        let mut r = Self(b);
        r.group(1);
        r.text(0x47, "attributes-charset", "utf-8");
        r.text(0x48, "attributes-natural-language", "en");
        r
    }
    fn group(&mut self, g: u8) {
        self.0.push(g)
    }
    fn attr(&mut self, t: u8, n: &str, v: &[u8]) {
        self.0.push(t);
        self.0.extend((n.len() as u16).to_be_bytes());
        self.0.extend(n.as_bytes());
        self.0.extend((v.len() as u16).to_be_bytes());
        self.0.extend(v);
    }
    fn text(&mut self, t: u8, n: &str, v: &str) {
        self.attr(t, n, v.as_bytes())
    }
    fn texts(&mut self, t: u8, n: &str, v: &[&str]) {
        for (i, s) in v.iter().enumerate() {
            self.text(t, if i == 0 { n } else { "" }, s)
        }
    }
    fn num(&mut self, t: u8, n: &str, v: i32) {
        self.attr(t, n, &v.to_be_bytes())
    }
    fn bool(&mut self, n: &str, v: bool) {
        self.attr(0x22, n, &[u8::from(v)])
    }
    fn collection(&mut self, n: &str) {
        self.attr(0x34, n, &[])
    }
    fn member(&mut self, n: &str) {
        self.text(0x4a, "", n)
    }
    fn end(&mut self) {
        self.attr(0x37, "", &[])
    }
    fn media_size(&mut self, n: &str, w: i32, h: i32) {
        self.collection(n);
        self.member("x-dimension");
        self.num(0x21, "", w);
        self.member("y-dimension");
        self.num(0x21, "", h);
        self.end()
    }
    fn media_col(&mut self, n: &str, name: &str, w: i32, h: i32) {
        self.collection(n);
        self.member("media-size");
        self.media_size("", w, h);
        self.member("media-size-name");
        self.text(0x44, "", name);
        for name in [
            "media-top-margin",
            "media-bottom-margin",
            "media-left-margin",
            "media-right-margin",
        ] {
            self.member(name);
            self.num(0x21, "", 0);
        }
        self.end()
    }
    fn bytes(mut self) -> Vec<u8> {
        self.0.push(3);
        self.0
    }
}
#[derive(Clone)]
struct Job {
    id: i32,
    name: String,
    state: i32,
    orientation: Option<i32>,
    received_at: Instant,
}
struct State {
    tx: SyncSender<Document>,
    jobs: VecDeque<Job>,
    next: i32,
    started: Instant,
    route: Option<Route>,
}
type Media = (&'static str, i32, i32);
const SQUARE: Media = ("om_photo-square_62x62mm", 6200, 6200);
const MINI: Media = ("custom_instax-mini_46x62mm", 4600, 6200);
const WIDE: Media = ("custom_instax-wide_99x62mm", 9900, 6200);
const LEGACY_MEDIA: [Media; 4] = [
    ("iso_a4_210x297mm", 21000, 29700),
    ("na_letter_8.5x11in", 21590, 27940),
    ("na_index-4x6_4x6in", 10160, 15240),
    SQUARE,
];
fn profile_media(profile: crate::protocol::ModelProfile) -> Media {
    let (w, h) = profile.dimensions();
    if w == h {
        SQUARE
    } else if w < h {
        MINI
    } else {
        WIDE
    }
}
impl State {
    fn new(tx: SyncSender<Document>) -> Self {
        Self::with_route(tx, None)
    }
    fn with_route(tx: SyncSender<Document>, route: Option<Route>) -> Self {
        Self {
            tx,
            jobs: VecDeque::new(),
            next: 1,
            started: Instant::now(),
            route,
        }
    }
    fn uptime(&self) -> i32 {
        self.started.elapsed().as_secs().min(i32::MAX as u64) as i32
    }
    fn uri(&self) -> String {
        self.route
            .as_ref()
            .map(Route::uri)
            .unwrap_or_else(|| URI.into())
    }
    fn printer(&self, r: &mut Reply) {
        r.group(4);
        r.text(0x45, "printer-uri-supported", &self.uri());
        r.text(0x44, "uri-authentication-supported", "none");
        r.text(0x44, "uri-security-supported", "none");
        r.text(
            0x42,
            "printer-name",
            self.route.as_ref().map(|r| r.name.as_str()).unwrap_or(NAME),
        );
        r.text(0x41, "printer-info", "INSTAX photo editor");
        r.text(
            0x41,
            "printer-make-and-model",
            self.route
                .as_ref()
                .map(|r| r.name.as_str())
                .unwrap_or("INSTAX Desktop Virtual Printer"),
        );
        r.text(
            0x41,
            "printer-device-id",
            "MFG:Instax Desktop;MDL:Virtual Photo Printer;CMD:PWGRaster;CLS:PRINTER;",
        );
        r.text(
            0x45,
            "printer-uuid",
            &self
                .route
                .as_ref()
                .map(Route::uuid)
                .unwrap_or_else(|| "urn:uuid:8ea34066-7743-4f4e-9aae-26bfb7c504cf".into()),
        );
        r.num(0x23, "printer-state", 3);
        r.text(0x44, "printer-state-reasons", "none");
        r.bool("printer-is-accepting-jobs", true);
        r.texts(0x44, "ipp-versions-supported", &["1.1", "2.0"]);
        for (i, op) in [2, 4, 5, 6, 8, 9, 10, 11].into_iter().enumerate() {
            r.num(0x23, if i == 0 { "operations-supported" } else { "" }, op);
        }
        r.text(0x47, "charset-configured", "utf-8");
        r.text(0x47, "charset-supported", "utf-8");
        r.text(0x48, "natural-language-configured", "en");
        r.text(0x48, "generated-natural-language-supported", "en");
        for key in [
            "document-format-default",
            "document-format-supported",
            "document-format-preferred",
        ] {
            r.text(0x49, key, FORMAT)
        }
        r.text(0x44, "compression-supported", "none");
        r.text(0x44, "pdl-override-supported", "not-attempted");
        r.texts(
            0x44,
            "pwg-raster-document-type-supported",
            &["srgb_8", "sgray_8", "black_1"],
        );
        r.text(0x44, "pwg-raster-document-sheet-back", "normal");
        let dpi = [0, 0, 1, 44, 0, 0, 1, 44, 3];
        for key in [
            "printer-resolution-default",
            "printer-resolution-supported",
            "pwg-raster-document-resolution-supported",
        ] {
            r.attr(0x32, key, &dpi)
        }
        r.bool("color-supported", true);
        r.texts(0x44, "print-color-mode-supported", &["color", "monochrome"]);
        r.text(0x44, "print-color-mode-default", "color");
        r.text(0x44, "sides-supported", "one-sided");
        r.text(0x44, "sides-default", "one-sided");
        r.num(0x21, "copies-default", 1);
        r.attr(0x33, "copies-supported", &[0, 0, 0, 1, 0, 0, 0, 1]);
        r.num(0x23, "print-quality-supported", 4);
        r.num(0x23, "print-quality-default", 4);
        r.num(0x23, "orientation-requested-default", 3);
        for (i, v) in [3, 4, 5, 6].into_iter().enumerate() {
            r.num(
                0x23,
                if i == 0 {
                    "orientation-requested-supported"
                } else {
                    ""
                },
                v,
            );
        }
        r.num(
            0x21,
            "queued-job-count",
            self.jobs.iter().filter(|j| j.state < 7).count() as i32,
        );
        r.num(0x21, "printer-up-time", self.uptime());
        r.bool("multiple-document-jobs-supported", false);
        r.texts(
            0x44,
            "job-creation-attributes-supported",
            &[
                "document-format",
                "job-name",
                "copies",
                "media",
                "media-col",
                "print-color-mode",
                "printer-resolution",
                "orientation-requested",
                "sides",
            ],
        );
        let single = self
            .route
            .as_ref()
            .and_then(Route::profile)
            .map(profile_media);
        let media = single
            .as_ref()
            .map(std::slice::from_ref)
            .unwrap_or(&LEGACY_MEDIA);
        let names = media.iter().map(|m| m.0).collect::<Vec<_>>();
        r.text(0x44, "media-default", media[0].0);
        r.texts(0x44, "media-supported", &names);
        r.texts(0x44, "media-ready", &names);
        for (i, &(_, w, h)) in media.iter().enumerate() {
            r.media_size(if i == 0 { "media-size-supported" } else { "" }, w, h);
        }
        for (i, &(name, w, h)) in media.iter().enumerate() {
            r.media_col(if i == 0 { "media-col-database" } else { "" }, name, w, h);
        }
        r.media_col("media-col-default", media[0].0, media[0].1, media[0].2);
        r.media_col("media-col-ready", media[0].0, media[0].1, media[0].2);
        r.texts(
            0x44,
            "media-col-supported",
            &[
                "media-size",
                "media-size-name",
                "media-top-margin",
                "media-bottom-margin",
                "media-left-margin",
                "media-right-margin",
            ],
        );
        for k in [
            "media-top-margin-supported",
            "media-bottom-margin-supported",
            "media-left-margin-supported",
            "media-right-margin-supported",
        ] {
            r.num(0x21, k, 0)
        }
    }
    fn job_attrs(&self, r: &mut Reply, j: &Job) {
        r.group(2);
        r.num(0x21, "job-id", j.id);
        r.text(0x45, "job-uri", &format!("{}/{}", self.uri(), j.id));
        r.text(0x45, "job-printer-uri", &self.uri());
        r.text(0x42, "job-name", &j.name);
        r.num(0x23, "job-state", j.state);
        r.text(
            0x44,
            "job-state-reasons",
            match j.state {
                3 => "job-incoming",
                7 => "job-cancelled-by-user",
                8 => "document-format-error",
                9 => "job-completed-successfully",
                _ => "none",
            },
        );
        r.num(0x21, "job-printer-up-time", self.uptime());
    }
    fn allocate(&mut self, name: String, orientation: Option<i32>) -> Result<i32> {
        if self.jobs.len() >= 32 {
            let i = self
                .jobs
                .iter()
                .position(|j| j.state >= 7)
                .context("Too many pending jobs")?;
            self.jobs.remove(i);
        }
        let id = self.next;
        self.next = self.next.checked_add(1).context("Job ID overflow")?;
        self.jobs.push_back(Job {
            id,
            name,
            state: 3,
            orientation,
            received_at: Instant::now(),
        });
        Ok(id)
    }
    fn accept(&mut self, id: i32, data: &[u8]) -> Result<()> {
        let j = self
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .context("Unknown job")?;
        ensure!(j.state == 3, "Job already submitted");
        // The Windows job may disappear as soon as IPP acknowledges it. Read
        // the timestamp before responding, and only for an unambiguous exact match.
        let queue = self.route.as_ref().map(|r| r.name.as_str()).unwrap_or(NAME);
        let submitted_at = crate::spooler::submitted_at(queue, &j.name);
        let result = decode_pwg_oriented(
            data,
            j.orientation,
            self.route
                .as_ref()
                .and_then(Route::profile)
                .map(profile_media),
        )
        .and_then(|pages| {
            self.tx
                .try_send(Document {
                    route: self.route.clone(),
                    name: j.name.clone(),
                    pages,
                    received_at: j.received_at,
                    submitted_at,
                })
                .map_err(|_| anyhow::anyhow!("Photo inbox full"))
        });
        j.state = if result.is_ok() { 9 } else { 8 };
        result
    }
    fn serve(&mut self, q: &Ipp) -> Reply {
        let uri = self.uri();
        if q.text("printer-uri")
            .is_some_and(|u| u != uri && u != uri.replacen("ipp://", "http://", 1))
            || q.text("job-uri").is_some_and(|u| {
                !u.starts_with(&format!("{uri}/"))
                    && !u.starts_with(&format!("{}/", uri.replacen("ipp://", "http://", 1)))
            })
        {
            return Reply::new(q, 0x0406);
        }
        let mut r = Reply::new(q, 0);
        let id = q.number("job-id").or_else(|| {
            q.text("job-uri")
                .and_then(|u| u.rsplit('/').next()?.parse().ok())
        });
        let supported = q
            .text("document-format")
            .is_none_or(|f| f == FORMAT || f == "application/octet-stream")
            && q.text("compression").is_none_or(|f| f == "none")
            && q.number("copies").is_none_or(|c| c == 1);
        let media_ok = self
            .route
            .as_ref()
            .and_then(Route::profile)
            .is_none_or(|p| {
                let (name, w, h) = profile_media(p);
                q.text("media").is_none_or(|m| m == name)
                    && q.text("media-col/media-size-name")
                        .is_none_or(|m| m == name)
                    && match (
                        q.number("media-col/x-dimension"),
                        q.number("media-col/y-dimension"),
                    ) {
                        (None, None) => true,
                        (Some(x), Some(y)) => (x == w && y == h) || (x == h && y == w),
                        _ => false,
                    }
            });
        if matches!(q.op, 2 | 4 | 5 | 6) && !media_ok {
            return Reply::new(q, 0x040b);
        }
        match q.op {
            11 => self.printer(&mut r),
            4 => {
                if !supported {
                    return Reply::new(q, 0x040a);
                }
            }
            2 | 5 => {
                if !supported {
                    return Reply::new(q, 0x040a);
                }
                let name = q
                    .text("job-name")
                    .unwrap_or("Windows document")
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(160)
                    .collect();
                let Ok(id) = self.allocate(name, q.number("orientation-requested")) else {
                    return Reply::new(q, 0x0507);
                };
                if q.op == 2 && self.accept(id, q.data).is_err() {
                    return Reply::new(q, 0x0411);
                }
                self.job_attrs(&mut r, self.jobs.iter().find(|j| j.id == id).unwrap());
            }
            6 => {
                let Some(id) = id else {
                    return Reply::new(q, 0x0400);
                };
                if !supported
                    || q.attrs
                        .get("last-document")
                        .is_none_or(|v| v.as_slice() != [1])
                {
                    return Reply::new(q, 0x040a);
                }
                if let Some(value) = q.number("orientation-requested") {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id && j.state == 3) {
                        j.orientation = Some(value);
                    }
                }
                if self.accept(id, q.data).is_err() {
                    return Reply::new(q, 0x0411);
                }
                self.job_attrs(&mut r, self.jobs.iter().find(|j| j.id == id).unwrap());
            }
            8 => {
                let Some(j) = self.jobs.iter_mut().find(|j| Some(j.id) == id) else {
                    return Reply::new(q, 0x0406);
                };
                if j.state != 3 {
                    return Reply::new(q, 0x0404);
                }
                j.state = 7;
            }
            9 => {
                let Some(j) = self.jobs.iter().find(|j| Some(j.id) == id) else {
                    return Reply::new(q, 0x0406);
                };
                self.job_attrs(&mut r, j);
            }
            10 => {
                let which = q.text("which-jobs").unwrap_or("not-completed");
                for j in &self.jobs {
                    if which == "all"
                        || (which == "completed" && j.state >= 7)
                        || (which == "not-completed" && j.state < 7)
                    {
                        self.job_attrs(&mut r, j);
                    }
                }
            }
            _ => return Reply::new(q, 0x0501),
        }
        r
    }
}
fn handle(mut req: Request, state: &mut State) -> bool {
    if req.method() != &Method::Post {
        let _ = req
            .respond(Response::from_string("INSTAX Desktop IPP").with_status_code(StatusCode(404)));
        return false;
    }
    if !req.headers().iter().any(|h| {
        h.field.equiv("Content-Type") && h.value.as_str().eq_ignore_ascii_case("application/ipp")
    }) {
        let _ = req.respond(Response::empty(StatusCode(415)));
        return false;
    }
    if req.body_length().is_some_and(|n| n > MAX_BODY) {
        let _ = req.respond(Response::empty(StatusCode(413)));
        return false;
    }
    let mut body = Vec::new();
    if req
        .as_reader()
        .take(MAX_BODY as u64 + 1)
        .read_to_end(&mut body)
        .is_err()
        || body.len() > MAX_BODY
    {
        let _ = req.respond(Response::empty(StatusCode(413)));
        return false;
    }
    let Ok(q) = Ipp::parse(&body) else {
        let _ = req.respond(Response::empty(StatusCode(400)));
        return false;
    };
    let bytes = state.serve(&q).bytes();
    let arrived = matches!(q.op, 2 | 6) && bytes.get(2..4) == Some(&[0, 0]);
    let _ = req.respond(
        Response::from_data(bytes)
            .with_header(Header::from_bytes("Content-Type", "application/ipp").unwrap()),
    );
    arrived
}
#[cfg(test)]
mod tests {
    use super::*;
    fn raster() -> Vec<u8> {
        let mut b = b"RaS2".to_vec();
        let mut h = vec![0u8; 1796];
        h[..10].copy_from_slice(b"PwgRaster\0");
        for (i, v) in [
            (372, 2u32),
            (376, 2),
            (384, 8),
            (388, 24),
            (392, 6),
            (400, 19),
        ] {
            h[i..i + 4].copy_from_slice(&v.to_be_bytes())
        }
        b.extend(h);
        b.extend([1, 255, 255, 0, 0, 0, 128, 255]);
        b
    }
    #[test]
    fn preview_orientation_is_inverse_and_never_guesses_from_shape_alone() {
        let img = RgbImage::from_fn(2, 3, |x, y| Rgb([(x + 2 * y) as u8, 0, 0]));
        for (header, expected) in [
            (0, img.clone()),
            (1, image::imageops::rotate90(&img)),
            (2, image::imageops::rotate180(&img)),
            (3, image::imageops::rotate270(&img)),
        ] {
            assert_eq!(
                orient_preview(img.clone(), preview_turn(header, None, 2, 3)),
                expected
            );
        }
        assert_eq!(preview_turn(0, Some(4), 2, 3), 1);
        assert_eq!(preview_turn(0, Some(5), 2, 3), 3);
        assert_eq!(preview_turn(0, Some(3), 2, 3), 0);
        assert_eq!(preview_turn(0, Some(4), 3, 2), 0);
        assert_eq!(preview_turn(0, Some(4), 2, 2), 0);
        assert_eq!(preview_turn(3, Some(4), 2, 3), 3);
        assert_eq!(preview_turn(99, Some(4), 2, 3), 0);
        let mut b = raster();
        b[4 + 344..4 + 348].copy_from_slice(&1u32.to_be_bytes());
        let normal = decode_pwg(&raster()).unwrap().remove(0);
        assert_eq!(
            decode_pwg(&b).unwrap()[0],
            image::imageops::rotate90(&normal)
        );
    }
    #[test]
    fn color_pages_and_malformed() {
        let b = raster();
        let p = decode_pwg(&b).unwrap();
        assert_eq!(p[0].get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(p[0].get_pixel(1, 1).0, [0, 128, 255]);
        for i in 0..b.len() {
            assert!(decode_pwg(&b[..i]).is_err());
        }
        let mut two = b.clone();
        two.extend(&b[4..]);
        assert_eq!(decode_pwg(&two).unwrap().len(), 2);
    }
    #[test]
    fn model_media_and_photo_import() {
        use crate::protocol::ModelProfile::*;
        assert_eq!(profile_media(Sp3), SQUARE);
        assert_eq!(profile_media(Sp2), MINI);
        assert_eq!(profile_media(LinkWide), WIDE);
        let img = RgbImage::from_pixel(100, 120, Rgb([23, 45, 67]));
        assert_eq!(editor_page(&img, 800, 800, true), img);
        let mut page = RgbImage::from_pixel(100, 120, Rgb([255; 3]));
        image::imageops::replace(
            &mut page,
            &RgbImage::from_pixel(100, 100, Rgb([20, 30, 40])),
            0,
            0,
        );
        let cropped = extract_photo_box(page.clone(), 100, 120, [0, 0, 100, 100], 6200, 6200);
        assert_eq!(cropped.dimensions(), (100, 100));
        assert_eq!(
            extract_photo_box(page.clone(), 100, 120, [0, 0, 0, 0], 6200, 6200),
            page
        );
        page.put_pixel(0, 110, Rgb([1, 2, 3]));
        assert_eq!(
            extract_photo_box(page.clone(), 100, 120, [0, 0, 100, 100], 6200, 6200),
            page
        );
    }
    #[test]
    fn document_fits() {
        let p = RgbImage::from_pixel(100, 200, Rgb([0; 3]));
        let f = fit_page(&p, 800, 800);
        assert_eq!(f.dimensions(), (200, 200));
        assert_eq!(f.get_pixel(0, 0).0, [255; 3]);
        assert_eq!(f.get_pixel(50, 0).0, [0; 3]);
    }
    #[test]
    fn ipp_delivery_not_physical_print() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut s = State::new(tx);
        let b = raster();
        let q = Ipp {
            version: [2, 0],
            op: 2,
            id: [0, 0, 0, 1],
            attrs: BTreeMap::new(),
            data: &b,
        };
        let r = s.serve(&q).bytes();
        assert_eq!(&r[2..4], &[0, 0]);
        assert_eq!(rx.try_recv().unwrap().pages.len(), 1);
        assert_eq!(s.jobs[0].state, 9);
        assert!(s.accept(1, &b).is_err());
    }
    #[test]
    fn separate_queues_and_identity() {
        let i = crate::protocol::Info {
            ble_key: None,
            usb_key: None,
            connection: "USB · COM5".into(),
            model: "SP-3".into(),
            firmware: "01.02".into(),
            film: 8,
            battery: 3,
            total: 0,
            status_bytes: [0; 2],
            ejecting: false,
            spec: vec![],
        };
        let a = Route::new(&i, Some([1; 32])).unwrap();
        let b = Route::new(&i, Some([2; 32])).unwrap();
        let (media_tx, _) = mpsc::sync_channel(1);
        let mut named = State::with_route(media_tx, Some(a.clone()));
        let mut query = Ipp {
            version: [2, 0],
            op: 11,
            id: [0, 0, 0, 1],
            attrs: BTreeMap::new(),
            data: &[],
        };
        let reply = named.serve(&query).bytes();
        assert!(
            reply
                .windows(SQUARE.0.len())
                .any(|x| x == SQUARE.0.as_bytes())
        );
        assert!(
            !reply
                .windows(LEGACY_MEDIA[0].0.len())
                .any(|x| x == LEGACY_MEDIA[0].0.as_bytes())
        );
        query.op = 4;
        query
            .attrs
            .insert("media".into(), LEGACY_MEDIA[0].0.as_bytes().to_vec());
        assert_eq!(&named.serve(&query).bytes()[2..4], &[4, 11]);
        query
            .attrs
            .insert("media".into(), SQUARE.0.as_bytes().to_vec());
        assert_eq!(&named.serve(&query).bytes()[2..4], &[0, 0]);
        assert_ne!(a.id, b.id);
        assert_ne!(a.uuid(), b.uuid());
        assert!(a.matches(&i, Some([1; 32])));
        assert!(!a.matches(&i, Some([2; 32])));
        let (tx, rx) = mpsc::sync_channel(2);
        let mut x = State::with_route(tx.clone(), Some(a.clone()));
        let mut y = State::with_route(tx, Some(b.clone()));
        let data = raster();
        let q = Ipp {
            version: [2, 0],
            op: 2,
            id: [0, 0, 0, 1],
            attrs: BTreeMap::new(),
            data: &data,
        };
        assert_eq!(&x.serve(&q).bytes()[2..4], &[0, 0]);
        assert_eq!(&y.serve(&q).bytes()[2..4], &[0, 0]);
        assert_eq!(rx.recv().unwrap().route, Some(a));
        assert_eq!(rx.recv().unwrap().route, Some(b));
        assert_eq!(x.jobs[0].id, y.jobs[0].id);
    }
}
