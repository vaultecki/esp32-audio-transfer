use common::{
    adpcm::AdpcmDecoder,
    packet::{AudioPacketHeader, PMK},
};
use esp_idf_svc::hal::{
    delay::{FreeRtos, BLOCK},
    gpio::AnyIOPin,
    i2c::{I2cConfig, I2cDriver},
    i2s::{config::*, I2sDriver},
    peripherals::Peripherals,
    units::FromValueType,
};
use esp_idf_svc::{
    espnow::EspNow,
    eventloop::EspSystemEventLoop,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, EspWifi},
};
use log::*;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

// Display
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::Text,
};
use ssd1306::{mode::BufferedGraphicsMode, prelude::*, I2CDisplayInterface, Ssd1306};

// Adaptive Jitter Buffer mit dynamischer Größenanpassung
struct JitterBuffer {
    buffer: VecDeque<i16>,
    max_size: usize,
    min_size: usize,
    target_size: usize,
    underrun_count: u32,
    overrun_count: u32,
}

impl JitterBuffer {
    fn new(max_size: usize) -> Self {
        let target = max_size / 2;
        Self {
            buffer: VecDeque::with_capacity(max_size),
            max_size,
            min_size: max_size / 4,
            target_size: target,
            underrun_count: 0,
            overrun_count: 0,
        }
    }

    fn push(&mut self, samples: &[i16]) {
        for &sample in samples {
            if self.buffer.len() >= self.max_size {
                self.buffer.pop_front();
                self.overrun_count += 1;
            }
            self.buffer.push_back(sample);
        }

        // Adaptive target adjustment
        if self.underrun_count > 10 && self.target_size < self.max_size - 512 {
            self.target_size += 256;
            info!("Jitter buffer increased to {}", self.target_size);
            self.underrun_count = 0;
        }
    }

    fn pop_chunk(&mut self, size: usize) -> Option<Vec<i16>> {
        if self.buffer.len() < size {
            self.underrun_count += 1;
            return None;
        }

        let mut chunk = Vec::with_capacity(size);
        for _ in 0..size {
            if let Some(sample) = self.buffer.pop_front() {
                chunk.push(sample);
            }
        }
        Some(chunk)
    }

    fn len(&self) -> usize {
        self.buffer.len()
    }

    fn is_ready(&self) -> bool {
        self.buffer.len() >= self.target_size
    }

    fn fill_percentage(&self) -> f32 {
        (self.buffer.len() as f32 / self.max_size as f32) * 100.0
    }

    fn stats(&self) -> (u32, u32) {
        (self.underrun_count, self.overrun_count)
    }
}

// Config
const SAMPLE_RATE: u32 = 44100;
const JITTER_BUFFER_SIZE: usize = 8192; // Größer für bessere Stabilität
const CHUNK_SIZE: usize = 512;

