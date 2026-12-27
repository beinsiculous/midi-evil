//! The Synth view's files where files are kept elsewhere, through whole frames against files a test
//! gives, and a section resampled there: what is picked, read, rendered or written for a draft, and
//! what becomes of it when the draft was edited, compared, left, replaced or discarded meanwhile.

use egui::Key;
use evil_synth::{Patch, SampleOscillator, SampleZone, StereoSound, Waveform};

use super::files_elsewhere_tests::{asking, elsewhere};
use super::front_end_tests::browser;
use super::pads_files_tests::{
    answer, click, command, frame, held, pick, place, read, said, wav, written,
};
use super::question::Asking;
use super::render_elsewhere_tests::ScriptedWorkers;
use super::test_harness::*;
use super::*;
use crate::files_elsewhere::{
    HeldFile, LIVE_NUMBERS_LIMIT_BYTES, LIVE_PATCH_LIMIT_BYTES, LIVE_SAMPLE_LIMIT_BYTES, Picked,
    SaveAnswer,
};
use crate::patch_lab::LoadInto;

/// Two synth tracks, Lead and Bass, of an instrument each, and Lead's patch in the Synth view.
fn shown() -> (Harness, ScriptedFiles) {
    let mut project = project_with(&[&[note_at(60, 0, 480)], &[note_at(48, 0, 480)]]);
    project.tracks[0].name = "Lead".into();
    let second = project
        .add_instrument(Instrument::synth("Second", "bass"))
        .unwrap();
    project.tracks[1].instrument = second;
    project.tracks[1].name = "Bass".into();
    let (mut harness, files) = elsewhere(project, true);
    files.script().inspects_in_this_process = true;
    harness.app.select_sound_track(0);
    harness.app.select_view(View::Synth);
    said(&mut harness);
    (harness, files)
}

fn lab(harness: &mut Harness) -> &mut PatchLab {
    harness.app.patch_lab.as_mut().expect("a patch in hand")
}

fn kick() -> SampleOscillator {
    let mut sample = SampleOscillator::new(vec![0.5; 100], 48_000);
    sample.name = "Kick".into();
    sample
}

fn named(name: &str) -> Patch {
    Patch {
        name: name.to_owned(),
        ..Patch::default()
    }
}

fn zone(low_key: u8, high_key: u8) -> SampleZone {
    SampleZone {
        identity: Default::default(),
        low_key,
        high_key,
        sample: kick(),
    }
}

/// Oscillator A in three zones.
fn in_zones(harness: &mut Harness) -> LoadInto {
    let zones = vec![zone(0, 40), zone(41, 80), zone(81, 127)];
    let identity = zones[1].identity;
    let oscillator = &mut lab(harness).patch.oscillators[0];
    oscillator.waveform = Waveform::Sample;
    oscillator.sample = None;
    oscillator.sample_zones = zones;
    frame(harness);
    LoadInto::Zone { identity, place: 1 }
}

fn bytes_of(patch: &Patch) -> Vec<u8> {
    patch.to_json_pretty().unwrap().into_bytes()
}

const A: LoadInto = LoadInto::Oscillator(0);

/// Asks for a sound, and has the chooser answer with `hat.wav`, whose reading is then held.
fn begin_loading(harness: &mut Harness, files: &ScriptedFiles, into: LoadInto) -> Vec<u8> {
    command(harness, |app| app.load_a_sound_elsewhere(into));
    let bytes = wav(100);
    pick(harness, files, "hat.wav", &bytes);
    said(harness);
    bytes
}

fn begin_opening(harness: &mut Harness, files: &ScriptedFiles) -> Vec<u8> {
    command(harness, StudioApp::open_a_patch_elsewhere);
    let bytes = bytes_of(&named("Mine"));
    pick(harness, files, "mine.json", &bytes);
    said(harness);
    bytes
}

fn begin_saving(harness: &mut Harness) {
    command(harness, StudioApp::save_the_patch_elsewhere);
}

fn an_edit(lab: &mut PatchLab) {
    lab.patch.gain = 0.123;
}

#[test]
fn a_patch_is_opened_as_a_draft_and_its_file_let_go() {
    let (mut harness, files) = shown();
    let project = harness.app.project.clone();
    click(&mut harness, "Patch");
    frame(&mut harness);
    click(&mut harness, "Load patch…");
    assert_eq!(files.script().picks, [vec!["json".to_owned()]]);
    // The menu has gone, and its button has the focus.
    assert_eq!(said(&mut harness), "Patch, button");
    let bytes = bytes_of(&named("Mine"));
    pick(&mut harness, &files, "mine.json", &bytes);
    assert_eq!(said(&mut harness), "Opening mine.json…");
    assert_eq!(files.script().reads[0].1, bytes.len() as u64 + 1);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "Opened Mine as a draft. Save & assign gives it to Lead."
    );
    assert_eq!(lab(&mut harness).patch.name, "Mine");
    assert_eq!(harness.app.project, project, "its track plays what it did");
    assert_eq!(files.script().let_go.len(), 1);
    assert!(harness.app.files.operation_ended());
}

