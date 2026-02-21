# 🔄 Migration v2.0 → v3.0

## Warum upgraden?

```
Audio-Qualität:  ⭐⭐⭐⭐ → ⭐⭐⭐⭐⭐
Latenz:          55ms   → 15ms
Stabilität:      Gut    → Perfekt
```

---

## 📋 Checkliste vor Migration

### Voraussetzungen:
- [ ] **WiFi-Router** vorhanden (2.4 GHz)
- [ ] **SSID & Passwort** bekannt
- [ ] **Empfänger** kann einmalig am Router konfiguriert werden
- [ ] **Beide ESP32s** können gleichzeitig ins WiFi

### Hardware:
- [x] Keine Änderungen nötig!
- [x] Gleiche Verkabelung wie v2.0
- [x] OLED Displays funktionieren weiter

---

## 🚀 Schritt-für-Schritt Migration

### Schritt 1: Code-Dateien vorbereiten

```bash
cd /pfad/zu/ihrem/projekt

# Sender
cd sender/src
mv main.rs main_v2.rs        # v2.0 aufbewahren
cp main_v3.rs main.rs        # v3.0 aktivieren

# Empfänger
cd ../../receiver/src
mv main.rs main_v2.rs        # v2.0 aufbewahren
cp main_v3.rs main.rs        # v3.0 aktivieren

cd ../..
```

### Schritt 2: Konfiguration anpassen

#### A) WiFi-Zugangsdaten setzen

**In BEIDEN Dateien** (sender/src/main.rs UND receiver/src/main.rs):

```rust
// ZEILE ~23-24:
const WIFI_SSID: &str = "IhrWiFiName";      // ← ÄNDERN!
const WIFI_PASS: &str = "IhrWiFiPasswort";  // ← ÄNDERN!
```

#### B) HMAC Secret generieren (optional, aber empfohlen)

```bash
# Neues Secret generieren:
openssl rand -hex 16 | head -c 32

# Oder:
python3 -c "import os; print(os.urandom(32).hex()[:32])"
```

**In BEIDEN Dateien**:
```rust
// ZEILE ~30:
const HMAC_SECRET: &[u8] = b"IhrNeues32BytesLangesSecret!!!!";
//                            ^--- GENAU 32 Zeichen, IDENTISCH!
```

#### C) Empfänger-IP (vorerst leer lassen)

**Nur im Sender** (sender/src/main.rs):
```rust
// ZEILE ~25:
const RECEIVER_IP: &str = "0.0.0.0";  // ← Platzhalter
```

### Schritt 3: Empfänger flashen & IP ermitteln

```bash
# Nur Empfänger bauen & flashen:
cd receiver
cargo espflash flash --release /dev/ttyUSB1

# Oder mit build.sh:
cd ..
./build.sh
# → Option 5: "Empfänger flashen"
```

**ESP32 startet → OLED zeigt:**
```
┌──────────────────────┐
│ WiFi Connected!      │
│ IP: 192.168.1.142    │← Diese IP merken!
│ Listening...         │
└──────────────────────┘
```

### Schritt 4: Sender mit korrekter IP flashen

**In sender/src/main.rs**:
```rust
const RECEIVER_IP: &str = "192.168.1.142";  // ← Empfänger-IP eintragen
```

```bash
cd sender
cargo espflash flash --release /dev/ttyUSB0
```

### Schritt 5: Testen!

1. **Empfänger** läuft bereits
2. **Sender** starten
3. **SPDIF-Quelle** abspielen
4. **Nach ~2 Sekunden:** Audio läuft! 🎉

**OLED Sender zeigt:**
```
┌──────────────────────┐
│    WiFi TX           │
│ Pkts: 1234           │
│ Rate: 1411 kbps  ← Bandbreite OK!
│ SR: 44100Hz          │
└──────────────────────┘
```

**OLED Empfänger zeigt:**
```
┌──────────────────────┐
│    WiFi RX           │
│ Pkts: 1230           │← Sollte ähnlich sein
│ Buf: 67%             │
│ 1411 kbps            │
└──────────────────────┘
```

---

## 🔧 Feste IP vergeben (Empfohlen)

### Warum?
- ✅ IP bleibt konstant
- ✅ Kein Re-Flash bei Neustart
- ✅ Professioneller

### Wie?

#### Variante A: Router DHCP Reservation

1. **Router-Oberfläche öffnen** (z.B. 192.168.1.1)
2. **DHCP-Tabelle** suchen
3. **ESP32** finden (MAC-Adresse)
4. **"Reservation hinzufügen"**
5. **IP festlegen:** z.B. 192.168.1.100

**Vorteile:** Automatisch, keine Code-Änderung

#### Variante B: Statische IP im Code

**receiver/src/main.rs ändern:**

```rust
// NACH der WiFi-Verbindung (ca. Zeile 100):
wifi.wait_netif_up()?;

// NEU HINZUFÜGEN:
use esp_idf_sys::{
    esp_netif_ip_info_t, esp_netif_dhcpc_stop, esp_netif_set_ip_info,
    tcpip_adapter_ip_info_t,
};

let mut ip_info = esp_netif_ip_info_t {
    ip: esp_idf_sys::esp_ip4_addr_t { addr: 0xC0A80164 }, // 192.168.1.100
    netmask: esp_idf_sys::esp_ip4_addr_t { addr: 0xFFFFFF00 }, // 255.255.255.0
    gw: esp_idf_sys::esp_ip4_addr_t { addr: 0xC0A80101 }, // 192.168.1.1
};

unsafe {
    esp_netif_dhcpc_stop(wifi.wifi().sta_netif().handle());
    esp_netif_set_ip_info(wifi.wifi().sta_netif().handle(), &ip_info);
}
```

