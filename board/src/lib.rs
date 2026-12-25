//! Hardware-Code, den alle Sender und Empfänger gemeinsam benutzen

pub mod dac;
pub mod display;
pub mod radio;
pub mod source;
pub mod wifi;

/// Hebt den aktuellen Task über Display und Netzwerk-Threads (Priorität 5), aber
/// unter WiFi (23).
pub fn raise_audio_priority() {
    // SAFETY: Null steht für den aufrufenden Task
    unsafe { esp_idf_svc::sys::vTaskPrioritySet(core::ptr::null_mut(), 10) }
}

/// Mikrosekunden seit dem Start
pub fn now_us() -> u64 {
    // SAFETY: hat keine Voraussetzungen
    unsafe { esp_idf_svc::sys::esp_timer_get_time() as u64 }
}
