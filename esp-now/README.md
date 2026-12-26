# 🎵 SPDIF Audio Streaming via ESP-NOW v1.0

ESP32 Audio-Streaming-System mit ESP-NOW.

> **Stand:** Sender und Empfänger bauen für den ESP32-S3, die Audio- und Paketlogik ist
> auf dem PC getestet. **Auf echter Hardware lief noch nichts.** Die Leistungsdaten weiter
> unten sind Zielwerte, keine Messwerte.

## Projektstruktur

| Ordner | Inhalt |
|--------|--------|
| `sender/` | Firmware: SPDIF (DIR9001) → ESP-NOW |
| `receiver/` | Firmware: ESP-NOW → DAC (PCM5102) |
| `common/` | Codec, Paketformat, Wiedergabepuffer, auf dem PC testbar |
| `board/` | Funk und Display, von beiden benutzt |

Zielboard ist das **ESP32-S3-DevKitC-1 (N16R8)**. GPIO22 bis 25 gibt es dort nicht,
GPIO26 bis 37 sind intern für Flash und PSRAM belegt und dürfen nicht benutzt werden.

## Funkstrecke testen (ohne DIR9001, DAC und Display)

Der Sender kann statt SPDIF einen Testton schicken (440 Hz links, 660 Hz rechts):
```bash
(cd sender && cargo espflash flash --release --features tone --port /dev/ttyUSB0)
(cd receiver && cargo espflash flash --release --port /dev/ttyUSB1 --monitor)
```
Der Empfänger meldet alle 5 Sekunden empfangene und verlorene Pakete, Pufferstand und
Taktkorrektur. Gut ist: rund 408 Pakete pro Sekunde, Puffer um 50 %, keine Unterläufe.

## Funkprotokoll

- **Unicast** mit festen MAC-Adressen aus `common/src/packet.rs`, von ESP-NOW verschlüsselt,
  bestätigt und bei Bedarf wiederholt. Genau ein Empfänger, kein Pairing.
- **Pakete:** 249 Bytes, davon 31 Header, mit 108 Stereo-Samples ADPCM.
- **Paketverlust:** Jedes Paket enthält den Codec-Zustand. Lücken bis 8 Pakete werden überbrückt.
- **Taktdrift:** Der Empfänger spielt je nach Pufferstand bis zu 0,2 % schneller oder langsamer.
- **Neustart des Senders:** Eine Session-Nummer im Flash zählt hoch, ältere Pakete werden abgelehnt.
  Wird der Flash des Senders gelöscht, den Empfänger einmal neu starten.

## Bekannte Einschränkungen

- Die Abtastrate der SPDIF-Quelle wird nicht erkannt, es gehen nur 44,1 kHz.
- Die Schlüssel stehen im Quellcode.

## 🌟 Features v1.0

| Feature | Beschreibung                    | Qualität |
|---------|---------------------------------|-----|
| **8-Bit ADPCM** | 2:1 Kompression                 | ⭐⭐⭐ |
| **Sample Rate Conversion** | vorbereitet, noch ohne Erkennung            | ⭐⭐⭐ |
| **Adaptive Jitter-Buffer** | Hält den Füllstand trotz Taktdrift | ⭐⭐⭐⭐ |
| **HMAC-SHA256** | etwas Absicherung               | ⭐⭐⭐⭐ |
| **Replay-Protection** | Session + Sequenz               | ⭐⭐⭐⭐⭐ |
| **OLED Display** | Echtzeit-Status 128×64          | ⭐⭐⭐⭐ |

---

## 📋 Hardware-Anforderungen

### Sender-Seite
- ✅ ESP32-S3-DevKitC-1 N16R8 (~8€)
- ✅ DIR9001 SPDIF Receiver Modul (~12€)
- ✅ SSD1306 OLED Display 128×64 I2C (~5€)
- ✅ SPDIF-Quelle (CD-Player, Toslink, etc.)

### Empfänger-Seite
- ✅ ESP32-S3-DevKitC-1 N16R8 (~8€)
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
  DIR9001 → ESP32 (GPIO15,16,17)
  OLED    → ESP32 (GPIO21,18)

Empfänger:
  ESP32 (GPIO15,16,17) → PCM5102
  OLED    → ESP32 (GPIO21,18)
```

### 2. Software installieren
```bash
# Rust Toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# ESP32 Tools
cargo install espup ldproxy espflash cargo-espflash
espup install

