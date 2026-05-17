//! USB enumeration via libudev.
//!
//! Walks the `usb` subsystem filtering to `DEVTYPE=usb_device` (skipping the
//! per-interface entries — those are an implementation detail of HID/UVC/etc.
//! and would clutter the master list).

use std::ffi::OsStr;
use std::path::PathBuf;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct UsbProvider;

#[async_trait]
impl DeviceProvider for UsbProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Usb
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        // udev is a synchronous libudev wrapper; drop it on a blocking thread
        // so we don't stall the tokio runtime if the kernel happens to be slow.
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("usb enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let mut enumerator = udev::Enumerator::new()?;
    enumerator.match_subsystem("usb")?;
    enumerator.match_property("DEVTYPE", "usb_device")?;

    let mut devices = Vec::new();
    for udev_device in enumerator.scan_devices()? {
        devices.push(map_device(&udev_device));
    }

    // Sort root hubs to the bottom, then by bus and device number so the list
    // is stable across re-enumerations.
    devices.sort_by(|a, b| {
        let a_hub = a.name.contains("root hub");
        let b_hub = b.name.contains("root hub");
        a_hub
            .cmp(&b_hub)
            .then_with(|| a.subtitle.cmp(&b.subtitle))
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(devices)
}

fn map_device(d: &udev::Device) -> Device {
    let syspath: PathBuf = d.syspath().to_path_buf();
    let id = DeviceId::new(syspath.to_string_lossy().into_owned());

    let vid = prop(d, "ID_VENDOR_ID");
    let pid = prop(d, "ID_MODEL_ID");
    let vendor_name = prop(d, "ID_VENDOR_FROM_DATABASE").or_else(|| prop(d, "ID_VENDOR"));
    let model_name = prop(d, "ID_MODEL_FROM_DATABASE").or_else(|| prop(d, "ID_MODEL"));
    let serial = prop(d, "ID_SERIAL_SHORT");
    let busnum = prop(d, "BUSNUM");
    let devnum = prop(d, "DEVNUM");
    let speed = attr(d, "speed"); // Mb/s as plain string
    let bcd_device = attr(d, "bcdDevice");
    let max_power = attr(d, "bMaxPower");
    let class_value = attr(d, "bDeviceClass");
    let subclass_value = attr(d, "bDeviceSubClass");
    let protocol_value = attr(d, "bDeviceProtocol");

    let name = model_name
        .clone()
        .or_else(|| attr(d, "product"))
        .unwrap_or_else(|| "Unknown USB device".to_string());

    let subtitle = match (busnum.as_deref(), devnum.as_deref()) {
        (Some(b), Some(dn)) => Some(format!("Bus {b} · Device {dn}")),
        _ => None,
    };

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
    } else if let Some(v) = &vid {
        identity.push(Property {
            label: "Vendor ID".into(),
            value: PropertyValue::Mono(v.clone()),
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
    if let Some(s) = &serial {
        identity.push(Property {
            label: "Serial".into(),
            value: PropertyValue::Mono(s.clone()),
            sub: None,
        });
    }
    if let (Some(cls), Some(sub), Some(prot)) =
        (&class_value, &subclass_value, &protocol_value)
    {
        identity.push(Property {
            label: "Class".into(),
            value: PropertyValue::Mono(format!("{cls} / {sub} / {prot}")),
            sub: usb_class_name(cls.as_str()).map(|s| s.to_string()),
        });
    }
    if !identity.is_empty() {
        groups.push(PropertyGroup {
            title: "Identity".into(),
            properties: identity,
        });
    }

    // Connection
    let mut connection = Vec::new();
    if let Some(s) = &speed {
        connection.push(Property {
            label: "Speed".into(),
            value: PropertyValue::Text(format_speed(s)),
            sub: None,
        });
    }
    if let Some(p) = &max_power {
        // sysfs sometimes reports "100mA" and sometimes "100" — normalise.
        let trimmed = p.trim_end_matches("mA").trim();
        if !trimmed.is_empty() {
            connection.push(Property {
                label: "Max power draw".into(),
                value: PropertyValue::Text(format!("{trimmed} mA")),
                sub: None,
            });
        }
    }
    if let Some(b) = &bcd_device {
        connection.push(Property {
            label: "Device revision".into(),
            value: PropertyValue::Mono(b.clone()),
            sub: None,
        });
    }
    if let (Some(b), Some(dn)) = (&busnum, &devnum) {
        connection.push(Property {
            label: "Address".into(),
            value: PropertyValue::Mono(format!("Bus {b} · Device {dn}")),
            sub: None,
        });
    }
    if !connection.is_empty() {
        groups.push(PropertyGroup {
            title: "Connection".into(),
            properties: connection,
        });
    }

    Device {
        id,
        kind: DeviceKind::Usb,
        name,
        subtitle,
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

fn format_speed(speed: &str) -> String {
    // sysfs gives the speed in Mb/s as a plain integer string.
    match speed {
        "1.5" => "1.5 Mb/s · Low".to_string(),
        "12" => "12 Mb/s · Full".to_string(),
        "480" => "480 Mb/s · High".to_string(),
        "5000" => "5 Gb/s · SuperSpeed".to_string(),
        "10000" => "10 Gb/s · SuperSpeed+".to_string(),
        "20000" => "20 Gb/s · SuperSpeed+ x2".to_string(),
        other => format!("{other} Mb/s"),
    }
}

/// Human label for a USB device class byte. Returns `None` for "see interfaces".
fn usb_class_name(hex: &str) -> Option<&'static str> {
    let n = u8::from_str_radix(hex, 16).ok()?;
    match n {
        0x00 => None, // class is on per-interface basis
        0x09 => Some("Hub"),
        0x02 => Some("Communications and CDC Control"),
        0x03 => Some("HID — Human Interface Device"),
        0x06 => Some("Imaging"),
        0x07 => Some("Printer"),
        0x08 => Some("Mass Storage"),
        0x0B => Some("Smart Card"),
        0x0E => Some("Video"),
        0x10 => Some("Audio/Video"),
        0xE0 => Some("Wireless Controller"),
        0xEF => Some("Miscellaneous"),
        0xFE => Some("Application Specific"),
        0xFF => Some("Vendor Specific"),
        _ => None,
    }
}
