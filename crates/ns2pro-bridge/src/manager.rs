//! Multi-controller supervisor: up to four players, each with its own standard
//! gamepad, player LEDs, battery and connection state, published for the tray.
#![allow(
    clippy::indexing_slicing,
    reason = "slot and LED tables have MAX_PLAYERS entries and every index comes from them"
)]
#![allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one connection task and one scanner loop, each a single linear flow"
)]
use crate::{
    ble::{Bluetooth, Discovered, linux::LinuxBluetooth},
    channels::Channels,
    cli::Options,
    controller::Connection,
    gamepad::{self, Gamepad},
};
use ns2pro_proto::{Address, advertisement::AdvertisementMode};
use serde::Serialize;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio_util::sync::CancellationToken;

/// Maximum simultaneous players.
pub const MAX_PLAYERS: usize = 4;
/// Player LED patterns: one more LED per player, as on the Switch.
const PLAYER_LEDS: [u8; MAX_PLAYERS] = [0x01, 0x03, 0x07, 0x0f];
/// While everyone is connected, scan in short bursts so new controllers are still
/// found without keeping the radio busy during play.
const BURST_SCAN: Duration = Duration::from_secs(3);
const BURST_PAUSE: Duration = Duration::from_secs(12);
/// Continuous scan slice when someone is missing.
const SCAN_SLICE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum LinkState {
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Debug)]
struct Slot {
    address: Address,
    channels: Channels,
    state: LinkState,
    drops: u32,
    last_drop: Option<(u64, u8)>,
    connected_since: Option<u64>,
}

#[derive(Debug, Default)]
struct State {
    slots: [Option<Slot>; MAX_PLAYERS],
    known: Vec<Address>,
}

#[derive(Serialize)]
struct PlayerStatus {
    player: usize,
    address: String,
    state: LinkState,
    battery_percent: Option<u8>,
    battery_mv: u16,
    charging: bool,
    drops: u32,
    last_drop_unix: Option<u64>,
    last_drop_reason: Option<&'static str>,
    connected_since_unix: Option<u64>,
}

#[derive(Serialize)]
struct Status {
    version: &'static str,
    updated_unix: u64,
    scanning: bool,
    players: Vec<PlayerStatus>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Approximate Li-ion state of charge from the cell voltage.
fn battery_percent(mv: u16) -> Option<u8> {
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

struct Known(PathBuf);
impl Known {
    fn load(&self, legacy: &Path) -> Vec<Address> {
        let mut out: Vec<Address> = std::fs::read(&self.0)
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
            .unwrap_or_default()
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect();
        // Import the controller the original bridge already paired.
        if let Ok(Some(a)) = crate::cache::Cache::new(legacy.to_path_buf()).load()
            && !out.contains(&a)
        {
            out.push(a);
        }
        out
    }
    fn save(&self, known: &[Address]) {
        let list: Vec<String> = known.iter().map(ToString::to_string).collect();
        let result = (|| {
            if let Some(parent) = self.0.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let tmp = self.0.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_vec_pretty(&list)?)?;
            std::fs::rename(&tmp, &self.0)
        })();
        if let Err(error) = result {
            tracing::warn!(%error, "could not save known controllers");
        }
    }
}

type Shared = Rc<RefCell<State>>;

fn write_status(path: &Path, state: &State, scanning: bool) {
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
                    battery_percent(input.battery_mv)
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
    let status = Status {
        version: env!("CARGO_PKG_VERSION"),
        updated_unix: now_unix(),
        scanning,
        players,
    };
    let result = (|| {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&status)?)?;
        std::fs::rename(&tmp, path)
    })();
    if let Err(error) = result {
        tracing::debug!(%error, "could not write status");
    }
}

