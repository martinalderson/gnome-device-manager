//! Network interfaces via NetworkManager DBus.
//!
//! Per-interface DBus calls are kept minimal: identity, current state, MAC,
//! MTU, driver, and (for Wi-Fi) the active SSID if there is one.

use async_trait::async_trait;
use zbus::{proxy, zvariant::OwnedObjectPath, Connection};

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, PillTone, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct NetworkProvider;

#[async_trait]
impl DeviceProvider for NetworkProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Network
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        let conn = Connection::system()
            .await
            .map_err(|e| Error::DBus(format!("system bus: {e}")))?;
        let nm = NetworkManagerProxy::new(&conn).await.map_err(|e| {
            tracing::warn!(?e, "NetworkManager not reachable");
            Error::Unavailable("NetworkManager")
        })?;
        let paths = nm
            .get_devices()
            .await
            .map_err(|e| Error::DBus(format!("GetDevices: {e}")))?;

        let mut devices = Vec::new();
        for path in paths {
            match DeviceProxy::builder(&conn).path(path.clone()) {
                Ok(builder) => match builder.build().await {
                    Ok(dev) => match read_device(&conn, &dev, path.as_str()).await {
                        Ok(Some(d)) => devices.push(d),
                        Ok(None) => {}
                        Err(e) => tracing::warn!(?path, "skip device: {e}"),
                    },
                    Err(e) => tracing::warn!(?path, "build proxy: {e}"),
                },
                Err(e) => tracing::warn!(?path, "invalid path: {e}"),
            }
        }

        // Sort: physical interfaces first, then virtual; alphabetic within group.
        devices.sort_by(|a, b| {
            let a_virt = a.subtitle.as_deref().map_or(false, is_virtual_kind);
            let b_virt = b.subtitle.as_deref().map_or(false, is_virtual_kind);
            a_virt.cmp(&b_virt).then_with(|| a.name.cmp(&b.name))
        });
        Ok(devices)
    }
}

#[proxy(
    interface = "org.freedesktop.NetworkManager",
    default_service = "org.freedesktop.NetworkManager",
    default_path = "/org/freedesktop/NetworkManager"
)]
trait NetworkManager {
    fn get_devices(&self) -> zbus::Result<Vec<OwnedObjectPath>>;
}

