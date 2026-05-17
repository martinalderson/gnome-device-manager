//! Bluetooth adapters and known devices via BlueZ DBus.
//!
//! Talks to `org.bluez` on the system bus. Uses ObjectManager to enumerate
//! everything in one call, then groups objects by Adapter and Device interfaces.

use std::collections::HashMap;

use async_trait::async_trait;
use zbus::{
    proxy,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
    Connection,
};

use crate::model::{
    Device, DeviceId, DeviceKind, PillTone, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct BluetoothProvider;

#[async_trait]
impl DeviceProvider for BluetoothProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Bluetooth
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        let conn = Connection::system()
            .await
            .map_err(|e| Error::DBus(format!("system bus: {e}")))?;
        let om = ObjectManagerProxy::new(&conn).await.map_err(|e| {
            tracing::warn!(?e, "BlueZ not reachable");
            Error::Unavailable("BlueZ")
        })?;
        let objects = om
            .get_managed_objects()
            .await
            .map_err(|e| Error::DBus(format!("GetManagedObjects: {e}")))?;

        let mut adapters: Vec<Device> = Vec::new();
        let mut devices: Vec<Device> = Vec::new();

        for (path, ifaces) in objects {
            let path_ref: &ObjectPath = &path;
            if let Some(props) = ifaces.get("org.bluez.Adapter1") {
                adapters.push(adapter_to_device(path_ref, props));
            } else if let Some(props) = ifaces.get("org.bluez.Device1") {
                devices.push(device_to_device(path_ref, props));
            }
        }

        // Order: adapters first, then connected, then known.
        adapters.sort_by(|a, b| a.name.cmp(&b.name));
        devices.sort_by(|a, b| {
            let a_conn = matches_pill(&a.property_groups, "Connected");
            let b_conn = matches_pill(&b.property_groups, "Connected");
            b_conn.cmp(&a_conn).then_with(|| a.name.cmp(&b.name))
        });

        let mut all = adapters;
        all.extend(devices);
        Ok(all)
    }
}

#[proxy(
    interface = "org.freedesktop.DBus.ObjectManager",
    default_service = "org.bluez",
    default_path = "/"
)]
trait ObjectManager {
    fn get_managed_objects(
        &self,
    ) -> zbus::Result<
        HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>,
    >;
}

fn adapter_to_device(path: &ObjectPath<'_>, props: &HashMap<String, OwnedValue>) -> Device {
    let name = string_prop(props, "Name").unwrap_or_else(|| "Bluetooth adapter".into());
    let address = string_prop(props, "Address").unwrap_or_default();
    let modalias = string_prop(props, "Modalias");
    let powered = bool_prop(props, "Powered").unwrap_or(false);
    let discoverable = bool_prop(props, "Discoverable").unwrap_or(false);
    let discovering = bool_prop(props, "Discovering").unwrap_or(false);

    let mut groups = Vec::new();
    groups.push(PropertyGroup {
        title: "Adapter".into(),
        properties: vec![
            Property {
                label: "Status".into(),
                value: PropertyValue::Pill {
                    text: if powered { "Powered on" } else { "Powered off" }.to_string(),
                    tone: if powered {
                        PillTone::Success
                    } else {
                        PillTone::Neutral
                    },
                },
                sub: if discovering {
                    Some("Currently scanning".into())
                } else if discoverable {
                    Some("Discoverable".into())
                } else {
                    None
                },
            },
            Property {
                label: "Address".into(),
                value: PropertyValue::Mono(address.clone()),
                sub: None,
            },
        ],
    });

    if let Some(m) = modalias {
        groups.push(PropertyGroup {
            title: "Hardware".into(),
            properties: vec![Property {
                label: "Modalias".into(),
                value: PropertyValue::Mono(m),
                sub: None,
            }],
        });
    }

    Device {
        id: DeviceId::new(path.to_string()),
        kind: DeviceKind::Bluetooth,
        name,
        subtitle: Some("Adapter".into()),
        vendor: None,
        driver: None,
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: Some(path.to_string()),
        property_groups: groups,
    }
}

fn device_to_device(path: &ObjectPath<'_>, props: &HashMap<String, OwnedValue>) -> Device {
    let name = string_prop(props, "Name")
        .or_else(|| string_prop(props, "Alias"))
        .unwrap_or_else(|| "Unknown device".into());
    let address = string_prop(props, "Address").unwrap_or_default();
    let icon = string_prop(props, "Icon");
    let connected = bool_prop(props, "Connected").unwrap_or(false);
    let paired = bool_prop(props, "Paired").unwrap_or(false);
    let trusted = bool_prop(props, "Trusted").unwrap_or(false);
    let blocked = bool_prop(props, "Blocked").unwrap_or(false);
    let rssi = i16_prop(props, "RSSI");
    let modalias = string_prop(props, "Modalias");

    let status_text = if blocked {
        "Blocked"
    } else if connected {
        "Connected"
    } else if paired {
        "Paired"
    } else {
        "Known"
    };
    let status_tone = if blocked {
        PillTone::Danger
    } else if connected {
        PillTone::Success
    } else if paired {
        PillTone::Neutral
    } else {
        PillTone::Neutral
    };

    let mut identity = vec![Property {
        label: "Status".into(),
        value: PropertyValue::Pill {
            text: status_text.into(),
            tone: status_tone,
        },
        sub: if trusted {
            Some("Trusted device".into())
        } else {
            None
        },
    }];
    identity.push(Property {
        label: "Address".into(),
        value: PropertyValue::Mono(address),
        sub: None,
    });
    if let Some(i) = &icon {
        identity.push(Property {
            label: "Type".into(),
            value: PropertyValue::Text(icon_to_kind(i).into()),
            sub: Some(i.clone()),
        });
    }
    if let Some(s) = rssi {
        identity.push(Property {
            label: "Signal (RSSI)".into(),
            value: PropertyValue::Text(format!("{s} dBm")),
            sub: None,
        });
    }
    if let Some(m) = modalias {
        identity.push(Property {
            label: "Modalias".into(),
            value: PropertyValue::Mono(m),
            sub: None,
        });
    }

    Device {
        id: DeviceId::new(path.to_string()),
        kind: DeviceKind::Bluetooth,
        name,
        subtitle: Some(status_text.into()),
        vendor: None,
        driver: None,
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: Some(path.to_string()),
        property_groups: vec![PropertyGroup {
            title: "Identity".into(),
            properties: identity,
        }],
    }
}

fn string_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let val = props.get(key)?;
    if let Ok(s) = <String>::try_from(val.clone()) {
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    } else {
        None
    }
}

fn bool_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<bool> {
    let val = props.get(key)?;
    <bool>::try_from(val.clone()).ok()
}

fn i16_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<i16> {
    let val = props.get(key)?;
    let inner: &Value = val;
    inner.downcast_ref::<i16>().ok()
}

fn icon_to_kind(icon: &str) -> &str {
    match icon {
        "audio-headphones" | "audio-headset" => "Headphones",
        "audio-card" => "Speaker",
        "input-keyboard" => "Keyboard",
        "input-mouse" => "Mouse",
        "input-gaming" => "Game controller",
        "phone" => "Phone",
        "camera-photo" => "Camera",
        "computer" => "Computer",
        _ => "Device",
    }
}

fn matches_pill(groups: &[PropertyGroup], text: &str) -> bool {
    for g in groups {
        for p in &g.properties {
            if let PropertyValue::Pill { text: t, .. } = &p.value {
                if t == text {
                    return true;
                }
            }
        }
    }
    false
}
