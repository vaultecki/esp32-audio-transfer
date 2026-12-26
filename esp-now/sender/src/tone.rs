//! Testquelle: 440 Hz links, 660 Hz rechts, im Takt des ESP32-Quarzes

use common::{Frame, SAMPLE_RATE};
use esp_idf_svc::hal::{
    gpio::{InputPin, OutputPin},
    i2s::I2s,
    peripheral::Peripheral,
};
use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

pub const NAME: &str = "Testton";
const FREQUENCIES: [f32; 2] = [440.0, 660.0];
const AMPLITUDE: f32 = 8000.0; // ca. -12 dBFS

pub struct Source {
    start: Instant,
    produced: u64,
    phase: [f32; 2],
}

impl Source {
    /// Nimmt dieselben Pins wie die SPDIF-Quelle, benutzt sie aber nicht.
    pub fn new<I2S: I2s>(
        _i2s: impl Peripheral<P = I2S> + 'static,
        _bclk: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
        _ws: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
        _data: impl Peripheral<P = impl InputPin> + 'static,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            start: Instant::now(),
            produced: 0,
            phase: [0.0; 2],
        })
    }

    pub fn read(&mut self) -> anyhow::Result<impl Iterator<Item = Frame> + '_> {
        std::thread::sleep(Duration::from_millis(3));
        let due = self.start.elapsed().as_micros() as u64 * SAMPLE_RATE as u64 / 1_000_000;
        let count = due - self.produced;
        self.produced = due;
        Ok((0..count).map(|_| {
            [0, 1].map(|ch| {
                self.phase[ch] = (self.phase[ch] + FREQUENCIES[ch] / SAMPLE_RATE as f32).fract();
                ((self.phase[ch] * TAU).sin() * AMPLITUDE) as i16
            })
        }))
    }
}
