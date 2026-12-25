//! ESP-NOW als verschlüsselte Punkt-zu-Punkt-Verbindung

use common::{
    packet::WIFI_CHANNEL,
    secrets::{ESPNOW_LMK, ESPNOW_PMK},
};
use esp_idf_svc::{
    espnow::{EspNow, PeerInfo},
    eventloop::EspSystemEventLoop,
    hal::{modem::Modem, peripheral::Peripheral},
    nvs::EspDefaultNvsPartition,
    sys::{self, esp},
    wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi, WifiDeviceId},
};
use log::info;

pub struct Radio {
    pub espnow: EspNow<'static>,
    // Muss leben, solange gefunkt wird
    _wifi: BlockingWifi<EspWifi<'static>>,
}

impl Radio {
    pub fn start(
        modem: impl Peripheral<P = Modem> + 'static,
        sys_loop: EspSystemEventLoop,
        nvs: EspDefaultNvsPartition,
        own_mac: [u8; 6],
        peer_mac: [u8; 6],
    ) -> anyhow::Result<Self> {
        let mut wifi =
            BlockingWifi::wrap(EspWifi::new(modem, sys_loop.clone(), Some(nvs))?, sys_loop)?;
        // Station ohne Netzwerk. Die MAC lässt sich nur vor dem Start ändern.
        wifi.set_configuration(&Configuration::Client(ClientConfiguration::default()))?;
        wifi.wifi_mut().set_mac(WifiDeviceId::Sta, own_mac)?;
        wifi.start()?;
        esp!(unsafe {
            sys::esp_wifi_set_channel(WIFI_CHANNEL, sys::wifi_second_chan_t_WIFI_SECOND_CHAN_NONE)
        })?;

        let espnow = EspNow::take()?;
        espnow.set_pmk(ESPNOW_PMK)?;
        espnow.add_peer(PeerInfo {
            peer_addr: peer_mac,
            channel: WIFI_CHANNEL,
            ifidx: sys::wifi_interface_t_WIFI_IF_STA,
            encrypt: true,
            lmk: ESPNOW_LMK.try_into().expect("Länge prüft common/build.rs"),
            ..Default::default()
        })?;
        // Der Standard von 1 Mbit/s reicht nicht für rund 820 kbit/s Audio plus Overhead.
        let mut rate = sys::esp_now_rate_config_t {
            phymode: sys::wifi_phy_mode_t_WIFI_PHY_MODE_11G,
            rate: sys::wifi_phy_rate_t_WIFI_PHY_RATE_12M,
            ersu: false,
            dcm: false,
        };
        esp!(unsafe { sys::esp_now_set_peer_rate_config(peer_mac.as_ptr(), &mut rate) })?;

        info!("ESP-NOW bereit, Kanal {WIFI_CHANNEL}, {own_mac:02x?} -> {peer_mac:02x?}");
        Ok(Self {
            espnow,
            _wifi: wifi,
        })
    }
}
