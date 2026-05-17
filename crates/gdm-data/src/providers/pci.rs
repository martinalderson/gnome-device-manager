//! PCI enumeration via libudev.

use std::ffi::OsStr;
use std::path::PathBuf;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct PciProvider;

#[async_trait]
impl DeviceProvider for PciProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Pci
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("pci enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let mut enumerator = udev::Enumerator::new()?;
    enumerator.match_subsystem("pci")?;

    let mut devices = Vec::new();
    for udev_device in enumerator.scan_devices()? {
        devices.push(map_device(&udev_device));
    }

    // Sort by PCI address (sysname like "0000:00:1d.0").
    devices.sort_by(|a, b| a.subtitle.cmp(&b.subtitle));

    Ok(devices)
}

fn map_device(d: &udev::Device) -> Device {
    let syspath: PathBuf = d.syspath().to_path_buf();
    let id = DeviceId::new(syspath.to_string_lossy().into_owned());
    let bdf = d
        .sysname()
        .to_str()
        .unwrap_or("")
        .to_string();

    let vid = prop(d, "ID_VENDOR_ID");
    let pid = prop(d, "ID_MODEL_ID");
    let vendor_name = prop(d, "ID_VENDOR_FROM_DATABASE");
    let model_name = prop(d, "ID_MODEL_FROM_DATABASE");
    let pci_class = prop(d, "ID_PCI_CLASS_FROM_DATABASE");
    let pci_subclass = prop(d, "ID_PCI_SUBCLASS_FROM_DATABASE");
    let revision = attr(d, "revision");
    let iommu_group = d
        .syspath()
        .join("iommu_group")
        .read_link()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));

    let name = model_name
        .clone()
        .unwrap_or_else(|| "Unknown PCI device".to_string());

    let driver = d.driver().and_then(os_str_to_string).map(|module| DriverInfo {
        module: Some(module),
        version: None,
        bound_since: None,
    });

    let mut groups = Vec::new();

    // Identity
    let mut identity = Vec::new();
    if let (Some(v), Some(name)) = (&vid, &vendor_name) {
        identity.push(Property {
            label: "Vendor".into(),
            value: PropertyValue::Text(format!("{v} · {name}")),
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
    if let (Some(c), Some(s)) = (&pci_class, &pci_subclass) {
        identity.push(Property {
            label: "Class".into(),
            value: PropertyValue::Text(format!("{c} · {s}")),
            sub: None,
        });
    } else if let Some(c) = &pci_class {
        identity.push(Property {
            label: "Class".into(),
            value: PropertyValue::Text(c.clone()),
            sub: None,
        });
    }
    if let Some(r) = &revision {
        identity.push(Property {
            label: "Revision".into(),
            value: PropertyValue::Mono(r.clone()),
            sub: None,
        });
    }
    if !identity.is_empty() {
        groups.push(PropertyGroup {
            title: "Identity".into(),
            properties: identity,
        });
    }

    // Bus
    let mut bus = Vec::new();
    if !bdf.is_empty() {
        bus.push(Property {
            label: "Address".into(),
            value: PropertyValue::Mono(bdf.clone()),
            sub: None,
        });
    }
    if let Some(g) = &iommu_group {
        bus.push(Property {
            label: "IOMMU group".into(),
            value: PropertyValue::Mono(g.clone()),
            sub: None,
        });
    }
    if !bus.is_empty() {
        groups.push(PropertyGroup {
            title: "Bus".into(),
            properties: bus,
        });
    }

    Device {
        id,
        kind: DeviceKind::Pci,
        name,
        subtitle: Some(bdf),
        vendor: vendor_name,
        driver,
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: Some(syspath.to_string_lossy().into_owned()),
        property_groups: groups,
    }
}

fn prop(d: &udev::Device, key: &str) -> Option<String> {
    d.property_value(key).and_then(os_str_to_string)
}

fn attr(d: &udev::Device, key: &str) -> Option<String> {
    d.attribute_value(key)
        .and_then(os_str_to_string)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn os_str_to_string(s: &OsStr) -> Option<String> {
    s.to_str().map(str::to_string)
}
