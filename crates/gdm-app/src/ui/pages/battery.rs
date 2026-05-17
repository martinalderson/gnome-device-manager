use gdm_data::providers::BatteryProvider;

use super::scaffold::single_device::{self, Config};

pub fn build() -> gtk::Widget {
    single_device::build(
        BatteryProvider,
        Config {
            title: "Battery",
            loading_text: "Reading battery state…",
            empty_icon: "battery-symbolic",
            empty_title: "No battery detected",
            empty_text: "This system reports no battery devices via UPower.",
        },
    )
}
