use esp_idf_hal::{
    delay::FreeRtos,
    gpio::{self, PinDriver},
    i2c::{I2cConfig, I2cDriver},
    i2s::{
        config::{Config as I2sConfig, DataBitWidth, SlotMode, StdConfig},
        I2sDriver,
    },
    peripherals::Peripherals,
    prelude::*,
};
use esp_idf_svc::{
    espnow::EspNow,
    eventloop::EspSystemEventLoop,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, EspWifi},
};
use esp_idf_sys as _;
use log::*;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

// Display
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
    primitives::{Rectangle, PrimitiveStyle},
};
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};

// Security
use hmac::{Hmac, Mac};
use sha2::Sha256;
type HmacSha256 = Hmac<Sha256>;

// 8-Bit ADPCM Decoder
mod adpcm8 {
    const INDEX_TABLE: [i16; 256] = [
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
        6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
        6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
        8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
        8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8,
    ];
    
    const STEP_TABLE: [i16; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45,
        50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230,
        253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
        1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327,
        3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487,
        12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
    ];

    pub struct AdpcmDecoder {
        predicted_sample: i32,
        step_index: i16,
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
            
            self.step_index = (self.step_index + INDEX_TABLE[code as usize])
                .clamp(0, 88);

            self.predicted_sample as i16
        }

        pub fn reset(&mut self) {
            self.predicted_sample = 0;
            self.step_index = 0;
        }
    }
}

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

const HMAC_SECRET: &[u8] = b"IhrGeheimesHMACSecret32Bytes!!!!";

// Paket Header
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct AudioPacketHeader {
    sequence: u32,
    timestamp: u64,
    samples_count: u16,
    sample_rate: u16,
    channels: u8,
    flags: u8,
    hmac: [u8; 32],
}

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
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 Enhanced SPDIF Receiver v2.0");
    info!("Features: 8-bit ADPCM, Jitter Buffer, OLED, Replay Protection");

    let peripherals = Peripherals::take()?;
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // OLED Display (I2C0, SDA=GPIO21, SCL=GPIO22)
    info!("Initializing OLED display...");
    let i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio21,
        peripherals.pins.gpio22,
        &I2cConfig::new().baudrate(400.kHz().into()),
    )?;

    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    display.init()?;
    display.clear(BinaryColor::Off)?;

    let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    Text::new("SPDIF Receiver", Point::new(5, 10), text_style)
        .draw(&mut display)?;
    Text::new("8-bit ADPCM", Point::new(15, 25), text_style)
        .draw(&mut display)?;
    Text::new("Initializing...", Point::new(15, 40), text_style)
        .draw(&mut display)?;
    display.flush()?;
    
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
    let decoder_left = Arc::new(Mutex::new(adpcm8::AdpcmDecoder::new()));
    let decoder_right = Arc::new(Mutex::new(adpcm8::AdpcmDecoder::new()));
    let decoder_left_clone = decoder_left.clone();
    let decoder_right_clone = decoder_right.clone();

    // Replay protection
    let last_timestamp = Arc::new(Mutex::new(0u64));
    let last_timestamp_clone = last_timestamp.clone();

    // ESP-NOW
    let mut espnow = EspNow::take()?;
    espnow.set_pmk(b"pmk1234567890123")?;
    info!("ESP-NOW ready");

    // ESP-NOW Callback
    espnow.register_recv_cb(move |_src_addr, data| {
        if data.len() < core::mem::size_of::<AudioPacketHeader>() {
            return;
        }

        // Parse Header
        let header = unsafe {
            core::ptr::read_unaligned(data.as_ptr() as *const AudioPacketHeader)
        };

        // HMAC Verification
        let mut mac = match HmacSha256::new_from_slice(HMAC_SECRET) {
            Ok(m) => m,
            Err(_) => return,
        };

        unsafe {
            let header_bytes = core::slice::from_raw_parts(
                &header as *const _ as *const u8,
                core::mem::size_of::<AudioPacketHeader>() - 32,
            );
            mac.update(header_bytes);
        }

        let adpcm_start = core::mem::size_of::<AudioPacketHeader>();
        let adpcm_data = &data[adpcm_start..];
        mac.update(adpcm_data);

        if mac.verify_slice(&header.hmac).is_err() {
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
    let i2s_config = I2sConfig::new()
        .sample_rate(SAMPLE_RATE)
        .data_bit_width(DataBitWidth::Bits16)
        .channel_format(StdConfig::philips_slot_default(SlotMode::Stereo));

    let mut i2s = I2sDriver::new_std_tx(
        peripherals.i2s0,
        &i2s_config,
        gpio::PinDriver::output(peripherals.pins.gpio26)?,
        gpio::PinDriver::output(peripherals.pins.gpio25)?,
        Some(gpio::PinDriver::output(peripherals.pins.gpio33)?),
        None,
    )?;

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
            if let Err(e) = i2s.tx(&samples, portMAX_DELAY) {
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
            
            let silence = vec![0i16; CHUNK_SIZE * 2];
            let _ = i2s.tx(&silence, portMAX_DELAY);
            FreeRtos::delay_ms(10);
        }

        // Display Update (10 Hz)
        if last_display_update.elapsed().as_millis() >= 100 {
            if let Ok(status) = display_status.lock() {
                update_display(&mut display, &status, &text_style)?;
            }
            last_display_update = std::time::Instant::now();
        }
    }
}

fn update_display(
    display: &mut Ssd1306<
        impl WriteOnlyDataCommand,
        impl DisplaySize,
        BufferedGraphicsMode<impl DisplaySize>,
    >,
    status: &DisplayStatus,
    text_style: &MonoTextStyle<BinaryColor>,
) -> anyhow::Result<()> {
    use core::fmt::Write;
    
    display.clear(BinaryColor::Off)?;

    // Title
    Text::new("SPDIF RX", Point::new(35, 8), text_style).draw(display)?;

    // Stats
    let mut buf = heapless::String::<64>::new();
    
    write!(&mut buf, "Pkts: {}", status.packets_received).ok();
    Text::new(&buf, Point::new(0, 22), text_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Buf: {:.0}%", status.buffer_fill).ok();
    Text::new(&buf, Point::new(0, 34), text_style).draw(display)?;
    
    // Buffer level bar
    let bar_width = ((status.buffer_fill / 100.0) * 110.0) as i32;
    Rectangle::new(Point::new(0, 40), Size::new(bar_width as u32, 4))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Err: {}", status.errors).ok();
    Text::new(&buf, Point::new(0, 50), text_style).draw(display)?;

    buf.clear();
    write!(&mut buf, "U/R: {}/{}", status.underruns, status.replay_detected).ok();
    Text::new(&buf, Point::new(0, 62), text_style).draw(display)?;

    // Encryption indicator
    if status.encryption_active {
        Text::new("[ENC]", Point::new(90, 62), text_style).draw(display)?;
    }

    display.flush()?;
    Ok(())
}
