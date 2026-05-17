//! Single-device page scaffold (used by CPU, Memory, Battery, etc).
//!
//! Spawns the provider's `enumerate()` on the tokio runtime, then renders
//! the first device returned via [`render::build_device_page`]. The window's
//! outer HeaderBar handles the chrome — pages return content only.

use adw::prelude::*;
use gdm_data::{
    services::{sysfs, FwupdService, ModInfoService},
    DeviceProvider,
};
use gtk::glib;

use super::render;
use crate::runtime;

pub struct Config {
    pub title: &'static str,
    pub loading_text: &'static str,
    pub empty_icon: &'static str,
    pub empty_title: &'static str,
    pub empty_text: &'static str,
}

pub fn build<P>(provider: P, cfg: Config) -> gtk::Widget
where
    P: DeviceProvider + Send + 'static,
{
    let bin = adw::Bin::new();
    bin.set_child(Some(&render::loading_placeholder(cfg.loading_text)));

    let bin_weak = bin.downgrade();
    glib::spawn_future_local(async move {
        let handle = runtime::handle().clone();
        let join = handle.spawn(async move {
            let mut devs = provider.enumerate().await?;
            if let Some(fw) = FwupdService::try_connect().await {
                fw.annotate(&mut devs);
            }
            ModInfoService::new().annotate(&mut devs);
            sysfs::enrich(&mut devs);
            Ok::<_, gdm_data::Error>(devs)
        });
        match join.await {
            Ok(Ok(devices)) => {
                let Some(bin) = bin_weak.upgrade() else {
                    return;
                };
                if let Some(device) = devices.into_iter().next() {
                    bin.set_child(Some(&render::build_device_page(&device)));
                } else {
                    bin.set_child(Some(&render::empty_placeholder(
                        cfg.empty_icon,
                        cfg.empty_title,
                        cfg.empty_text,
                    )));
                }
            }
            Ok(Err(e)) => {
                tracing::error!(provider = cfg.title, error = ?e, "enumeration failed");
                if let Some(bin) = bin_weak.upgrade() {
                    bin.set_child(Some(&render::error_placeholder(&format!("{e}"))));
                }
            }
            Err(e) => tracing::error!(provider = cfg.title, error = ?e, "task panicked"),
        }
    });

    bin.upcast()
}
