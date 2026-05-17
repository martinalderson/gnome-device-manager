//! Cross-cutting services that don't fit the one-provider-per-domain model:
//! fwupd firmware lookup, modinfo enrichment, and sysfs PCI/power helpers.

pub mod fwupd;
pub mod modinfo;
pub mod sysfs;

pub use fwupd::FwupdService;
pub use modinfo::ModInfoService;
