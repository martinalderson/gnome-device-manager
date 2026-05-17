//! Hardware sensors via /sys/class/hwmon.
//!
//! Snapshot only for v1 — live updates and a sparkline view come in a later
//! task that swaps the data backend for libsensors and adds a 1s ticker.

use std::fs;
use std::path::Path;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct SensorProvider;

#[async_trait]
impl DeviceProvider for SensorProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Sensor
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("sensor enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let dir = Path::new("/sys/class/hwmon");
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(Vec::new()),
    };

    let mut chips = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let chip_name = read_trim(&path.join("name")).unwrap_or_else(|| {
            entry.file_name().to_string_lossy().into_owned()
        });

        let mut readings: Vec<(String, String)> = Vec::new();

        // Temperatures: tempN_input in millidegrees Celsius.
        for n in 1..=32 {
            if let Some(milli) = read_int(&path.join(format!("temp{n}_input"))) {
                let label = read_trim(&path.join(format!("temp{n}_label")))
                    .unwrap_or_else(|| format!("temp{n}"));
                readings.push((label, format!("{:.1} °C", milli as f64 / 1000.0)));
            }
        }
        // Fans: fanN_input in RPM.
        for n in 1..=16 {
            if let Some(rpm) = read_int(&path.join(format!("fan{n}_input"))) {
                let label = read_trim(&path.join(format!("fan{n}_label")))
                    .unwrap_or_else(|| format!("fan{n}"));
                readings.push((label, format!("{rpm} RPM")));
            }
        }
        // Voltages: inN_input in millivolts.
        for n in 0..=32 {
            if let Some(mv) = read_int(&path.join(format!("in{n}_input"))) {
                let label = read_trim(&path.join(format!("in{n}_label")))
                    .unwrap_or_else(|| format!("in{n}"));
                readings.push((label, format!("{:.2} V", mv as f64 / 1000.0)));
            }
        }
        // Power: powerN_input in microwatts.
        for n in 1..=8 {
            if let Some(uw) = read_int(&path.join(format!("power{n}_input"))) {
                let label = read_trim(&path.join(format!("power{n}_label")))
                    .unwrap_or_else(|| format!("power{n}"));
                readings.push((label, format!("{:.2} W", uw as f64 / 1_000_000.0)));
            }
        }

        if readings.is_empty() {
            continue;
        }

        let properties = readings
            .into_iter()
            .map(|(label, value)| Property {
                label,
                value: PropertyValue::Text(value),
                sub: None,
            })
            .collect();

        chips.push(Device {
            id: DeviceId::new(path.to_string_lossy().into_owned()),
            kind: DeviceKind::Sensor,
            name: chip_name.clone(),
            subtitle: Some(
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            vendor: None,
            driver: None,
            firmware: None,
            module_info: None,
            resources: None,
            power: None,
            physical_path: Some(path.to_string_lossy().into_owned()),
            property_groups: vec![PropertyGroup {
                title: "Readings".into(),
                properties,
            }],
        });
    }

    chips.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(chips)
}

fn read_trim(path: &Path) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_string())
}

fn read_int(path: &Path) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}
