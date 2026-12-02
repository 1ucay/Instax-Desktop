# Attribution and licenses

- Instax protocol reimplemented from user-supplied instax_api, copyright 2016 James Sutton, MIT (see licenses/instax-api-MIT.txt). Reference https://github.com/jpwsutton/instax_api and issue #4.
- Native appearance and Windows host adapted from the user-supplied BIOS Manager 0.4.11 (MIT notice retained in licenses/BIOS-MIT.txt). Several supplied modules are marked SPDX-License-Identifier: AGPL-3.0-only and adapted from Reolink Desktop 0.21.84. Original SPDX notices retained. The combined source project is marked AGPL-3.0-only; complete license text: https://www.gnu.org/licenses/agpl-3.0.txt. The source is included in this archive.
- egui, egui-winit, winit, windows-rs/windows-sys, image, rfd, anyhow, serde, heic-rs, avif-decode and transitive dependencies: see their respective upstream crate licenses. `cargo metadata` after dependency resolution provides the exact crate inventory. No third-party binaries are redistributed in this source-only archive.
- Application icon drawn for this project, no Fujifilm logo. INSTAX SHARE is a trademark of Fujifilm. This is an unofficial application.

- The B8/01 timer-extension wire format was independently reconstructed from static analysis of the user-supplied INSTAX SHARE Android APK 3.4.10. No original mobile APK or its application code is included. The separate manufacturer firmware archive in the Windows release is described below.

- Protocol behavior additionally reviewed against https://github.com/mbutrovich/instax_api and https://github.com/marcin-sielski/instax_api (see FORK-REVIEW.md). No Python modules bundled.

- USB CDC transport uses serialport-rs 4.10.1 (upstream crate license); see https://docs.rs/serialport/4.10.1/serialport/. Control-frame regression fixtures are derived from the successful user-provided USB capture; no photo, APK or full captures are redistributed.

Windows release: firmware/firmware.zip contains 35 original, unmodified manufacturer firmware payloads, with SHA-256 hashes in firmware/manifest.json. The application source license does not apply to manufacturer firmware. Manufacturer copyrights and trademarks remain with their respective owners; redistribution permission has not been established. Original APKs and private research files are not included. Firmware updates have not been tested on physical printers.
