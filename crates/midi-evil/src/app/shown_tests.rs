//! What the browser build shows: nothing the platform's list leaves out is drawn, a request for a
//! view it leaves out stays where it is, by every command that can ask for one, and no stop is
//! left that only a pointer could drag. The desktop draws all of it.

use super::front_end_tests::*;
use super::test_harness::*;
use super::*;

/// The names of what the browser leaves out, as the desktop draws them.
const LEFT_OUT: [&str; 2] = ["Record microphone into Osc A", "Relink MIDI…"];

fn drum_and_synth_project() -> Project {
    let mut project = three_notes();
    let instrument = project
        .add_instrument(Instrument::drum_kit("Drums", "maxwell"))
        .unwrap();
    project
        .add_track(Track {
            name: "Drums".into(),
            instrument,
            notes: vec![note_at(36, 0, 120)],
            ..Track::default()
        })
        .unwrap();
    project
}

/// Every name in the tree, across every view, the Synth view on each of its pages, the Project menu, the
/// About window, the Keyboard notes, the sound library and the export row, with a note under the cursor and a
/// drum track and a synth track each selected in turn.
fn every_name(harness: &mut Harness) -> Vec<String> {
    let mut names = Vec::new();
    let mut collect = |harness: &mut Harness| {
        harness.run(vec![]);
        harness.run(vec![]);
        names.extend(
            harness
                .nodes()
                .iter()
                .filter_map(|node| node.label().map(str::to_owned)),
        );
    };
    harness.app.source_midi = Some(PathBuf::from("song.mid"));
    harness.app.show_export = true;
    harness.app.show_automation = true;
    for track in [0, 1] {
        harness.app.select_sound_track(track);
        for view in [
            View::Song,
            View::Notes,
            View::Mixer,
            View::Keyboard,
            View::Pads,
            View::Synth,
        ] {
            harness.app.select_view(view);
            collect(harness);
        }
        if let Some(lab) = &mut harness.app.patch_lab {
            lab.page = crate::patch_lab::PatchPage::Samples;
            collect(harness);
        }
    }
    harness.app.select_sound_track(0);
    harness.app.select_view(View::Notes);
    harness.key(plain(egui::Key::ArrowRight));
    collect(harness);
    harness.click("Project");
    collect(harness);
    harness.app.show_about = true;
    harness.app.show_key_help = true;
    harness.app.sounds.open = true;
    collect(harness);
    names
}

#[test]
fn the_browser_draws_nothing_its_list_leaves_out_and_the_desktop_draws_it_all() {
    let mut desktop = Harness::new(drum_and_synth_project());
    let drawn = every_name(&mut desktop);
    for name in LEFT_OUT {
        assert!(
            drawn.iter().any(|drawn| drawn == name),
            "the desktop draws {name:?}"
        );
    }
    let mut harness = browser(drum_and_synth_project());
    let drawn = every_name(&mut harness);
    for name in LEFT_OUT {
        assert!(
            !drawn.iter().any(|drawn| drawn == name),
            "the browser draws {name:?}"
        );
    }
    for name in [
        "Add a synth track",
        "Track actions",
        "Undo",
        "Keyboard notes…",
        "MIDI input port",
        "Refresh MIDI inputs",
        "Import MIDI…",
        "Export MIDI…",
        "Render WAV…",
        "Render section WAV…",
        "Export",
        "Standard MIDI…",
        "Stereo WAV…",
        "Section WAV…",
        "Recover rhythm from WAV…",
        "Track stems…",
        "Arrangement parts…",
        "Automation",
        "Automation lane kind",
        "Previous point",
        "Next point",
        "Add point",
        "MIXER",
        "KEYBOARD",
        "Letter keys play notes",
        "PADS",
        "Add a Maxwell drum-kit track",
        "Open Pads",
        "Mixer & FX",
        "Drums gain",
        "Output levels: Nothing played yet.",
        "SYNTH",
        "Open Evil Synth",
        "Edit / save synth patch",
        "Save & assign…",
        "Resample section into Osc A",
    ] {
        assert!(
            drawn.iter().any(|drawn| drawn == name),
            "the browser draws {name:?}"
        );
    }
}

