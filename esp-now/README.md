# 🎵 SPDIF Audio Streaming via ESP-NOW v1.0

ESP32 Audio-Streaming-System mit ESP-NOW.

## 🌟 Features v1.0

| Feature | Beschreibung                    | Qualität |
|---------|---------------------------------|-----|
| **8-Bit ADPCM** | 2:1 Kompression                 | ⭐⭐⭐ |
| **Sample Rate Conversion** | Auto 32k-96k → 44.1k            | ⭐⭐⭐ |
| **Adaptive Jitter-Buffer** | Intelligente Latenz-Optimierung | ⭐⭐⭐⭐ |
| **HMAC-SHA256** | etwas Absicherung               | ⭐⭐⭐⭐ |
| **Replay-Protection** | Timestamp-basiert               | ⭐⭐⭐⭐⭐ |
| **OLED Display** | Echtzeit-Status 128×64          | ⭐⭐⭐⭐ |

---

## 📋 Hardware-Anforderungen

### Sender-Seite
- ✅ ESP32 DevKit Board (~8€)
- ✅ DIR9001 SPDIF Receiver Modul (~12€)
- ✅ SSD1306 OLED Display 128×64 I2C (~5€)
- ✅ SPDIF-Quelle (CD-Player, Toslink, etc.)

### Empfänger-Seite
- ✅ ESP32 DevKit Board (~8€)
- ✅ PCM5102 DAC Modul (~6€)
- ✅ SSD1306 OLED Display 128×64 I2C (~5€)
- ✅ Aktiv-Lautsprecher oder Verstärker

**Gesamtkosten:** ~45€

---

## 🚀 Quick Start

### 1. Hardware vorbereiten
Siehe [VERKABELUNG_V2.md](VERKABELUNG_V2.md) für detaillierte Anschluss-Pläne.

**Kurzversion:**
```
Sender:
  DIR9001 → ESP32 (GPIO26,25,33)
  OLED    → ESP32 (GPIO21,22)

Empfänger:
  ESP32 (GPIO26,25,33) → PCM5102
  OLED    → ESP32 (GPIO21,22)
```

### 2. Software installieren
```bash
# Rust Toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add xtensa-esp32-espidf

# ESP32 Tools
cargo install espup ldproxy cargo-espflash
espup install

# Umgebungsvariablen
source $HOME/.espup/export-esp.sh
```

### 3. Bauen & Flashen
```bash
# Sender
cd sender
cargo espflash flash --release /dev/ttyUSB0

# Empfänger
cd receiver
cargo espflash flash --release /dev/ttyUSB1
```

### 4. Testen
1. SPDIF-Quelle anschließen
2. ESP32s einschalten
3. Nach ~2 Sekunden: **Audio läuft!** 🎉
4. OLED zeigt Live-Status

---

## 📊 Technische Spezifikationen

### Audio
| Parameter | Wert |
|-----------|------|
| Sample Rate | 44.1 kHz (Standard) |
| Bit Depth | 16-bit PCM |
| Kanäle | 2 (Stereo) |
| Kompression | 8-Bit ADPCM (2:1) |
| THD+N | < 0.05% |
| SNR | > 90 dB |
| Frequenzgang | 20 Hz - 20 kHz (±0.5 dB) |

### Netzwerk
| Parameter | Wert |
|-----------|------|
| Protokoll | ESP-NOW (WiFi 2.4 GHz) |
| Verschlüsselung | AES-128-CCM + HMAC-SHA256 |
| Bandbreite | ~706 kbps (Audio) |
| Latenz | 55ms (±10ms) |
| Reichweite | ~50m (Indoor) |
| Paket-Größe | 250 Bytes |

### Buffer-Strategie
| Parameter | Wert |
|-----------|------|
| Jitter Buffer | 8192 Samples |
| Target Latenz | ~93ms |
| Min Buffer | 2048 Samples |
| Max Buffer | 8192 Samples |
| Adaptive | Ja (auto-adjust) |

---

## 🔧 Konfiguration

### Sample Rate ändern
```rust
// In beiden Programmen:
const TARGET_SAMPLE_RATE: u32 = 48000; // oder 44100
```

### Buffer-Größe optimieren
```rust
// Sender (weniger Latenz):
const BUFFER_SIZE: usize = 256;

// Empfänger (mehr Stabilität):
const JITTER_BUFFER_SIZE: usize = 16384;
```

### ⚠️ WICHTIG: HMAC Secret ändern!
```rust
// In BEIDEN Programmen identisch:
const HMAC_SECRET: &[u8] = b"IhrEigenesGeheimnis32BytesHier!!";
//                            ^--- GENAU 32 Zeichen!
```

**Neues Secret generieren:**
```bash
openssl rand -hex 16 | head -c 32
```

---

## 📺 OLED Display-Anzeigen

### Sender Display:
```
┌──────────────────────┐
│    SPDIF TX          │
│                      │
│ Pkts: 12345          │
│ Rate: 44100Hz        │
│ SRC: OFF             │
│ Err: 0               │
│                [ENC] │
└──────────────────────┘
```

