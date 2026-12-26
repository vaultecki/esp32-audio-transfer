//! Protokoll für Audio über WLAN (UDP), unkomprimiertes PCM
//!
//! 1. Der Empfänger sucht den Sender mit `Join` per Broadcast und wiederholt das
//!    danach jede Sekunde direkt an ihn, als Lebenszeichen.
//! 2. Der Sender antwortet mit `Welcome`. Daraus berechnet der Empfänger, wie weit
//!    die Uhr des Senders von seiner eigenen abweicht.
//! 3. Der Sender schickt jedem angemeldeten Empfänger `Audio`. Jedes Paket enthält
//!    seinen Aufnahmezeitpunkt, gespielt wird überall genau `LATENCY_US` später.
//!
//! Alle Zahlen sind Little Endian, alle Zeiten Mikrosekunden. Am Ende jedes Pakets
//! steht ein auf 16 Bytes gekürzter HMAC-SHA256. pc-client/audio_sender.py spricht
//! dasselbe Protokoll.

use crate::{conceal, playback::PlaybackBuffer, secrets::AUDIO_KEY, Frame, SAMPLE_RATE};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{collections::VecDeque, net::SocketAddr};

pub const PORT: u16 = 5000;
/// Von der Aufnahme bis zur Wiedergabe
pub const LATENCY_US: u64 = 150_000;
pub const LATENCY_FRAMES: usize = (LATENCY_US * SAMPLE_RATE as u64 / 1_000_000) as usize;
/// Passt mit Header in ein WLAN-Paket (1472 Bytes)
pub const FRAMES_PER_PACKET: usize = 352;
pub const MAX_PACKET: usize = AUDIO_HEADER + FRAMES_PER_PACKET * 4 + HMAC_LEN;
pub const JOIN_INTERVAL_US: u64 = 1_000_000;

const TYPE_JOIN: u8 = 1;
const TYPE_WELCOME: u8 = 2;
const TYPE_AUDIO: u8 = 3;
const AUDIO_HEADER: usize = 1 + 8 + 4 + 8;
const HMAC_LEN: usize = 16;
/// So lange ohne Lebenszeichen gilt die Gegenseite als weg.
const TIMEOUT_US: u64 = 5_000_000;
const MAX_LISTENERS: usize = 4;
/// Bis zu so viele verlorene Pakete am Stück (24 ms) werden überbrückt.
const MAX_CONCEALED_PACKETS: u32 = 3;

pub enum Message<'a> {
    /// `sent_at`: Uhr des Empfängers
    Join { sent_at: u64 },
    /// `sent_at` aus dem Join, `sender_time`: Uhr des Senders beim Eintreffen des Join
    Welcome {
        sent_at: u64,
        sender_time: u64,
        session: u64,
    },
    /// `time`: Uhr des Senders bei der Aufnahme des ersten Samples
    Audio {
        session: u64,
        sequence: u32,
        time: u64,
        pcm: &'a [u8],
    },
}