#[test]
fn a_file_is_refused_unread_by_its_name_or_its_size() {
    type Begin = fn(&mut StudioApp);
    let open: Begin = StudioApp::open_a_patch_elsewhere;
    let load: Begin = |app| app.load_a_sound_elsewhere(A);
    for (begin, name, size, expected) in [
        (
            open,
            "mine.txt",
            10,
            "Could not open mine.txt: it is not a .json file.".to_owned(),
        ),
        (
            open,
            "big.json",
            LIVE_PATCH_LIMIT_BYTES + 1,
            format!("{} MiB", LIVE_PATCH_LIMIT_BYTES / 1_048_576),
        ),
        (
            load,
            "mine.mp3",
            10,
            "it is not a WAV or AIFF file.".to_owned(),
        ),
        (load, "big.wav", 48 * 1_048_576 + 1, "48 MiB".to_owned()),
    ] {
        let (mut harness, files) = shown();
        command(&mut harness, begin);
        files.answer_pick(Picked::Picked(HeldFile {
            number: 1,
            name: name.to_owned(),
            size,
        }));
        let heard = said(&mut harness);
        assert!(heard.contains(name) && heard.contains(&expected), "{heard}");
        assert!(files.script().reads.is_empty());
        assert_eq!(files.script().let_go.len(), 1);
    }
}

#[test]
fn a_patch_of_more_numbers_than_a_frame_has_time_for_is_not_parsed() {
    let (mut harness, files) = shown();
    let number = lab(&mut harness).number();
    let blank = " ".repeat(LIVE_NUMBERS_LIMIT_BYTES as usize);
    let bytes = format!("{{{blank}}}").into_bytes();
    command(&mut harness, StudioApp::open_a_patch_elsewhere);
    pick(&mut harness, &files, "old.json", &bytes);
    said(&mut harness);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        crate::speech::synth::numbers_too_large("old.json", LIVE_NUMBERS_LIMIT_BYTES)
    );
    assert_eq!(lab(&mut harness).number(), number);
}

#[test]
fn a_sound_goes_into_oscillator_a_and_a_file_that_is_none_says_so() {
    let (mut harness, files) = shown();
    let bytes = begin_loading(&mut harness, &files, A);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "Loaded hat into oscillator A. Save & assign to keep it."
    );
    let oscillator = &lab(&mut harness).patch.oscillators[0];
    assert_eq!(oscillator.waveform, Waveform::Sample);
    assert_eq!(oscillator.sample.as_ref().unwrap().samples.len(), 100);

    let before = lab(&mut harness).patch.clone();
    let length = begin_loading(&mut harness, &files, A).len();
    read(&mut harness, &files, vec![0; length]);
    let heard = said(&mut harness);
    assert!(heard.starts_with("Could not load hat.wav: "), "{heard}");
    assert_eq!(lab(&mut harness).patch, before);
}

#[test]
fn a_zones_file_finds_the_zone_wherever_it_moved_and_is_dropped_once_it_is_gone() {
    type Change = fn(&mut Vec<SampleZone>);
    let changes: [(&str, Change, Option<usize>); 5] = [
        ("left alone", |_| (), Some(1)),
        (
            "one below it split",
            |zones| {
                let mut upper = zones[0].clone();
                upper.identity = Default::default();
                zones[0].high_key = 20;
                upper.low_key = 21;
                zones.insert(1, upper);
            },
            Some(2),
        ),
        (
            "one below it removed",
            |zones| {
                zones.remove(0);
            },
            Some(0),
        ),
        (
            "removed",
            |zones| {
                zones.remove(1);
            },
            None,
        ),
        (
            "sliced",
            |zones| {
                zones[1] = zone(41, 60);
                zones.insert(2, zone(61, 80));
            },
            None,
        ),
    ];
    for (what, change, now) in changes {
        let (mut harness, files) = shown();
        let into = in_zones(&mut harness);
        let bytes = begin_loading(&mut harness, &files, into);
        change(&mut lab(&mut harness).patch.oscillators[0].sample_zones);
        read(&mut harness, &files, bytes);
        let heard = said(&mut harness);
        let zones = lab(&mut harness).patch.oscillators[0].sample_zones.clone();
        let loaded: Vec<usize> = (0..zones.len())
            .filter(|place| zones[*place].sample.name == "hat")
            .collect();
        match now {
            Some(place) => {
                assert_eq!(
                    heard,
                    format!(
                        "Loaded hat into zone {}. Save & assign to keep it.",
                        place + 1
                    ),
                    "{what}"
                );
                assert_eq!(loaded, [place], "{what}");
            }
            None => {
                assert_eq!(heard, "Zone 2 is gone, so its file was not used.", "{what}");
                assert!(loaded.is_empty(), "{what}");
            }
        }
    }
}

#[test]
fn an_oscillators_file_never_goes_to_another_that_took_its_place() {
    type Change = fn(&mut PatchLab);
    let changes: [(&str, Change, bool); 5] = [
        ("left alone", |_| (), true),
        (
            "removed",
            |lab| {
                lab.patch.oscillators.pop();
            },
            false,
        ),
        (
            "removed and another added",
            |lab| {
                lab.patch.oscillators.pop();
                lab.patch.oscillators.push(Default::default());
            },
            false,
        ),
        (
            "reset and another added",
            |lab| {
                assert!(lab.reset());
                lab.patch.oscillators.push(Default::default());
            },
            false,
        ),
        (
            "reset and the reset undone",
            |lab| {
                assert!(lab.reset());
                lab.undo_reset().unwrap();
            },
            true,
        ),
    ];
    for (what, change, is_loaded) in changes {
        let (mut harness, files) = shown();
        let last = lab(&mut harness).patch.oscillators.len();
        lab(&mut harness).patch.oscillators.push(Default::default());
        frame(&mut harness);
        let bytes = begin_loading(&mut harness, &files, LoadInto::Oscillator(last));
        change(lab(&mut harness));
        let before = lab(&mut harness).patch.clone();
        read(&mut harness, &files, bytes);
        let heard = said(&mut harness);
        let name = crate::speech::synth::oscillator(last);
        if is_loaded {
            assert!(heard.starts_with("Loaded hat into "), "{what}: {heard}");
        } else {
            assert_eq!(
                heard,
                format!("{name} is gone, so its file was not used."),
                "{what}"
            );
            assert!(!harness.app.question_is_open(), "{what}");
            assert_eq!(lab(&mut harness).patch, before, "{what}");
        }
    }
}

