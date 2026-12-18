//! Creates the virtual gamepad, presses B and tilts the left stick, then exits.
#![expect(clippy::print_stdout, clippy::unwrap_used, reason = "smoke test")]
use ns2pro_bridge::gamepad::Gamepad;
use ns2pro_proto::{Buttons, InputState};
fn main() {
    let mut pad = Gamepad::create("padlink prueba").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(800));
    let mut s = InputState::default();
    s.buttons = Buttons(Buttons::A.0 | Buttons::ZR.0 | Buttons::GL.0 | Buttons::GR.0 | Buttons::CAPTURE.0 | Buttons::C.0);
    s.left_stick.x = 0x0FFF;
    pad.update(&s).unwrap();
    println!("pressed");
    std::thread::sleep(std::time::Duration::from_millis(1500));
}
