//! Firmware cross-reference using fwupd's DBus interface.
//!
//! On startup we ask fwupd for all known devices and build a map keyed by
//! their `PhysicalId`. Each provider's `Device` carries a `physical_path`
//! (typically the sysfs path) that we suffix-match against fwupd's id to
//! decide whether to annotate the device with `FirmwareInfo`.

use std::collections::HashMap;

use zbus::{
    proxy,
    zvariant::{OwnedValue, Value},
    Connection,
};

use crate::model::{Device, FirmwareInfo};

pub struct FwupdService {
    /// Suffix of the sysfs path → firmware info. We index by suffix because
    /// fwupd sometimes reports a relative path while providers report the
    /// full absolute path.
    by_suffix: Vec<(String, FirmwareInfo)>,
}

impl FwupdService {
    /// Returns `None` if fwupd is unreachable (daemon not installed or running).
    pub async fn try_connect() -> Option<Self> {
        let conn = Connection::system().await.ok()?;
        let proxy = FwupdProxy::new(&conn).await.ok()?;
        let entries = proxy.get_devices().await.ok()?;

        let mut by_suffix = Vec::new();
        for entry in entries {
            let physical_id = string_prop(&entry, "PhysicalId");
            let version = string_prop(&entry, "VersionFirmware")
                .or_else(|| string_prop(&entry, "Version"));
            let vendor = string_prop(&entry, "Vendor");
            let update_available = matches!(u32_prop(&entry, "UpdateState"), Some(3 | 4));
            if let (Some(pid), Some(_v)) = (physical_id, version.clone()) {
                by_suffix.push((
                    normalise(&pid),
                    FirmwareInfo {
                        version,
                        vendor,
                        update_available,
                    },
                ));
            }
        }
        Some(Self { by_suffix })
    }

    /// Populate `firmware` on each device whose `physical_path` matches a
    /// known fwupd entry.
    pub fn annotate(&self, devices: &mut [Device]) {
        for device in devices {
            if device.firmware.is_some() {
                continue;
            }
            let Some(path) = &device.physical_path else {
                continue;
            };
            let path_n = normalise(path);
            for (suffix, info) in &self.by_suffix {
                if path_n.ends_with(suffix) || suffix.ends_with(&path_n) {
                    device.firmware = Some(info.clone());
                    break;
                }
            }
        }
    }
}

#[proxy(
    interface = "org.freedesktop.fwupd",
    default_service = "org.freedesktop.fwupd",
    default_path = "/"
)]
trait Fwupd {
    fn get_devices(&self) -> zbus::Result<Vec<HashMap<String, OwnedValue>>>;
}

fn string_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    let val = props.get(key)?;
    <String>::try_from(val.clone()).ok().filter(|s| !s.is_empty())
}

fn u32_prop(props: &HashMap<String, OwnedValue>, key: &str) -> Option<u32> {
    let val = props.get(key)?;
    let inner: &Value = val;
    inner.downcast_ref::<u32>().ok()
}

/// Lower-case, drop any leading "DEVNAME=" or similar prefix, strip slashes,
/// so absolute and relative paths can be compared by suffix.
fn normalise(path: &str) -> String {
    let stripped = path
        .strip_prefix("DEVNAME=")
        .or_else(|| path.strip_prefix("DEVPATH="))
        .unwrap_or(path)
        .to_lowercase();
    stripped.trim_start_matches('/').to_string()
}
