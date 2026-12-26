//! Hardware-Code, den Sender und Empfänger gemeinsam benutzen

pub mod display;
pub mod radio;

/// Hebt den aktuellen Task über das Display (Priorität 5), aber unter WiFi (23).
pub fn raise_audio_priority() {
    // SAFETY: Null steht für den aufrufenden Task
    unsafe { esp_idf_svc::sys::vTaskPrioritySet(core::ptr::null_mut(), 10) }
}
