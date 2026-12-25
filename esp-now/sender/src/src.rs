//! Sample Rate Converter mit linearer Interpolation

use log::info;

pub struct SampleRateConverter {
    input_rate: u32,
    output_rate: u32,
    phase: f32,
    last_sample_left: i16,
    last_sample_right: i16,
}

impl SampleRateConverter {
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        info!("SRC: {} Hz -> {} Hz", input_rate, output_rate);
        Self {
            input_rate,
            output_rate,
            phase: 0.0,
            last_sample_left: 0,
            last_sample_right: 0,
        }
    }

    pub fn process(&mut self, input: &[i16]) -> Vec<i16> {
        if self.input_rate == self.output_rate {
            // Pass-through - keine Konvertierung nötig
            return input.to_vec();
        }

        let ratio = self.input_rate as f32 / self.output_rate as f32;
        let output_samples = ((input.len() / 2) as f32 / ratio) as usize;
        let mut output = Vec::with_capacity(output_samples * 2);

        let mut input_idx = 0.0f32;

        while (input_idx as usize) < input.len() / 2 {
            let idx = input_idx as usize;
            let frac = input_idx - input_idx.floor();

            let left = if idx < input.len() / 2 {
                input[idx * 2]
            } else {
                self.last_sample_left
            };

            let right = if idx < input.len() / 2 {
                input[idx * 2 + 1]
            } else {
                self.last_sample_right
            };

            let next_left = if idx + 1 < input.len() / 2 {
                input[(idx + 1) * 2]
            } else {
                left
            };

            let next_right = if idx + 1 < input.len() / 2 {
                input[(idx + 1) * 2 + 1]
            } else {
                right
            };

            // Linear interpolation
            let interp_left = self.lerp(left, next_left, frac);
            let interp_right = self.lerp(right, next_right, frac);

            output.push(interp_left);
            output.push(interp_right);

            self.last_sample_left = left;
            self.last_sample_right = right;

            input_idx += ratio;
        }

        output
    }

    fn lerp(&self, a: i16, b: i16, t: f32) -> i16 {
        (a as f32 + (b as f32 - a as f32) * t) as i16
    }

    pub fn set_input_rate(&mut self, rate: u32) {
        if rate != self.input_rate {
            info!("SRC: Rate changed to {} Hz", rate);
            self.input_rate = rate;
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.last_sample_left = 0;
        self.last_sample_right = 0;
    }
}
