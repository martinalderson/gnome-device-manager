//! Smoke test: enumerate PCI, enrich with ModInfo + sysfs, print rich detail
//! for the first few devices.
//!
//!     cargo run -p gdm-data --example dump_module

use gdm_data::{
    providers::PciProvider,
    services::{sysfs, ModInfoService},
    DeviceProvider,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut devices = PciProvider.enumerate().await?;
    let mut svc = ModInfoService::new();
    svc.annotate(&mut devices);
    sysfs::enrich(&mut devices);

    for d in devices.iter().filter(|d| d.module_info.is_some()).take(5) {
        println!("=== {} ===", d.name);
        if let Some(driver) = &d.driver {
            println!("  driver: {:?}", driver.module);
        }
        if let Some(m) = &d.module_info {
            println!("  filename: {:?}", m.filename);
            println!("  license:  {:?}", m.license);
            println!("  desc:     {:?}", m.description);
            println!("  signer:   {:?}", m.signer);
            println!("  depends:  {:?}", m.depends);
            println!("  used_by:  {:?}", m.used_by);
            println!("  params:   {} entries", m.parameters.len());
            println!("  firmware: {} files", m.required_firmware.len());
        }
        if let Some(r) = &d.resources {
            println!("  IRQ: {:?}", r.irq);
            println!("  memory regions: {}", r.memory.len());
            for mem in &r.memory {
                println!("    BAR{}: 0x{:x}..0x{:x} ({} bytes, prefetch={})",
                    mem.bar, mem.start, mem.start + mem.size - 1, mem.size, mem.prefetchable);
            }
        }
        if let Some(p) = &d.power {
            println!("  power: status={:?} control={:?}", p.runtime_status, p.control);
        }
        println!();
    }
    Ok(())
}
