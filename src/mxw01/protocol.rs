//! Wire protocol for the MXW01 family.

pub const SERVICE_UUID: &str = "0000ae30-0000-1000-8000-00805f9b34fb";
pub const SERVICE_UUID_ALT: &str = "0000af30-0000-1000-8000-00805f9b34fb";
pub const CONTROL_UUID: &str = "0000ae01-0000-1000-8000-00805f9b34fb";
pub const NOTIFY_UUID: &str = "0000ae02-0000-1000-8000-00805f9b34fb";
pub const DATA_UUID: &str = "0000ae03-0000-1000-8000-00805f9b34fb";

pub const CMD_STATUS: u8 = 0xA1;
pub const CMD_INTENSITY: u8 = 0xA2;
pub const CMD_FEED: u8 = 0xA3;
pub const CMD_PRINT: u8 = 0xA9;
pub const CMD_COMPLETE: u8 = 0xAA;
pub const CMD_BATTERY: u8 = 0xAB;
pub const CMD_CANCEL: u8 = 0xAC;
pub const CMD_FLUSH: u8 = 0xAD;
pub const CMD_PRINT_TYPE: u8 = 0xB0;
pub const CMD_VERSION: u8 = 0xB1;
pub const CMD_LEARN: u8 = 0xB2;

pub const MODE_1BPP: u8 = 0x00;
pub const MODE_4BPP: u8 = 0x02;
pub const MODE_LABEL_GAP: u8 = 0x03;

/// Learn the label pitch and position to the first gap. The official app
/// sends these two frames with a `00` footer; keep them byte-for-byte.
pub const CALIBRATE_FRAME: [u8; 9] = [0x22, 0x21, CMD_LEARN, 0, 1, 0, 0, 0, 0];
pub const POSITION_FRAME: [u8; 10] = [0x22, 0x21, CMD_FEED, 0, 2, 0, 0, 0, 0, 0];

/// A notification frame from the printer.
#[derive(Clone, Debug)]
pub struct Notification {
    pub command: u8,
    pub payload: Vec<u8>,
}

/// Builds a command frame: 22 21 | cmd | 00 | len_le | payload | crc8 | ff.
pub fn frame(command: u8, payload: &[u8]) -> Vec<u8> {
    frame_with_tail(command, payload, 0xFF)
}

/// Builds a command with an explicit footer byte. The label-mode commands of
/// the official app use `00` instead of `FF`.
pub fn frame_with_tail(command: u8, payload: &[u8], tail: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&[0x22, 0x21, command, 0x00]);
    out.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    out.extend_from_slice(payload);
    out.push(crc8(payload));
    out.push(tail);
    out
}

/// Parses a notification. Notifications have a 6-byte header, the payload and
/// a single 0x00 tail byte; they do not carry a CRC.
pub fn parse_notification(data: &[u8]) -> Option<Notification> {
    if data.len() < 7 || data[0] != 0x22 || data[1] != 0x21 {
        return None;
    }
    let len = u16::from_le_bytes([data[4], data[5]]) as usize;
    if data.len() < 6 + len {
        return None;
    }
    Some(Notification {
        command: data[2],
        payload: data[6..6 + len].to_vec(),
    })
}

/// CRC-8, polynomial 0x07, initial value 0.
pub fn crc8(data: &[u8]) -> u8 {
    let mut c = 0u8;
    for &b in data {
        c = crc8_update(c, b);
    }
    c
}

pub(crate) fn crc8_update(mut c: u8, b: u8) -> u8 {
    c ^= b;
    for _ in 0..8 {
        c = if c & 0x80 != 0 {
            (c << 1) ^ 0x07
        } else {
            c << 1
        };
    }
    c
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibration_frames_match_official_app() {
        assert_eq!(
            frame_with_tail(CMD_LEARN, &[0], 0),
            vec![0x22, 0x21, 0xB2, 0, 1, 0, 0, 0, 0]
        );
        assert_eq!(
            frame_with_tail(CMD_FEED, &[0, 0], 0),
            vec![0x22, 0x21, 0xA3, 0, 2, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            CALIBRATE_FRAME.to_vec(),
            frame_with_tail(CMD_LEARN, &[0], 0)
        );
        assert_eq!(
            POSITION_FRAME.to_vec(),
            frame_with_tail(CMD_FEED, &[0, 0], 0)
        );
    }
}
