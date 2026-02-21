# 🚀 Quick Start Guide

## In 30 Minuten zum laufenden System

### ⚡ Eilige? Start hier!

```bash
# 1. Hardware vorbereiten (5 min)
- 2× ESP32 DevKit boards
- 1× DIR9001 Modul
- 1× PCM5102 Modul
- Jumperkabel

# 2. Rust installieren (10 min)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add xtensa-esp32-espidf
cargo install espup
espup install
cargo install ldproxy cargo-espflash

# 3. Projekt bauen (10 min)
cd sender && cargo build --release
cd ../receiver && cargo build --release

# 4. Flashen (5 min)
cd sender && cargo espflash flash --release /dev/ttyUSB0
cd receiver && cargo espflash flash --release /dev/ttyUSB1

# 5. Verkabeln & Testen
# (siehe Verkabelungs-Tabelle unten)
```

---

## 📋 Schritt-für-Schritt

### Schritt 1: Hardware sammeln

#### MINIMUM zum Testen:
```
✓ 2× ESP32-DevKit (z.B. ESP32-WROOM-32)
✓ 1× DIR9001 Breakout Board
✓ 1× PCM5102 Breakout Board  
✓ 10× Jumperkabel Female-Female
✓ 2× Micro-USB Kabel
✓ 1× SPDIF-Quelle (CD-Player, Laptop mit Toslink, etc.)
```

**Kosten:** ~40€

#### Optional für bessere Ergebnisse:
```
○ Breadboard
○ Gehäuse
○ Stromversorgung (nicht USB)
○ OLED Display
```

---

### Schritt 2: Software installieren

#### A) Rust Toolchain (einmalig)

**Linux / macOS:**
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

**Windows:**
- Download von https://rustup.rs/
- Installieren mit Standard-Einstellungen

#### B) ESP32 Tools

```bash
# ESP32 Rust Target
rustup target add xtensa-esp32-espidf

# ESP Toolchain Manager
cargo install espup
espup install

# Zusätzliche Tools
cargo install ldproxy cargo-espflash
```

**Umgebungsvariablen setzen:**
```bash
# In ~/.bashrc oder ~/.zshrc:
export LIBCLANG_PATH="$HOME/.espup/esp-clang/lib"
export PATH="$HOME/.espup/esp-idf/master/bin:$PATH"
source $HOME/.espup/export-esp.sh
```

Neustart Terminal!

---

### Schritt 3: Projekt kompilieren

```bash
# Terminal 1 - Sender
cd sender
cargo build --release

# Terminal 2 - Empfänger  
cd receiver
cargo build --release
```

**Erwartete Zeit:** 5-10 Minuten (erster Build)

**Bei Fehlern:**
- `error: linker 'ldproxy' not found` → `cargo install ldproxy`
- `LIBCLANG_PATH not set` → Umgebungsvariablen prüfen
- ESP-IDF Fehler → `espup update`

---

### Schritt 4: Flashen

#### A) Ports finden
**Linux:**
```bash
ls /dev/ttyUSB*
# Normalerweise /dev/ttyUSB0 und /dev/ttyUSB1
```

**macOS:**
```bash
ls /dev/cu.usbserial*
```

**Windows:**
- Geräte-Manager → COM-Ports

#### B) Sender flashen
```bash
cd sender
cargo espflash flash --release --port /dev/ttyUSB0
```

#### C) Empfänger flashen
```bash
cd receiver
cargo espflash flash --release --port /dev/ttyUSB1
```

**Erfolgsmeldung:**
```
[00:00:42] ✅ Successfully flashed
```

---

### Schritt 5: Verkabeln

#### SENDER (DIR9001 → ESP32)

| DIR9001 Pin | ESP32 Pin | Funktion |
|-------------|-----------|----------|
| BCO         | GPIO26    | I2S Clock |
| LRCO        | GPIO25    | I2S Word Select |
| DO          | GPIO22    | I2S Data |
| VCC         | 3V3       | Stromversorgung |
| GND         | GND       | Masse |

