// Unit tests must use the console subsystem so libtest can report failures.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#[cfg(windows)]
macro_rules! local_format {
    ($cs:literal,$en:literal,$de:literal $(,$arg:expr)* $(,)?) => {
        match crate::i18n::language() {
            crate::i18n::Language::Cs=>format!($cs $(,$arg)*),
            crate::i18n::Language::En=>format!($en $(,$arg)*),
            crate::i18n::Language::De=>format!($de $(,$arg)*),
        }
    };
}
mod ble;
mod color_lut;
#[cfg(windows)]
#[allow(dead_code, unsafe_op_in_unsafe_fn)]
mod composed_glass;
#[cfg(windows)]
#[allow(dead_code, unsafe_op_in_unsafe_fn)]
mod dx11;
#[cfg(any(windows, test))]
mod engine_profiles;
mod fdia_auto;
#[cfg(any(windows, test))]
mod fdia_parameters;
#[cfg(windows)]
mod fdia_preview;
#[cfg(any(windows, test))]
mod fdia_profile;
#[cfg(any(windows, test))]
mod fdia_render;
#[cfg(any(windows, test))]
mod film_prices;
mod firmware;
#[cfg(any(windows, test))]
mod firmware_bundle;
mod firmware_inventory;
mod firmware_online;
#[cfg(windows)]
#[allow(dead_code, unsafe_op_in_unsafe_fn)]
mod glass;
#[cfg(windows)]
mod gui;
mod history;
#[cfg(windows)]
mod i18n;
#[cfg(any(windows, test))]
mod jpeg_research;
#[cfg(windows)]
mod link_serial;
#[cfg(windows)]
mod lut_studio;
#[cfg(windows)]
#[allow(dead_code, unsafe_op_in_unsafe_fn)]
mod native_ui;
mod photo;
#[cfg(windows)]
mod popup_fade;
#[cfg(windows)]
mod profile_studio;
mod protocol;
#[cfg(any(windows, test))]
mod share_live;
mod share_update;
#[cfg(windows)]
mod spooler;
#[cfg(windows)]
mod style;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod virtual_printer;
#[cfg(windows)]
mod web;
#[cfg(windows)]
mod wifi;
#[cfg(windows)]
mod windows_wake;
#[cfg(windows)]
mod worker;
#[cfg(windows)]
mod desktop {
    pub(crate) fn trace(line: &str) {
        if std::env::var_os("INSTAX_GUI_TRACE").is_some() {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(std::env::temp_dir().join("instax-desktop.log"))
            {
                let _ = writeln!(f, "{line}");
            }
        }
    }
}
#[cfg(windows)]
fn main() {
    if let Some(enable) = std::env::args_os().find_map(|a| {
        if a == "--enable-wake" {
            Some(true)
        } else if a == "--disable-wake" {
            Some(false)
        } else {
            None
        }
    }) {
        let result = windows_wake::configure(enable);
        if let Err(e) = &result {
            let _ = std::fs::write(
                std::env::temp_dir().join("instax-wake-error.log"),
                format!("{e:#}"),
            );
        }
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    }
    let Some(_instance) = windows_wake::acquire() else {
        return;
    };
    if !windows_wake::should_start() {
        return;
    }
    if let Err(e) = gui::run() {
        let msg = format!("Instax Desktop: {e:#}");
        let _ = std::fs::write(std::env::temp_dir().join("instax-error.log"), &msg);
        let _ = rfd::MessageDialog::new()
            .set_title("Instax Desktop")
            .set_description(&msg)
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("GUI requires Windows.");
}
