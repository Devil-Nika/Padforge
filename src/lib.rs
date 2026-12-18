//! Padforge: Switch 2 Pro Controllers over Bluetooth LE, as standard gamepads.
//!
//! The code follows an MVC layout, one directory per layer:
//!
//! - [`model`]: everything that *is*: the controller protocol, player state, battery,
//!   and the devices behind it (the Bluetooth adapter and the virtual gamepad). It
//!   never depends on the other two layers.
//! - [`view`]: everything the user *sees*: the status file and the tray panel.
//! - [`controller`]: everything that *decides*: start-up, the player supervisor,
//!   sessions and command-line options. It drives the model and feeds the view.
//!
//! Dependencies only point one way: `controller` → `view` → `model`.

#[cfg(not(target_os = "linux"))]
compile_error!("Padforge only runs on Linux");

pub mod controller;
pub mod model;
pub mod view;

#[cfg(test)]
mod tests;
