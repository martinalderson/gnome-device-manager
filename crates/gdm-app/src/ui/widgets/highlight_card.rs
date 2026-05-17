//! Highlight card used by the Overview page (Battery / CPU / Storage / Network).

use adw::prelude::*;

pub struct Highlight<'a> {
    pub icon_name: &'a str,
    pub eyebrow: &'a str,
    pub value: &'a str,
    pub sub: &'a str,
    /// Optional 0.0–1.0 progress.
    pub progress: Option<f64>,
}

pub fn build(h: Highlight<'_>) -> gtk::Widget {
    let outer = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .build();
    outer.add_css_class("card");
    outer.add_css_class("gdm-highlight");

    let top = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();
    let icon = gtk::Image::from_icon_name(h.icon_name);
    icon.set_pixel_size(14);
    icon.add_css_class("dim-label");
    let eyebrow = gtk::Label::new(Some(h.eyebrow));
    eyebrow.add_css_class("caption-heading");
    eyebrow.add_css_class("dim-label");
    eyebrow.set_xalign(0.0);
    top.append(&icon);
    top.append(&eyebrow);

    let value = gtk::Label::new(Some(h.value));
    value.add_css_class("title-2");
    value.set_xalign(0.0);

    let sub = gtk::Label::new(Some(h.sub));
    sub.add_css_class("dim-label");
    sub.set_xalign(0.0);
    sub.set_wrap(true);

    outer.append(&top);
    outer.append(&value);
    outer.append(&sub);

    if let Some(fraction) = h.progress {
        let bar = gtk::ProgressBar::new();
        bar.set_fraction(fraction.clamp(0.0, 1.0));
        bar.add_css_class("gdm-highlight-bar");
        outer.append(&bar);
    }

    outer.upcast()
}