#[test]
fn a_file_for_a_draft_that_is_gone_is_dropped_and_said() {
    type Replace = fn(&mut StudioApp);
    let replaced: [(&str, Replace); 3] = [
        ("a new one", StudioApp::new_patch_elsewhere),
        ("discarded", StudioApp::clear_all_sound_drafts),
        ("its track's sound chosen again", |app| {
            app.cycle_sound(false);
        }),
    ];
    for (what, replace) in replaced {
        for opens in [true, false] {
            let (mut harness, files) = shown();
            let bytes = if opens {
                begin_opening(&mut harness, &files)
            } else {
                begin_loading(&mut harness, &files, A)
            };
            command(&mut harness, replace);
            said(&mut harness);
            let before = lab(&mut harness).patch.clone();
            read(&mut harness, &files, bytes);
            let expected = if opens {
                "mine.json was not opened: the draft it was to replace is gone."
            } else {
                "hat.wav was not loaded: the draft it was for is gone."
            };
            assert_eq!(said(&mut harness), expected, "{what}");
            assert_eq!(lab(&mut harness).patch, before, "{what}");
            assert!(!harness.app.question_is_open());
            assert!(harness.app.files.operation_ended());
        }
    }
}

#[test]
fn what_changed_while_its_file_was_read_is_asked_about_and_another_edit_is_not() {
    type Change = fn(&mut PatchLab);
    let another_sample: Change = |lab| {
        let oscillator = &mut lab.patch.oscillators[0];
        oscillator.waveform = Waveform::Sample;
        oscillator.sample = Some(kick());
    };
    for (opens, change, question) in [
        (
            true,
            an_edit as Change,
            Some("The draft changed while mine.json was read. Replace it?"),
        ),
        (
            false,
            another_sample,
            Some("Oscillator A changed while its file was read. Replace its sample?"),
        ),
        (false, an_edit as Change, None),
    ] {
        for reply in ["No", "Yes"] {
            let (mut harness, files) = shown();
            let bytes = if opens {
                begin_opening(&mut harness, &files)
            } else {
                begin_loading(&mut harness, &files, A)
            };
            change(lab(&mut harness));
            frame(&mut harness);
            read(&mut harness, &files, bytes);
            let before = lab(&mut harness).patch.clone();
            if let Some(question) = question {
                assert_eq!(asking(&harness), Some(Asking::ReplaceWhatChanged));
                assert!(said(&mut harness).contains(question));
                assert_eq!(files.script().let_go.len(), 1, "let go before the question");
                answer(&mut harness, reply);
            } else {
                assert!(!harness.app.question_is_open());
            }
            let heard = said(&mut harness);
            let now = lab(&mut harness).patch.clone();
            if question.is_some() && reply == "No" {
                assert_eq!(now, before);
                let expected = if opens {
                    "Kept the draft as it is. mine.json was not opened."
                } else {
                    "Kept oscillator A as it is. Nothing loaded."
                };
                assert!(heard.contains(expected), "{heard}");
            } else if opens {
                assert_eq!(now.name, "Mine");
            } else {
                assert_eq!(now.oscillators[0].sample.as_ref().unwrap().name, "hat");
            }
            assert!(harness.app.files.operation_ended());
        }
    }
}

#[test]
fn a_zone_changed_while_its_file_was_read_is_asked_about() {
    let (mut harness, files) = shown();
    let into = in_zones(&mut harness);
    let bytes = begin_loading(&mut harness, &files, into);
    lab(&mut harness).patch.oscillators[0].sample_zones[1]
        .sample
        .loop_enabled = true;
    read(&mut harness, &files, bytes);
    assert!(
        said(&mut harness).contains("Zone 2 changed while its file was read. Replace its sample?")
    );
    answer(&mut harness, "No");
    assert!(said(&mut harness).contains("Kept zone 2 as it is. Nothing loaded."));
}

#[test]
fn a_sound_read_while_comparing_goes_to_the_edits_kept_aside() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    let bytes = begin_loading(&mut harness, &files, A);
    click(&mut harness, "Compare");
    said(&mut harness);
    let compared = lab(&mut harness).patch.clone();
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "Loaded hat into oscillator A of your edits, kept aside while you compare. Save & assign \
         to keep it."
    );
    assert_eq!(lab(&mut harness).patch, compared);
    click(&mut harness, "Compare");
    let patch = &lab(&mut harness).patch;
    assert_eq!(patch.gain, 0.123);
    assert_eq!(patch.oscillators[0].waveform, Waveform::Sample);
}

#[test]
fn a_file_finds_a_draft_left_for_another_track_edited_or_not_and_names_its_track() {
    for edited in [true, false] {
        for opens in [true, false] {
            let (mut harness, files) = shown();
            if edited && !opens {
                an_edit(lab(&mut harness));
                frame(&mut harness);
            }
            let bytes = if opens {
                begin_opening(&mut harness, &files)
            } else {
                begin_loading(&mut harness, &files, A)
            };
            command(&mut harness, |app| {
                app.select_sound_track(1);
            });
            said(&mut harness);
            let bass = lab(&mut harness).patch.clone();
            read(&mut harness, &files, bytes);
            let expected = if opens {
                "Opened Mine as the draft of Lead. Save & assign gives it to Lead."
            } else {
                "Loaded hat into oscillator A of Lead. Save & assign to keep it."
            };
            assert_eq!(said(&mut harness), expected);
            assert_eq!(lab(&mut harness).patch, bass);
            assert!(harness.app.has_sound_drafts(), "it is unsaved work now");
            command(&mut harness, |app| {
                app.select_sound_track(0);
            });
            said(&mut harness);
            let patch = &lab(&mut harness).patch;
            if opens {
                assert_eq!(patch.name, "Mine");
            } else {
                assert_eq!(patch.oscillators[0].waveform, Waveform::Sample);
                assert_eq!(patch.gain == 0.123, edited);
            }
        }
    }
}

