//! Creates the virtual gamepad and presses every control once, in a fixed order.
#![expect(clippy::print_stdout, clippy::unwrap_used, reason = "smoke test")]
use ns2pro_bridge::gamepad::Gamepad;
use ns2pro_proto::{Buttons, InputState};
use std::{thread::sleep, time::Duration};
fn main() {
    let mut pad = Gamepad::create("Nintendo Switch Pro Controller").unwrap();
    sleep(Duration::from_millis(2500));
    let buttons = [
        Buttons::A,
        Buttons::B,
        Buttons::X,
        Buttons::Y,
        Buttons::L,
        Buttons::R,
        Buttons::ZL,
        Buttons::ZR,
        Buttons::MINUS,
        Buttons::PLUS,
        Buttons::HOME,
        Buttons::CAPTURE,
        Buttons::LEFT_STICK,
        Buttons::RIGHT_STICK,
        Buttons::UP,
        Buttons::DOWN,
        Buttons::LEFT,
        Buttons::RIGHT,
        Buttons::GL,
        Buttons::GR,
    ];
    let mut states: Vec<InputState> = buttons
        .iter()
        .map(|&b| InputState {
            buttons: b,
            ..InputState::default()
        })
        .collect();
    for (lx, ly, rx, ry) in [
        (0xFFF, 0x800, 0x800, 0x800),
        (0x800, 0xFFF, 0x800, 0x800),
        (0x800, 0x800, 0xFFF, 0x800),
        (0x800, 0x800, 0x800, 0xFFF),
    ] {
        let mut s = InputState::default();
        (
            s.left_stick.x,
            s.left_stick.y,
            s.right_stick.x,
            s.right_stick.y,
        ) = (lx, ly, rx, ry);
        states.push(s);
    }
    for s in states {
        pad.update(&s).unwrap();
        sleep(Duration::from_millis(150));
        pad.update(&InputState::default()).unwrap();
        sleep(Duration::from_millis(100));
    }
    println!("done");
}
