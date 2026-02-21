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
use std::collections::VecDeque;
use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
use std::thread;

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

// ==================== KONFIGURATION ====================
// ÄNDERN SIE DIESE WERTE FÜR IHR NETZWERK!

const WIFI_SSID: &str = "IhrWiFiName";
const WIFI_PASS: &str = "IhrWiFiPasswort";
const AUDIO_PORT: u16 = 5000;

const SAMPLE_RATE: u32 = 44100;
const JITTER_BUFFER_SIZE: usize = 8192; // Samples

// Security Secret (32 Bytes) - MUSS GLEICH WIE SENDER SEIN!
const HMAC_SECRET: &[u8] = b"IhrGeheimesSecret32BytesHier!!!";

// =======================================================

// Adaptive Jitter Buffer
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

        // Adaptive target
        if self.underrun_count > 10 && self.target_size < self.max_size - 512 {
            self.target_size += 256;
            info!("Buffer target increased to {}", self.target_size);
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

// UDP Audio Packet Header
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct AudioPacketHeader {
    magic: u32,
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
    packets_received: u32,
    sample_rate: u32,
    buffer_fill: f32,
    bytes_per_sec: u32,
    errors: u32,
    underruns: u32,
    replay_detected: u32,
    wifi_connected: bool,
}

fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 SPDIF WiFi Receiver v3.0 - Uncompressed");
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
    Text::new("WiFi Receiver v3", Point::new(5, 10), text_style)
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
    
    Text::new("Listening...", Point::new(20, 40), text_style).draw(&mut display)?;
    display.flush()?;

    // Shared Audio Buffer
    let audio_buffer = Arc::new(Mutex::new(JitterBuffer::new(JITTER_BUFFER_SIZE * 2)));
    let audio_buffer_clone = audio_buffer.clone();

    // Display Status
    let display_status = Arc::new(Mutex::new(DisplayStatus {
        packets_received: 0,
        sample_rate: SAMPLE_RATE,
        buffer_fill: 0.0,
        bytes_per_sec: 0,
        errors: 0,
        underruns: 0,
        replay_detected: 0,
        wifi_connected: true,
    }));
    let display_status_clone = display_status.clone();

    // Replay protection
    let last_timestamp = Arc::new(Mutex::new(0u64));
    let last_timestamp_clone = last_timestamp.clone();

    // UDP Receiver Thread
    info!("Starting UDP receiver on port {}", AUDIO_PORT);
    let bind_addr = format!("0.0.0.0:{}", AUDIO_PORT);
    
    thread::Builder::new()
        .stack_size(8192)
        .spawn(move || {
            let socket = match UdpSocket::bind(&bind_addr) {
                Ok(s) => {
                    info!("UDP socket bound to {}", bind_addr);
                    s
                }
                Err(e) => {
                    error!("Failed to bind UDP socket: {:?}", e);
                    return;
                }
            };

            socket.set_nonblocking(false).ok();

            let mut recv_buffer = vec![0u8; 2048];
            let mut bytes_received_last_sec = 0u32;
            let mut last_bps_update = std::time::Instant::now();

            loop {
                match socket.recv(&mut recv_buffer) {
                    Ok(size) => {
                        bytes_received_last_sec += size as u32;

                        if size < core::mem::size_of::<AudioPacketHeader>() {
                            continue;
                        }

                        // Parse Header
                        let header = unsafe {
                            core::ptr::read_unaligned(
                                recv_buffer.as_ptr() as *const AudioPacketHeader
                            )
                        };

                        // Magic check
                        if header.magic != 0x41554449 {
                            error!("Invalid magic: 0x{:08X}", header.magic);
                            continue;
                        }

                        // HMAC Verification
                        let mut mac = match HmacSha256::new_from_slice(HMAC_SECRET) {
                            Ok(m) => m,
                            Err(_) => continue,
                        };

                        let header_size = core::mem::size_of::<AudioPacketHeader>();
                        unsafe {
                            let header_bytes = core::slice::from_raw_parts(
                                &header as *const _ as *const u8,
                                header_size - 32,
                            );
                            mac.update(header_bytes);
                        }

                        let pcm_data = &recv_buffer[header_size..size];
                        mac.update(pcm_data);

                        if mac.verify_slice(&header.hmac).is_err() {
                            error!("HMAC verification failed!");
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.errors += 1;
                            }
                            continue;
                        }

                        // Replay Protection
                        let mut last_ts = last_timestamp_clone.lock().unwrap();
                        if header.timestamp <= *last_ts && *last_ts != 0 {
                            warn!("Replay attack detected!");
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.replay_detected += 1;
                            }
                            continue;
                        }
                        *last_ts = header.timestamp;

                        // Convert bytes to i16 samples
                        let sample_count = pcm_data.len() / 2;
                        let samples = unsafe {
                            core::slice::from_raw_parts(
                                pcm_data.as_ptr() as *const i16,
                                sample_count
                            )
                        };

                        // Push to Jitter Buffer
                        if let Ok(mut buffer) = audio_buffer_clone.lock() {
                            buffer.push(samples);
                            
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.packets_received += 1;
                                status.buffer_fill = buffer.fill_percentage();
                            }
                        }

                        // Bandwidth calculation
                        if last_bps_update.elapsed().as_secs() >= 1 {
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.bytes_per_sec = bytes_received_last_sec;
                            }
                            bytes_received_last_sec = 0;
                            last_bps_update = std::time::Instant::now();
                        }
                    }
                    Err(e) => {
                        error!("UDP recv error: {:?}", e);
                        FreeRtos::delay_ms(10);
                    }
                }
            }
        })?;

    info!("UDP receiver thread started");
    FreeRtos::delay_ms(1000);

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

    info!("I2S initialized at {} Hz", SAMPLE_RATE);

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
    const CHUNK_SIZE: usize = 512;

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
    Text::new("WiFi RX", Point::new(40, 8), text_style).draw(display)?;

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
    let kbps = (status.bytes_per_sec * 8) / 1000;
    write!(&mut buf, "{} kbps", kbps).ok();
    Text::new(&buf, Point::new(0, 50), text_style).draw(display)?;

    buf.clear();
    write!(&mut buf, "U/R:{}/{}", status.underruns, status.replay_detected).ok();
    Text::new(&buf, Point::new(0, 62), text_style).draw(display)?;

    // WiFi Status
    if status.wifi_connected {
        Text::new("[WiFi]", Point::new(82, 62), text_style).draw(display)?;
    }

    display.flush()?;
    Ok(())
}
