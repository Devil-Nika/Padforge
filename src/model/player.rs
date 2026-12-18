//! Players: up to four seats, each owned by one controller.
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
