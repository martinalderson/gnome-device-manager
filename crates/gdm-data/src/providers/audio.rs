//! Audio devices via the `sound` udev subsystem.

use std::ffi::OsStr;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct AudioProvider;

#[async_trait]
impl DeviceProvider for AudioProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Audio
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("audio enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let mut enumerator = udev::Enumerator::new()?;
    enumerator.match_subsystem("sound")?;

    let mut cards = Vec::new();
    for d in enumerator.scan_devices()? {
        let sysname = d.sysname().to_string_lossy().to_string();
        // Cards look like "card0"; per-stream entries are "pcmC0D0p" etc.
        if !sysname.starts_with("card") || sysname.contains("D") || sysname.contains("p") {
            continue;
        }
        // Avoid renderer/control entries; only top-level cardN.
        if sysname.len() > 6 {
            continue;
        }
        cards.push(map_card(&d, &sysname));
    }
    cards.sort_by(|a, b| a.subtitle.cmp(&b.subtitle));
    Ok(cards)
}

fn map_card(d: &udev::Device, sysname: &str) -> Device {
    let parent = d.parent();
    let model = parent
        .as_ref()
        .and_then(|p| prop(p, "ID_MODEL_FROM_DATABASE").or_else(|| prop(p, "ID_MODEL")));
    let vendor = parent
        .as_ref()
        .and_then(|p| prop(p, "ID_VENDOR_FROM_DATABASE").or_else(|| prop(p, "ID_VENDOR")));
    let driver = parent
        .as_ref()
        .and_then(|p| p.driver())
        .and_then(os_str_to_string);

    let name = model.clone().unwrap_or_else(|| "Sound card".to_string());

    let mut identity = vec![Property {
        label: "Card".into(),
        value: PropertyValue::Mono(sysname.to_string()),
        sub: None,
    }];
    if let Some(v) = &vendor {
        identity.push(Property {
            label: "Vendor".into(),
            value: PropertyValue::Text(v.clone()),
            sub: None,
        });
    }
    if let Some(m) = &model {
        identity.push(Property {
            label: "Model".into(),
            value: PropertyValue::Text(m.clone()),
            sub: None,
        });
    }

    Device {
        id: DeviceId::new(d.syspath().to_string_lossy().into_owned()),
        kind: DeviceKind::Audio,
        name,
        subtitle: Some(sysname.to_string()),
        vendor,
        driver: driver.map(|module| DriverInfo {
            module: Some(module),
            version: None,
            bound_since: None,
        }),
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: parent.map(|p| p.syspath().to_string_lossy().into_owned()),
        property_groups: vec![PropertyGroup {
            title: "Identity".into(),
            properties: identity,
        }],
    }
}

fn prop(d: &udev::Device, key: &str) -> Option<String> {
    d.property_value(key).and_then(os_str_to_string)
}

fn os_str_to_string(s: &OsStr) -> Option<String> {
    s.to_str().map(str::to_string)
}