#[test]
fn a_clean_draft_left_and_returned_to_is_the_one_its_file_finds() {
    let (mut harness, files) = shown();
    let number = lab(&mut harness).number();
    let bytes = begin_loading(&mut harness, &files, A);
    for track in [1, 0] {
        command(&mut harness, |app| {
            app.select_sound_track(track);
        });
        said(&mut harness);
    }
    assert_eq!(lab(&mut harness).number(), number);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "Loaded hat into oscillator A. Save & assign to keep it."
    );
}

#[test]
fn a_draft_of_a_loaded_file_left_and_returned_to_is_not_read_again() {
    let (mut harness, files) = shown();
    begin_saving(&mut harness);
    place(&mut harness, &files, "Lead.json");
    written(&mut harness, &files, "Lead.json");
    let number = lab(&mut harness).number();
    let bytes = begin_loading(&mut harness, &files, A);
    for track in [1, 0] {
        command(&mut harness, |app| {
            app.select_sound_track(track);
        });
        said(&mut harness);
    }
    assert_eq!(lab(&mut harness).number(), number);
    read(&mut harness, &files, bytes);
    assert_eq!(
        said(&mut harness),
        "Loaded hat into oscillator A. Save & assign to keep it."
    );
}

#[test]
fn a_file_read_while_another_question_is_open_waits_for_its_answer() {
    let (mut harness, files) = shown();
    let bytes = begin_loading(&mut harness, &files, A);
    an_edit(lab(&mut harness));
    frame(&mut harness);
    let before = lab(&mut harness).patch.clone();
    command(&mut harness, StudioApp::new_patch_elsewhere);
    assert_eq!(asking(&harness), Some(Asking::LoseADraft));
    read(&mut harness, &files, bytes);
    assert_eq!(asking(&harness), Some(Asking::LoseADraft), "still that one");
    assert_eq!(lab(&mut harness).patch, before);
    answer(&mut harness, "No");
    let heard = said(&mut harness);
    assert!(
        heard.contains("Kept the unsaved patch.") && heard.contains("Loaded hat"),
        "{heard}"
    );
}

#[test]
fn new_and_open_ask_before_an_unsaved_patch_and_no_keeps_it() {
    type Begin = fn(&mut StudioApp);
    for begin in [
        StudioApp::new_patch_elsewhere as Begin,
        StudioApp::open_a_patch_elsewhere,
    ] {
        for reply in ["No", "Yes"] {
            let (mut harness, files) = shown();
            an_edit(lab(&mut harness));
            frame(&mut harness);
            let number = lab(&mut harness).number();
            command(&mut harness, begin);
            assert_eq!(asking(&harness), Some(Asking::LoseADraft));
            assert!(
                said(&mut harness).contains("Replace this patch and discard its unsaved changes?")
            );
            assert!(files.script().picks.is_empty(), "no chooser yet");
            answer(&mut harness, reply);
            let heard = said(&mut harness);
            if reply == "No" {
                assert!(heard.contains("Kept the unsaved patch."), "{heard}");
                assert_eq!(lab(&mut harness).number(), number);
                assert!(files.script().picks.is_empty());
            } else {
                assert!(lab(&mut harness).number() != number || files.script().picks.len() == 1);
            }
        }
    }
}

#[test]
fn a_letter_let_go_under_the_browsers_question_is_heard_to_come_up() {
    let (mut harness, _files) = shown();
    an_edit(lab(&mut harness));
    harness.run_holding(vec![plain(Key::A)]);
    assert!(!harness.app.keyboard.is_still(), "the letter sounds");
    command(&mut harness, StudioApp::new_patch_elsewhere);
    assert_eq!(asking(&harness), Some(Asking::LoseADraft));
    harness.run_holding(vec![release(Key::A)]);
    harness.run_holding(vec![]);
    assert_eq!(asking(&harness), Some(Asking::LoseADraft));
    assert!(harness.app.keyboard.is_still(), "it sounds on");
    // One struck under the question is the question's, and sounds neither then nor after it.
    harness.run_holding(vec![plain(Key::S)]);
    assert!(harness.app.keyboard.is_still(), "it was struck");
    answer(&mut harness, "No");
    harness.run_holding(vec![]);
    assert!(harness.app.keyboard.is_still(), "it was struck later");
    harness.run_holding(vec![release(Key::S)]);
    harness.run_holding(vec![plain(Key::S)]);
    assert!(!harness.app.keyboard.is_still(), "a new strike sounds");
}

#[test]
fn opening_a_project_asks_about_a_patch_kept_for_another_track() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    command(&mut harness, |app| {
        app.select_sound_track(1);
    });
    assert!(!lab(&mut harness).has_unsaved_changes());
    harness.app.dirty = false;
    command(&mut harness, StudioApp::open_project);
    let text = project_with(&[&[]]).to_json_pretty().unwrap();
    files.pick_text(1, "other.json", &text);
    frame(&mut harness);
    if files.read_held() {
        read(&mut harness, &files, text.into_bytes());
    }
    assert!(asking(&harness).is_some(), "it would be lost");
}

