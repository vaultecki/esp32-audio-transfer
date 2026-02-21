# Erweiterte Tipps & Optimierungen

## 🎯 SPDIF vs. Analog Ausgabe

### WICHTIG: PCM5102 Problem
Der **PCM5102 ist KEIN SPDIF-Transmitter**, sondern ein DAC!

```
PCM5102:  I2S → Analog (RCA/Klinke)  ✓ Funktioniert
WM8804:   I2S → SPDIF (optisch/koax) ✓ Für Ihr Ziel
```

### Lösungen für SPDIF-Ausgabe:

#### Option 1: WM8804 (empfohlen, aber komplex)
- ✅ Echter SPDIF-Transmitter
- ✅ Optisch + Koax Ausgabe
- ❌ Schwer zu löten (GQFN-32 Package)
- ❌ Schwer zu beschaffen

**Alternative:** WM8804-Breakout-Board suchen auf:
- eBay (z.B. "WM8804 module")
- AliExpress
- DIY Audio Foren

#### Option 2: CS8406 (einfacher!)
```
Vorteile:
- DIP-28 Package (durch Loch lötbar!)
- Leicht erhältlich (Mouser, Farnell)
- Einfache Schaltung

Pinout CS8406:
Pin 1-3:   I2S Input (MCLK, BCK, LRCK, DIN)
Pin 18-20: SPDIF Output (Optisch via Treiber)
Pin 21:    Koax direkt
```

#### Option 3: ESP32 direkt (experimentell)
ESP32 kann I2S im S/PDIF-Modus nutzen, ABER:
- Braucht genaues Timing
- Nicht alle Empfänger akzeptieren es
- Zusätzlicher Treiber-Schaltkreis nötig

**Beispiel-Code (ungetestet):**
```rust
use esp_idf_hal::i2s::config::PdmConfig;

let pdm_config = PdmConfig::new()
    .sample_rate(44100 * 128); // SPDIF = 128 × fs

// GPIO als SPDIF-Ausgang via I2S PDM
```

## 🔧 Hardware-Modifikationen

### DIR9001 Master Clock
Für bessere Audio-Qualität: MCLK aktivieren

```rust
// MCLK auf GPIO0 ausgeben (optional)
Some(gpio::PinDriver::input(peripherals.pins.gpio0)?)
```

DIR9001 Jumper:
- Wenn Modul MCLK-Jumper hat: auf "External" setzen

### Stromversorgung optimieren

**Problem:** ESP32 + DIR9001 brauchen saubere 3.3V

```
USB 5V → AMS1117-3.3 → [470µF] → 3.3V
                        ↓
                      [100nF] (pro IC)
```

**Besser:** Separater LDO pro Modul
- DIR9001: Eigener AMS1117
- ESP32: Eigener AMS1117
- Gemeinsame Masse!

### Entstörung

```
DIR9001 Digital GND ──┬── ESP32 GND
                      │
Toslink GND ──────────┴── Gehäuse GND

Ferrite Beads:
- Auf I2S Leitungen (BCK, WS, DATA)
- Auf Stromversorgung
```

## 📡 ESP-NOW Optimierung

### Reichweite erhöhen

1. **WiFi-Kanal wählen**
```rust
// Kanal mit wenig Interferenz finden:
// Linux: sudo iwlist wlan0 scan | grep Channel
// Windows: netsh wlan show networks mode=bssid

wifi.set_configuration(&Configuration::Client(
    ClientConfiguration {
        channel: Some(1), // 1, 6 oder 11 (USA/EU)
        // ...
    }
))?;
```

2. **TX-Power erhöhen**
```rust
use esp_idf_sys::{esp_wifi_set_max_tx_power, ESP_OK};

unsafe {
    esp_wifi_set_max_tx_power(80); // 20 dBm (Maximum)
}
```

3. **Antennen-Placement**
- ESP32s im 90° Winkel zueinander
- Keine Metall-Abschirmung um Antenne
- Höher platzieren (weniger Reflexionen)

### Latenz reduzieren

