use board::{
    dac::{Dac, CHUNK_FRAMES},
    display::{self, Screen},
    now_us,
    wifi::Wifi,
};
use common::{
    playback::PlaybackBuffer,
    udp::{Receiver, LATENCY_FRAMES, MAX_PACKET, PORT},
};
use esp_idf_svc::{
    eventloop::EspSystemEventLoop, hal::peripherals::Peripherals, nvs::EspDefaultNvsPartition,
};
use log::info;
use std::{
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

struct State {
    receiver: Receiver,
    buffer: PlaybackBuffer,
}

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    info!("UDP Empfänger");

    let peripherals = Peripherals::take()?;
    let pins = peripherals.pins;
    let state = Arc::new(Mutex::new(State {
        receiver: Receiver::default(),
        buffer: PlaybackBuffer::new(LATENCY_FRAMES),
    }));

    // OLED: SDA=GPIO21, SCL=GPIO18
    display::spawn(peripherals.i2c0, pins.gpio21, pins.gpio18, {
        let state = state.clone();
        move || {
            let state = state.lock().unwrap();
            let (rx, buffer) = (&state.receiver, &state.buffer);
            Screen {
                title: "WLAN RX",
                lines: [
                    match rx.sender_addr() {
                        Some(addr) => format!("TX: {}", addr.ip()),
                        None => "Suche Sender".into(),
                    },
                    format!("Buf: {}%", buffer.fill_percent()),
                    format!("Pkts: {} -{}", rx.received, rx.lost),
                    format!(
                        "U/S/E: {}/{}/{}",
                        buffer.underruns, buffer.resyncs, rx.rejected
                    ),
                ],
                bar: Some(buffer.fill_percent()),
            }
        }
    })?;

    let _wifi = Wifi::connect(
        peripherals.modem,
        EspSystemEventLoop::take()?,
        EspDefaultNvsPartition::take()?,
    )?;
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(50)))?;
    std::thread::Builder::new()
        .name("netzwerk".into())
        .stack_size(8192)
        .spawn({
            let state = state.clone();
            move || receive(&socket, &state)
        })?;

    // PCM5102: BCLK=GPIO15, WS=GPIO16, DATA=GPIO17
    let mut dac = Dac::new(peripherals.i2s0, pins.gpio15, pins.gpio16, pins.gpio17)?;
    let mut frames = [[0i16; 2]; CHUNK_FRAMES];
    let mut last_log = Instant::now();
    board::raise_audio_priority();

    loop {
        {
            let mut state = state.lock().unwrap();
            match state.receiver.media_time(now_us()) {
                Some(time) => state.buffer.read_at(&mut frames, time),
                None => frames.fill([0; 2]),
            }
        }
        dac.write(&frames)?;

        if last_log.elapsed() >= Duration::from_secs(5) {
            last_log = Instant::now();
            let line = {
                let state = state.lock().unwrap();
                let (rx, buffer) = (&state.receiver, &state.buffer);
                format!(
                    "Sender {:?}, empfangen {}, verloren {}, abgelehnt {}, Puffer {}%, \
                     Korrektur {} ppm, Unterläufe {}, Neuansätze {}",
                    rx.sender_addr(),
                    rx.received,
                    rx.lost,
                    rx.rejected,
                    buffer.fill_percent(),
                    buffer.correction_ppm(),
                    buffer.underruns,
                    buffer.resyncs
                )
            };
            info!("{line}");
        }
    }
}

/// Meldet sich beim Sender an und nimmt Pakete entgegen.
fn receive(socket: &UdpSocket, state: &Mutex<State>) {
    let broadcast = SocketAddr::from((Ipv4Addr::BROADCAST, PORT));
    // Ein Byte mehr, damit zu lange Pakete auffallen statt abgeschnitten zu passen
    let mut packet = [0; MAX_PACKET + 1];
    loop {
        let join = state.lock().unwrap().receiver.poll(now_us());
        if let Some((join, to)) = join {
            // Ohne WLAN schlägt das fehl, der nächste Versuch kommt von selbst.
            let _ = socket.send_to(&join, to.unwrap_or(broadcast));
        }
        match socket.recv_from(&mut packet) {
            Ok((len, from)) => {
                let now = now_us();
                let State { receiver, buffer } = &mut *state.lock().unwrap();
                receiver.handle(&packet[..len], from, now, buffer);
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}
