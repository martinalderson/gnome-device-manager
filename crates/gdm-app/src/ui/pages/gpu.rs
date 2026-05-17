use gdm_data::providers::GpuProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        GpuProvider,
        Config {
            title: "GPU",
            row_icon: "video-display-symbolic",
            item_singular: "adapter",
            item_plural: "adapters",
            empty_icon: "video-display-symbolic",
            empty_title: "No GPUs detected",
            empty_text: "No DRM cards were reported by udev.",
        },
    )
}
