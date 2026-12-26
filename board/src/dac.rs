//! Analogausgang über einen PCM5102 an I2S

use common::{Frame, SAMPLE_RATE};
use esp_idf_svc::hal::{
    delay::BLOCK,
    gpio::{AnyIOPin, InputPin, OutputPin},
    i2s::{config::*, I2s, I2sDriver, I2sTx},
    peripheral::Peripheral,
};

pub const CHUNK_FRAMES: usize = 128;

pub struct Dac {
    i2s: I2sDriver<'static, I2sTx>,
    bytes: [u8; CHUNK_FRAMES * 4],
}

impl Dac {
    pub fn new<I2S: I2s>(
        i2s: impl Peripheral<P = I2S> + 'static,
        bclk: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
        ws: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
        data: impl Peripheral<P = impl OutputPin> + 'static,
    ) -> anyhow::Result<Self> {
        let config = StdConfig::philips(SAMPLE_RATE, DataBitWidth::Bits16);
        let mut i2s = I2sDriver::new_std_tx(i2s, &config, bclk, data, AnyIOPin::none(), ws)?;
        i2s.tx_enable()?;
        Ok(Self {
            i2s,
            bytes: [0; CHUNK_FRAMES * 4],
        })
    }

    /// Blockiert, bis Platz ist, und gibt damit den Takt der Wiedergabe vor.
    pub fn write(&mut self, frames: &[Frame; CHUNK_FRAMES]) -> anyhow::Result<()> {
        for (sample, out) in frames
            .as_flattened()
            .iter()
            .zip(self.bytes.chunks_exact_mut(2))
        {
            out.copy_from_slice(&sample.to_le_bytes());
        }
        self.i2s.write_all(&self.bytes, BLOCK)?;
        Ok(())
    }
}
