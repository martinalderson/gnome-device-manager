//! Hardware enumeration and live data layer.
//!
//! No GTK dependencies — this crate is consumed by `gdm-app` (UI) and could
//! be reused by a CLI or test harness.

mod model;
mod provider;
pub mod providers;
pub mod services;
mod snapshot;

pub use model::{
    Device, DeviceId, DeviceKind, DeviceResources, DriverInfo, FirmwareInfo, IoRegion,
    MemoryRegion, ModuleInfo, ModuleParameter, PillTone, PowerInfo, Property, PropertyGroup,
    PropertyValue,
};
pub use provider::{DeviceProvider, Error, LiveUpdate};
pub use snapshot::Snapshot;
