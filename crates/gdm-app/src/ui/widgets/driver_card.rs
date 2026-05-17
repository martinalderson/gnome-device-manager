//! Build the Driver / Files / Parameters / Firmware / Resources / Power
//! groups appended at the bottom of every device-detail page.

use adw::prelude::*;
use gdm_data::{
    Device, DeviceResources, DriverInfo, FirmwareInfo, ModuleInfo, PillTone, PowerInfo,
    Property, PropertyValue,
};

use super::property_row;

const LONG_LIST_THRESHOLD: usize = 5;

/// Returns 1–6 groups depending on what's present on the device.
pub fn build_groups(device: &Device) -> Vec<adw::PreferencesGroup> {
    let mut groups = Vec::new();
    if let Some(g) = driver_group(device.driver.as_ref(), device.module_info.as_ref()) {
        groups.push(g);
    }
    if let Some(fw) = device.firmware.as_ref() {
        if let Some(g) = firmware_group(fw) {
            groups.push(g);
        }
    }
    if let Some(mi) = device.module_info.as_ref() {
        if let Some(g) = module_files_group(mi) {
            groups.push(g);
        }
        if let Some(g) = module_params_group(mi) {
            groups.push(g);
        }
        if let Some(g) = required_firmware_group(mi) {
            groups.push(g);
        }
    }
    if let Some(r) = device.resources.as_ref() {
        if let Some(g) = resources_group(r) {
            groups.push(g);
        }
    }
    if let Some(p) = device.power.as_ref() {
        if let Some(g) = power_group(p) {
            groups.push(g);
        }
    }
    groups
}

fn driver_group(
    driver: Option<&DriverInfo>,
    module: Option<&ModuleInfo>,
) -> Option<adw::PreferencesGroup> {
    let driver = driver?;
    if driver.module.is_none() && module.is_none() {
        return None;
    }
    let group = adw::PreferencesGroup::builder().title("Driver").build();
    if let Some(name) = &driver.module {
        group.add(&property_row::build(&Property {
            label: "Kernel module".into(),
            value: PropertyValue::Mono(name.clone()),
            sub: module.and_then(|m| m.description.clone()),
        }));
    }
    if let Some(v) = &driver.version {
        group.add(&property_row::build(&Property {
            label: "Module version".into(),
            value: PropertyValue::Text(v.clone()),
            sub: None,
        }));
    }
    if let Some(m) = module {
        if let Some(license) = &m.license {
            group.add(&property_row::build(&Property {
                label: "License".into(),
                value: PropertyValue::Text(license.clone()),
                sub: if m.in_tree {
                    Some("Ships with the kernel tree".into())
                } else {
                    Some("Out-of-tree module".into())
                },
            }));
        }
        if !m.authors.is_empty() {
            group.add(&property_row::build(&Property {
                label: if m.authors.len() == 1 { "Author" } else { "Authors" }.into(),
                value: PropertyValue::Text(m.authors.join(", ")),
                sub: None,
            }));
        }
    }
    Some(group)
}

fn firmware_group(fw: &FirmwareInfo) -> Option<adw::PreferencesGroup> {
    let version = fw.version.as_ref()?;
    let group = adw::PreferencesGroup::builder().title("Firmware").build();
    let pill = if fw.update_available {
        PropertyValue::Pill {
            text: format!("{version} · Update available"),
            tone: PillTone::Warning,
        }
    } else {
        PropertyValue::Pill {
            text: format!("{version} · Up to date"),
            tone: PillTone::Success,
        }
    };
    group.add(&property_row::build(&Property {
        label: "Reported by fwupd".into(),
        value: pill,
        sub: fw.vendor.clone(),
    }));
    Some(group)
}

fn module_files_group(m: &ModuleInfo) -> Option<adw::PreferencesGroup> {
    if m.filename.is_none()
        && m.depends.is_empty()
        && m.used_by.is_empty()
        && m.signer.is_none()
    {
        return None;
    }
    let group = adw::PreferencesGroup::builder()
        .title("Module file")
        .build();
    if let Some(f) = &m.filename {
        group.add(&property_row::build(&Property {
            label: "Path".into(),
            value: PropertyValue::Mono(f.clone()),
            sub: None,
        }));
    }
    if !m.depends.is_empty() {
        group.add(&property_row::build(&Property {
            label: "Depends on".into(),
            value: PropertyValue::Mono(m.depends.join(", ")),
            sub: Some(format!("{} module{}", m.depends.len(), if m.depends.len() == 1 { "" } else { "s" })),
        }));
    }
    if !m.used_by.is_empty() {
        group.add(&property_row::build(&Property {
            label: "Used by".into(),
            value: PropertyValue::Mono(m.used_by.join(", ")),
            sub: Some(format!("{} module{}", m.used_by.len(), if m.used_by.len() == 1 { "" } else { "s" })),
        }));
    }
    if let Some(signer) = &m.signer {
        group.add(&property_row::build(&Property {
            label: "Signed by".into(),
            value: PropertyValue::Text(signer.clone()),
            sub: m.sig_key.as_ref().map(|k| format!("Key {}", k)),
        }));
    }
    Some(group)
}

