//! UDP-Empfänger für den PC: testet einen Sender ohne Empfänger-Board.
//!
//! cargo +stable run -p common --example listen --target x86_64-unknown-linux-gnu -- \
//!     [Sekunden] [Sender-IP] [Datei.wav]

use common::{
    playback::PlaybackBuffer,
    udp::{Receiver, LATENCY_FRAMES, MAX_PACKET, PORT},
    SAMPLE_RATE,
};
use std::{
    net::{SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().map_or(10, |s| s.parse().expect("Sekunden"));
    let ip = args.next().unwrap_or("255.255.255.255".into());
    let search: SocketAddr = format!("{ip}:{PORT}").parse().expect("Sender-IP");
    let wav = args.next();

    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;
    socket.set_read_timeout(Some(Duration::from_millis(2)))?;
    let start = Instant::now();
    let now = || 1_000_000 + start.elapsed().as_micros() as u64;

    let mut rx = Receiver::default();
    let mut buffer = PlaybackBuffer::new(LATENCY_FRAMES);
    let (mut packet, mut chunk) = ([0; MAX_PACKET + 1], [[0i16; 2]; 128]);
    let (mut played, mut audio, mut last_log) = (0u64, Vec::new(), 0);

    while start.elapsed() < Duration::from_secs(seconds) {
        if let Some((join, to)) = rx.poll(now()) {
            socket.send_to(&join, to.unwrap_or(search))?;
        }
        if let Ok((len, from)) = socket.recv_from(&mut packet) {
            rx.handle(&packet[..len], from, now(), &mut buffer);
        }
        // Wiedergabe im Takt der PC-Uhr
        while played * 1_000_000 / (SAMPLE_RATE as u64) < start.elapsed().as_micros() as u64 {
            let at = 1_000_000 + played * 1_000_000 / SAMPLE_RATE as u64;
            match rx.media_time(at) {
                Some(time) => buffer.read_at(&mut chunk, time),
                None => chunk.fill([0; 2]),
            }
            played += chunk.len() as u64;
            audio.extend_from_slice(chunk.as_flattened());
        }
        if start.elapsed().as_secs() > last_log {
            last_log = start.elapsed().as_secs();
            println!(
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
            );
        }
    }
    if let Some(path) = wav {
        write_wav(&path, &audio)?;
        println!("{path} geschrieben");
    }
    Ok(())
}

fn write_wav(path: &str, samples: &[i16]) -> std::io::Result<()> {
    let len = samples.len() as u32 * 2;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(2u16.to_le_bytes()); // Kanäle
    out.extend(SAMPLE_RATE.to_le_bytes());
    out.extend((SAMPLE_RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(len.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(path, out)
}
