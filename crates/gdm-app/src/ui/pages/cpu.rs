use gdm_data::providers::CpuProvider;

use super::scaffold::single_device::{self, Config};

pub fn build() -> gtk::Widget {
    single_device::build(
        CpuProvider,
        Config {
            title: "CPU",
            loading_text: "Reading CPU information…",
            empty_icon: "processor-symbolic",
            empty_title: "No CPU detected",
            empty_text: "Couldn't read /proc/cpuinfo.",
        },
    )
}
