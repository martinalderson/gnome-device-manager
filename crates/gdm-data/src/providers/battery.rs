//! Battery and line-power enumeration via UPower DBus.

use async_trait::async_trait;
use zbus::{proxy, zvariant::OwnedObjectPath, Connection};

use crate::model::{
    Device, DeviceId, DeviceKind, PillTone, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct BatteryProvider;

#[async_trait]
impl DeviceProvider for BatteryProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Battery
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        let conn = Connection::system()
            .await
            .map_err(|e| Error::DBus(format!("system bus: {e}")))?;
        let upower = UPowerProxy::new(&conn).await.map_err(|e| {
            tracing::warn!(?e, "UPower not reachable");
            Error::Unavailable("UPower")
        })?;
        let paths = upower
            .enumerate_devices()
            .await
            .map_err(|e| Error::DBus(format!("EnumerateDevices: {e}")))?;

        let mut devices = Vec::new();
        for path in paths {
            match DeviceProxy::builder(&conn).path(path.clone()) {
                Ok(builder) => match builder.build().await {
                    Ok(proxy) => match read_device(&proxy, path.as_str()).await {
                        Ok(Some(device)) => devices.push(device),
                        Ok(None) => {}
                        Err(e) => tracing::warn!(?path, "failed to read upower device: {e}"),
                    },
                    Err(e) => tracing::warn!(?path, "failed to build device proxy: {e}"),
                },
                Err(e) => tracing::warn!(?path, "invalid object path: {e}"),
            }
        }

        Ok(devices)
    }
}

#[proxy(
    interface = "org.freedesktop.UPower",
    default_service = "org.freedesktop.UPower",
    default_path = "/org/freedesktop/UPower"
)]
trait UPower {
    fn enumerate_devices(&self) -> zbus::Result<Vec<OwnedObjectPath>>;
}

