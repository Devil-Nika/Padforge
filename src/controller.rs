//! Controller layer: start-up, options, the player supervisor and sessions. It drives
//! the model and publishes the result through the view.
pub mod app;
pub mod connection;
#[cfg(target_os = "linux")]
pub mod elevation;
#[cfg(target_os = "linux")]
pub mod manager;
pub mod options;
pub mod session;
