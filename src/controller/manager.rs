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
    controller::{connection::Connection, options::Options},
    model::{
        bluetooth::{Bluetooth, Discovered, linux::LinuxBluetooth},
        channels::Channels,
        disconnect::reason_text,
        known::Known,
        output::gamepad::{self, Gamepad},
        player::{LinkState, PLAYER_LEDS, Slot, State, unix_now},
        protocol::{Address, advertisement::AdvertisementMode},
        status::Status,
    },
    view::status_file,
};
use std::{cell::RefCell, rc::Rc, time::Duration};
use tokio_util::sync::CancellationToken;

/// While everyone is connected, scan in short bursts so new controllers are still
/// found without keeping the radio busy during play.
const BURST_SCAN: Duration = Duration::from_secs(3);
const BURST_PAUSE: Duration = Duration::from_secs(12);
/// Continuous scan slice when someone is missing.
const SCAN_SLICE: Duration = Duration::from_secs(10);

type Shared = Rc<RefCell<State>>;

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
                    slot.connected_since = Some(unix_now());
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
) -> Result<(), crate::model::bluetooth::BleError> {
    let known_file = Rc::new(Known::new(options.state_dir.join("controllers.json")));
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
                        slot.last_drop = Some((unix_now(), reason));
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
                status_file::write(
                    &status_path,
                    &Status::capture(&shared.borrow(), scanning.get()),
                );
                tokio::select! {
                    () = cancel.cancelled() => break,
                    () = tokio::time::sleep(Duration::from_secs(1)) => {}
                }
            }
            status_file::remove(&status_path);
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
                    let existing = s.seat_of(target.address);
                    let Some(index) = existing.or_else(|| s.free_seat()) else {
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
