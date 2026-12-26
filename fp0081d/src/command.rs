//! The complete list of commands this program can send.
//!
//! This is a safety rule: a command that is not in this enum cannot be sent, because
//! `Transport::exchange` only accepts a `Packet`, and a packet can only be made from a `Command`
//! or by the handshake in `secure`. Nothing here erases, partitions or writes
//! the sensor's flash, and nothing resets its pairing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Read the ROM version. Changes nothing.
    RomInfo,
    /// Read the flash size and the partition list. Changes nothing.
    FlashInfo,
    /// Read the 4096 bytes of pairing data (partition 1). Changes nothing.
    ReadPairing,
    /// Asked by the original driver at the start. Its meaning is unknown; only the status is used.
    Unknown19,
    /// Ask about a firmware extension. This sensor has none and answers status 04b0.
    FirmwareExtension,
    /// A signed Synaptics program (485 bytes) that must run before anything else.
    Init,
    /// The signed Synaptics program (6677 bytes) that takes pictures. Lives in the sensor's
    /// memory only and is gone after a restart.
    CaptureProgram,
    /// Start taking pictures. Holds the settings and this sensor's own calibration.
    StartCapture,
    /// Is a picture ready? Status 0 is yes, 1 is not yet.
    PollFrame,
    /// Read the next part of a picture, up to 4800 bytes.
    ReadFrame,
    /// Stop taking pictures.
    StopCapture,
    /// Restart the sensor. It leaves the USB bus for a moment. Erases nothing.
    Restart,
}

impl Command {
    /// Every command, so tests can check the whole list.
    #[cfg(test)]
    pub const ALL: [Command; 12] = [
        Command::RomInfo,
        Command::FlashInfo,
        Command::ReadPairing,
        Command::Unknown19,
        Command::FirmwareExtension,
        Command::Init,
        Command::CaptureProgram,
        Command::StartCapture,
        Command::PollFrame,
        Command::ReadFrame,
        Command::StopCapture,
        Command::Restart,
    ];

    /// The bytes sent over USB.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Command::RomInfo => &[0x01],
            Command::FlashInfo => &[0x3e],
            // read, partition 1, always 1, u16 0, u32 address 0, u32 size 0x1000
            Command::ReadPairing => &[0x40, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0x10, 0, 0],
            Command::Unknown19 => &[0x19],
            Command::FirmwareExtension => &[0x43, 0x02],
            Command::Init => include_bytes!("../blobs/init_485.bin"),
            Command::CaptureProgram => include_bytes!("../../blobs_81/enroll_blob_6677.bin"),
            Command::StartCapture => include_bytes!("../../blobs_81/capture_cmd_13729.bin"),
            Command::PollFrame => &[0x78, 0, 0, 0, 0],
            Command::ReadFrame => &[0x78, 0xc0, 0x12, 0, 0],
            Command::StopCapture => &[0x04],
            Command::Restart => &[0x05, 0x02, 0x00],
        }
    }
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    #[test]
    fn no_dangerous_command_exists() {
        // 08 write register, 10 reset step, 3f erase, 41 write flash, 42 write signature,
        // 4f partition
        let dangerous = [0x08, 0x10, 0x3f, 0x41, 0x42, 0x4f];
        for c in Command::ALL {
            assert!(!dangerous.contains(&c.bytes()[0]), "{c:?}");
        }
    }

    /// Command 06 runs a signed program. Some of those erase the sensor or allow writing, so
    /// only these two exact programs may be here. The same for the long capture command.
    #[test]
    fn only_the_known_programs_exist() {
        let known = [
            (
                Command::Init,
                "854b90943a8b865ca237b686112381d15460f715c88147ff6d83d7b8d264b1db",
            ),
            (
                Command::CaptureProgram,
                "106d036c2b177f6d2380d3148c8737d7e1462ad7c1df6b8f93912e76f1ddcdb4",
            ),
            (
                Command::StartCapture,
                "8bd65a26adec1793941f49651aae5bd91215c92fe6b7d77b08a6b7f6e396bf83",
            ),
        ];
        for c in Command::ALL {
            let hash: String = Sha256::digest(c.bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            match known.iter().find(|(k, _)| *k == c) {
                Some((_, expected)) => assert_eq!(hash, *expected, "{c:?}"),
                None => assert!(c.bytes()[0] != 0x06 && c.bytes().len() <= 13, "{c:?}"),
            }
        }
    }
}
