//! Master/detail page scaffold.
//!
//! Builds a nested AdwNavigationSplitView: a list of devices on the left,
//! the selected device rendered via [`render::build_device_page`] on the
//! right. Inner NavigationPages contain their content directly — no
//! ToolbarView/HeaderBar wrapping so we don't stack on top of the outer
//! window header.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gdm_data::{
    services::{sysfs, FwupdService, ModInfoService},
    Device, DeviceProvider,
};
use gtk::glib;

use super::render;
use crate::runtime;

pub struct Config {
    pub title: &'static str,
    pub row_icon: &'static str,
    pub item_singular: &'static str,
    pub item_plural: &'static str,
    pub empty_icon: &'static str,
    pub empty_title: &'static str,
    pub empty_text: &'static str,
}

pub fn build<P>(provider: P, cfg: Config) -> gtk::Widget
where
    P: DeviceProvider + Send + 'static,
{
    let split = adw::NavigationSplitView::builder()
        .min_sidebar_width(280.0)
        .max_sidebar_width(380.0)
        .sidebar_width_fraction(0.30)
        .build();

    // ---- Master pane ----
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .build();
    list.add_css_class("navigation-sidebar");

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    let master_page = adw::NavigationPage::builder()
        .title(cfg.title)
        .child(&scroll)
        .build();
    split.set_sidebar(Some(&master_page));

    // ---- Detail pane ----
    let detail_bin = adw::Bin::new();
    detail_bin.set_child(Some(&render::empty_placeholder(
        cfg.empty_icon,
        "Select a device",
        "Choose an entry from the list on the left.",
    )));
    let detail_page = adw::NavigationPage::builder()
        .title(cfg.title)
        .child(&detail_bin)
        .build();
    split.set_content(Some(&detail_page));

    // ---- State + wiring ----
    let devices: Rc<RefCell<Vec<Device>>> = Rc::new(RefCell::new(Vec::new()));
    let row_icon = cfg.row_icon;

    {
        let devices = devices.clone();
        let detail_bin = detail_bin.clone();
        list.connect_row_selected(move |_list, row| {
            let Some(row) = row else {
                return;
            };
            let idx = row.index();
            if idx < 0 {
                return;
            }
            let devs = devices.borrow();
            if let Some(device) = devs.get(idx as usize) {
                detail_bin.set_child(Some(&render::build_device_page(device)));
            }
        });
    }

    let list_weak = list.downgrade();
    let detail_bin_weak = detail_bin.downgrade();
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
            Ok(Ok(devs)) => {
                let Some(list) = list_weak.upgrade() else {
                    return;
                };
                if devs.is_empty() {
                    if let Some(bin) = detail_bin_weak.upgrade() {
                        bin.set_child(Some(&render::empty_placeholder(
                            cfg.empty_icon,
                            cfg.empty_title,
                            cfg.empty_text,
                        )));
                    }
                    let _ = (cfg.item_singular, cfg.item_plural);
                    return;
                }
                for device in &devs {
                    list.append(&build_row(device, row_icon));
                }
                *devices.borrow_mut() = devs;
                if let Some(first) = list.row_at_index(0) {
                    list.select_row(Some(&first));
                }
            }
            Ok(Err(e)) => {
                tracing::error!(provider = cfg.title, error = ?e, "enumeration failed");
                if let Some(bin) = detail_bin_weak.upgrade() {
                    bin.set_child(Some(&render::error_placeholder(&format!("{e}"))));
                }
            }
            Err(e) => tracing::error!(provider = cfg.title, error = ?e, "task panicked"),
        }
    });

    split.upcast()
}

fn build_row(device: &Device, icon_name: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&device.name).as_str())
        .activatable(true)
        .build();
    if let Some(subtitle) = &device.subtitle {
        row.set_subtitle(&glib::markup_escape_text(subtitle));
    }
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.add_css_class("dim-label");
    row.add_prefix(&icon);
    row
}
