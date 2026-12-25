//! Wiedergabepuffer mit Ausgleich der Taktdrift
//!
//! Sender und Empfänger haben eigene Quarze. Damit der Puffer nicht leer- oder
//! überläuft, wird minimal schneller oder langsamer abgespielt, je nach Füllstand.

use crate::Frame;
use std::collections::VecDeque;

/// Maximale Korrektur. 0,2 % sind rund 3 Cent und decken jeden Quarz ab.
const MAX_CORRECTION: f32 = 0.002;
/// Korrektur bei 100 % Abweichung vom Zielfüllstand
const GAIN: f32 = 0.01;

pub struct PlaybackBuffer {
    frames: VecDeque<Frame>,
    target: usize,
    playing: bool,
    /// Geglättete Abweichung vom Ziel, -1.0 = leer
    error: f32,
    /// Die vier Frames um die Leseposition, Position zwischen [1] und [2]
    history: [[f32; 2]; 4],
    phase: f32,
    pub underruns: u32,
    pub overruns: u32,
}

impl PlaybackBuffer {
    /// `target` ist der angestrebte Füllstand in Frames, also die Latenz.
    pub fn new(target: usize) -> Self {
        Self {
            frames: VecDeque::with_capacity(target * 2 + 1024),
            target,
            playing: false,
            error: 0.0,
            history: [[0.0; 2]; 4],
            phase: 0.0,
            underruns: 0,
            overruns: 0,
        }
    }

    pub fn push(&mut self, frames: &[Frame]) {
        self.frames.extend(frames);
        if self.frames.len() > self.target * 2 {
            self.frames.drain(..self.frames.len() - self.target);
            self.error = 0.0;
            self.overruns += 1;
        }
    }

    /// Füllt `out` immer vollständig, notfalls mit Stille.
    pub fn read(&mut self, out: &mut [Frame]) {
        if !self.playing && self.frames.len() >= self.target {
            self.playing = true;
            self.error = 0.0;
        }
        let error = self.frames.len() as f32 / self.target as f32 - 1.0;
        self.error += (error - self.error) * 0.02;
        let step = 1.0 + self.correction();

        for frame in out {
            self.phase += step;
            while self.phase >= 1.0 {
                self.phase -= 1.0;
                let next = self.next_input();
                self.history.rotate_left(1);
                self.history[3] = next;
            }
            *frame = [0, 1].map(|ch| hermite(self.history.map(|h| h[ch]), self.phase) as i16);
        }
    }

    fn next_input(&mut self) -> [f32; 2] {
        if self.playing {
            if let Some(frame) = self.frames.pop_front() {
                return frame.map(f32::from);
            }
            // Leer: erst wieder bis zum Ziel füllen, dann weiterspielen
            self.playing = false;
            self.underruns += 1;
        }
        // Schnell ausblenden statt knacken
        self.history[3].map(|x| if x.abs() < 1.0 { 0.0 } else { x * 0.95 })
    }

    fn correction(&self) -> f32 {
        (self.error * GAIN).clamp(-MAX_CORRECTION, MAX_CORRECTION)
    }

    /// Aktuelle Geschwindigkeitskorrektur in ppm
    pub fn correction_ppm(&self) -> i32 {
        (self.correction() * 1e6) as i32
    }

    /// Füllstand in Prozent, 50 % ist das Ziel
    pub fn fill_percent(&self) -> u32 {
        (self.frames.len() * 50 / self.target) as u32
    }
}

