# 📟 Verkabelung v2.0 - Mit OLED Display

## Übersicht

Die v1.0 Hardware fügt OLED Displays für Echtzeit-Status hinzu.

---

## Sender-Seite (ESP32 #1)

### Komponenten:
- 1× ESP32 DevKit Board
- 1× DIR9001 SPDIF Receiver Modul
- 1× SSD1306 OLED Display (128x64, I2C)
- SPDIF-Quelle (CD-Player, etc.)

### Vollständige Verkabelung:

```
┌─────────────────────────────────────────────────────────────┐
│                       SENDER SETUP                          │
└─────────────────────────────────────────────────────────────┘

       SPDIF Quelle                DIR9001                ESP32
       ─────────────              ─────────             ─────────
      │ CD-Player │              │ Module │            │  Board │
      │  Toslink  │────────────▶│ RXP0   │            │        │
      │   Output  │   Optical    │ RXN0   │            │        │
      └───────────┘              │        │            │        │
                                 │ BCO    ├───────────▶│ GPIO26 │
                                 │ LRCO   ├───────────▶│ GPIO25 │
                                 │ DO     ├───────────▶│ GPIO33 │
                                 │        │            │        │
                                 │ VCC    ├────┐       │        │
                                 │ GND    ├──┐ │       │        │
                                 └────────┘  │ │       │        │
                                             │ └──────▶│ 3.3V   │
                                             └────────▶│ GND    │
                                                       │        │
       OLED Display                                    │        │
       ─────────────                                   │        │
      │ SSD1306    │                                   │        │
      │ 128×64 I2C │                                   │        │
      │            │                                   │        │
      │ VCC        ├──────────────────────────────────▶│ 3.3V   │
      │ GND        ├──────────────────────────────────▶│ GND    │
      │ SDA        ├──────────────────────────────────▶│ GPIO21 │
      │ SCL        ├──────────────────────────────────▶│ GPIO22 │
      └────────────┘                                   └────────┘
```

### Pin-Tabelle Sender:

| Quelle | Signal | ESP32 Pin | Funktion |
|--------|--------|-----------|----------|
| DIR9001 | BCO | GPIO26 | I2S Bit Clock |
| DIR9001 | LRCO | GPIO25 | I2S Word Select |
| DIR9001 | DO | GPIO33 | I2S Data Input |
| DIR9001 | VCC | 3.3V | Stromversorgung |
| DIR9001 | GND | GND | Masse |
| OLED | VCC | 3.3V | Stromversorgung |
| OLED | GND | GND | Masse |
| OLED | SDA | GPIO21 | I2C Data |
| OLED | SCL | GPIO22 | I2C Clock |

### Hinweise Sender:
- GPIO33 für I2S Data 
- GPIO22 für OLED SCL
- I2C Pull-ups meist auf OLED-Modul vorhanden
- Bei Problemen: 4.7kΩ Pull-ups extern hinzufügen

---

## Empfänger-Seite (ESP32 #2)

### Komponenten:
- 1× ESP32 DevKit Board
- 1× PCM5102 DAC Modul
- 1× SSD1306 OLED Display (128x64, I2C)
- Aktiv-Lautsprecher oder Verstärker

### Vollständige Verkabelung:

```
┌─────────────────────────────────────────────────────────────┐
│                     RECEIVER SETUP                          │
└─────────────────────────────────────────────────────────────┘

         ESP32                  PCM5102               Audio Out
        ─────────              ─────────             ───────────
       │  Board │             │   DAC  │           │ Speakers  │
       │        │             │        │           │    or     │
       │ GPIO26 ├────────────▶│ BCK    │           │ Amplifier │
       │ GPIO25 ├────────────▶│ LRCK   │           │           │
       │ GPIO33 ├────────────▶│ DIN    │           │           │
       │        │             │        │           │           │
       │ 3.3V   ├─────┐       │ VIN    │           │           │
       │ GND    ├───┐ └──────▶│        │           │           │
       │        │   └─────────▶│ GND    │           │           │
       │        │             │        │           │           │
       │        │             │ OUT_L  ├──────────▶│ Left In   │
       │        │             │ OUT_R  ├──────────▶│ Right In  │
       │        │             │ GND    ├──────────▶│ GND       │
       │        │             └────────┘           └───────────┘
       │        │
       │        │             OLED Display
       │        │             ─────────────
       │        │            │ SSD1306    │
       │        │            │ 128×64 I2C │
       │ 3.3V   ├───────────▶│ VCC        │
       │ GND    ├───────────▶│ GND        │
       │ GPIO21 ├───────────▶│ SDA        │
       │ GPIO22 ├───────────▶│ SCL        │
       └────────┘            └────────────┘
```

### Pin-Tabelle Empfänger:

| Ziel | Signal | ESP32 Pin | Funktion |
|------|--------|-----------|----------|
| PCM5102 | BCK | GPIO26 | I2S Bit Clock |
| PCM5102 | LRCK | GPIO25 | I2S Word Select |
| PCM5102 | DIN | GPIO33 | I2S Data Output |
| PCM5102 | VIN | 3.3V | Stromversorgung |
| PCM5102 | GND | GND | Masse |
| OLED | VCC | 3.3V | Stromversorgung |
| OLED | GND | GND | Masse |
| OLED | SDA | GPIO21 | I2C Data |
| OLED | SCL | GPIO22 | I2C Clock |

