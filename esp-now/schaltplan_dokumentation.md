# SPDIF Audio Streaming via ESP-NOW
## Projektübersicht

Drahtlose Audio-Übertragung von SPDIF-Quelle zu SPDIF-Senke mit ADPCM-Kompression.

---

## Variante A: SPDIF-Ausgabe (empfohlen für Ihr Ziel)

### Sender-Seite (ESP32 #1)

```
SPDIF Quelle → DIR9001 → ESP32 #1 → ESP-NOW (WiFi)
                  (I2S)     (ADPCM)
```

**Schaltplan Sender:**

```
DIR9001 Pin-Belegung:
┌─────────────┐
│   DIR9001   │
├─────────────┤
│ RXP0  → Toslink/Coax In
│ RXN0  → Toslink/Coax In GND
│ 
│ BCO   → ESP32 GPIO26 (I2S BCK)
│ LRCO  → ESP32 GPIO25 (I2S WS)
│ DO    → ESP32 GPIO22 (I2S DATA)
│ 
│ MCLK  → (optional) ESP32 GPIO0
│ 
│ VCC   → 3.3V
│ GND   → GND
└─────────────┘

Externe Komponenten Sender:
- C1: 100nF Keramik (VCC → GND)
- C2: 10µF Elektrolyt (VCC → GND)
- R1: 270Ω (Toslink LED Strombegrenzung, falls optisch)
```

### Empfänger-Seite (ESP32 #2)

**Variante A1: SPDIF-Ausgabe mit WM8804**

```
ESP-NOW → ESP32 #2 → WM8804 → SPDIF Ausgang
          (ADPCM     (I2S)    (Toslink/Coax)
           Decode)
```

**Schaltplan Empfänger (WM8804):**

```
ESP32 → WM8804:
┌─────────────────┐
│     ESP32 #2    │
├─────────────────┤
│ GPIO26 → BCLK   │ → WM8804 Pin 15 (BCLK)
│ GPIO25 → LRCK   │ → WM8804 Pin 16 (LRCLK)
│ GPIO22 → DOUT   │ → WM8804 Pin 17 (DIN)
│ GPIO0  → MCLK   │ → WM8804 Pin 12 (MCLKI)
└─────────────────┘

WM8804 Konfiguration:
┌──────────────────┐
│     WM8804       │
├──────────────────┤
│ Pin 12: MCLKI  ← ESP32 GPIO0 (12.288 MHz)
│ Pin 15: BCLK   ← ESP32 GPIO26
│ Pin 16: LRCLK  ← ESP32 GPIO25
│ Pin 17: DIN    ← ESP32 GPIO22
│ 
│ Pin 1:  TXOP   → Toslink TX + (über 270Ω)
│ Pin 2:  TXON   → Toslink TX -
│ Pin 3:  COAX   → Coax Ausgang (über 75Ω + 220nF)
│ 
│ Pin 11: VDD    → 3.3V
│ Pin 14: GND    → GND
│ 
│ Mode Pins (für S/PDIF TX):
│ Pin 7:  MODE0  → GND (TX-Modus)
│ Pin 8:  MODE1  → 3.3V (TX-Modus)
└──────────────────┘

Externe Komponenten WM8804:
- C3, C4: 100nF Keramik (VDD Pins)
- C5: 10µF Elektrolyt
- R2: 270Ω (Toslink TX)
- R3: 75Ω (Coax Impedanz)
- C6: 220nF (Coax DC-Block)
- Toslink-Sender (z.B. TOTX173)
```

---

**Variante A2: SPDIF direkt vom ESP32 (experimentell)**

Der ESP32 kann theoretisch SPDIF direkt per I2S in S/PDIF-Modus generieren, aber das ist komplex und weniger stabil als Hardware-Lösung.

---

## Variante B: Analoge Ausgabe (PCM5102)

Falls analoge Ausgabe ausreicht:

**Schaltplan Empfänger (PCM5102):**

```
ESP32 #2 → PCM5102:
┌─────────────────┐
│     ESP32 #2    │
├─────────────────┤
│ GPIO26 → BCK    │ → PCM5102 Pin 12 (BCK)
│ GPIO25 → LRCK   │ → PCM5102 Pin 15 (LRCK)
│ GPIO22 → DIN    │ → PCM5102 Pin 14 (DIN)
└─────────────────┘

PCM5102 Konfiguration:
┌──────────────────┐
│     PCM5102      │
├──────────────────┤
│ Pin 12: BCK    ← ESP32 GPIO26
│ Pin 15: LRCK   ← ESP32 GPIO25
│ Pin 14: DIN    ← ESP32 GPIO22
│ 
│ Pin 1:  OUT L  → Line Out Links
│ Pin 2:  OUT R  → Line Out Rechts
│ Pin 3:  GND    → Masse
│ 
│ Pin 11: VIN    → 3.3V
│ Pin 16: GND    → GND
│ 
│ Konfiguration (alle → GND für I2S):
│ Pin 10: FMT    → GND (I2S Format)
│ Pin 9:  DEMP   → GND (De-Emphasis aus)
│ Pin 8:  XSMT   → 3.3V (Soft Mute aus)
│ Pin 7:  FLT    → GND (Normal Filter)
└──────────────────┘

Externe Komponenten PCM5102:
- C7, C8: 100nF Keramik (Versorgung)
- C9, C10: 10µF Elektrolyt (Audio Out)
```

---

## Gemeinsame Komponenten beider ESP32

**Stromversorgung:**
- 3.3V Spannungsregler (z.B. AMS1117-3.3) wenn 5V USB-Versorgung
- 470µF Elektrolyt am Eingang
- 100µF Elektrolyt am Ausgang

**Programming:**
- USB-UART Bridge (CP2102, CH340) oder ESP32-DevKit

---

## I2S Audio-Format

- **Sample Rate:** 44.1 kHz oder 48 kHz (je nach SPDIF-Quelle)
- **Bit Depth:** 16-bit (vor ADPCM)
- **Channels:** 2 (Stereo)
- **ADPCM:** IMA-ADPCM, 4-Bit pro Sample (4:1 Kompression)

**Datenrate:**
- Unkomprimiert: 44100 Hz × 2 Kanäle × 16 Bit = 1.411 Mbps
- ADPCM komprimiert: ~353 kbps
- ESP-NOW Bandbreite: ausreichend für Echtzeit

---

## Timing-Überlegungen

**ESP-NOW Latenz:** 
- Typisch 5-10ms
- Buffer-Strategie erforderlich

**Buffer-Größe:**
- Sender: 512 Samples pro Paket (nach ADPCM ~256 Bytes)
- Empfänger: Ring-Buffer 4096 Samples

---

## Verschlüsselung

ESP-NOW unterstützt:
- **AES-128-CCM** nativ
- Peer-basierte Verschlüsselung
- Wichtig: PMK (Primary Master Key) setzen