/// Kubische Interpolation (Catmull-Rom) zwischen p[1] und p[2]
fn hermite(p: [f32; 4], t: f32) -> f32 {
    let a = 0.5 * (p[3] - p[0]) + 1.5 * (p[1] - p[2]);
    let b = p[0] - 2.5 * p[1] + 2.0 * p[2] - 0.5 * p[3];
    let c = 0.5 * (p[2] - p[0]);
    ((a * t + b) * t + c) * t + p[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        stream::{Depacketizer, Packetizer},
        SAMPLE_RATE,
    };

    /// Ganze Strecke: Sinus -> Pakete -> Verlust -> Puffer, bei verstimmtem Sendertakt.
    fn simulate(drift_ppm: f64, loss: f64, seconds: usize) -> (PlaybackBuffer, i32) {
        let mut packetizer = Packetizer::new(1);
        let mut depacketizer = Depacketizer::default();
        let mut buffer = PlaybackBuffer::new(4096);
        let (mut sent, mut random, mut frames) = (0u64, 1u32, Vec::new());
        let (mut out, mut last, mut max_jump) = ([[0; 2]; 128], 0i32, 0);

        for block in 1..=(seconds * SAMPLE_RATE as usize / out.len()) as u64 {
            let due = (block as f64 * out.len() as f64 * (1.0 + drift_ppm * 1e-6)) as u64;
            while sent < due {
                let t = sent as f64 / SAMPLE_RATE as f64;
                let x = (8000.0 * (t * 440.0 * std::f64::consts::TAU).sin()) as i16;
                sent += 1;
                if let Some(packet) = packetizer.push([x, x]) {
                    random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                    if (random >> 16) as f64 / 65536.0 >= loss {
                        depacketizer.receive(packet, &mut frames).unwrap();
                        buffer.push(&frames);
                    }
                }
            }
            buffer.read(&mut out);
            for frame in out {
                // Die erste Sekunde ist Puffern und Einschwingen des Codecs
                if block * out.len() as u64 > SAMPLE_RATE as u64 {
                    max_jump = max_jump.max((frame[0] as i32 - last).abs());
                }
                last = frame[0] as i32;
            }
        }
        (buffer, max_jump)
    }

    #[test]
    fn drift_is_compensated() {
        let check = |ppm: f64| {
            // 10 Minuten: ohne Ausgleich wären das bei 300 ppm fast 8000 Frames
            let (buffer, max_jump) = simulate(ppm, 0.0, 600);
            assert_eq!((buffer.underruns, buffer.overruns), (0, 0), "{ppm} ppm");
            assert!((40..=60).contains(&buffer.fill_percent()), "{ppm} ppm");
            assert!(
                (buffer.correction_ppm() as f64 - ppm).abs() < 100.0,
                "{ppm} ppm"
            );
            // Ein 440-Hz-Sinus dieser Amplitude ändert sich um höchstens 502 pro Sample
            assert!(max_jump < 600, "{ppm} ppm: Sprung {max_jump}");
        };
        std::thread::scope(|scope| {
            for ppm in [-300.0, -50.0, 0.0, 50.0, 300.0] {
                scope.spawn(move || check(ppm));
            }
        });
    }

    #[test]
    fn packet_loss_does_not_drain_the_buffer() {
        let (buffer, max_jump) = simulate(50.0, 0.05, 120);
        assert_eq!((buffer.underruns, buffer.overruns), (0, 0));
        assert!(max_jump < 700, "Sprung {max_jump}");
    }

    #[test]
    fn stops_and_resumes() {
        let mut buffer = PlaybackBuffer::new(1000);
        let mut out = [[0; 2]; 500];
        buffer.push(&[[1000, -1000]; 999]);
        buffer.read(&mut out);
        assert!(out.iter().all(|f| *f == [0, 0]), "startet erst am Ziel");
        buffer.push(&[[1000, -1000]; 1]);
        for _ in 0..4 {
            buffer.read(&mut out);
        }
        assert_eq!((buffer.underruns, out[499]), (1, [0, 0]));
        buffer.push(&[[1000, -1000]; 1000]);
        buffer.read(&mut out);
        assert_eq!((buffer.underruns, out[499]), (1, [1000, -1000]));
        buffer.push(&[[0, 0]; 5000]);
        assert_eq!((buffer.overruns, buffer.fill_percent()), (1, 50));
    }
}