**Buffer-Tuning:**
```rust
// Sender: Kleinere Pakete = weniger Latenz
const BUFFER_SIZE: usize = 256; // Statt 512

// Empfänger: Kleinerer Puffer = weniger Latenz
const RING_BUFFER_SIZE: usize = 2048; // Statt 4096
const MIN_BUFFER_SIZE: usize = 512;   // Statt 2048
```

⚠️ **Trade-off:** Kleinere Buffer → höhere CPU-Last, mehr Dropouts

### Paket-Priorität
```rust
// ESP-NOW in High-Priority Task
use esp_idf_sys::xTaskCreatePinnedToCore;

unsafe {
    xTaskCreatePinnedToCore(
        Some(espnow_task),
        b"espnow\0".as_ptr() as *const i8,
        4096,
        std::ptr::null_mut(),
        20, // High priority
        std::ptr::null_mut(),
        1, // Core 1
    );
}
```

## 🎚️ Audio-Qualität verbessern

### ADPCM-Alternativen

**Problem:** ADPCM = 4:1 Kompression, Qualitätsverlust

**Lösungen:**

1. **G.722 (besser für Audio)**
```rust
// Benötigt: g722 crate
// 64 kbps bei 16 kHz (weniger Kompression)
```

2. **Opus Codec (beste Qualität)**
```rust
// Benötigt: opus crate + libopus
// Variable Bitrate, niedriger Latenz
// Komplex zu implementieren auf ESP32
```

3. **ADPCM mit höherer Bitrate**
```rust
// 8-Bit ADPCM statt 4-Bit
// = 2:1 Kompression
// Bessere Qualität, mehr Bandbreite
```

### Sample Rate Conversion
Falls Quelle 48kHz, Senke 44.1kHz:

```rust
// SRC (Sample Rate Converter) implementieren
// Oder: Beide auf 48kHz setzen
const SAMPLE_RATE: u32 = 48000;
```

### Jitter-Reduktion

**PLL auf Empfänger-Seite:**
```rust
// DMA Buffer als FIFO
// Konstante Auslesegeschwindigkeit
const I2S_DMA_BUFFER: usize = 1024;

i2s_config
    .dma_buffer_count(8)
    .dma_frame_num(I2S_DMA_BUFFER);
```

## 🐛 Debugging Tools

### Oszilloskop-Messungen

**Was messen:**
1. I2S BCK: Soll 1.4 MHz sein (44.1kHz × 32)
2. I2S WS: Soll 44.1 kHz sein
3. I2S DATA: Synchron zu BCK

**Timing-Check:**
```
BCK High-Zeit: ~350ns
WS Periode: ~22.7µs (44.1kHz)
```

### Logic Analyzer
Empfehlung: Saleae Logic oder China-Klone

**I2S Protokoll decodieren:**
- BCK → Clock
- WS → Left/Right
- DATA → Audiodaten

### Spektrum-Analyse
```bash
# Linux: sox + gnuplot
arecord -f cd | sox -t raw -r 44100 -c 2 -b 16 -e signed - -n spectrogram -o spec.png
```

## 🔬 Test-Signale

### Sinus-Generator (Sender-Test)
```rust
// Statt I2S-Input: Sinus generieren
let mut phase = 0.0f32;
let freq = 1000.0; // 1 kHz

for i in 0..BUFFER_SIZE {
    let sample = (phase.sin() * 32767.0) as i16;
    audio_buffer[i * 2] = sample;     // Left
    audio_buffer[i * 2 + 1] = sample; // Right
    
    phase += 2.0 * PI * freq / SAMPLE_RATE as f32;
    if phase > 2.0 * PI {
        phase -= 2.0 * PI;
    }
}
```

### Pink Noise (Qualitätstest)
```rust
// Für Audio-Qualität-Tests
// Verwendet Random Number Generator
use esp_idf_sys::esp_random;

let noise = unsafe { esp_random() } as i16;
```

## 📊 Performance-Metriken

### Monitoring hinzufügen

