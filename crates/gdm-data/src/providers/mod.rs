//! One module per device domain. Each defines a struct that implements
//! [`crate::DeviceProvider`].

pub mod audio;
pub mod battery;
pub mod bluetooth;
pub mod cpu;
pub mod display;
pub mod gpu;
pub mod memory;
pub mod network;
pub mod pci;
pub mod printer;
pub mod sensor;
pub mod storage;
pub mod usb;
pub mod webcam;

pub use audio::AudioProvider;
pub use battery::BatteryProvider;
pub use bluetooth::BluetoothProvider;
pub use cpu::CpuProvider;
pub use display::DisplayProvider;
pub use gpu::GpuProvider;
pub use memory::MemoryProvider;
pub use network::NetworkProvider;
pub use pci::PciProvider;
pub use printer::PrinterProvider;
pub use sensor::SensorProvider;
pub use storage::StorageProvider;
pub use usb::UsbProvider;
pub use webcam::WebcamProvider;
