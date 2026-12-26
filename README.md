# ESP32 Audio-Transfer

Überträgt Audio (SPDIF oder PC-Ton) drahtlos an ESP32-Empfänger mit PCM5102-DAC.

> **Stand:** Alles baut für den ESP32-S3, Protokolle und Audiologik sind auf dem PC
> getestet. **Auf echter Hardware lief noch nichts.**

## Zwei Varianten

| | [esp-now](esp-now/README.md) | [esp-udp](esp-udp/README.md) |
|---|---|---|
| Funk | ESP-NOW, ohne Router | normales WLAN |
| Audio | ADPCM, 2:1 komprimiert | PCM, unkomprimiert |
| Empfänger | 1 | bis zu 4, synchron |
| PC als Sender | nein | ja, mit [pc-client](pc-client/PYTHON_SENDER_README.md) |
| Latenz | ca. 100 ms | 150 ms plus DAC-Puffer |

## Ordner

| Ordner | Inhalt |
|---|---|
| `common/` | Protokolle, Codec, Wiedergabepuffer, auf dem PC testbar |
| `board/` | Hardware-Code beider Varianten: WLAN, ESP-NOW, I2S, Display |
| `esp-now/`, `esp-udp/` | je ein `sender` und `receiver` |
| `pc-client/` | PC als Sender für `esp-udp` |

## Einrichten

Zielboard ist das ESP32-S3-DevKitC-1 (N16R8). Die Verkabelung ist bei beiden Varianten
[gleich](esp-now/VERKABELUNG_V2.md).

```bash
cargo install espup ldproxy espflash cargo-espflash
espup install
sudo pacman -S libxml2-legacy      # nur Arch/CachyOS, für das esp-clang von ESP-IDF
source ~/export-esp.sh             # in jedem neuen Terminal

cp secrets.example.toml secrets.toml   # WLAN und Schlüssel eintragen
```

`secrets.toml` ist nicht im Git. Nach Änderungen alle Boards neu flashen.

## Bauen und testen

```bash
cargo build --release              # alle vier Programme
cargo +stable test -p common --target x86_64-unknown-linux-gnu   # Tests auf dem PC
```

- Der erste Build lädt ESP-IDF nach `.embuild/` (gut 3 GB).
- Kein `cargo update` ausführen: Neuere Versionen von `ignore`, `globset` und `aligned`
  bauen nicht mit der esp-Toolchain 1.81.