#[test]
fn a_draft_past_what_the_keyboards_worklet_holds_is_refused_with_its_figure() {
    let (mut harness, files) = shown();
    // As much as may be held, but for less than the file adds.
    let held_already = LIVE_SAMPLE_LIMIT_BYTES / size_of::<f32>() - 50;
    let half = held_already / 2;
    let mut long = kick();
    long.samples = vec![0.0; half].into();
    long.right_samples = Some(vec![0.25; half].into());
    let into = in_zones(&mut harness);
    lab(&mut harness).patch.oscillators[0].sample_zones[0].sample = long;
    frame(&mut harness);
    let bytes = begin_loading(&mut harness, &files, into);
    read(&mut harness, &files, bytes);
    let heard = said(&mut harness);
    assert_eq!(
        heard,
        "hat.wav was not used: with it this draft would hold 96.1 MiB of samples, and a draft \
         here holds 96 MiB at the most."
    );
    let zones = &lab(&mut harness).patch.oscillators[0].sample_zones;
    assert_eq!(zones[1].sample.name, "Kick");
}

#[test]
fn a_hundred_and_twenty_eight_zones_of_the_longest_sample_hold_it_once() {
    let mut patch = Patch::default();
    let mut long = kick();
    let frames = 30 * 192_000;
    long.sample_rate = 192_000;
    long.samples = vec![0.25; frames].into();
    patch.oscillators[0].waveform = Waveform::Sample;
    patch.oscillators[0].sample_zones = (0..128)
        .map(|key| SampleZone {
            sample: long.clone(),
            ..zone(key, key)
        })
        .collect();
    let mut draft = PatchLab::draft(patch, "long.json".into(), 0);
    let once = frames * size_of::<f32>();
    assert_eq!(draft.bytes_held(), once);
    draft.toggle_compare();
    assert_eq!(draft.bytes_held(), once, "while comparing");
    // The same sound loaded again, read into memory of its own, is the one held.
    let mut again = long;
    again.samples = vec![0.25; frames].into();
    let with = draft.with_sample(A, again.clone()).unwrap();
    assert_eq!(with.bytes, once);
    // One that differs only at its end is told apart by one look at it, not one for every zone.
    let mut other = vec![0.25; frames];
    other[frames - 1] = 0.5;
    again.samples = other.into();
    let began = std::time::Instant::now();
    let with = draft.with_sample(A, again).unwrap();
    assert!(
        began.elapsed() < std::time::Duration::from_secs(1),
        "it took {:?}",
        began.elapsed()
    );
    assert_eq!(with.bytes, 2 * once);
}

#[test]
fn a_saved_patch_is_what_reset_returns_to_and_the_loaded_file_of_its_track() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    place(&mut harness, &files, "Lead.json");
    let text = String::from_utf8(files.script().held.last().unwrap().1.clone()).unwrap();
    assert_eq!(Patch::from_json(&text).unwrap().gain, 0.123);
    said(&mut harness);
    written(&mut harness, &files, "Lead.json");
    assert_eq!(
        said(&mut harness),
        "Saved Lead.json and assigned it to Lead. The project names the sound and does not hold it: \
         load it again with the project next time."
    );
    assert!(!lab(&mut harness).has_unsaved_changes());
    let instrument = harness.app.project.instrument_for_track(0).unwrap();
    assert_eq!(
        evil_render::instrument_reference(&instrument.source).1,
        "Lead.json"
    );
    assert!(files.script().reads.is_empty(), "it is not read again");
    let number = lab(&mut harness).number();
    frame(&mut harness);
    assert_eq!(lab(&mut harness).number(), number);
}

#[test]
fn an_edit_made_while_a_save_is_written_stays_unsaved_and_reset_goes_to_what_was_written() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    lab(&mut harness).patch.gain = 0.5;
    place(&mut harness, &files, "Lead.json");
    said(&mut harness);
    written(&mut harness, &files, "Lead.json");
    let heard = said(&mut harness);
    assert!(
        heard.starts_with("Saved Lead.json and assigned it to Lead.")
            && heard.contains("The draft has changed since and is still unsaved."),
        "{heard}"
    );
    assert!(lab(&mut harness).has_unsaved_changes());
    assert_eq!(lab(&mut harness).patch.gain, 0.5);
    assert!(lab(&mut harness).reset());
    assert_eq!(lab(&mut harness).patch.gain, 0.123);
}

#[test]
fn a_duplicate_made_while_a_save_is_written_stays_a_duplicate_and_unsaved() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    place(&mut harness, &files, "Lead.json");
    click(&mut harness, "Patch");
    frame(&mut harness);
    click(&mut harness, "Duplicate");
    let named = lab(&mut harness).file_name.clone();
    assert!(named.ends_with("-copy.json"), "{named}");
    said(&mut harness);
    written(&mut harness, &files, "Lead.json");
    let heard = said(&mut harness);
    assert!(
        heard.starts_with("Saved Lead.json and assigned it to Lead.")
            && heard.contains("The draft has changed since and is still unsaved."),
        "{heard}"
    );
    let number = lab(&mut harness).number();
    for _ in 0..3 {
        frame(&mut harness);
        assert_eq!(lab(&mut harness).number(), number, "it stays in hand");
        assert_eq!(lab(&mut harness).file_name, named);
        assert!(lab(&mut harness).has_unsaved_changes());
    }
    assert_eq!(
        lab(&mut harness).baseline(),
        crate::speech::synth::Baseline::Duplicated
    );
    // A save of the duplicate is of the duplicate.
    begin_saving(&mut harness);
    place(&mut harness, &files, "Copy.json");
    written(&mut harness, &files, "Copy.json");
    said(&mut harness);
    assert_eq!(lab(&mut harness).file_name, "Copy.json");
    assert!(!lab(&mut harness).has_unsaved_changes());
}

