use gdm_data::providers::NetworkProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        NetworkProvider,
        Config {
            title: "Network",
            row_icon: "network-wired-symbolic",
            item_singular: "interface",
            item_plural: "interfaces",
            empty_icon: "network-wired-symbolic",
            empty_title: "No network interfaces",
            empty_text: "NetworkManager reported no interfaces.",
        },
    )
}
