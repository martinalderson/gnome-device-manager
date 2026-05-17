//! Kernel module enrichment via `modinfo` + `/sys/module/<name>/`.
//!
//! Mirrors the fwupd annotate pattern: build a service per page-load, run
//! `annotate(&mut [Device])`, and each device whose `driver.module` resolves
//! gets its `module_info` populated.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::{Device, ModuleInfo, ModuleParameter};

pub struct ModInfoService {
    cache: HashMap<String, Option<ModuleInfo>>,
}

impl ModInfoService {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    /// Populate `module_info` for every device whose `driver.module` resolves.
    pub fn annotate(&mut self, devices: &mut [Device]) {
        for device in devices {
            if device.module_info.is_some() {
                continue;
            }
            let Some(module) = device
                .driver
                .as_ref()
                .and_then(|d| d.module.as_deref())
            else {
                continue;
            };
            if let Some(info) = self.lookup(module).cloned() {
                device.module_info = Some(info);
            }
        }
    }

    fn lookup(&mut self, module: &str) -> Option<&ModuleInfo> {
        if !self.cache.contains_key(module) {
            self.cache.insert(module.to_string(), fetch(module));
        }
        self.cache.get(module).and_then(|opt| opt.as_ref())
    }
}

impl Default for ModInfoService {
    fn default() -> Self {
        Self::new()
    }
}

fn fetch(module: &str) -> Option<ModuleInfo> {
    let output = Command::new("modinfo").arg(module).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);

    let mut info = ModuleInfo::default();
    let mut current_key: Option<String> = None;
    let mut current_value = String::new();

    let flush = |info: &mut ModuleInfo, key: Option<&str>, value: &str| {
        let Some(key) = key else { return };
        let value = value.trim();
        if value.is_empty() {
            return;
        }
        match key {
            "filename" => info.filename = Some(value.to_string()),
            "license" => info.license = Some(value.to_string()),
            "description" => info.description = Some(value.to_string()),
            "author" => info.authors.push(value.to_string()),
            "intree" => info.in_tree = value == "Y",
            "signer" => info.signer = Some(value.to_string()),
            "sig_key" => info.sig_key = Some(value.to_string()),
            "depends" => {
                info.depends = value
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "firmware" => info.required_firmware.push(value.to_string()),
            _ => {}
        }
    };

    for line in text.lines() {
        if let Some((key, val)) = split_field(line) {
            // Commit the previous multi-line field.
            flush(&mut info, current_key.as_deref(), &current_value);
            current_key = Some(key.to_string());
            current_value = val.to_string();
        } else if current_key.is_some() {
            // Continuation line for fields like `sig_key` which span lines.
            current_value.push(' ');
            current_value.push_str(line.trim());
        }
    }
    flush(&mut info, current_key.as_deref(), &current_value);

    // Holders: other modules that depend on this one (from sysfs).
    let holders_dir = Path::new("/sys/module").join(module).join("holders");
    if let Ok(entries) = fs::read_dir(&holders_dir) {
        for entry in entries.flatten() {
            info.used_by
                .push(entry.file_name().to_string_lossy().into_owned());
        }
        info.used_by.sort();
    }

    // Parameters: each file under /sys/module/<name>/parameters/ is one knob.
    let params_dir = Path::new("/sys/module").join(module).join("parameters");
    if let Ok(entries) = fs::read_dir(&params_dir) {
        let mut params: Vec<ModuleParameter> = entries
            .flatten()
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let value = fs::read_to_string(entry.path())
                    .ok()
                    .map(|s| s.trim().to_string());
                ModuleParameter { name, value }
            })
            .collect();
        params.sort_by(|a, b| a.name.cmp(&b.name));
        info.parameters = params;
    }

    Some(info)
}

/// Split a modinfo line into `(key, value)` if it starts with `"<key>:"`.
/// Continuation lines (used by long fields like `sig_key`) are indented and
/// don't match — they're handled by the caller.
fn split_field(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    // A key is ASCII letters/underscore followed by a colon.
    let colon = line.find(':')?;
    let key = &line[..colon];
    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || b == b'_')
    {
        return None;
    }
    // Modinfo emits "<key>:<spaces><value>".
    let rest = &line[colon + 1..];
    let value = rest.trim_start();
    // Sanity: continuation lines start with whitespace which would never reach
    // here because they wouldn't have a key matching alphabetics.
    let _ = bytes; // suppress unused warning
    Some((key, value))
}
