//! Linux uinput gamepad.
//!
//! Exposes the controller as a Nintendo Switch Pro Controller (057e:2009), an identity
//! that SDL and Steam already map completely. Their built-in entry for the Switch 2 id
//! (057e:2069) expects a different layout and breaks ZR.
#![expect(
    unsafe_code,
    clippy::as_conversions,
    reason = "uinput is a raw ioctl/write kernel interface"
)]
use crate::model::channels::Channels;
use crate::model::protocol::input::{Buttons, InputState, STICK_CENTER};
use std::{
    fs::{File, OpenOptions},
    io::Write,
    os::fd::AsRawFd,
};
use tokio_util::sync::CancellationToken;

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const SYN_REPORT: u16 = 0;

const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;

const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_SELECT: u16 = 0x13a;
const BTN_START: u16 = 0x13b;
const BTN_MODE: u16 = 0x13c;
const BTN_THUMBL: u16 = 0x13d;
const BTN_THUMBR: u16 = 0x13e;
const BTN_Z: u16 = 0x135;
const BTN_TL2: u16 = 0x138;
const BTN_TR2: u16 = 0x139;
const BTN_TRIGGER_HAPPY1: u16 = 0x2c0;
const BTN_GRIPL: u16 = 0x224;
const BTN_GRIPR: u16 = 0x225;

const UI_DEV_CREATE: libc::c_ulong = 0x5501;
const UI_DEV_DESTROY: libc::c_ulong = 0x5502;
const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
const UI_ABS_SETUP: libc::c_ulong = 0x401c_5504;
const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;
const UI_SET_ABSBIT: libc::c_ulong = 0x4004_5567;

const BUS_USB: u16 = 0x03;

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}
#[repr(C)]
struct UinputSetup {
    id: InputId,
    name: [u8; 80],
    ff_effects_max: u32,
}
#[repr(C)]
struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}
#[repr(C)]
struct UinputAbsSetup {
    code: u16,
    absinfo: AbsInfo,
}

/// Button codes for the Switch Pro identity, chosen against the SDL/Steam mapping
/// for 057e:2009 (`a:b0,b:b1,y:b2,x:b3`): A, B, X and Y all by printed label,
/// as confirmed by playing. Codes above `BTN_THUMBR` must stay above it, or the
/// button indices that mapping relies on would shift.
const BUTTONS: [(Buttons, u16); 17] = [
    (Buttons::A, BTN_SOUTH),
    (Buttons::B, BTN_EAST),
    (Buttons::X, BTN_WEST),
    (Buttons::Y, BTN_NORTH),
    (Buttons::CAPTURE, BTN_Z),
    (Buttons::L, BTN_TL),
    (Buttons::R, BTN_TR),
    (Buttons::ZL, BTN_TL2),
    (Buttons::ZR, BTN_TR2),
    (Buttons::MINUS, BTN_SELECT),
    (Buttons::PLUS, BTN_START),
    (Buttons::HOME, BTN_MODE),
    (Buttons::LEFT_STICK, BTN_THUMBL),
    (Buttons::RIGHT_STICK, BTN_THUMBR),
    (Buttons::GL, BTN_GRIPL),
    (Buttons::GR, BTN_GRIPR),
    (Buttons::C, BTN_TRIGGER_HAPPY1),
];

/// A created uinput device; destroyed on drop.
#[derive(Debug)]
pub struct Gamepad {
    file: File,
    last: Option<InputState>,
}

