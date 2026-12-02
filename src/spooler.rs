//! Read-only local spooler queries. No subprocess, network enumeration or disk polling.
use std::{collections::BTreeMap, mem::size_of, ptr::null};
use windows_sys::Win32::Graphics::Printing::{EnumPrintersW, PRINTER_ENUM_LOCAL, PRINTER_INFO_2W, OpenPrinterW, ClosePrinter, EnumJobsW, PRINTER_HANDLE, JOB_INFO_1W};
#[derive(Clone, Debug)]
pub enum QueueState { Missing, Foreign, Owned { jobs: u32, status: u32 } }
// Windows returns strings within the caller's buffer. Bound reads to that buffer.
fn string(p: *const u16, buffer: &[usize]) -> String {
    let base = buffer.as_ptr() as usize;
    let end = base + std::mem::size_of_val(buffer);
    let addr = p as usize;
    if addr < base || addr >= end || addr % 2 != 0 { return String::new(); }
    let slice = unsafe { std::slice::from_raw_parts(p, (end - addr) / 2) };
    let len = slice.iter().position(|v| *v == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len])
}
pub fn snapshot(routes: &[(String, String)]) -> std::io::Result<BTreeMap<String, QueueState>> {
    let mut result = routes.iter().map(|(name, _)| (name.clone(), QueueState::Missing)).collect::<BTreeMap<_,_>>();
    if routes.is_empty() { return Ok(result); }
    let mut needed = 0u32;
    let mut count = 0u32;
    let ok = unsafe { EnumPrintersW(PRINTER_ENUM_LOCAL, null(), 2, std::ptr::null_mut(), 0, &mut needed, &mut count) };
    if ok != 0 && needed == 0 { return Ok(result); }
    if needed == 0 { return Err(std::io::Error::last_os_error()); }
    for _ in 0..3 {
        if needed > 32*1024*1024 { return Err(std::io::Error::other("Spooler response too large")); }
        let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
        let cap = std::mem::size_of_val(buffer.as_slice()) as u32;
        let ok = unsafe { EnumPrintersW(PRINTER_ENUM_LOCAL, null(), 2, buffer.as_mut_ptr().cast(), cap, &mut needed, &mut count) };
        if ok == 0 {
            if needed > cap { continue; }
            return Err(std::io::Error::last_os_error());
        }
        if count as usize > cap as usize / size_of::<PRINTER_INFO_2W>() { return Err(std::io::Error::other("Invalid spooler response")); }
        let rows = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<PRINTER_INFO_2W>(), count as usize) };
        for row in rows {
            let name = string(row.pPrinterName, &buffer);
            let Some((key, marker)) = routes.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)) else { continue; };
            let owned = string(row.pDriverName, &buffer).eq_ignore_ascii_case("Microsoft IPP Class Driver") && string(row.pComment, &buffer) == *marker;
            result.insert(key.clone(), if owned { QueueState::Owned { jobs: row.cJobs, status: row.Status } } else { QueueState::Foreign });
        }
        return Ok(result);
    }
    Err(std::io::Error::other("Spooler changed during enumeration"))
}
pub fn has_pending(routes: &[(String, String)]) -> std::io::Result<bool> {
    Ok(snapshot(routes)?.values().any(|q| matches!(q, QueueState::Owned { jobs, .. } if *jobs > 0)))
}

struct PrinterHandle(PRINTER_HANDLE);
impl Drop for PrinterHandle {
    fn drop(&mut self) { unsafe { ClosePrinter(self.0); } }
}
/// Exact document-name match; no guessed timestamp if Windows renamed the job
/// or two jobs have the same name. Submitted is UTC in JOB_INFO_1W.
pub fn submitted_at(queue: &str, document: &str) -> Option<std::time::SystemTime> {
    use std::time::{Duration, UNIX_EPOCH};
    use windows_sys::Win32::{Foundation::FILETIME, System::Time::SystemTimeToFileTime};
    if document.is_empty() { return None; }
    let name = queue.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let mut raw = PRINTER_HANDLE::default();
    if unsafe { OpenPrinterW(name.as_ptr(), &mut raw, null()) } == 0 { return None; }
    let handle = PrinterHandle(raw);
    let mut needed = 0u32;
    let mut count = 0u32;
    unsafe { EnumJobsW(handle.0, 0, 256, 1, std::ptr::null_mut(), 0, &mut needed, &mut count); }
    if needed == 0 || needed > 8*1024*1024 { return None; }
    let mut buffer = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
    let cap = std::mem::size_of_val(buffer.as_slice()) as u32;
    if unsafe { EnumJobsW(handle.0, 0, 256, 1, buffer.as_mut_ptr().cast(), cap, &mut needed, &mut count) } == 0 || count >= 256 || count as usize > cap as usize / size_of::<JOB_INFO_1W>() { return None; }
    let jobs = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<JOB_INFO_1W>(), count as usize) };
    let mut matches = jobs.iter().filter(|j| string(j.pDocument, &buffer) == document);
    let job = matches.next()?;
    if matches.next().is_some() { return None; }
    let mut ft = FILETIME::default();
    if unsafe { SystemTimeToFileTime(&job.Submitted, &mut ft) } == 0 { return None; }
    let ticks = ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
    let unix = ticks.checked_sub(116_444_736_000_000_000)?;
    let submitted = UNIX_EPOCH.checked_add(Duration::from_secs(unix / 10_000_000))?.checked_add(Duration::from_nanos((unix % 10_000_000) * 100))?;
    std::time::SystemTime::now().duration_since(submitted).ok()?;
    Some(submitted)
}
