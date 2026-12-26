#[cfg(not(feature = "tone"))]
mod spdif;
#[cfg(not(feature = "tone"))]
mod src;
#[cfg(feature = "tone")]
mod tone;

#[cfg(not(feature = "tone"))]
use spdif as source;
#[cfg(feature = "tone")]
use tone as source;

use board::{
    display::{self, Screen},
    radio::Radio,
};
use common::{
    packet::{RECEIVER_MAC, SENDER_MAC},
    stream::Packetizer,
};
use esp_idf_svc::{
    espnow::SendStatus,
    eventloop::EspSystemEventLoop,
    hal::peripherals::Peripherals,
    nvs::{EspDefaultNvsPartition, EspNvs},
};
use log::info;
use std::{
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        Arc,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
struct Stats {
    /// Vom Empfänger bestätigt
    delivered: AtomicU32,
    /// Trotz Wiederholungen nicht bestätigt
    undelivered: AtomicU32,
    /// Sendepuffer voll
    dropped: AtomicU32,
}

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    info!("SPDIF Sender, Quelle: {}", source::NAME);

    let peripherals = Peripherals::take()?;
    let pins = peripherals.pins;
    let nvs = EspDefaultNvsPartition::take()?;
    let session = next_session(nvs.clone())?;
    let stats = Arc::new(Stats::default());

    // OLED: SDA=GPIO21, SCL=GPIO18
    display::spawn(peripherals.i2c0, pins.gpio21, pins.gpio18, {
        let stats = stats.clone();
        move || Screen {
            title: "SPDIF TX",
            lines: [
                format!("Pkts: {}", stats.delivered.load(Relaxed)),
                format!("Src: {}", source::NAME),
                format!("Lost: {}", stats.undelivered.load(Relaxed)),
                format!("Drop: {}", stats.dropped.load(Relaxed)),
            ],
            bar: None,
        }
    })?;

    let radio = Radio::start(
        peripherals.modem,
        EspSystemEventLoop::take()?,
        nvs,
        SENDER_MAC,
        RECEIVER_MAC,
    )?;
    radio.espnow.register_send_cb({
        let stats = stats.clone();
        move |_, status| {
            match status {
                SendStatus::SUCCESS => &stats.delivered,
                SendStatus::FAIL => &stats.undelivered,
            }
            .fetch_add(1, Relaxed);
        }
    })?;

    // BCLK=GPIO15, WS=GPIO16, DATA=GPIO17
    let mut source = source::Source::new(peripherals.i2s0, pins.gpio15, pins.gpio16, pins.gpio17)?;
    let mut packetizer = Packetizer::new(session);
    let mut last_log = Instant::now();
    board::raise_audio_priority();
    info!("Stream startet, Session {session}");

    loop {
        for frame in source.read()? {
            if let Some(packet) = packetizer.push(frame) {
                if radio.espnow.send(RECEIVER_MAC, packet).is_err() {
                    stats.dropped.fetch_add(1, Relaxed);
                }
            }
        }
        if last_log.elapsed() >= Duration::from_secs(5) {
            last_log = Instant::now();
            info!(
                "zugestellt {}, verloren {}, verworfen {}",
                stats.delivered.load(Relaxed),
                stats.undelivered.load(Relaxed),
                stats.dropped.load(Relaxed)
            );
        }
    }
}

/// Zählt bei jedem Start hoch, damit der Empfänger einen Neustart von
/// wiederholten alten Paketen unterscheiden kann.
fn next_session(partition: EspDefaultNvsPartition) -> anyhow::Result<u32> {
    let nvs = EspNvs::new(partition, "audio", true)?;
    let session = nvs.get_u32("session")?.unwrap_or(0) + 1;
    nvs.set_u32("session", session)?;
    Ok(session)
}
