//! Paketformat, Adressen und Schlüssel der Funkstrecke

use crate::adpcm::AdpcmState;
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const ESP_NOW_MAX_DATA: usize = 250;

// ÄNDERN SIE DIESE DREI SCHLÜSSEL FÜR IHRE INSTALLATION!
pub const HMAC_SECRET: &[u8] = b"IhrGeheimesHMACSecret32Bytes!!!!";
pub const PMK: &[u8; 16] = b"pmk1234567890123";
pub const LMK: &[u8; 16] = b"lmk1234567890123";

// Beide Boards bekommen feste, lokal verwaltete MAC-Adressen, damit Unicast ohne
// Pairing geht. Ein zweites Paar in Reichweite braucht andere Adressen.
pub const SENDER_MAC: [u8; 6] = [0x02, 0x45, 0x53, 0x50, 0x00, 0x01];
pub const RECEIVER_MAC: [u8; 6] = [0x02, 0x45, 0x53, 0x50, 0x00, 0x02];
pub const WIFI_CHANNEL: u8 = 1;

/// Auf 128 Bit gekürzter HMAC-SHA256
const HMAC_LEN: usize = 16;
const FORMAT_ADPCM8_STEREO: u8 = 2;

// Aufbau (Little Endian):
//  0  Format        u8
//  1  Session       u32   zählt bei jedem Start des Senders hoch
//  5  Sequenz       u32   zählt pro Paket hoch
//  9  ADPCM links   i16 + u8
// 12  ADPCM rechts  i16 + u8
// 15  HMAC          16 Bytes, über alles außer sich selbst
// 31  Nutzdaten     abwechselnd links, rechts
const HMAC_START: usize = 15;
pub const HEADER_LEN: usize = HMAC_START + HMAC_LEN;
pub const FRAMES_PER_PACKET: usize = (ESP_NOW_MAX_DATA - HEADER_LEN) / 2;
pub const PACKET_LEN: usize = HEADER_LEN + FRAMES_PER_PACKET * 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub session: u32,
    pub sequence: u32,
    /// Zustand vor dem ersten Sample des Pakets, [links, rechts]
    pub adpcm: [AdpcmState; 2],
}

impl Header {
    /// Schreibt Header und HMAC vor die Nutzdaten, die schon in `packet` stehen.
    pub fn seal(&self, packet: &mut [u8; PACKET_LEN]) {
        packet[0] = FORMAT_ADPCM8_STEREO;
        packet[1..5].copy_from_slice(&self.session.to_le_bytes());
        packet[5..9].copy_from_slice(&self.sequence.to_le_bytes());
        for (state, out) in self
            .adpcm
            .iter()
            .zip(packet[9..HMAC_START].chunks_exact_mut(3))
        {
            out[..2].copy_from_slice(&state.predicted.to_le_bytes());
            out[2] = state.step_index;
        }
        let tag = mac(packet).finalize().into_bytes();
        packet[HMAC_START..HEADER_LEN].copy_from_slice(&tag[..HMAC_LEN]);
    }

    /// Prüft Länge, Format und HMAC und liefert Header und Nutzdaten.
    pub fn open(packet: &[u8]) -> Option<(Self, &[u8])> {
        let packet: &[u8; PACKET_LEN] = packet.try_into().ok()?;
        if packet[0] != FORMAT_ADPCM8_STEREO {
            return None;
        }
        mac(packet)
            .verify_truncated_left(&packet[HMAC_START..HEADER_LEN])
            .ok()?;

        let u32_at = |i: usize| u32::from_le_bytes(packet[i..i + 4].try_into().unwrap());
        let state_at = |i: usize| AdpcmState {
            predicted: i16::from_le_bytes([packet[i], packet[i + 1]]),
            step_index: packet[i + 2],
        };
        let header = Self {
            session: u32_at(1),
            sequence: u32_at(5),
            adpcm: [state_at(9), state_at(12)],
        };
        Some((header, &packet[HEADER_LEN..]))
    }
}

fn mac(packet: &[u8; PACKET_LEN]) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(HMAC_SECRET).expect("HMAC nimmt jede Schlüssellänge");
    mac.update(&packet[..HMAC_START]);
    mac.update(&packet[HEADER_LEN..]);
    mac
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_tampering() {
        let header = Header {
            session: 3,
            sequence: 0x01020304,
            adpcm: [
                AdpcmState {
                    predicted: -1234,
                    step_index: 42,
                },
                AdpcmState {
                    predicted: 5678,
                    step_index: 88,
                },
            ],
        };
        let mut packet = [0xA5; PACKET_LEN];
        header.seal(&mut packet);
        assert!(packet.len() <= ESP_NOW_MAX_DATA);

        let (opened, payload) = Header::open(&packet).unwrap();
        assert_eq!(opened, header);
        assert_eq!(payload, [0xA5; FRAMES_PER_PACKET * 2]);

        for i in 0..PACKET_LEN {
            let mut bad = packet;
            bad[i] ^= 1;
            assert!(Header::open(&bad).is_none(), "Byte {i}");
        }
        assert!(Header::open(&packet[..PACKET_LEN - 1]).is_none());
        assert!(Header::open(&[]).is_none());
    }
}
