//! Single-instance startup and opt-in per-user Task Scheduler integration.
//! The scheduled task uses the same EXE; no persistent watcher/service.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, HANDLE},
    System::Threading::CreateMutexW,
};
pub struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn wake_arg() -> bool {
    std::env::args_os().any(|a| a == "--wake" || a == "--wake-print")
}
pub fn background() -> bool {
    wake_arg() || std::env::args_os().any(|a| a == "--background")
}
pub fn acquire() -> Option<Instance> {
    let name = "Local\\InstaxDesktop.Instance.v1"
        .encode_utf16()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    let already = unsafe { GetLastError() } == 183;
    if h.is_null() {
        return None;
    }
    if already {
        unsafe {
            CloseHandle(h);
        }
        if !background() {
            let _ = crate::tray::send_control(crate::tray::Control::Show);
        }
        return None;
    }
    Some(Instance(h))
}
fn encoded(script: &str) -> String {
    let b = script
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    let chars = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for x in b.chunks(3) {
        let n = (x[0] as u32) << 16
            | (x.get(1).copied().unwrap_or(0) as u32) << 8
            | x.get(2).copied().unwrap_or(0) as u32;
        for i in 0..4 {
            out.push(if i > x.len() {
                '='
            } else {
                chars[((n >> (18 - i * 6)) & 63) as usize] as char
            });
        }
    }
    out
}
const MAX_ENCODED_ARG: usize = 24_000;

fn wrap_script(script: &str) -> String {
    format!(
        r#"$ProgressPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$OutputEncoding=[Console]::OutputEncoding
try {{
{script}
}} catch {{
  [Console]::WriteLine(('INSTAX_PS_ERROR: '+$_.FullyQualifiedErrorId+' | '+$_.Exception.Message))
  exit 1
}}"#
    )
}

