use gdm_data::providers::DisplayProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        DisplayProvider,
        Config {
            title: "Displays",
            row_icon: "preferences-desktop-display-symbolic",
            item_singular: "display",
            item_plural: "displays",
            empty_icon: "preferences-desktop-display-symbolic",
            empty_title: "No displays detected",
            empty_text: "No DRM connectors were reported by sysfs.",
        },
    )
}
