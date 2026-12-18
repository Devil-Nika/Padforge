//! A read-only snapshot of the players for the view to show.
use crate::model::{
    battery,
    disconnect::reason_text,
    player::{LinkState, State, unix_now},
};
use serde::Serialize;

/// One seat as shown to the user.
#[derive(Debug, Serialize)]
pub struct PlayerStatus {
    /// Seat number, from 1.
    pub player: usize,
    /// Bluetooth address.
    pub address: String,
    /// Connection state.
    pub state: LinkState,
    /// Estimated charge; `None` while disconnected.
    pub battery_percent: Option<u8>,
    /// Raw cell voltage in millivolts.
    pub battery_mv: u16,
    /// Whether the controller is charging.
    pub charging: bool,
    /// Lost links so far.
    pub drops: u32,
    /// Unix time of the last lost link.
    pub last_drop_unix: Option<u64>,
    /// Why the last link was lost.
    pub last_drop_reason: Option<&'static str>,
    /// Unix time the link was established.
    pub connected_since_unix: Option<u64>,
}

/// A snapshot of everything the user can see.
#[derive(Debug, Serialize)]
pub struct Status {
    /// padlink version.
    pub version: &'static str,
    /// Unix time of this snapshot.
    pub updated_unix: u64,
    /// Whether the adapter is looking for controllers.
    pub scanning: bool,
    /// Every occupied seat.
    pub players: Vec<PlayerStatus>,
}

impl Status {
    /// Captures the current state of every seat.
    #[must_use]
    pub fn capture(state: &State, scanning: bool) -> Self {
        let players = state
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|s| (i, s)))
            .map(|(i, s)| {
                let input = s.channels.input.borrow().state;
                let live = s.state == LinkState::Connected;
                PlayerStatus {
                    player: i + 1,
                    address: s.address.to_string(),
                    state: s.state,
                    battery_percent: if live {
                        battery::percent(input.battery_mv)
                    } else {
                        None
                    },
                    battery_mv: if live { input.battery_mv } else { 0 },
                    charging: live && input.charging,
                    drops: s.drops,
                    last_drop_unix: s.last_drop.map(|d| d.0),
                    last_drop_reason: s.last_drop.map(|d| reason_text(d.1)),
                    connected_since_unix: s.connected_since,
                }
            })
            .collect();
        Self {
            version: env!("CARGO_PKG_VERSION"),
            updated_unix: unix_now(),
            scanning,
            players,
        }
    }
}
