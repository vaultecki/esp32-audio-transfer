use board::{
    dac::{Dac, CHUNK_FRAMES},
    display::{self, Screen},
    radio::Radio,
};
use common::{
    packet::{RECEIVER_MAC, SENDER_MAC},
    playback::PlaybackBuffer,
    stream::{Depacketizer, Rejected},
};
use esp_idf_svc::{
    eventloop::EspSystemEventLoop, hal::peripherals::Peripherals, nvs::EspDefaultNvsPartition,
};
use log::info;
use std::{
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// Angestrebter Pufferstand in Frames, ca. 93 ms Latenz
const BUFFER_TARGET: usize = 4096;

#[derive(Default)]
struct Stats {
    received: AtomicU32,
    lost: AtomicU32,
    /// Falscher HMAC oder falsches Format
    invalid: AtomicU32,
    replayed: AtomicU32,
}

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    info!("SPDIF Empfänger");

    let peripherals = Peripherals::take()?;
    let pins = peripherals.pins;
    let stats = Arc::new(Stats::default());
    let buffer = Arc::new(Mutex::new(PlaybackBuffer::new(BUFFER_TARGET)));

    // OLED: SDA=GPIO21, SCL=GPIO18
    display::spawn(peripherals.i2c0, pins.gpio21, pins.gpio18, {
        let (stats, buffer) = (stats.clone(), buffer.clone());
        move || {
            let (fill, underruns) = {
                let buffer = buffer.lock().unwrap();
                (buffer.fill_percent(), buffer.underruns)
            };
            Screen {
                title: "SPDIF RX",
                lines: [
                    format!("Pkts: {}", stats.received.load(Relaxed)),
                    format!("Buf: {fill}%"),
                    format!("Lost: {}", stats.lost.load(Relaxed)),
                    format!(
                        "U/R/E: {underruns}/{}/{}",
                        stats.replayed.load(Relaxed),
                        stats.invalid.load(Relaxed)
                    ),
                ],
                bar: Some(fill),
            }
        }
    })?;

    let radio = Radio::start(
        peripherals.modem,
        EspSystemEventLoop::take()?,
        EspDefaultNvsPartition::take()?,
        RECEIVER_MAC,
        SENDER_MAC,
    )?;
    // Läuft im WiFi-Task: kurz halten und nicht loggen
    radio.espnow.register_recv_cb({
        let (stats, buffer) = (stats.clone(), buffer.clone());
        let mut depacketizer = Depacketizer::default();
        let mut frames = Vec::new();
        move |_, packet| match depacketizer.receive(packet, &mut frames) {
            Ok(lost) => {
                stats.received.fetch_add(1, Relaxed);
                stats.lost.fetch_add(lost, Relaxed);
                buffer.lock().unwrap().push(&frames);
            }
            Err(Rejected::Invalid) => {
                stats.invalid.fetch_add(1, Relaxed);
            }
            Err(Rejected::Replayed) => {
                stats.replayed.fetch_add(1, Relaxed);
            }
        }
    })?;

    // PCM5102: BCLK=GPIO15, WS=GPIO16, DATA=GPIO17
    let mut dac = Dac::new(peripherals.i2s0, pins.gpio15, pins.gpio16, pins.gpio17)?;
    let mut frames = [[0i16; 2]; CHUNK_FRAMES];
    let mut last_log = Instant::now();
    board::raise_audio_priority();
    info!("Warte auf Sender");

    // Das blockierende I2S-Schreiben gibt den Takt vor.
    loop {
        buffer.lock().unwrap().read(&mut frames);
        dac.write(&frames)?;

        if last_log.elapsed() >= Duration::from_secs(5) {
            last_log = Instant::now();
            let (fill, ppm, underruns, overruns) = {
                let b = buffer.lock().unwrap();
                (
                    b.fill_percent(),
                    b.correction_ppm(),
                    b.underruns,
                    b.overruns,
                )
            };
            info!(
                "empfangen {}, verloren {}, ungültig {}, wiederholt {}, Puffer {fill}%, \
                 Korrektur {ppm} ppm, Unterläufe {underruns}, Überläufe {overruns}",
                stats.received.load(Relaxed),
                stats.lost.load(Relaxed),
                stats.invalid.load(Relaxed),
                stats.replayed.load(Relaxed),
            );
        }
    }
}