fn module_params_group(m: &ModuleInfo) -> Option<adw::PreferencesGroup> {
    if m.parameters.is_empty() {
        return None;
    }
    let group = adw::PreferencesGroup::builder()
        .title("Module parameters")
        .description(format!(
            "{} runtime knob{} (read /sys/module/.../parameters/)",
            m.parameters.len(),
            if m.parameters.len() == 1 { "" } else { "s" }
        ))
        .build();

    let inside_expander = m.parameters.len() > LONG_LIST_THRESHOLD;
    let expander = if inside_expander {
        let exp = adw::ExpanderRow::builder()
            .title("Show all parameters")
            .expanded(false)
            .build();
        Some(exp)
    } else {
        None
    };

    for param in &m.parameters {
        let row = property_row::build(&Property {
            label: param.name.clone(),
            value: param
                .value
                .clone()
                .map(PropertyValue::Mono)
                .unwrap_or_else(|| PropertyValue::Text("—".into())),
            sub: None,
        });
        if let Some(exp) = &expander {
            exp.add_row(&row);
        } else {
            group.add(&row);
        }
    }
    if let Some(exp) = expander {
        group.add(&exp);
    }
    Some(group)
}

fn required_firmware_group(m: &ModuleInfo) -> Option<adw::PreferencesGroup> {
    if m.required_firmware.is_empty() {
        return None;
    }
    let group = adw::PreferencesGroup::builder()
        .title("Required firmware")
        .description(format!(
            "{} blob{} declared by this driver",
            m.required_firmware.len(),
            if m.required_firmware.len() == 1 { "" } else { "s" }
        ))
        .build();

    let inside_expander = m.required_firmware.len() > LONG_LIST_THRESHOLD;
    let expander = if inside_expander {
        let exp = adw::ExpanderRow::builder()
            .title(format!("Show all {} files", m.required_firmware.len()))
            .expanded(false)
            .build();
        Some(exp)
    } else {
        None
    };

    for path in &m.required_firmware {
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(path).as_str())
            .css_classes(["monospace"])
            .build();
        if let Some(exp) = &expander {
            exp.add_row(&row);
        } else {
            group.add(&row);
        }
    }
    if let Some(exp) = expander {
        group.add(&exp);
    }
    Some(group)
}

fn resources_group(r: &DeviceResources) -> Option<adw::PreferencesGroup> {
    if r.irq.is_none() && r.memory.is_empty() && r.io_ports.is_empty() {
        return None;
    }
    let group = adw::PreferencesGroup::builder().title("Resources").build();
    if let Some(irq) = r.irq {
        group.add(&property_row::build(&Property {
            label: "Interrupt".into(),
            value: PropertyValue::Mono(format!("IRQ {irq}")),
            sub: None,
        }));
    }
    for region in &r.memory {
        let end = region.start.saturating_add(region.size.saturating_sub(1));
        group.add(&property_row::build(&Property {
            label: format!("Memory · BAR{}", region.bar),
            value: PropertyValue::Mono(format!("0x{:x}–0x{:x}", region.start, end)),
            sub: Some(format!(
                "{}{}",
                human_bytes(region.size),
                if region.prefetchable { " · prefetchable" } else { "" }
            )),
        }));
    }
    for region in &r.io_ports {
        let end = region.start.saturating_add(region.size.saturating_sub(1));
        group.add(&property_row::build(&Property {
            label: format!("I/O ports · BAR{}", region.bar),
            value: PropertyValue::Mono(format!("0x{:x}–0x{:x}", region.start, end)),
            sub: Some(format!("{} bytes", region.size)),
        }));
    }
    Some(group)
}

fn power_group(p: &PowerInfo) -> Option<adw::PreferencesGroup> {
    if p.runtime_status.is_none()
        && p.control.is_none()
        && p.active_time_ms.is_none()
        && p.suspended_time_ms.is_none()
    {
        return None;
    }
    let group = adw::PreferencesGroup::builder()
        .title("Power management")
        .build();
    if let Some(status) = &p.runtime_status {
        let tone = match status.as_str() {
            "active" => PillTone::Success,
            "suspended" => PillTone::Neutral,
            _ => PillTone::Warning,
        };
        group.add(&property_row::build(&Property {
            label: "Runtime status".into(),
            value: PropertyValue::Pill {
                text: status.clone(),
                tone,
            },
            sub: p
                .control
                .as_ref()
                .map(|c| format!("Control: {c}")),
        }));
    }
    if let (Some(active), Some(suspended)) = (p.active_time_ms, p.suspended_time_ms) {
        let total = active.saturating_add(suspended);
        let pct = if total > 0 {
            (active as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        group.add(&property_row::build(&Property {
            label: "Time active".into(),
            value: PropertyValue::Text(format_duration_ms(active)),
            sub: Some(format!("{pct:.0}% of {}", format_duration_ms(total))),
        }));
    } else if let Some(active) = p.active_time_ms {
        group.add(&property_row::build(&Property {
            label: "Time active".into(),
            value: PropertyValue::Text(format_duration_ms(active)),
            sub: None,
        }));
    }
    Some(group)
}

fn human_bytes(b: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    if b >= GB {
        format!("{:.1} GiB", b as f64 / GB as f64)
    } else if b >= MB {
        format!("{:.0} MiB", b as f64 / MB as f64)
    } else if b >= KB {
        format!("{:.0} KiB", b as f64 / KB as f64)
    } else {
        format!("{b} B")
    }
}

fn format_duration_ms(ms: u64) -> String {
    let s = ms / 1000;
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let sec = s % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {sec:02}s")
    } else {
        format!("{sec}s")
    }
}

use gtk::glib;
