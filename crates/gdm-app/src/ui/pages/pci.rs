use gdm_data::providers::PciProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        PciProvider,
        Config {
            title: "PCI",
            row_icon: "preferences-system-symbolic",
            item_singular: "device",
            item_plural: "devices",
            empty_icon: "preferences-system-symbolic",
            empty_title: "No PCI devices",
            empty_text: "No PCI devices were reported by udev.",
        },
    )
}
