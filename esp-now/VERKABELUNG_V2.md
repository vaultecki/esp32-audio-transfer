# 📟 Verkabelung v2.0 - Mit OLED Display

## Übersicht

Die v1.0 Hardware fügt OLED Displays für Echtzeit-Status hinzu.

---

## Sender-Seite (ESP32 #1)

### Komponenten:
- 1× ESP32-S3-DevKitC-1 (N16R8)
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
                                 │ BCO    ├───────────▶│ GPIO15 │
                                 │ LRCO   ├───────────▶│ GPIO16 │
                                 │ DO     ├───────────▶│ GPIO17 │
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
      │ SCL        ├──────────────────────────────────▶│ GPIO18 │
      └────────────┘                                   └────────┘
```

### Pin-Tabelle Sender:

| Quelle | Signal | ESP32 Pin | Funktion |
|--------|--------|-----------|----------|
| DIR9001 | BCO | GPIO15 | I2S Bit Clock |
| DIR9001 | LRCO | GPIO16 | I2S Word Select |
| DIR9001 | DO | GPIO17 | I2S Data Input |
| DIR9001 | VCC | 3.3V | Stromversorgung |
| DIR9001 | GND | GND | Masse |
| OLED | VCC | 3.3V | Stromversorgung |
| OLED | GND | GND | Masse |
| OLED | SDA | GPIO21 | I2C Data |
| OLED | SCL | GPIO18 | I2C Clock |

### Hinweise Sender:
- DIR9001 auf 24-Bit-I2S stellen (Format-Pins FMT0/FMT1, siehe Datenblatt)
- Der DIR9001 gibt den Takt vor, der ESP32-S3 ist I2S-Slave
- GPIO26 bis 37 nicht benutzen, sie sind intern für Flash und PSRAM belegt
- GPIO17 für I2S Data 
- GPIO18 für OLED SCL
- I2C Pull-ups meist auf OLED-Modul vorhanden
- Bei Problemen: 4.7kΩ Pull-ups extern hinzufügen

---

## Empfänger-Seite (ESP32 #2)

### Komponenten:
- 1× ESP32-S3-DevKitC-1 (N16R8)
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
       │ GPIO15 ├────────────▶│ BCK    │           │ Amplifier │
       │ GPIO16 ├────────────▶│ LRCK   │           │           │
       │ GPIO17 ├────────────▶│ DIN    │           │           │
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
       │ GPIO18 ├───────────▶│ SCL        │
       └────────┘            └────────────┘
```

### Pin-Tabelle Empfänger:

| Ziel | Signal | ESP32 Pin | Funktion |
|------|--------|-----------|----------|
| PCM5102 | BCK | GPIO15 | I2S Bit Clock |
| PCM5102 | LRCK | GPIO16 | I2S Word Select |
| PCM5102 | DIN | GPIO17 | I2S Data Output |
| PCM5102 | VIN | 3.3V | Stromversorgung |
| PCM5102 | GND | GND | Masse |
| OLED | VCC | 3.3V | Stromversorgung |
| OLED | GND | GND | Masse |
| OLED | SDA | GPIO21 | I2C Data |
| OLED | SCL | GPIO18 | I2C Clock |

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
   GPIO18─────────────────────────┘
   GPIO15─────────────────────────┘
   GPIO16─────────────────────────┘
   GPIO17─────────────────────────┘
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
   GPIO18─────────────────────────┘
   GPIO15─────────────────────────┘
   GPIO16─────────────────────────┘
   GPIO17─────────────────────────┘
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
