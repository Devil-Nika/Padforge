//! Cross-layer tests: protocol fixtures, sessions against fake hardware, the command
//! line and the real virtual gamepad. Unit tests live next to the code they test.
mod cli;
mod fake;
mod golden;
mod latency;
mod lifecycle;
mod session;
#[cfg(target_os = "linux")]
mod uinput_smoke;
