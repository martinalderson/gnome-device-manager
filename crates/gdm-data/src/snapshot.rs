//! Cross-domain snapshots, used by the Overview page.

use std::collections::HashMap;

use crate::model::{Device, DeviceKind};

#[derive(Debug, Default, Clone)]
pub struct Snapshot {
    by_kind: HashMap<DeviceKind, Vec<Device>>,
}

impl Snapshot {
    pub fn insert(&mut self, kind: DeviceKind, devices: Vec<Device>) {
        self.by_kind.insert(kind, devices);
    }

    pub fn get(&self, kind: DeviceKind) -> &[Device] {
        self.by_kind.get(&kind).map_or(&[], Vec::as_slice)
    }

    pub fn kinds(&self) -> impl Iterator<Item = DeviceKind> + '_ {
        self.by_kind.keys().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.by_kind.is_empty()
    }
}