/// One controller's connection, from link setup until it closes.
async fn run_slot(
    bluetooth: Rc<LinuxBluetooth>,
    shared: Shared,
    index: usize,
    target: Discovered,
    new_controller: bool,
    options: Options,
    known_file: Rc<Known>,
    cancel: CancellationToken,
) {
    let Some(channels) = shared.borrow().slots[index]
        .as_ref()
        .map(|s| s.channels.clone())
    else {
        return;
    };
    channels.leds.send_replace(PLAYER_LEDS[index]);
    let mut established = false;
    let result: Result<(), String> = async {
        let link = bluetooth
            .connect(&target)
            .await
            .map_err(|e| e.to_string())?;
        let connection = Connection::new(link, &channels);
        let session = async {
            let mut controller = connection
                .initialize(options.feature_flags)
                .await
                .map_err(|e| e.to_string())?;
            if new_controller {
                let host = bluetooth
                    .adapter_address()
                    .await
                    .map_err(|e| e.to_string())?;
                let mut key = [0; 16];
                let mut challenge = [0; 16];
                getrandom::fill(&mut key).map_err(|e| e.to_string())?;
                getrandom::fill(&mut challenge).map_err(|e| e.to_string())?;
                controller
                    .pair(host, key, challenge)
                    .await
                    .map_err(|e| e.to_string())?;
                tracing::info!(address=%target.address, "paired new controller");
            }
            connection.established();
            established = true;
            {
                let mut state = shared.borrow_mut();
                if !state.known.contains(&target.address) {
                    state.known.push(target.address);
                    known_file.save(&state.known);
                }
                if let Some(slot) = state.slots[index].as_mut() {
                    slot.state = LinkState::Connected;
                    slot.connected_since = Some(now_unix());
                }
            }
            tracing::info!(player = index + 1, address=%target.address, "controller connected");
            controller
                .run(&channels, &cancel)
                .await
                .map_err(|e| e.to_string())
        };
        let result = tokio::select! {
            () = cancel.cancelled() => Ok(()),
            r = session => r,
        };
        connection.disconnect().await;
        result
    }
    .await;
    let mut state = shared.borrow_mut();
    if established {
        if let Some(slot) = state.slots[index].as_mut() {
            slot.state = LinkState::Reconnecting;
            slot.connected_since = None;
            slot.drops += u32::from(!cancel.is_cancelled());
        }
        if let Err(error) = result {
            tracing::warn!(player = index + 1, %error, "controller session ended");
        }
    } else {
        tracing::warn!(player = index + 1, error = ?result.err(), "connection attempt failed");
        // A brand-new controller that never finished setup does not keep a player slot.
        let release = state.slots[index]
            .as_ref()
            .is_some_and(|s| s.drops == 0 && s.connected_since.is_none() && new_controller);
        if release {
            state.slots[index] = None;
        } else if let Some(slot) = state.slots[index].as_mut() {
            slot.state = LinkState::Reconnecting;
        }
    }
}

