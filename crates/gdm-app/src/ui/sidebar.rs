//! AdwSidebar with the four grouped sections from the mockup.

use super::pages::Section;

/// Order of sections in the sidebar (matches the four groups in the mockup).
const GROUPS: &[(&str, &[Section])] = &[
    (
        "Hardware",
        &[
            Section::Overview,
            Section::Cpu,
            Section::Memory,
            Section::Gpu,
            Section::Displays,
            Section::Storage,
        ],
    ),
    (
        "Connectivity",
        &[
            Section::Usb,
            Section::Pci,
            Section::Network,
            Section::Bluetooth,
            Section::Audio,
        ],
    ),
    ("Power & Health", &[Section::Battery, Section::Sensors]),
    ("Peripherals", &[Section::Webcams, Section::Printers]),
];

pub struct SidebarBuild {
    pub widget: adw::Sidebar,
    /// Sidebar item index → Section. AdwSidebar reports selection as a flat u32
    /// across all sections, so we keep a lookup table.
    pub order: Vec<Section>,
}

pub fn build() -> SidebarBuild {
    let sidebar = adw::Sidebar::new();
    let mut order = Vec::with_capacity(Section::ALL.len());

    for (group_title, sections) in GROUPS {
        let section = adw::SidebarSection::new();
        section.set_title(Some(group_title));
        for s in *sections {
            let item = adw::SidebarItem::builder()
                .title(s.title())
                .icon_name(s.icon())
                .build();
            section.append(item);
            order.push(*s);
        }
        sidebar.append(section);
    }

    SidebarBuild {
        widget: sidebar,
        order,
    }
}
