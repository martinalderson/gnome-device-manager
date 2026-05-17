use gdm_data::providers::BluetoothProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        BluetoothProvider,
        Config {
            title: "Bluetooth",
            row_icon: "bluetooth-symbolic",
            item_singular: "device",
            item_plural: "devices",
            empty_icon: "bluetooth-symbolic",
            empty_title: "No Bluetooth devices",
            empty_text: "BlueZ reported no adapters or known devices.",
        },
    )
}
