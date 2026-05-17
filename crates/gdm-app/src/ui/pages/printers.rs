use gdm_data::providers::PrinterProvider;

use super::scaffold::master_detail::{self, Config};

pub fn build() -> gtk::Widget {
    master_detail::build(
        PrinterProvider,
        Config {
            title: "Printers",
            row_icon: "printer-symbolic",
            item_singular: "printer",
            item_plural: "printers",
            empty_icon: "printer-symbolic",
            empty_title: "No printers",
            empty_text: "CUPS reported no printers (or isn't installed).",
        },
    )
}