pub fn powershell(script: &str) -> Result<String> {
    let script = wrap_script(script);
    let payload = encoded(&script);
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive"])
        .creation_flags(0x08000000);
    let r = if payload.len() <= MAX_ENCODED_ARG {
        command.args(["-EncodedCommand", &payload]).output()?
    } else {
        // Read the whole script before executing it. Unlike -Command -, this
        // preserves multiline syntax, script scope and here-strings.
        let bootstrap = encoded(r#"[Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
$source=[Console]::In.ReadToEnd()
& ([scriptblock]::Create($source))"#);
        let mut child = command
            .args(["-EncodedCommand", &bootstrap])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let write_result = child.stdin.take().context("PowerShell stdin unavailable")?
            .write_all(script.as_bytes());
        let output = child.wait_with_output()?;
        if output.status.success() {
            write_result.context("Cannot send PowerShell script")?;
        }
        output
    };
    let stdout = String::from_utf8_lossy(&r.stdout);
    ensure!(
        r.status.success(),
        "{}",
        stdout
            .lines()
            .find_map(|l| l.strip_prefix("INSTAX_PS_ERROR: "))
            .unwrap_or("PowerShell operation failed")
    );

    Ok(String::from_utf8_lossy(&r.stdout).trim().to_owned())
}
pub fn powershell_admin(script: &str) -> Result<String> {
    // Never nest the complete script in two EncodedCommand arguments.
    // The elevated bootstrap verifies the exact bytes before executing them.
    let source = wrap_script(script);
    let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
    let mut file = tempfile::Builder::new().prefix("instax-ps-").suffix(".txt").tempfile()?;
    file.write_all(source.as_bytes())?;
    file.flush()?;
    // Close the write handle before Windows PowerShell opens the file; retain
    // the TempPath guard until the elevated operation has finished.
    let path = file.into_temp_path();
    let literal = path.to_str().context("Invalid temporary script path")?.replace("'", "''");
    let bootstrap = format!(r#"$ErrorActionPreference='Stop'
$bytes=[IO.File]::ReadAllBytes('{literal}')
$sha=[Security.Cryptography.SHA256]::Create()
try {{ $actual=[BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','') }} finally {{ $sha.Dispose() }}
if($actual -ne '{digest}'){{throw 'Instax temporary script integrity check failed'}}
& ([scriptblock]::Create([Text.Encoding]::UTF8.GetString($bytes)))"#);
    let elevated = encoded(&bootstrap);
    let wrapped = format!(r#"$ErrorActionPreference='Stop'
if (([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {{
    & ([scriptblock]::Create([Text.Encoding]::Unicode.GetString([Convert]::FromBase64String('{elevated}'))))
}} else {{
    $p=Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -NonInteractive -WindowStyle Hidden -EncodedCommand {elevated}'
    if($p.ExitCode -ne 0){{throw 'Elevated operation failed or was cancelled'}}
    'Operation completed'
}}"#);
    let result = powershell(&wrapped);
    drop(path);
    result
}
pub fn should_start() -> bool {
    if !wake_arg() {
        return true;
    }
    // A previous portable version may be serving the same queue without the mutex.
    if std::net::TcpStream::connect_timeout(
        &"127.0.0.1:6319".parse().unwrap(),
        std::time::Duration::from_millis(100),
    )
    .is_ok()
    {
        return false;
    }
    if !crate::style::read_bool("WindowsPrinter", true) {
        return false;
    }
    if !std::env::args_os().any(|a| a == "--wake-print") && crate::protocol::usb_ports().is_ok_and(|p| !p.is_empty()) {
        return true;
    }
    let routes = crate::virtual_printer::wake_routes();
    match crate::spooler::has_pending(&routes) {
        Ok(pending) => pending,
        Err(_) => {
            // Rare fallback: preserve wake behavior if the spooler API fails.
            let names = routes.into_iter().map(|(n, marker)| format!("@{{Name='{}';Marker='{}'}}", n.replace("'", "''"), marker.replace("'", "''"))).collect::<Vec<_>>().join(",");
            powershell(&format!(r#"$ErrorActionPreference='SilentlyContinue'
foreach($entry in @({names})) {{
  $p=Get-Printer -Name $entry.Name
  if($p -and $p.DriverName -eq 'Microsoft IPP Class Driver' -and $p.Comment -eq $entry.Marker -and (Get-PrintJob -PrinterName $entry.Name | Select-Object -First 1)) {{'WAKE';break}}
}}"#)).is_ok_and(|s| s.lines().any(|l| l.trim() == "WAKE"))
        }
    }
}
fn configure_task(script: &str) -> Result<String> {
    match powershell(script) {
        Ok(v) => Ok(v),
        Err(e)
            if {
                let m = e.to_string().to_ascii_lowercase();
                m.contains("0x80070005")
                    || m.contains("permissiondenied")
                    || m.contains("accessdenied")
                    || m.contains("unauthorizedaccess")
                    || m.contains("0x80070005")
            } =>
        {
            powershell_admin(script)
        }
        Err(e) => Err(e),
    }
}
pub fn check_task() -> Result<String> {
    let exe = std::env::current_exe()?.to_string_lossy().replace("'", "''");
    powershell(&format!(r#"$ErrorActionPreference='Stop'
$t=Get-ScheduledTask -TaskName 'Instax Desktop - Wake' -ErrorAction SilentlyContinue
if(!$t){{'missing';return}}
if($t.State -eq 'Disabled'){{'disabled';return}}
if($t.Actions.Execute -ne '{exe}' -or $t.Actions.Arguments -ne '--wake'){{'stale';return}}
$p=Get-ScheduledTask -TaskName 'Instax Desktop - Print Wake' -ErrorAction SilentlyContinue
if(!$p -or $p.State -eq 'Disabled' -or $p.Actions.Execute -ne '{exe}' -or $p.Actions.Arguments -ne '--wake-print'){{'stale';return}}
if(!(@($p.Triggers | Where-Object {{$_.Subscription -like '*PrintService/Operational*' -and $_.Subscription -like '*EventID=800*'}}).Count)){{'stale';return}}
'current'"#))
}
pub fn configure(enable: bool) -> Result<String> {
    if !enable {
        configure_task(
            "$ErrorActionPreference='Stop'; foreach($name in @('Instax Desktop - Wake','Instax Desktop - Print Wake')){if(Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue){Unregister-ScheduledTask -TaskName $name -Confirm:$false}}; 'Automatic wake disabled'",
        )?;
        return Ok("Automatic wake disabled".into());
    }
    let sid = powershell(
        "$ErrorActionPreference='Stop'; [Security.Principal.WindowsIdentity]::GetCurrent().User.Value",
    )?;
    ensure!(
        sid.starts_with("S-1-")
            && sid
                .bytes()
                .all(|c| c.is_ascii_digit() || c == b'S' || c == b'-'),
        "Cannot determine interactive user SID"
    );
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    let exe = exe.replace("'", "''");
    // Run as the logged-in user, never SYSTEM or highest privileges.
    // Kernel-PnP Configuration is only a best-effort wake hint. A one-minute
    // scheduled retry also handles reconnects that generate no event and
    // queued documents while the application is not running.
    let script = format!(
        r#"$ErrorActionPreference='Stop'
$exe='{exe}';$sid='{sid}'
$cmd=[Security.SecurityElement]::Escape($exe)
$start=(Get-Date).AddSeconds(10).ToString('s')
$subscription=[Security.SecurityElement]::Escape('<QueryList><Query Id="0" Path="Microsoft-Windows-Kernel-PnP/Configuration"><Select Path="Microsoft-Windows-Kernel-PnP/Configuration">*[System[(EventID=410 or EventID=430)]]</Select></Query></QueryList>')
$printLog='Microsoft-Windows-PrintService/Operational'
$log=Get-WinEvent -ListLog $printLog
if(!$log.IsEnabled){{
 $log.IsEnabled=$true
 $log.SaveChanges()
}}
if(!(Get-WinEvent -ListLog $printLog).IsEnabled){{throw 'PrintService operational log not enabled'}}
$printSubscription=[Security.SecurityElement]::Escape('<QueryList><Query Id="0" Path="Microsoft-Windows-PrintService/Operational"><Select Path="Microsoft-Windows-PrintService/Operational">*[System[EventID=800]]</Select></Query></QueryList>')
$xml=@"
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Wake Instax Desktop on USB detection or pending local IPP documents.</Description></RegistrationInfo>
<Triggers>
<LogonTrigger><Enabled>true</Enabled><UserId>$sid</UserId></LogonTrigger>
<TimeTrigger><Repetition><Interval>PT1M</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition><StartBoundary>$start</StartBoundary><Enabled>true</Enabled></TimeTrigger>
<EventTrigger><Enabled>true</Enabled><Subscription>$subscription</Subscription></EventTrigger>
</Triggers>
<Principals><Principal id="Author"><UserId>$sid</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><AllowStartOnDemand>true</AllowStartOnDemand><Enabled>true</Enabled><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
<Actions Context="Author"><Exec><Command>$cmd</Command><Arguments>--wake</Arguments></Exec></Actions>
</Task>
"@
$printXml=$xml -replace '(?s)<Triggers>.*?</Triggers>', "<Triggers><EventTrigger><Enabled>true</Enabled><Subscription>$printSubscription</Subscription></EventTrigger></Triggers>"
$printXml=$printXml.Replace('<Arguments>--wake</Arguments>','<Arguments>--wake-print</Arguments>')
Register-ScheduledTask -TaskName 'Instax Desktop - Print Wake' -Xml $printXml -Force | Out-Null
Register-ScheduledTask -TaskName 'Instax Desktop - Wake' -Xml $xml -Force | Out-Null
$t=Get-ScheduledTask -TaskName 'Instax Desktop - Wake'
if($t.Actions.Execute -ne $exe -or $t.Actions.Arguments -ne '--wake' -or $t.Principal.RunLevel -ne 'Limited'){{throw 'Task verification failed'}}
$p=Get-ScheduledTask -TaskName 'Instax Desktop - Print Wake'
if($p.Actions.Execute -ne $exe -or $p.Actions.Arguments -ne '--wake-print' -or $p.Principal.RunLevel -ne 'Limited'){{throw 'Print task verification failed'}}
if(!(@($p.Triggers | Where-Object {{$_.Subscription -like '*PrintService/Operational*' -and $_.Subscription -like '*EventID=800*'}}).Count)){{throw 'Print event trigger not verified'}}
'Automatic wake enabled'"#
    );
    configure_task(&script)?;
    Ok("Automatic wake enabled".into())
}
#[cfg(test)]
mod tests {
    #[test]
    fn long_script_uses_non_argument_transport() {
        let script = "# long script\n".repeat(10_000);
        assert!(super::encoded(&super::wrap_script(&script)).len() > super::MAX_ENCODED_ARG);
        assert!(super::encoded(&super::wrap_script("'WAKE'")).len() < super::MAX_ENCODED_ARG);
    }
    #[test]
    #[ignore = "requires Windows PowerShell"]
    fn long_script_roundtrip() {
        let script = format!("{}\n'Příliš dlouhý skript'", "# padding\n".repeat(10_000));
        assert_eq!(super::powershell(&script).unwrap(), "Příliš dlouhý skript");
    }
    #[test]
    fn ps_encoding() {
        assert_eq!(super::encoded("A"), "QQA=");
        assert_eq!(super::encoded("AB"), "QQBCAA==");
    }
}
