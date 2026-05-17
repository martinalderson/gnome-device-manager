use gdm_data::providers::MemoryProvider;

use super::scaffold::single_device::{self, Config};

pub fn build() -> gtk::Widget {
    single_device::build(
        MemoryProvider,
        Config {
            title: "Memory",
            loading_text: "Reading memory usage…",
            empty_icon: "memory-symbolic",
            empty_title: "Memory information unavailable",
            empty_text: "Couldn't read /proc/meminfo.",
        },
    )
}
