# PC als Audio-Sender

Schickt den Ton vom PC an die Empfänger aus [esp-udp](../esp-udp/README.md). Die Empfänger
finden den PC von selbst.

## Einrichten

- Python ab 3.11
- PyAudio, für den Testton nicht nötig:
  - **Arch/CachyOS:** `sudo pacman -S python-pyaudio`
  - **Debian/Ubuntu:** `sudo apt install python3-pyaudio`
  - **macOS:** `brew install portaudio && pip install pyaudio`
  - **Windows:** `pip install pyaudio`
- `secrets.toml` im Hauptordner, dieselbe wie für die Boards (siehe [Haupt-README](../README.md)).
  Der Client braucht daraus nur `audio_key`.
- In der Firewall eingehend UDP-Port 5000 erlauben

## Benutzen

```bash
python3 audio_sender.py --tone        # Testton: 440 Hz links, 660 Hz rechts
python3 audio_sender.py --list        # Aufnahmegeräte anzeigen
python3 audio_sender.py --device 5    # dieses Gerät senden
```

Ohne `--device` wird das Standardgerät benutzt, das ist oft das Mikrofon.

## Den Ton des PCs aufnehmen

- **Linux (PipeWire/PulseAudio):** Mit `--list` die Nummer des Geräts `pulse` nachsehen und damit
  den Monitor der aktuellen Ausgabe aufnehmen, hier Nummer 6:
  ```bash
  # bash, zsh
  PULSE_SOURCE=$(pactl get-default-sink).monitor python3 audio_sender.py --device 6
  # fish
  env PULSE_SOURCE=(pactl get-default-sink).monitor python3 audio_sender.py --device 6
  ```
  Alternativ den Sender normal starten und in `pavucontrol` unter „Aufnahme“ den Monitor wählen.
  Meldungen wie „Cannot connect to server“ sind harmlos, PyAudio sucht dabei nach JACK.
- **Windows:** In den Sound-Einstellungen unter „Aufnahme“ den „Stereomix“ aktivieren.
- **macOS:** [BlackHole](https://existential.audio/blackhole/) installieren und als Ausgabe wählen.

Der Ton kommt gut 150 ms verzögert an. Für Musik ist das egal, für Videos und Spiele stört es.
