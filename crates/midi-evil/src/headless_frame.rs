//! One egui frame with no window behind it, as the tests run them.

use eframe::egui;

/// Run `body` as one frame of `context`. No painter takes the frame's textures here, and egui
/// panics when an output is dropped with some left in it, so they are cleared.
pub fn run(
    context: &egui::Context,
    input: egui::RawInput,
    body: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let mut output = context.run_ui(input, body);
    output.textures_delta.clear();
    output
}
