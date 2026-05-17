//! Render a single [`Device`] as an AdwPreferencesPage.
//!
//! Reused by both the master/detail and single-device page scaffolds.

use adw::prelude::*;
use gdm_data::Device;

use crate::ui::widgets::{driver_card, property_row};

/// Build the standard device-detail page: name banner → property groups →
/// driver/firmware card.
pub fn build_device_page(device: &Device) -> gtk::Widget {
    let page = adw::PreferencesPage::new();

    let header_group = adw::PreferencesGroup::new();
    let header_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();

    let title = gtk::Label::new(Some(&device.name));
    title.add_css_class("title-2");
    title.set_xalign(0.0);
    title.set_wrap(true);
    header_box.append(&title);

    if let Some(sub) = &device.subtitle {
        let sublabel = gtk::Label::new(Some(sub));
        sublabel.add_css_class("dim-label");
        sublabel.set_xalign(0.0);
        sublabel.set_wrap(true);
        header_box.append(&sublabel);
    }

    header_group.add(&header_box);
    page.add(&header_group);

    for group in &device.property_groups {
        let prefs_group = adw::PreferencesGroup::builder().title(&group.title).build();
        for prop in &group.properties {
            prefs_group.add(&property_row::build(prop));
        }
        page.add(&prefs_group);
    }

    if device.driver.is_some() || device.firmware.is_some() {
        page.add(&driver_card::build(
            device.driver.as_ref(),
            device.firmware.as_ref(),
        ));
    }

    page.upcast()
}

pub fn loading_placeholder(text: &str) -> gtk::Widget {
    let spinner = gtk::Spinner::builder().spinning(true).build();
    let status = adw::StatusPage::builder()
        .title(text)
        .child(&spinner)
        .build();
    status.upcast()
}

pub fn empty_placeholder(icon: &str, title: &str, body: &str) -> gtk::Widget {
    let status = adw::StatusPage::builder()
        .icon_name(icon)
        .title(title)
        .description(body)
        .build();
    status.upcast()
}

pub fn error_placeholder(msg: &str) -> gtk::Widget {
    let status = adw::StatusPage::builder()
        .icon_name("dialog-error-symbolic")
        .title("Couldn't read device information")
        .description(msg)
        .build();
    status.upcast()
}
