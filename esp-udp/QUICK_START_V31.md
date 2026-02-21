# 🚀 Quick Start v3.1 - Multi-Room in 15 Minuten

## Was Sie brauchen

### Hardware:
- 1× Sender (ESP32 + DIR9001 + OLED)
- 2-5× Empfänger (ESP32 + PCM5102 + OLED)
- WiFi-Router (2.4 GHz)
- SPDIF Audio-Quelle

### Software:
- Rust Toolchain (falls noch nicht installiert)
- 15 Minuten Zeit

---

## 📝 Schritt 1: Code vorbereiten (2 Min)

```bash
cd /pfad/zu/projekt

# Sender
cd sender/src
mv main.rs main_v30.rs      # v3.0 backup
cp main_v31.rs main.rs      # v3.1 aktivieren

# Empfänger
cd ../../receiver/src
mv main.rs main_v30.rs
cp main_v31.rs main.rs

cd ../..
```

---

## ⚙️ Schritt 2: WiFi konfigurieren (1 Min)

**In BEIDEN Dateien** (sender/src/main.rs UND receiver/src/main.rs):

```rust
// ZEILE ~23-24:
const WIFI_SSID: &str = "IhrWiFiName";     // ← ÄNDERN!
const WIFI_PASS: &str = "IhrWiFiPasswort"; // ← ÄNDERN!

// ZEILE ~32:
const HMAC_SECRET: &[u8] = b"IhrGeheimes32BytesLangesSecret!!";
//                            ^--- MUSS IN ALLEN GERÄTEN GLEICH SEIN!
```

**Das war's!** Keine IP-Adressen mehr! 🎉

---

## 🔨 Schritt 3: Bauen (3 Min)

```bash
./build.sh

# Wählen Sie:
# → 3) Beide bauen
```

**Ausgabe:**
```
[00:01:30] ✅ Sender built
[00:01:30] ✅ Receiver built
```

---

## 📲 Schritt 4: Sender flashen (2 Min)

```bash
./build.sh

# Wählen Sie:
# → 4) Sender flashen
# Port: /dev/ttyUSB0 (Ihr Sender-Port)
```

**OLED Display zeigt:**
```
┌──────────────────────┐
│  Multi-Room TX       │
│  Connecting...       │
└──────────────────────┘
```

Nach ~5 Sekunden:
```
┌──────────────────────┐
│  Multi-Room TX       │
│ Pkts:0      0kbps    │
│ Rooms:0     44100Hz  │
│ NTP mDNS             │
│    MULTICAST         │
└──────────────────────┘
```

**✅ Sender läuft!**

---

## 📻 Schritt 5: Empfänger flashen (2 Min × N)

### Empfänger 1:

```bash
./build.sh

# Wählen Sie:
# → 5) Empfänger flashen
# Port: /dev/ttyUSB1
```

**OLED Display zeigt:**
```
┌──────────────────────┐
│  Multi-Room RX       │
│  Connecting...       │
└──────────────────────┘
```

Nach ~5 Sekunden:
```
┌──────────────────────┐
│  WiFi OK             │
│  192.168.1.142       │
│  NTP: Synced         │
│  Listening...        │
└──────────────────────┘
```

Nach ~10 Sekunden (wenn Sender aktiv):
```
┌──────────────────────┐
│  Multi-Room RX       │
│ Pkts:51840  Buf:8    │
│ ████████             │
│ 1411kbps             │
│ NTP TX mDNS          │← "TX" = Sender gefunden!
└──────────────────────┘
```

### Empfänger 2, 3, 4...:

**Gleicher Prozess!** Einfach flashen und einstecken.

Keine weitere Konfiguration nötig! 🎉

---

## 🎵 Schritt 6: Testen (5 Min)

### A) Audio-Quelle anschließen

1. SPDIF-Kabel von CD-Player → DIR9001 (Sender)
2. Musik abspielen
3. **Audio läuft in ALLEN Räumen!** 🎶

### B) Status prüfen

**Sender OLED:**
```
Pkts: 51843      ← Steigt kontinuierlich
Rooms: 3         ← Anzahl Empfänger (geschätzt)
NTP mDNS         ← Beide aktiv
MULTICAST        ← Modus OK
```

**Empfänger OLED (alle):**
```
Pkts: ~51840     ← Ähnlich wie Sender
Buf: 5-10        ← Stabil
NTP TX mDNS      ← Alle aktiv
```

