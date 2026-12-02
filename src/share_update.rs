//! Static reconstruction of the SHARE 3.4.10 TCP firmware exchange.
//! Shared packet state machine; offline simulations use an in-memory peer.
//! The experimental device adapter lives separately in protocol.rs.
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Simulation {
    pub model: String,
    pub image_bytes: usize,
    pub block_bytes: usize,
    pub acknowledged_blocks: usize,
    pub request_frames: usize,
    pub request_bytes: usize,
    pub synthetic_reserve_replies: usize,
    pub synthetic_program_number_matches: bool,
    pub image_matches: bool,
    pub transport: &'static str,
    pub flash_supported: bool,
}
impl Simulation {
    pub fn text(&self) -> String {
        format!(
            "SHARE 3.4.10 · OFFLINE SIMULATION\n{} · {} B · {} × {} B\nBF → A0 → A1 × {} → A2 → A6 → A7 → C6\n{} request frames · {} wire bytes · {} synthetic reserve reply\nImage reconstructed: {} · synthetic program number match: {}\nNo printer connection. Hardware compatibility, physical flash and restart are NOT verified.",
            self.model,
            self.image_bytes,
            self.acknowledged_blocks,
            self.block_bytes,
            self.acknowledged_blocks,
            self.request_frames,
            self.request_bytes,
            self.synthetic_reserve_replies,
            self.image_matches,
            self.synthetic_program_number_matches
        )
    }
}