struct DisplayStatus {
    packets_received: u32,
    sample_rate: u32,
    buffer_fill: f32,
    encryption_active: bool,
    errors: u32,
    underruns: u32,
    replay_detected: u32,
}

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 Enhanced SPDIF Receiver v2.0");
    info!("Features: 8-bit ADPCM, Jitter Buffer, OLED, Replay Protection");

    let peripherals = Peripherals::take()?;
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // OLED Display (I2C0, SDA=GPIO21, SCL=GPIO18)
    info!("Initializing OLED display...");
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio21,
        peripherals.pins.gpio18,
        &I2cConfig::new().baudrate(400.kHz().into()),
    )?;

    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    display.init().map_err(display_err)?;
    display.clear(BinaryColor::Off).map_err(display_err)?;

    let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    Text::new("SPDIF Receiver", Point::new(5, 10), text_style)
        .draw(&mut display)
        .map_err(display_err)?;
    Text::new("8-bit ADPCM", Point::new(15, 25), text_style)
        .draw(&mut display)
        .map_err(display_err)?;
    Text::new("Initializing...", Point::new(15, 40), text_style)
        .draw(&mut display)
        .map_err(display_err)?;
    display.flush().map_err(display_err)?;

    info!("OLED initialized");
    FreeRtos::delay_ms(2000);

    // WiFi
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, sys_loop.clone(), Some(nvs))?,
        sys_loop,
    )?;

    wifi.set_configuration(&esp_idf_svc::wifi::Configuration::Client(
        esp_idf_svc::wifi::ClientConfiguration {
            ssid: "ESP-NOW".try_into().unwrap(),
            ..Default::default()
        },
    ))?;

    wifi.start()?;
    info!("WiFi started");

    // Shared Audio Buffer (Thread-safe)
    let audio_buffer = Arc::new(Mutex::new(JitterBuffer::new(JITTER_BUFFER_SIZE * 2)));
    let audio_buffer_clone = audio_buffer.clone();

    // Display Status
    let display_status = Arc::new(Mutex::new(DisplayStatus {
        packets_received: 0,
        sample_rate: SAMPLE_RATE,
        buffer_fill: 0.0,
        encryption_active: true,
        errors: 0,
        underruns: 0,
        replay_detected: 0,
    }));
    let display_status_clone = display_status.clone();

    // ADPCM Decoders
    let decoder_left = Arc::new(Mutex::new(AdpcmDecoder::new()));
    let decoder_right = Arc::new(Mutex::new(AdpcmDecoder::new()));
    let decoder_left_clone = decoder_left.clone();
    let decoder_right_clone = decoder_right.clone();

    // Replay protection
    let last_timestamp = Arc::new(Mutex::new(0u64));
    let last_timestamp_clone = last_timestamp.clone();

    // ESP-NOW
    let espnow = EspNow::take()?;
    espnow.set_pmk(PMK)?;
    info!("ESP-NOW ready");

    // ESP-NOW Callback
    espnow.register_recv_cb(move |_src_addr, data| {
        let Some((header, adpcm_data)) = AudioPacketHeader::parse(data) else {
            return;
        };

        if !header.verify(adpcm_data) {
            error!("HMAC verification failed!");
            if let Ok(mut status) = display_status_clone.lock() {
                status.errors += 1;
            }
            return;
        }

        // Replay Protection
        let mut last_ts = last_timestamp_clone.lock().unwrap();
        if header.timestamp <= *last_ts && *last_ts != 0 {
            warn!("Replay attack detected! Old timestamp.");
            if let Ok(mut status) = display_status_clone.lock() {
                status.replay_detected += 1;
            }
            return;
        }
        *last_ts = header.timestamp;

        // Decode ADPCM
        let mut pcm_samples = Vec::with_capacity(adpcm_data.len() * 2);

        let mut dec_left = decoder_left_clone.lock().unwrap();
        let mut dec_right = decoder_right_clone.lock().unwrap();

        for i in 0..adpcm_data.len() / 2 {
            let left_sample = dec_left.decode(adpcm_data[i * 2]);
            let right_sample = dec_right.decode(adpcm_data[i * 2 + 1]);

            pcm_samples.push(left_sample);
            pcm_samples.push(right_sample);
        }

        // Push to Jitter Buffer
        if let Ok(mut buffer) = audio_buffer_clone.lock() {
            buffer.push(&pcm_samples);

            if let Ok(mut status) = display_status_clone.lock() {
                status.packets_received += 1;
                status.buffer_fill = buffer.fill_percentage();
            }
        }
    })?;

    info!("ESP-NOW callback registered");

    // I2S Output (PCM5102)
    let i2s_config = StdConfig::philips(SAMPLE_RATE, DataBitWidth::Bits16);

    // BCLK=GPIO15, WS=GPIO16, DATA=GPIO17
    let mut i2s = I2sDriver::new_std_tx(
        peripherals.i2s0,
        &i2s_config,
        peripherals.pins.gpio15,
        peripherals.pins.gpio17,
        AnyIOPin::none(),
        peripherals.pins.gpio16,
    )?;
    i2s.tx_enable()?;

    info!("I2S ready at {} Hz", SAMPLE_RATE);

    // Wait for buffer fill
    info!("Waiting for buffer fill...");
    loop {
        let buffer = audio_buffer.lock().unwrap();
        if buffer.is_ready() {
            info!("Buffer ready, starting playback");
            break;
        }
        drop(buffer);
        FreeRtos::delay_ms(10);
    }

    let mut last_display_update = std::time::Instant::now();

    info!("Starting playback...");

    // Playback Loop
    loop {
        let chunk = {
            let mut buffer = audio_buffer.lock().unwrap();
            buffer.pop_chunk(CHUNK_SIZE * 2)
        };

        if let Some(samples) = chunk {
            // I2S Output
            if let Err(e) = i2s.write_all(&to_bytes(&samples), BLOCK) {
                error!("I2S TX error: {:?}", e);
                if let Ok(mut status) = display_status.lock() {
                    status.errors += 1;
                }
            }
        } else {
            // Buffer underrun
            warn!("Buffer underrun!");
            if let Ok(mut status) = display_status.lock() {
                status.underruns += 1;
            }

            let silence = vec![0u8; CHUNK_SIZE * 4];
            let _ = i2s.write_all(&silence, BLOCK);
            FreeRtos::delay_ms(10);
        }

        // Display Update (10 Hz)
        if last_display_update.elapsed().as_millis() >= 100 {
            if let Ok(status) = display_status.lock() {
                update_display(&mut display, &status, text_style)?;
            }
            last_display_update = std::time::Instant::now();
        }
    }
}