#[test]
fn every_view_is_shown_on_both_platforms_by_every_command_that_asks_for_one() {
    for mut harness in [
        Harness::new(drum_and_synth_project()),
        browser(drum_and_synth_project()),
    ] {
        for start in [View::Song, View::Notes, View::Mixer, View::Keyboard] {
            assert!(harness.app.select_view(start));
            assert!(harness.app.select_view(View::Synth));
            assert!(harness.app.view() == View::Synth, "from {start:?}");
            assert!(harness.app.select_view(start));
            harness.app.open_patch_lab();
            assert!(harness.app.view() == View::Synth, "opening the patch lab");
            harness.run(vec![]);
        }
    }
}

#[test]
fn a_drum_track_goes_to_the_pads_and_a_synth_from_them_to_the_synth_view() {
    for mut harness in [
        Harness::new(drum_and_synth_project()),
        browser(drum_and_synth_project()),
    ] {
        harness.app.select_view(View::Keyboard);
        harness.app.select_sound_track(1);
        assert!(harness.app.view() == View::Pads, "a drum track chosen");
        harness.app.select_sound_track(0);
        assert!(harness.app.view() == View::Synth, "a synth track chosen");
        harness.app.add_drum_track();
        assert!(harness.app.view() == View::Pads, "a drum track added");
        harness.app.add_track();
        assert!(harness.app.view() == View::Synth, "a synth track added");
    }
}

#[test]
fn in_the_browser_no_window_moves_and_no_panel_resizes() {
    // Two windows open and the Automation panel shown: the stops they, the side panel's edge and
    // the Automation panel's would add, by name in the tree and by id among the frame's focusable
    // widgets. egui makes a title bar's widget only for a window that moves or collapses, and a
    // panel's handle only while it resizes.
    let title_bars = [
        egui::Id::unique("keyboard-notes").with("__title_click"),
        egui::Id::unique("sound-library").with("__title_click"),
    ]
    .map(|title_bar| title_bar.accesskit_id());
    let show_them = |harness: &mut Harness| {
        harness.app.show_key_help = true;
        harness.app.sounds.open = true;
        harness.app.show_automation = true;
        harness.app.select_view(View::Notes);
        harness.run(vec![]);
        harness.run(vec![]);
    };
    let mut desktop = Harness::new(three_notes());
    show_them(&mut desktop);
    // The desktop's handles, found by name there. The browser draws the same panels in the same
    // place, so a handle it kept would have the same id, named or not.
    let handle = desktop.node("Side panel width, dragged with a pointer").0;
    let automation_handle = desktop
        .node("Automation panel height, dragged with a pointer")
        .0;
    let stops = |harness: &Harness| {
        let focusable: Vec<egui::accesskit::NodeId> = harness.context.viewport(|viewport| {
            let widgets = &viewport.this_pass.widgets;
            widgets
                .layers()
                .flat_map(|(_, layer)| layer)
                .filter(|widget| widget.sense.is_focusable())
                .map(|widget| widget.id.accesskit_id())
                .collect()
        });
        let in_order: Vec<egui::accesskit::NodeId> = title_bars
            .into_iter()
            .chain([handle, automation_handle])
            .filter(|stop| focusable.contains(stop))
            .collect();
        let named: Vec<String> = harness
            .nodes()
            .iter()
            .filter_map(|node| node.label().map(str::to_owned))
            .filter(|name| {
                name.contains("title bar")
                    || name.starts_with("Side panel width")
                    || name.starts_with("Automation panel height")
            })
            .collect();
        (in_order, named)
    };
    let (in_order, named) = stops(&desktop);
    for (stop, what) in title_bars
        .into_iter()
        .zip([
            "the Keyboard notes' title bar",
            "the Sound library's title bar",
        ])
        .chain([
            (handle, "the side panel's handle"),
            (automation_handle, "the Automation panel's handle"),
        ])
    {
        assert!(
            in_order.contains(&stop),
            "on the desktop {what} is focusable"
        );
    }
    assert!(
        named
            .iter()
            .any(|name| name.starts_with("Keyboard notes, title bar"))
    );
    assert!(
        named
            .iter()
            .any(|name| name.starts_with("Side panel width"))
    );
    assert!(
        named
            .iter()
            .any(|name| name.starts_with("Automation panel height"))
    );
    let mut harness = browser(three_notes());
    show_them(&mut harness);
    assert_eq!(stops(&harness), (Vec::new(), Vec::new()));
}
