//! The keys that play the pads: four rows of the keyboard, as the pads lie, the lowest first.

use eframe::egui::Key;
use evil_beats::PAD_COUNT;

pub const KEYS: [(Key, &str); PAD_COUNT] = [
    (Key::Z, "Z"),
    (Key::X, "X"),
    (Key::C, "C"),
    (Key::V, "V"),
    (Key::A, "A"),
    (Key::S, "S"),
    (Key::D, "D"),
    (Key::F, "F"),
    (Key::Q, "Q"),
    (Key::W, "W"),
    (Key::E, "E"),
    (Key::R, "R"),
    (Key::Num1, "1"),
    (Key::Num2, "2"),
    (Key::Num3, "3"),
    (Key::Num4, "4"),
];
