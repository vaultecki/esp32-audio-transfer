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
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

// Display
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, ascii::FONT_5X8, MonoTextStyle},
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

const WIFI_SSID: &str = "IhrWiFiName";
const WIFI_PASS: &str = "IhrWiFiPasswort";

// Multi-Room Multicast Gruppe
const MULTICAST_ADDR: &str = "239.1.1.1";
const AUDIO_PORT: u16 = 5000;

// mDNS Service Name
const MDNS_SERVICE_TYPE: &str = "_spdif-audio";
const MDNS_PROTOCOL: &str = "_udp";
const MDNS_INSTANCE_NAME: &str = "SPDIF-Sender";

const SAMPLE_RATE: u32 = 44100;
const BUFFER_SIZE: usize = 512;
const UDP_MAX_PACKET: usize = 1472;

// Security Secret (32 Bytes)
const HMAC_SECRET: &[u8] = b"IhrGeheimesSecret32BytesHier!!!";

// NTP Server
const NTP_SERVER: &str = "pool.ntp.org";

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

        pub fn reset(&mut self) {
            self.last_sample_left = 0;
            self.last_sample_right = 0;
        }
    }
}

// Audio Packet Header with Sync
#[repr(C, packed)]
#[derive(Copy, Clone)]
struct AudioPacketHeader {
    magic: u32,
    sequence: u32,
    ntp_timestamp: u64,     // NTP timestamp for sync
    samples_count: u16,
    sample_rate: u16,
    channels: u8,
    bit_depth: u8,
    flags: u16,
    room_id: u32,           // For multi-room grouping
    hmac: [u8; 32],
}

struct Receiver {
    ip: IpAddr,
    name: String,
    last_seen: SystemTime,
}

struct DisplayStatus {
    packets_sent: u32,
    sample_rate: u32,
    bytes_per_sec: u32,
    errors: u32,
    receivers_count: usize,
    ntp_synced: bool,
}

