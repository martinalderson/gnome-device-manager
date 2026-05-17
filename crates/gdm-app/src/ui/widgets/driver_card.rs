//! Reusable "Driver / Firmware" AdwPreferencesGroup, dropped onto every
//! device-detail page.

use adw::prelude::*;
use gdm_data::{DriverInfo, FirmwareInfo};

use super::property_row;
use gdm_data::{PillTone, Property, PropertyValue};

pub fn build(driver: Option<&DriverInfo>, firmware: Option<&FirmwareInfo>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("Driver").build();

    if let Some(d) = driver {
        if let Some(module) = &d.module {
            group.add(&property_row::build(&Property {
                label: "Kernel module".into(),
                value: PropertyValue::Mono(module.clone()),
                sub: None,
            }));
        }
        if let Some(version) = &d.version {
            group.add(&property_row::build(&Property {
                label: "Module version".into(),
                value: PropertyValue::Text(version.clone()),
                sub: None,
            }));
        }
    }

    if let Some(fw) = firmware {
        if let Some(v) = &fw.version {
            let pill_value = if fw.update_available {
                PropertyValue::Pill {
                    text: format!("{v} · Update available"),
                    tone: PillTone::Warning,
                }
            } else {
                PropertyValue::Pill {
                    text: format!("{v} · Up to date"),
                    tone: PillTone::Success,
                }
            };
            group.add(&property_row::build(&Property {
                label: "Firmware".into(),
                value: pill_value,
                sub: fw.vendor.clone(),
            }));
        }
    }

    group
}