fn ioctl(file: &File, request: libc::c_ulong, arg: libc::c_ulong) -> std::io::Result<()> {
    // SAFETY: the fd is open for the lifetime of `file`; callers pass either an
    // integer argument or a pointer to a live, correctly sized #[repr(C)] value.
    let r = unsafe { libc::ioctl(file.as_raw_fd(), request, arg) };
    if r < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

impl Gamepad {
    /// Creates the virtual gamepad.
    ///
    /// # Errors
    ///
    /// When `/dev/uinput` cannot be opened or configured.
    pub fn create(name: &str) -> std::io::Result<Self> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags_nonblock()
            .open("/dev/uinput")?;
        ioctl(&file, UI_SET_EVBIT, EV_KEY.into())?;
        ioctl(&file, UI_SET_EVBIT, EV_ABS.into())?;
        for (_, code) in BUTTONS {
            ioctl(&file, UI_SET_KEYBIT, code.into())?;
        }
        let axes = [
            (ABS_X, -32767, 32767, 32, 128),
            (ABS_Y, -32767, 32767, 32, 128),
            (ABS_RX, -32767, 32767, 32, 128),
            (ABS_RY, -32767, 32767, 32, 128),
            (ABS_HAT0X, -1, 1, 0, 0),
            (ABS_HAT0Y, -1, 1, 0, 0),
        ];
        for (code, minimum, maximum, fuzz, flat) in axes {
            ioctl(&file, UI_SET_ABSBIT, code.into())?;
            let setup = UinputAbsSetup {
                code,
                absinfo: AbsInfo {
                    value: 0,
                    minimum,
                    maximum,
                    fuzz,
                    flat,
                    resolution: 0,
                },
            };
            ioctl(&file, UI_ABS_SETUP, &raw const setup as libc::c_ulong)?;
        }
        let mut setup = UinputSetup {
            // Identity hid-nintendo reports for a USB Switch Pro Controller.
            id: InputId {
                bustype: BUS_USB,
                vendor: 0x057e,
                product: 0x2009,
                version: 0x8111,
            },
            name: [0; 80],
            ff_effects_max: 0,
        };
        let bytes = name.as_bytes();
        let len = bytes.len().min(79);
        if let (Some(dst), Some(src)) = (setup.name.get_mut(..len), bytes.get(..len)) {
            dst.copy_from_slice(src);
        }
        ioctl(&file, UI_DEV_SETUP, &raw const setup as libc::c_ulong)?;
        ioctl(&file, UI_DEV_CREATE, 0)?;
        Ok(Self { file, last: None })
    }

    /// Writes the changes from the previous state, then a sync report.
    ///
    /// # Errors
    ///
    /// When the kernel rejects the write.
    pub fn update(&mut self, state: &InputState) -> std::io::Result<()> {
        if self.last.as_ref() == Some(state) {
            return Ok(());
        }
        let previous = self.last.unwrap_or_else(neutral);
        let mut events: Vec<u8> = Vec::with_capacity(24 * 24);
        for (button, code) in BUTTONS {
            let now = state.buttons.contains(button);
            if now != previous.buttons.contains(button) {
                push(&mut events, EV_KEY, code, i32::from(now));
            }
        }
        let axis = |v: u16| (i32::from(v) - i32::from(STICK_CENTER)) * 16;
        let mut abs = |code: u16, now: i32, before: i32| {
            if now != before {
                push(&mut events, EV_ABS, code, now);
            }
        };
        abs(ABS_X, axis(state.left_stick.x), axis(previous.left_stick.x));
        abs(
            ABS_Y,
            -axis(state.left_stick.y),
            -axis(previous.left_stick.y),
        );
        abs(
            ABS_RX,
            axis(state.right_stick.x),
            axis(previous.right_stick.x),
        );
        abs(
            ABS_RY,
            -axis(state.right_stick.y),
            -axis(previous.right_stick.y),
        );
        let hat = |s: &InputState, neg, pos| {
            i32::from(s.buttons.contains(pos)) - i32::from(s.buttons.contains(neg))
        };
        abs(
            ABS_HAT0X,
            hat(state, Buttons::LEFT, Buttons::RIGHT),
            hat(&previous, Buttons::LEFT, Buttons::RIGHT),
        );
        abs(
            ABS_HAT0Y,
            hat(state, Buttons::UP, Buttons::DOWN),
            hat(&previous, Buttons::UP, Buttons::DOWN),
        );
        drop(abs);
        self.last = Some(*state);
        if events.is_empty() {
            return Ok(());
        }
        push(&mut events, EV_SYN, SYN_REPORT, 0);
        match self.file.write_all(&events) {
            // A full kernel queue only drops this frame; the next one carries the state.
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            r => r,
        }
    }
}

/// Appends one `struct input_event` (64-bit: zero timeval, which the kernel stamps; type, code, value).
fn push(events: &mut Vec<u8>, kind: u16, code: u16, value: i32) {
    events.extend_from_slice(&[0u8; 16]);
    events.extend_from_slice(&kind.to_ne_bytes());
    events.extend_from_slice(&code.to_ne_bytes());
    events.extend_from_slice(&value.to_ne_bytes());
}

fn neutral() -> InputState {
    InputState::default()
}

impl Drop for Gamepad {
    fn drop(&mut self) {
        let _ = ioctl(&self.file, UI_DEV_DESTROY, 0);
    }
}

trait NonBlock {
    fn custom_flags_nonblock(&mut self) -> &mut Self;
}
impl NonBlock for OpenOptions {
    fn custom_flags_nonblock(&mut self) -> &mut Self {
        use std::os::unix::fs::OpenOptionsExt;
        self.custom_flags(libc::O_NONBLOCK)
    }
}

/// Mirrors the latest controller input onto `pad` until cancelled.
pub async fn run(mut pad: Gamepad, channels: Channels, cancel: CancellationToken) {
    let mut input = channels.input.subscribe();
    loop {
        let state = input.borrow_and_update().state;
        if let Err(error) = pad.update(&state) {
            tracing::warn!(%error, "uinput write failed");
        }
        tokio::select! {
            () = cancel.cancelled() => break,
            changed = input.changed() => if changed.is_err() { break },
        }
    }
    let _ = pad.update(&neutral());
}