fn main() -> anyhow::Result<()> {
    esp_idf_sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    info!("🎵 SPDIF WiFi Sender v3.1 - Multi-Room + mDNS");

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
    
    Text::new("Multi-Room Sender", Point::new(5, 10), text_style)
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

    // NTP Sync
    info!("Starting NTP sync...");
    let ntp = EspSntp::new(&SntpConf {
        servers: [NTP_SERVER, "", ""],
        operating_mode: esp_idf_svc::sntp::OperatingMode::Poll,
        sync_mode: esp_idf_svc::sntp::SyncMode::Immediate,
    })?;

    // Wait for NTP sync (max 10 seconds)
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
        warn!("NTP sync timeout - continuing without sync");
    }

    // mDNS Service Registration
    info!("Starting mDNS...");
    let mut mdns = EspMdns::take()?;
    mdns.set_hostname(MDNS_INSTANCE_NAME)?;
    mdns.set_instance_name(MDNS_INSTANCE_NAME)?;
    
    mdns.add_service(
        Some(MDNS_INSTANCE_NAME),
        MDNS_SERVICE_TYPE,
        MDNS_PROTOCOL,
        AUDIO_PORT,
        &[
            ("version", "3.1"),
            ("codec", "pcm16"),
            ("rate", "44100"),
            ("multicast", MULTICAST_ADDR),
        ],
    )?;
    
    info!("mDNS service registered: {}.{}.local", MDNS_INSTANCE_NAME, MDNS_SERVICE_TYPE);

    // Display WiFi Info
    display.clear(BinaryColor::Off)?;
    Text::new("WiFi Connected", Point::new(10, 10), text_style)
        .draw(&mut display)?;
    
    let mut buf = heapless::String::<64>::new();
    use core::fmt::Write;
    write!(&mut buf, "IP:{}", ip_info.ip).ok();
    Text::new(&buf, Point::new(0, 25), small_style).draw(&mut display)?;
    
    if ntp_synced {
        Text::new("NTP: Synced", Point::new(15, 35), small_style).draw(&mut display)?;
    } else {
        Text::new("NTP: No Sync", Point::new(10, 35), small_style).draw(&mut display)?;
    }
    
    Text::new("Scanning...", Point::new(20, 50), text_style).draw(&mut display)?;
    display.flush()?;
    
    FreeRtos::delay_ms(2000);

    // UDP Socket for Multicast
    info!("Creating multicast UDP socket...");
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_nonblocking(false)?;
    
    // Join multicast group
    let multicast_addr: Ipv4Addr = MULTICAST_ADDR.parse()?;
    let local_addr: Ipv4Addr = ip_info.ip.to_string().parse()?;
    
    use std::net::Ipv4Addr;
    socket.join_multicast_v4(&multicast_addr, &local_addr)?;
    socket.set_multicast_loop_v4(false)?; // Don't receive own packets
    socket.set_multicast_ttl_v4(32)?;
    
    let dest_addr = format!("{}:{}", MULTICAST_ADDR, AUDIO_PORT);
    socket.connect(&dest_addr)?;
    info!("Multicast socket ready: {}", dest_addr);

    // Discovered receivers (via mDNS or manual)
    let receivers = Arc::new(Mutex::new(HashSet::new()));
    let receivers_clone = receivers.clone();

    // mDNS Discovery Thread (optional - for monitoring)
    std::thread::Builder::new()
        .stack_size(4096)
        .spawn(move || {
            loop {
                // In a real implementation, we'd query mDNS for receivers
                // For now, multicast handles discovery automatically
                FreeRtos::delay_ms(10000);
            }
        })?;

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
        receivers_count: 0,
        ntp_synced,
    };

    let mut last_display_update = std::time::Instant::now();
    let mut bytes_sent_last_sec = 0u32;
    let mut last_bps_update = std::time::Instant::now();
    
    let mut audio_buffer = vec![0i16; BUFFER_SIZE * 2 * 2];

    info!("Starting multi-room audio streaming...");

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

                // NTP Timestamp (microseconds since epoch)
                let ntp_timestamp = if ntp_synced {
                    unsafe { esp_idf_sys::esp_timer_get_time() as u64 }
                } else {
                    0
                };

                // Header
                let mut header = AudioPacketHeader {
                    magic: 0x41554449,
                    sequence: sequence_number,
                    ntp_timestamp,
                    samples_count: (pcm_data.len() / 2) as u16,
                    sample_rate: SAMPLE_RATE as u16,
                    channels: 2,
                    bit_depth: 16,
                    flags: 0x0001, // Multi-room flag
                    room_id: 0,    // Room 0 = main room
                    hmac: [0u8; 32],
                };

                // HMAC
                let mut mac = HmacSha256::new_from_slice(HMAC_SECRET)
                    .expect("HMAC");
                
                unsafe {
                    let header_bytes = core::slice::from_raw_parts(
                        &header as *const _ as *const u8,
                        core::mem::size_of::<AudioPacketHeader>() - 32,
                    );
                    mac.update(header_bytes);
                }
                
                let pcm_bytes = unsafe {
                    core::slice::from_raw_parts(
                        pcm_data.as_ptr() as *const u8,
                        pcm_data.len() * 2,
                    )
                };
                mac.update(pcm_bytes);
                
                header.hmac.copy_from_slice(mac.finalize().into_bytes().as_slice());

                // Packet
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

                    // Multicast Send (reaches all receivers)
                    match socket.send(&packet) {
                        Ok(sent) => {
                            display_status.packets_sent += 1;
                            bytes_sent_last_sec += sent as u32;
                        }
                        Err(e) => {
                            error!("Multicast send error: {:?}", e);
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

                // Update receiver count (estimated from multicast group)
                display_status.receivers_count = receivers_clone.lock().unwrap().len();

                // Display Update
                if last_display_update.elapsed().as_millis() >= 100 {
                    update_display(&mut display, &display_status, &text_style, &small_style)?;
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
    small_style: &MonoTextStyle<BinaryColor>,
) -> anyhow::Result<()> {
    use core::fmt::Write;
    
    display.clear(BinaryColor::Off)?;

    // Title
    Text::new("Multi-Room TX", Point::new(15, 8), text_style).draw(display)?;

    // Stats
    let mut buf = heapless::String::<64>::new();
    
    write!(&mut buf, "Pkts:{}", status.packets_sent).ok();
    Text::new(&buf, Point::new(0, 20), small_style).draw(display)?;
    
    buf.clear();
    let kbps = (status.bytes_per_sec * 8) / 1000;
    write!(&mut buf, "{}kbps", kbps).ok();
    Text::new(&buf, Point::new(70, 20), small_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Rooms:{}", status.receivers_count).ok();
    Text::new(&buf, Point::new(0, 32), text_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "{}Hz", status.sample_rate).ok();
    Text::new(&buf, Point::new(70, 32), small_style).draw(display)?;
    
    buf.clear();
    write!(&mut buf, "Err:{}", status.errors).ok();
    Text::new(&buf, Point::new(0, 44), small_style).draw(display)?;

    // Status indicators
    if status.ntp_synced {
        Text::new("NTP", Point::new(50, 44), small_style).draw(display)?;
    }
    
    Text::new("mDNS", Point::new(80, 44), small_style).draw(display)?;
    
    // Bottom bar
    Text::new("MULTICAST", Point::new(25, 58), small_style).draw(display)?;

    display.flush()?;
    Ok(())
}
