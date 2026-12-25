//! The requests that change the song. Each is made on a copy, checked whole, and put in place
//! as one undo step, so a request either happens entirely or not at all and Ctrl+Z takes it back.

use std::collections::BTreeSet;

use evil_project::{Instrument, Note, Project, Track};
use serde::Deserialize;
use serde_json::{Value, json};

use super::commands::{Answered, invalid};
use crate::app::StudioApp;

const OPERATIONS_PER_EDIT: usize = 2_000;
/// How far from the start a note this edit places may end, in quarter notes: over two hours at
/// 120 beats a minute. Nothing after this bounds how long a render is, so a tick count mistaken
/// for another unit would ask a whole-song render or export for days of audio.
const QUARTER_NOTES_AN_EDIT_REACHES: u64 = 16_384;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NoteEdits {
    revision: String,
    track: Option<usize>,
    pattern: Option<usize>,
    #[serde(default)]
    remove: Vec<usize>,
    #[serde(default)]
    change: Vec<NoteChange>,
    #[serde(default)]
    add: Vec<NewNote>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteChange {
    position: usize,
    pitch: Option<u8>,
    velocity: Option<u8>,
    start_tick: Option<u64>,
    duration_ticks: Option<u64>,
}

/// Every field asked for, unlike the project's own note, which fills in what a file leaves out.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NewNote {
    pitch: u8,
    velocity: u8,
    start_tick: u64,
    duration_ticks: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewTrack {
    revision: String,
    name: String,
    kind: TrackKind,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TrackKind {
    Synth,
    Drums,
}

impl NoteEdits {
    /// Positions name the notes as they were before the edit, whatever else it removes.
    fn apply(&self, notes: &mut Vec<Note>, ticks_per_quarter: u16) -> Result<(), String> {
        let last_tick = u64::from(ticks_per_quarter) * QUARTER_NOTES_AN_EDIT_REACHES;
        let within_reach = |start_tick: u64, duration_ticks: u64| {
            let ends_in_reach = start_tick
                .checked_add(duration_ticks)
                .is_some_and(|end_tick| end_tick <= last_tick);
            if ends_in_reach {
                return Ok(());
            }
            Err(format!(
                "A note this edit places must end by tick {last_tick}, \
                 {QUARTER_NOTES_AN_EDIT_REACHES} quarter notes from the start; the one at tick \
                 {start_tick} lasting {duration_ticks} ticks does not."
            ))
        };
        let operations = self.operations();
        if operations == 0 {
            return Err("Name at least one note to remove, change or add.".to_owned());
        }
        if operations > OPERATIONS_PER_EDIT {
            return Err(format!(
                "One edit removes, changes and adds at most {OPERATIONS_PER_EDIT} notes; this \
                 one names {operations}. Send the rest in another edit."
            ));
        }
        let mut named = BTreeSet::new();
        let changed = self.change.iter().map(|change| change.position);
        for position in self.remove.iter().copied().chain(changed) {
            if position >= notes.len() {
                return Err(format!("There is no note at position {position}."));
            }
            if !named.insert(position) {
                return Err(format!("Position {position} is named more than once."));
            }
        }
        for change in &self.change {
            let note = &mut notes[change.position];
            note.pitch = change.pitch.unwrap_or(note.pitch);
            note.velocity = change.velocity.unwrap_or(note.velocity);
            note.start_tick = change.start_tick.unwrap_or(note.start_tick);
            note.duration_ticks = change.duration_ticks.unwrap_or(note.duration_ticks);
            // A note already past the reach, in a song read from a file, can still be given
            // another pitch or velocity.
            if change.start_tick.is_some() || change.duration_ticks.is_some() {
                within_reach(note.start_tick, note.duration_ticks)?;
            }
            let asks_nothing = change.pitch.is_none()
                && change.velocity.is_none()
                && change.start_tick.is_none()
                && change.duration_ticks.is_none();
            if asks_nothing {
                return Err(format!(
                    "The change to position {} names nothing to change.",
                    change.position
                ));
            }
        }
        let removed: BTreeSet<usize> = self.remove.iter().copied().collect();
        let mut position = 0;
        notes.retain(|_| {
            let kept = !removed.contains(&position);
            position += 1;
            kept
        });
        for note in &self.add {
            within_reach(note.start_tick, note.duration_ticks)?;
        }
        notes.extend(self.add.iter().map(|note| Note {
            pitch: note.pitch,
            velocity: note.velocity,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
        }));
        Ok(())
    }

    fn operations(&self) -> usize {
        self.remove.len() + self.change.len() + self.add.len()
    }
}

fn counted_notes(count: usize) -> String {
    if count == 1 {
        "1 note".to_owned()
    } else {
        format!("{count} notes")
    }
}

impl StudioApp {
    /// Makes `change` on a copy of the song and puts the copy in place as one undo step, or
    /// refuses and leaves the song exactly as it was. `change` gives the sentence to say and
    /// what the answer adds.
    fn edit(
        &mut self,
        revision: &str,
        change: impl FnOnce(&mut Project) -> Result<(String, Value), String>,
    ) -> Answered {
        if self.chat.revisions.current(&self.project, self.document) != revision {
            return Err((
                "stale",
                "The song has changed since that revision was read, so nothing was changed. \
                 Read it again, then edit."
                    .to_owned(),
            ));
        }
        let mut edited = self.project.clone();
        let (sentence, mut answer) = change(&mut edited).map_err(invalid)?;
        // The whole song, since a song that fails this cannot be saved: a note past the end of
        // its pattern is one the note's own check does not see.
        edited.validate().map_err(invalid)?;
        if edited == self.project {
            return Ok(json!({"outcome": "unchanged"}));
        }
        // A song that plays now still plays after. One that already does not is left editable,
        // since an edit is how it is brought back.
        if self.project.check_playback_expansion().is_ok()
            && edited.check_playback_expansion().is_err()
        {
            return Err(invalid(
                "That edit would repeat more notes across the song's parts than MIDI Evil can \
                 play, so nothing was changed. Add fewer notes to the pattern, or shorten the \
                 parts that repeat it.",
            ));
        }
        let before = self.editor_snapshot();
        self.project = edited;
        self.history.record(before.project, before.selection, None);
        self.dirty = true;
        self.keep_view_with_sound_kind();
        self.sync_sound_drafts();
        // On the status line and to a screen reader, so no edit is silent.
        self.report(sentence);
        answer["outcome"] = json!("changed");
        // A song already playing keeps the sound it was rendered with.
        answer["playback_running"] = json!(self.playback_is_running_or_coming());
        Ok(answer)
    }

    pub(super) fn edit_notes(&mut self, edits: NoteEdits) -> Answered {
        let revision = edits.revision.clone();
        self.edit(&revision, |project| {
            let operations = counted_notes(edits.operations());
            let ticks_per_quarter = project.ticks_per_quarter;
            let (notes, sentence, parts_playing_it) = match (edits.track, edits.pattern) {
                (Some(index), None) => {
                    let track = project
                        .tracks
                        .get_mut(index)
                        .ok_or_else(|| format!("There is no track {index}."))?;
                    let sentence = format!("Assistant edited {operations} on {}.", track.name);
                    (&mut track.notes, sentence, None)
                }
                (None, Some(index)) => {
                    let parts = crate::arranger::cursor::parts_sharing(project, index);
                    let pattern = project
                        .patterns
                        .get_mut(index)
                        .ok_or_else(|| format!("There is no pattern {index}."))?;
                    let sentence =
                        format!("Assistant edited {operations} in pattern {}.", pattern.name);
                    (&mut pattern.notes, sentence, Some(parts))
                }
                _ => return Err("Name exactly one of track or pattern.".to_owned()),
            };
            edits.apply(notes, ticks_per_quarter)?;
            let mut answer = json!({"note_count": notes.len()});
            if let Some(parts) = parts_playing_it {
                answer["parts_playing_it"] = json!(parts);
            }
            Ok((sentence, answer))
        })
    }

    /// A track with the sound its button gives it. The selection stays where the person has it.
    pub(super) fn add_track_as_asked(&mut self, new: NewTrack) -> Answered {
        self.edit(&new.revision, |project| {
            let (instrument, kind) = match new.kind {
                TrackKind::Synth => (Instrument::synth(&new.name, "lead"), "synth"),
                TrackKind::Drums => (Instrument::drum_kit(&new.name, "maxwell"), "drum"),
            };
            let instrument = project
                .add_instrument(instrument)
                .map_err(|error| error.to_string())?;
            let track = project
                .add_track(Track {
                    name: new.name.clone(),
                    instrument,
                    ..Track::default()
                })
                .map_err(|error| error.to_string())?;
            let sentence = format!("Assistant added {}, a {kind} track.", new.name);
            Ok((sentence, json!({"track": track})))
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::question::Asking;
    use crate::app::test_harness::*;
    use eframe::egui::Key;
    use evil_project::{InstrumentSource, Note, Part, Pattern, Project};
    use serde_json::{Value, json};

    fn ask(harness: &mut Harness, request: Value) -> Value {
        let answer = harness
            .app
            .answer(&request.to_string())
            .unwrap_or_else(|| panic!("{request} was left waiting"));
        serde_json::from_str(&answer).unwrap()
    }

    fn revision(harness: &mut Harness) -> Value {
        ask(harness, json!({"command": "song"}))["revision"].clone()
    }

    /// Three notes on the first track, none on the second, and one pattern a part plays twice.
    fn song() -> Harness {
        let mut project = project_with(&[
            &[
                note_at(60, 0, 480),
                note_at(62, 480, 480),
                note_at(64, 960, 480),
            ],
            &[],
        ]);
        let pattern = project
            .add_pattern(Pattern {
                name: "Verse".to_owned(),
                length_ticks: 1_920,
                notes: vec![note_at(48, 0, 480)],
                ..Pattern::default()
            })
            .unwrap();
        let part = Part {
            pattern,
            start_tick: 3_840,
            length_ticks: 3_840,
        };
        project.add_part(1, part).unwrap();
        Harness::new(project)
    }

    fn nothing_changed(harness: &Harness, before: &Project) {
        assert!(harness.app.project == *before);
        assert!(!harness.app.history.can_undo());
        assert!(!harness.app.dirty);
    }

    #[test]
    fn an_edit_removes_changes_and_adds_by_the_positions_it_was_read_with() {
        let mut harness = song();
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": read, "track": 0,
                "remove": [0],
                "change": [{"position": 2, "pitch": 65, "start_tick": 1000}],
                "add": [{"pitch": 72, "velocity": 90, "start_tick": 1920, "duration_ticks": 240}],
            }),
        );
        assert_eq!(answer["ok"], true, "{answer}");
        assert_eq!(answer["outcome"], "changed");
        assert_eq!(answer["note_count"], 3);
        assert_eq!(answer["playback_running"], false);
        assert_ne!(answer["revision"], read);
        let added = Note {
            pitch: 72,
            velocity: 90,
            start_tick: 1_920,
            duration_ticks: 240,
        };
        assert_eq!(
            harness.notes(0),
            [note_at(62, 480, 480), note_at(65, 1_000, 480), added]
        );
        assert_eq!(harness.app.status, "Assistant edited 3 notes on Track 1.");
        assert!(harness.app.dirty);
    }

    #[test]
    fn a_patterns_edit_says_how_many_parts_play_it_and_keeps_notes_inside_it() {
        let mut harness = song();
        let read = revision(&mut harness);
        let before = harness.app.project.clone();
        let outside = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": read, "pattern": 0,
                "add": [{"pitch": 50, "velocity": 100, "start_tick": 5000, "duration_ticks": 240}],
            }),
        );
        assert_eq!(outside["error"], "invalid", "{outside}");
        nothing_changed(&harness, &before);

        let inside = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": read, "pattern": 0,
                "add": [{"pitch": 50, "velocity": 100, "start_tick": 480, "duration_ticks": 240}],
            }),
        );
        assert_eq!(inside["outcome"], "changed", "{inside}");
        assert_eq!(inside["parts_playing_it"], 1);
        assert_eq!(inside["note_count"], 2);
        assert_eq!(
            harness.app.status,
            "Assistant edited 1 note in pattern Verse."
        );
    }

    #[test]
    fn one_edit_is_one_undo_step_that_restores_the_song_and_its_selection() {
        let mut harness = song();
        harness.focus_roll();
        harness.key(plain(Key::ArrowRight));
        let project = harness.app.project.clone();
        let selection = harness.app.editor_selection();
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({"command": "edit_notes", "revision": read, "track": 0, "remove": [0, 1, 2]}),
        );
        assert_eq!(answer["outcome"], "changed", "{answer}");
        assert!(harness.notes(0).is_empty());
        harness.run(vec![]);

        harness.app.undo();
        assert!(harness.app.project == project);
        assert!(harness.app.editor_selection() == selection);
        assert!(!harness.app.history.can_undo(), "it was one step");
    }

    #[test]
    fn the_rolls_selection_follows_its_note_through_an_edit_that_moves_it() {
        let mut harness = song();
        harness.focus_roll();
        harness.key(plain(Key::ArrowRight));
        harness.key(plain(Key::ArrowRight));
        let selected_before = harness.app.editor_selection();
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({"command": "edit_notes", "revision": read, "track": 0, "remove": [0]}),
        );
        assert_eq!(answer["outcome"], "changed", "{answer}");
        // The frame after the edit, then the person's key: it lands on the note they had.
        harness.run(vec![]);
        assert!(
            harness.app.editor_selection() != selected_before,
            "found again, one earlier"
        );
        harness.key(plain(Key::Delete));
        assert_eq!(
            harness.notes(0),
            [note_at(64, 960, 480)],
            "62 was selected, and 62 went"
        );
    }

    #[test]
    fn a_persons_edit_makes_the_revision_stale_and_stays_its_own_undo_step() {
        let mut harness = song();
        let original = harness.app.project.clone();
        let read = revision(&mut harness);
        harness.focus_roll();
        harness.key(plain(Key::ArrowRight));
        harness.key(plain(Key::Delete));
        assert_eq!(harness.notes(0).len(), 2, "the person removed a note");
        let theirs = harness.app.project.clone();

        let add = |revision: &Value| {
            json!({
                "command": "edit_notes", "revision": revision, "track": 1,
                "add": [{"pitch": 36, "velocity": 100, "start_tick": 0, "duration_ticks": 120}],
            })
        };
        let stale = ask(&mut harness, add(&read));
        assert_eq!(stale["error"], "stale", "{stale}");
        assert!(harness.app.project == theirs);

        let read_again = revision(&mut harness);
        assert_ne!(read_again, read);
        assert_eq!(ask(&mut harness, add(&read_again))["outcome"], "changed");
        // Sent twice by mistake: the first one moved the revision.
        assert_eq!(ask(&mut harness, add(&read_again))["error"], "stale");
        assert_eq!(harness.notes(1).len(), 1);

        harness.app.undo();
        assert!(harness.app.project == theirs, "the person's edit is kept");
        harness.app.undo();
        assert!(harness.app.project == original);
    }

    #[test]
    fn an_edit_that_cannot_be_made_whole_changes_nothing() {
        let mut harness = song();
        let before = harness.app.project.clone();
        let read = revision(&mut harness);
        let good = json!({"pitch": 72, "velocity": 90, "start_tick": 0, "duration_ticks": 240});
        let too_many: Vec<Value> = (0..=super::OPERATIONS_PER_EDIT)
            .map(|_| good.clone())
            .collect();
        let last_tick = u64::from(before.ticks_per_quarter) * super::QUARTER_NOTES_AN_EDIT_REACHES;
        let refused = [
            json!({"track": 0, "add": [{"pitch": 72, "velocity": 90, "start_tick": last_tick,
                "duration_ticks": 1}]}),
            json!({"track": 0, "add": [{"pitch": 72, "velocity": 90, "start_tick": 0,
                "duration_ticks": u64::MAX}]}),
            json!({"track": 0, "change": [{"position": 0, "duration_ticks": last_tick + 1}]}),
            json!({"track": 0, "change": [{"position": 1, "start_tick": last_tick}]}),
            json!({"track": 0, "remove": [3], "add": [good]}),
            json!({"track": 0, "remove": [1], "change": [{"position": 1, "pitch": 61}]}),
            json!({"track": 0, "remove": [1, 1]}),
            json!({"track": 0, "add": [good], "change": [{"position": 1}]}),
            json!({"track": 0, "change": [{"position": 0, "pitch": 200}]}),
            json!({"track": 0, "change": [{"position": 0, "velocity": 0}]}),
            json!({"track": 0, "change": [{"position": 0, "duration_ticks": 0}]}),
            json!({"track": 0, "add": [{"pitch": 72, "velocity": 90, "start_tick": 0}]}),
            json!({"track": 0, "add": [{"pitch": 72, "velocity": 90, "start_tick": 0,
                "duration_ticks": 240, "channel": 9}]}),
            json!({"track": 0, "add": too_many}),
            json!({"track": 0}),
            json!({"track": 0, "pattern": 0, "remove": [0]}),
            json!({"remove": [0]}),
            json!({"track": 7, "remove": [0]}),
            json!({"pattern": 7, "remove": [0]}),
        ];
        for mut request in refused {
            request["command"] = json!("edit_notes");
            request["revision"] = read.clone();
            let answer = ask(&mut harness, request.clone());
            assert_eq!(answer["error"], "invalid", "{request} -> {answer}");
            nothing_changed(&harness, &before);
        }
        let unrevised = ask(
            &mut harness,
            json!({"command": "edit_notes", "track": 0, "remove": [0]}),
        );
        assert_eq!(unrevised["error"], "invalid", "an edit names what it read");
        nothing_changed(&harness, &before);
        assert_eq!(revision(&mut harness), read);
    }

    #[test]
    fn a_note_may_end_at_the_last_tick_in_reach_and_one_already_past_it_keeps_its_place() {
        let mut harness = song();
        let last_tick =
            u64::from(harness.app.project.ticks_per_quarter) * super::QUARTER_NOTES_AN_EDIT_REACHES;
        harness.app.project.tracks[1].notes = vec![note_at(60, last_tick, 480)];
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": read, "track": 1,
                "change": [{"position": 0, "pitch": 62}],
                "add": [{"pitch": 72, "velocity": 90, "start_tick": last_tick - 1,
                    "duration_ticks": 1}],
            }),
        );
        assert_eq!(answer["outcome"], "changed", "{answer}");
        assert_eq!(harness.notes(1)[0], note_at(62, last_tick, 480));
        assert_eq!(harness.notes(1)[1].start_tick, last_tick - 1);
    }

    /// A pattern of a thousand notes that one part repeats five thousand times: exactly as many
    /// events as a song may expand to.
    fn song_at_the_most_it_can_play() -> Harness {
        let mut project = project_with(&[&[]]);
        let pattern = project
            .add_pattern(Pattern {
                name: "Dense".to_owned(),
                length_ticks: 10,
                notes: (0..1_000).map(|_| note_at(60, 0, 1)).collect(),
                ..Pattern::default()
            })
            .unwrap();
        let part = Part {
            pattern,
            start_tick: 0,
            length_ticks: 50_000,
        };
        project.add_part(0, part).unwrap();
        Harness::new(project)
    }

    #[test]
    fn an_edit_that_would_leave_the_song_unable_to_play_is_refused() {
        let mut harness = song_at_the_most_it_can_play();
        assert!(harness.app.project.to_performance().is_ok());
        let before = harness.app.project.clone();
        let read = revision(&mut harness);
        let one_more = |revision: &Value| {
            json!({
                "command": "edit_notes", "revision": revision, "pattern": 0,
                "add": [{"pitch": 64, "velocity": 100, "start_tick": 0, "duration_ticks": 1}],
            })
        };
        let refused = ask(&mut harness, one_more(&read));
        assert_eq!(refused["error"], "invalid", "{refused}");
        assert!(refused["message"].as_str().unwrap().contains("can play"));
        nothing_changed(&harness, &before);

        let swapped = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": read, "pattern": 0, "remove": [0],
                "add": [{"pitch": 64, "velocity": 100, "start_tick": 0, "duration_ticks": 1}],
            }),
        );
        assert_eq!(swapped["outcome"], "changed", "as many notes as before");
        assert!(harness.app.project.to_performance().is_ok());
    }

    #[test]
    fn a_song_that_already_cannot_play_can_still_be_edited_back() {
        let mut harness = song_at_the_most_it_can_play();
        harness.app.project.patterns[0]
            .notes
            .push(note_at(64, 0, 1));
        assert!(harness.app.project.to_performance().is_err());
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({"command": "edit_notes", "revision": read, "pattern": 0, "remove": [0]}),
        );
        assert_eq!(answer["outcome"], "changed", "{answer}");
        assert!(harness.app.project.to_performance().is_ok());
    }

    #[test]
    fn an_edit_says_playback_is_running_only_when_the_song_is_what_plays() {
        let mut harness = song();
        let _output = harness.play_on_a_scripted_output();
        let add = |revision: &Value, pitch: u8| {
            json!({
                "command": "edit_notes", "revision": revision, "track": 1,
                "add": [{"pitch": pitch, "velocity": 100, "start_tick": 0, "duration_ticks": 120}],
            })
        };
        assert_eq!(
            ask(&mut harness, json!({"command": "play"}))["outcome"],
            "rendering"
        );
        let read = revision(&mut harness);
        let during_playback = ask(&mut harness, add(&read, 36));
        assert_eq!(
            during_playback["playback_running"], true,
            "{during_playback}"
        );
        ask(&mut harness, json!({"command": "stop"}));
        harness.app.cancel_active_render();

        harness
            .app
            .start_render(crate::app::PendingRender::Resample {
                into: Box::new(crate::app::ResampleFor::draft(
                    &mut crate::patch_lab::PatchLab::new_preset(0),
                )),
                start_tick: 0,
                end_tick: None,
            });
        assert!(harness.app.render_job.is_some(), "a resample renders");
        let read = revision(&mut harness);
        let during_resample = ask(&mut harness, add(&read, 38));
        assert_eq!(during_resample["outcome"], "changed", "{during_resample}");
        assert_eq!(during_resample["playback_running"], false);
        harness.app.cancel_active_render();
    }

    #[test]
    fn the_largest_edit_crosses_the_socket_and_is_made_whole() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("control.sock");
        let mut harness = song();
        harness.app.chat.control =
            crate::app::harness::control::Control::start_at(path.clone(), || {}).unwrap();
        let read = revision(&mut harness);
        let last_tick =
            u64::from(harness.app.project.ticks_per_quarter) * super::QUARTER_NOTES_AN_EDIT_REACHES;
        let longest = json!({
            "pitch": 127, "velocity": 127, "start_tick": last_tick - 1, "duration_ticks": 1,
        });
        let request = json!({
            "command": "edit_notes", "revision": read, "track": 0,
            "add": vec![longest; super::OPERATIONS_PER_EDIT],
        });
        let client = std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            let mut stream = std::os::unix::net::UnixStream::connect(path).unwrap();
            stream.write_all(format!("{request}\n").as_bytes()).unwrap();
            let mut line = String::new();
            std::io::BufReader::new(stream)
                .read_line(&mut line)
                .unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        });
        while !client.is_finished() {
            harness.app.serve_control();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let answer = client.join().unwrap();
        assert_eq!(answer["outcome"], "changed", "{answer}");
        assert_eq!(answer["note_count"], 3 + super::OPERATIONS_PER_EDIT);
    }

    #[test]
    fn an_edit_that_changes_nothing_is_not_an_undo_step() {
        let mut harness = song();
        let before = harness.app.project.clone();
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": read, "track": 0,
                "change": [{"position": 0, "pitch": 60}],
            }),
        );
        assert_eq!(answer["outcome"], "unchanged", "{answer}");
        assert_eq!(answer["revision"], read);
        nothing_changed(&harness, &before);
        assert_ne!(harness.app.status, "Assistant edited 1 note on Track 1.");
    }

    #[test]
    fn a_track_is_added_with_its_buttons_sound_and_the_selection_stays() {
        let mut harness = song();
        let selected = harness.app.roll.selected_track;
        let read = revision(&mut harness);
        let synth = ask(
            &mut harness,
            json!({"command": "add_track", "revision": read, "name": "Bass", "kind": "synth"}),
        );
        assert_eq!(synth["outcome"], "changed", "{synth}");
        assert_eq!(synth["track"], 2);
        assert_eq!(harness.app.status, "Assistant added Bass, a synth track.");
        let drums = ask(
            &mut harness,
            json!({
                "command": "add_track", "revision": synth["revision"],
                "name": "Kit", "kind": "drums",
            }),
        );
        assert_eq!(drums["track"], 3, "{drums}");
        let project = &harness.app.project;
        let source = |track: usize| &project.instrument_for_track(track).unwrap().source;
        assert!(matches!(source(2), InstrumentSource::Synth { patch, .. } if patch == "lead"));
        assert!(matches!(source(3), InstrumentSource::DrumKit { kit, .. } if kit == "maxwell"));
        assert_eq!(project.tracks[3].name, "Kit");
        assert_eq!(harness.app.roll.selected_track, selected);

        harness.app.undo();
        assert_eq!(
            harness.app.project.tracks.len(),
            3,
            "one step for each track"
        );

        let before = harness.app.project.clone();
        let read = revision(&mut harness);
        for request in [
            json!({"command": "add_track", "revision": read, "name": "  ", "kind": "synth"}),
            json!({"command": "add_track", "revision": read, "name": "Pad", "kind": "sampler"}),
            json!({"command": "add_track", "revision": read, "name": "Pad"}),
        ] {
            assert_eq!(
                ask(&mut harness, request.clone())["error"],
                "invalid",
                "{request}"
            );
            assert!(harness.app.project == before);
        }
        let stale = ask(
            &mut harness,
            json!({"command": "add_track", "revision": "x-1", "name": "Pad", "kind": "synth"}),
        );
        assert_eq!(stale["error"], "stale");
        assert!(harness.app.project == before);
    }

    #[test]
    fn a_song_with_no_tracks_can_be_given_its_first() {
        let mut harness = Harness::new(Project::new("Empty"));
        assert!(harness.app.project.tracks.is_empty());
        let read = revision(&mut harness);
        let answer = ask(
            &mut harness,
            json!({"command": "add_track", "revision": read, "name": "Lead", "kind": "synth"}),
        );
        assert_eq!(answer["track"], 0, "{answer}");
        let written = ask(
            &mut harness,
            json!({
                "command": "edit_notes", "revision": answer["revision"], "track": 0,
                "add": [{"pitch": 60, "velocity": 100, "start_tick": 0, "duration_ticks": 480}],
            }),
        );
        assert_eq!(written["note_count"], 1, "{written}");
        harness.run(vec![]);
        assert_eq!(harness.notes(0), [note_at(60, 0, 480)]);
    }

    #[test]
    fn an_edit_waits_for_a_name_being_typed_and_is_refused_while_a_question_or_a_take_is_open() {
        let mut harness = song();
        let before = harness.app.project.clone();
        let read = revision(&mut harness);
        let edit = json!({"command": "edit_notes", "revision": read, "track": 0, "remove": [0]});
        let add = json!({"command": "add_track", "revision": read, "name": "Pad", "kind": "synth"});

        harness.app.track_name_before_edit = Some((0, "Track 1".to_owned()));
        assert!(harness.app.answer(&edit.to_string()).is_none());
        assert!(harness.app.answer(&add.to_string()).is_none());
        assert_eq!(revision(&mut harness), read, "a read is still served");
        harness.app.track_name_before_edit = None;

        harness
            .app
            .ask(Asking::DiscardForNew, "Unsaved", "Discard?".to_owned());
        assert_eq!(ask(&mut harness, edit.clone())["error"], "refused");
        assert_eq!(ask(&mut harness, add.clone())["error"], "refused");
        harness.app.question = None;

        let _output = harness.play_on_a_scripted_output();
        let platform = harness.app.platform();
        harness.app.toggle_recording(platform);
        assert!(harness.app.recorder.is_some(), "a take is running");
        assert_eq!(ask(&mut harness, edit)["error"], "refused");
        assert_eq!(ask(&mut harness, add)["error"], "refused");
        assert!(harness.app.project == before);
        harness.app.stop_preview();
    }
}
