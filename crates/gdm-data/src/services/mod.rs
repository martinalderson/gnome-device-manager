//! Cross-cutting services (currently just fwupd) that don't fit the
//! one-provider-per-domain model.

pub mod fwupd;

pub use fwupd::FwupdService;
