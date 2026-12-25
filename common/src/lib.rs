//! Gemeinsamer Code aller Sender und Empfänger. Ohne ESP-Abhängigkeiten,
//! damit die Tests auf dem PC laufen.

pub mod adpcm;
pub mod packet;
pub mod playback;
pub mod secrets;
pub mod stream;
pub mod udp;

pub const SAMPLE_RATE: u32 = 44100;

/// Ein Stereo-Sample: [links, rechts]
pub type Frame = [i16; 2];

/// Füllt eine Lücke mit einer Rampe, damit das Timing stimmt und es nicht knackt.
fn conceal(out: &mut Vec<Frame>, from: Frame, to: Frame, frames: usize) {
    let (from, to, len) = (from.map(i32::from), to.map(i32::from), frames as i32);
    out.extend(
        (1..=len).map(|n| [0, 1].map(|ch| (from[ch] + (to[ch] - from[ch]) * n / len) as i16)),
    );
}
