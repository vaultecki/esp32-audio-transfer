#!/usr/bin/env python3
"""Schickt Ton vom PC an die Empfänger aus esp-udp.

Spricht dasselbe Protokoll wie der ESP32-Sender, beschrieben in common/src/udp.rs.
Die Empfänger melden sich selbst an, es muss keine Adresse eingetragen werden.
"""

import argparse
import array
import hashlib
import hmac
import math
import os
import queue
import socket
import struct
import sys
import threading
import time
import tomllib
from pathlib import Path

PORT = 5000
SAMPLE_RATE = 44100
FRAMES_PER_PACKET = 352
FRAME_US = 1e6 / SAMPLE_RATE
TIMEOUT_US = 5_000_000
MAX_LISTENERS = 4

TYPE_JOIN, TYPE_WELCOME, TYPE_AUDIO = 1, 2, 3
HMAC_LEN = 16
JOIN = struct.Struct("<BQ")  # Typ, Uhr des Empfängers
WELCOME = struct.Struct("<BQQQ")  # Typ, Uhr des Empfängers, eigene Uhr, Session
AUDIO = struct.Struct("<BQIQ")  # Typ, Session, Sequenz, Aufnahmezeit


def now_us():
    return time.monotonic_ns() // 1000


def load_key():
    root = Path(__file__).resolve().parent.parent
    path = root / "secrets.toml"
    if not path.exists():
        path = root / "secrets.example.toml"
        print("Warnung: secrets.toml fehlt, benutze die Beispielwerte", file=sys.stderr)
    return tomllib.loads(path.read_text(encoding="utf-8"))["audio_key"].encode()


class Sender:
    def __init__(self, key):
        self.key = key
        self.session = int.from_bytes(os.urandom(8), "little")
        self.sequence = 0
        self.next_time = None
        self.listeners = {}
        self.lock = threading.Lock()
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(("0.0.0.0", PORT))
        threading.Thread(target=self._answer_joins, daemon=True).start()

    def _seal(self, body):
        return body + hmac.digest(self.key, body, hashlib.sha256)[:HMAC_LEN]

    def _open(self, packet):
        body, tag = packet[:-HMAC_LEN], packet[-HMAC_LEN:]
        expected = hmac.digest(self.key, body, hashlib.sha256)[:HMAC_LEN]
        return body if hmac.compare_digest(tag, expected) else None

    def _answer_joins(self):
        while True:
            try:
                packet, addr = self.sock.recvfrom(2048)
            except OSError:
                # Windows meldet hier, wenn ein Empfänger verschwunden ist
                time.sleep(0.01)
                continue
            now = now_us()
            body = self._open(packet)
            if body is None or len(body) != JOIN.size or body[0] != TYPE_JOIN:
                continue
            _, sent_at = JOIN.unpack(body)
            with self.lock:
                self._expire(now)
                if addr not in self.listeners:
                    if len(self.listeners) >= MAX_LISTENERS:
                        continue
                    print(f"Neuer Empfänger: {addr[0]}")
                self.listeners[addr] = now
            reply = WELCOME.pack(TYPE_WELCOME, sent_at, now, self.session)
            try:
                self.sock.sendto(self._seal(reply), addr)
            except OSError as e:
                print(f"Antwort an {addr[0]}: {e}", file=sys.stderr)

    def _expire(self, now):
        for addr, seen in list(self.listeners.items()):
            if now - seen >= TIMEOUT_US:
                print(f"Empfänger weg: {addr[0]}")
                del self.listeners[addr]

    def send(self, pcm, captured_at):
        """Schickt FRAMES_PER_PACKET Frames, die bei captured_at fertig aufgenommen waren."""
        measured = captured_at - FRAMES_PER_PACKET * FRAME_US
        # Zittern glätten, aber der wahren Abtastrate folgen
        if self.next_time is None or abs(measured - self.next_time) >= 50_000:
            self.next_time = max(measured, 0)
        else:
            self.next_time += (measured - self.next_time) * 0.02
        header = AUDIO.pack(TYPE_AUDIO, self.session, self.sequence, int(self.next_time))
        self.sequence = (self.sequence + 1) & 0xFFFFFFFF
        self.next_time += FRAMES_PER_PACKET * FRAME_US

        packet = self._seal(header + pcm)
        with self.lock:
            self._expire(now_us())
            targets = list(self.listeners)
        for addr in targets:
            try:
                self.sock.sendto(packet, addr)
            except OSError as e:
                print(f"Senden an {addr[0]}: {e}", file=sys.stderr)


def tone():
    """Testton: 440 Hz links, 660 Hz rechts"""
    start, n = now_us(), 0
    while True:
        pcm = array.array("h")
        for i in range(n, n + FRAMES_PER_PACKET):
            for freq in (440, 660):
                pcm.append(int(8000 * math.sin(math.tau * freq * i / SAMPLE_RATE)))
        if sys.byteorder == "big":
            pcm.byteswap()
        n += FRAMES_PER_PACKET
        done = start + n * FRAME_US
        time.sleep(max(0, (done - now_us()) / 1e6))
        yield pcm.tobytes(), done


def import_pyaudio():
    try:
        import pyaudio
    except ImportError:
        sys.exit("PyAudio fehlt: pip install pyaudio (oder --tone für einen Testton)")
    return pyaudio


def capture(device):
    """Nimmt von einem Audiogerät auf"""
    pyaudio = import_pyaudio()
    blocks = queue.Queue(maxsize=50)

    def callback(data, _frames, _time, _status):
        try:
            blocks.put_nowait((data, now_us()))
        except queue.Full:
            pass  # Kommt nur vor, wenn der PC völlig überlastet ist
        return None, pyaudio.paContinue

    stream = pyaudio.PyAudio().open(
        format=pyaudio.paInt16,
        channels=2,
        rate=SAMPLE_RATE,
        input=True,
        input_device_index=device,
        frames_per_buffer=FRAMES_PER_PACKET,
        stream_callback=callback,
    )
    while stream.is_active():
        try:
            yield blocks.get(timeout=1)
        except queue.Empty:
            pass


def list_devices():
    audio = import_pyaudio().PyAudio()
    for i in range(audio.get_device_count()):
        info = audio.get_device_info_by_index(i)
        if info["maxInputChannels"] >= 2:
            print(f"{i:3}: {info['name']}")


def main():
    parser = argparse.ArgumentParser(description="Ton vom PC an ESP32-Empfänger schicken")
    parser.add_argument("--list", action="store_true", help="Aufnahmegeräte anzeigen")
    parser.add_argument("--device", type=int, help="Nummer des Aufnahmegeräts")
    parser.add_argument("--tone", action="store_true", help="Testton statt Aufnahme")
    args = parser.parse_args()
    if args.list:
        return list_devices()

    source = tone() if args.tone else capture(args.device)
    sender = Sender(load_key())
    print(f"Warte auf Empfänger an UDP-Port {PORT}, Ende mit Strg+C")
    try:
        for pcm, captured_at in source:
            sender.send(pcm, captured_at)
    except KeyboardInterrupt:
        print()


if __name__ == "__main__":
    main()
