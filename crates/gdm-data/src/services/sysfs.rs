//! PCI resources + runtime power-management state, read straight from sysfs.
//!
//! No subprocess, no DBus — these helpers run inline inside the scaffold's
//! existing `spawn_blocking` and complete in microseconds per device.

use std::fs;
use std::path::Path;

use crate::model::{Device, DeviceResources, IoRegion, MemoryRegion, PowerInfo};

/// Populate `resources` and `power` on every device whose `physical_path`
/// points at a sysfs directory we can read.
pub fn enrich(devices: &mut [Device]) {
    for device in devices {
        if device.resources.is_none() {
            if let Some(path) = &device.physical_path {
                device.resources = read_pci_resources(Path::new(path));
            }
        }
        if device.power.is_none() {
            if let Some(path) = &device.physical_path {
                device.power = read_power_info(Path::new(path));
            }
        }
    }
}

/// Returns `None` for non-PCI devices (no `resource` file) or when every BAR
/// is empty.
pub fn read_pci_resources(sysfs_path: &Path) -> Option<DeviceResources> {
    let resource_file = sysfs_path.join("resource");
    if !resource_file.exists() {
        return None;
    }

    let irq = fs::read_to_string(sysfs_path.join("irq"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .filter(|n: &u32| *n > 0);

    let text = fs::read_to_string(&resource_file).ok()?;
    let mut memory = Vec::new();
    let mut io_ports = Vec::new();

    for (i, line) in text.lines().enumerate() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let start = parse_hex(parts[0])?;
        let end = parse_hex(parts[1])?;
        let flags = parse_hex(parts[2])?;
        if start == 0 && end == 0 {
            continue;
        }
        let size = end.saturating_sub(start).saturating_add(1);

        // Linux pci sysfs flag bits (from include/linux/ioport.h):
        //   0x100 = IORESOURCE_IO
        //   0x200 = IORESOURCE_MEM
        //   0x008 = IORESOURCE_PREFETCH
        if flags & 0x100 != 0 {
            io_ports.push(IoRegion { bar: i, start, size });
        } else if flags & 0x200 != 0 {
            memory.push(MemoryRegion {
                bar: i,
                start,
                size,
                prefetchable: flags & 0x8 != 0,
            });
        }
    }

    if irq.is_none() && memory.is_empty() && io_ports.is_empty() {
        return None;
    }

    Some(DeviceResources {
        irq,
        memory,
        io_ports,
    })
}

/// Returns `None` when no `power/` directory exists or every field is empty.
pub fn read_power_info(sysfs_path: &Path) -> Option<PowerInfo> {
    let power = sysfs_path.join("power");
    if !power.exists() {
        return None;
    }

    let read_str = |name: &str| {
        fs::read_to_string(power.join(name))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let read_u64 = |name: &str| read_str(name).and_then(|s| s.parse().ok());

    let info = PowerInfo {
        runtime_status: read_str("runtime_status"),
        control: read_str("control"),
        active_time_ms: read_u64("runtime_active_time"),
        suspended_time_ms: read_u64("runtime_suspended_time"),
    };

    if info.runtime_status.is_none()
        && info.control.is_none()
        && info.active_time_ms.is_none()
        && info.suspended_time_ms.is_none()
    {
        None
    } else {
        Some(info)
    }
}

fn parse_hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}
