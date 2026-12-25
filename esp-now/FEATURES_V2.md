# 🚀 SPDIF Audio Streaming v1.0 - Feature Overview

> Ursprünglicher Entwurf. Den tatsächlichen Stand beschreibt die [README](README.md).

## Neue Features in Version 1.0

### 1. ✨ 8-Bit ADPCM 

**Jetzt (v1.0):** 8-Bit ADPCM (2:1 Kompression)

**Vorteile:**
- ✅ **Doppelte Audio-Qualität** (~0.05% THD+N statt ~0.1%)
- ✅ **Höherer SNR** (~90 dB statt ~85 dB)
- ✅ **Weniger Artefakte** bei komplexen Signalen
- ✅ **Immer noch genug Bandbreite** (~706 kbps statt ~353 kbps)

**Technische Details:**
```
4-Bit ADPCM:  353 kbps, 4:1 Kompression
8-Bit ADPCM:  706 kbps, 2:1 Kompression
Unkomprimiert: 1411 kbps

ESP-NOW Bandbreite: ~2 Mbps (sollte reichen)
```

---

### 2. 🔄 Sample Rate Conversion (SRC)

**Problem:** DIR9001 kann 44.1 kHz oder 48 kHz liefern
**Lösung:** Automatische Konvertierung zum Ziel-Sample-Rate

**Features:**
- Linear Interpolation für glatte Übergänge
- Automatische Rate-Erkennung
- Unterstützt alle gängigen Raten: 32k, 44.1k, 48k, 88.2k, 96k
- Minimale CPU-Last

**Beispiel:**
```rust
// Quelle: 48 kHz (DVD)
// Ziel: 44.1 kHz
let mut src = SampleRateConverter::new(48000, 44100);
let converted = src.process(&input_samples);
// Output ist jetzt 44.1 kHz
```

---

### 3. 📊 Adaptive Jitter-Reduktion

**Problem:** WiFi-Latenz variiert → Audio-Dropouts
**Lösung:** Intelligenter Puffer mit dynamischer Größe

**Features:**
- **Adaptive Target-Größe:** Passt sich an Netzwerk-Bedingungen an
- **Underrun-Detection:** Automatische Puffer-Vergrößerung bei Problemen
- **Overrun-Protection:** Verhindert Buffer-Overflow
- **Statistiken:** Zeigt Underruns/Overruns auf Display

**Wie es funktioniert:**
```
Initial Buffer Target: 4096 Samples (~93ms)

Bei 10 Underruns:
  → Target erhöht auf 4352 Samples
  → Mehr Latenz, aber stabiler

Bei stabiler Verbindung:
  → Target bleibt optimal
  → Niedrige Latenz
```

**Visualisierung:**
```
Buffer Level:
[████████████████████      ] 75%
^                         ^
Min (25%)            Max (100%)
         Target (50%)
```

---

### 4. 🔐 Enhanced Security

#### HMAC-SHA256 Authentifizierung
**Vorher:** Nur AES-Verschlüsselung
**Jetzt:** AES + HMAC-SHA256

**Implementation:**
```rust
// Header + Daten signieren
let mut mac = HmacSha256::new(secret);
mac.update(header_bytes);
mac.update(audio_data);
let signature = mac.finalize();

// Im Empfänger verifizieren
mac.verify(&received_signature)?;
```

#### Replay-Protection
**Problem:** Angreifer könnte alte Pakete wiederholen
**Lösung:** Timestamp-basierte Validierung

**Funktionsweise:**
```rust
struct Packet {
    timestamp: u64,  // Mikrosekunden seit Boot
    ...
}

// Empfänger prüft:
if packet.timestamp <= last_timestamp {
    // REPLAY DETECTED!
    reject();
}
```

---

### 5. 📺 OLED Status-Display

**Hardware:** SSD1306 128x64 I2C Display
**Update-Rate:** 10 Hz (100ms)

