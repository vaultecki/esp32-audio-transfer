//! 8-Bit ADPCM (2:1 Kompression)
//!
//! Code: Bit 7 = Vorzeichen, Bits 0-6 = Betrag in 1/64 der aktuellen Schrittweite.

const STEP_TABLE: [i16; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// Zustand vor dem nächsten Sample. Steht in jedem Paket, damit der Decoder
/// nach einem Paketverlust sofort wieder richtig liegt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdpcmState {
    pub predicted: i16,
    pub step_index: u8,
}

impl AdpcmState {
    pub fn encode(&mut self, sample: i16) -> u8 {
        let diff = sample as i32 - self.predicted as i32;
        let step = self.step();
        let magnitude = ((diff.abs() * 64 + step / 2) / step).min(127) as u8;
        let code = if diff < 0 {
            magnitude | 0x80
        } else {
            magnitude
        };
        self.decode(code);
        code
    }

    pub fn decode(&mut self, code: u8) -> i16 {
        let magnitude = (code & 0x7F) as i32;
        let diff = (self.step() * magnitude) >> 6;
        let diff = if code & 0x80 != 0 { -diff } else { diff };
        self.predicted = (self.predicted as i32 + diff).clamp(-32768, 32767) as i16;

        // Wie bei IMA: kleine Beträge verkleinern die Schrittweite, große vergrößern sie.
        let change = match magnitude {
            0..=63 => -1,
            64..=79 => 2,
            80..=95 => 4,
            96..=111 => 6,
            _ => 8,
        };
        self.step_index = (self.index() as i32 + change).clamp(0, 88) as u8;
        self.predicted
    }

    // Der Index kann aus einem Paket kommen, darf also nie zum Panic führen.
    fn index(&self) -> usize {
        (self.step_index as usize).min(STEP_TABLE.len() - 1)
    }

    fn step(&self) -> i32 {
        STEP_TABLE[self.index()] as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snr_db(signal: impl Fn(f64) -> f64) -> f64 {
        let (mut enc, mut dec) = (AdpcmState::default(), AdpcmState::default());
        let (mut power, mut noise) = (0.0, 0.0);
        for n in 0..44100 {
            let x = signal(n as f64 / 44100.0) as i16;
            let y = dec.decode(enc.encode(x));
            assert_eq!(enc, dec);
            power += (x as f64).powi(2);
            noise += (x as f64 - y as f64).powi(2);
        }
        10.0 * (power / noise).log10()
    }

    #[test]
    fn signal_survives() {
        use std::f64::consts::TAU;
        for (freq, min) in [
            (100.0, 55.0),
            (1000.0, 38.0),
            (5000.0, 34.0),
            (15000.0, 30.0),
        ] {
            let snr = snr_db(|t| 16000.0 * (TAU * freq * t).sin());
            println!("{freq} Hz: {snr:.1} dB");
            assert!(snr > min, "{freq} Hz: {snr:.1} dB");
        }
    }

    #[test]
    fn full_scale_steps_and_bad_index_do_not_panic() {
        let mut enc = AdpcmState::default();
        for n in 0..1000 {
            enc.encode(if n % 7 < 3 { i16::MIN } else { i16::MAX });
        }
        AdpcmState {
            predicted: 0,
            step_index: 255,
        }
        .decode(0xFF);
    }
}
