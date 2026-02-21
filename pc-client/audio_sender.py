#!/usr/bin/env python3
"""
Multi-Room Audio Sender for Laptop
Sends audio from system to ESP32 receivers via UDP Multicast

Compatible with ESP32 v3.1 receivers
"""

import pyaudio
import socket
import struct
import time
import hmac
import hashlib
import threading
from queue import Queue

# ==================== CONFIGURATION ====================
# MUST MATCH ESP32 RECEIVER SETTINGS!

MULTICAST_ADDR = "239.1.1.1"
AUDIO_PORT = 5000
HMAC_SECRET = b"IhrGeheimesSecret32BytesHier!!!"  # 32 bytes!

SAMPLE_RATE = 44100
CHANNELS = 2
CHUNK_SIZE = 512  # Samples per packet
FORMAT = pyaudio.paInt16  # 16-bit PCM

# =======================================================

class AudioSender:
    def __init__(self):
        self.running = False
        self.sequence = 0
        self.audio_queue = Queue(maxsize=10)
        
        # UDP Multicast Socket
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_TTL, 32)
        
        # PyAudio
        self.audio = pyaudio.PyAudio()
        
        print(f"🎵 Multi-Room Audio Sender")
        print(f"📡 Multicast: {MULTICAST_ADDR}:{AUDIO_PORT}")
        print(f"🔐 HMAC: Enabled")
        print(f"🎼 Format: {SAMPLE_RATE}Hz, 16-bit, Stereo")
        print()
        
    def list_audio_devices(self):
        """List available audio input devices"""
        print("Available Audio Devices:")
        print("-" * 60)
        for i in range(self.audio.get_device_count()):
            info = self.audio.get_device_info_by_index(i)
            if info['maxInputChannels'] > 0:
                print(f"{i}: {info['name']}")
                print(f"   Channels: {info['maxInputChannels']}")
                print(f"   Sample Rate: {int(info['defaultSampleRate'])} Hz")
                print()
        print("-" * 60)
        
    def create_packet(self, audio_data):
        """Create UDP packet with header + audio data"""
        # Get timestamp (microseconds since epoch)
        timestamp = int(time.time() * 1_000_000)
        
        # Audio Packet Header (same as ESP32)
        # struct AudioPacketHeader {
        #     uint32_t magic;
        #     uint32_t sequence;
        #     uint64_t ntp_timestamp;
        #     uint16_t samples_count;
        #     uint16_t sample_rate;
        #     uint8_t channels;
        #     uint8_t bit_depth;
        #     uint16_t flags;
        #     uint32_t room_id;
        #     uint8_t hmac[32];
        # }
        
        samples_count = len(audio_data) // (CHANNELS * 2)  # 2 bytes per sample
        
        # Pack header (without HMAC)
        header = struct.pack(
            '<IIQHHHBBHI',
            0x41554449,      # magic "AUDI"
            self.sequence,   # sequence
            timestamp,       # ntp_timestamp
            samples_count,   # samples_count
            SAMPLE_RATE,     # sample_rate
            CHANNELS,        # channels
            16,              # bit_depth
            0x0001,          # flags (multi-room)
            0,               # room_id (0 = all rooms)
        )
        
        # Calculate HMAC-SHA256
        h = hmac.new(HMAC_SECRET, digestmod=hashlib.sha256)
        h.update(header)
        h.update(audio_data)
        hmac_digest = h.digest()
        
        # Complete packet
        packet = header + hmac_digest + audio_data
        
        self.sequence = (self.sequence + 1) & 0xFFFFFFFF
        
        return packet
        
    def audio_callback(self, in_data, frame_count, time_info, status):
        """PyAudio callback - captures audio"""
        if status:
            print(f"⚠️  Audio status: {status}")
            
        # Put audio data in queue for sender thread
        try:
            self.audio_queue.put_nowait(in_data)
        except:
            pass  # Queue full, drop frame
            
        return (None, pyaudio.paContinue)
        
    def sender_thread(self):
        """Thread that sends audio packets"""
        packets_sent = 0
        last_stats = time.time()
        
        while self.running:
            try:
                # Get audio data from queue
                audio_data = self.audio_queue.get(timeout=0.1)
                
                # Create and send packet
                packet = self.create_packet(audio_data)
                self.sock.sendto(packet, (MULTICAST_ADDR, AUDIO_PORT))
                
                packets_sent += 1
                
                # Stats every second
                if time.time() - last_stats >= 1.0:
                    kbps = (packets_sent * len(packet) * 8) / 1000
                    print(f"📊 Sent: {packets_sent} pkts/s, ~{kbps:.0f} kbps")
                    packets_sent = 0
                    last_stats = time.time()
                    
            except Exception as e:
                if self.running:
                    print(f"❌ Send error: {e}")
                    
    def start(self, device_index=None):
        """Start streaming audio"""
        try:
            # Open audio stream
            self.stream = self.audio.open(
                format=FORMAT,
                channels=CHANNELS,
                rate=SAMPLE_RATE,
                input=True,
                input_device_index=device_index,
                frames_per_buffer=CHUNK_SIZE,
                stream_callback=self.audio_callback
            )
            
            # Start sender thread
            self.running = True
            self.send_thread = threading.Thread(target=self.sender_thread)
            self.send_thread.start()
            
            # Start audio stream
            self.stream.start_stream()
            
            print("✅ Streaming started!")
            print("🎵 Play audio on your system...")
            print("Press Ctrl+C to stop")
            print()
            
            # Keep running
            while self.running:
                time.sleep(0.1)
                
        except KeyboardInterrupt:
            print("\n⏹️  Stopping...")
            self.stop()
            
        except Exception as e:
            print(f"❌ Error: {e}")
            self.stop()
            
    def stop(self):
        """Stop streaming"""
        self.running = False
        
        if hasattr(self, 'stream'):
            self.stream.stop_stream()
            self.stream.close()
            
        if hasattr(self, 'send_thread'):
            self.send_thread.join()
            
        self.audio.terminate()
        self.sock.close()
        
        print("✅ Stopped")


def main():
    sender = AudioSender()
    
    # List available devices
    sender.list_audio_devices()
    
    # Select device
    print("Select audio input device:")
    print("  - Use 'Stereo Mix' (Windows)")
    print("  - Use 'BlackHole' (macOS)")
    print("  - Use 'Monitor' (Linux)")
    print()
    
    try:
        device_input = input("Device number (or Enter for default): ").strip()
        device_index = int(device_input) if device_input else None
    except ValueError:
        device_index = None
        
    print()
    
    # Start streaming
    sender.start(device_index)


if __name__ == "__main__":
    main()