#[test]
fn save_writes_the_edits_while_comparing_and_goes_on_comparing() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    click(&mut harness, "Compare");
    assert_ne!(lab(&mut harness).patch.gain, 0.123);
    click(&mut harness, "Save & assign…");
    frame(&mut harness);
    place(&mut harness, &files, "Lead.json");
    written(&mut harness, &files, "Lead.json");
    let text = String::from_utf8(files.script().held.last().unwrap().1.clone()).unwrap();
    assert_eq!(Patch::from_json(&text).unwrap().gain, 0.123);
    assert!(lab(&mut harness).is_comparing());
    assert_eq!(
        lab(&mut harness).patch.gain,
        0.123,
        "the one it is saved as"
    );
    click(&mut harness, "Compare");
    assert!(!lab(&mut harness).has_unsaved_changes());
}

#[test]
fn a_save_is_linked_to_the_track_it_was_begun_for_wherever_its_draft_is() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    command(&mut harness, |app| {
        app.select_sound_track(1);
    });
    place(&mut harness, &files, "Mine.json");
    said(&mut harness);
    written(&mut harness, &files, "Mine.json");
    let heard = said(&mut harness);
    assert!(
        heard.starts_with("Saved Mine.json and assigned it to Lead."),
        "{heard}"
    );
    let named = |harness: &Harness, track| {
        let instrument = harness.app.project.instrument_for_track(track).unwrap();
        evil_render::instrument_reference(&instrument.source)
            .1
            .to_owned()
    };
    assert_eq!(named(&harness, 0), "Mine.json");
    assert_eq!(named(&harness, 1), "bass");
    assert!(!harness.app.has_sound_drafts());
}

#[test]
fn a_save_whose_track_is_gone_or_plays_another_sound_links_nothing() {
    type Change = fn(&mut StudioApp);
    let changes: [(Change, &str); 2] = [
        (
            |app| {
                app.project.tracks.remove(0);
            },
            "Saved Mine.json, but its track is gone, so it was not assigned.",
        ),
        (
            |app| {
                app.project.instruments[0].source = InstrumentSource::Synth {
                    patch: "glass".into(),
                };
            },
            "Saved Mine.json, but its track has another sound now, so it was not assigned.",
        ),
    ];
    for (change, expected) in changes {
        let (mut harness, files) = shown();
        an_edit(lab(&mut harness));
        frame(&mut harness);
        begin_saving(&mut harness);
        place(&mut harness, &files, "Mine.json");
        command(&mut harness, change);
        said(&mut harness);
        written(&mut harness, &files, "Mine.json");
        let heard = said(&mut harness);
        assert!(heard.contains(expected), "{heard}");
        let names_it = harness.app.project.instruments.iter().any(|instrument| {
            evil_render::instrument_reference(&instrument.source).1 == "Mine.json"
        });
        assert!(!names_it);
    }
}

#[test]
fn a_save_whose_inspection_fails_is_saved_and_links_nothing() {
    let (mut harness, files) = shown();
    files.script().inspects_in_this_process = false;
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    place(&mut harness, &files, "Mine.json");
    written(&mut harness, &files, "Mine.json");
    said(&mut harness);
    let project = harness.app.project.clone();
    files.answer_inspection(Err("the worker stopped".to_owned()));
    let heard = said(&mut harness);
    assert!(
        heard.starts_with("Saved Mine.json") && heard.contains("the worker stopped"),
        "{heard}"
    );
    assert_eq!(harness.app.project, project);
    assert!(!lab(&mut harness).has_unsaved_changes(), "it is written");
}

#[test]
fn a_save_that_fails_or_is_not_kept_leaves_the_draft_unsaved() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    place(&mut harness, &files, "Mine.json");
    files.answer_save(SaveAnswer::Failed("the disk is full".to_owned()));
    let heard = said(&mut harness);
    assert!(heard.contains("the disk is full"), "{heard}");
    assert!(lab(&mut harness).has_unsaved_changes());
    assert!(harness.app.files.operation_ended());
}

#[test]
fn a_name_that_is_other_tracks_sound_is_asked_about_and_no_says_how_to_have_both() {
    for reply in ["No", "Yes"] {
        let (mut harness, files) = shown();
        an_edit(lab(&mut harness));
        frame(&mut harness);
        begin_saving(&mut harness);
        place(&mut harness, &files, "Mine.json");
        written(&mut harness, &files, "Mine.json");
        command(&mut harness, |app| {
            app.select_sound_track(1);
        });
        an_edit(lab(&mut harness));
        frame(&mut harness);
        said(&mut harness);
        let held = files.script().held.len();
        begin_saving(&mut harness);
        place(&mut harness, &files, "Mine.json");
        assert_eq!(asking(&harness), Some(Asking::ReplaceTheSoundOfOthers));
        let heard = said(&mut harness);
        assert!(
            heard.contains("Mine.json is also the sound of Lead."),
            "{heard}"
        );
        assert_eq!(files.script().held.len(), held, "nothing written yet");
        answer(&mut harness, reply);
        let heard = said(&mut harness);
        assert_eq!(files.script().held.len() > held, reply == "Yes", "{heard}");
        if reply == "No" {
            assert!(heard.contains("Duplicate"), "{heard}");
            assert!(lab(&mut harness).has_unsaved_changes());
        }
    }
}

