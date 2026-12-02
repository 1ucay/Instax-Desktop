# Instax Desktop

An unofficial, native Windows photo-printing application for Fujifilm INSTAX SHARE and Link printers. Prepare photographs, manage printers and print from Windows or a browser without relying on a mobile phone app.

[Download the latest Windows release](https://github.com/1ucay/Instax-Desktop/releases/latest)

> **Firmware updates are experimental and have NOT been tested on physical printers. Do not use the firmware updater on a device you cannot afford to lose.** A failed update can render a printer unusable. Offline inspection and simulation are not proof that flashing is safe. Original, unmodified firmware files are included in the Windows release.

## Features

- Native Rust application for Windows 10/11 x64, with Direct3D 11 rendering, Windows 11 Acrylic styling, system accent colours, light/dark themes and a notification-area menu.
- Guided connection, photo editing, preview and explicit print confirmation. Automatic discovery and manual connection options for supported USB, Wi-Fi/TCP and Bluetooth LE devices.
- Import JPEG, PNG, WebP, BMP, TIFF, GIF, ICO, HEIC/HEIF and AVIF (some variants may not be supported). Drag and drop, clipboard import, crop, pan, zoom, rotation and mirroring.
- Model-specific film geometry for Mini, Square and Wide. Full-resolution preparation, exact prepared-raster PNG export, colour presets, brightness, contrast, saturation, warmth, tint, sharpness, shadows, highlights, midtones, histogram, automatic tone and white balance.
- Printer information, film remaining, battery/charging, firmware version and lifetime print counter when reported by the printer. Keep-awake and shutdown features on compatible models.
- Local Windows IPP virtual printers with model-specific paper sizes, queue monitoring, individual registration/removal and bulk removal. Print jobs open the editor for review before physical printing.
- Event-driven Windows wake-up with a periodic fallback; native spooler queries, automatic startup path checks and print wake latency diagnostics.
- Built-in web interface and authenticated REST API for remote editing, preview, status and printing. The desktop and web interfaces share the printer worker; physical printing requires explicit confirmation. Localhost is recommended; plain HTTP on a LAN is not encrypted.
- Print history, local previews, print status and safeguards against accidentally repeating a print after an ambiguous failure.
- Approximate film cost in CZK, USD or EUR, selected automatically by application language. English, Czech and German translations. Override the price in settings or edit the adjacent `film-prices.json`.
- Protocol diagnostics, exportable logs, experimental firmware inventory, hash verification and offline simulation. Optional LUT/FDIA research tools use separately supplied reference data; they are not a calibrated manufacturer colour engine.

## Printer compatibility

| Model | Connection / status |
| --- | --- |
| INSTAX SHARE SP-3 | USB and Wi-Fi/TCP printing; physical USB protocol previously verified. The current release still needs broader real-world testing. |
| INSTAX SHARE SP-2 | Experimental Wi-Fi/TCP printing; not physically verified. |
| INSTAX SHARE SP-1 | Identification/diagnostics only; printing disabled. |
| INSTAX Mini Link 1 / 2 / 3 | Experimental Bluetooth LE printing where the model and JPEG capability are confirmed; not physically verified. USB service diagnostics are model-dependent. |
| INSTAX Square Link | Experimental Bluetooth LE printing; not physically verified. |
| INSTAX Link WIDE | Experimental Bluetooth LE printing; not physically verified. |
| INSTAX Mini Link+ / Link WIDE 2 | Detection/diagnostics only; printing disabled. |

Compatibility depends on the device and firmware. Unknown models or unexpected capabilities are rejected. This is a community development project, not an official Fujifilm driver.

## Getting started

1. Download the Windows x64 ZIP from Releases, extract it to a permanent folder and run `instax-desktop.exe`. No Python or browser runtime is required for the native application.
2. Turn on the printer, select the appropriate transport and connect. For SHARE Wi-Fi models, connect Windows to the printer's Wi-Fi network first if needed.
3. Choose a photograph, adjust the crop and review the prepared image. Confirm printing only when the correct printer and film are ready.
4. Optionally register a Windows virtual printer in Settings, enable automatic wake-up, or enable the web interface and follow the in-app API instructions.

Keep the entire extracted folder together, including `film-prices.json` and the `firmware/` directory. The firmware archive is already included; no additional download, APK extraction or import is required. The release is portable; Windows printer registration and scheduled wake tasks may require permission. Moving the EXE can require re-registering automatic startup. No installer is included.

## Included firmware and safety

The portable Windows release includes the original, unmodified manufacturer firmware archive at firmware/firmware.zip and its SHA-256 manifest at firmware/manifest.json. No separate firmware download or preparation is required.

The archive contains 35 firmware payloads covering the following printer families:

- INSTAX SHARE SP-2 and SP-3
- INSTAX Mini Link 3 and Mini Link+
- INSTAX Square Link
- INSTAX Link WIDE and Link WIDE 2

All 35 payloads were checked byte-for-byte against the original manufacturer packages. Instax Desktop verifies their size and SHA-256 hashes against its pinned manifest. These checks do not authenticate manufacturer signatures or establish hardware compatibility. The included reference versions are not necessarily the latest firmware.

**Firmware updates have NOT been tested on physical printers.** The presence of a firmware file does not mean that updating the corresponding model is supported. Firmware inspection and offline simulation are experimental; a failed flash can render a printer unusable. Use official manufacturer update methods for real devices.

The firmware remains the property of its respective copyright holders and is not covered by the application source-code license. No claim of manufacturer endorsement or redistribution permission is made.

## Build from source

Requirements: Windows x64, Rust 1.98+ with the `stable-x86_64-pc-windows-gnullvm` toolchain, LLVM-MinGW UCRT (including `llvm-windres`), and PowerShell. Set `LLVM_MINGW_BIN` to the LLVM-MinGW bin directory if it is not already on PATH.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnullvm
powershell.exe -NoProfile -File .\Build-Release.ps1
```

The build script prepares the NASM-free decoder, runs Rust tests, builds the optimized EXE and remaps local compiler paths. The source repository contains the firmware manifest but not the firmware archive. For firmware-dependent tests, copy the matching firmware/firmware.zip from the Windows release into assets/firmware/ before building. Seven firmware-dependent tests are skipped when the archive is absent. The long PowerShell round-trip test is ignored by default. See [REST API](REST-API.md) and [third-party notices](THIRD-PARTY-NOTICES.md).

## Verification

Version 1.0.0 is the public version baseline. Development validation previously passed 167 Rust tests, zero failed and one was ignored. This does not certify every physical printer or firmware update. The public release was rebuilt with remapped compiler paths to avoid disclosing the build machine's user directory. Feedback and model-specific test results are welcome.

## License and attribution

Project license: AGPL-3.0-only. See [LICENSE](LICENSE) and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for attribution and dependency notices. INSTAX and Fujifilm are trademarks of their respective owner. This project is independent and is not affiliated with or endorsed by Fujifilm.