#### Sender Display:
```
╔══════════════════════════╗
║      SPDIF TX            ║
║                          ║
║ Pkts: 12345              ║
║ Rate: 44100Hz            ║
║ SRC: OFF                 ║
║ Err: 3                   ║
║                    [ENC] ║
╚══════════════════════════╝
```

**Anzeigen:**
- Gesendete Pakete
- Sample Rate
- SRC Status (ON/OFF)
- Fehler-Counter
- Verschlüsselung aktiv

#### Empfänger Display:
```
╔══════════════════════════╗
║      SPDIF RX            ║
║                          ║
║ Pkts: 12340              ║
║ Buf: 67%                 ║
║ [████████████░░░░░░]     ║
║ Err: 1                   ║
║ U/R: 2/0           [ENC] ║
╚══════════════════════════╝
```

**Anzeigen:**
- Empfangene Pakete
- Buffer-Füllstand (%)
- Visueller Buffer-Balken
- Fehler-Counter
- Underruns / Replay-Detected
- Verschlüsselung aktiv

---

## Hardware-Anforderungen (Neu)

### Zusätzlich zu v1.0:

| Komponente | Preis | Verwendung |
|------------|-------|------------|
| 2× SSD1306 OLED | ~5€/Stk | Status-Anzeige |
| Jumperkabel I2C | vorhanden | Display-Verbindung |

### Verkabelung OLED:

**Sender & Empfänger (identisch):**
```
SSD1306         ESP32
─────────────────────
VCC      →      3.3V
GND      →      GND
SDA      →      GPIO21 (I2C0_SDA)
SCL      →      GPIO18 (I2C0_SCL)
```

---

## Konfiguration

### Sample Rate ändern:
```rust
// In beiden Programmen:
const TARGET_SAMPLE_RATE: u32 = 48000; // Oder 44100
```

### Buffer-Größe anpassen:
```rust
// Sender:
const BUFFER_SIZE: usize = 512; // Kleiner = weniger Latenz

// Empfänger:
const JITTER_BUFFER_SIZE: usize = 8192; // Größer = stabiler
```

### HMAC Secret ändern (WICHTIG!):
```rust
// In BEIDEN Programmen GLEICH:
const HMAC_SECRET: &[u8] = b"IhrEigenesGeheimes32BytesKey!!!!";
//                            ^--- GENAU 32 Zeichen!
```

⚠️ **SECURITY:** Ändern Sie HMAC_SECRET!

---

## Neue Debugging-Möglichkeiten

### OLED Live-Status
- Keine Serial-Verbindung nötig
- Echtzeit-Monitoring
- Fehler sofort sichtbar

### Statistiken:
```rust
// Im Code verfügbar:
display_status.packets_sent      // Gesendete Pakete
display_status.buffer_fill       // Buffer %
display_status.underruns         // Underrun-Events
display_status.replay_detected   // Replay-Angriffe
```

---

### Was ändert sich:
1. ✅ Code-kompatibel (nur neu kompilieren)
2. ✅ OLED Display hinzufügen
3. ⚠️ HMAC Secret setzen
4. ✅ Fertig!

### Optionale Optimierungen:
- Sample Rate prüfen (DIR9001 Lock-Status)
- Buffer-Größen für Ihre Umgebung anpassen
- HMAC Secret generieren: `openssl rand -hex 32`

---

## FAQ

**Q: Warum nicht gleich Opus Codec?**
A: Opus braucht mehr CPU und Library-Support. 8-bit ADPCM ist ein guter Kompromiss.

**Q: Kann ich 24-bit Audio übertragen?**
A: Theoretisch ja, aber ADPCM ist für 16-bit optimiert. Für 24-bit besser unkomprimiert.

**Q: Funktioniert es mit 96 kHz?**
A: Ja, aber Bandbreite verdoppelt sich. SRC konvertiert automatisch.

**Q: Brauche ich wirklich ein OLED?**
A: Nein, aber es hilft enorm beim Debugging und sieht cool aus! 😎

---

**Happy Streaming! 🎵**
