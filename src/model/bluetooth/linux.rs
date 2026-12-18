//! Linux native Bluetooth: HCI management discovery and non-SMP fixed-CID ATT.
mod att_link;
mod interval;
mod mgmt;
mod socket;
use crate::model::bluetooth::{BleError, Bluetooth, CONNECT_TIMEOUT, Discovered, SCAN_TIMEOUT};
use crate::model::protocol::Address;
pub use att_link::AttLink;
use mgmt::Management;
use tokio::time::{Duration, timeout};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
/// Linux backend using the kernel's management, HCI and L2CAP sockets directly.
#[derive(Debug)]
pub struct LinuxBluetooth {
    index: u16,
    address: Address,
    shutdown: CancellationToken,
    scans: TaskTracker,
}
impl LinuxBluetooth {
    /// Selects the first LE-capable adapter, powering it on if needed.
    ///
    /// # Errors
    ///
    /// When the management socket is unavailable or no usable adapter exists.
    pub async fn new() -> Result<Self, BleError> {
        let (index, address) = Management::select().await?;
        Ok(Self {
            index,
            address,
            shutdown: CancellationToken::new(),
            scans: TaskTracker::new(),
        })
    }
    async fn discover(
        &self,
        target: Option<Address>,
        duration: Duration,
    ) -> Result<Option<Discovered>, BleError> {
        let cancel = self.shutdown.child_token();
        let _guard = cancel.clone().drop_guard();
        let index = self.index;
        // The owned worker finishes START/STOP if its caller is cancelled midway.
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.scans.spawn(async move {
            let result = Management::scan(index, target, cancel, duration).await;
            let _ = tx.send(result);
        });
        rx.await.map_err(|e| BleError::Platform(e.to_string()))?
    }
    /// Drain owned discovery cleanup before the current-thread runtime is stopped.
    pub async fn close(&self) {
        self.shutdown.cancel();
        self.scans.close();
        self.scans.wait().await;
    }
    /// Scans for up to `duration` for an advertisement that `accept` approves.
    ///
    /// # Errors
    ///
    /// When discovery cannot be started.
    pub async fn scan_matching(
        &self,
        accept: impl Fn(Address, crate::model::protocol::advertisement::AdvertisementMode) -> bool
        + Sync
        + 'static,
        duration: Duration,
    ) -> Result<Option<Discovered>, BleError> {
        let cancel = self.shutdown.child_token();
        let _guard = cancel.clone().drop_guard();
        let m = Management::open()?;
        Management::scan_filtered(m, self.index, &accept, cancel, duration).await
    }

    /// Calls `on_disconnect(address, hci_reason)` for every LE disconnection on this
    /// adapter until the socket fails. Purely observational.
    ///
    /// # Errors
    ///
    /// When the HCI socket cannot be opened or read.
    pub async fn watch_disconnects(
        &self,
        mut on_disconnect: impl FnMut(Address, u8),
    ) -> Result<(), BleError> {
        let events = socket::Socket::hci(self.index)?;
        let mut handles = std::collections::HashMap::<u16, Address>::new();
        let mut p = [0u8; 300];
        loop {
            let n = events.recv(&mut p).await?;
            let Some(event) = p.get(..n) else { continue };
            // [0x04 event packet, code, length, parameters...]
            match event {
                [0x04, 0x05, _, 0x00, h0, h1, reason, ..] => {
                    let handle = u16::from_le_bytes([*h0, *h1]) & 0x0fff;
                    if let Some(address) = handles.remove(&handle) {
                        on_disconnect(address, *reason);
                    }
                }
                // LE Connection Complete (0x01) and Enhanced (0x0A): status, handle, role, type, address.
                [0x04, 0x3e, _, 0x01 | 0x0a, 0x00, h0, h1, _, _, a @ ..] if a.len() >= 6 => {
                    let mut raw = [0u8; 6];
                    if let Some(src) = a.get(..6) {
                        raw.copy_from_slice(src);
                    }
                    raw.reverse();
                    handles.insert(
                        u16::from_le_bytes([*h0, *h1]) & 0x0fff,
                        Address::from_be_bytes(raw),
                    );
                }
                _ => {}
            }
        }
    }

    /// Runs a short discovery to prove management access works.
    ///
    /// # Errors
    ///
    /// When discovery cannot be started or stopped.
    pub async fn smoke_test(&self) -> Result<(), BleError> {
        self.discover(None, Duration::from_millis(500)).await?;
        Ok(())
    }
}
impl Bluetooth for LinuxBluetooth {
    type Link = AttLink;
    async fn scan(&self, target: Option<Address>) -> Result<Discovered, BleError> {
        self.discover(target, SCAN_TIMEOUT)
            .await?
            .ok_or(BleError::Timeout)
    }
    async fn connect(&self, target: &Discovered) -> Result<AttLink, BleError> {
        Management::disconnect_existing(
            self.index,
            crate::model::protocol::mgmt::Device {
                address: target.address,
                address_type: crate::model::protocol::mgmt::AddressType::Le(target.address_type),
            },
        )
        .await?;
        let observer = interval::Observer::open(self.index);
        tracing::debug!(address=%target.address, "opening raw ATT connection");
        let socket = timeout(
            CONNECT_TIMEOUT,
            socket::Socket::att(self.address, target.address, target.address_type),
        )
        .await
        .map_err(|_| BleError::Timeout)??;
        let report = match observer {
            Some(observer) => observer.request(&socket, self.address, target).await,
            None => interval::unavailable(),
        };
        tracing::debug!(address=%target.address, "raw ATT connected; discovering GATT");
        let link = AttLink::open(socket, report)
            .await
            .map_err(|e| BleError::Platform(e.to_string()))?;
        tracing::debug!(address=%target.address, "GATT discovery complete");
        Ok(link)
    }
    async fn adapter_address(&self) -> Result<Address, BleError> {
        Ok(self.address)
    }
}

impl Drop for LinuxBluetooth {
    fn drop(&mut self) {
        self.shutdown.cancel();
    }
}
