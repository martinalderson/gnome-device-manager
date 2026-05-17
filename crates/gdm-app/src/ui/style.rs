//! App-wide CSS, loaded once at startup. Keeps custom classes (pills,
//! highlight-card progress styling) in one place.

use gtk::gdk;

const CSS: &str = r#"
.gdm-pill {
    padding: 2px 9px;
    border-radius: 999px;
    font-size: 0.82em;
    font-weight: 600;
}
.gdm-pill-neutral { background-color: alpha(@window_fg_color, 0.10); }
.gdm-pill-success { background-color: alpha(@success_color, 0.18); color: @success_color; }
.gdm-pill-warning { background-color: alpha(@warning_color, 0.20); color: @warning_color; }
.gdm-pill-danger  { background-color: alpha(@error_color,   0.18); color: @error_color; }

.gdm-highlight {
    padding: 16px;
}
.gdm-highlight-bar {
    min-height: 5px;
    margin-top: 4px;
}
"#;

pub fn install() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