impl<'a> Message<'a> {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MAX_PACKET);
        match self {
            Self::Join { sent_at } => {
                out.push(TYPE_JOIN);
                out.extend(sent_at.to_le_bytes());
            }
            Self::Welcome {
                sent_at,
                sender_time,
                session,
            } => {
                out.push(TYPE_WELCOME);
                out.extend(sent_at.to_le_bytes());
                out.extend(sender_time.to_le_bytes());
                out.extend(session.to_le_bytes());
            }
            Self::Audio {
                session,
                sequence,
                time,
                pcm,
            } => {
                out.push(TYPE_AUDIO);
                out.extend(session.to_le_bytes());
                out.extend(sequence.to_le_bytes());
                out.extend(time.to_le_bytes());
                out.extend_from_slice(pcm);
            }
        }
        let tag = mac(&out).finalize().into_bytes();
        out.extend_from_slice(&tag[..HMAC_LEN]);
        out
    }

    /// Liefert `None` bei falschem HMAC oder unbekanntem Format.
    pub fn decode(packet: &'a [u8]) -> Option<Self> {
        let (body, tag) = packet.split_at(packet.len().checked_sub(HMAC_LEN)?);
        mac(body).verify_truncated_left(tag).ok()?;
        let u64_at = |i: usize| u64::from_le_bytes(body[i..i + 8].try_into().unwrap());
        match (body.first()?, body.len()) {
            (&TYPE_JOIN, 9) => Some(Self::Join { sent_at: u64_at(1) }),
            (&TYPE_WELCOME, 25) => Some(Self::Welcome {
                sent_at: u64_at(1),
                sender_time: u64_at(9),
                session: u64_at(17),
            }),
            (&TYPE_AUDIO, len) if len > AUDIO_HEADER && (len - AUDIO_HEADER) % 4 == 0 => {
                Some(Self::Audio {
                    session: u64_at(1),
                    sequence: u32::from_le_bytes(body[9..13].try_into().unwrap()),
                    time: u64_at(13),
                    pcm: &body[AUDIO_HEADER..],
                })
            }
            _ => None,
        }
    }
}

fn mac(body: &[u8]) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(AUDIO_KEY).expect("HMAC nimmt jede Schlüssellänge");
    mac.update(body);
    mac
}

/// Angemeldete Empfänger auf der Seite des Senders
#[derive(Default)]
pub struct Listeners(Vec<(SocketAddr, u64)>);

impl Listeners {
    /// Liefert `false`, wenn kein Platz mehr ist.
    pub fn join(&mut self, addr: SocketAddr, now: u64) -> bool {
        self.expire(now);
        if let Some(entry) = self.0.iter_mut().find(|(a, _)| *a == addr) {
            entry.1 = now;
        } else if self.0.len() < MAX_LISTENERS {
            self.0.push((addr, now));
        } else {
            return false;
        }
        true
    }

    pub fn expire(&mut self, now: u64) {
        self.0
            .retain(|(_, seen)| now.saturating_sub(*seen) < TIMEOUT_US);
    }

    pub fn addrs(&self) -> impl Iterator<Item = SocketAddr> + '_ {
        self.0.iter().map(|(addr, _)| *addr)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Zerlegt Audio in Pakete mit gleichmäßigen Zeitstempeln.
pub struct Packetizer {
    session: u64,
    sequence: u32,
    /// Aufnahmezeit des nächsten Frames
    next_time: Option<f64>,
    packet_time: u64,
    pcm: Vec<u8>,
}

impl Packetizer {
    /// `session` muss bei jedem Start zufällig neu gewählt werden.
    pub fn new(session: u64) -> Self {
        Self {
            session,
            sequence: 0,
            next_time: None,
            packet_time: 0,
            pcm: Vec::with_capacity(FRAMES_PER_PACKET * 4),
        }
    }

    /// Vor jedem Block aufrufen, der bei `now` fertig aufgenommen war. Glättet das
    /// Zittern der Blockgrenzen, folgt aber der wahren Abtastrate der Quelle.
    pub fn begin_block(&mut self, frames: usize, now: u64) {
        let measured = now as f64 - frames as f64 * FRAME_US;
        self.next_time = Some(match self.next_time {
            Some(next) if (measured - next).abs() < 50_000.0 => next + (measured - next) * 0.02,
            // Anfang oder die Quelle hat pausiert
            _ => {
                self.pcm.clear();
                measured.max(0.0)
            }
        });
    }