# Umgebungsvariablen
source $HOME/export-esp.sh
```

**Arch/CachyOS:** Das `esp-clang` von ESP-IDF braucht noch `libxml2.so.2`:
```bash
sudo pacman -S libxml2-legacy
```

Die `Cargo.lock` nicht mit `cargo update` erneuern: Neuere Versionen von `ignore`,
`globset` und `aligned` bauen nicht mit der esp-Toolchain 1.81. Der erste Build lädt
ESP-IDF nach `.embuild/` (gut 3 GB).

### 3. Bauen & Flashen
```bash
# Sender
cd sender
cargo espflash flash --release --port /dev/ttyUSB0

# Empfänger
cd ../receiver
cargo espflash flash --release --port /dev/ttyUSB1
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
| SNR | 35 bis 66 dB je nach Frequenz (Simulation) |
| Frequenzgang | 20 Hz - 20 kHz (±0.5 dB) |

### Netzwerk
| Parameter | Wert |
|-----------|------|
| Protokoll | ESP-NOW (WiFi 2.4 GHz) |
| Verschlüsselung | AES-128-CCM + HMAC-SHA256 |
| Bandbreite | ~706 kbps Audio, ~813 kbps mit Header |
| Latenz | ~100 ms, vor allem Puffer |
| Reichweite | ~50m (Indoor) |
| Paket-Größe | 249 Bytes, Funkrate 12 Mbit/s |

### Buffer-Strategie
| Parameter | Wert |
|-----------|------|
| Ziel-Füllstand | 4096 Samples (~93 ms) |
| Maximum | 8192 Samples |

---

## 🔧 Konfiguration

### Latenz gegen Stabilität
```rust
// receiver/src/main.rs, in Samples (44,1 pro Millisekunde):
const BUFFER_TARGET: usize = 4096;
```

### ⚠️ WICHTIG: HMAC Secret ändern!
```rust
// In common/src/packet.rs, gilt für beide Programme:
pub const HMAC_SECRET: &[u8] = b"IhrEigenesGeheimnis32BytesHier!!";
//                            ^--- GENAU 32 Zeichen!
```

**Neues Secret generieren:**
```bash
openssl rand -hex 16 | head -c 32
```

---

## 📺 OLED Display-Anzeigen

Das Display ist optional, ohne läuft alles andere normal.

| Sender | Bedeutung |
|--------|-----------|
| Pkts | Vom Empfänger bestätigte Pakete |
| Src | Quelle: SPDIF oder Testton |
| Lost | Trotz Wiederholungen nicht bestätigt |
| Drop | Nicht gesendet, weil der Sendepuffer voll war |

| Empfänger | Bedeutung |
|-----------|-----------|
| Pkts | Empfangene Pakete |
| Buf | Pufferstand, 50 % ist das Ziel |
| Lost | Verlorene Pakete |
| U/R/E | Unterläufe / abgelehnte Wiederholungen / ungültige Pakete |

---

## 🐛 Troubleshooting

### OLED zeigt nichts
```bash
# I2C Adresse prüfen (meist 0x3C):
i2cdetect -y 0

# Verkabelung:
SDA → GPIO21
SCL → GPIO18
VCC → 3.3V
GND → GND
```

### Kein Audio
1. ✓ PCM5102 Jumper: FMT→GND, XSMT→3V3
2. ✓ I2S Verkabelung korrekt?
3. ✓ Buffer gefüllt? (Display: Buf um 50%)
4. ✓ HMAC Secret identisch?

### Audio-Dropouts
1. ✓ WiFi-Interferenzen? (Kanal ändern)
2. ✓ Distanz reduzieren (<30m)
3. ✓ Buffer vergrößern: `BUFFER_TARGET = 8192`
4. ✓ Display zeigt Underruns? → Buffer zu klein

### Hohe Fehlerrate
1. ✓ Display: "U/R/E" Zähler hoch?
2. ✓ HMAC Fehler? → Secret falsch
3. ✓ Replay detected? → Flash des Senders gelöscht? Empfänger neu starten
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
- ✅ **Replay Protection** - Session- und Sequenznummer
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
cargo espflash monitor --port /dev/ttyUSB0

# Empfänger:
cargo espflash monitor --port /dev/ttyUSB1
```

### Debug-Build
```bash
cargo build  # Ohne --release für Debug-Symbole
```

### Tests auf dem PC
```bash
cargo +stable test -p common --target x86_64-unknown-linux-gnu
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

