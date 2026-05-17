//! Landing page · system summary + 2x2 highlight grid.

use std::fs;

use adw::prelude::*;
use gdm_data::{
    providers::{BatteryProvider, CpuProvider, MemoryProvider, NetworkProvider, SensorProvider, StorageProvider},
    Device, DeviceProvider, PropertyValue,
};
use gtk::glib;

use crate::runtime;
use crate::ui::widgets::highlight_card::{self, Highlight};

pub fn build() -> gtk::Widget {
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let inner = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .margin_top(28)
        .margin_bottom(28)
        .margin_start(28)
        .margin_end(28)
        .build();
    inner.set_size_request(0, -1);

    let clamp = adw::Clamp::builder()
        .maximum_size(900)
        .child(&inner)
        .build();
    scroll.set_child(Some(&clamp));

    let inner_weak = inner.downgrade();
    glib::spawn_future_local(async move {
        // Fan out: kick off every provider on the tokio runtime, await all.
        let handle = runtime::handle().clone();
        let cpu_h = handle.spawn(async { CpuProvider.enumerate().await });
        let mem_h = handle.spawn(async { MemoryProvider.enumerate().await });
        let batt_h = handle.spawn(async { BatteryProvider.enumerate().await });
        let storage_h = handle.spawn(async { StorageProvider.enumerate().await });
        let net_h = handle.spawn(async { NetworkProvider.enumerate().await });
        let sensor_h = handle.spawn(async { SensorProvider.enumerate().await });

        let cpu = cpu_h.await.ok().and_then(Result::ok).and_then(|v| v.into_iter().next());
        let mem = mem_h.await.ok().and_then(Result::ok).and_then(|v| v.into_iter().next());
        let batt = batt_h.await.ok().and_then(Result::ok).and_then(|v| v.into_iter().next());
        let storage = storage_h.await.ok().and_then(Result::ok).unwrap_or_default();
        let net = net_h.await.ok().and_then(Result::ok).unwrap_or_default();
        let sensors = sensor_h.await.ok().and_then(Result::ok).unwrap_or_default();

        let Some(inner) = inner_weak.upgrade() else {
            return;
        };
        populate(&inner, cpu, mem, batt, storage, net, sensors);
    });

    scroll.upcast()
}

fn populate(
    inner: &gtk::Box,
    cpu: Option<Device>,
    mem: Option<Device>,
    batt: Option<Device>,
    storage: Vec<Device>,
    net: Vec<Device>,
    sensors: Vec<Device>,
) {
    inner.append(&banner(&cpu, &mem, &storage));

    let grid = gtk::Grid::builder()
        .column_spacing(12)
        .row_spacing(12)
        .column_homogeneous(true)
        .build();
    grid.attach(&battery_card(batt.as_ref()), 0, 0, 1, 1);
    grid.attach(&cpu_card(cpu.as_ref(), &sensors), 1, 0, 1, 1);
    grid.attach(&storage_card(&storage), 0, 1, 1, 1);
    grid.attach(&network_card(&net), 1, 1, 1, 1);
    inner.append(&grid);
}

fn banner(cpu: &Option<Device>, mem: &Option<Device>, storage: &[Device]) -> gtk::Widget {
    let machine_name = read_machine_name();
    let os_pretty = read_os_pretty().unwrap_or_else(|| "Linux".to_string());

    let outer = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(18)
        .build();
    outer.add_css_class("card");
    outer.add_css_class("gdm-highlight");

    let icon = gtk::Image::from_icon_name("computer-symbolic");
    icon.set_pixel_size(40);
    outer.append(&icon);

    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .build();

    let name_label = gtk::Label::new(Some(&machine_name));
    name_label.add_css_class("title-3");
    name_label.set_xalign(0.0);
    text.append(&name_label);

    let mut specs = vec![os_pretty];
    if let Some(c) = cpu {
        specs.push(short_cpu(&c.name));
    }
    if let Some(m) = mem {
        if let Some(total) = first_value(m, "Total") {
            specs.push(total);
        }
    }
    if let Some(drive) = storage.first() {
        if let Some(sub) = &drive.subtitle {
            specs.push(sub.clone());
        }
    }
    let specs_label = gtk::Label::new(Some(&specs.join(" · ")));
    specs_label.add_css_class("dim-label");
    specs_label.set_xalign(0.0);
    specs_label.set_wrap(true);
    text.append(&specs_label);

    outer.append(&text);
    outer.upcast()
}

fn battery_card(batt: Option<&Device>) -> gtk::Widget {
    match batt {
        Some(b) => {
            let pct_text = match find_pill(b, "Charge").or_else(|| find_pill_label(b)) {
                Some(t) => t,
                None => "—".to_string(),
            };
            let sub = b.subtitle.clone().unwrap_or_else(|| "—".into());
            let fraction = pct_text
                .trim_end_matches('%')
                .parse::<f64>()
                .ok()
                .map(|p| p / 100.0);
            highlight_card::build(Highlight {
                icon_name: "battery-symbolic",
                eyebrow: "Battery",
                value: &pct_text,
                sub: &sub,
                progress: fraction,
            })
        }
        None => highlight_card::build(Highlight {
            icon_name: "battery-symbolic",
            eyebrow: "Battery",
            value: "—",
            sub: "No battery present",
            progress: None,
        }),
    }
}

