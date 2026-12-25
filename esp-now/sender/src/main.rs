use common::{
    adpcm::AdpcmEncoder,
    packet::{AudioPacketHeader, ESP_NOW_MAX_DATA, HEADER_LEN, HMAC_LEN, LMK, PMK},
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
    espnow::{EspNow, PeerInfo, BROADCAST},
    eventloop::EspSystemEventLoop,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, EspWifi},
};
use log::*;

// Display
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};
use ssd1306::{mode::BufferedGraphicsMode, prelude::*, I2CDisplayInterface, Ssd1306};

// Sample Rate Converter mit linearer Interpolation
mod src {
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
}

// Konfiguration
const TARGET_SAMPLE_RATE: u32 = 44100;
const BUFFER_SIZE: usize = 256;

struct DisplayStatus {
    packets_sent: u32,
    sample_rate: u32,
    encryption_active: bool,
    errors: u32,
    src_active: bool,
}

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 Enhanced SPDIF Sender v2.0");
    info!("Features: 8-bit ADPCM, SRC, OLED, Replay Protection");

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
    Text::new("SPDIF Sender v2", Point::new(5, 10), text_style)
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

    // ESP-NOW
    let espnow = EspNow::take()?;
    espnow.set_pmk(PMK)?;

    let peer = PeerInfo {
        peer_addr: BROADCAST,
        channel: 1,
        ifidx: esp_idf_svc::sys::wifi_interface_t_WIFI_IF_STA,
        encrypt: true,
        lmk: *LMK,
        ..Default::default()
    };
    espnow.add_peer(peer)?;
    info!("ESP-NOW ready");

    // I2S (DIR9001 Input)
    let detected_rate = TARGET_SAMPLE_RATE; // Könnte auto-detect sein
                                            // Der DIR9001 gibt BCLK und WS vor, der ESP32 ist Slave. Der DIR9001 taktet
                                            // 64 BCLK pro Frame, also 32-Bit-Slots mit den oberen 16 Bit als Nutzdaten.
    let i2s_config = StdConfig::new(
        Config::new().role(Role::Target),
        StdClkConfig::from_sample_rate_hz(detected_rate),
        StdSlotConfig::philips_slot_default(DataBitWidth::Bits16, SlotMode::Stereo)
            .slot_bit_width(SlotBitWidth::Bits32)
            .ws_width(32),
        StdGpioConfig::default(),
    );

    // BCLK=GPIO15, WS=GPIO16, DATA=GPIO17
    let mut i2s = I2sDriver::new_std_rx(
        peripherals.i2s0,
        &i2s_config,
        peripherals.pins.gpio15,
        peripherals.pins.gpio17,
        AnyIOPin::none(),
        peripherals.pins.gpio16,
    )?;
    i2s.rx_enable()?;

    info!("I2S ready at {} Hz", detected_rate);

    // Sample Rate Converter
    let mut src_converter = src::SampleRateConverter::new(detected_rate, TARGET_SAMPLE_RATE);

    // ADPCM Encoder (8-bit)
    let mut encoder_left = AdpcmEncoder::new();
    let mut encoder_right = AdpcmEncoder::new();

    let mut sequence_number = 0u32;
    let mut display_status = DisplayStatus {
        packets_sent: 0,
        sample_rate: detected_rate,
        encryption_active: true,
        errors: 0,
        src_active: detected_rate != TARGET_SAMPLE_RATE,
    };

    let mut last_display_update = std::time::Instant::now();
    let mut i2s_bytes = vec![0u8; BUFFER_SIZE * 8];
    let mut audio_buffer = Vec::with_capacity(BUFFER_SIZE * 4);

    info!("Starting audio stream...");

    loop {
        // I2S Read
        match i2s.read(&mut i2s_bytes, BLOCK) {
            Ok(bytes_read) => {
                let samples_read = bytes_read / 4;

                if samples_read == 0 {
                    continue;
                }

                audio_buffer.clear();
                audio_buffer.extend(
                    i2s_bytes[..samples_read * 4]
                        .chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]])),
                );

                // Sample Rate Conversion
                let converted = src_converter.process(&audio_buffer);

                // 8-Bit ADPCM Encode
                let mut adpcm_data = Vec::with_capacity(converted.len());

                for i in 0..converted.len() / 2 {
                    adpcm_data.push(encoder_left.encode(converted[i * 2]));
                    adpcm_data.push(encoder_right.encode(converted[i * 2 + 1]));
                }

                // Timestamp (Replay Protection)
                let timestamp = unsafe { esp_idf_svc::sys::esp_timer_get_time() as u64 };

                // Header
                let mut header = AudioPacketHeader {
                    sequence: sequence_number,
                    timestamp,
                    samples_count: (converted.len() / 2) as u16,
                    sample_rate: TARGET_SAMPLE_RATE as u16,
                    channels: 2,
                    flags: 0x01, // 8-bit ADPCM
                    hmac: [0u8; HMAC_LEN],
                };

                // HMAC-SHA256
                header.sign(&adpcm_data);

                // Packet
                let mut packet = Vec::with_capacity(HEADER_LEN + adpcm_data.len());
                packet.extend_from_slice(header.as_bytes());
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
                    update_display(&mut display, &display_status, text_style)?;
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
    Text::new("SPDIF TX", Point::new(35, 8), text_style)
        .draw(display)
        .map_err(display_err)?;

    // Stats
    let mut buf = heapless::String::<64>::new();

    write!(&mut buf, "Pkts: {}", status.packets_sent).ok();
    Text::new(&buf, Point::new(0, 22), text_style)
        .draw(display)
        .map_err(display_err)?;

    buf.clear();
    write!(&mut buf, "Rate: {}Hz", status.sample_rate).ok();
    Text::new(&buf, Point::new(0, 34), text_style)
        .draw(display)
        .map_err(display_err)?;

    buf.clear();
    let src = if status.src_active { "ON" } else { "OFF" };
    write!(&mut buf, "SRC: {}", src).ok();
    Text::new(&buf, Point::new(0, 46), text_style)
        .draw(display)
        .map_err(display_err)?;

    buf.clear();
    write!(&mut buf, "Err: {}", status.errors).ok();
    Text::new(&buf, Point::new(0, 58), text_style)
        .draw(display)
        .map_err(display_err)?;

    // Encryption indicator
    if status.encryption_active {
        Text::new("[ENC]", Point::new(90, 58), text_style)
            .draw(display)
            .map_err(display_err)?;
    }

    display.flush().map_err(display_err)?;
    Ok(())
}
