#[cfg(not(feature = "tone"))]
use board::source::spdif as source;
#[cfg(feature = "tone")]
use board::source::tone as source;

use board::{
    display::{self, Screen},
    now_us,
    wifi::Wifi,
};
use common::udp::{Listeners, Message, Packetizer, PORT};
use esp_idf_svc::{
    eventloop::EspSystemEventLoop, hal::peripherals::Peripherals, nvs::EspDefaultNvsPartition,
    sys::esp_random,
};
use log::{info, warn};
use std::{
    net::{SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
struct Shared {
    listeners: Mutex<Listeners>,
    sent: AtomicU32,
    /// Sendepuffer voll oder WLAN weg
    dropped: AtomicU32,
}

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    info!("UDP Sender, Quelle: {}", source::NAME);

    let peripherals = Peripherals::take()?;
    let pins = peripherals.pins;
    let shared = Arc::new(Shared::default());

    // OLED: SDA=GPIO21, SCL=GPIO18
    display::spawn(peripherals.i2c0, pins.gpio21, pins.gpio18, {
        let shared = shared.clone();
        move || Screen {
            title: "WLAN TX",
            lines: [
                format!("RX: {}", shared.listeners.lock().unwrap().len()),
                format!("Src: {}", source::NAME),
                format!("Pkts: {}", shared.sent.load(Relaxed)),
                format!("Drop: {}", shared.dropped.load(Relaxed)),
            ],
            bar: None,
        }
    })?;

    let _wifi = Wifi::connect(
        peripherals.modem,
        EspSystemEventLoop::take()?,
        EspDefaultNvsPartition::take()?,
    )?;
    // Erst nach dem WLAN-Start liefert der Zufallsgenerator echten Zufall.
    let session = unsafe { (esp_random() as u64) << 32 | esp_random() as u64 };
    let socket = Arc::new(UdpSocket::bind(("0.0.0.0", PORT))?);

    std::thread::Builder::new()
        .name("anmeldung".into())
        .stack_size(8192)
        .spawn({
            let (shared, socket) = (shared.clone(), socket.clone());
            move || answer_joins(&socket, &shared.listeners, session)
        })?;

    // BCLK=GPIO15, WS=GPIO16, DATA=GPIO17
    let mut source = source::Source::new(peripherals.i2s0, pins.gpio15, pins.gpio16, pins.gpio17)?;
    let mut packetizer = Packetizer::new(session);
    let mut block = Vec::new();
    let mut targets: Vec<SocketAddr> = Vec::new();
    let mut last_log = Instant::now();
    board::raise_audio_priority();
    info!("Warte auf Empfänger an Port {PORT}");

    loop {
        block.clear();
        block.extend(source.read()?);
        let now = now_us();
        packetizer.begin_block(block.len(), now);
        for frame in &block {
            let Some(packet) = packetizer.push(*frame) else {
                continue;
            };
            targets.clear();
            {
                let mut listeners = shared.listeners.lock().unwrap();
                listeners.expire(now);
                targets.extend(listeners.addrs());
            }
            for target in &targets {
                match socket.send_to(&packet, target) {
                    Ok(_) => shared.sent.fetch_add(1, Relaxed),
                    Err(_) => shared.dropped.fetch_add(1, Relaxed),
                };
            }
        }
        if last_log.elapsed() >= Duration::from_secs(5) {
            last_log = Instant::now();
            info!(
                "{} Empfänger, gesendet {}, verworfen {}",
                targets.len(),
                shared.sent.load(Relaxed),
                shared.dropped.load(Relaxed)
            );
        }
    }
}

/// Nimmt Anmeldungen an und beantwortet sie mit der eigenen Uhrzeit.
fn answer_joins(socket: &UdpSocket, listeners: &Mutex<Listeners>, session: u64) {
    let mut buffer = [0; 64];
    loop {
        let (len, from) = match socket.recv_from(&mut buffer) {
            Ok(received) => received,
            Err(e) => {
                warn!("Empfang: {e}");
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let now = now_us();
        let Some(Message::Join { sent_at }) = Message::decode(&buffer[..len]) else {
            continue;
        };
        let reply = Message::Welcome {
            sent_at,
            sender_time: now,
            session,
        }
        .encode();
        if listeners.lock().unwrap().join(from, now) {
            let _ = socket.send_to(&reply, from);
        } else {
            warn!("Kein Platz mehr für {from}");
        }
    }
}
