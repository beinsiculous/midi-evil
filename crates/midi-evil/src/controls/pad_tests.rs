use super::*;
use crate::controls::caller_frames::Frames;

#[test]
fn pad_loop_installs_gate_and_pad_and_bus_mute_reach_dirty_updates() {
    let mut frames = Frames::new();
    let mut page = BeatsPage::new(&frames.context);
    let mut announcer = Announcer::default();
    let mut dialogs = crate::dialogs::DesktopDialogs;
    let mut output = crate::live_player::DeviceLiveOutput;
    let said = std::cell::Cell::new(None);
    let mut show = |page: &mut BeatsPage, ui: &mut egui::Ui| {
        let outcome = page.show(
            ui,
            Surroundings {
                tempo: 120.0,
                dialogs: &mut dialogs,
                announcer: &mut announcer,
                behind_a_popup: false,
                output: &mut output,
            },
        );
        said.set(outcome.said);
    };
    page.page = Page::Edit;
    page.kit.pads[0].as_mut().unwrap().gate_seconds = None;
    frames.run(vec![], |ui| show(&mut page, ui));
    frames.run(vec![frames.click("Pad 1, loop")], |ui| show(&mut page, ui));
    assert!(page.kit.pads[0].as_ref().unwrap().voice.loop_enabled);
    assert_eq!(page.kit.pads[0].as_ref().unwrap().gate_seconds, Some(1.0));
    assert!(page.edits.unsaved());
    page.edits.keep_all();
    frames.run(vec![frames.click("Pad 1, timed gate")], |ui| {
        show(&mut page, ui)
    });
    assert_eq!(page.kit.pads[0].as_ref().unwrap().gate_seconds, Some(1.0));
    assert!(!page.edits.unsaved());
    let said_of_the_gate = said.take().unwrap();
    assert!(
        said_of_the_gate.ends_with("is looped, so its gate stays on."),
        "{said_of_the_gate}"
    );
    assert_eq!(
        frames.toggled("Pad 1, timed gate"),
        Some(egui::accesskit::Toggled::True),
        "what is still on is never shown off"
    );
    page.page = Page::Mix;
    frames.run(vec![], |ui| show(&mut page, ui));
    frames.run(vec![frames.click("Pad 1, mute")], |ui| show(&mut page, ui));
    assert!(page.kit.pads[0].as_ref().unwrap().muted);
    assert!(page.edits.unsaved());
    page.edits.keep_all();
    frames.run(vec![frames.click("Bus 1, mute")], |ui| show(&mut page, ui));
    assert_eq!(said.take().as_deref(), Some("Bus 1 muted."));
    assert!(page.kit.buses[0].muted);
    assert!(page.edits.unsaved());
}
