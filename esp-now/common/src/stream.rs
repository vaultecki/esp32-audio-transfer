//! Audio in Pakete zerlegen und wieder zusammensetzen

use crate::{
    adpcm::AdpcmState,
    packet::{Header, FRAMES_PER_PACKET, HEADER_LEN, PACKET_LEN},
    Frame,
};

/// Bis zu so vielen verlorenen Paketen am Stück (ca. 20 ms) wird überbrückt.
const MAX_CONCEALED_PACKETS: u32 = 8;

pub struct Packetizer {
    /// Header des Pakets, das gerade gefüllt wird
    header: Header,
    adpcm: [AdpcmState; 2],
    packet: [u8; PACKET_LEN],
    frames: usize,
}

impl Packetizer {
    /// `session` muss bei jedem Start des Senders größer sein als beim letzten Mal.
    pub fn new(session: u32) -> Self {
        let adpcm = [AdpcmState::default(); 2];
        Self {
            header: Header {
                session,
                sequence: 0,
                adpcm,
            },
            adpcm,
            packet: [0; PACKET_LEN],
            frames: 0,
        }
    }

    /// Liefert ein sendefertiges Paket, sobald genug Samples zusammen sind.
    pub fn push(&mut self, frame: Frame) -> Option<&[u8]> {
        let at = HEADER_LEN + self.frames * 2;
        self.packet[at] = self.adpcm[0].encode(frame[0]);
        self.packet[at + 1] = self.adpcm[1].encode(frame[1]);
        self.frames += 1;
        if self.frames < FRAMES_PER_PACKET {
            return None;
        }
        self.header.seal(&mut self.packet);
        self.header.sequence = self.header.sequence.wrapping_add(1);
        self.header.adpcm = self.adpcm;
        self.frames = 0;
        Some(&self.packet)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Rejected {
    /// Falsche Länge, falsches Format oder falscher HMAC
    Invalid,
    /// Schon gesehen oder aus einer älteren Session
    Replayed,
}

#[derive(Default)]
pub struct Depacketizer {
    last: Option<(u32, u32)>,
    last_frame: Frame,
}

impl Depacketizer {
    /// Dekodiert ein Paket nach `out` und liefert, wie viele Pakete davor fehlen.
    /// Kurze Lücken werden mit einer Rampe gefüllt, damit das Timing stimmt und
    /// es nicht knackt.
    pub fn receive(&mut self, packet: &[u8], out: &mut Vec<Frame>) -> Result<u32, Rejected> {
        out.clear();
        let (header, payload) = Header::open(packet).ok_or(Rejected::Invalid)?;

        let lost = match self.last {
            Some((session, sequence)) if session == header.session => {
                let ahead = header.sequence.wrapping_sub(sequence) as i32;
                if ahead <= 0 {
                    return Err(Rejected::Replayed);
                }
                ahead as u32 - 1
            }
            Some((session, _)) if header.session < session => return Err(Rejected::Replayed),
            // Erstes Paket oder neu gestarteter Sender
            _ => 0,
        };
        self.last = Some((header.session, header.sequence));

        let mut adpcm = header.adpcm;
        if (1..=MAX_CONCEALED_PACKETS).contains(&lost) {
            let gap = lost as i32 * FRAMES_PER_PACKET as i32;
            let from = self.last_frame.map(i32::from);
            let to = adpcm.map(|s| s.predicted as i32);
            out.extend(
                (1..=gap)
                    .map(|n| [0, 1].map(|ch| (from[ch] + (to[ch] - from[ch]) * n / gap) as i16)),
            );
        }
        out.extend(
            payload
                .chunks_exact(2)
                .map(|codes| [adpcm[0].decode(codes[0]), adpcm[1].decode(codes[1])]),
        );
        self.last_frame = adpcm.map(|s| s.predicted);
        Ok(lost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packets(session: u32, count: usize) -> Vec<Vec<u8>> {
        let mut packetizer = Packetizer::new(session);
        (0..count * FRAMES_PER_PACKET)
            .filter_map(|n| {
                let x = (12000.0 * (n as f32 * 0.05).sin()) as i16;
                packetizer.push([x, -x / 2]).map(<[u8]>::to_vec)
            })
            .collect()
    }

    fn decode(d: &mut Depacketizer, packet: &[u8]) -> Result<(u32, Vec<Frame>), Rejected> {
        let mut out = Vec::new();
        d.receive(packet, &mut out).map(|lost| (lost, out))
    }

    #[test]
    fn decoder_recovers_exactly_after_loss() {
        let packets = packets(1, 20);
        assert_eq!(packets.len(), 20);
        let mut all = Depacketizer::default();
        let mut lossy = Depacketizer::default();
        for (n, packet) in packets.iter().enumerate() {
            let (_, expected) = decode(&mut all, packet).unwrap();
            if (5..8).contains(&n) {
                continue;
            }
            let (lost, got) = decode(&mut lossy, packet).unwrap();
            assert_eq!(lost, if n == 8 { 3 } else { 0 });
            assert_eq!(got.len(), (lost as usize + 1) * FRAMES_PER_PACKET);
            assert_eq!(got[lost as usize * FRAMES_PER_PACKET..], expected);
        }
    }

    #[test]
    fn long_gaps_are_not_filled() {
        let packets = packets(1, 20);
        let mut d = Depacketizer::default();
        decode(&mut d, &packets[0]).unwrap();
        let (lost, frames) = decode(&mut d, &packets[19]).unwrap();
        assert_eq!((lost, frames.len()), (18, FRAMES_PER_PACKET));
    }

    #[test]
    fn replays_are_rejected_but_restart_works() {
        let (old, new) = (packets(1, 5), packets(2, 5));
        let mut d = Depacketizer::default();
        decode(&mut d, &old[3]).unwrap();
        assert_eq!(decode(&mut d, &old[3]), Err(Rejected::Replayed));
        assert_eq!(decode(&mut d, &old[0]), Err(Rejected::Replayed));
        assert_eq!(decode(&mut d, &new[0]).unwrap().0, 0);
        assert_eq!(decode(&mut d, &old[4]), Err(Rejected::Replayed));
        assert_eq!(decode(&mut d, &[1, 2, 3]), Err(Rejected::Invalid));
    }
}
