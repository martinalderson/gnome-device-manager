//! Webcams via the `video4linux` udev subsystem.
//!
//! Capabilities and formats need v4l2 ioctls — left for a later task. v1
//! enumerates devices and reports the kernel-exposed name/driver.

use std::ffi::OsStr;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct WebcamProvider;

#[async_trait]
impl DeviceProvider for WebcamProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Webcam
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("webcam enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let mut enumerator = udev::Enumerator::new()?;
    enumerator.match_subsystem("video4linux")?;

    let mut devices = Vec::new();
    for d in enumerator.scan_devices()? {
        let devnode = d
            .devnode()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Only capture devices, not metadata or radio.
        if let Some(caps) = prop(&d, "ID_V4L_CAPABILITIES") {
            if !caps.contains(":capture:") {
                continue;
            }
        }

        let name = prop(&d, "ID_V4L_PRODUCT")
            .or_else(|| prop(&d, "ID_MODEL_FROM_DATABASE"))
            .or_else(|| prop(&d, "ID_MODEL"))
            .unwrap_or_else(|| "Webcam".to_string());
        let vendor = prop(&d, "ID_VENDOR_FROM_DATABASE").or_else(|| prop(&d, "ID_VENDOR"));
        let driver = d
            .parent()
            .and_then(|p| p.driver().and_then(os_str_to_string))
            .or_else(|| prop(&d, "ID_V4L_VERSION"));

        let mut identity = vec![Property {
            label: "Node".into(),
            value: PropertyValue::Mono(devnode.clone()),
            sub: None,
        }];
        if let Some(v) = &vendor {
            identity.push(Property {
                label: "Vendor".into(),
                value: PropertyValue::Text(v.clone()),
                sub: None,
            });
        }
        if let Some(caps) = prop(&d, "ID_V4L_CAPABILITIES") {
            identity.push(Property {
                label: "Capabilities".into(),
                value: PropertyValue::Mono(caps.trim_matches(':').replace(':', " · ")),
                sub: None,
            });
        }

        devices.push(Device {
            id: DeviceId::new(d.syspath().to_string_lossy().into_owned()),
            kind: DeviceKind::Webcam,
            name,
            subtitle: Some(devnode),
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
            physical_path: Some(d.syspath().to_string_lossy().into_owned()),
            property_groups: vec![PropertyGroup {
                title: "Identity".into(),
                properties: identity,
            }],
        });
    }
    devices.sort_by(|a, b| a.subtitle.cmp(&b.subtitle));
    Ok(devices)
}

fn prop(d: &udev::Device, key: &str) -> Option<String> {
    d.property_value(key).and_then(os_str_to_string)
}

fn os_str_to_string(s: &OsStr) -> Option<String> {
    s.to_str().map(str::to_string)
}
