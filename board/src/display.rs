//! OLED-Statusanzeige in einem eigenen Thread
//!
//! Ein Bild braucht über I2C rund 25 ms und würde sonst den Audio-Loop aufhalten.
//! Ohne angeschlossenes Display läuft alles andere normal weiter.

use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::Text,
};
use esp_idf_svc::hal::{
    gpio::{InputPin, OutputPin},
    i2c::{I2c, I2cConfig, I2cDriver},
    peripheral::Peripheral,
    units::FromValueType,
};
use log::warn;
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
use std::time::Duration;

pub struct Screen {
    pub title: &'static str,
    pub lines: [String; 4],
    /// Balken unter der zweiten Zeile, in Prozent
    pub bar: Option<u32>,
}

pub fn spawn<I2C: I2c>(
    i2c: impl Peripheral<P = I2C> + 'static,
    sda: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
    scl: impl Peripheral<P = impl InputPin + OutputPin> + 'static,
    screen: impl Fn() -> Screen + Send + 'static,
) -> anyhow::Result<()> {
    let i2c = I2cDriver::new(i2c, sda, scl, &I2cConfig::new().baudrate(400.kHz().into()))?;
    std::thread::Builder::new()
        .name("display".into())
        .stack_size(8192)
        .spawn(move || {
            if let Err(e) = run(i2c, screen) {
                warn!("Kein Display, weiter ohne: {e}");
            }
        })?;
    Ok(())
}

fn run(i2c: I2cDriver<'static>, screen: impl Fn() -> Screen) -> anyhow::Result<()> {
    let mut display = Ssd1306::new(
        I2CDisplayInterface::new(i2c),
        DisplaySize128x64,
        DisplayRotation::Rotate0,
    )
    .into_buffered_graphics_mode();
    display.init().map_err(display_err)?;

    let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    loop {
        let screen = screen();
        display.clear(BinaryColor::Off).map_err(display_err)?;
        Text::new(screen.title, Point::new(35, 8), style)
            .draw(&mut display)
            .map_err(display_err)?;
        for (line, y) in screen.lines.iter().zip([22, 34, 50, 62]) {
            Text::new(line, Point::new(0, y), style)
                .draw(&mut display)
                .map_err(display_err)?;
        }
        if let Some(percent) = screen.bar {
            Rectangle::new(
                Point::new(0, 38),
                Size::new(percent.min(100) * 128 / 100, 3),
            )
            .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
            .draw(&mut display)
            .map_err(display_err)?;
        }
        display.flush().map_err(display_err)?;
        std::thread::sleep(Duration::from_millis(200));
    }
}

// DisplayError implementiert std::error::Error nicht
fn display_err(e: impl core::fmt::Debug) -> anyhow::Error {
    anyhow::anyhow!("{e:?}")
}
