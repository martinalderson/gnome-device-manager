//! Smoke test: enumerate USB devices and print them.
//!
//!     cargo run -p gdm-data --example dump_usb

use gdm_data::{providers::UsbProvider, DeviceProvider};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let provider = UsbProvider;
    let devices = provider.enumerate().await?;

    println!("Found {} USB device(s)\n", devices.len());
    for d in &devices {
        println!("• {}", d.name);
        if let Some(sub) = &d.subtitle {
            println!("    {sub}");
        }
        if let Some(v) = &d.vendor {
            println!("    vendor: {v}");
        }
        if let Some(driver) = &d.driver {
            if let Some(m) = &driver.module {
                println!("    driver: {m}");
            }
        }
        for group in &d.property_groups {
            println!("    [{}]", group.title);
            for p in &group.properties {
                println!("      {} = {:?}", p.label, p.value);
            }
        }
        println!();
    }
    Ok(())
}
