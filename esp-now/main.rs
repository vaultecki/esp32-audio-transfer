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
    espnow::{EspNow, PeerInfo, BROADCAST},
    eventloop::EspSystemEventLoop,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, EspWifi},
};
use esp_idf_sys as _;
use log::*;
use std::sync::{Arc, Mutex};

// Display
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};

// Security
use hmac::{Hmac, Mac};
use sha2::Sha256;
type HmacSha256 = Hmac<Sha256>;

// 8-Bit ADPCM Encoder (höhere Qualität als 4-Bit)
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

    pub struct AdpcmEncoder {
        predicted_sample: i32,
        step_index: i16,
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
            
            self.step_index = (self.step_index + INDEX_TABLE[code as usize])
                .clamp(0, 88);
        }

        pub fn reset(&mut self) {
            self.predicted_sample = 0;
            self.step_index = 0;
        }
    }
}

// Sample Rate Converter mit linearer Interpolation
mod src {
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
            
            let mut input_idx = 0.0;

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
}

// Konfiguration
const TARGET_SAMPLE_RATE: u32 = 44100;
const BUFFER_SIZE: usize = 256;
const ESP_NOW_MAX_DATA: usize = 250;

// ÄNDERN SIE DIES FÜR IHRE INSTALLATION!
const HMAC_SECRET: &[u8] = b"IhrGeheimesHMACSecret32Bytes!!!!";

// ESP-NOW Paket mit Sicherheit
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
    packets_sent: u32,
    sample_rate: u32,
    encryption_active: bool,
    errors: u32,
    src_active: bool,
}

fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 Enhanced SPDIF Sender v2.0");
    info!("Features: 8-bit ADPCM, SRC, OLED, Replay Protection");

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
    Text::new("SPDIF Sender v2", Point::new(5, 10), text_style)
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

    // ESP-NOW
    let mut espnow = EspNow::take()?;
    espnow.set_pmk(b"pmk1234567890123")?;
    
    let peer = PeerInfo {
        peer_addr: BROADCAST,
        channel: 1,
        ifidx: esp_idf_svc::wifi::WifiDeviceId::Sta,
        encrypt: true,
        lmk: Some(*b"lmk1234567890123"),
    };
    espnow.add_peer(peer)?;
    info!("ESP-NOW ready");

    // I2S (DIR9001 Input)
    let detected_rate = TARGET_SAMPLE_RATE; // Könnte auto-detect sein
    let i2s_config = I2sConfig::new()
        .sample_rate(detected_rate)
        .data_bit_width(DataBitWidth::Bits16)
        .channel_format(StdConfig::philips_slot_default(SlotMode::Stereo));

    let mut i2s = I2sDriver::new_std_rx(
        peripherals.i2s0,
        &i2s_config,
        gpio::PinDriver::input(peripherals.pins.gpio26)?,
        gpio::PinDriver::input(peripherals.pins.gpio25)?,
        Some(gpio::PinDriver::input(peripherals.pins.gpio33)?),
        None,
    )?;

    info!("I2S ready at {} Hz", detected_rate);

    // Sample Rate Converter
    let mut src_converter = src::SampleRateConverter::new(detected_rate, TARGET_SAMPLE_RATE);

    // ADPCM Encoder (8-bit)
    let mut encoder_left = adpcm8::AdpcmEncoder::new();
    let mut encoder_right = adpcm8::AdpcmEncoder::new();
    
    let mut sequence_number = 0u32;
    let mut display_status = DisplayStatus {
        packets_sent: 0,
        sample_rate: detected_rate,
        encryption_active: true,
        errors: 0,
        src_active: detected_rate != TARGET_SAMPLE_RATE,
    };

    let mut last_display_update = std::time::Instant::now();
    let mut audio_buffer = vec![0i16; BUFFER_SIZE * 4];

    info!("Starting audio stream...");

    loop {
        // I2S Read
        match i2s.rx(&mut audio_buffer, portMAX_DELAY) {
            Ok(bytes_read) => {
                let samples_read = bytes_read / 4;
                
                if samples_read == 0 {
                    continue;
                }

                // Sample Rate Conversion
                let converted = src_converter.process(&audio_buffer[..samples_read * 2]);

                // 8-Bit ADPCM Encode
                let mut adpcm_data = Vec::with_capacity(converted.len());
                
                for i in 0..converted.len() / 2 {
                    adpcm_data.push(encoder_left.encode(converted[i * 2]));
                    adpcm_data.push(encoder_right.encode(converted[i * 2 + 1]));
                }

                // Timestamp (Replay Protection)
                let timestamp = unsafe { esp_idf_sys::esp_timer_get_time() as u64 };

                // Header
                let mut header = AudioPacketHeader {
                    sequence: sequence_number,
                    timestamp,
                    samples_count: (converted.len() / 2) as u16,
                    sample_rate: TARGET_SAMPLE_RATE as u16,
                    channels: 2,
                    flags: 0x01, // 8-bit ADPCM
                    hmac: [0u8; 32],
                };

                // HMAC-SHA256
                let mut mac = HmacSha256::new_from_slice(HMAC_SECRET)
                    .expect("HMAC");
                
                unsafe {
                    let header_bytes = core::slice::from_raw_parts(
                        &header as *const _ as *const u8,
                        core::mem::size_of::<AudioPacketHeader>() - 32,
                    );
                    mac.update(header_bytes);
                }
                mac.update(&adpcm_data);
                
                header.hmac.copy_from_slice(mac.finalize().into_bytes().as_slice());

                // Packet
                let mut packet = Vec::with_capacity(
                    core::mem::size_of::<AudioPacketHeader>() + adpcm_data.len()
                );
                
                unsafe {
                    packet.extend_from_slice(core::slice::from_raw_parts(
                        &header as *const _ as *const u8,
                        core::mem::size_of::<AudioPacketHeader>(),
                    ));
                }
                packet.extend_from_slice(&adpcm_data);

                // Send
                if packet.len() <= ESP_NOW_MAX_DATA {
                    match espnow.send(BROADCAST, &packet) {
                        Ok(_) => display_status.packets_sent += 1,
                        Err(e) => {
                            error!("TX error: {:?}", e);
                            display_status.errors += 1;
                        }
                    }
                }

                sequence_number = sequence_number.wrapping_add(1);

                // Display Update (10 Hz)
                if last_display_update.elapsed().as_millis() >= 100 {
                    update_display(&mut display, &display_status, &text_style)?;
                    last_display_update = std::time::Instant::now();
                }
            }
            Err(e) => {
                error!("I2S error: {:?}", e);
                display_status.errors += 1;
                FreeRtos::delay_ms(10);
            }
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
    Text::new("SPDIF TX", Point::new(35, 8), text_style).draw(display)?;

    // Stats
    let mut buf = heapless::String::<64>::new();
    
    write!(&mut buf, "Pkts: {}", status.packets_sent).ok();
    Text::new(&buf, Point::new(0, 22), text_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Rate: {}Hz", status.sample_rate).ok();
    Text::new(&buf, Point::new(0, 34), text_style).draw(display)?;
    
    buf.clear();
    let src = if status.src_active { "ON" } else { "OFF" };
    write!(&mut buf, "SRC: {}", src).ok();
    Text::new(&buf, Point::new(0, 46), text_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Err: {}", status.errors).ok();
    Text::new(&buf, Point::new(0, 58), text_style).draw(display)?;

    // Encryption indicator
    if status.encryption_active {
        Text::new("[ENC]", Point::new(90, 58), text_style).draw(display)?;
    }

    display.flush()?;
    Ok(())
}
