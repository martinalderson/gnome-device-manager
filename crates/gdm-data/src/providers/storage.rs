//! Storage drives via UDisks2 DBus.
//!
//! Enumerates `/org/freedesktop/UDisks2/drives/*` and exposes vendor/model/
//! serial/size/connection bus/firmware. SMART data and per-partition info are
//! a future iteration.

use std::collections::HashMap;

use async_trait::async_trait;
use zbus::{
    proxy,
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue},
    Connection,
};

use crate::model::{
    Device, DeviceId, DeviceKind, FirmwareInfo, PillTone, Property, PropertyGroup,
    PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct StorageProvider;

#[async_trait]
impl DeviceProvider for StorageProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Storage
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        let conn = Connection::system()
            .await
            .map_err(|e| Error::DBus(format!("system bus: {e}")))?;
        let om = ObjectManagerProxy::new(&conn).await.map_err(|e| {
            tracing::warn!(?e, "UDisks2 not reachable");
            Error::Unavailable("UDisks2")
        })?;
        let objects = om
            .get_managed_objects()
            .await
            .map_err(|e| Error::DBus(format!("GetManagedObjects: {e}")))?;

        let mut drives = Vec::new();
        for (path, ifaces) in objects {
            if let Some(props) = ifaces.get("org.freedesktop.UDisks2.Drive") {
                let path_ref: &ObjectPath = &path;
                drives.push(map_drive(path_ref, props));
            }
        }
        drives.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(drives)
    }
}

#[proxy(
    interface = "org.freedesktop.DBus.ObjectManager",
    default_service = "org.freedesktop.UDisks2",
    default_path = "/org/freedesktop/UDisks2"
)]
trait ObjectManager {
    fn get_managed_objects(
        &self,
    ) -> zbus::Result<
        HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>,
    >;
}

fn map_drive(path: &ObjectPath<'_>, props: &HashMap<String, OwnedValue>) -> Device {
    let model = string_prop(props, "Model").unwrap_or_default();
    let vendor = string_prop(props, "Vendor").unwrap_or_default();
    let serial = string_prop(props, "Serial").unwrap_or_default();
    let firmware = string_prop(props, "Revision");
    let size_bytes = u64_prop(props, "Size").unwrap_or(0);
    let rotation_rate = i32_prop(props, "RotationRate").unwrap_or(0);
    let connection_bus = string_prop(props, "ConnectionBus").unwrap_or_default();
    let media = string_prop(props, "Media").unwrap_or_default();
    let removable = bool_prop(props, "Removable").unwrap_or(false);
    let ejectable = bool_prop(props, "Ejectable").unwrap_or(false);

    let name = if !model.is_empty() && !vendor.is_empty() {
        format!("{vendor} {model}")
    } else if !model.is_empty() {
        model.clone()
    } else if !vendor.is_empty() {
        vendor.clone()
    } else {
        "Drive".to_string()
    };

    let kind_label = if rotation_rate == 0 {
        "SSD"
    } else if rotation_rate > 0 {
        "HDD"
    } else {
        "Drive"
    };

    let mut identity = vec![Property {
        label: "Type".into(),
        value: PropertyValue::Pill {
            text: kind_label.into(),
            tone: PillTone::Neutral,
        },
        sub: Some(format_size(size_bytes)),
    }];
    if !vendor.is_empty() {
        identity.push(Property {
            label: "Vendor".into(),
            value: PropertyValue::Text(vendor.clone()),
            sub: None,
        });
    }
    if !model.is_empty() {
        identity.push(Property {
            label: "Model".into(),
            value: PropertyValue::Text(model.clone()),
            sub: None,
        });
    }
    if !serial.is_empty() {
        identity.push(Property {
            label: "Serial".into(),
            value: PropertyValue::Mono(serial.clone()),
            sub: None,
        });
    }

    let mut bus = Vec::new();
    if !connection_bus.is_empty() {
        bus.push(Property {
            label: "Connection".into(),
            value: PropertyValue::Text(connection_bus.clone()),
            sub: None,
        });
    }
    if !media.is_empty() {
        bus.push(Property {
            label: "Media".into(),
            value: PropertyValue::Text(media.clone()),
            sub: None,
        });
    }
    if removable {
        bus.push(Property {
            label: "Removable".into(),
            value: PropertyValue::Text(
                if ejectable { "Yes (ejectable)" } else { "Yes" }.into(),
            ),
            sub: None,
        });
    }
    if rotation_rate > 0 {
        bus.push(Property {
            label: "Rotation rate".into(),
            value: PropertyValue::Text(format!("{rotation_rate} RPM")),
            sub: None,
        });
    }

    let mut groups = vec![PropertyGroup {
        title: "Identity".into(),
        properties: identity,
    }];
    if !bus.is_empty() {
        groups.push(PropertyGroup {
            title: "Connection".into(),
            properties: bus,
        });
    }

    Device {
        id: DeviceId::new(path.to_string()),
        kind: DeviceKind::Storage,
        name,
        subtitle: Some(format!("{kind_label} · {}", format_size(size_bytes))),
        vendor: if vendor.is_empty() { None } else { Some(vendor) },
        driver: None,
        firmware: firmware.map(|v| FirmwareInfo {
            version: Some(v),
            vendor: None,
            update_available: false,
        }),
        module_info: None,
        resources: None,
        power: None,
        physical_path: Some(path.to_string()),
        property_groups: groups,
    }
}

fn string_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let val = props.get(key)?;
    <String>::try_from(val.clone()).ok().filter(|s| !s.is_empty())
}

fn bool_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<bool> {
    let val = props.get(key)?;
    <bool>::try_from(val.clone()).ok()
}

fn u64_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<u64> {
    let val = props.get(key)?;
    <u64>::try_from(val.clone()).ok()
}

fn i32_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<i32> {
    let val = props.get(key)?;
    <i32>::try_from(val.clone()).ok()
}

fn format_size(bytes: u64) -> String {
    if bytes == 0 {
        return "unknown size".to_string();
    }
    let tb = bytes as f64 / 1024.0 / 1024.0 / 1024.0 / 1024.0;
    let gb = bytes as f64 / 1024.0 / 1024.0 / 1024.0;
    if tb >= 1.0 {
        format!("{tb:.1} TiB")
    } else if gb >= 1.0 {
        format!("{gb:.0} GiB")
    } else {
        let mb = bytes as f64 / 1024.0 / 1024.0;
        format!("{mb:.0} MiB")
    }
}
