//! Platform composition. Every owned controller, scan and USB lease is drained on exit.
use crate::{
    controller::{options::Options, session},
    model::{
        channels::Channels,
        output::usb::{self, AttachError},
    },
};
use tokio_util::sync::CancellationToken;
/// Why the bridge stopped.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Bluetooth adapter failure.
    #[error(transparent)]
    Bluetooth(#[from] crate::model::bluetooth::BleError),
    /// Attaching the virtual USB device failed.
    #[error(transparent)]
    Attach(#[from] AttachError),
    /// Binding the USB/IP listener or loading the vhci driver failed.
    #[error("USB setup: {0}")]
    UsbSetup(std::io::Error),
    /// The USB transport ended.
    #[error("USB transport ended: {0}")]
    Usb(std::io::Error),
    /// The controller session failed.
    #[error(transparent)]
    Session(#[from] session::SessionError),
    /// Platform initialization failed.
    #[error("platform initialization: {0}")]
    Platform(String),
}
impl AppError {
    /// Process exit code: 2 for USB setup and attach failures, 1 otherwise.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Attach(_) | Self::UsbSetup(_) => 2,
            _ => 1,
        }
    }
    /// A short remedy for the user.
    #[must_use]
    pub const fn hint(&self) -> &'static str {
        match self {
            Self::Bluetooth(_) => "Linux: check Bluetooth adapter availability.",
            Self::Attach(_) => {
                "Linux: check vhci-hcd kernel support. Use --no-auto-attach for a manual host."
            }
            _ => "Use --log-level debug for native transport and connection diagnostics.",
        }
    }
}
impl From<usb::Error> for AppError {
    fn from(error: usb::Error) -> Self {
        match error {
            usb::Error::Setup(error) => Self::UsbSetup(error),
            usb::Error::Transport(error) => Self::Usb(error),
            usb::Error::Attach(error) => Self::Attach(error),
        }
    }
}
async fn run_session<B: crate::model::bluetooth::Bluetooth>(
    bluetooth: &B,
    options: &Options,
    usb: usb::Attachment,
    cancel: CancellationToken,
    channels: Channels,
) -> Result<(), AppError> {
    let shutdown = platform::shutdown().map_err(|e| AppError::Platform(e.to_string()))?;
    let stop = async {
        tokio::select! {
            () = cancel.cancelled() => {},
            () = shutdown => cancel.cancel(),
        }
    };
    let controller = async {
        let result = session::supervise(bluetooth, options, &channels, &cancel).await;
        cancel.cancel();
        result.map_err(AppError::from)
    };
    let diagnostics = crate::model::stats::diagnostics(channels.clone(), cancel.clone());
    let drain = async {
        let ((), controller, ()) = tokio::join!(stop, controller, diagnostics);
        controller
    };
    usb.run(&channels, &cancel, drain).await
}
/// Runs the bridge until shutdown is requested or a component fails.
///
/// # Errors
///
/// The first [`AppError`] from platform setup, Bluetooth, USB attachment or the
/// session; a clean shutdown returns `Ok`.
pub async fn run(options: Options) -> Result<(), AppError> {
    let (_guard, bluetooth) = platform::initialize().await?;
    if options.output == "gamepad" && !options.bt_smoke_test {
        let bluetooth = std::rc::Rc::new(bluetooth);
        let cancel = CancellationToken::new();
        let shutdown = platform::shutdown().map_err(|e| AppError::Platform(e.to_string()))?;
        let stop = async {
            shutdown.await;
            cancel.cancel();
        };
        let result = tokio::select! {
            r = crate::controller::manager::run(bluetooth.clone(), options, cancel.clone()) => r,
            () = stop => Ok(()),
        };
        platform::close(&bluetooth).await;
        return result.map_err(AppError::from);
    }
    let result = async {
        if options.bt_smoke_test {
            // Boxed once at startup: the smoke test and session futures are tens of KiB.
            return Box::pin(bluetooth.smoke_test())
                .await
                .map_err(AppError::from);
        }
        let channels = Channels::default();
        let cancel = CancellationToken::new();
        let usb = usb::Attachment::prepare(&usb::Settings {
            manual: options.no_auto_attach,
            addr: options.usb_addr.clone(),
        })
        .await?;
        Box::pin(run_session(&bluetooth, &options, usb, cancel, channels)).await
    }
    .await;
    platform::close(&bluetooth).await;
    result
}

mod platform {
    use super::AppError;
    use crate::{model::bluetooth::linux::LinuxBluetooth, model::runtime::PriorityGuard};