#[test]
fn a_patch_this_page_could_not_open_again_is_refused_before_a_place_is_asked_for() {
    let (mut harness, files) = shown();
    // Four bytes of text for three of sound, and the limit is on the text.
    let mut long = kick();
    long.sample_rate = 192_000;
    let half = LIVE_PATCH_LIMIT_BYTES as usize / 32 * 3;
    long.samples = vec![0.0; half].into();
    long.right_samples = Some(vec![0.25; half].into());
    let oscillator = &mut lab(&mut harness).patch.oscillators[0];
    oscillator.waveform = Waveform::Sample;
    oscillator.sample = Some(long);
    frame(&mut harness);
    begin_saving(&mut harness);
    let heard = said(&mut harness);
    let most = LIVE_PATCH_LIMIT_BYTES / 1_048_576;
    assert!(
        heard.contains(&format!("it would take {most}."))
            && heard.contains(&format!(
                "the browser opens a patch of {most} MiB at the most"
            )),
        "{heard}"
    );
    assert!(files.script().saves.is_empty());
    assert!(lab(&mut harness).has_unsaved_changes());
}

#[test]
fn the_synth_and_the_projects_files_refuse_each_other_in_one_slot() {
    let (mut harness, files) = shown();
    begin_loading(&mut harness, &files, A);
    command(&mut harness, StudioApp::save_the_patch_elsewhere);
    assert!(said(&mut harness).contains("hat.wav"));
    assert!(files.script().saves.is_empty());
}

#[test]
fn a_loaded_patch_edited_and_then_replaced_or_forgotten_stays_in_hand() {
    let (mut harness, files) = shown();
    an_edit(lab(&mut harness));
    frame(&mut harness);
    begin_saving(&mut harness);
    place(&mut harness, &files, "Lead.json");
    written(&mut harness, &files, "Lead.json");
    lab(&mut harness).patch.gain = 0.5;
    frame(&mut harness);
    said(&mut harness);
    let number = lab(&mut harness).number();
    // The same name loaded again, as Load files does.
    let newer = bytes_of(&named("Newer"));
    command(&mut harness, StudioApp::load_sound_files);
    files.answer_pick(Picked::Several(vec![held(77, "Lead.json", &newer)]));
    let heard = said(&mut harness);
    assert!(
        heard.contains("The track keeps its unsaved patch"),
        "{heard}"
    );
    assert_eq!(lab(&mut harness).number(), number);
    assert_eq!(lab(&mut harness).patch.gain, 0.5);
    click(&mut harness, "Sustain");
    frame(&mut harness);
    assert!(
        harness.app.keyboard.sustain(),
        "its instrument is begun again"
    );
}

/// The browser's build over a song of one track, its renders answered by the test.
fn resampling() -> (Harness, ScriptedWorkers) {
    let mut harness = browser(project_with(&[
        &[note_at(60, 0, 480)],
        &[note_at(48, 0, 480)],
    ]));
    let workers = ScriptedWorkers::default();
    harness.app.render_elsewhere = Box::new(workers.clone());
    harness.app.project.tracks[0].name = "Lead".into();
    let second = harness
        .app
        .project
        .add_instrument(Instrument::synth("Second", "bass"))
        .unwrap();
    harness.app.project.tracks[1].instrument = second;
    harness.app.transport.end_tick = 1_920;
    harness.app.transport.repeat = true;
    harness.app.select_view(View::Synth);
    said(&mut harness);
    (harness, workers)
}

fn ask_for_the_section(harness: &mut Harness) {
    command(harness, |app| {
        let mut lab = app.patch_lab.take().unwrap();
        app.resample_section(&mut lab);
        app.patch_lab = Some(lab);
    });
}

fn section(level: f32) -> StereoSound {
    StereoSound {
        left: vec![level; 48_000],
        right: vec![level / 2.0; 48_000],
        sample_rate: 48_000,
    }
}

const RESAMPLED: &str = "Resampled 1 second into oscillator A. Save & assign to keep it.";

fn holds_the_section(patch: &Patch, level: f32) -> bool {
    patch.oscillators[0]
        .sample
        .as_ref()
        .is_some_and(|sample| sample.name == "Project section" && sample.samples[0] == level)
}

#[test]
fn a_section_held_by_the_page_is_taken_from_it_and_put_in_the_draft() {
    let (mut harness, workers) = resampling();
    ask_for_the_section(&mut harness);
    workers.answer_with(5, section(0.5));
    assert_eq!(
        said(&mut harness),
        format!("Resampling the section. {RESAMPLED}")
    );
    assert_eq!(workers.taken(), [5]);
    let sample = lab(&mut harness).patch.oscillators[0]
        .sample
        .clone()
        .unwrap();
    assert_eq!(*sample.samples, section(0.5).left);
    assert_eq!(**sample.right_samples.as_ref().unwrap(), section(0.5).right);
}

#[test]
fn a_section_that_ends_under_another_question_is_taken_at_once_and_used_after_its_answer() {
    let (mut harness, workers) = resampling();
    ask_for_the_section(&mut harness);
    an_edit(lab(&mut harness));
    frame(&mut harness);
    command(&mut harness, StudioApp::new_patch_elsewhere);
    workers.answer_with(5, section(0.5));
    said(&mut harness);
    assert_eq!(
        workers.taken(),
        [5],
        "nothing played meanwhile takes it away"
    );
    assert_eq!(asking(&harness), Some(Asking::LoseADraft));
    assert!(!holds_the_section(&lab(&mut harness).patch, 0.5));
    answer(&mut harness, "No");
    assert!(said(&mut harness).contains(RESAMPLED));
    assert!(holds_the_section(&lab(&mut harness).patch, 0.5));

    // The same, but its draft is gone by the answer.
    let (mut harness, workers) = resampling();
    ask_for_the_section(&mut harness);
    an_edit(lab(&mut harness));
    frame(&mut harness);
    command(&mut harness, StudioApp::new_patch_elsewhere);
    workers.answer_with(5, section(0.5));
    said(&mut harness);
    answer(&mut harness, "Yes");
    assert!(said(&mut harness).contains("resampled for a draft that is gone"));
    assert!(harness.app.resampled.is_none(), "its copy is dropped");
}

