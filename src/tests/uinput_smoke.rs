//! Creates the real virtual gamepad, presses every control once and reads the events
//! back from the kernel. Needs `/dev/uinput` (member of group `input`), so it only
//! runs on request: `cargo test uinput -- --ignored`.
use crate::model::{
    output::gamepad::Gamepad,
    protocol::{Buttons, InputState},
};
use std::{
    io::Read,
    os::unix::fs::OpenOptionsExt,
    thread::sleep,
    time::{Duration, Instant},
};

const NAME: &str = "padforge uinput smoke test";
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;

/// Finds `/dev/input/eventN` for the device called [`NAME`].
fn event_node() -> String {
    let devices = std::fs::read_to_string("/proc/bus/input/devices").unwrap();
    let block = devices
        .split("\n\n")
        .find(|b| b.contains(NAME))
        .expect("virtual gamepad not listed");
    let handlers = block
        .lines()
        .find_map(|l| l.strip_prefix("H: Handlers="))
        .unwrap();
    let handler = handlers
        .split_whitespace()
        .find(|w| w.starts_with("event"))
        .unwrap();
    format!("/dev/input/{handler}")
}

fn events(file: &mut std::fs::File) -> Vec<(u16, u16, i32)> {
    let mut buffer = [0u8; 24 * 64];
    let mut out = vec![];
    while let Ok(n) = file.read(&mut buffer) {
        for chunk in buffer.get(..n).unwrap().as_chunks::<24>().0 {
            let kind = u16::from_ne_bytes([chunk[16], chunk[17]]);
            let code = u16::from_ne_bytes([chunk[18], chunk[19]]);
            let value = i32::from_ne_bytes([chunk[20], chunk[21], chunk[22], chunk[23]]);
            if kind == EV_KEY || kind == EV_ABS {
                out.push((kind, code, value));
            }
        }
    }
    out
}

#[test]
#[ignore = "needs /dev/uinput access"]
fn every_control_reaches_the_kernel_with_its_code() {
    let mut pad = Gamepad::create(NAME).unwrap();
    sleep(Duration::from_millis(500));
    let mut node = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(event_node())
        .unwrap();

    // (control, evdev code); codes are the contract with SDL's 057e:2009 mapping.
    let buttons = [
        (Buttons::A, 0x130),
        (Buttons::B, 0x131),
        (Buttons::X, 0x134),
        (Buttons::Y, 0x133),
        (Buttons::CAPTURE, 0x135),
        (Buttons::L, 0x136),
        (Buttons::R, 0x137),
        (Buttons::ZL, 0x138),
        (Buttons::ZR, 0x139),
        (Buttons::MINUS, 0x13a),
        (Buttons::PLUS, 0x13b),
        (Buttons::HOME, 0x13c),
        (Buttons::LEFT_STICK, 0x13d),
        (Buttons::RIGHT_STICK, 0x13e),
        (Buttons::GL, 0x224),
        (Buttons::GR, 0x225),
        (Buttons::C, 0x2c0),
    ];
    for (button, code) in buttons {
        pad.update(&InputState {
            buttons: button,
            ..InputState::default()
        })
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut seen = false;
        while !seen && Instant::now() < deadline {
            seen = events(&mut node).contains(&(EV_KEY, code, 1));
            sleep(Duration::from_millis(5));
        }
        assert!(seen, "{button:?} did not produce key {code:#x}");
        pad.update(&InputState::default()).unwrap();
    }
}
