//! Model layer: data, rules and the devices behind them. No dependency on `view`
//! or `controller`.
pub mod battery;
pub mod bluetooth;
pub mod cache;
pub mod channels;
pub mod disconnect;
pub mod known;
pub mod output;
pub mod player;
pub mod protocol;
pub(crate) mod runtime;
pub mod stats;
pub mod status;
pub(crate) mod sync;
pub mod virtual_usb;