### C) Synchronisation testen

1. **Gehen Sie zwischen Räumen**
2. **Hören Sie genau hin**
3. **Kein Echo?** → Perfekt synchronisiert! ✅

**Toleranz:** ±1-3ms ist unhörbar

---

## ✅ Fertig!

**Sie haben jetzt:**
- ✨ Multi-Room Audio System
- 🔍 Zero-Config (mDNS)
- ⏱️ NTP-Synchronisation
- 🔐 HMAC-Sicherheit
- 📺 Live-Status auf OLEDs

**Gesamtzeit:** ~15 Minuten

---

## 🎛️ Optionale Anpassungen

### Raum-Gruppierung aktivieren

**Nur Empfänger im Wohnzimmer:**

```rust
// receiver/src/main.rs
const ROOM_ID: u32 = 1;  // Nur Raum 1
```

**Sender muss dann auch Raum senden:**
```rust
// sender/src/main.rs (Zeile ~380)
header.room_id = 1;  // Statt 0
```

### NTP-Server ändern

**Schneller Sync mit lokalem NTP:**

```rust
// In BEIDEN (Sender + Empfänger):
const NTP_SERVER: &str = "192.168.1.1"; // Ihr Router
```

### Multicast-Gruppe ändern

**Mehrere unabhängige Systeme:**

**System 1 (Erdgeschoss):**
```rust
const MULTICAST_ADDR: &str = "239.1.1.1";
```

**System 2 (Obergeschoss):**
```rust
const MULTICAST_ADDR: &str = "239.1.1.2";
```

---

## 🐛 Häufige Probleme (1-Minute-Fixes)

### Problem: "Empfänger zeigt kein TX"

**Lösung:**
```bash
# 1. Beide im gleichen WiFi?
#    → Display zeigt IP im gleichen Subnetz?

# 2. Router IGMP aktiv?
#    → Webinterface → LAN → IGMP Snooping → AN

# 3. Firewall?
#    → Router → Firewall → Multicast erlauben
```

### Problem: "Echo zwischen Räumen"

**Lösung:**
```bash
# 1. NTP synchronisiert?
#    → Display zeigt "NTP"?
#    → Warten 30 Sekunden

# 2. NTP-Server erreichbar?
ping pool.ntp.org

# 3. Lokalen NTP nutzen:
const NTP_SERVER: &str = "192.168.1.1";
```

### Problem: "Nur 1 Empfänger funktioniert"

**Lösung:**
```rust
// Alle Empfänger:
const ROOM_ID: u32 = 0;  // 0 = alle hören
const HMAC_SECRET: &[u8] = b"..."; // GLEICH in allen!
```

---

## 🎯 Nächste Schritte

### Mehr Räume hinzufügen:

1. ESP32 + PCM5102 + OLED aufbauen
2. Code flashen (gleiche Config!)
3. Einschalten → Automatisch synchronisiert!

**So einfach ist das!** 🚀

### Gehäuse bauen:

- 3D-Druck STL (falls vorhanden)
- Oder: Kunststoff-Projekt-Box
- OLED sichtbar von außen
- Anschlüsse zugänglich

### Performance optimieren:

- Buffer-Größe anpassen
- Router QoS aktivieren
- WiFi-Kanal optimieren

→ Siehe [FEATURES_V31.md](FEATURES_V31.md)

---

## 📊 Checkliste Erfolg

- [ ] Sender OLED zeigt "MULTICAST"
- [ ] Sender OLED zeigt "NTP mDNS"
- [ ] Empfänger zeigen "TX" (Sender gefunden)
- [ ] Empfänger zeigen "NTP"
- [ ] Audio läuft in allen Räumen
- [ ] Kein hörbares Echo
- [ ] Display "Pkts" steigt kontinuierlich

**Alles ✅? Glückwunsch! 🎉**

---

## 🆘 Hilfe benötigt?

1. [FEATURES_V31.md](FEATURES_V31.md) - Detaillierte Erklärungen
2. Logs prüfen: `cargo espflash monitor`
3. Router-Log checken
4. GitHub Issue öffnen

**Die meisten Probleme sind Router-IGMP-Settings!**

---

**Viel Spaß mit Ihrem Multi-Room System! 🎵🏠**
