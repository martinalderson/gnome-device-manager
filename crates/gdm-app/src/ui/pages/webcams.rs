use gdm_data::providers::WebcamProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        WebcamProvider,
        Config {
            title: "Webcams",
            row_icon: "camera-web-symbolic",
            item_singular: "camera",
            item_plural: "cameras",
            empty_icon: "camera-web-symbolic",
            empty_title: "No webcams detected",
            empty_text: "No video4linux capture devices were reported by udev.",
        },
    )
}
