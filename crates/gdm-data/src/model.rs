//! Core types shared across providers and consumed by the UI.

use std::fmt;
use std::sync::Arc;
use std::time::SystemTime;

/// One of the device domains the app surfaces. Each `DeviceProvider` reports a
/// single kind. The UI sidebar mirrors this enum 1:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Cpu,
    Memory,
    Gpu,
    Display,
    Storage,
    Usb,
    Pci,
    Network,
    Bluetooth,
    Audio,
    Battery,
    Sensor,
    Webcam,
    Printer,
}

impl DeviceKind {
    /// Stable machine-readable id, used as DBus action names and resource keys.
    pub fn slug(self) -> &'static str {
        match self {
            DeviceKind::Cpu => "cpu",
            DeviceKind::Memory => "memory",
            DeviceKind::Gpu => "gpu",
            DeviceKind::Display => "display",
            DeviceKind::Storage => "storage",
            DeviceKind::Usb => "usb",
            DeviceKind::Pci => "pci",
            DeviceKind::Network => "network",
            DeviceKind::Bluetooth => "bluetooth",
            DeviceKind::Audio => "audio",
            DeviceKind::Battery => "battery",
            DeviceKind::Sensor => "sensor",
            DeviceKind::Webcam => "webcam",
            DeviceKind::Printer => "printer",
        }
    }
}

/// Opaque, provider-defined identifier. Stable across re-enumerations so the UI
/// can preserve selection. Typically derived from the sysfs path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeviceId(Arc<str>);

impl DeviceId {
    pub fn new(s: impl Into<Arc<str>>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Kernel driver currently bound to a device.
#[derive(Debug, Clone, Default)]
pub struct DriverInfo {
    /// Kernel module name (e.g. "usbhid", "nvme", "amdgpu").
    pub module: Option<String>,
    /// Module version reported by `modinfo`, when available.
    pub version: Option<String>,
    /// When the driver was bound to the device. `None` if unknown.
    pub bound_since: Option<SystemTime>,
}

/// Firmware metadata, usually sourced from fwupd.
#[derive(Debug, Clone, Default)]
pub struct FirmwareInfo {
    pub version: Option<String>,
    pub vendor: Option<String>,
    /// Whether fwupd reports a newer release is available.
    pub update_available: bool,
}

/// One device, presented to the UI.
#[derive(Debug, Clone)]
pub struct Device {
    pub id: DeviceId,
    pub kind: DeviceKind,
    /// Primary line in lists and the device-detail header.
    pub name: String,
    /// Secondary line in lists (e.g. "Bus 001 · Device 014").
    pub subtitle: Option<String>,
    /// Vendor display name, when known.
    pub vendor: Option<String>,
    pub driver: Option<DriverInfo>,
    pub firmware: Option<FirmwareInfo>,
    /// Sysfs path or equivalent — used to cross-reference with fwupd.
    pub physical_path: Option<String>,
    /// Provider-defined groups rendered as AdwPreferencesGroup blocks.
    pub property_groups: Vec<PropertyGroup>,
}

#[derive(Debug, Clone)]
pub struct PropertyGroup {
    pub title: String,
    pub properties: Vec<Property>,
}

#[derive(Debug, Clone)]
pub struct Property {
    pub label: String,
    pub value: PropertyValue,
    /// Optional sub-label rendered under the main label.
    pub sub: Option<String>,
}

#[derive(Debug, Clone)]
pub enum PropertyValue {
    /// Regular text (selectable). The default presentation.
    Text(String),
    /// Render in monospace — for IDs, hashes, MODALIAS, MAC addresses.
    Mono(String),
    /// Coloured pill (Status / Up to date / Failed).
    Pill { text: String, tone: PillTone },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PillTone {
    Neutral,
    Success,
    Warning,
    Danger,
}

impl From<&str> for PropertyValue {
    fn from(s: &str) -> Self {
        PropertyValue::Text(s.to_string())
    }
}

impl From<String> for PropertyValue {
    fn from(s: String) -> Self {
        PropertyValue::Text(s)
    }
}
