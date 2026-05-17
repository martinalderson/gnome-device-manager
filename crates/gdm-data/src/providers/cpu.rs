//! CPU enumeration from `/proc/cpuinfo` and `/sys/devices/system/cpu`.
//!
//! Returns a single [`Device`] (the host CPU). x86 layout is well supported;
//! on ARM the field names in `cpuinfo` differ — we surface whatever's there
//! rather than failing.

use std::collections::BTreeSet;
use std::path::Path;

use async_trait::async_trait;
use tokio::task;

use crate::model::{
    Device, DeviceId, DeviceKind, DriverInfo, Property, PropertyGroup, PropertyValue,
};
use crate::provider::{DeviceProvider, Error};

pub struct CpuProvider;

#[async_trait]
impl DeviceProvider for CpuProvider {
    fn kind(&self) -> DeviceKind {
        DeviceKind::Cpu
    }

    async fn enumerate(&self) -> Result<Vec<Device>, Error> {
        task::spawn_blocking(enumerate_blocking)
            .await
            .map_err(|e| Error::Other(format!("cpu enumeration task panicked: {e}")))?
    }
}

fn enumerate_blocking() -> Result<Vec<Device>, Error> {
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo")?;

    let mut model_name: Option<String> = None;
    let mut vendor: Option<String> = None;
    let mut microcode: Option<String> = None;
    let mut family: Option<String> = None;
    let mut model_id: Option<String> = None;
    let mut stepping: Option<String> = None;
    let mut cache_size: Option<String> = None;
    let mut flags: Option<Vec<String>> = None;
    let mut bugs: Option<Vec<String>> = None;
    let mut current_phys: Option<u32> = None;
    let mut current_core: Option<u32> = None;
    let mut current_proc: Option<u32> = None;
    let mut threads = BTreeSet::new();
    let mut cores = BTreeSet::new();
    let mut packages = BTreeSet::new();

    let mut commit_block = |phys: &mut Option<u32>,
                            core: &mut Option<u32>,
                            proc_idx: &mut Option<u32>| {
        if let Some(p) = proc_idx.take() {
            threads.insert(p);
        }
        match (phys.take(), core.take()) {
            (Some(ph), Some(co)) => {
                cores.insert((ph, co));
                packages.insert(ph);
            }
            (Some(ph), None) => {
                packages.insert(ph);
            }
            _ => {}
        }
    };

    for line in cpuinfo.lines() {
        if line.trim().is_empty() {
            commit_block(&mut current_phys, &mut current_core, &mut current_proc);
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let value = v.trim();
        match key {
            "processor" => current_proc = value.parse().ok(),
            "physical id" => current_phys = value.parse().ok(),
            "core id" => current_core = value.parse().ok(),
            "model name" => {
                model_name.get_or_insert_with(|| value.to_string());
            }
            "vendor_id" => {
                vendor.get_or_insert_with(|| value.to_string());
            }
            "microcode" => {
                microcode.get_or_insert_with(|| value.to_string());
            }
            "cpu family" => {
                family.get_or_insert_with(|| value.to_string());
            }
            "model" => {
                model_id.get_or_insert_with(|| value.to_string());
            }
            "stepping" => {
                stepping.get_or_insert_with(|| value.to_string());
            }
            "cache size" => {
                cache_size.get_or_insert_with(|| value.to_string());
            }
            "flags" => {
                flags.get_or_insert_with(|| {
                    value.split_whitespace().map(String::from).collect()
                });
            }
            "bugs" => {
                bugs.get_or_insert_with(|| {
                    value.split_whitespace().map(String::from).collect()
                });
            }
            _ => continue,
        }
    }
    // Catch a final processor block missing the trailing blank line.
    commit_block(&mut current_phys, &mut current_core, &mut current_proc);

    let name = model_name
        .clone()
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let max_freq_khz = read_freq_khz("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq");
    let min_freq_khz = read_freq_khz("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq");
    let base_freq_khz = read_freq_khz("/sys/devices/system/cpu/cpu0/cpufreq/base_frequency");
    let scaling_driver = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_driver");
    let scaling_governor = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor");

    let mut groups = Vec::new();

    // Identity
    let mut identity = vec![Property {
        label: "Model".into(),
        value: PropertyValue::Text(name.clone()),
        sub: None,
    }];
    if let Some(v) = vendor.as_deref() {
        identity.push(Property {
            label: "Vendor".into(),
            value: PropertyValue::Text(v.to_string()),
            sub: None,
        });
    }
    if let (Some(f), Some(m), Some(s)) = (&family, &model_id, &stepping) {
        identity.push(Property {
            label: "Family / Model / Stepping".into(),
            value: PropertyValue::Mono(format!("{f} / {m} / {s}")),
            sub: None,
        });
    }
    if let Some(mc) = microcode.as_deref() {
        identity.push(Property {
            label: "Microcode".into(),
            value: PropertyValue::Mono(mc.to_string()),
            sub: None,
        });
    }
    groups.push(PropertyGroup {
        title: "Identity".into(),
        properties: identity,
    });

    // Topology
    let mut topology = Vec::new();
    let pkg_n = packages.len().max(1);
    let core_n = cores.len().max(if threads.is_empty() { 1 } else { threads.len() });
    topology.push(Property {
        label: "Sockets".into(),
        value: PropertyValue::Text(pkg_n.to_string()),
        sub: None,
    });
    topology.push(Property {
        label: "Cores".into(),
        value: PropertyValue::Text(core_n.to_string()),
        sub: None,
    });
    topology.push(Property {
        label: "Threads".into(),
        value: PropertyValue::Text(threads.len().to_string()),
        sub: None,
    });
    if let Some(cs) = cache_size.as_deref() {
        topology.push(Property {
            label: "Last-level cache".into(),
            value: PropertyValue::Text(cs.to_string()),
            sub: None,
        });
    }
    groups.push(PropertyGroup {
        title: "Topology".into(),
        properties: topology,
    });

    // Frequencies
    let mut freqs = Vec::new();
    if let Some(f) = base_freq_khz {
        freqs.push(Property {
            label: "Base".into(),
            value: PropertyValue::Text(format_freq(f)),
            sub: None,
        });
    }
    if let Some(f) = max_freq_khz {
        freqs.push(Property {
            label: "Max boost".into(),
            value: PropertyValue::Text(format_freq(f)),
            sub: None,
        });
    }
    if let Some(f) = min_freq_khz {
        freqs.push(Property {
            label: "Idle".into(),
            value: PropertyValue::Text(format_freq(f)),
            sub: None,
        });
    }
    if let Some(d) = scaling_driver.as_deref() {
        freqs.push(Property {
            label: "Scaling driver".into(),
            value: PropertyValue::Mono(d.to_string()),
            sub: scaling_governor.clone(),
        });
    }
    if !freqs.is_empty() {
        groups.push(PropertyGroup {
            title: "Frequencies".into(),
            properties: freqs,
        });
    }

    // Features (truncated to the noteworthy bits to keep the page readable).
    if let Some(all_flags) = &flags {
        let notable = pick_notable_flags(all_flags);
        if !notable.is_empty() {
            groups.push(PropertyGroup {
                title: "Notable features".into(),
                properties: vec![Property {
                    label: "Supported".into(),
                    value: PropertyValue::Mono(notable.join(" · ")),
                    sub: Some(format!("{} total CPU flags", all_flags.len())),
                }],
            });
        }
    }

    // Mitigation issues are worth surfacing.
    if let Some(b) = &bugs {
        if !b.is_empty() {
            groups.push(PropertyGroup {
                title: "Known errata".into(),
                properties: vec![Property {
                    label: "Bugs".into(),
                    value: PropertyValue::Mono(b.join(" · ")),
                    sub: None,
                }],
            });
        }
    }

    Ok(vec![Device {
        id: DeviceId::new("cpu:0"),
        kind: DeviceKind::Cpu,
        name,
        subtitle: vendor.as_deref().map(str::to_string),
        vendor,
        // The CPU itself isn't bound to a kernel module the way devices are;
        // surface the cpufreq driver here so the Driver card has something
        // useful to show.
        driver: scaling_driver.map(|module| DriverInfo {
            module: Some(module),
            version: None,
            bound_since: None,
        }),
        firmware: None,
        module_info: None,
        resources: None,
        power: None,
        physical_path: Some("/sys/devices/system/cpu".to_string()),
        property_groups: groups,
    }])
}

fn read_freq_khz(path: impl AsRef<Path>) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    Some(std::fs::read_to_string(path).ok()?.trim().to_string())
}

fn format_freq(khz: u64) -> String {
    let ghz = khz as f64 / 1_000_000.0;
    if ghz >= 1.0 {
        format!("{ghz:.2} GHz")
    } else {
        format!("{} MHz", khz / 1_000)
    }
}

/// Cherry-pick the flags users actually care about (virt, security, ISA).
fn pick_notable_flags(flags: &[String]) -> Vec<&str> {
    const NOTABLE: &[&str] = &[
        "vmx", "svm", "smep", "smap", "avx", "avx2", "avx512f", "avx512vl", "aes", "sha_ni",
        "sse4_2", "rdrand", "rdseed", "amx_tile", "amx_bf16", "amx_int8", "sgx", "tsx",
    ];
    let set: BTreeSet<&str> = flags.iter().map(String::as_str).collect();
    NOTABLE.iter().copied().filter(|f| set.contains(*f)).collect()
}
