//! Sidebar sections + per-page widget factory.
//!
//! Each variant of [`Section`] maps to one sidebar row and one page in the
//! content ViewStack. Real pages live in submodules; sections without an
//! implementation yet fall back to [`placeholder`].

use gdm_data::DeviceKind;

pub mod audio;
pub mod battery;
pub mod bluetooth;
pub mod cpu;
pub mod displays;
pub mod gpu;
pub mod memory;
pub mod network;
pub mod overview;
pub mod pci;
pub mod printers;
pub mod scaffold;
pub mod sensors;
pub mod storage;
pub mod usb;
pub mod webcams;

/// The 14 sidebar entries, in display order. `Overview` has no `DeviceKind`
/// since it aggregates across kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Overview,
    Cpu,
    Memory,
    Gpu,
    Displays,
    Storage,
    Usb,
    Pci,
    Network,
    Bluetooth,
    Audio,
    Battery,
    Sensors,
    Webcams,
    Printers,
}

impl Section {
    pub const ALL: &'static [Section] = &[
        Section::Overview,
        Section::Cpu,
        Section::Memory,
        Section::Gpu,
        Section::Displays,
        Section::Storage,
        Section::Usb,
        Section::Pci,
        Section::Network,
        Section::Bluetooth,
        Section::Audio,
        Section::Battery,
        Section::Sensors,
        Section::Webcams,
        Section::Printers,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Section::Overview => "overview",
            Section::Cpu => "cpu",
            Section::Memory => "memory",
            Section::Gpu => "gpu",
            Section::Displays => "displays",
            Section::Storage => "storage",
            Section::Usb => "usb",
            Section::Pci => "pci",
            Section::Network => "network",
            Section::Bluetooth => "bluetooth",
            Section::Audio => "audio",
            Section::Battery => "battery",
            Section::Sensors => "sensors",
            Section::Webcams => "webcams",
            Section::Printers => "printers",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Cpu => "CPU",
            Section::Memory => "Memory",
            Section::Gpu => "GPU",
            Section::Displays => "Displays",
            Section::Storage => "Storage",
            Section::Usb => "USB",
            Section::Pci => "PCI",
            Section::Network => "Network",
            Section::Bluetooth => "Bluetooth",
            Section::Audio => "Audio",
            Section::Battery => "Battery",
            Section::Sensors => "Sensors",
            Section::Webcams => "Webcams",
            Section::Printers => "Printers",
        }
    }

    /// Symbolic icon name. We use widely-shipped Adwaita names where possible;
    /// missing ones get bundled custom icons in a later task.
    pub fn icon(self) -> &'static str {
        match self {
            Section::Overview => "view-grid-symbolic",
            Section::Cpu => "processor-symbolic",
            Section::Memory => "memory-symbolic",
            Section::Gpu => "video-display-symbolic",
            Section::Displays => "preferences-desktop-display-symbolic",
            Section::Storage => "drive-harddisk-symbolic",
            Section::Usb => "media-removable-symbolic",
            Section::Pci => "preferences-system-symbolic",
            Section::Network => "network-wired-symbolic",
            Section::Bluetooth => "bluetooth-symbolic",
            Section::Audio => "audio-card-symbolic",
            Section::Battery => "battery-symbolic",
            Section::Sensors => "sensors-temperature-symbolic",
            Section::Webcams => "camera-web-symbolic",
            Section::Printers => "printer-symbolic",
        }
    }

    /// The corresponding `DeviceKind`, when there is one. `Overview` is `None`
    /// because it aggregates across kinds.
    #[allow(dead_code)] // wired by the per-domain page tasks
    pub fn device_kind(self) -> Option<DeviceKind> {
        Some(match self {
            Section::Overview => return None,
            Section::Cpu => DeviceKind::Cpu,
            Section::Memory => DeviceKind::Memory,
            Section::Gpu => DeviceKind::Gpu,
            Section::Displays => DeviceKind::Display,
            Section::Storage => DeviceKind::Storage,
            Section::Usb => DeviceKind::Usb,
            Section::Pci => DeviceKind::Pci,
            Section::Network => DeviceKind::Network,
            Section::Bluetooth => DeviceKind::Bluetooth,
            Section::Audio => DeviceKind::Audio,
            Section::Battery => DeviceKind::Battery,
            Section::Sensors => DeviceKind::Sensor,
            Section::Webcams => DeviceKind::Webcam,
            Section::Printers => DeviceKind::Printer,
        })
    }
}

/// Build the widget for a given section, dispatching to the real
/// implementation when present.
pub fn build_for(section: Section) -> gtk::Widget {
    match section {
        Section::Audio => audio::build(),
        Section::Battery => battery::build(),
        Section::Bluetooth => bluetooth::build(),
        Section::Cpu => cpu::build(),
        Section::Displays => displays::build(),
        Section::Gpu => gpu::build(),
        Section::Memory => memory::build(),
        Section::Network => network::build(),
        Section::Overview => overview::build(),
        Section::Pci => pci::build(),
        Section::Printers => printers::build(),
        Section::Sensors => sensors::build(),
        Section::Storage => storage::build(),
        Section::Usb => usb::build(),
        Section::Webcams => webcams::build(),
    }
}