#[proxy(
    interface = "org.freedesktop.UPower.Device",
    default_service = "org.freedesktop.UPower"
)]
trait Device {
    #[zbus(property)]
    fn type_(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn is_present(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn native_path(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn vendor(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn model(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn serial(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn percentage(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn state(&self) -> zbus::Result<u32>;
    #[zbus(property)]
    fn energy(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn energy_full(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn energy_full_design(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn energy_rate(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn capacity(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn voltage(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn temperature(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn time_to_empty(&self) -> zbus::Result<i64>;
    #[zbus(property)]
    fn time_to_full(&self) -> zbus::Result<i64>;
    #[zbus(property)]
    fn technology(&self) -> zbus::Result<u32>;
}

async fn read_device(
    proxy: &DeviceProxy<'_>,
    path: &str,
) -> Result<Option<Device>, zbus::Error> {
    let kind = proxy.type_().await?;
    // 2 = Battery, 3 = UPS. Everything else (line power, mouse, keyboard…) is
    // available too but we focus on the battery page on the device. Mice and
    // keyboards already appear under Bluetooth/USB.
    if kind != 2 && kind != 3 {
        return Ok(None);
    }
    if !proxy.is_present().await.unwrap_or(true) {
        return Ok(None);
    }

    let model = proxy.model().await.unwrap_or_default();
    let vendor = proxy.vendor().await.unwrap_or_default();
    let serial = proxy.serial().await.unwrap_or_default();
    let percentage = proxy.percentage().await.unwrap_or(f64::NAN);
    let state = proxy.state().await.unwrap_or(0);
    let energy = proxy.energy().await.unwrap_or(0.0);
    let energy_full = proxy.energy_full().await.unwrap_or(0.0);
    let energy_full_design = proxy.energy_full_design().await.unwrap_or(0.0);
    let energy_rate = proxy.energy_rate().await.unwrap_or(0.0);
    let capacity = proxy.capacity().await.unwrap_or(0.0);
    let voltage = proxy.voltage().await.unwrap_or(0.0);
    let temperature = proxy.temperature().await.unwrap_or(0.0);
    let time_to_empty = proxy.time_to_empty().await.unwrap_or(0);
    let time_to_full = proxy.time_to_full().await.unwrap_or(0);
    let technology = proxy.technology().await.unwrap_or(0);
    let native_path = proxy.native_path().await.unwrap_or_default();

    let name = if !model.is_empty() {
        model.clone()
    } else {
        "Battery".to_string()
    };

    let state_str = match state {
        1 => "Charging",
        2 => "Discharging",
        3 => "Empty",
        4 => "Fully charged",
        5 => "Pending charge",
        6 => "Pending discharge",
        _ => "Unknown",
    };

    let mut groups = Vec::new();

    // Status
    let mut status = vec![Property {
        label: "Charge".into(),
        value: PropertyValue::Pill {
            text: format!("{:.0}%", percentage),
            tone: percentage_tone(percentage, state),
        },
        sub: Some(state_str.to_string()),
    }];
    if state == 2 && time_to_empty > 0 {
        status.push(Property {
            label: "Time remaining".into(),
            value: PropertyValue::Text(format_duration(time_to_empty)),
            sub: None,
        });
    } else if state == 1 && time_to_full > 0 {
        status.push(Property {
            label: "Time to full".into(),
            value: PropertyValue::Text(format_duration(time_to_full)),
            sub: None,
        });
    }
    if energy_rate.abs() > 0.01 {
        let direction = if state == 1 { "+" } else { "−" };
        status.push(Property {
            label: "Power draw".into(),
            value: PropertyValue::Text(format!("{direction}{:.1} W", energy_rate)),
            sub: None,
        });
    }
    groups.push(PropertyGroup {
        title: "Status".into(),
        properties: status,
    });

    // Charge / energy
    let mut charge = Vec::new();
    if energy_full > 0.0 {
        charge.push(Property {
            label: "Energy".into(),
            value: PropertyValue::Text(format!("{energy:.1} Wh of {energy_full:.1} Wh")),
            sub: None,
        });
    }
    if energy_full_design > 0.0 {
        charge.push(Property {
            label: "Design capacity".into(),
            value: PropertyValue::Text(format!("{energy_full_design:.1} Wh")),
            sub: None,
        });
    }
    if voltage > 0.0 {
        charge.push(Property {
            label: "Voltage".into(),
            value: PropertyValue::Text(format!("{voltage:.2} V")),
            sub: None,
        });
    }
    if !charge.is_empty() {
        groups.push(PropertyGroup {
            title: "Energy".into(),
            properties: charge,
        });
    }

    // Health
    let mut health = Vec::new();
    if capacity > 0.0 {
        let pct = capacity;
        let tone = if pct > 80.0 {
            PillTone::Success
        } else if pct > 60.0 {
            PillTone::Warning
        } else {
            PillTone::Danger
        };
        health.push(Property {
            label: "Health".into(),
            value: PropertyValue::Pill {
                text: format!("{pct:.0}%"),
                tone,
            },
            sub: Some("Of original design capacity".to_string()),
        });
    }
    if temperature.is_finite() && temperature > 0.0 {
        health.push(Property {
            label: "Temperature".into(),
            value: PropertyValue::Text(format!("{temperature:.1} °C")),
            sub: None,
        });
    }
    if technology != 0 {
        health.push(Property {
            label: "Technology".into(),
            value: PropertyValue::Text(technology_str(technology).to_string()),
            sub: None,
        });
    }
    if !health.is_empty() {
        groups.push(PropertyGroup {
            title: "Health".into(),
            properties: health,
        });
    }

    // Identity (last so the user sees status first)
    let mut identity = Vec::new();
    if !vendor.is_empty() {
        identity.push(Property {
            label: "Vendor".into(),
            value: PropertyValue::Text(vendor.clone()),
            sub: None,
        });
    }
    if !model.is_empty() {
        identity.push(Property {
            label: "Model".into(),
            value: PropertyValue::Text(model.clone()),
            sub: None,
        });
    }
    if !serial.is_empty() {
        identity.push(Property {
            label: "Serial".into(),
            value: PropertyValue::Mono(serial.clone()),
            sub: None,
        });
    }
    if !identity.is_empty() {
        groups.push(PropertyGroup {
            title: "Identity".into(),
            properties: identity,
        });
    }

    Ok(Some(Device {
        id: DeviceId::new(path.to_string()),
        kind: DeviceKind::Battery,
        name,
        subtitle: Some(state_str.to_string()),
        vendor: if vendor.is_empty() { None } else { Some(vendor) },
        driver: None,
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: if native_path.is_empty() {
            None
        } else {
            Some(native_path)
        },
        property_groups: groups,
    }))
}

fn percentage_tone(pct: f64, state: u32) -> PillTone {
    if state == 1 || state == 4 {
        // Charging or full
        PillTone::Success
    } else if pct > 50.0 {
        PillTone::Success
    } else if pct > 20.0 {
        PillTone::Warning
    } else {
        PillTone::Danger
    }
}

fn format_duration(seconds: i64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    if h > 0 {
        format!("{h} h {m:02} min")
    } else {
        format!("{m} min")
    }
}

fn technology_str(n: u32) -> &'static str {
    match n {
        1 => "Lithium-ion",
        2 => "Lithium polymer",
        3 => "Lithium iron phosphate",
        4 => "Lead acid",
        5 => "Nickel cadmium",
        6 => "Nickel metal hydride",
        _ => "Unknown",
    }
}