**SPDIF Input:** Toslink oder Coax an DIR9001

#### EMPFÄNGER (ESP32 → PCM5102)

| ESP32 Pin | PCM5102 Pin | Funktion |
|-----------|-------------|----------|
| GPIO26    | BCK         | I2S Clock |
| GPIO25    | LRCK        | I2S Word Select |
| GPIO22    | DIN         | I2S Data |
| 3V3       | VIN         | Stromversorgung |
| GND       | GND         | Masse |

**PCM5102 Jumper:**
- FMT → GND
- DEMP → GND  
- XSMT → 3V3
- FLT → GND

**Audio Output:** 3.5mm Klinke oder RCA

---

### Schritt 6: Testen!

#### A) Monitoring starten

**Terminal 1 (Sender):**
```bash
cd sender
cargo espflash monitor /dev/ttyUSB0
```

**Terminal 2 (Empfänger):**
```bash
cd receiver
cargo espflash monitor /dev/ttyUSB1
```

#### B) Was Sie sehen sollten:

**Sender Log:**
```
I (1234) spdif-sender: Starting SPDIF Sender...
I (1240) spdif-sender: WiFi started for ESP-NOW
I (1245) spdif-sender: ESP-NOW peer added with encryption
I (1250) spdif-sender: I2S initialized for RX at 44100 Hz
I (1255) spdif-sender: Starting audio streaming...
I (2000) spdif-sender: Sent packet #0
I (2100) spdif-sender: Sent packet #100
```

**Empfänger Log:**
```
I (1234) spdif-receiver: Starting SPDIF Receiver...
I (1240) spdif-receiver: WiFi started for ESP-NOW
I (1245) spdif-receiver: ESP-NOW initialized with encryption
I (1250) spdif-receiver: I2S initialized for TX at 44100 Hz
I (2500) spdif-receiver: Buffer filled, starting playback
I (2505) spdif-receiver: Starting audio playback...
I (3000) spdif-receiver: Received packet #0, buffer: 512 samples
```

#### C) Audio-Test

1. SPDIF-Quelle anschließen (CD-Player, etc.)
2. Musik starten
3. Nach ~2 Sekunden sollte Audio aus PCM5102 kommen!

---

## ❌ Troubleshooting Quick-Fixes

| Problem | Lösung |
|---------|--------|
| Keine Log-Ausgabe | Reset-Button auf ESP32 drücken |
| "WiFi failed" | ESP32s neu starten |
| "I2S RX error" | DIR9001 Verkabelung prüfen |
| "Buffer underrun" | ESPs näher zusammen (<3m) |
| Kein Audio | PCM5102 Jumper prüfen |
| Verzerrtes Audio | Sample Rate falsch (DIR9001 Lock-LED?) |
| ESP-NOW Error | PMK/LMK in Code gleich? |

---

## 🎉 Erfolg! Was jetzt?

### Nächste Schritte:

1. **Reichweite testen:** ESPs auseinander bewegen
2. **Latenz messen:** Mit Stoppuhr messen
3. **Qualität testen:** Verschiedene Musikstile
4. **Gehäuse bauen:** 3D-Druck oder Alu-Box
5. **Optimieren:** Buffer-Größen anpassen

---

## 📖 Weitere Dokumentation

- **README.md** - Vollständige Anleitung
- **schaltplan_dokumentation.md** - Detaillierte Schaltpläne
- **stueckliste.md** - Bauteile & Bezugsquellen
- **ERWEITERTE_TIPPS.md** - Optimierungen & Tricks
- **SYSTEMDIAGRAMM.md** - Visuelles Diagramm

---

## 🆘 Hilfe benötigt?

1. Logs prüfen (`cargo espflash monitor`)
2. Verkabelung kontrollieren (Multimeter)
3. README.md Troubleshooting-Sektion lesen
4. ERWEITERTE_TIPPS.md konsultieren

---

**Los geht's! 🚀**
