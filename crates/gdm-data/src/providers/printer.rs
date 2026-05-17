//! Printers via `lpstat`.
//!
//! Talking IPP directly to cupsd is the long-term plan; for v1 we shell out
//! to lpstat which is universally available wherever CUPS is installed.

use std::process::Command;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, PillTone, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct PrinterProvider;

#[async_trait]
impl DeviceProvider for PrinterProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Printer
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("printer enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let output = match Command::new("lpstat").arg("-l").arg("-p").output() {
        Ok(o) => o,
        Err(_) => return Ok(Vec::new()), // CUPS not installed → no printers
    };
    if !output.status.success() {
        return Ok(Vec::new());
    }
    let text = String::from_utf8_lossy(&output.stdout);

    let mut devices = Vec::new();
    let mut current: Option<(String, bool, String)> = None;
    let mut detail_lines: Vec<String> = Vec::new();

    let flush = |dev: Option<(String, bool, String)>,
                 details: &mut Vec<String>,
                 out: &mut Vec<Device>| {
        if let Some((name, enabled, head)) = dev {
            out.push(build_device(&name, enabled, &head, details));
            details.clear();
        }
    };

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("printer ") {
            flush(current.take(), &mut detail_lines, &mut devices);
            // "printer NAME is idle/disabled. enabled since ..."
            let (name, status) = rest.split_once(' ').unwrap_or((rest, ""));
            let enabled = !status.contains("disabled");
            current = Some((name.to_string(), enabled, status.to_string()));
        } else if !line.trim().is_empty() {
            detail_lines.push(line.trim().to_string());
        }
    }
    flush(current, &mut detail_lines, &mut devices);

    Ok(devices)
}

fn build_device(name: &str, enabled: bool, status_line: &str, details: &[String]) -> Device {
    let mut identity = vec![Property {
        label: "Status".into(),
        value: PropertyValue::Pill {
            text: if enabled { "Enabled" } else { "Disabled" }.into(),
            tone: if enabled {
                PillTone::Success
            } else {
                PillTone::Warning
            },
        },
        sub: Some(status_line.trim_end_matches('.').to_string()),
    }];

    for d in details {
        if let Some(rest) = d.strip_prefix("Description: ") {
            identity.push(Property {
                label: "Description".into(),
                value: PropertyValue::Text(rest.to_string()),
                sub: None,
            });
        } else if let Some(rest) = d.strip_prefix("Location: ") {
            identity.push(Property {
                label: "Location".into(),
                value: PropertyValue::Text(rest.to_string()),
                sub: None,
            });
        } else if let Some(rest) = d.strip_prefix("Connection: ") {
            identity.push(Property {
                label: "Connection".into(),
                value: PropertyValue::Mono(rest.to_string()),
                sub: None,
            });
        } else if let Some(rest) = d.strip_prefix("Interface: ") {
            identity.push(Property {
                label: "PPD".into(),
                value: PropertyValue::Mono(rest.to_string()),
                sub: None,
            });
        }
    }

    Device {
        id: DeviceId::new(format!("printer:{name}")),
        kind: DeviceKind::Printer,
        name: name.to_string(),
        subtitle: Some(if enabled { "Enabled" } else { "Disabled" }.into()),
        vendor: None,
        driver: None,
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: None,
        property_groups: vec![PropertyGroup {
            title: "Printer".into(),
            properties: identity,
        }],
    }
}
