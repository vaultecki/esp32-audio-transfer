//! Werte aus secrets.toml, siehe build.rs

pub const WIFI_SSID: &str = env!("SECRET_WIFI_SSID");
pub const WIFI_PASSWORD: &str = env!("SECRET_WIFI_PASSWORD");
pub const AUDIO_KEY: &[u8] = env!("SECRET_AUDIO_KEY").as_bytes();
/// Die Länge von 16 Bytes prüft build.rs
pub const ESPNOW_PMK: &[u8] = env!("SECRET_ESPNOW_PMK").as_bytes();
pub const ESPNOW_LMK: &[u8] = env!("SECRET_ESPNOW_LMK").as_bytes();
