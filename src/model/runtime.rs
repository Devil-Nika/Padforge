//! Process-level tuning for low-latency input: scheduling priority and timer resolution.
#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(windows)]
pub(crate) mod windows;
