use gdm_data::providers::UsbProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        UsbProvider,
        Config {
            title: "USB",
            row_icon: "media-removable-symbolic",
            item_singular: "device",
            item_plural: "devices",
            empty_icon: "media-removable-symbolic",
            empty_title: "No USB devices",
            empty_text: "No USB devices were reported by udev.",
        },
    )
}