    pub fn push(&mut self, frame: Frame) -> Option<Vec<u8>> {
        let time = self.next_time.unwrap_or(0.0);
        self.next_time = Some(time + FRAME_US);
        if self.pcm.is_empty() {
            self.packet_time = time as u64;
        }
        self.pcm.extend(frame.iter().flat_map(|s| s.to_le_bytes()));
        if self.pcm.len() < FRAMES_PER_PACKET * 4 {
            return None;
        }
        let packet = Message::Audio {
            session: self.session,
            sequence: self.sequence,
            time: self.packet_time,
            pcm: &self.pcm,
        }
        .encode();
        self.sequence = self.sequence.wrapping_add(1);
        self.pcm.clear();
        Some(packet)
    }
}

const FRAME_US: f64 = 1e6 / SAMPLE_RATE as f64;

struct Sender {
    addr: SocketAddr,
    session: u64,
    last_seen: u64,
    last_sequence: Option<u32>,
    last_frame: Frame,
    /// (Laufzeit hin und zurück, Uhr des Senders minus eigene Uhr)
    clock_samples: VecDeque<(u64, i64)>,
}

impl Sender {
    /// Die Messung mit der kürzesten Laufzeit ist die genaueste.
    fn clock_offset(&self) -> i64 {
        self.clock_samples
            .iter()
            .min()
            .map_or(0, |(_, offset)| *offset)
    }
}

/// Empfängerseite des Protokolls. Die Zeit `now` ist immer die eigene Uhr.
#[derive(Default)]
pub struct Receiver {
    sender: Option<Sender>,
    last_join: Option<u64>,
    frames: Vec<Frame>,
    pub received: u32,
    pub lost: u32,
    /// Falscher HMAC, unbekanntes Format oder veraltet
    pub rejected: u32,
}

impl Receiver {
    /// Regelmäßig aufrufen. Liefert ein Paket und das Ziel, `None` heißt Broadcast.
    pub fn poll(&mut self, now: u64) -> Option<(Vec<u8>, Option<SocketAddr>)> {
        if matches!(&self.sender, Some(s) if now.saturating_sub(s.last_seen) > TIMEOUT_US) {
            self.sender = None;
        }
        // Am Anfang öfter, damit der Zeitabgleich schnell genau wird
        let synced = matches!(&self.sender, Some(s) if s.clock_samples.len() >= 4);
        let interval = if synced {
            JOIN_INTERVAL_US
        } else {
            JOIN_INTERVAL_US / 4
        };
        if matches!(self.last_join, Some(last) if now.saturating_sub(last) < interval) {
            return None;
        }
        self.last_join = Some(now);
        let packet = Message::Join { sent_at: now }.encode();
        Some((packet, self.sender.as_ref().map(|s| s.addr)))
    }

    pub fn handle(&mut self, packet: &[u8], from: SocketAddr, now: u64, out: &mut PlaybackBuffer) {
        let accepted = match Message::decode(packet) {
            Some(Message::Welcome {
                sent_at,
                sender_time,
                session,
            }) => self.welcome(from, now, sent_at, sender_time, session),
            Some(Message::Audio {
                session,
                sequence,
                time,
                pcm,
            }) => self.audio(from, session, sequence, time, pcm, out),
            // Broadcasts anderer Empfänger
            Some(Message::Join { .. }) => true,
            None => false,
        };
        if !accepted {
            self.rejected += 1;
        }
    }

    fn welcome(
        &mut self,
        from: SocketAddr,
        now: u64,
        sent_at: u64,
        sender_time: u64,
        session: u64,
    ) -> bool {
        // Nur Antworten auf die letzte Anfrage zählen. Dadurch lassen sich alte
        // Antworten und damit alte Sessions nicht wieder einspielen.
        if self.last_join != Some(sent_at) || now < sent_at {
            return false;
        }
        match &self.sender {
            // Ein zweiter Sender im Netz: beim ersten bleiben
            Some(sender) if sender.addr != from => return true,
            Some(sender) if sender.session == session => {}
            // Gefunden oder neu gestartet
            _ => {
                self.sender = Some(Sender {
                    addr: from,
                    session,
                    last_seen: now,
                    last_sequence: None,
                    last_frame: [0; 2],
                    clock_samples: VecDeque::new(),
                })
            }
        }
        let sender = self.sender.as_mut().unwrap();
        sender.last_seen = now;
        if sender.clock_samples.len() == 8 {
            sender.clock_samples.pop_front();
        }
        let round_trip = now - sent_at;
        let offset = sender_time as i64 - (sent_at + round_trip / 2) as i64;
        sender.clock_samples.push_back((round_trip, offset));
        true
    }

