mod runtime;
mod ui;

use adw::prelude::*;
use gtk::glib;

const APP_ID: &str = "io.github.martinalderson.DeviceManager";

fn main() -> glib::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    runtime::init();

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .build();

    app.connect_startup(|_| {
        ui::style::install();
        ui::icons::install();
    });

    app.connect_activate(|app| {
        ui::window::build(app).present();
    });

    app.run()
}
