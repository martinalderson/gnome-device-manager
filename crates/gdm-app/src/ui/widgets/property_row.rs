//! "label : value" row used on every device-detail page.
//!
//! Wraps `AdwActionRow` so we get the standard hover/keyboard treatment for
//! free and keep visual parity with GNOME Settings.

use adw::prelude::*;
use gdm_data::{PillTone, Property, PropertyValue};

pub fn build(prop: &Property) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&prop.label).as_str())
        .build();

    if let Some(sub) = &prop.sub {
        row.set_subtitle(&glib::markup_escape_text(sub));
    }

    let suffix = build_value(&prop.value);
    suffix.set_valign(gtk::Align::Center);
    row.add_suffix(&suffix);

    row
}

fn build_value(value: &PropertyValue) -> gtk::Widget {
    match value {
        PropertyValue::Text(text) => {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("dim-label");
            label.set_selectable(true);
            label.set_xalign(1.0);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(48);
            label.upcast()
        }
        PropertyValue::Mono(text) => {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("dim-label");
            label.add_css_class("monospace");
            label.set_selectable(true);
            label.set_xalign(1.0);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.set_max_width_chars(48);
            label.upcast()
        }
        PropertyValue::Pill { text, tone } => {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("gdm-pill");
            match tone {
                PillTone::Neutral => label.add_css_class("gdm-pill-neutral"),
                PillTone::Success => label.add_css_class("gdm-pill-success"),
                PillTone::Warning => label.add_css_class("gdm-pill-warning"),
                PillTone::Danger => label.add_css_class("gdm-pill-danger"),
            }
            label.upcast()
        }
    }
}

use gtk::glib;
