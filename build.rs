//! Embeds Windows VERSIONINFO and the app's ICO resource in the executable.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/firmware/firmware.zip");
    println!("cargo:rerun-if-changed=assets/firmware/manifest.json");
    // Cargo OUT_DIR is <profile>/build/<package-hash>/out.
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let dir = out
        .ancestors()
        .nth(3)
        .expect("Cargo profile directory")
        .join("firmware");
    std::fs::create_dir_all(&dir).expect("Create firmware sidecar directory");
    let source = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/firmware");
    for name in ["firmware.zip", "manifest.json"] {
        if name == "firmware.zip" && !source.join(name).is_file() { continue; }
        std::fs::copy(source.join(name), dir.join(name)).expect("Stage external firmware package");
    }
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=tray-color.ico");
    println!("cargo:rerun-if-changed=tray-white.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let source = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("app.rc");
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("instax-desktop-resources.o");
    let tool = env::var("WINDRES").unwrap_or_else(|_| "llvm-windres".to_owned());
    let result = Command::new(tool)
        .arg("-i")
        .arg(&source)
        .arg("-o")
        .arg(&object)
        .arg("-O")
        .arg("coff")
        .arg("-F")
        .arg("pe-x86-64")
        .status();
    match result {
        Ok(status) if status.success() => println!(
            "cargo:rustc-link-arg-bin=instax-desktop={}",
            object.display()
        ),
        Ok(status) => {
            panic!("llvm-windres failed with {status}; EXE metadata and tray icon would be missing")
        }
        Err(error) => {
            panic!("Cannot run llvm-windres: {error}; EXE metadata and tray icon would be missing")
        }
    }
}
