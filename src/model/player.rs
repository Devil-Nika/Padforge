//! Players: up to four seats, each owned by one controller, with their battery
//! estimate and the meaning of their disconnections.
#![allow(
    clippy::indexing_slicing,
    reason = "seat tables have MAX_PLAYERS entries and every index comes from them"
)]
use crate::model::{channels::Channels, protocol::Address};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum simultaneous players.
pub const MAX_PLAYERS: usize = 4;
/// Player LED patterns: one more LED per player, as on the Switch.
pub const PLAYER_LEDS: [u8; MAX_PLAYERS] = [0x01, 0x03, 0x07, 0x0f];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
/// Where a seat is in its connection life cycle.
pub enum LinkState {
    /// The link is being set up.
    Connecting,
    /// The controller is sending input.
    Connected,
    /// The controller is known but not currently connected.
    Reconnecting,
}

#[derive(Debug)]
/// One player seat: a controller, its virtual gamepad channels and its history.
pub struct Slot {
    /// The controller's Bluetooth address.
    pub address: Address,
    /// Latest input, LEDs and rumble shared with the virtual gamepad.
    pub channels: Channels,
    /// Where the connection is in its life cycle.
    pub state: LinkState,
    /// How many times an established link was lost.
    pub drops: u32,
    /// Unix time and HCI reason of the most recent disconnection.
    pub last_drop: Option<(u64, u8)>,
    /// Unix time the current link was established.
    pub connected_since: Option<u64>,
}

#[derive(Debug, Default)]
/// Every seat plus the controllers seen before.
pub struct State {
    /// One entry per seat; `None` while the seat is free.
    pub slots: [Option<Slot>; MAX_PLAYERS],
    /// Every controller paired so far, whether connected or not.
    pub known: Vec<Address>,
}

impl State {
    /// The seat owned by `address`, if any.
    #[must_use]
    pub fn seat_of(&self, address: Address) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.address == address))
    }

    /// The lowest free seat, if any.
    #[must_use]
    pub fn free_seat(&self) -> Option<usize> {
        self.slots.iter().position(Option::is_none)
    }
}

/// Seconds since the Unix epoch.
#[must_use]
pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ---- Battery ----

/// Approximate Li-ion state of charge from the cell voltage.
#[must_use]
pub fn battery_percent(mv: u16) -> Option<u8> {
    const CURVE: [(u16, u8); 9] = [
        (3300, 0),
        (3500, 5),
        (3600, 10),
        (3700, 25),
        (3750, 40),
        (3800, 55),
        (3900, 72),
        (4000, 88),
        (4100, 100),
    ];
    if mv == 0 {
        return None;
    }
    let mut prev = CURVE[0];
    if mv <= prev.0 {
        return Some(0);
    }
    for point in CURVE {
        if mv <= point.0 {
            let span = u32::from(point.0 - prev.0);
            let pos = u32::from(mv - prev.0);
            let pct = u32::from(prev.1) + (u32::from(point.1 - prev.1) * pos) / span;
            return u8::try_from(pct).ok();
        }
        prev = point;
    }
    Some(100)
}

// ---- Disconnections ----

/// Human description of an HCI disconnect reason.
#[must_use]
pub const fn reason_text(reason: u8) -> &'static str {
    match reason {
        0x08 => "señal perdida (tiempo de supervisión agotado)",
        0x13 => "el control cortó la conexión",
        0x15 => "el control se apagó",
        0x14 => "el control se quedó sin recursos",
        0x16 => "la PC cortó la conexión",
        0x22 => "el control dejó de responder (LL timeout)",
        0x28 => "error de sincronización de canal (instant passed)",
        0x3b => "parámetros de conexión rechazados",
        0x3d => "error de integridad (MIC failure)",
        0x3e => "no se pudo establecer la conexión",
        _ => "motivo desconocido",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_curve() {
        assert_eq!(battery_percent(0), None);
        assert_eq!(battery_percent(3200), Some(0));
        assert_eq!(battery_percent(3800), Some(55));
        assert_eq!(battery_percent(3850), Some(63));
        assert_eq!(battery_percent(4200), Some(100));
    }
}