/// Runs the supervisor until `cancel`.
///
/// # Errors
///
/// Never in practice; individual controller failures are retried.
pub async fn run(
    bluetooth: Rc<LinuxBluetooth>,
    options: Options,
    cancel: CancellationToken,
) -> Result<(), crate::ble::BleError> {
    let known_file = Rc::new(Known(options.state_dir.join("controllers.json")));
    let legacy = options.cache_file().unwrap_or_default();
    let shared: Shared = Rc::new(RefCell::new(State {
        known: known_file.load(&legacy),
        ..State::default()
    }));
    tracing::info!(
        known = shared.borrow().known.len(),
        "padlink supervisor started"
    );
    let status_path = options.status_file.clone();
    let scanning = Rc::new(std::cell::Cell::new(false));

    // Disconnect reasons, straight from the controller's HCI events.
    let watcher = {
        let shared = shared.clone();
        let bluetooth = bluetooth.clone();
        async move {
            let result = bluetooth
                .watch_disconnects(|address, reason| {
                    let mut state = shared.borrow_mut();
                    let player = state
                        .slots
                        .iter_mut()
                        .enumerate()
                        .find(|(_, s)| s.as_ref().is_some_and(|s| s.address == address));
                    if let Some((i, Some(slot))) = player {
                        slot.last_drop = Some((now_unix(), reason));
                        tracing::warn!(
                            player = i + 1,
                            reason = format!("{reason:#04x}"),
                            meaning = reason_text(reason),
                            "Bluetooth disconnection"
                        );
                    }
                })
                .await;
            if let Err(error) = result {
                tracing::warn!(%error, "disconnect reasons unavailable");
            }
        }
    };

    let status_task = {
        let shared = shared.clone();
        let scanning = scanning.clone();
        let cancel = cancel.clone();
        async move {
            loop {
                write_status(&status_path, &shared.borrow(), scanning.get());
                tokio::select! {
                    () = cancel.cancelled() => break,
                    () = tokio::time::sleep(Duration::from_secs(1)) => {}
                }
            }
            let _ = std::fs::remove_file(&status_path);
        }
    };

    let scanner = {
        let shared = shared.clone();
        let cancel = cancel.clone();
        let bluetooth = bluetooth.clone();
        async move {
            let mut pads: Vec<tokio::task::JoinHandle<()>> = vec![];
            loop {
                if cancel.is_cancelled() {
                    break;
                }
                let (connecting, missing, connected, free) = {
                    let s = shared.borrow();
                    let slots = s.slots.iter().flatten();
                    let connecting = slots.clone().any(|x| x.state == LinkState::Connecting);
                    let missing = slots.clone().any(|x| x.state == LinkState::Reconnecting);
                    let connected = slots
                        .clone()
                        .filter(|x| x.state == LinkState::Connected)
                        .count();
                    let free = s.slots.iter().any(Option::is_none);
                    (connecting, missing, connected, free)
                };
                // Never scan while a link is being set up, and never when nothing could be accepted.
                if connecting || (!missing && !free) {
                    tokio::select! {
                        () = cancel.cancelled() => break,
                        () = tokio::time::sleep(Duration::from_millis(300)) => {}
                    }
                    continue;
                }
                let burst = !missing && connected > 0;
                let accept = {
                    let s = shared.borrow();
                    let busy: Vec<Address> = s
                        .slots
                        .iter()
                        .flatten()
                        .filter(|x| x.state != LinkState::Reconnecting)
                        .map(|x| x.address)
                        .collect();
                    let known = s.known.clone();
                    move |address: Address, mode: AdvertisementMode| {
                        !busy.contains(&address)
                            && (known.contains(&address)
                                || (free && mode == AdvertisementMode::StandardReconnect))
                    }
                };
                scanning.set(true);
                let found = tokio::select! {
                    () = cancel.cancelled() => break,
                    r = bluetooth.scan_matching(accept, if burst { BURST_SCAN } else { SCAN_SLICE }) => r,
                };
                scanning.set(false);
                let target = match found {
                    Ok(Some(t)) => t,
                    Ok(None) => {
                        if burst {
                            tokio::select! {
                                () = cancel.cancelled() => break,
                                () = tokio::time::sleep(BURST_PAUSE) => {}
                            }
                        }
                        continue;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "scan failed; retrying");
                        tokio::select! {
                            () = cancel.cancelled() => break,
                            () = tokio::time::sleep(Duration::from_secs(2)) => {}
                        }
                        continue;
                    }
                };
                // Pick the slot: the one this controller already owns, else the lowest free.
                let (index, new_controller, created) = {
                    let mut s = shared.borrow_mut();
                    let new_controller = !s.known.contains(&target.address);
                    let existing = s
                        .slots
                        .iter()
                        .position(|x| x.as_ref().is_some_and(|x| x.address == target.address));
                    let Some(index) = existing.or_else(|| s.slots.iter().position(Option::is_none))
                    else {
                        continue;
                    };
                    let created = existing.is_none();
                    if created {
                        s.slots[index] = Some(Slot {
                            address: target.address,
                            channels: Channels::default(),
                            state: LinkState::Connecting,
                            drops: 0,
                            last_drop: None,
                            connected_since: None,
                        });
                    } else if let Some(slot) = s.slots[index].as_mut() {
                        slot.state = LinkState::Connecting;
                    }
                    (index, new_controller, created)
                };
                if created {
                    // The gamepad lives as long as the player slot, so games keep the same
                    // device (and player order) across reconnections.
                    let name = "Nintendo Switch Pro Controller";
                    match Gamepad::create(name) {
                        Ok(pad) => {
                            let channels = shared.borrow().slots[index]
                                .as_ref()
                                .map(|s| s.channels.clone())
                                .unwrap_or_default();
                            pads.push(tokio::task::spawn_local(gamepad::run(
                                pad,
                                channels,
                                cancel.clone(),
                            )));
                        }
                        Err(error) => tracing::error!(%error, "could not create gamepad"),
                    }
                }
                tracing::info!(player = index + 1, address=%target.address, new_controller, "connecting");
                tokio::task::spawn_local(run_slot(
                    bluetooth.clone(),
                    shared.clone(),
                    index,
                    target,
                    new_controller,
                    options.clone(),
                    known_file.clone(),
                    cancel.child_token(),
                ));
                // Let the connection start before the next scan decision.
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            for pad in pads {
                let _ = pad.await;
            }
        }
    };

    // The watcher only ends on socket failure; the rest keeps running without reasons.
    let watcher = async {
        tokio::select! {
            () = watcher => {},
            () = cancel.cancelled() => {},
        }
    };
    let ((), (), ()) = tokio::join!(watcher, scanner, status_task);
    Ok(())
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