    pub(super) fn shutdown() -> std::io::Result<impl Future<Output = ()>> {
        use tokio::signal::unix::{SignalKind, signal};
        let mut interrupt = signal(SignalKind::interrupt())?;
        let mut terminate = signal(SignalKind::terminate())?;
        let mut hangup = signal(SignalKind::hangup())?;
        Ok(async move {
            tokio::select! {
                _ = interrupt.recv() => {},
                _ = terminate.recv() => {},
                _ = hangup.recv() => {},
            }
        })
    }

    pub(super) async fn initialize() -> Result<(Option<PriorityGuard>, LinuxBluetooth), AppError> {
        let priority = PriorityGuard::try_raise();
        let bluetooth = LinuxBluetooth::new().await?;
        Ok((priority, bluetooth))
    }
    pub(super) async fn close(bluetooth: &LinuxBluetooth) {
        bluetooth.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_removed_virtual_controller_is_a_runtime_failure() {
        let error = AppError::from(usb::Error::Transport(std::io::Error::other(
            "kernel removed virtual controller",
        )));
        assert_eq!(
            error.to_string(),
            "USB transport ended: kernel removed virtual controller"
        );
        assert_eq!(error.exit_code(), 1);
    }
}

/// Replace an unprivileged Linux process with the same invocation as root.
mod elevation {
    use std::{
        ffi::OsString,
        io::{self, IsTerminal},
        os::unix::process::CommandExt,
        path::Path,
        process::Command,
    };

    fn command(
        tty: bool,
        executable: &Path,
        args: impl IntoIterator<Item = OsString>,
        rust_log: Option<OsString>,
    ) -> Command {
        let mut command = if tty {
            let mut command = Command::new("sudo");
            command.arg("--");
            command
        } else {
            Command::new("pkexec")
        };
        command.arg("/usr/bin/env");
        if let Some(value) = rust_log {
            let mut assignment = OsString::from("RUST_LOG=");
            assignment.push(value);
            command.arg(assignment);
        }
        command.arg(executable).args(args);
        command
    }

    /// True when `CAP_NET_ADMIN` (12) and `CAP_NET_RAW` (13) are effective, as when a
    /// service grants them as ambient capabilities to an unprivileged user.
    fn has_bluetooth_capabilities() -> bool {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find_map(|l| l.strip_prefix("CapEff:"))
                    .and_then(|v| u64::from_str_radix(v.trim(), 16).ok())
            })
            .is_some_and(|caps| caps & (1 << 12) != 0 && caps & (1 << 13) != 0)
    }

    /// Re-runs this process as root through `sudo` (terminal) or `pkexec` (no terminal),
    /// unless it already is root or holds the Bluetooth capabilities.
    ///
    /// # Errors
    ///
    /// When the elevation program cannot be started.
    pub fn elevate() -> io::Result<()> {
        // SAFETY: geteuid takes no arguments, has no preconditions and always succeeds.
        if unsafe { libc::geteuid() } == 0 || has_bluetooth_capabilities() {
            return Ok(());
        }
        Err(command(
            io::stdin().is_terminal(),
            &std::env::current_exe()?,
            std::env::args_os().skip(1),
            std::env::var_os("RUST_LOG"),
        )
        .exec())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tty_uses_sudo_and_preserves_log_filter() {
            let command = command(
                true,
                Path::new("/x"),
                [OsString::from("--a")],
                Some(OsString::from("debug")),
            );
            assert_eq!(command.get_program(), "sudo");
            assert_eq!(
                command.get_args().collect::<Vec<_>>(),
                ["--", "/usr/bin/env", "RUST_LOG=debug", "/x", "--a"]
            );
        }

        #[test]
        fn no_tty_uses_pkexec_and_preserves_log_filter() {
            let command = command(
                false,
                Path::new("/x"),
                [OsString::from("--a")],
                Some(OsString::from("debug")),
            );
            assert_eq!(command.get_program(), "pkexec");
            assert_eq!(
                command.get_args().collect::<Vec<_>>(),
                ["/usr/bin/env", "RUST_LOG=debug", "/x", "--a"]
            );
        }

        #[test]
        fn missing_log_filter_is_omitted_and_spaces_stay_in_one_argument() {
            let command = command(
                true,
                Path::new("/home/user/.cargo/bin/ns2pro-bridge"),
                ["--cache-file", "/tmp/cache with spaces.json"].map(OsString::from),
                None,
            );
            assert_eq!(command.get_program(), "sudo");
            assert_eq!(
                command.get_args().collect::<Vec<_>>(),
                [
                    "--",
                    "/usr/bin/env",
                    "/home/user/.cargo/bin/ns2pro-bridge",
                    "--cache-file",
                    "/tmp/cache with spaces.json"
                ]
            );
        }
    }
}
pub use elevation::elevate;
