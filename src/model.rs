//! Model layer: data, rules and the devices behind them. No dependency on `view`
//! or `controller`.
pub mod bluetooth;
pub mod cache;
pub mod channels;
pub mod output;
pub mod player;
pub mod protocol;
pub(crate) mod runtime;
pub mod stats;
pub mod status;
pub mod virtual_usb;

/// Best-effort recovery from poisoned locks. This is a policy, not a repair: the
/// value is returned exactly as the panicking holder left it and the poison flag
/// stays set. Recovery only stops poison from blocking access and teardown:
/// statistics are diagnostics, pending-reply and reader-task slots are taken or
/// replaced, and notification paths may still invoke an existing sink. It neither
/// repairs a sink callback's state nor restarts a reader task that panicked. The
/// release profile aborts on panic, so there recovery is moot.
pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
