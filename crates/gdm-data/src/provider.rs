//! The contract every domain implements.

use async_trait::async_trait;
use tokio::sync::broadcast;

use crate::model::{Device, DeviceId, DeviceKind, PropertyValue};

#[async_trait]
pub trait DeviceProvider: Send + Sync {
    fn kind(&self) -> DeviceKind;

    /// Snapshot the current devices in this domain.
    async fn enumerate(&self) -> Result<Vec<Device>, Error>;

    /// Subscribe to live updates. Default: provider has no live data.
    fn watch(&self) -> Option<broadcast::Receiver<LiveUpdate>> {
        None
    }
}

/// Live changes streamed from a provider to the UI.
#[derive(Debug, Clone)]
pub enum LiveUpdate {
    /// A single property changed on a known device (e.g. battery percentage).
    PropertyChanged {
        device_id: DeviceId,
        label: String,
        value: PropertyValue,
    },
    /// A new device appeared (hotplug).
    DeviceAdded(Box<Device>),
    /// A known device disappeared.
    DeviceRemoved(DeviceId),
    /// Provider is telling the UI to re-enumerate from scratch.
    Resnapshot,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("DBus error: {0}")]
    DBus(String),
    #[error("required service unavailable: {0}")]
    Unavailable(&'static str),
    #[error("failed to parse data: {0}")]
    Parse(String),
    #[error("{0}")]
    Other(String),
}
