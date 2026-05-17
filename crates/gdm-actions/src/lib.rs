//! Device-action extension point.
//!
//! v1 ships [`NoopActions`] which advertises no actions. A future v2 will plug
//! in a polkit-backed impl without touching `gdm-data` or `gdm-app`.

use async_trait::async_trait;
use gdm_data::{Device, DeviceId};

/// An action the user could potentially take on a device.
#[derive(Debug, Clone)]
pub enum Action {
    EjectDrive(DeviceId),
    UnbindDriver { device: DeviceId, module: String },
    RebindDriver { device: DeviceId, module: String },
    UnloadModule(String),
    DisablePci(DeviceId),
    Rescan(DeviceId),
}

/// Whether the user is allowed to invoke a given action in the current context.
#[derive(Debug, Clone)]
pub enum ActionAvailability {
    /// The action can be invoked directly.
    Available,
    /// Available, but will prompt for elevated privileges through polkit.
    NeedsPolkit(&'static str),
    /// Not available right now, with a human-readable reason.
    Unsupported(&'static str),
}

#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    #[error("action not implemented")]
    NotImplemented,
    #[error("permission denied")]
    PermissionDenied,
    #[error("{0}")]
    Other(String),
}

#[async_trait]
pub trait DeviceActions: Send + Sync {
    /// Return the actions available for `device`. Default: nothing.
    fn available(&self, _device: &Device) -> Vec<(Action, ActionAvailability)> {
        Vec::new()
    }

    /// Invoke an action. Default: refuse.
    async fn invoke(&self, _action: Action) -> Result<(), ActionError> {
        Err(ActionError::NotImplemented)
    }
}

/// The v1 implementation: advertises nothing, refuses everything.
/// Lets the UI show no action affordances without special-casing.
pub struct NoopActions;

impl DeviceActions for NoopActions {}