    fn audio(
        &mut self,
        from: SocketAddr,
        session: u64,
        sequence: u32,
        time: u64,
        pcm: &[u8],
        out: &mut PlaybackBuffer,
    ) -> bool {
        let Some(sender) = &mut self.sender else {
            return false;
        };
        if sender.addr != from || sender.session != session {
            return false;
        }
        let lost = match sender.last_sequence {
            Some(last) => match sequence.wrapping_sub(last) as i32 {
                ahead if ahead <= 0 => return false,
                ahead => ahead as u32 - 1,
            },
            None => 0,
        };
        sender.last_sequence = Some(sequence);
        self.received += 1;
        self.lost += lost;

        let mut samples = pcm
            .chunks_exact(4)
            .map(|b| [[b[0], b[1]], [b[2], b[3]]].map(i16::from_le_bytes))
            .peekable();
        let first = *samples
            .peek()
            .expect("decode verlangt mindestens ein Sample");

        self.frames.clear();
        if (1..=MAX_CONCEALED_PACKETS).contains(&lost) {
            let gap = lost as usize * FRAMES_PER_PACKET;
            conceal(&mut self.frames, sender.last_frame, first, gap);
        }
        let start = time.saturating_sub((self.frames.len() as f64 * FRAME_US) as u64);
        self.frames.extend(samples);
        sender.last_frame = *self.frames.last().unwrap();
        out.push_at(&self.frames, start);
        true
    }

    /// Aufnahmezeitpunkt (Uhr des Senders), der bei `now` zu spielen ist
    pub fn media_time(&self, now: u64) -> Option<u64> {
        let offset = self.sender.as_ref()?.clock_offset();
        (now as i64 + offset)
            .checked_sub(LATENCY_US as i64)?
            .try_into()
            .ok()
    }

