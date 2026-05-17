//! Displays / monitors via the DRM connector entries in sysfs.
//!
//! Walks `/sys/class/drm/card*/card*-*` for connector dirs, reads the binary
//! EDID and decodes the manufacturer/model/serial. Resolution lists need
//! libdisplay-info or a richer EDID parser — left for a future iteration.

use std::fs;
use std::path::Path;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct DisplayProvider;

#[async_trait]
impl DeviceProvider for DisplayProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Display
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("display enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let drm = Path::new("/sys/class/drm");
    let mut displays = Vec::new();

    let entries = match fs::read_dir(drm) {
        Ok(e) => e,
        Err(_) => return Ok(displays),
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Connector entries look like "card0-eDP-1" or "card0-HDMI-A-1".
        // Plain cardN are the cards themselves; skip them.
        if !name.contains('-') {
            continue;
        }
        let dir = entry.path();
        let status = read_trim(&dir.join("status")).unwrap_or_else(|| "unknown".into());
        let enabled = read_trim(&dir.join("enabled")).unwrap_or_else(|| "unknown".into());
        let connector = name.splitn(2, '-').nth(1).unwrap_or(&name).to_string();

        let (manufacturer, model_name, serial, year) = read_edid(&dir.join("edid"));

        let display_name = model_name
            .clone()
            .or_else(|| manufacturer.clone())
            .unwrap_or_else(|| connector.clone());

        let mut identity = vec![Property {
            label: "Connector".into(),
            value: PropertyValue::Mono(connector.clone()),
            sub: None,
        }];
        identity.push(Property {
            label: "Status".into(),
            value: PropertyValue::Text(status.clone()),
            sub: Some(format!("Enabled: {enabled}")),
        });
        if let Some(m) = &manufacturer {
            identity.push(Property {
                label: "Manufacturer".into(),
                value: PropertyValue::Text(m.clone()),
                sub: None,
            });
        }
        if let Some(s) = &serial {
            identity.push(Property {
                label: "Serial".into(),
                value: PropertyValue::Mono(s.clone()),
                sub: None,
            });
        }
        if let Some(y) = year {
            identity.push(Property {
                label: "Manufactured".into(),
                value: PropertyValue::Text(y.to_string()),
                sub: None,
            });
        }

        displays.push(Device {
            id: DeviceId::new(dir.to_string_lossy().into_owned()),
            kind: DeviceKind::Display,
            name: display_name,
            subtitle: Some(format!("{connector} · {status}")),
            vendor: manufacturer,
            driver: None,
            firmware: None,
            module_info: None,
            resources: None,
            power: None,
            physical_path: Some(dir.to_string_lossy().into_owned()),
            property_groups: vec![PropertyGroup {
                title: "Identity".into(),
                properties: identity,
            }],
        });
    }

    displays.sort_by(|a, b| a.subtitle.cmp(&b.subtitle));
    Ok(displays)
}

fn read_trim(path: &Path) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_string())
}

/// Minimal EDID decode: just the manufacturer ID, monitor name, serial, year.
/// Full EDID parsing (resolutions, refresh rates) needs libdisplay-info; the
/// stub above is enough for the v1 page.
fn read_edid(path: &Path) -> (Option<String>, Option<String>, Option<String>, Option<u32>) {
    let bytes = match fs::read(path) {
        Ok(b) if b.len() >= 128 => b,
        _ => return (None, None, None, None),
    };

    // Manufacturer ID is 3 letters packed in bytes 8-9 (big-endian).
    let raw = u16::from_be_bytes([bytes[8], bytes[9]]);
    let c1 = ((raw >> 10) & 0x1F) as u8;
    let c2 = ((raw >> 5) & 0x1F) as u8;
    let c3 = (raw & 0x1F) as u8;
    let to_letter = |b: u8| {
        if b >= 1 && b <= 26 {
            Some((b'A' - 1 + b) as char)
        } else {
            None
        }
    };
    let manufacturer = match (to_letter(c1), to_letter(c2), to_letter(c3)) {
        (Some(a), Some(b), Some(c)) => Some(format!("{a}{b}{c}")),
        _ => None,
    };

    // Year of manufacture: byte 17 = year - 1990
    let year_byte = bytes[17];
    let year = if year_byte > 0 {
        Some(1990 + year_byte as u32)
    } else {
        None
    };

    // Descriptor blocks live at 54..126 in 18-byte chunks. Look for 0x00 0x00
    // 0x00 0xFC (monitor name) and 0xFF (serial).
    let mut model_name = None;
    let mut serial = None;
    for i in 0..4 {
        let off = 54 + i * 18;
        if off + 18 > bytes.len() {
            break;
        }
        let block = &bytes[off..off + 18];
        if block[0] == 0 && block[1] == 0 && block[2] == 0 {
            match block[3] {
                0xFC => {
                    model_name = Some(decode_descriptor_text(&block[5..18]));
                }
                0xFF => {
                    serial = Some(decode_descriptor_text(&block[5..18]));
                }
                _ => {}
            }
        }
    }

    (manufacturer, model_name, serial, year)
}

fn decode_descriptor_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| b != 0x0a && b != 0x00)
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}