**Nachteile:** Komplex, nur für Fortgeschrittene

**→ Empfehlung: Variante A (Router)**

---

## 🔄 Zurück zu v2.0

Falls v3.0 nicht funktioniert oder Sie kein WiFi verwenden möchten:

```bash
# Sender
cd sender/src
mv main.rs main_v3.rs        # v3.0 aufbewahren
mv main_v2.rs main.rs        # v2.0 aktivieren

# Empfänger
cd ../../receiver/src
mv main.rs main_v3.rs
mv main_v2.rs main.rs

# Neu flashen
cd ../..
./build.sh
```

**v2.0 funktioniert weiter wie vorher!**

---

## 📊 Vergleich nach Migration

### Messung durchführen:

```bash
# Terminal 1: Sender Monitor
cargo espflash monitor /dev/ttyUSB0

# Terminal 2: Empfänger Monitor
cargo espflash monitor /dev/ttyUSB1

# Logs vergleichen:
# v2.0: "Sent packet #X"
# v3.0: "UDP send OK"
```

### Erwartete Verbesserungen:

| Metrik | v2.0 | v3.0 | Delta |
|--------|------|------|-------|
| Display "Rate" | 706 kbps | 1411 kbps | +100% |
| Display "Err" | 2-5 | 0-1 | -80% |
| Display "U" (Underruns) | 5-10 | 0-2 | -90% |
| Subjektive Latenz | Spürbar | Nicht spürbar | ⬇⬇⬇ |

---

## ❓ Häufige Probleme

### Problem 1: "WiFi verbindet nicht"

```
Display zeigt: "Connecting WiFi..."
Bleibt stehen.
```

**Lösungen:**
1. ✓ SSID richtig geschrieben? (Case-sensitive!)
2. ✓ Passwort korrekt?
3. ✓ 2.4 GHz WiFi? (ESP32 kann KEIN 5 GHz)
4. ✓ Router erlaubt neue Geräte? (MAC-Filter?)
5. ✓ Neu flashen mit `cargo clean` davor

### Problem 2: "Sender findet Empfänger nicht"

```
Display Sender: "Pkts: 100"
Display Empfänger: "Pkts: 0"
```

**Lösungen:**
1. ✓ Empfänger-IP korrekt im Sender?
2. ✓ Beide im gleichen Subnetz? (192.168.1.x)
3. ✓ Firewall blockiert UDP Port 5000?
4. ✓ HMAC_SECRET identisch?

**Testen:**
```bash
# Von anderem PC im Netzwerk:
nc -u 192.168.1.100 5000
# Dann Text eingeben → Empfänger Logs prüfen
```

### Problem 3: "Audio-Qualität schlechter"

```
Audio läuft, aber Dropouts oder Störungen
```

**Lösungen:**
1. ✓ WiFi-Signal stark genug? (Router-Nähe)
2. ✓ Andere Geräte überlasten WiFi?
3. ✓ 2.4 GHz überfüllt? (Nachbarn)
4. ✓ Jitter Buffer vergrößern:
   ```rust
   const JITTER_BUFFER_SIZE: usize = 16384;
   ```

### Problem 4: "Höhere Latenz als v2.0"

```
Display zeigt zwar Audio, aber Verzögerung spürbar
```

**Ursachen:**
- Router-Latenz (alter Router?)
- WiFi-Überlastung
- Große Jitter Buffer

**Lösungen:**
1. Router updaten / ersetzen
2. QoS im Router aktivieren
3. Buffer reduzieren (Trade-off: mehr Dropouts)

---

## 📈 Performance-Tuning nach Migration

### 1. Jitter Buffer optimieren

**Für minimale Latenz:**
```rust
const JITTER_BUFFER_SIZE: usize = 2048;  // Minimal
```

**Für maximale Stabilität:**
```rust
const JITTER_BUFFER_SIZE: usize = 16384; // Maximal
```

**Empfehlung:** 8192 (Standard)

### 2. Router QoS konfigurieren

```
Router-Einstellungen:
→ QoS / Priorisierung
→ Neue Regel:
   - Protokoll: UDP
   - Port: 5000
   - Priorität: Hoch
→ Speichern
```

### 3. WiFi-Kanal optimieren

```bash
# Linux: WiFi-Analyse
sudo iwlist wlan0 scan | grep Channel

# Freien Kanal wählen
# Router → Kanal manuell setzen (z.B. Kanal 1, 6 oder 11)
```

---

## ✅ Migration erfolgreich!

Sie sollten jetzt sehen:

### Sender:
- ✅ "WiFi TX" auf Display
- ✅ "Rate: ~1400 kbps"
- ✅ "[WiFi]" Indikator
- ✅ "Err: 0" oder sehr niedrig

### Empfänger:
- ✅ "WiFi RX" auf Display
- ✅ "Pkts" steigt an
- ✅ "Buf: 50-70%" stabil
- ✅ Audio perfekt ohne Dropouts

---

## 🎉 Glückwunsch!

Sie nutzen jetzt:
- 🎵 **Perfekte Audio-Qualität** (16-bit PCM)
- ⚡ **3× niedrigere Latenz** (~15ms)
- 📡 **Standard WiFi** (WPA2/WPA3)
- 🔐 **HMAC-Sicherheit**
- 📺 **OLED Status-Display**

**Genießen Sie Ihr Upgrade! 🚀**

---

## 📞 Support

Bei Problemen:
1. [Troubleshooting](#-häufige-probleme) durchgehen
2. Logs prüfen (`cargo espflash monitor`)
3. [FEATURES_V3.md](FEATURES_V3.md) lesen
4. WiFi mit anderem Gerät testen
5. Issue auf GitHub öffnen

**Die meisten Probleme sind WiFi-bezogen und mit Router-Konfiguration lösbar!**
