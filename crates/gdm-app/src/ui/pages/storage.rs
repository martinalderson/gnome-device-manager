use gdm_data::providers::StorageProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        StorageProvider,
        Config {
            title: "Storage",
            row_icon: "drive-harddisk-symbolic",
            item_singular: "drive",
            item_plural: "drives",
            empty_icon: "drive-harddisk-symbolic",
            empty_title: "No drives detected",
            empty_text: "UDisks2 reported no drives.",
        },
    )
}
