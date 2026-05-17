//! GPU enumeration via the `drm` udev subsystem.
//!
//! Each `cardN` entry corresponds to a render-capable adapter. Vendor / model
//! / driver come from the parent PCI device.

use std::ffi::OsStr;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct GpuProvider;

#[async_trait]
impl DeviceProvider for GpuProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Gpu
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("gpu enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let mut enumerator = udev::Enumerator::new()?;
    enumerator.match_subsystem("drm")?;
    enumerator.match_property("DEVTYPE", "drm_minor")?;

    let mut devices = Vec::new();
    for d in enumerator.scan_devices()? {
        let sysname = d.sysname().to_string_lossy().to_string();
        // We want the primary card node (cardN), not renderD* or controlD*.
        if !sysname.starts_with("card") || sysname.starts_with("control") {
            continue;
        }
        if sysname.contains("-") {
            // Connector entries like "card0-eDP-1" — those belong to Displays.
            continue;
        }
        devices.push(map_card(&d, &sysname));
    }

    devices.sort_by(|a, b| a.subtitle.cmp(&b.subtitle));
    Ok(devices)
}

fn map_card(d: &udev::Device, sysname: &str) -> Device {
    let parent = d.parent();
    let vendor_name = parent
        .as_ref()
        .and_then(|p| prop(p, "ID_VENDOR_FROM_DATABASE"));
    let model_name = parent
        .as_ref()
        .and_then(|p| prop(p, "ID_MODEL_FROM_DATABASE"));
    let vid = parent.as_ref().and_then(|p| prop(p, "ID_VENDOR_ID"));
    let pid = parent.as_ref().and_then(|p| prop(p, "ID_MODEL_ID"));
    let driver = parent
        .as_ref()
        .and_then(|p| p.driver())
        .and_then(os_str_to_string);
    let bdf = parent
        .as_ref()
        .map(|p| p.sysname().to_string_lossy().to_string());

    let name = model_name
        .clone()
        .unwrap_or_else(|| "Graphics adapter".to_string());

    let mut identity = vec![Property {
        label: "Card".into(),
        value: PropertyValue::Mono(sysname.to_string()),
        sub: bdf.clone(),
    }];
    if let (Some(v), Some(n)) = (&vid, &vendor_name) {
        identity.push(Property {
            label: "Vendor".into(),
            value: PropertyValue::Text(format!("{v} · {n}")),
            sub: None,
        });
    }
    if let Some(p) = &pid {
        identity.push(Property {
            label: "Product".into(),
            value: PropertyValue::Mono(p.clone()),
            sub: model_name.clone(),
        });
    }

    let groups = vec![PropertyGroup {
        title: "Identity".into(),
        properties: identity,
    }];

    Device {
        id: DeviceId::new(d.syspath().to_string_lossy().into_owned()),
        kind: DeviceKind::Gpu,
        name,
        subtitle: bdf.clone(),
        vendor: vendor_name,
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
        property_groups: groups,
    }
}

fn prop(d: &udev::Device, key: &str) -> Option<String> {
    d.property_value(key).and_then(os_str_to_string)
}

fn os_str_to_string(s: &OsStr) -> Option<String> {
    s.to_str().map(str::to_string)
}
