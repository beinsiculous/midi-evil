use super::*;
use crate::controls::caller_frames::Frames;

#[test]
fn pad_loop_installs_gate_and_pad_and_bus_mute_reach_dirty_updates() {
    let mut frames = Frames::new();
    let mut page = BeatsPage::new(&frames.context);
    let mut dialogs = crate::dialogs::DesktopDialogs;
    page.page = Page::Edit;
    page.kit.pads[0].as_mut().unwrap().gate_seconds = None;
    frames.run(vec![], |ui| {
        page.show(ui, 120.0, &mut dialogs, true);
    });
    frames.run(vec![frames.click("Loop trimmed range")], |ui| {
        page.show(ui, 120.0, &mut dialogs, true);
    });
    assert!(page.kit.pads[0].as_ref().unwrap().voice.loop_enabled);
    assert_eq!(page.kit.pads[0].as_ref().unwrap().gate_seconds, Some(1.0));
    assert!(page.dirty);
    page.page = Page::Mix;
    page.dirty = false;
    frames.run(vec![], |ui| {
        page.show(ui, 120.0, &mut dialogs, true);
    });
    frames.run(vec![frames.click("Mute pad")], |ui| {
        page.show(ui, 120.0, &mut dialogs, true);
    });
    assert!(page.kit.pads[0].as_ref().unwrap().muted);
    assert!(page.dirty);
    page.dirty = false;
    frames.run(vec![frames.click("Bus 1 mute")], |ui| {
        page.show(ui, 120.0, &mut dialogs, true);
    });
    assert!(page.kit.buses[0].muted);
    assert!(page.dirty);
}
