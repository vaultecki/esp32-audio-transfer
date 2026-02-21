# 🐍 Python Audio Sender - Installationsanleitung

## 📋 Schnellstart

### 1. Python installieren (falls nicht vorhanden)

**Windows:**
```
https://www.python.org/downloads/
→ "Add Python to PATH" ✓ anhaken
```

**macOS:**
```bash
brew install python3
```

**Linux:**
```bash
sudo apt install python3 python3-pip
```

### 2. Dependencies installieren

```bash
pip install pyaudio
```

**Falls PyAudio-Fehler (Windows):**
```bash
# Alternativ pre-built wheel:
pip install pipwin
pipwin install pyaudio
```

**macOS:**
```bash
brew install portaudio
pip install pyaudio
```

**Linux:**
```bash
sudo apt install portaudio19-dev python3-pyaudio
pip install pyaudio
```

### 3. Konfiguration

**Öffnen Sie `audio_sender.py` und ändern Sie:**

```python
# ZEILE 15-16:
MULTICAST_ADDR = "239.1.1.1"  # Gleich wie ESP32!
AUDIO_PORT = 5000             # Gleich wie ESP32!

# ZEILE 17 (WICHTIG!):
HMAC_SECRET = b"IhrGeheimesSecret32BytesHier!!!"
#              ^--- MUSS GENAU GLEICH SEIN WIE IN ESP32!
```

### 4. Audio-Routing einrichten

#### Windows 10/11:

1. **Rechtsklick auf Lautsprecher-Icon** (Taskleiste)
2. **"Sounds"** → **"Aufnahme"** Tab
3. **Rechtsklick** in leeren Bereich → **"Deaktivierte Geräte anzeigen"**
4. **"Stereo Mix"** → Rechtsklick → **"Aktivieren"**
5. **"Stereo Mix"** → Rechtsklick → **"Als Standardgerät festlegen"**

**Fertig!** Alles was Sie hören, wird jetzt gestreamt.

#### macOS:

1. **BlackHole installieren:**
   ```bash
   brew install blackhole-2ch
   ```
   Oder von: https://existential.audio/blackhole/

2. **Audio MIDI Setup öffnen** (Programme → Dienstprogramme)

3. **"+" unten links** → **"Aggregiertes Gerät erstellen"**

4. **Häkchen bei:**
   - ✓ Built-in Output (Ihre Lautsprecher)
   - ✓ BlackHole 2ch

5. **In Systemeinstellungen → Ton:**
   - Ausgabe: Aggregiertes Gerät
   - Eingabe: BlackHole 2ch

**Fertig!**

#### Linux (PulseAudio):

```bash
# Monitor aktivieren (automatisch vorhanden)
# Nichts zu tun!
```

### 5. Script starten

```bash
python audio_sender.py
```

**Ausgabe:**
```
🎵 Multi-Room Audio Sender
📡 Multicast: 239.1.1.1:5000
🔐 HMAC: Enabled
🎼 Format: 44100Hz, 16-bit, Stereo

Available Audio Devices:
------------------------------------------------------------
0: Mikrofon
   Channels: 2
   Sample Rate: 44100 Hz

1: Stereo Mix
   Channels: 2
   Sample Rate: 44100 Hz

2: Line In
   Channels: 2
   Sample Rate: 44100 Hz
------------------------------------------------------------

Select audio input device:
  - Use 'Stereo Mix' (Windows)
  - Use 'BlackHole' (macOS)
  - Use 'Monitor' (Linux)

Device number (or Enter for default): 1

✅ Streaming started!
🎵 Play audio on your system...
Press Ctrl+C to stop

📊 Sent: 86 pkts/s, ~1411 kbps
📊 Sent: 86 pkts/s, ~1411 kbps
```

### 6. Audio abspielen

- **Spotify** öffnen → Musik abspielen
- **YouTube** im Browser
- **Lokale MP3s** in VLC
- **Gaming**

**→ Läuft automatisch in ALLEN Empfänger-Räumen!** 🎵

---

## 🔧 Troubleshooting

### Problem: "No module named 'pyaudio'"

