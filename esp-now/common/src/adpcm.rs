//! 8-Bit ADPCM (2:1 Kompression)

const INDEX_TABLE: [i16; 256] = [
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
    4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
    8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
];

const STEP_TABLE: [i16; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

pub struct AdpcmEncoder {
    predicted_sample: i32,
    step_index: i16,
}

impl Default for AdpcmEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl AdpcmEncoder {
    pub fn new() -> Self {
        Self {
            predicted_sample: 0,
            step_index: 0,
        }
    }

    // 8-Bit ADPCM Encoding (2:1 Kompression, bessere Qualität)
    pub fn encode(&mut self, sample: i16) -> u8 {
        let diff = sample as i32 - self.predicted_sample;
        let step = STEP_TABLE[self.step_index as usize] as i32;

        let mut code = 0u8;
        let mut delta = diff.abs();

        // Sign bit
        if diff < 0 {
            code = 0x80;
        }

        // 7-Bit Magnitude
        for bit in (0..7).rev() {
            let threshold = step >> bit;
            if delta >= threshold {
                code |= 1 << bit;
                delta -= threshold;
            }
        }

        // Update predictor
        self.update_state(code);

        code
    }

    fn update_state(&mut self, code: u8) {
        let step = STEP_TABLE[self.step_index as usize] as i32;
        let magnitude = (code & 0x7F) as i32;
        let sign = (code & 0x80) != 0;

        let mut diff = (step * magnitude) >> 6;
        if sign {
            diff = -diff;
        }

        self.predicted_sample = (self.predicted_sample + diff).clamp(-32768, 32767);

        self.step_index = (self.step_index + INDEX_TABLE[code as usize]).clamp(0, 88);
    }

    pub fn reset(&mut self) {
        self.predicted_sample = 0;
        self.step_index = 0;
    }
}

pub struct AdpcmDecoder {
    predicted_sample: i32,
    step_index: i16,
}

impl Default for AdpcmDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl AdpcmDecoder {
    pub fn new() -> Self {
        Self {
            predicted_sample: 0,
            step_index: 0,
        }
    }

    pub fn decode(&mut self, code: u8) -> i16 {
        let step = STEP_TABLE[self.step_index as usize] as i32;
        let magnitude = (code & 0x7F) as i32;
        let sign = (code & 0x80) != 0;

        let mut diff = (step * magnitude) >> 6;
        if sign {
            diff = -diff;
        }

        self.predicted_sample = (self.predicted_sample + diff).clamp(-32768, 32767);

        self.step_index = (self.step_index + INDEX_TABLE[code as usize]).clamp(0, 88);

        self.predicted_sample as i16
    }

    pub fn reset(&mut self) {
        self.predicted_sample = 0;
        self.step_index = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encoder und Decoder müssen denselben Zustand mitführen.
    /// Sagt nichts über die Klangqualität aus.
    #[test]
    fn encoder_and_decoder_stay_in_sync() {
        let mut enc = AdpcmEncoder::new();
        let mut dec = AdpcmDecoder::new();
        for n in 0..10_000i32 {
            let sample = ((n * 7919) % 65536 - 32768) as i16;
            let decoded = dec.decode(enc.encode(sample));
            assert_eq!(decoded as i32, enc.predicted_sample);
            assert_eq!(dec.step_index, enc.step_index);
        }
    }
}
