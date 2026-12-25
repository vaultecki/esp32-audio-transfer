# Audio über WLAN (UDP)

Ein Sender, bis zu vier Empfänger, unkomprimiert mit 44,1 kHz und 16 Bit. Alle Empfänger
spielen gleichzeitig. Einrichtung und Voraussetzungen stehen in der [Haupt-README](../README.md).

> **Stand:** Baut für den ESP32-S3 und ist auf dem PC getestet, aber noch nicht auf Hardware.

## Schritt für Schritt testen

**1. Ein Board: Empfänger, der PC sendet**
```bash
(cd esp-udp/receiver && cargo espflash flash --release --monitor --port /dev/ttyUSB0)
python3 pc-client/audio_sender.py --tone
```
Der Empfänger meldet alle 5 Sekunden seinen Zustand, auch ohne DAC und Display. Gut ist:
keine Unterläufe, keine Neuansätze, kaum verlorene Pakete.

**2. Ein Board: Sender, der PC empfängt**
```bash
(cd esp-udp/sender && cargo espflash flash --release --features tone --port /dev/ttyUSB0)
cargo +stable run -p common --example listen --target x86_64-unknown-linux-gnu -- \
    30 255.255.255.255 test.wav
```

**3. Alles zusammen:** Sender ohne `--features tone` flashen, dann kommt der Ton vom DIR9001.

Immer nur **einen** Sender laufen lassen, also PC oder ESP32.

## So funktioniert es

- **Anmeldung:** Empfänger suchen den Sender per Broadcast und melden sich danach jede
  Sekunde bei ihm. Feste IP-Adressen sind nicht nötig.
- **Unicast:** Jeder Empfänger bekommt eigene Pakete, etwa 1,5 Mbit/s. WLAN wiederholt
  verlorene Pakete dann selbst, bei Multicast täte es das nicht.
- **Synchronität:** Jedes Paket enthält seinen Aufnahmezeitpunkt in der Uhr des Senders. Die
  Empfänger gleichen ihre Uhr damit ab und spielen genau 150 ms später. Internet braucht es nicht.
- **Taktdrift und Verlust:** Die Wiedergabe läuft bis zu 0,2 % schneller oder langsamer. Bis zu
  drei fehlende Pakete am Stück werden überbrückt.
- **Sicherheit:** Alle Pakete sind mit `audio_key` signiert. Verschlüsselt ist nur das WLAN
  selbst, wer darin ist, kann mithören.

Das genaue Paketformat steht in [common/src/udp.rs](../common/src/udp.rs).

## Einstellungen

| Was | Wo |
|---|---|
| WLAN, Schlüssel | `secrets.toml` |
| Latenz | `LATENCY_US` in `common/src/udp.rs`, für alle Empfänger gleich |
| Anzahl Empfänger | `MAX_LISTENERS` in `common/src/udp.rs` und `pc-client/audio_sender.py` |

## Fehlersuche

| Problem | Ursache |
|---|---|
| Bleibt bei „Verbinde mit WLAN“ | Name oder Passwort falsch, oder das WLAN hat nur 5 GHz |
| „Suche Sender“ | Gastnetz oder Client-Isolation im Router, Firewall am PC (UDP 5000), `audio_key` verschieden |
| Aussetzer | Schlechter Empfang: `LATENCY_US` erhöhen |

## Einschränkungen

- Es gehen nur Quellen mit 44,1 kHz.
- Alle Räume hören dasselbe, es gibt keine Raumgruppen.