### PCM5102 Konfiguration:

Die meisten PCM5102-Module haben Jumper/Pads:

```
PCM5102 Jumper Settings:
┌──────────────────────────┐
│ Pin  │ Setting │ Reason  │
├──────┼─────────┼─────────┤
│ FMT  │ → GND   │ I2S     │
│ DEMP │ → GND   │ No Filt │
│ XSMT │ → 3.3V  │ Unmute  │
│ FLT  │ → GND   │ Normal  │
└──────────────────────────┘
```

**Wenn keine Jumper vorhanden:** Module funktionieren meist out-of-the-box.

---

## Beide Seiten: Stromversorgung

### Option 1: USB (einfach)
```
Beide ESP32s via USB-Kabel mit 5V versorgen
→ Onboard-Regler → 3.3V für alle Komponenten
```

**Vorteile:**
- ✅ Einfach
- ✅ Keine zusätzliche Hardware

**Nachteile:**
- ❌ USB-Störungen möglich
- ❌ Masse-Loops bei mehreren Netzteilen

---

## Verkabelungs-Tipps

### 1. Kabel-Längen
```
I2S Signale:  < 20 cm (kürzest möglich)
I2C Signale:  < 30 cm (Pull-ups beachten)
Power:        beliebig (dick genug)
```

### 2. Kabel-Typen
```
I2S:   Geschirmte Twisted-Pair
I2C:   Normale Jumperkabel OK
Audio: Geschirmte Audio-Kabel
```

### 3. Entstörung
```
100nF Keramik-Kondensatoren:
  - An jedem VCC Pin (nah am IC)
  - DIR9001: 1× 100nF
  - PCM5102: 1× 100nF
  - OLED: 1× 100nF
  - ESP32: 2× 100nF

Optional: Ferrite Beads
  - Auf I2S Leitungen
  - Auf Power-Leitung
```

---

## Breadboard Layout (Empfohlen für Prototyping)

### Sender:
```
   VCC Rail                    GND Rail
     ═══                          ═══
      │                            │
      ├──────────┬─────────────────┤
      │          │                 │
   ┌──▼───┐  ┌──▼──┐         ┌────▼────┐
   │ ESP32│  │OLED │         │ DIR9001 │
   │      │  │     │         │         │
   └──┬───┘  └──┬──┘         └────┬────┘
      │         │                 │
   GPIO21───────┘                 │
   GPIO22─────────────────────────┘
   GPIO26─────────────────────────┘
   GPIO25─────────────────────────┘
   GPIO33─────────────────────────┘
```

### Empfänger:
```
   VCC Rail                    GND Rail
     ═══                          ═══
      │                            │
      ├──────────┬─────────────────┤
      │          │                 │
   ┌──▼───┐  ┌──▼──┐         ┌────▼────┐
   │ ESP32│  │OLED │         │ PCM5102 │─────→ Audio Out
   │      │  │     │         │         │
   └──┬───┘  └──┬──┘         └────┬────┘
      │         │                 │
   GPIO21───────┘                 │
   GPIO22─────────────────────────┘
   GPIO26─────────────────────────┘
   GPIO25─────────────────────────┘
   GPIO33─────────────────────────┘
```

---

## Troubleshooting Verkabelung

### OLED zeigt nichts:
1. ✓ VCC/GND richtig?
2. ✓ I2C Adresse? (meist 0x3C oder 0x3D)
   ```bash
   # I2C Scanner (Arduino):
   i2cdetect -y 0
   ```
3. ✓ Pull-ups vorhanden?
4. ✓ SDA/SCL vertauscht?

### Kein Audio:
1. ✓ I2S Pins korrekt?
2. ✓ PCM5102 Jumper richtig?
3. ✓ XSMT auf HIGH (unmute)?
4. ✓ Lautsprecher angeschlossen?

### DIR9001 Lock-LED blinkt:
1. ✓ SPDIF-Quelle aktiv?
2. ✓ Toslink-Kabel richtig eingesteckt?
3. ✓ Sample Rate unterstützt?

### ESP32 bootet nicht:
1. ✓ Stromversorgung ausreichend? (min. 500mA)
2. ✓ GPIO0 nicht auf GND beim Boot?
3. ✓ Kurzschluss?

---

## Erweiterungen

### Optional: Status-LEDs
```
GPIO2 (ESP32)  →  LED (rot)   →  220Ω  →  GND
  │                  │
  └─ HIGH = Fehler   └─ LOW = OK
```

### Optional: Taster
```
GPIO0 (ESP32)  ←  Taster  ←  GND
  │
  └─ Reset / Pairing Button
```

### Optional: Antenna
```
Für bessere Reichweite:
  ESP32 U.FL Connector → externe 2.4GHz Antenne
```

---

**Nächster Schritt:** Software flashen → [QUICK_START.md](QUICK_START.md)