fn cpu_card(cpu: Option<&Device>, sensors: &[Device]) -> gtk::Widget {
    let model = cpu.map(|c| short_cpu(&c.name)).unwrap_or_else(|| "—".into());
    let temp = pick_cpu_temp(sensors);
    let value = temp.unwrap_or_else(|| model.clone());
    let sub = if value == model { String::new() } else { model };
    highlight_card::build(Highlight {
        icon_name: "processor-symbolic",
        eyebrow: "CPU",
        value: &value,
        sub: &sub,
        progress: None,
    })
}

fn pick_cpu_temp(sensors: &[Device]) -> Option<String> {
    // Look at chip names that almost certainly describe the CPU package:
    // k10temp (AMD), coretemp (Intel), zenpower (AMD), cpu_thermal (ARM).
    // Take the first temperature reading inside any matching chip.
    const CPU_CHIPS: &[&str] = &["k10temp", "coretemp", "zenpower", "cpu_thermal"];
    sensors
        .iter()
        .filter(|chip| {
            let lower = chip.name.to_lowercase();
            CPU_CHIPS.iter().any(|c| lower.contains(c))
        })
        .find_map(|chip| {
            chip.property_groups.iter().find_map(|g| {
                g.properties.iter().find_map(|p| match &p.value {
                    PropertyValue::Text(t) if t.contains("°C") => Some(t.clone()),
                    _ => None,
                })
            })
        })
}

fn storage_card(storage: &[Device]) -> gtk::Widget {
    match storage.first() {
        Some(drive) => {
            let sub = drive.subtitle.clone().unwrap_or_default();
            highlight_card::build(Highlight {
                icon_name: "drive-harddisk-symbolic",
                eyebrow: "Primary storage",
                value: &drive.name,
                sub: &sub,
                progress: None,
            })
        }
        None => highlight_card::build(Highlight {
            icon_name: "drive-harddisk-symbolic",
            eyebrow: "Storage",
            value: "—",
            sub: "No drives reported by UDisks2",
            progress: None,
        }),
    }
}

fn network_card(net: &[Device]) -> gtk::Widget {
    // Pick the first interface with a "Connected" pill.
    let active = net.iter().find(|d| {
        d.property_groups.iter().any(|g| {
            g.properties.iter().any(|p| {
                matches!(&p.value, PropertyValue::Pill { text, .. } if text == "Connected")
            })
        })
    });
    match active {
        Some(d) => highlight_card::build(Highlight {
            icon_name: "network-wired-symbolic",
            eyebrow: "Network",
            value: d.subtitle.as_deref().unwrap_or("Connected"),
            sub: &d.name,
            progress: None,
        }),
        None => highlight_card::build(Highlight {
            icon_name: "network-wired-symbolic",
            eyebrow: "Network",
            value: "—",
            sub: "No active connection",
            progress: None,
        }),
    }
}

fn read_os_pretty() -> Option<String> {
    let text = fs::read_to_string("/etc/os-release").ok()?;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            return Some(v.trim_matches('"').to_string());
        }
    }
    None
}

fn read_machine_name() -> String {
    let product = read_dmi("product_name");
    let version = read_dmi("product_version");
    let board = read_dmi("board_name");
    let vendor = read_dmi("sys_vendor").or_else(|| read_dmi("board_vendor"));

    let main = product
        .or(board)
        .map(|n| match &vendor {
            Some(v) if !n.starts_with(v.as_str()) => format!("{v} {n}"),
            _ => n,
        });

    match (main, version) {
        (Some(m), Some(v)) if !v.eq_ignore_ascii_case(&m) => format!("{m} · {v}"),
        (Some(m), _) => m,
        (None, Some(v)) => v,
        (None, None) => fs::read_to_string("/etc/hostname")
            .ok()
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "This computer".to_string()),
    }
}

fn read_dmi(field: &str) -> Option<String> {
    let value = fs::read_to_string(format!("/sys/class/dmi/id/{field}"))
        .ok()?
        .trim()
        .to_string();
    if value.is_empty() || looks_like_dmi_placeholder(&value) {
        None
    } else {
        Some(value)
    }
}

fn looks_like_dmi_placeholder(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "system product name"
            | "system version"
            | "system manufacturer"
            | "to be filled by o.e.m."
            | "to be filled by oem"
            | "default string"
            | "not specified"
            | "not applicable"
            | "no enclosure"
            | "none"
            | "oem"
            | "unknown"
            | "0"
            | "."
            | "n/a"
    )
}

fn short_cpu(name: &str) -> String {
    // Trim manufacturer noise like "(R)", "(TM)", "CPU @ 3.20GHz", etc.
    let trimmed = name
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "")
        .split(" @ ")
        .next()
        .unwrap_or(name)
        .trim()
        .to_string();
    trimmed
}

fn first_value(d: &Device, label: &str) -> Option<String> {
    for g in &d.property_groups {
        for p in &g.properties {
            if p.label == label {
                return match &p.value {
                    PropertyValue::Text(s) | PropertyValue::Mono(s) => Some(s.clone()),
                    PropertyValue::Pill { text, .. } => Some(text.clone()),
                };
            }
        }
    }
    None
}

fn find_pill(d: &Device, label: &str) -> Option<String> {
    for g in &d.property_groups {
        for p in &g.properties {
            if p.label == label {
                if let PropertyValue::Pill { text, .. } = &p.value {
                    return Some(text.clone());
                }
            }
        }
    }
    None
}

fn find_pill_label(d: &Device) -> Option<String> {
    for g in &d.property_groups {
        for p in &g.properties {
            if let PropertyValue::Pill { text, .. } = &p.value {
                return Some(text.clone());
            }
        }
    }
    None
}
