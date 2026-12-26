# 💻 Laptop als Audio-Sender für Multi-Room System

> Ursprüngliche Ideensammlung, teils überholt (z.B. Multicast). Die aktuelle Anleitung ist
> [PYTHON_SENDER_README.md](PYTHON_SENDER_README.md).

## 🎯 Übersicht

Statt DIR9001 + ESP32-Sender können Sie **direkt vom Laptop** streamen!

```
VORHER (Hardware):
Laptop → 3.5mm → DIR9001 → ESP32 Sender → WiFi → Empfänger

JETZT (Software):
Laptop → WiFi → Empfänger (direkt!)
```

---

## ✅ Vorteile Laptop als Sender:

1. **Keine Hardware nötig** (kein DIR9001, kein Sender-ESP32)
2. **Einfacher** - nur Software installieren
3. **Flexibel** - Spotify, YouTube, etc. direkt
4. **Billiger** - spart ~30€ (DIR9001 + ESP32)
5. **Mehr Features** - Volume Control, EQ, etc.

---

## 🎵 Lösungen:

### **Option 1: Python UDP-Sender** (BESTE LÖSUNG)

Ich erstelle ein Python-Script, das:
- Audio vom Laptop aufnimmt
- In PCM umwandelt
- Via Multicast an alle Empfänger sendet
- Gleiche Verschlüsselung wie ESP32

**Vorteile:**
- ✅ Funktioniert mit JEDEM Audio (Spotify, YouTube, etc.)
- ✅ Gleiche Qualität wie Hardware
- ✅ Einfach zu bedienen
- ✅ Kostenlos

### **Option 2: Virtual Audio Cable + Stream**

- VoiceMeeter (Windows) oder BlackHole (Mac)
- Redirected Audio → Stream
- Etwas komplexer

### **Option 3: Hybrid**

- Laptop für Streaming-Dienste
- DIR9001 für CD-Player / Plattenspieler
- Beide an unterschiedlichen Multicast-Adressen

---

## 🐍 Python UDP Audio Sender

Ich erstelle jetzt ein komplettes Script für Sie!

### Funktionen:
- ✅ Nimmt Audio vom System auf
- ✅ 16-bit PCM, 44.1 kHz
- ✅ Multicast an alle Empfänger
- ✅ HMAC-Sicherheit (gleich wie ESP32)
- ✅ NTP-Timestamps für Sync
- ✅ Einfache GUI

### Installation:

```bash
# Windows / Mac / Linux:
pip install pyaudio numpy cryptography ntplib

# Optional: GUI
pip install tkinter
```

### Script läuft auf:
- Windows 10/11
- macOS
- Linux (Ubuntu, Debian, etc.)

---

## 🎮 Anwendungsfälle:

### 1. **Spotify / YouTube Multi-Room**
```
Laptop spielt Spotify
    ↓
Python Script
    ↓
WiFi Multicast
    ↓
Alle Räume gleichzeitig
```

### 2. **Gaming Audio in ganzer Wohnung**
```
Gaming PC
    ↓
System Audio
    ↓
Multi-Room Empfänger
```

### 3. **DJ / Party**
```
DJ Software (Traktor, etc.)
    ↓
Virtual Audio
    ↓
Ganze Wohnung
```

### 4. **Home Office**
```
Videokonferenz
    ↓
Audio zu anderem Raum
    ↓
Freisprechanlage
```

---

## 📊 Vergleich:

| Feature | Hardware (DIR9001) | Software (Laptop) |
|---------|-------------------|-------------------|
| **Kosten** | ~30€ | Kostenlos |
| **Setup** | Hardware verkabeln | Script starten |
| **Quellen** | Nur SPDIF | ALLES |
| **Qualität** | Perfekt | Perfekt |
| **Flexibilität** | Begrenzt | Sehr hoch |
| **Latenz** | ~15ms | ~20ms |
| **Empfehlung** | HiFi-Puristen | Alltagsnutzung |

---

## 🔧 System-Anforderungen:

### Laptop:
```
✓ WiFi 2.4 GHz
✓ Windows/Mac/Linux
✓ Python 3.8+
✓ 2 GB RAM frei
✓ CPU: Beliebig (Audio = wenig Last)
```

### Netzwerk:
```
✓ Gleich wie ESP32-Empfänger
✓ Multicast erlaubt
✓ IGMP Snooping (meist an)
```

---

## ⚙️ Konfiguration:

### Script-Einstellungen:
```python
# Gleich wie ESP32 Empfänger!
WIFI_SSID = "IhrWiFi"
MULTICAST_ADDR = "239.1.1.1"
AUDIO_PORT = 5000
HMAC_SECRET = b"IhrGeheimes32BytesLangesSecret!!"
SAMPLE_RATE = 44100
```

