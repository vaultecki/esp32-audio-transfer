//! Paketformat und Schlüssel der Funkstrecke

use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const ESP_NOW_MAX_DATA: usize = 250;

// ÄNDERN SIE DIES FÜR IHRE INSTALLATION!
pub const HMAC_SECRET: &[u8] = b"IhrGeheimesHMACSecret32Bytes!!!!";
pub const PMK: &[u8; 16] = b"pmk1234567890123";
pub const LMK: &[u8; 16] = b"lmk1234567890123";

pub const HMAC_LEN: usize = 32;
pub const HEADER_LEN: usize = core::mem::size_of::<AudioPacketHeader>();

#[repr(C, packed)]
#[derive(Copy, Clone)]
pub struct AudioPacketHeader {
    pub sequence: u32,
    pub timestamp: u64,
    pub samples_count: u16,
    pub sample_rate: u16,
    pub channels: u8,
    pub flags: u8,
    pub hmac: [u8; HMAC_LEN],
}

impl AudioPacketHeader {
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: repr(C, packed) ohne Padding, nur Integer-Felder
        unsafe { core::slice::from_raw_parts(self as *const _ as *const u8, HEADER_LEN) }
    }

    /// Trennt ein Paket in Header und Nutzdaten.
    pub fn parse(packet: &[u8]) -> Option<(Self, &[u8])> {
        if packet.len() < HEADER_LEN {
            return None;
        }
        // SAFETY: Länge geprüft, jedes Bitmuster ist ein gültiger Header
        let header = unsafe { core::ptr::read_unaligned(packet.as_ptr() as *const Self) };
        Some((header, &packet[HEADER_LEN..]))
    }

    /// Setzt den HMAC über Header (ohne HMAC-Feld) und Nutzdaten.
    pub fn sign(&mut self, payload: &[u8]) {
        let tag = self.mac(payload).finalize().into_bytes();
        self.hmac.copy_from_slice(&tag);
    }

    pub fn verify(&self, payload: &[u8]) -> bool {
        self.mac(payload).verify_slice(&self.hmac).is_ok()
    }

    fn mac(&self, payload: &[u8]) -> Hmac<Sha256> {
        let mut mac =
            Hmac::<Sha256>::new_from_slice(HMAC_SECRET).expect("HMAC nimmt jede Schlüssellänge");
        mac.update(&self.as_bytes()[..HEADER_LEN - HMAC_LEN]);
        mac.update(payload);
        mac
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed(payload: &[u8]) -> Vec<u8> {
        let mut header = AudioPacketHeader {
            sequence: 7,
            timestamp: 123_456,
            samples_count: (payload.len() / 2) as u16,
            sample_rate: 44100,
            channels: 2,
            flags: 1,
            hmac: [0; HMAC_LEN],
        };
        header.sign(payload);
        [header.as_bytes(), payload].concat()
    }

    #[test]
    fn roundtrip() {
        let packet = signed(&[1, 2, 3, 4]);
        assert_eq!(packet.len(), 50 + 4);
        let (header, payload) = AudioPacketHeader::parse(&packet).unwrap();
        assert_eq!({ header.sequence }, 7);
        assert_eq!(payload, [1, 2, 3, 4]);
        assert!(header.verify(payload));
    }

    #[test]
    fn rejects_tampering_and_short_packets() {
        let packet = signed(&[1, 2, 3, 4]);
        for i in 0..packet.len() {
            let mut bad = packet.clone();
            bad[i] ^= 1;
            let (header, payload) = AudioPacketHeader::parse(&bad).unwrap();
            assert!(!header.verify(payload), "Byte {i}");
        }
        assert!(AudioPacketHeader::parse(&packet[..HEADER_LEN - 1]).is_none());
    }
}
