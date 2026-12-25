# Systemdiagramm SPDIF Audio Streaming

## Vollständiger Signalfluss

```
┌─────────────────────────────────────────────────────────────────────────┐
│                            SENDER-SEITE                                  │
└─────────────────────────────────────────────────────────────────────────┘

    SPDIF Quelle                 DIR9001                    ESP32 #1
    ────────────                ────────────              ─────────────
   │            │              │            │            │             │
   │   CD      │──Toslink──▶│ RX       DO │─I2S DATA─▶│ GPIO17      │
   │   Player  │    oder      │          BCO│─I2S BCK──▶│ GPIO15      │
   │   etc.    │   Coax       │         LRCO│─I2S WS───▶│ GPIO16      │
   │            │              │            │            │             │
   └────────────┘              │   3.3V     │            │  ┌────────┐ │
        44.1/48 kHz           │            │            │  │ ADPCM  │ │
        S/PDIF                └────────────┘            │  │ Encoder│ │
        16-bit PCM                 I2S                  │  └────┬───┘ │
                                 Digital                │       │     │
                                                        │  ┌────▼───┐ │
                                                        │  │ESP-NOW │ │
                                                        │  │Encrypt │ │
                                                        │  └────┬───┘ │
                                                        └───────┼─────┘
                                                                │
                                                                │
                                    ┌───────────────────────────┘
                                    │ WiFi 2.4 GHz
                                    │ AES-128-CCM
                                    │ ~353 kbps
                                    ▼

┌─────────────────────────────────────────────────────────────────────────┐
│                          EMPFÄNGER-SEITE                                 │
└─────────────────────────────────────────────────────────────────────────┘

                                ESP32 #2
                              ─────────────
                             │             │
                             │  ┌────────┐ │
                             │  │ESP-NOW │ │
                             │  │Decrypt │ │
                             │  └────┬───┘ │
                             │       │     │
                             │  ┌────▼───┐ │
                             │  │ ADPCM  │ │
                             │  │ Decoder│ │
                             │  └────┬───┘ │
                             │       │     │
                             │  ┌────▼───┐ │
                             │  │ Ring   │ │
                             │  │ Buffer │ │
                             │  └────┬───┘ │
                             │       │     │
                             │ GPIO17 ├────┼─I2S DATA──┐
                             │ GPIO15 ├────┼─I2S BCK───┤
                             │ GPIO16 ├────┼─I2S WS────┤
                             └─────────────┘            │
                                                        │
                  ┌─────────────────────────────────────┤
                  │                                     │
                  │                                     │
    ┌─────────────▼──────────┐         ┌──────────────▼─────────┐
    │   VARIANTE A (SPDIF)   │         │   VARIANTE B (Analog)  │
    │                        │         │                        │
    │       WM8804 /         │         │        PCM5102         │
    │       CS8406           │         │         DAC            │
    │                        │         │                        │
    │  ┌──────────────────┐  │         │  ┌──────────────────┐  │
    │  │ I2S → S/PDIF     │  │         │  │ I2S → Analog     │  │
    │  │ Converter        │  │         │  │ Converter        │  │
    │  └────────┬─────────┘  │         │  └────────┬─────────┘  │
    │           │            │         │           │            │
    │      ┌────▼────┐       │         │      ┌────▼────┐       │
    │      │ Toslink │       │         │      │  3.5mm  │       │
    │      │  oder   │       │         │      │   oder  │       │
    │      │  Coax   │       │         │      │   RCA   │       │
    │      └────┬────┘       │         │      └────┬────┘       │
    └───────────┼────────────┘         └───────────┼────────────┘
                │                                  │
                ▼                                  ▼
         S/PDIF Ausgang                    Analog Ausgang
         (44.1/48 kHz)                    (Line Level)
         Digital                          Analog


┌─────────────────────────────────────────────────────────────────────────┐
│                        DATENFLUSS-DETAILS                                │
└─────────────────────────────────────────────────────────────────────────┘

Original PCM Audio:
─────────────────────
Sample Rate:    44100 Hz (oder 48000 Hz)
Bit Depth:      16 Bit
Channels:       2 (Stereo)
Data Rate:      44100 × 16 × 2 = 1.411 Mbps

                    │
                    ▼
               ┌─────────┐
               │  ADPCM  │
               │ Encoder │
               └────┬────┘
                    │
                    ▼
ADPCM komprimiert:
──────────────────
Bit Depth:      4 Bit pro Sample
Compression:    4:1
Data Rate:      ~353 kbps

                    │
                    ▼
            ┌───────────────┐
            │   ESP-NOW     │
            │   Paket       │
            ├───────────────┤
            │ Header (10B)  │
            │ - Sequence    │
            │ - Sample Rate │
            │ - Channels    │
            ├───────────────┤
            │ ADPCM Data    │
            │ (256 Bytes)   │
            │ = 512 Samples │
            └───────┬───────┘
                    │
WiFi Transmission:  │
──────────────────  │
Channel:        1-13
Encryption:     AES-128-CCM
Latency:        5-10 ms (typical)
Range:          ~50m
                    │
                    ▼
            ┌───────────────┐
            │  Ring Buffer  │
            │  (4096 Samp.) │
            └───────┬───────┘
                    │
Buffering:          │
──────────         │
Purpose:    Jitter compensation
Size:       ~100ms audio
Latency:    +20ms
                    │
                    ▼
            ┌───────────────┐
            │   ADPCM       │
            │   Decoder     │
            └───────┬───────┘
                    │
                    ▼
Reconstructed PCM:
──────────────────
Quality:    ~90% of original
THD+N:      ~0.05%
SNR:        ~85 dB

                    │
                    ▼
             I2S / S/PDIF Out


┌─────────────────────────────────────────────────────────────────────────┐
│                        TIMING DIAGRAMM                                   │
└─────────────────────────────────────────────────────────────────────────┘

Zeit (ms)    0    5    10   15   20   25   30   35   40
             │    │    │    │    │    │    │    │    │
Sender:      ├─R─┼─E─┼─E─┼─E─┼─E─┼─E─┼─E─┼─E─┼─...
             │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │
I2S In:      ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓  (kontinuierlich)
             │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │
ADPCM Enc:   │ E E E E E E E E E E E E E E E E   (512 Samples Blöcke)
             │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │
ESP-NOW TX:  │ T T T T T T T T T T T T T T T T   (Paket-Übertragung)
             └─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┘
                ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼ ▼    WiFi (~1-3ms pro Paket)
                │ │ │ │ │ │ │ │ │ │ │ │ │ │ │
ESP-NOW RX:  ┌─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┐
             │ R R R R R R R R R R R R R R R R │  (Empfang)
             │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │
ADPCM Dec:   │ D D D D D D D D D D D D D D D D │  (Dekodierung)
             │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │ │
Ring Buf:    │ ▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒ │  (Füllung ~20ms)
             │                 │ │ │ │ │ │ │ │ │
I2S Out:     │                 ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓  (kontinuierlich)
             └─────────────────┴─┴─┴─┴─┴─┴─┴─┴─┘
                               ^
                               └─ Playback Start (Buffer voll)

Legende:
R = Read/Receive
E = Encode
T = Transmit
D = Decode
▓ = Audio Stream
▒ = Buffer Fill


┌─────────────────────────────────────────────────────────────────────────┐
│                       GESAMT-LATENZ                                      │
└─────────────────────────────────────────────────────────────────────────┘

Komponente                  Latenz      Varianz
──────────────────────────────────────────────────
I2S Input Buffer            ~10ms       ±2ms
ADPCM Encoding              <1ms        ±0.1ms
ESP-NOW TX Queue            ~2ms        ±1ms
WiFi Transmission           ~5ms        ±3ms
ESP-NOW RX Processing       ~1ms        ±0.5ms
ADPCM Decoding              <1ms        ±0.1ms
Ring Buffer Fill            ~20ms       ±5ms
I2S Output Buffer           ~10ms       ±2ms
──────────────────────────────────────────────────
TOTAL                       ~49ms       ±14ms

Akzeptabel für:
✓ Musik-Hören
✓ Multi-Room Audio
✓ Ambient Sound

NICHT akzeptabel für:
✗ Live-Performance
✗ DJ-Monitoring
✗ Video-Sync (Lip-Sync)

Optimierungen für niedrigere Latenz:
- Kleinere Buffer (mehr Dropouts)
- Kürzere WiFi-Distanz
- Direkter I2S-Link (0ms, aber Kabel)