#[proxy(
    interface = "org.freedesktop.NetworkManager.Device",
    default_service = "org.freedesktop.NetworkManager"
)]
trait Device {
    #[zbus(property)]
    fn interface(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn driver(&self) -> zbus::Result<String>;
    #[zbus(property, name = "DeviceType")]
    fn device_type(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn state(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn mtu(&self) -> zbus::Result<u32>;
    #[zbus(property, name = "HwAddress")]
    fn hw_address(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn managed(&self) -> zbus::Result<bool>;
}

#[proxy(
    interface = "org.freedesktop.NetworkManager.Device.Wireless",
    default_service = "org.freedesktop.NetworkManager"
)]
trait Wireless {
    #[zbus(property, name = "ActiveAccessPoint")]
    fn active_access_point(&self) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "org.freedesktop.NetworkManager.AccessPoint",
    default_service = "org.freedesktop.NetworkManager"
)]
trait AccessPoint {
    #[zbus(property)]
    fn ssid(&self) -> zbus::Result<Vec<u8>>;
    #[zbus(property)]
    fn strength(&self) -> zbus::Result<u8>;
    #[zbus(property)]
    fn frequency(&self) -> zbus::Result<u32>;
}

#[proxy(
    interface = "org.freedesktop.NetworkManager.Device.Wired",
    default_service = "org.freedesktop.NetworkManager"
)]
trait Wired {
    #[zbus(property)]
    fn speed(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn carrier(&self) -> zbus::Result<bool>;
}

async fn read_device(
    conn: &Connection,
    proxy: &DeviceProxy<'_>,
    path: &str,
) -> Result<Option<Device>, zbus::Error> {
    let interface = proxy.interface().await.unwrap_or_default();
    if interface.is_empty() || interface == "lo" {
        return Ok(None);
    }
    let device_type = proxy.device_type().await.unwrap_or(0);
    let state = proxy.state().await.unwrap_or(0);
    let driver = proxy.driver().await.unwrap_or_default();
    let mtu = proxy.mtu().await.unwrap_or(0);
    let hw_address = proxy.hw_address().await.unwrap_or_default();
    let managed = proxy.managed().await.unwrap_or(false);

    let kind_label = device_kind_name(device_type);
    let state_label = state_name(state);
    let state_tone = state_tone(state);

    let mut identity = vec![Property {
        label: "Interface".into(),
        value: PropertyValue::Mono(interface.clone()),
        sub: None,
    }];
    identity.push(Property {
        label: "Type".into(),
        value: PropertyValue::Text(kind_label.to_string()),
        sub: None,
    });
    identity.push(Property {
        label: "Status".into(),
        value: PropertyValue::Pill {
            text: state_label.to_string(),
            tone: state_tone,
        },
        sub: Some(if managed {
            "Managed by NetworkManager".to_string()
        } else {
            "Not managed by NetworkManager".to_string()
        }),
    });

    let mut link = Vec::new();
    if !hw_address.is_empty() {
        link.push(Property {
            label: "MAC".into(),
            value: PropertyValue::Mono(hw_address.clone()),
            sub: None,
        });
    }
    if mtu > 0 {
        link.push(Property {
            label: "MTU".into(),
            value: PropertyValue::Text(format!("{mtu} bytes")),
            sub: None,
        });
    }

    // Type-specific extras.
    if device_type == 1 {
        if let Ok(builder) = WiredProxy::builder(conn).path(path) {
            if let Ok(wired) = builder.build().await {
                let speed = wired.speed().await.unwrap_or(0);
                let carrier = wired.carrier().await.unwrap_or(false);
                if speed > 0 {
                    link.push(Property {
                        label: "Speed".into(),
                        value: PropertyValue::Text(format_link_speed(speed)),
                        sub: None,
                    });
                }
                link.push(Property {
                    label: "Carrier".into(),
                    value: PropertyValue::Text(
                        if carrier { "Up" } else { "Down" }.to_string(),
                    ),
                    sub: None,
                });
            }
        }
    } else if device_type == 2 {
        if let Ok(builder) = WirelessProxy::builder(conn).path(path) {
            if let Ok(wireless) = builder.build().await {
                if let Ok(ap_path) = wireless.active_access_point().await {
                    if ap_path.as_str() != "/" {
                        if let Ok(ap_builder) = AccessPointProxy::builder(conn).path(ap_path) {
                            if let Ok(ap) = ap_builder.build().await {
                                if let Ok(ssid_bytes) = ap.ssid().await {
                                    let ssid =
                                        String::from_utf8_lossy(&ssid_bytes).into_owned();
                                    if !ssid.is_empty() {
                                        link.push(Property {
                                            label: "SSID".into(),
                                            value: PropertyValue::Text(ssid),
                                            sub: None,
                                        });
                                    }
                                }
                                if let Ok(strength) = ap.strength().await {
                                    link.push(Property {
                                        label: "Signal".into(),
                                        value: PropertyValue::Text(format!("{strength}%")),
                                        sub: None,
                                    });
                                }
                                if let Ok(freq) = ap.frequency().await {
                                    link.push(Property {
                                        label: "Frequency".into(),
                                        value: PropertyValue::Text(format!(
                                            "{:.3} GHz",
                                            freq as f64 / 1000.0
                                        )),
                                        sub: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut groups = vec![PropertyGroup {
        title: "Identity".into(),
        properties: identity,
    }];
    if !link.is_empty() {
        groups.push(PropertyGroup {
            title: "Link".into(),
            properties: link,
        });
    }

    Ok(Some(Device {
        id: DeviceId::new(path.to_string()),
        kind: DeviceKind::Network,
        name: interface,
        subtitle: Some(kind_label.to_string()),
        vendor: None,
        driver: if driver.is_empty() {
            None
        } else {
            Some(DriverInfo {
                module: Some(driver),
                version: None,
                bound_since: None,
            })
        },
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: None,
        property_groups: groups,
    }))
}

fn device_kind_name(t: u32) -> &'static str {
    match t {
        1 => "Ethernet",
        2 => "Wi-Fi",
        5 => "Bluetooth",
        6 => "OLPC mesh",
        7 => "WiMAX",
        8 => "Modem",
        9 => "InfiniBand",
        10 => "Bond",
        11 => "VLAN",
        12 => "ADSL",
        13 => "Bridge",
        14 => "Generic",
        15 => "Team",
        16 => "TUN",
        17 => "IP tunnel",
        18 => "MACVLAN",
        19 => "VXLAN",
        20 => "Veth",
        22 => "WireGuard",
        29 => "Loopback",
        _ => "Other",
    }
}

fn is_virtual_kind(label: &str) -> bool {
    matches!(
        label,
        "Bond"
            | "VLAN"
            | "Bridge"
            | "Generic"
            | "Team"
            | "TUN"
            | "IP tunnel"
            | "MACVLAN"
            | "VXLAN"
            | "Veth"
            | "WireGuard"
            | "Loopback"
            | "Other"
    )
}

fn state_name(s: u32) -> &'static str {
    match s {
        10 => "Unmanaged",
        20 => "Unavailable",
        30 => "Disconnected",
        40 => "Preparing",
        50 => "Configuring",
        60 => "Needs auth",
        70 => "IP config",
        80 => "Checking IP",
        90 => "Secondaries",
        100 => "Connected",
        110 => "Deactivating",
        120 => "Failed",
        _ => "Unknown",
    }
}

fn state_tone(s: u32) -> PillTone {
    match s {
        100 => PillTone::Success,
        40..=90 => PillTone::Warning,
        120 => PillTone::Danger,
        _ => PillTone::Neutral,
    }
}

fn format_link_speed(mbit: u32) -> String {
    if mbit >= 1000 {
        format!("{:.0} Gb/s", mbit as f64 / 1000.0)
    } else {
        format!("{mbit} Mb/s")
    }
}
