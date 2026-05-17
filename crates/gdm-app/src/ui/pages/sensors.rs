use gdm_data::providers::SensorProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        SensorProvider,
        Config {
            title: "Sensors",
            row_icon: "sensors-temperature-symbolic",
            item_singular: "chip",
            item_plural: "chips",
            empty_icon: "sensors-temperature-symbolic",
            empty_title: "No sensors",
            empty_text: "No hwmon chips were reported by sysfs.",
        },
    )
}