```bash
pip install pyaudio

# Falls Fehler auf Windows:
pip install pipwin
pipwin install pyaudio
```

### Problem: "Kein Audio-Gerät gefunden"

**Windows:**
- Stereo Mix aktivieren (siehe oben)

**macOS:**
- BlackHole installieren (siehe oben)

**Linux:**
- `pavucontrol` installieren
- Monitor-Source prüfen

### Problem: "Permission denied"

**Linux:**
```bash
sudo usermod -a -G audio $USER
# Neu anmelden
```

### Problem: "Empfänger empfangen nichts"

1. **HMAC_SECRET prüfen:**
   - Muss EXAKT gleich sein wie in ESP32!
   - Genau 32 Zeichen

2. **Multicast-Adresse prüfen:**
   - Gleich wie ESP32: `239.1.1.1`

3. **Router IGMP:**
   - IGMP Snooping aktiviert?

4. **Firewall:**
   - UDP Port 5000 erlauben
   - Multicast erlauben

---

## 📊 Performance

**Typisch:**
```
Packets: ~86 pkts/s
Bandbreite: ~1411 kbps
CPU-Last: <5%
RAM: ~50 MB
Latenz: ~20ms
```

**Laptop-Anforderungen:**
```
CPU: Beliebig (minimal Last)
RAM: 2 GB frei
WiFi: 2.4 GHz
OS: Windows/macOS/Linux
```

---

## 🎯 Anwendungsfälle

### ✅ Funktioniert mit:
- Spotify
- YouTube
- Netflix (ohne DRM)
- Lokale Musikdateien
- VLC, iTunes, etc.
- Gaming
- Videokonferenzen
- Browser-Audio
- System-Sounds

### ⚠️ Einschränkungen:
- Manche DRM-geschützte Streams (Netflix app)
- Sehr niedrige Latenz für Rhythm-Games
- Simultane mehrere Quellen

---

## 💡 Tipps

### Auto-Start (Windows):

1. **Batch-Datei erstellen** `start_sender.bat`:
   ```batch
   @echo off
   cd C:\Pfad\zu\script
   python audio_sender.py
   pause
   ```

2. **Verknüpfung in Autostart-Ordner:**
   - `Win+R` → `shell:startup`
   - Verknüpfung zu `.bat` erstellen

### System-Tray Icon (optional):

```python
# Erweiterung mit pystray
pip install pystray pillow

# Icon in System Tray
# On/Off Button
# Volume Control
```

### Web-Interface (optional):

```python
# Flask hinzufügen
pip install flask

# Browser-Steuerung:
# http://localhost:5000
```

---

## 🔄 Vergleich Hardware vs Software

| Feature | Hardware (DIR9001) | Software (Laptop) |
|---------|-------------------|-------------------|
| **Kosten** | 34€ | 0€ |
| **Setup** | Verkabeln | Script starten |
| **Quellen** | Nur SPDIF | ALLES |
| **Qualität** | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ |
| **Flexibilität** | Begrenzt | Sehr hoch |
| **Standalone** | ✅ | ❌ (Laptop nötig) |
| **Streaming** | ❌ | ✅ (Spotify, etc.) |

---

## 📝 Zusammenfassung

**Python Audio Sender ist perfekt für:**
- ✅ Streaming-Dienste (Spotify, YouTube)
- ✅ Alltags-Nutzung
- ✅ Budget-bewusste Setups
- ✅ Flexible Audio-Quellen
- ✅ Gaming

**Hardware-Sender (DIR9001) ist besser für:**
- ✅ Standalone-Betrieb (ohne PC)
- ✅ Analoge Quellen (Plattenspieler)
- ✅ HiFi-Puristen
- ✅ 24/7 Betrieb

**Meine Empfehlung:**
```
Starten mit Python-Script
    ↓
Testen ob ausreichend
    ↓
Falls gewünscht: Hardware ergänzen
```

---

## 🎵 Viel Erfolg!

**Bei Fragen:**
1. Logs prüfen
2. HMAC_SECRET vergleichen
3. Audio-Gerät korrekt?
4. Firewall-Einstellungen

**Genießen Sie Ihr Multi-Room System! 🏠🎶**