// The exact same packet/ACK state machine is used by the mock and the explicitly
// enabled device adapter. An error is terminal: no command or data block is replayed.
#[cfg(any(windows, test))]
use crate::protocol::Response;
#[cfg(any(windows, test))]
use anyhow::{Context, Result, ensure};
#[cfg(any(windows, test))]
pub(crate) trait Exchange {
    fn request(&mut self, cmd: u8, payload: &[u8]) -> Result<Response>;
    fn receive(&mut self, cmd: u8) -> Result<Response>;
    fn programming_connection(&mut self) -> Result<()> {
        Ok(())
    }
}
#[cfg(any(windows, test))]
pub(crate) fn validate_image(model: &str, image: &[u8]) -> Result<()> {
    use sha2::{Digest, Sha256};
    ensure!(image.len() == 896 * 1024, "Unexpected image length");
    let hash = match model {
        "SP-2" => "ce4489ad4b70feab0a69c49b1d85b84b13dbe91b45bde26779bf7e69c1b5b8ac",
        "SP-3" => "f1f106cd4945330e849b23077117fd9c6c0412abd46dc317f5e44efd7e4ba3b6",
        _ => anyhow::bail!("Unsupported SHARE model"),
    };
    ensure!(
        format!("{:x}", Sha256::digest(image)) == hash,
        "Image/model hash mismatch"
    );
    Ok(())
}
#[cfg(any(windows, test))]
fn ack(peer: &mut impl Exchange, cmd: u8, payload: &[u8]) -> Result<Response> {
    let r = peer.request(cmd, payload)?;
    ensure!(r.code == 0, "Command {cmd:02X} rejected: {:02X}", r.code);
    Ok(r)
}
#[cfg(any(windows, test))]
fn program_number(r: &Response) -> Result<u16> {
    Ok(u16::from_be_bytes(
        r.payload
            .get(4..6)
            .context("Missing program number")?
            .try_into()?,
    ))
}
#[cfg(any(windows, test))]
fn deferred(peer: &mut impl Exchange, cmd: u8, reserves: &mut usize) -> Result<Response> {
    let mut r = peer.request(cmd, &[])?;
    let start = std::time::Instant::now();
    while r.code == 0x7f {
        ensure!(
            *reserves < 128 && start.elapsed() < std::time::Duration::from_secs(180),
            "Reserved response deadline exceeded"
        );
        *reserves += 1;
        r = peer.receive(cmd)?;
    }
    ensure!(r.code == 0, "Command {cmd:02X} rejected: {:02X}", r.code);
    Ok(r)
}
#[cfg(any(windows, test))]
pub(crate) fn stage_and_program(
    image: &[u8],
    peer: &mut impl Exchange,
    mut progress: impl FnMut(f32, &'static str),
) -> Result<(u16, usize)> {
    ensure!(image.len() == 896 * 1024, "Unexpected image size");
    progress(0., "BF · preparing transfer");
    ack(peer, 0xbf, &[])?;
    let mut p = [0u8; 8];
    p[..4].copy_from_slice(&0x0802_0000u32.to_be_bytes());
    p[4..].copy_from_slice(&896u32.to_be_bytes());
    ack(peer, 0xa0, &p)?;
    let mut payload = [0u8; 1028];
    for (index, block) in image.chunks_exact(1024).enumerate() {
        payload[..4].copy_from_slice(&(index as u32).to_be_bytes());
        payload[4..].copy_from_slice(block);
        let r = ack(peer, 0xa1, &payload)?;
        ensure!(
            r.payload.get(..4) == Some(&(index as u32).to_be_bytes()[..]),
            "A1 ACK index mismatch"
        );
        if index % 16 == 0 || index == 895 {
            progress(
                0.8 * (index + 1) as f32 / 896.,
                "A1 · transferring firmware",
            );
        }
    }
    ack(peer, 0xa2, &[])?;
    progress(0.82, "A2 · transfer acknowledged");
    peer.programming_connection()?;
    let mut reserves = 0;
    progress(0.85, "A6 · update preparation; do not interrupt");
    deferred(peer, 0xa6, &mut reserves)?;
    progress(0.95, "A7 · programming; do not interrupt");
    let r = deferred(peer, 0xa7, &mut reserves)?;
    let number = program_number(&r)?;
    progress(1., "A7 acknowledged; device result not yet verified");
    Ok((number, reserves))
}

#[cfg(any(windows, test))]
mod offline {
    use super::Simulation;
    use crate::protocol::{Response, packet};
    use anyhow::{Result, ensure};
    const BASE: u32 = 0x0802_0000;
    const BLOCK: usize = 1024;
    const COUNT: usize = 896;
    const SESSION: u32 = 0x1234_5678;
    const PIN: u16 = 0; // fixture only, not a real printer PIN
    const PROGRAM: u16 = 0x1234; // synthetic number, not a vendor constant
    const BF: u8 = 0xbf;
    const PREP: u8 = 0xa0;
    const DATA: u8 = 0xa1;
    const END: u8 = 0xa2;
    const UPDATE: u8 = 0xa6;
    const PROGRAM_ROM: u8 = 0xa7;
    const RESULT: u8 = 0xc6;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Phase {
        Initial,
        Ready,
        Receiving,
        Staged,
        Reserve,
        Program,
        Result,
        Complete,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Fault {
        None,
        WrongIndex,
        WrongSession,
        CorruptChecksum,
        MissingAck,
        RejectBlock,
        MissingProgramAck,
        WrongProgramNumber,
    }
    struct Peer {
        phase: Phase,
        image: Vec<u8>,
        count: usize,
        frames: usize,
        bytes: usize,
        fault: Fault,
    }
    fn checksum(b: &[u8]) -> u16 {
        !b.iter().fold(0u16, |a, &x| a.wrapping_add(u16::from(x)))
    }
    fn response(cmd: u8, code: u8, payload: &[u8]) -> Vec<u8> {
        let len = (20 + payload.len()) as u16;
        let mut b = vec![0x2a, cmd];
        b.extend(len.to_be_bytes());
        b.extend(SESSION.to_be_bytes());
        b.extend([0; 4]);
        b.extend([code, 0, 0, 0x38]);
        b.extend(payload);
        let sum = checksum(&b);
        b.extend(sum.to_be_bytes());
        b.extend([13, 10]);
        b
    }
    impl Peer {
        fn new(fault: Fault) -> Self {
            Self {
                phase: Phase::Initial,
                image: Vec::with_capacity(COUNT * BLOCK),
                count: 0,
                frames: 0,
                bytes: 0,
                fault,
            }
        }
        fn exchange(&mut self, frame: &[u8]) -> Result<Vec<u8>> {
            self.frames += 1;
            self.bytes += frame.len();
            ensure!(
                frame.len() >= 16 && frame[0] == 0x24,
                "bad synthetic request header"
            );
            ensure!(
                u16::from_be_bytes(frame[2..4].try_into()?) as usize == frame.len(),
                "bad synthetic request length"
            );
            ensure!(
                frame[4..8] == SESSION.to_be_bytes()
                    && frame[8..10] == PIN.to_be_bytes()
                    && frame[10..12] == [0, 0],
                "bad synthetic request identity"
            );
            let end = frame.len() - 4;
            ensure!(
                frame[end + 2..] == [13, 10]
                    && checksum(&frame[..end])
                        == u16::from_be_bytes(frame[end..end + 2].try_into()?),
                "bad synthetic request checksum"
            );
            let cmd = frame[1];
            let payload = &frame[12..end];
            match (self.phase, cmd) {
                (Phase::Initial, BF) => {
                    ensure!(payload.is_empty(), "BF payload");
                    self.phase = Phase::Ready;
                    Ok(response(cmd, 0, &[]))
                }
                (Phase::Ready, PREP) => {
                    ensure!(payload.len() == 8, "A0 payload");
                    ensure!(
                        payload[..4] == BASE.to_be_bytes()
                            && payload[4..] == (COUNT as u32).to_be_bytes(),
                        "A0 address/count"
                    );
                    self.phase = Phase::Receiving;
                    Ok(response(cmd, 0, &[]))
                }
                (Phase::Receiving, DATA) => {
                    ensure!(
                        payload.len() == BLOCK + 4 && self.count < COUNT,
                        "A1 length/count"
                    );
                    let index = u32::from_be_bytes(payload[..4].try_into()?);
                    ensure!(index as usize == self.count, "A1 sequence");
                    self.image.extend_from_slice(&payload[4..]);
                    self.count += 1;
                    if index == 3 && self.fault == Fault::MissingAck {
                        anyhow::bail!("synthetic missing A1 ACK");
                    }
                    let ack = if index == 3 && self.fault == Fault::WrongIndex {
                        index + 1
                    } else {
                        index
                    };
                    let mut r = response(
                        cmd,
                        if index == 3 && self.fault == Fault::RejectBlock {
                            0xf6
                        } else {
                            0
                        },
                        &ack.to_be_bytes(),
                    );
                    if index == 3 && self.fault == Fault::WrongSession {
                        r[7] ^= 1;
                        let end = r.len() - 4;
                        let c = checksum(&r[..end]);
                        r[end..end + 2].copy_from_slice(&c.to_be_bytes());
                    }
                    if index == 3 && self.fault == Fault::CorruptChecksum {
                        let end = r.len() - 4;
                        r[end] ^= 1;
                    }
                    Ok(r)
                }
                (Phase::Receiving, END) => {
                    ensure!(
                        payload.is_empty() && self.count == COUNT,
                        "A2 before all blocks"
                    );
                    self.phase = Phase::Staged;
                    Ok(response(cmd, 0, &[]))
                }
                (Phase::Staged, UPDATE) => {
                    ensure!(payload.is_empty(), "A6 payload");
                    self.phase = Phase::Reserve;
                    Ok(response(cmd, 0x7f, &[]))
                }
                (Phase::Program, PROGRAM_ROM) => {
                    ensure!(payload.is_empty(), "A7 payload");
                    self.phase = Phase::Result;
                    if self.fault == Fault::MissingProgramAck {
                        anyhow::bail!("synthetic missing A7 ACK; result uncertain");
                    }
                    let mut p = [0u8; 6];
                    p[4..6].copy_from_slice(&PROGRAM.to_be_bytes());
                    Ok(response(cmd, 0, &p))
                }
                (Phase::Result, RESULT) => {
                    ensure!(payload.is_empty(), "C6 payload");
                    self.phase = Phase::Complete;
                    let mut p = [0u8; 6];
                    let number = if self.fault == Fault::WrongProgramNumber {
                        PROGRAM + 1
                    } else {
                        PROGRAM
                    };
                    p[4..6].copy_from_slice(&number.to_be_bytes());
                    Ok(response(cmd, 0, &p))
                }
                _ => anyhow::bail!(
                    "unexpected synthetic phase/command {:?}/{cmd:02x}",
                    self.phase
                ),
            }
        }
        fn receive_reserved_completion(&mut self) -> Result<Vec<u8>> {
            ensure!(
                self.phase == Phase::Reserve,
                "not waiting for A6 completion"
            );
            self.phase = Phase::Program;
            Ok(response(UPDATE, 0, &[]))
        }
    }
    impl super::Exchange for Peer {
        fn request(&mut self, cmd: u8, payload: &[u8]) -> Result<Response> {
            Response::parse(
                &self.exchange(&packet(cmd, SESSION, PIN, payload)?)?,
                cmd,
                SESSION,
            )
        }
        fn receive(&mut self, cmd: u8) -> Result<Response> {
            Response::parse(&self.receive_reserved_completion()?, cmd, SESSION)
        }
    }
    fn run(model: &str, image: &[u8], peer: &mut Peer) -> Result<Simulation> {
        super::validate_image(model, image)?;
        let reserves = super::stage_and_program(image, peer, |_, _| {})?;
        let r = super::ack(peer, RESULT, &[])?;
        let result = super::program_number(&r)?;
        ensure!(reserves.0 == result, "synthetic program number mismatch");
        ensure!(
            peer.image.as_slice() == image && peer.phase == Phase::Complete,
            "synthetic image reconstruction mismatch"
        );
        Ok(Simulation {
            model: model.into(),
            image_bytes: image.len(),
            block_bytes: BLOCK,
            acknowledged_blocks: peer.count,
            request_frames: peer.frames,
            request_bytes: peer.bytes,
            synthetic_reserve_replies: reserves.1,
            synthetic_program_number_matches: true,
            image_matches: true,
            transport: "in_memory_only",
            flash_supported: false,
        })
    }
    pub(super) fn simulate(model: &str, image: &[u8]) -> Result<Simulation> {
        run(model, image, &mut Peer::new(Fault::None))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::{Cursor, Read};
        fn asset(model: &str) -> Vec<u8> {
            let e = crate::firmware_bundle::catalog()
                .files
                .iter()
                .find(|e| e.model == model && e.variant == "SHARE")
                .unwrap();
            let mut z =
                zip::ZipArchive::new(Cursor::new(crate::firmware_bundle::verified_zip().unwrap()))
                    .unwrap();
            let mut b = Vec::new();
            z.by_name(&e.path).unwrap().read_to_end(&mut b).unwrap();
            crate::firmware::decode_bundled_share(&b).unwrap().1
        }
        #[test]
        fn complete_images() {
            for model in ["SP-2", "SP-3"] {
                let image = asset(model);
                let s = simulate(model, &image).unwrap();
                assert_eq!(s.acknowledged_blocks, 896);
                assert_eq!(s.request_frames, 902);
                assert_eq!(s.request_bytes, 896 * 1044 + 6 * 16 + 8);
                assert!(!s.flash_supported);
                assert!(s.image_matches);
            }
        }
        #[test]
        fn aborts_before_program_on_bad_block() {
            let image = asset("SP-3");
            for f in [
                Fault::WrongIndex,
                Fault::WrongSession,
                Fault::CorruptChecksum,
                Fault::MissingAck,
                Fault::RejectBlock,
            ] {
                let mut p = Peer::new(f);
                assert!(run("SP-3", &image, &mut p).is_err());
                assert_eq!(p.frames, 6);
                assert_eq!(p.phase, Phase::Receiving);
            }
        }
        #[test]
        fn never_replays_program_and_checks_result() {
            let image = asset("SP-3");
            let mut p = Peer::new(Fault::MissingProgramAck);
            assert!(run("SP-3", &image, &mut p).is_err());
            assert_eq!(p.frames, 901);
            assert_eq!(p.phase, Phase::Result);
            let mut p = Peer::new(Fault::WrongProgramNumber);
            assert!(run("SP-3", &image, &mut p).is_err());
            assert_eq!(p.frames, 902);
        }
        #[test]
        fn rejects_cross_model_before_first_frame() {
            let image = asset("SP-2");
            let mut p = Peer::new(Fault::None);
            assert!(run("SP-3", &image, &mut p).is_err());
            assert_eq!(p.frames, 0);
        }
    }
}
#[cfg(any(windows, test))]
pub(crate) fn simulate(model: &str, image: &[u8]) -> anyhow::Result<Simulation> {
    offline::simulate(model, image)
}
