//! Register our bundled symbolic icons with the default icon theme so the
//! sidebar can render the names Adwaita doesn't ship (processor, memory,
//! sensors-temperature).

use gtk::{gdk, gio};

pub fn install() {
    gio::resources_register_include!("gdm-icons.gresource")
        .expect("compiled icon resource missing");
    if let Some(display) = gdk::Display::default() {
        let theme = gtk::IconTheme::for_display(&display);
        theme.add_resource_path("/io/github/martinalderson/DeviceManager/icons");
    }
}
