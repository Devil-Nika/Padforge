//! Where controller input goes: a standard gamepad, or a virtual USB device.
#[cfg(target_os = "linux")]
pub mod gamepad;
pub mod usb;
