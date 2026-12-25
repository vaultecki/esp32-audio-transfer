//! SPDIF-Eingang über den DIR9001 an I2S

use super::resample::SampleRateConverter;
use common::{Frame, SAMPLE_RATE};
use esp_idf_svc::hal::{
    delay::BLOCK,
    gpio::{AnyIOPin, InputPin, OutputPin},
    i2s::{config::*, I2s, I2sDriver, I2sRx},
    peripheral::Peripheral,
};

pub const NAME: &str = "SPDIF";
const BLOCK_FRAMES: usize = 128;
/// Die Abtastrate der Quelle wird noch nicht erkannt.
const INPUT_RATE: u32 = SAMPLE_RATE;

pub struct Source {
    i2s: I2sDriver<'static, I2sRx>,
    converter: SampleRateConverter,
    bytes: [u8; BLOCK_FRAMES * 4],
}

impl Source {
    pub fn new<I2S: I2s>(
        i2s: impl Peripheral<P = I2S> + 'static,
        bclk: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
        ws: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
        data: impl Peripheral<P = impl InputPin> + 'static,
    ) -> anyhow::Result<Self> {
        // Der DIR9001 gibt BCLK und WS vor, der ESP32 ist Slave. Der DIR9001 taktet
        // 64 BCLK pro Frame, also 32-Bit-Slots mit den oberen 16 Bit als Nutzdaten.
        let config = StdConfig::new(
            Config::new().role(Role::Target),
            StdClkConfig::from_sample_rate_hz(INPUT_RATE),
            StdSlotConfig::philips_slot_default(DataBitWidth::Bits16, SlotMode::Stereo)
                .slot_bit_width(SlotBitWidth::Bits32)
                .ws_width(32),
            StdGpioConfig::default(),
        );
        let mut i2s = I2sDriver::new_std_rx(i2s, &config, bclk, data, AnyIOPin::none(), ws)?;
        i2s.rx_enable()?;
        Ok(Self {
            i2s,
            converter: SampleRateConverter::new(INPUT_RATE, SAMPLE_RATE),
            bytes: [0; BLOCK_FRAMES * 4],
        })
    }

    pub fn read(&mut self) -> anyhow::Result<impl Iterator<Item = Frame>> {
        let len = self.i2s.read(&mut self.bytes, BLOCK)?;
        let samples: Vec<i16> = self.bytes[..len]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        let samples = self.converter.process(&samples);
        Ok((0..samples.len() / 2).map(move |n| [samples[n * 2], samples[n * 2 + 1]]))
    }
}
