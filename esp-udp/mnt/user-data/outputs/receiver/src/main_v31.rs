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
    mdns::EspMdns,
    nvs::EspDefaultNvsPartition,
    sntp::{EspSntp, SntpConf},
    wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi},
};
use esp_idf_sys as _;
use log::*;
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;

// Display
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, ascii::FONT_5X8, MonoTextStyle},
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

const WIFI_SSID: &str = "IhrWiFiName";
const WIFI_PASS: &str = "IhrWiFiPasswort";

// Multi-Room Multicast
const MULTICAST_ADDR: &str = "239.1.1.1";
const AUDIO_PORT: u16 = 5000;

// mDNS Service
const MDNS_SERVICE_TYPE: &str = "_spdif-audio";
const MDNS_PROTOCOL: &str = "_udp";
const MDNS_INSTANCE_NAME: &str = "SPDIF-Receiver"; // Wird mit hostname ergänzt

const SAMPLE_RATE: u32 = 44100;
const JITTER_BUFFER_SIZE: usize = 8192;

// Security Secret (MUSS GLEICH WIE SENDER SEIN!)
const HMAC_SECRET: &[u8] = b"IhrGeheimesSecret32BytesHier!!!";

// NTP Server
const NTP_SERVER: &str = "pool.ntp.org";

// Room Settings (optional)
const ROOM_ID: u32 = 0; // 0 = alle Räume, sonst spezifisch

// =======================================================

// Jitter Buffer mit Sync
struct SyncJitterBuffer {
    buffer: HashMap<u32, Vec<i16>>, // sequence -> samples
    played_sequence: u32,
    target_latency_ms: u64,
    underrun_count: u32,
    overrun_count: u32,
    ntp_synced: bool,
}

impl SyncJitterBuffer {
    fn new(target_latency_ms: u64) -> Self {
        Self {
            buffer: HashMap::new(),
            played_sequence: 0,
            target_latency_ms,
            underrun_count: 0,
            overrun_count: 0,
            ntp_synced: false,
        }
    }

    fn add_packet(&mut self, sequence: u32, ntp_timestamp: u64, samples: Vec<i16>) {
        // Store packet
        if self.buffer.len() >= 100 {
            // Buffer overflow protection
            self.overrun_count += 1;
            // Remove oldest
            if let Some(&min_seq) = self.buffer.keys().min() {
                self.buffer.remove(&min_seq);
            }
        }
        
        self.buffer.insert(sequence, samples);
    }

    fn get_next_chunk(&mut self) -> Option<Vec<i16>> {
        // Try to get next sequence
        if let Some(samples) = self.buffer.remove(&self.played_sequence) {
            self.played_sequence = self.played_sequence.wrapping_add(1);
            Some(samples)
        } else {
            self.underrun_count += 1;
            
            // Try to find nearest sequence
            let mut keys: Vec<u32> = self.buffer.keys().copied().collect();
            keys.sort();
            
            if let Some(&next_seq) = keys.first() {
                warn!("Sequence jump: {} -> {}", self.played_sequence, next_seq);
                self.played_sequence = next_seq;
                self.buffer.remove(&next_seq)
            } else {
                None
            }
        }
    }

    fn len(&self) -> usize {
        self.buffer.len()
    }

    fn is_ready(&self) -> bool {
        self.buffer.len() >= 5 // Min 5 packets buffered
    }

    fn stats(&self) -> (u32, u32) {
        (self.underrun_count, self.overrun_count)
    }
}

// Audio Packet Header
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct AudioPacketHeader {
    magic: u32,
    sequence: u32,
    ntp_timestamp: u64,
    samples_count: u16,
    sample_rate: u16,
    channels: u8,
    bit_depth: u8,
    flags: u16,
    room_id: u32,
    hmac: [u8; 32],
}

struct DisplayStatus {
    packets_received: u32,
    sample_rate: u32,
    buffer_packets: usize,
    bytes_per_sec: u32,
    errors: u32,
    underruns: u32,
    replay_detected: u32,
    ntp_synced: bool,
    sender_found: bool,
}

fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 SPDIF WiFi Receiver v3.1 - Multi-Room + mDNS");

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
    let small_style = MonoTextStyle::new(&FONT_5X8, BinaryColor::On);
    
    Text::new("Multi-Room RX", Point::new(10, 10), text_style)
        .draw(&mut display)?;
    Text::new("v3.1 mDNS", Point::new(20, 25), small_style)
        .draw(&mut display)?;
    Text::new("Connecting...", Point::new(15, 40), text_style)
        .draw(&mut display)?;
    display.flush()?;

    // WiFi Connection
    info!("Connecting to WiFi: {}", WIFI_SSID);
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, sys_loop.clone(), Some(nvs.clone()))?,
        sys_loop.clone(),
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

    // Get MAC address for unique hostname
    let mac = wifi.wifi().sta_netif().get_mac()?;
    let hostname = format!("spdif-rx-{:02x}{:02x}", mac[4], mac[5]);

    // NTP Sync
    info!("Starting NTP sync...");
    let ntp = EspSntp::new(&SntpConf {
        servers: [NTP_SERVER, "", ""],
        operating_mode: esp_idf_svc::sntp::OperatingMode::Poll,
        sync_mode: esp_idf_svc::sntp::SyncMode::Immediate,
    })?;

    let mut ntp_synced = false;
    for _ in 0..20 {
        if ntp.get_sync_status() == esp_idf_svc::sntp::SyncStatus::Completed {
            ntp_synced = true;
            info!("NTP synchronized!");
            break;
        }
        FreeRtos::delay_ms(500);
    }

    if !ntp_synced {
        warn!("NTP sync timeout - multi-room sync will be imprecise");
    }

    // mDNS Service Registration
    info!("Starting mDNS as '{}'...", hostname);
    let mut mdns = EspMdns::take()?;
    mdns.set_hostname(&hostname)?;
    mdns.set_instance_name(&hostname)?;
    
    mdns.add_service(
        Some(&hostname),
        MDNS_SERVICE_TYPE,
        MDNS_PROTOCOL,
        AUDIO_PORT,
        &[
            ("version", "3.1"),
            ("codec", "pcm16"),
            ("rate", "44100"),
            ("room", &ROOM_ID.to_string()),
        ],
    )?;
    
    info!("mDNS service registered: {}.local", hostname);

    // Display info
    display.clear(BinaryColor::Off)?;
    Text::new("WiFi OK", Point::new(30, 10), text_style)
        .draw(&mut display)?;
    
    let mut buf = heapless::String::<64>::new();
    use core::fmt::Write;
    write!(&mut buf, "{}", ip_info.ip).ok();
    Text::new(&buf, Point::new(5, 25), small_style).draw(&mut display)?;
    
    if ntp_synced {
        Text::new("NTP: Synced", Point::new(15, 35), small_style).draw(&mut display)?;
    }
    
    Text::new("Listening...", Point::new(15, 50), text_style).draw(&mut display)?;
    display.flush()?;

    // Shared Sync Buffer
    let audio_buffer = Arc::new(Mutex::new(SyncJitterBuffer::new(100)));
    let audio_buffer_clone = audio_buffer.clone();

    // Display Status
    let display_status = Arc::new(Mutex::new(DisplayStatus {
        packets_received: 0,
        sample_rate: SAMPLE_RATE,
        buffer_packets: 0,
        bytes_per_sec: 0,
        errors: 0,
        underruns: 0,
        replay_detected: 0,
        ntp_synced,
        sender_found: false,
    }));
    let display_status_clone = display_status.clone();

    // Replay protection
    let last_timestamp = Arc::new(Mutex::new(0u64));
    let last_timestamp_clone = last_timestamp.clone();

    // UDP Multicast Receiver Thread
    info!("Starting multicast receiver on {}:{}", MULTICAST_ADDR, AUDIO_PORT);
    
    thread::Builder::new()
        .stack_size(8192)
        .spawn(move || {
            let bind_addr = format!("0.0.0.0:{}", AUDIO_PORT);
            let socket = match UdpSocket::bind(&bind_addr) {
                Ok(s) => {
                    info!("UDP bound to {}", bind_addr);
                    s
                }
                Err(e) => {
                    error!("Failed to bind: {:?}", e);
                    return;
                }
            };

            // Join multicast group
            let multicast_addr: Ipv4Addr = MULTICAST_ADDR.parse().unwrap();
            let local_addr: Ipv4Addr = ip_info.ip.to_string().parse().unwrap();
            
            if let Err(e) = socket.join_multicast_v4(&multicast_addr, &local_addr) {
                error!("Failed to join multicast: {:?}", e);
                return;
            }
            
            info!("Joined multicast group {}", MULTICAST_ADDR);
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
                            continue;
                        }

                        // Room filter
                        if ROOM_ID != 0 && header.room_id != ROOM_ID {
                            continue; // Not for this room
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
                            error!("HMAC fail");
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.errors += 1;
                            }
                            continue;
                        }

                        // Replay Protection
                        if header.ntp_timestamp != 0 {
                            let mut last_ts = last_timestamp_clone.lock().unwrap();
                            if header.ntp_timestamp <= *last_ts && *last_ts != 0 {
                                if let Ok(mut status) = display_status_clone.lock() {
                                    status.replay_detected += 1;
                                }
                                continue;
                            }
                            *last_ts = header.ntp_timestamp;
                        }

                        // Convert to samples
                        let sample_count = pcm_data.len() / 2;
                        let samples = unsafe {
                            core::slice::from_raw_parts(
                                pcm_data.as_ptr() as *const i16,
                                sample_count
                            ).to_vec()
                        };

                        // Add to sync buffer
                        if let Ok(mut buffer) = audio_buffer_clone.lock() {
                            buffer.add_packet(
                                header.sequence,
                                header.ntp_timestamp,
                                samples
                            );
                            
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.packets_received += 1;
                                status.buffer_packets = buffer.len();
                                status.sender_found = true;
                            }
                        }

                        // Bandwidth
                        if last_bps_update.elapsed().as_secs() >= 1 {
                            if let Ok(mut status) = display_status_clone.lock() {
                                status.bytes_per_sec = bytes_received_last_sec;
                            }
                            bytes_received_last_sec = 0;
                            last_bps_update = std::time::Instant::now();
                        }
                    }
                    Err(e) => {
                        error!("Recv error: {:?}", e);
                        FreeRtos::delay_ms(10);
                    }
                }
            }
        })?;

    info!("Multicast receiver started");
    FreeRtos::delay_ms(1000);

    // I2S Output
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

    info!("I2S ready");

    // Wait for buffer
    info!("Waiting for packets...");
    loop {
        let buffer = audio_buffer.lock().unwrap();
        if buffer.is_ready() {
            info!("Buffer ready");
            break;
        }
        drop(buffer);
        FreeRtos::delay_ms(100);
    }

    let mut last_display_update = std::time::Instant::now();

    info!("Starting playback...");

    // Playback Loop
    loop {
        let chunk = {
            let mut buffer = audio_buffer.lock().unwrap();
            buffer.get_next_chunk()
        };

        if let Some(samples) = chunk {
            if let Err(e) = i2s.tx(&samples, portMAX_DELAY) {
                error!("I2S error: {:?}", e);
                if let Ok(mut status) = display_status.lock() {
                    status.errors += 1;
                }
            }
        } else {
            warn!("Buffer underrun");
            if let Ok(mut status) = display_status.lock() {
                status.underruns += 1;
            }
            
            let silence = vec![0i16; 512];
            let _ = i2s.tx(&silence, portMAX_DELAY);
            FreeRtos::delay_ms(10);
        }

        // Display
        if last_display_update.elapsed().as_millis() >= 100 {
            if let Ok(status) = display_status.lock() {
                update_display(&mut display, &status, &text_style, &small_style)?;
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
    small_style: &MonoTextStyle<BinaryColor>,
) -> anyhow::Result<()> {
    use core::fmt::Write;
    
    display.clear(BinaryColor::Off)?;

    // Title
    Text::new("Multi-Room RX", Point::new(15, 8), text_style).draw(display)?;

    // Stats
    let mut buf = heapless::String::<64>::new();
    
    write!(&mut buf, "Pkts:{}", status.packets_received).ok();
    Text::new(&buf, Point::new(0, 20), small_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Buf:{}", status.buffer_packets).ok();
    Text::new(&buf, Point::new(70, 20), small_style).draw(display)?;
    
    // Buffer bar (simplified)
    let bar_width = (status.buffer_packets.min(20) * 5) as i32;
    Rectangle::new(Point::new(0, 28), Size::new(bar_width as u32, 3))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(display)?;
    
    buf.clear();
    let kbps = (status.bytes_per_sec * 8) / 1000;
    write!(&mut buf, "{}kbps", kbps).ok();
    Text::new(&buf, Point::new(0, 40), small_style).draw(display)?;

    buf.clear();
    write!(&mut buf, "U/R:{}/{}", status.underruns, status.replay_detected).ok();
    Text::new(&buf, Point::new(0, 52), small_style).draw(display)?;

    // Status
    if status.ntp_synced {
        Text::new("NTP", Point::new(50, 52), small_style).draw(display)?;
    }
    
    if status.sender_found {
        Text::new("TX", Point::new(75, 52), small_style).draw(display)?;
    }
    
    Text::new("mDNS", Point::new(95, 52), small_style).draw(display)?;

    display.flush()?;
    Ok(())
}