fn to_bytes(samples: &[i16]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

// DisplayError implementiert std::error::Error nicht
fn display_err(e: impl core::fmt::Debug) -> anyhow::Error {
    anyhow::anyhow!("Display: {e:?}")
}

fn update_display(
    display: &mut Ssd1306<
        impl WriteOnlyDataCommand,
        DisplaySize128x64,
        BufferedGraphicsMode<DisplaySize128x64>,
    >,
    status: &DisplayStatus,
    text_style: MonoTextStyle<BinaryColor>,
) -> anyhow::Result<()> {
    use core::fmt::Write;

    display.clear(BinaryColor::Off).map_err(display_err)?;

    // Title
    Text::new("SPDIF RX", Point::new(35, 8), text_style)
        .draw(display)
        .map_err(display_err)?;

    // Stats
    let mut buf = heapless::String::<64>::new();

    write!(&mut buf, "Pkts: {}", status.packets_received).ok();
    Text::new(&buf, Point::new(0, 22), text_style)
        .draw(display)
        .map_err(display_err)?;

    buf.clear();
    write!(&mut buf, "Buf: {:.0}%", status.buffer_fill).ok();
    Text::new(&buf, Point::new(0, 34), text_style)
        .draw(display)
        .map_err(display_err)?;

    // Buffer level bar
    let bar_width = ((status.buffer_fill / 100.0) * 110.0) as i32;
    Rectangle::new(Point::new(0, 40), Size::new(bar_width as u32, 4))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(display)
        .map_err(display_err)?;

    buf.clear();
    write!(&mut buf, "Err: {}", status.errors).ok();
    Text::new(&buf, Point::new(0, 50), text_style)
        .draw(display)
        .map_err(display_err)?;

    buf.clear();
    write!(
        &mut buf,
        "U/R: {}/{}",
        status.underruns, status.replay_detected
    )
    .ok();
    Text::new(&buf, Point::new(0, 62), text_style)
        .draw(display)
        .map_err(display_err)?;

    // Encryption indicator
    if status.encryption_active {
        Text::new("[ENC]", Point::new(90, 62), text_style)
            .draw(display)
            .map_err(display_err)?;
    }

    display.flush().map_err(display_err)?;
    Ok(())
}
