//! Gemeinsamer Code von Sender und Empfänger. Ohne ESP-Abhängigkeiten,
//! damit die Tests auf dem PC laufen.

pub mod adpcm;
pub mod packet;
pub mod playback;
pub mod stream;

pub const SAMPLE_RATE: u32 = 44100;

/// Ein Stereo-Sample: [links, rechts]
pub type Frame = [i16; 2];
