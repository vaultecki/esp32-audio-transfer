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
    eventloop::EspSystemEventLoop,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi},
};
use esp_idf_sys as _;
use log::*;
use std::net::UdpSocket;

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

// ==================== KONFIGURATION ====================
// ÄNDERN SIE DIESE WERTE FÜR IHR NETZWERK!

const WIFI_SSID: &str = "IhrWiFiName";
const WIFI_PASS: &str = "IhrWiFiPasswort";
const RECEIVER_IP: &str = "192.168.1.100";  // IP des Empfängers
const AUDIO_PORT: u16 = 5000;

const SAMPLE_RATE: u32 = 44100;
const BUFFER_SIZE: usize = 512;  // Samples pro Kanal
const UDP_MAX_PACKET: usize = 1472; // MTU 1500 - 28 (IP+UDP Header)

// Security Secret (32 Bytes) - ÄNDERN SIE DIES!
const HMAC_SECRET: &[u8] = b"IhrGeheimesSecret32BytesHier!!!";

// =======================================================

// Sample Rate Converter
mod src {
    pub struct SampleRateConverter {
        input_rate: u32,
        output_rate: u32,
        last_sample_left: i16,
        last_sample_right: i16,
    }

    impl SampleRateConverter {
        pub fn new(input_rate: u32, output_rate: u32) -> Self {
            Self {
                input_rate,
                output_rate,
                last_sample_left: 0,
                last_sample_right: 0,
            }
        }

        pub fn process(&mut self, input: &[i16]) -> Vec<i16> {
            if self.input_rate == self.output_rate {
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
                self.input_rate = rate;
                self.reset();
            }
        }

        pub fn reset(&mut self) {
            self.last_sample_left = 0;
            self.last_sample_right = 0;
        }
    }
}

// UDP Audio Packet Header
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct AudioPacketHeader {
    magic: u32,          // 0x41554449 ("AUDI")
    sequence: u32,
    timestamp: u64,
    samples_count: u16,
    sample_rate: u16,
    channels: u8,
    bit_depth: u8,
    flags: u16,
    hmac: [u8; 32],
}

struct DisplayStatus {
    packets_sent: u32,
    sample_rate: u32,
    bytes_per_sec: u32,
    errors: u32,
    wifi_connected: bool,
}

fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 SPDIF WiFi Sender v3.0 - Uncompressed");
    info!("WiFi UDP Audio Streaming");

    let peripherals = Peripherals::take()?;
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // OLED Display
    info!("Initializing OLED...");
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
    Text::new("WiFi Sender v3", Point::new(10, 10), text_style)
        .draw(&mut display)?;
    Text::new("Uncompressed PCM", Point::new(5, 25), text_style)
        .draw(&mut display)?;
    Text::new("Connecting WiFi..", Point::new(5, 40), text_style)
        .draw(&mut display)?;
    display.flush()?;

    // WiFi Connection
    info!("Connecting to WiFi: {}", WIFI_SSID);
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, sys_loop.clone(), Some(nvs))?,
        sys_loop,
    )?;

    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: WIFI_SSID.try_into().unwrap(),
        password: WIFI_PASS.try_into().unwrap(),
        ..Default::default()
    }))?;

    wifi.start()?;
    wifi.connect()?;
    wifi.wait_netif_up()?;

    let ip_info = wifi.wifi().sta_netif().get_ip_info()?;
    info!("WiFi connected! IP: {}", ip_info.ip);

    // Display WiFi Info
    display.clear(BinaryColor::Off)?;
    Text::new("WiFi Connected!", Point::new(10, 10), text_style)
        .draw(&mut display)?;
    
    let mut buf = heapless::String::<64>::new();
    use core::fmt::Write;
    write!(&mut buf, "IP: {}", ip_info.ip).ok();
    Text::new(&buf, Point::new(5, 25), text_style).draw(&mut display)?;
    
    buf.clear();
    write!(&mut buf, "→ {}", RECEIVER_IP).ok();
    Text::new(&buf, Point::new(5, 40), text_style).draw(&mut display)?;
    display.flush()?;
    
    FreeRtos::delay_ms(3000);

    // UDP Socket
    let dest_addr = format!("{}:{}", RECEIVER_IP, AUDIO_PORT);
    info!("Creating UDP socket to {}", dest_addr);
    
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_nonblocking(false)?;
    socket.connect(&dest_addr)?;
    info!("UDP socket ready");

    // I2S Input (DIR9001)
    let i2s_config = I2sConfig::new()
        .sample_rate(SAMPLE_RATE)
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

    info!("I2S initialized at {} Hz", SAMPLE_RATE);

    // Sample Rate Converter
    let mut src_converter = src::SampleRateConverter::new(SAMPLE_RATE, SAMPLE_RATE);

    let mut sequence_number = 0u32;
    let mut display_status = DisplayStatus {
        packets_sent: 0,
        sample_rate: SAMPLE_RATE,
        bytes_per_sec: 0,
        errors: 0,
        wifi_connected: true,
    };

    let mut last_display_update = std::time::Instant::now();
    let mut bytes_sent_last_sec = 0u32;
    let mut last_bps_update = std::time::Instant::now();
    
    let mut audio_buffer = vec![0i16; BUFFER_SIZE * 2 * 2];

    info!("Starting audio streaming...");

    loop {
        // I2S Read
        match i2s.rx(&mut audio_buffer, 100) {
            Ok(bytes_read) => {
                let samples_read = bytes_read / 4;
                
                if samples_read == 0 {
                    continue;
                }

                // Sample Rate Conversion
                let pcm_data = src_converter.process(&audio_buffer[..samples_read * 2]);

                // Timestamp
                let timestamp = unsafe { esp_idf_sys::esp_timer_get_time() as u64 };

                // Header
                let mut header = AudioPacketHeader {
                    magic: 0x41554449, // "AUDI"
                    sequence: sequence_number,
                    timestamp,
                    samples_count: (pcm_data.len() / 2) as u16,
                    sample_rate: SAMPLE_RATE as u16,
                    channels: 2,
                    bit_depth: 16,
                    flags: 0,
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
                
                // PCM data as bytes
                let pcm_bytes = unsafe {
                    core::slice::from_raw_parts(
                        pcm_data.as_ptr() as *const u8,
                        pcm_data.len() * 2,
                    )
                };
                mac.update(pcm_bytes);
                
                header.hmac.copy_from_slice(mac.finalize().into_bytes().as_slice());

                // Packet assembly
                let header_size = core::mem::size_of::<AudioPacketHeader>();
                let total_size = header_size + pcm_bytes.len();

                if total_size <= UDP_MAX_PACKET {
                    let mut packet = Vec::with_capacity(total_size);
                    
                    unsafe {
                        packet.extend_from_slice(core::slice::from_raw_parts(
                            &header as *const _ as *const u8,
                            header_size,
                        ));
                    }
                    packet.extend_from_slice(pcm_bytes);

                    // UDP Send
                    match socket.send(&packet) {
                        Ok(sent) => {
                            display_status.packets_sent += 1;
                            bytes_sent_last_sec += sent as u32;
                        }
                        Err(e) => {
                            error!("UDP send error: {:?}", e);
                            display_status.errors += 1;
                        }
                    }
                } else {
                    warn!("Packet too large: {} bytes", total_size);
                    display_status.errors += 1;
                }

                sequence_number = sequence_number.wrapping_add(1);

                // Bandwidth calculation
                if last_bps_update.elapsed().as_secs() >= 1 {
                    display_status.bytes_per_sec = bytes_sent_last_sec;
                    bytes_sent_last_sec = 0;
                    last_bps_update = std::time::Instant::now();
                }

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
    Text::new("WiFi TX", Point::new(40, 8), text_style).draw(display)?;

    // Stats
    let mut buf = heapless::String::<64>::new();
    
    write!(&mut buf, "Pkts: {}", status.packets_sent).ok();
    Text::new(&buf, Point::new(0, 22), text_style).draw(display)?;
    
    buf.clear();
    let kbps = (status.bytes_per_sec * 8) / 1000;
    write!(&mut buf, "Rate: {} kbps", kbps).ok();
    Text::new(&buf, Point::new(0, 34), text_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "SR: {}Hz", status.sample_rate).ok();
    Text::new(&buf, Point::new(0, 46), text_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Err: {}", status.errors).ok();
    Text::new(&buf, Point::new(0, 58), text_style).draw(display)?;

    // WiFi Status
    if status.wifi_connected {
        Text::new("[WiFi]", Point::new(82, 58), text_style).draw(display)?;
    }

    display.flush()?;
    Ok(())
}
