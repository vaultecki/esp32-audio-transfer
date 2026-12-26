# Stückliste SPDIF Audio Streaming

## Hauptkomponenten

### Sender-Seite (ESP32 #1)

| Menge | Bauteil | Beschreibung | Beispiel | Preis (ca.) |
|-------|---------|--------------|----------|-------------|
| 1 | ESP32-S3 DevKit | ESP32-S3-WROOM-1 (N16R8) Development Board | ESP32-S3-DevKitC-1 | 8€ |
| 1 | DIR9001 Modul | SPDIF Receiver mit I2S Ausgang | Wie in Ihrem Link | 12€ |
| 1 | SSD1306 OLED | 128×64 I2C Display | 0.96" OLED | 5€ |
| 1 | Toslink Empfänger | Optischer Eingang (oft auf DIR9001-Modul) | TORX173 | - |
| 3 | Kondensator 100nF | Keramik, 50V | X7R/X5R | 0,30€ |
| 1 | Kondensator 10µF | Elektrolyt, 16V | - | 0,10€ |
| 1 | Widerstand 270Ω | 1/4W, falls optischer Eingang | - | 0,05€ |

### Empfänger-Seite (ESP32 #2)

| Menge | Bauteil | Beschreibung | Beispiel | Preis (ca.) |
|-------|---------|--------------|----------|-------------|
| 1 | ESP32-S3 DevKit | ESP32-S3-WROOM-1 (N16R8) Development Board | ESP32-S3-DevKitC-1 | 8€ |
| 1 | PCM5102 Modul | I2S DAC Modul | Wie in Ihrem Link | 6€ |
| 1 | SSD1306 OLED | 128×64 I2C Display | 0.96" OLED | 5€ |
| 3 | Kondensator 100nF | Keramik, 50V | X7R/X5R | 0,30€ |
| 2 | Kondensator 10µF | Elektrolyt, 16V (Audio Koppel) | - | 0,20€ |

## Gemeinsame Komponenten (beide Seiten)

| Menge | Bauteil | Beschreibung | Verwendung | Preis (ca.) |
|-------|---------|--------------|------------|-------------|
| 2 | Stromversorgung 5V | USB-Netzteil, min. 500mA | Beide ESP32 | 5€/Stk |
| 2 | USB-Kabel | USB-C | Programmierung & Strom | 3€/Stk |
| 1 | Lochrasterplatine | 2× 10x15cm oder fertige Prototyping-Boards | Aufbau | 5€ |
| - | Jumperkabel | Buchse-Buchse, Stecker-Buchse | Verbindungen | 5€ |
| - | Lötmaterial | Lot, Litze | - | - |

## Optionale Komponenten

| Menge | Bauteil | Beschreibung | Verwendung | Preis (ca.) |
|-------|---------|--------------|------------|-------------|
| 2 | OLED Display | SSD1306 128x64, I2C | Status-Anzeige | 5€/Stk |
| 2 | Taster | Drucktaster | Reset, Pairing | 0,20€/Stk |
| 2 | LED | 3mm, rot/grün | Status-LED | 0,10€/Stk |
| 2 | Gehäuse | Kunststoffgehäuse | Schutz | 5€/Stk |

## Werkzeug (falls nicht vorhanden)

- Lötkolben (temperaturgeregelt, 30-40W)
- Lötzinn (bleifrei)
- Seitenschneider
- Abisolierzange
- Multimeter
- Oszilloskop (optional, für Debugging)

