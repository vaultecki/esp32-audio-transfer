#!/bin/bash

# SPDIF Audio Streaming - Build Script
# =====================================

set -e

cd "$(dirname "$0")"

# Überschreibbar, z.B.: SENDER_PORT=/dev/ttyACM0 ./build.sh
SENDER_PORT="${SENDER_PORT:-/dev/ttyUSB0}"
RECEIVER_PORT="${RECEIVER_PORT:-/dev/ttyUSB1}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

echo -e "${GREEN}================================${NC}"
echo -e "${GREEN}SPDIF Audio Streaming Builder${NC}"
echo -e "${GREEN}================================${NC}"
echo ""

# Funktion für Menü
show_menu() {
    echo "Wählen Sie eine Option:"
    echo "1) Sender bauen"
    echo "2) Empfänger bauen"
    echo "3) Beide bauen"
    echo "4) Sender flashen"
    echo "5) Empfänger flashen"
    echo "6) Beide flashen"
    echo "7) Sender Monitor"
    echo "8) Empfänger Monitor"
    echo "9) Clean all"
    echo "t) Sender mit Testton flashen (ohne SPDIF)"
    echo "0) Beenden"
    echo ""
}

# Funktion: Sender bauen
build_sender() {
    echo -e "${YELLOW}Building Sender...${NC}"
    cd sender
    cargo build --release
    cd ..
    echo -e "${GREEN}✓ Sender built successfully${NC}"
    echo ""
}

# Funktion: Empfänger bauen
build_receiver() {
    echo -e "${YELLOW}Building Receiver...${NC}"
    cd receiver
    cargo build --release
    cd ..
    echo -e "${GREEN}✓ Receiver built successfully${NC}"
    echo ""
}

# Funktion: Sender flashen
flash_sender() {
    echo -e "${YELLOW}Flashing Sender to ${SENDER_PORT}...${NC}"
    cd sender
    cargo espflash flash --release --port ${SENDER_PORT}
    cd ..
    echo -e "${GREEN}✓ Sender flashed successfully${NC}"
    echo ""
}

# Funktion: Sender mit Testton flashen
flash_tone() {
    echo -e "${YELLOW}Flashing Testton-Sender to ${SENDER_PORT}...${NC}"
    cd sender
    cargo espflash flash --release --features tone --port ${SENDER_PORT}
    cd ..
    echo -e "${GREEN}✓ Testton-Sender flashed successfully${NC}"
    echo ""
}

# Funktion: Empfänger flashen
flash_receiver() {
    echo -e "${YELLOW}Flashing Receiver to ${RECEIVER_PORT}...${NC}"
    cd receiver
    cargo espflash flash --release --port ${RECEIVER_PORT}
    cd ..
    echo -e "${GREEN}✓ Receiver flashed successfully${NC}"
    echo ""
}

# Funktion: Sender Monitor
monitor_sender() {
    echo -e "${YELLOW}Starting Sender Monitor on ${SENDER_PORT}...${NC}"
    echo -e "${YELLOW}Press Ctrl+C to exit${NC}"
    echo ""
    cd sender
    cargo espflash monitor --port ${SENDER_PORT}
    cd ..
}

# Funktion: Empfänger Monitor
monitor_receiver() {
    echo -e "${YELLOW}Starting Receiver Monitor on ${RECEIVER_PORT}...${NC}"
    echo -e "${YELLOW}Press Ctrl+C to exit${NC}"
    echo ""
    cd receiver
    cargo espflash monitor --port ${RECEIVER_PORT}
    cd ..
}

# Funktion: Clean
clean_all() {
    echo -e "${YELLOW}Cleaning all build artifacts...${NC}"
    cargo clean
    echo -e "${GREEN}✓ Cleaned${NC}"
    echo ""
}

# Hauptschleife
while true; do
    show_menu
    read -p "Ihre Wahl: " choice
    echo ""
    
    case $choice in
        1)
            build_sender
            ;;
        2)
            build_receiver
            ;;
        3)
            build_sender
            build_receiver
            ;;
        4)
            flash_sender
            ;;
        5)
            flash_receiver
            ;;
        6)
            flash_sender
            flash_receiver
            ;;
        7)
            monitor_sender
            ;;
        8)
            monitor_receiver
            ;;
        9)
            clean_all
            ;;
        t)
            flash_tone
            ;;
        0)
            echo -e "${GREEN}Auf Wiedersehen!${NC}"
            exit 0
            ;;
        *)
            echo -e "${RED}Ungültige Eingabe${NC}"
            echo ""
            ;;
    esac
done
