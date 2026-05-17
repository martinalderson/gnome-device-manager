use gdm_data::providers::AudioProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        AudioProvider,
        Config {
            title: "Audio",
            row_icon: "audio-card-symbolic",
            item_singular: "card",
            item_plural: "cards",
            empty_icon: "audio-card-symbolic",
            empty_title: "No audio cards",
            empty_text: "No sound subsystem entries were reported by udev.",
        },
    )
}