#[test]
fn a_section_for_a_changed_oscillator_asks_by_the_applications_own_question() {
    for reply in ["No", "Yes"] {
        let (mut harness, workers) = resampling();
        ask_for_the_section(&mut harness);
        let mut lab_now = kick();
        lab_now.name = "Mine".into();
        let oscillator = &mut lab(&mut harness).patch.oscillators[0];
        oscillator.waveform = Waveform::Sample;
        oscillator.sample = Some(lab_now);
        frame(&mut harness);
        workers.answer_with(5, section(0.5));
        frame(&mut harness);
        assert_eq!(asking(&harness), Some(Asking::ReplaceOscillatorA));
        assert!(
            said(&mut harness)
                .contains("Oscillator A changed while the section rendered. Replace its sample?")
        );
        answer(&mut harness, reply);
        let heard = said(&mut harness);
        assert_eq!(
            holds_the_section(&lab(&mut harness).patch, 0.5),
            reply == "Yes"
        );
        assert!(
            heard.contains(if reply == "Yes" {
                RESAMPLED
            } else {
                "Kept oscillator A as it is. The section was not used."
            }),
            "{heard}"
        );
        assert!(harness.app.resampled.is_none(), "its copy is dropped");
    }
}

#[test]
fn a_section_asked_for_while_the_last_one_waits_takes_its_place_and_says_so() {
    let (mut harness, workers) = resampling();
    ask_for_the_section(&mut harness);
    an_edit(lab(&mut harness));
    frame(&mut harness);
    command(&mut harness, StudioApp::new_patch_elsewhere);
    workers.answer_with(5, section(0.5));
    said(&mut harness);
    assert!(harness.app.resampled.is_some(), "it waits for the answer");
    harness.app.question = None;
    ask_for_the_section(&mut harness);
    assert!(
        said(&mut harness)
            .contains("The section resampled before was not used: another is asked for now.")
    );
    assert!(harness.app.resampled.is_none());
    assert_eq!(workers.count(), 2);
}

#[test]
fn a_section_too_long_or_too_much_is_refused_with_nothing_begun() {
    let (mut harness, workers) = resampling();
    harness.app.transport.end_tick = 4_800_000;
    ask_for_the_section(&mut harness);
    assert!(said(&mut harness).contains("A sample holds 30."));
    assert_eq!(workers.count(), 0);

    // Short, and of more parts than the page lays out.
    let (mut harness, workers) = resampling();
    let notes: Vec<_> = (0..60_000).map(|_| note_at(60, 0, 1)).collect();
    harness.app.project.tracks = vec![harness.app.project.tracks[0].clone(); 60];
    for track in &mut harness.app.project.tracks {
        track.notes.clone_from(&notes);
    }
    harness.app.transport.end_tick = 1_920;
    let before = workers.count();
    ask_for_the_section(&mut harness);
    let heard = said(&mut harness);
    assert!(heard.contains(crate::speech::TOO_MUCH_TO_RENDER), "{heard}");
    assert_eq!(workers.count(), before);
}

#[test]
fn a_section_past_what_the_draft_may_hold_is_not_used() {
    let (mut harness, workers) = resampling();
    let half = (LIVE_SAMPLE_LIMIT_BYTES / size_of::<f32>() - 50) / 2;
    let mut long = kick();
    long.samples = vec![0.0; half].into();
    long.right_samples = Some(vec![0.25; half].into());
    let mut patch = Patch::default();
    patch.oscillators[0].waveform = Waveform::Sample;
    patch.oscillators[0].sample = Some(long);
    // Held by the patch Reset returns to, though oscillator A is replaced.
    harness.app.patch_lab = Some(PatchLab::draft(patch, "long.json".into(), 0));
    frame(&mut harness);
    ask_for_the_section(&mut harness);
    workers.answer_with(5, section(0.5));
    let heard = said(&mut harness);
    assert!(
        heard.contains("The section was not used: with it this draft would hold"),
        "{heard}"
    );
    assert!(!holds_the_section(&lab(&mut harness).patch, 0.5));
}

#[test]
fn the_browsers_section_is_the_desktops_sample_for_sample() {
    let sections = [true, false].map(|in_the_browser| {
        let project = project_with(&[&[note_at(60, 0, 480), note_at(64, 960, 480)]]);
        let mut harness = if in_the_browser {
            let mut harness = browser(project);
            harness.app.render_elsewhere = Box::new(WorkerInThisProcess);
            harness
        } else {
            Harness::new(project)
        };
        harness.app.transport.end_tick = 1_920;
        harness.app.transport.repeat = true;
        harness.app.select_view(View::Synth);
        frame(&mut harness);
        ask_for_the_section(&mut harness);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while harness.app.render_job.is_some() {
            assert!(std::time::Instant::now() < deadline, "it never ends");
            frame(&mut harness);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        lab(&mut harness).patch.oscillators[0]
            .sample
            .clone()
            .unwrap()
    });
    let [browsers, desktops] = &sections;
    assert!(browsers.samples.iter().any(|sample| *sample != 0.0));
    assert!(browsers == desktops);
}

#[test]
fn a_read_that_never_answers_ends_and_its_file_is_let_go() {
    let (mut harness, files) = shown();
    begin_loading(&mut harness, &files, A);
    harness.app.files.deadline = std::time::Duration::ZERO;
    frame(&mut harness);
    assert!(harness.app.files.operation_ended());
    assert_eq!(files.script().let_go.len(), 1);
}
