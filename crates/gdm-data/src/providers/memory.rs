//! RAM totals from /proc/meminfo.
//!
//! Per-DIMM detail lives in SMBIOS Type 17 which requires root on most
//! distros. A future task may ship a small pkexec helper for that.

use std::collections::HashMap;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct MemoryProvider;

#[async_trait]
impl DeviceProvider for MemoryProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Memory
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("memory enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let contents = std::fs::read_to_string("/proc/meminfo")?;
    let mut fields: HashMap<&str, u64> = HashMap::new();
    for line in contents.lines() {
        if let Some((key, rest)) = line.split_once(':') {
            // Values are typically "12345 kB"; strip the unit suffix.
            let value = rest.trim().split_whitespace().next().unwrap_or("0");
            if let Ok(v) = value.parse::<u64>() {
                fields.insert(key.trim(), v);
            }
        }
    }

    let total = fields.get("MemTotal").copied().unwrap_or(0);
    let available = fields.get("MemAvailable").copied().unwrap_or(0);
    let free = fields.get("MemFree").copied().unwrap_or(0);
    let cached = fields.get("Cached").copied().unwrap_or(0);
    let buffers = fields.get("Buffers").copied().unwrap_or(0);
    let used = total.saturating_sub(available);
    let swap_total = fields.get("SwapTotal").copied().unwrap_or(0);
    let swap_free = fields.get("SwapFree").copied().unwrap_or(0);
    let swap_cached = fields.get("SwapCached").copied().unwrap_or(0);

    let mut groups = Vec::new();

    groups.push(PropertyGroup {
        title: "RAM".into(),
        properties: vec![
            Property {
                label: "Total".into(),
                value: PropertyValue::Text(format_kib(total)),
                sub: None,
            },
            Property {
                label: "Used".into(),
                value: PropertyValue::Text(format!(
                    "{} ({:.0}%)",
                    format_kib(used),
                    pct(used, total)
                )),
                sub: None,
            },
            Property {
                label: "Available".into(),
                value: PropertyValue::Text(format_kib(available)),
                sub: None,
            },
            Property {
                label: "Free".into(),
                value: PropertyValue::Text(format_kib(free)),
                sub: None,
            },
        ],
    });

    groups.push(PropertyGroup {
        title: "Kernel caches".into(),
        properties: vec![
            Property {
                label: "Page cache".into(),
                value: PropertyValue::Text(format_kib(cached)),
                sub: None,
            },
            Property {
                label: "Buffers".into(),
                value: PropertyValue::Text(format_kib(buffers)),
                sub: None,
            },
        ],
    });

    if swap_total > 0 {
        let swap_used = swap_total.saturating_sub(swap_free);
        groups.push(PropertyGroup {
            title: "Swap".into(),
            properties: vec![
                Property {
                    label: "Total".into(),
                    value: PropertyValue::Text(format_kib(swap_total)),
                    sub: None,
                },
                Property {
                    label: "Used".into(),
                    value: PropertyValue::Text(format!(
                        "{} ({:.0}%)",
                        format_kib(swap_used),
                        pct(swap_used, swap_total)
                    )),
                    sub: None,
                },
                Property {
                    label: "Cached".into(),
                    value: PropertyValue::Text(format_kib(swap_cached)),
                    sub: None,
                },
            ],
        });
    }

    groups.push(PropertyGroup {
        title: "About this view".into(),
        properties: vec![Property {
            label: "Per-DIMM details".into(),
            value: PropertyValue::Text("Requires root access (planned)".into()),
            sub: Some("SMBIOS Type 17 lives in /sys/firmware/dmi/tables/DMI".into()),
        }],
    });

    let name = format!("System memory · {}", format_kib(total));
    Ok(vec![Device {
        id: DeviceId::new("memory:0"),
        kind: DeviceKind::Memory,
        name,
        subtitle: None,
        vendor: None,
        driver: None,
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: Some("/proc/meminfo".to_string()),
        property_groups: groups,
    }])
}

fn format_kib(kib: u64) -> String {
    let bytes = kib as f64 * 1024.0;
    let gib = bytes / 1024.0 / 1024.0 / 1024.0;
    if gib >= 1.0 {
        format!("{gib:.1} GiB")
    } else {
        let mib = bytes / 1024.0 / 1024.0;
        format!("{mib:.0} MiB")
    }
}

fn pct(num: u64, denom: u64) -> f64 {
    if denom == 0 {
        0.0
    } else {
        (num as f64 / denom as f64) * 100.0
    }
}