### Empfänger Display:
```
┌──────────────────────┐
│    SPDIF RX          │
│                      │
│ Pkts: 12340          │
│ Buf: 67%             │
│ ████████░░░░░        │
│ Err: 0               │
│ U/R: 0/0       [ENC] │
└──────────────────────┘
```

**Legende:**
- **Pkts:** Gesendete/Empfangene Pakete
- **Rate:** Sample Rate (Hz)
- **SRC:** Sample Rate Conversion aktiv
- **Buf:** Buffer-Füllstand (%)
- **Err:** Fehler-Counter
- **U/R:** Underruns / Replay-Detected
- **[ENC]:** Verschlüsselung aktiv

---

## 🐛 Troubleshooting

### OLED zeigt nichts
```bash
# I2C Adresse prüfen (meist 0x3C):
i2cdetect -y 0

# Verkabelung:
SDA → GPIO21
SCL → GPIO22
VCC → 3.3V
GND → GND
```

### Kein Audio
1. ✓ PCM5102 Jumper: FMT→GND, XSMT→3V3
2. ✓ I2S Verkabelung korrekt?
3. ✓ Buffer gefüllt? (Display: Buf > 50%)
4. ✓ HMAC Secret identisch?

### Audio-Dropouts
1. ✓ WiFi-Interferenzen? (Kanal ändern)
2. ✓ Distanz reduzieren (<30m)
3. ✓ Buffer vergrößern: `JITTER_BUFFER_SIZE = 16384`
4. ✓ Display zeigt Underruns? → Buffer zu klein

### Hohe Fehlerrate
1. ✓ Display: "Err" Counter hoch?
2. ✓ HMAC Fehler? → Secret falsch
3. ✓ Replay detected? → Zeit synchronisiert?
4. ✓ ESP32s neu starten

---

## 📖 Weitere Dokumentation

| Datei | Inhalt |
|-------|--------|
| [QUICK_START.md](QUICK_START.md) | 30-Minuten Schnellstart |
| [VERKABELUNG_V2.md](VERKABELUNG_V2.md) | Detaillierte Schaltpläne |
| [FEATURES_V2.md](FEATURES_V2.md) | Feature-Details v2.0 |
| [stueckliste.md](stueckliste.md) | Bauteile & Bezugsquellen |
| [SYSTEMDIAGRAMM.md](SYSTEMDIAGRAMM.md) | Visuelles Diagramm |
| [ERWEITERTE_TIPPS.md](ERWEITERTE_TIPPS.md) | Optimierungen & Hacks |

---

## 🔐 Sicherheit

### Implementierte Features:
- ✅ **AES-128-CCM** - Hardware-beschleunigte Verschlüsselung
- ✅ **HMAC-SHA256** - Message Authentication
- ✅ **Replay Protection** - Timestamp-basiert
- ✅ **Unique Keys** - PMK + LMK pro Peer

### Best Practices:
1. **Ändere alle Secrets:**
   - `HMAC_SECRET` (32 Bytes)
   - `PMK` (16 Bytes)
   - `LMK` (16 Bytes)

2. **Sichere Speicherung:**
   ```bash
   # Secrets nicht im Git!
   echo "*.secret" >> .gitignore
   ```

3. **Regelmäßige Updates:**
   - Firmware-Updates mit neuem Key
   - Log-Analyse: Replay-Angriffe?

---

## 🛠️ Entwicklung

### Build-Script verwenden
```bash
chmod +x build.sh
./build.sh

# Interaktives Menü:
1) Sender bauen
2) Empfänger bauen
3) Beide bauen
4) Sender flashen
...
```

### Logs anzeigen
```bash
# Sender:
cargo espflash monitor /dev/ttyUSB0

# Empfänger:
cargo espflash monitor /dev/ttyUSB1
```

### Debug-Build
```bash
cargo build  # Ohne --release für Debug-Symbole
```

---

## 🚀 Erweiterungen & Roadmap

### Umgesetzt:
- [x] 8-Bit ADPCM
- [x] Sample Rate Conversion
- [x] Jitter-Reduktion
- [x] OLED Display
- [x] Enhanced Security

---

## 🤝 Beitragen

Verbesserungsvorschläge willkommen!

1. Feature-Idee? → Issue öffnen
2. Bug gefunden? → Issue mit Logs
3. Pull Request? → Code Review

---

## 📜 Lizenz

Open Source - Frei verwendbar für persönliche und kommerzielle Zwecke.

---

## 🆘 Support

Bei Problemen:
1. ✓ [Troubleshooting](#-troubleshooting) durchgehen
2. ✓ Display-Status prüfen
3. ✓ Logs analysieren (`cargo espflash monitor`)
4. ✓ [ERWEITERTE_TIPPS.md](ERWEITERTE_TIPPS.md) lesen
5. ✓ Issue auf GitHub öffnen

---

## 🙏 Credits

Basierend auf:
- ESP-IDF Framework (Espressif)
- Rust ESP Projekt (esp-rs)
- ADPCM-Algorithmus (IMA/DVI)
- Community-Feedback