```rust
use std::time::Instant;

static mut PACKETS_SENT: u32 = 0;
static mut LAST_REPORT: Option<Instant> = None;

// Im Loop:
unsafe {
    PACKETS_SENT += 1;
    
    if let Some(last) = LAST_REPORT {
        if last.elapsed().as_secs() >= 1 {
            info!("Packets/sec: {}", PACKETS_SENT);
            PACKETS_SENT = 0;
            LAST_REPORT = Some(Instant::now());
        }
    } else {
        LAST_REPORT = Some(Instant::now());
    }
}
```

### CPU-Last messen
```rust
use esp_idf_sys::uxTaskGetSystemState;

// Task-Statistiken abfragen
```

## 🔐 Security Hardening

### Bessere Verschlüsselung

**Aktuell:** Statische Keys
**Besser:** Key Exchange

```rust
// ECDH Key Exchange
use esp_idf_sys::mbedtls_ecdh_context;

// 1. Sender generiert Key-Pair
// 2. Public Key via ESP-NOW senden
// 3. Empfänger berechnet Shared Secret
// 4. Shared Secret als ESP-NOW Key
```

### Replay-Schutz
```rust
// Timestamp in Pakete einbauen
struct AudioPacketHeader {
    sequence: u32,
    timestamp: u64, // Mikrosekunden seit Boot
    // ...
}

// Empfänger: Alte Pakete verwerfen
if packet.timestamp < last_timestamp {
    warn!("Replay detected!");
    return;
}
```

## 🌐 Multi-Room Audio

### Mehrere Empfänger
```rust
// Im Sender: Mehrere Peers
const RECEIVERS: [[u8; 6]; 3] = [
    [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01],
    [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x02],
    [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x03],
];

for addr in RECEIVERS {
    espnow.send(addr, &packet)?;
}
```

**Problem:** Synchronisation!
**Lösung:** NTP oder GPS für Timing

## 📦 Alternativen & Vergleich

| Methode | Latenz | Qualität | Reichweite | Komplexität |
|---------|--------|----------|------------|-------------|
| ESP-NOW | ~10ms | Gut | ~50m | Mittel |
| ESP-NOW + Opus | ~20ms | Sehr gut | ~50m | Hoch |
| Bluetooth A2P | ~100ms | Gut | ~10m | Niedrig |
| WiFi UDP | ~5ms | Perfekt | ~100m | Mittel |
| Kabel I2S | 0ms | Perfekt | ~1m | Sehr niedrig |

## 🎓 Weiterführende Projekte

1. **Web-Interface:** Steuerung über Browser
2. **Display:** OLED für Status-Anzeige
3. **Battery:** LiPo-Betrieb mit Ladeschaltung
4. **Gehäuse:** 3D-Druck oder Alu-Case
5. **DSP:** Equalizer, Loudness
6. **AirPlay:** Apple-Kompatibilität
7. **Spotify Connect:** Integration

## 📚 Ressourcen

### Hardware-Datenblätter
- [DIR9001](https://www.ti.com/lit/ds/symlink/dir9001.pdf)
- [PCM5102](https://www.ti.com/lit/ds/symlink/pcm5102.pdf)
- [WM8804](https://statics.cirrus.com/pubs/proDatasheet/WM8804_v4.3.pdf)
- [CS8406](https://www.cirrus.com/products/cs8406/)
- [ESP32 Tech Ref](https://www.espressif.com/sites/default/files/documentation/esp32_technical_reference_manual_en.pdf)

### Software
- [ESP-IDF I2S](https://docs.espressif.com/projects/esp-idf/en/latest/esp32/api-reference/peripherals/i2s.html)
- [ESP-NOW Guide](https://docs.espressif.com/projects/esp-idf/en/latest/esp32/api-reference/network/esp_now.html)
- [Rust ESP Book](https://esp-rs.github.io/book/)

### Foren & Communities
- [ESP32 Forum](https://www.esp32.com/)
- [r/embedded](https://reddit.com/r/embedded)
- [r/rust](https://reddit.com/r/rust)
- [DIYAudio.com](https://www.diyaudio.com/)

---

**Happy Hacking! 🎧**