### Audio-Routing:

**Windows:**
```
1. Rechtsklick Lautsprecher-Icon
2. "Sounds" → "Aufnahme"
3. "Stereo Mix" aktivieren
4. Als Standard setzen
```

**macOS:**
```
1. BlackHole installieren (kostenlos)
2. Audio MIDI Setup
3. Multi-Output Device erstellen
4. BlackHole + Lautsprecher
```

**Linux:**
```
1. PulseAudio Monitor
2. pavucontrol installieren
3. Monitor-Source nutzen
```

---

## 🎯 Empfehlung:

### **Hybrid-System** (BESTE LÖSUNG):

```
Option A: Laptop-Streaming
├─ Spotify, YouTube, Gaming
├─ Python Script
├─ Multicast: 239.1.1.1
└─ Alltags-Nutzung

Option B: Hardware-Sender
├─ CD-Player, Plattenspieler
├─ DIR9001 + ESP32
├─ Multicast: 239.1.1.2
└─ HiFi-Nutzung

Empfänger hören:
└─ Wählbar welche Gruppe
```

---

## 💡 Praktisches Beispiel:

### Wochenende Party:

```
1. Script starten: python audio_sender.py
2. Spotify öffnen
3. Playlist abspielen
4. Automatisch in ALLEN Räumen!
```

### Kein Installation, kein Pairing, keine App!

---

## 📱 Erweiterungen:

### Web-Interface (optional):
```python
# Flask Web-Server hinzufügen
http://laptop.local:8080
  ↓
┌─────────────────┐
│ Room Selection  │
│ □ Wohnzimmer   │
│ ☑ Küche        │
│ ☑ Schlafzimmer │
│                 │
│ [Start Stream] │
└─────────────────┘
```

### Mobile App (zukünftig):
```
Android/iOS App
    ↓
Gleiche UDP-Pakete
    ↓
Multi-Room ohne PC
```

---

## 🎵 Audio-Qualität:

```
Laptop:
├─ 44.1 kHz, 16-bit
├─ PCM (unkomprimiert)
├─ Gleiche Qualität wie DIR9001
└─ Nur durch Laptop-Soundkarte limitiert

Typische Laptop-Soundkarte:
├─ SNR: ~95 dB
├─ THD+N: <0.01%
└─ Mehr als ausreichend!
```

---

## 🚀 Schnellstart:

### In 5 Minuten:

```bash
# 1. Script herunterladen (erstelle ich gleich)
# 2. Konfigurieren:
nano audio_sender.py
# → HMAC_SECRET eintragen

# 3. Starten:
python audio_sender.py

# 4. Audio abspielen
# → Läuft automatisch in allen Räumen!
```

---

## ⚠️ Limitierungen:

### Was NICHT geht:
```
❌ DRM-geschütztes Audio (manche Streaming-Dienste)
❌ Sehr niedrige Latenz (<10ms) für Gaming
❌ Multiple simultane Streams (nur 1 Quelle)
```

### Was GEHT:
```
✅ Spotify, YouTube, Soundcloud
✅ Lokale Musik-Dateien
✅ Browser-Audio
✅ Gaming (mit ~20ms Latenz OK)
✅ System-Sounds
✅ Videokonferenzen
```

---

## 💰 Kostenersparnis:

### Hardware-Sender:
```
ESP32-S3:  12€
DIR9001:   12€
OLED:       5€
Kabel:      5€
──────────────
TOTAL:     34€
```

### Software-Sender:
```
Python:    Kostenlos
Script:    Kostenlos
──────────────
TOTAL:     0€

ERSPARNIS: 34€! 💰
```

---

## 🎯 Meine Empfehlung:

### Für Sie:

```
STARTEN SIE mit Laptop-Streaming!

1. Empfänger bauen (wie geplant)
2. Python-Script nutzen
3. Spotify/YouTube direkt streamen
4. Testen ob es Ihnen reicht

Falls später gewünscht:
5. DIR9001 + Sender-ESP32 hinzufügen
6. Für analoge Quellen (Plattenspieler)
```

---

## 📝 Zusammenfassung:

**JA! Laptop als Sender ist:**
- ✅ Möglich
- ✅ Einfacher als Hardware
- ✅ Billiger (0€ statt 34€)
- ✅ Flexibler (alle Audio-Quellen)
- ✅ Gleiche Qualität
- ✅ Empfohlen für Alltag

**Nur Empfänger kaufen:**
- 3× ESP32-S3 (~36€)
- 3× PCM5102 (~18€)
- 3× OLED (~15€)
```
= ~69€ für 3-Raum System!
```

**Statt 118€ mit Hardware-Sender!**

---

Soll ich jetzt das **Python Audio-Sender Script** für Sie erstellen? 🐍