    pub fn sender_addr(&self) -> Option<SocketAddr> {
        self.sender.as_ref().map(|s| s.addr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TX: &str = "10.0.0.1:5000";

    fn connect(rx: &mut Receiver, session: u64, now: u64, buffer: &mut PlaybackBuffer) {
        let (join, _) = rx.poll(now).unwrap();
        let Some(Message::Join { sent_at }) = Message::decode(&join) else {
            panic!()
        };
        let welcome = Message::Welcome {
            sent_at,
            sender_time: now + 1_000_500,
            session,
        };
        rx.handle(&welcome.encode(), TX.parse().unwrap(), now + 1000, buffer);
    }

    fn audio(session: u64, count: usize) -> Vec<Vec<u8>> {
        let mut p = Packetizer::new(session);
        p.begin_block(count * FRAMES_PER_PACKET, 5_000_000);
        (0..count * FRAMES_PER_PACKET)
            .filter_map(|n| p.push([n as i16, -(n as i16)]))
            .collect()
    }

    #[test]
    fn messages_are_authenticated() {
        let packet = &audio(1, 1)[0];
        assert_eq!(packet.len(), MAX_PACKET);
        assert!(MAX_PACKET <= 1472);
        for i in 0..packet.len() {
            let mut bad = packet.clone();
            bad[i] ^= 1;
            assert!(Message::decode(&bad).is_none(), "Byte {i}");
        }
        for len in 0..40 {
            assert!(Message::decode(&packet[..len]).is_none());
        }
    }

    #[test]
    fn join_loss_restart_and_timeout() {
        let tx: SocketAddr = TX.parse().unwrap();
        let mut buffer = PlaybackBuffer::new(LATENCY_FRAMES);
        let mut rx = Receiver::default();
        let old = audio(1, 6);

        rx.handle(&old[0], tx, 0, &mut buffer);
        assert_eq!(
            (rx.received, rx.rejected),
            (0, 1),
            "ohne Anmeldung kein Audio"
        );

        connect(&mut rx, 1, 1_000_000, &mut buffer);
        assert_eq!(rx.sender_addr(), Some(tx));
        assert_eq!(rx.media_time(2_000_000), Some(3_000_000 - LATENCY_US));

        rx.handle(&old[0], tx, 0, &mut buffer);
        rx.handle(&old[3], tx, 0, &mut buffer);
        assert_eq!((rx.received, rx.lost), (2, 2));
        assert_eq!(buffer.len(), 4 * FRAMES_PER_PACKET, "Lücke ist gefüllt");
        rx.handle(&old[1], tx, 0, &mut buffer);
        assert_eq!(
            (rx.received, rx.rejected),
            (2, 2),
            "verspätet oder wiederholt"
        );

        // Neustart: neue Session, alte Pakete zählen nicht mehr
        connect(&mut rx, 2, 3_000_000, &mut buffer);
        rx.handle(&audio(2, 1)[0], tx, 0, &mut buffer);
        rx.handle(&old[4], tx, 0, &mut buffer);
        assert_eq!((rx.received, rx.rejected), (3, 3));

        // Sender weg: wieder per Broadcast suchen
        let (_, to) = rx.poll(4_100_000).unwrap();
        assert_eq!(to, Some(tx));
        let (_, to) = rx.poll(20_000_000).unwrap();
        assert_eq!(to, None);
    }

    #[test]
    fn old_welcome_cannot_be_replayed() {
        let mut buffer = PlaybackBuffer::new(LATENCY_FRAMES);
        let mut rx = Receiver::default();
        let welcome = Message::Welcome {
            sent_at: 1000,
            sender_time: 5,
            session: 9,
        }
        .encode();
        rx.poll(2000).unwrap();
        rx.handle(&welcome, TX.parse().unwrap(), 3000, &mut buffer);
        assert!(rx.sender_addr().is_none());
        assert_eq!(rx.rejected, 1);
    }

    #[test]
    fn listeners_expire_and_are_limited() {
        let addr = |n: u16| SocketAddr::from(([10, 0, 0, 1], n));
        let mut l = Listeners::default();
        for n in 0..MAX_LISTENERS as u16 {
            assert!(l.join(addr(n), 0));
        }
        assert!(!l.join(addr(99), 1));
        assert!(l.join(addr(0), TIMEOUT_US - 1));
        l.expire(TIMEOUT_US);
        assert_eq!(l.addrs().collect::<Vec<_>>(), [addr(0)]);
    }

    /// Ein Empfänger mit eigener Uhr (Versatz und Gangfehler), Netz mit Zittern und
    /// Verlust. Liefert die größte Abweichung vom Sollzeitpunkt in Mikrosekunden.
    fn simulate(rx_ppm: f64, tx_ppm: f64, seed: u32) -> (f64, Receiver, PlaybackBuffer) {
        const STEP: f64 = 128.0;
        // Sägezahn: am Wert lässt sich ablesen, welches Sample gerade spielt
        const PERIOD: i64 = 20_000;
        let tx_addr: SocketAddr = TX.parse().unwrap();
        let mut rng = seed;
        let mut random = move || {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            (rng >> 16) as f64 / 65536.0
        };
        // Der Sender hat Uhr und Audiotakt bewusst aus verschiedenen Quarzen (SPDIF)
        let tx_clock = |t: f64| (5e6 + t) as u64;
        let rx_clock = |t: f64| (77e6 + seed as f64 * 1e6 + t * (1.0 + rx_ppm * 1e-6)) as u64;
        let source_rate = SAMPLE_RATE as f64 * (1.0 + tx_ppm * 1e-6);
        let dac_rate = SAMPLE_RATE as f64 * (1.0 + rx_ppm * 1e-6);

        let mut packetizer = Packetizer::new(42);
        let mut rx = Receiver::default();
        let mut buffer = PlaybackBuffer::new(LATENCY_FRAMES);
        let mut network: Vec<(f64, bool, Vec<u8>)> = Vec::new(); // (Ankunft, zum Empfänger?)
        let mut last_arrival = 0f64; // WLAN hält die Reihenfolge ein
        let (mut out, mut worst, mut produced) = ([[0; 2]; STEP as usize], 0f64, 0i64);

        for block in 0..(60.0 * dac_rate / STEP) as u64 {
            let t = block as f64 * STEP / dac_rate * 1e6;
            // Quelle: Blöcke zu 128 Frames
            while (produced + 128) as f64 / source_rate * 1e6 <= t {
                let done = (produced + 128) as f64 / source_rate * 1e6 + random() * 1000.0;
                packetizer.begin_block(128, tx_clock(done));
                for n in produced..produced + 128 {
                    if let Some(p) = packetizer.push([(n % PERIOD) as i16, 0]) {
                        if random() > 0.01 {
                            last_arrival = last_arrival.max(t + 1000.0 + random() * 15_000.0);
                            network.push((last_arrival, true, p));
                        }
                    }
                }
                produced += 128;
            }
            if let Some((join, _)) = rx.poll(rx_clock(t)) {
                network.push((t + 1000.0 + random().powi(4) * 10_000.0, false, join));
            }
            network.sort_by(|a, b| a.0.total_cmp(&b.0));
            while network.first().is_some_and(|p| p.0 <= t) {
                let (at, to_receiver, packet) = network.remove(0);
                if to_receiver {
                    rx.handle(&packet, tx_addr, rx_clock(at), &mut buffer);
                } else if let Some(Message::Join { sent_at }) = Message::decode(&packet) {
                    let welcome = Message::Welcome {
                        sent_at,
                        sender_time: tx_clock(at),
                        session: 42,
                    };
                    let arrival = at + 1000.0 + random().powi(4) * 10_000.0;
                    network.push((arrival, true, welcome.encode()));
                }
            }
            match rx.media_time(rx_clock(t)) {
                Some(media) => buffer.read_at(&mut out, media),
                None => out.fill([0; 2]),
            }
            // Nach 20 s eingeschwungen
            if t > 20e6 {
                let expected = (t - LATENCY_US as f64) * source_rate / 1e6;
                let mut diff = (out[0][0] as f64 - expected).rem_euclid(PERIOD as f64);
                if diff > PERIOD as f64 / 2.0 {
                    diff -= PERIOD as f64;
                }
                // Sprung des Sägezahns und Rampen überspringen
                if (500..PERIOD - 1500).contains(&(expected as i64 % PERIOD)) {
                    worst = worst.max((diff * FRAME_US).abs());
                }
            }
        }
        (worst, rx, buffer)
    }

    #[test]
    fn receivers_play_in_sync() {
        std::thread::scope(|scope| {
            for (rx_ppm, tx_ppm, seed) in [
                (0.0, 0.0, 1),
                (50.0, -50.0, 2),
                (-50.0, 50.0, 3),
                (40.0, 200.0, 4),
            ] {
                scope.spawn(move || {
                    let (worst, rx, buffer) = simulate(rx_ppm, tx_ppm, seed);
                    println!(
                        "Quarz {rx_ppm} ppm, Quelle {tx_ppm} ppm: max. {worst:.0} µs daneben, \
                         {} empfangen, {} verloren, {} abgelehnt, {} Unterläufe, {} Neuansätze",
                        rx.received, rx.lost, rx.rejected, buffer.underruns, buffer.resyncs
                    );
                    assert!(rx.received > 7000);
                    assert_eq!(
                        (buffer.underruns, buffer.overruns, buffer.resyncs),
                        (0, 0, 0)
                    );
                    // Zwei Empfänger liegen dann höchstens doppelt so weit auseinander
                    assert!(worst < 1500.0, "{worst} µs");
                });
            }
        });
    }
}
