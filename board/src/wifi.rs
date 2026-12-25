//! Verbindung mit dem WLAN aus secrets.toml

use common::secrets::{WIFI_PASSWORD, WIFI_SSID};
use esp_idf_svc::{
    eventloop::{EspSubscription, EspSystemEventLoop, System},
    hal::{modem::Modem, peripheral::Peripheral},
    nvs::EspDefaultNvsPartition,
    sys::{self, esp},
    wifi::{AuthMethod, ClientConfiguration, Configuration, EspWifi, WifiEvent},
};
use log::{info, warn};
use std::{net::Ipv4Addr, time::Duration};

pub struct Wifi {
    pub ip: Ipv4Addr,
    // Beide müssen leben, solange die Verbindung gebraucht wird
    _wifi: EspWifi<'static>,
    _reconnect: EspSubscription<'static, System>,
}

impl Wifi {
    /// Wartet, bis eine IP-Adresse da ist. Bricht die Verbindung später ab, wird
    /// sie im Hintergrund wieder aufgebaut.
    pub fn connect(
        modem: impl Peripheral<P = Modem> + 'static,
        sys_loop: EspSystemEventLoop,
        nvs: EspDefaultNvsPartition,
    ) -> anyhow::Result<Self> {
        let mut wifi = EspWifi::new(modem, sys_loop.clone(), Some(nvs))?;
        wifi.set_configuration(&Configuration::Client(ClientConfiguration {
            ssid: WIFI_SSID.try_into().expect("Länge prüft common/build.rs"),
            password: WIFI_PASSWORD
                .try_into()
                .expect("Länge prüft common/build.rs"),
            auth_method: if WIFI_PASSWORD.is_empty() {
                AuthMethod::None
            } else {
                AuthMethod::WPA2Personal
            },
            ..Default::default()
        }))?;
        let reconnect = sys_loop.subscribe::<WifiEvent, _>(|event| {
            if matches!(event, WifiEvent::StaStarted | WifiEvent::StaDisconnected(_)) {
                info!("Verbinde mit WLAN {WIFI_SSID}");
                if let Err(e) = esp!(unsafe { sys::esp_wifi_connect() }) {
                    warn!("WLAN: {e}");
                }
            }
        })?;
        wifi.start()?;
        // Der Stromsparmodus würde Pakete bis zu 300 ms zurückhalten.
        esp!(unsafe { sys::esp_wifi_set_ps(sys::wifi_ps_type_t_WIFI_PS_NONE) })?;

        while !wifi.is_up()? {
            std::thread::sleep(Duration::from_millis(100));
        }
        let ip = wifi.sta_netif().get_ip_info()?.ip;
        info!("WLAN verbunden, IP {ip}");
        Ok(Self {
            ip,
            _wifi: wifi,
            _reconnect: reconnect,
        })
    }
}
