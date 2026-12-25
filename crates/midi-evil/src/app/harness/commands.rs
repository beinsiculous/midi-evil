//! What a terminal session may ask of the application over `control`, and what each request
//! does. The tool server's schemas in `tools/harness_mcp.py` name the same commands and fields;
//! `control_fixture.jsonl` is read by both sides' tests and holds them together.

use evil_project::{Note, Project};
use serde::Deserialize;
use serde_json::{Value, json};

use super::control::refusal;
use super::edits::{NewTrack, NoteEdits};
use crate::app::{PendingRender, StudioApp};
use crate::piano_roll;
use crate::speech::{self, PlayingState};

const NOTES_PER_ANSWER: usize = 500;
/// How soon a request left waiting by a gesture is offered again. Nothing else asks for the
/// frame after the one that ends the gesture, and that frame serves before the gesture is over.
const WAITING_REQUEST_RETRY: std::time::Duration = std::time::Duration::from_millis(50);
const OTHER_RENDER: &str =
    "MIDI Evil is rendering a WAV export or a resample. Wait for it, or cancel it in the window.";

#[derive(Debug, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Song {},
    Notes {
        track: Option<usize>,
        pattern: Option<usize>,
        start_tick: Option<u64>,
        end_tick: Option<u64>,
        offset: Option<usize>,
    },
    Play {
        start_tick: Option<u64>,
        end_tick: Option<u64>,
    },
    Stop {},
    EditNotes(NoteEdits),
    AddTrack(NewTrack),
}

impl Request {
    fn only_reads(&self) -> bool {
        matches!(self, Self::Song {} | Self::Notes { .. })
    }

    fn changes_the_song(&self) -> bool {
        matches!(self, Self::EditNotes(_) | Self::AddTrack(_))
    }
}

/// An answer's own fields, or the code and sentence it is refused with.
pub(super) type Answered = Result<Value, (&'static str, String)>;

pub(super) fn invalid(message: impl ToString) -> (&'static str, String) {
    ("invalid", message.to_string())
}

/// Names the song a request was based on. Notes and tracks have no ids, only positions, so a
/// caller must be told when the song it read is no longer the song that is open.
pub(super) struct Revisions {
    /// Made once per process: a revision from before a restart never matches.
    run: String,
    counter: u64,
    seen: Option<(Project, u64)>,
}

impl Default for Revisions {
    fn default() -> Self {
        let since_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        Self {
            run: format!("{since_epoch:x}{:x}", std::process::id()),
            counter: 0,
            seen: None,
        }
    }
}

impl Revisions {
    /// Compared whole, so every change counts, whichever path made it: an edit, an undo, a
    /// gesture the history folds together, or another document.
    pub(super) fn current(&mut self, project: &Project, document: u64) -> String {
        let unchanged = self
            .seen
            .as_ref()
            .is_some_and(|(seen, seen_document)| seen == project && *seen_document == document);
        if !unchanged {
            self.counter += 1;
            self.seen = Some((project.clone(), document));
        }
        format!("{}-{}", self.run, self.counter)
    }
}

impl StudioApp {
    /// Answers the waiting request, if there is one and the application can take it now, and
    /// says whether one was left waiting. Called between frames, where no edit of the frame
    /// is half made.
    pub(in crate::app) fn serve_control(&mut self) -> bool {
        let Some(control) = self.chat.control.take() else {
            return false;
        };
        let left_waiting = control.serve(|line| self.answer(line));
        if left_waiting {
            self.context().request_repaint_after(WAITING_REQUEST_RETRY);
        }
        self.chat.control = Some(control);
        left_waiting
    }

    /// `None` leaves the request waiting for a later frame.
    pub(super) fn answer(&mut self, line: &str) -> Option<String> {
        // What a person is in the middle of is theirs until they let go: a gesture for every
        // request, and a name being typed for a request that would change the song under it.
        // The gesture is asked about first, so a long request is not read again on every frame
        // of a drag.
        let mid_gesture = self.context().input(|input| input.pointer.any_down())
            || self.held_gesture.is_some()
            || self.parameter_gesture.is_some();
        if mid_gesture {
            return None;
        }
        let request = match serde_json::from_str::<Request>(line) {
            Ok(request) => request,
            Err(error) => return Some(refusal("invalid", error)),
        };
        if request.changes_the_song() && self.track_name_before_edit.is_some() {
            return None;
        }
        if !request.only_reads() {
            let reason = if self.question_is_open() {
                Some("MIDI Evil is asking a question. Answer it in the window first.")
            } else if self.recorder.is_some() {
                Some("A take is recording. Stop it in the window first.")
            } else {
                None
            };
            if let Some(reason) = reason {
                return Some(refusal("refused", reason));
            }
        }
        let answered = match request {
            Request::Song {} => Ok(self.describe_song()),
            Request::Notes {
                track,
                pattern,
                start_tick,
                end_tick,
                offset,
            } => self
                .list_notes(track, pattern, start_tick, end_tick, offset.unwrap_or(0))
                .map_err(invalid),
            Request::Play {
                start_tick,
                end_tick,
            } => self
                .preview_asked_for(start_tick, end_tick)
                .map(|preview| self.play_as_asked(preview))
                .map_err(invalid),
            Request::Stop {} => Ok(self.stop_as_asked()),
            Request::EditNotes(edits) => self.edit_notes(edits),
            Request::AddTrack(new) => self.add_track_as_asked(new),
        };
        Some(match answered {
            Ok(mut answer) => {
                answer["ok"] = json!(true);
                answer["revision"] =
                    json!(self.chat.revisions.current(&self.project, self.document));
                answer.to_string()
            }
            Err((code, message)) => refusal(code, message),
        })
    }

    fn describe_song(&self) -> Value {
        let project = &self.project;
        let tracks: Vec<Value> = project
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let instrument = project.instruments.get(track.instrument).map(|instrument| {
                    json!({
                        "index": track.instrument,
                        "name": instrument.name,
                        "source": instrument.source,
                        "gain": instrument.gain,
                        "pan": instrument.pan,
                    })
                });
                json!({
                    "index": index,
                    "name": track.name,
                    "muted": track.muted,
                    "instrument": instrument,
                    "note_count": track.notes.len(),
                    "parts": track.parts,
                })
            })
            .collect();
        let patterns: Vec<Value> = project
            .patterns
            .iter()
            .enumerate()
            .map(|(index, pattern)| {
                json!({
                    "index": index,
                    "name": pattern.name,
                    "length_ticks": pattern.length_ticks,
                    "note_count": pattern.notes.len(),
                    "parts_playing_it": crate::arranger::cursor::parts_sharing(project, index),
                })
            })
            .collect();
        let shown = piano_roll::sequence_context(project, &self.roll, self.document);
        json!({
            "name": project.name,
            // Display text: a path that is not UTF-8 cannot be sent, and no command reads it.
            "file": self.project_path.as_ref().map(|path| path.to_string_lossy()),
            "unsaved": self.dirty,
            "tempo_bpm": project.tempo_bpm,
            "tempo_changes": project.tempo_changes,
            "beats_per_bar": project.beats_per_bar,
            "beat_unit": project.beat_unit,
            "ticks_per_quarter": project.ticks_per_quarter,
            "end_tick": project.end_tick(),
            "tracks": tracks,
            "patterns": patterns,
            "selection": {
                "track": (!project.tracks.is_empty()).then_some(shown.track),
                "part": shown.part,
                "pattern": shown.pattern,
                "notes": self.roll.cursor.selection(shown).notes(),
            },
            "view": format!("{:?}", self.view()).to_lowercase(),
            "transport": self.describe_transport(),
            "window_hidden": self.window_is_hidden(),
            "status": self.status,
        })
    }

    /// Whether the system says nothing of the window is on screen: minimised, fully covered,
    /// or on another workspace. A hidden window is not drawn, and what only a drawn frame
    /// does, such as handing a finished render to the device, waits until it is seen again.
    fn window_is_hidden(&self) -> bool {
        self.context()
            .input(|input| input.viewport().visible() == Some(false))
    }

    fn describe_transport(&self) -> Value {
        json!({
            "state": self.transport_phase().word(),
            "start_tick": self.transport.start_tick,
            "end_tick": self.transport.end_tick,
            "repeat": self.transport.repeat,
            "position_tick": self.song_playhead_tick(),
        })
    }

    /// A track's own notes or a shared pattern's, in time order, each with its position in
    /// that sequence.
    fn list_notes(
        &self,
        track: Option<usize>,
        pattern: Option<usize>,
        start_tick: Option<u64>,
        end_tick: Option<u64>,
        offset: usize,
    ) -> Result<Value, String> {
        let notes: &[Note] = match (track, pattern) {
            (Some(track), None) => self
                .project
                .tracks
                .get(track)
                .map(|track| track.notes.as_slice())
                .ok_or_else(|| format!("There is no track {track}."))?,
            (None, Some(pattern)) => self
                .project
                .patterns
                .get(pattern)
                .map(|pattern| pattern.notes.as_slice())
                .ok_or_else(|| format!("There is no pattern {pattern}."))?,
            _ => return Err("Name exactly one of track or pattern.".to_owned()),
        };
        let mut within: Vec<(usize, &Note)> = notes
            .iter()
            .enumerate()
            .filter(|(_, note)| {
                note.start_tick >= start_tick.unwrap_or(0)
                    && end_tick.is_none_or(|end_tick| note.start_tick < end_tick)
            })
            .collect();
        within.sort_by_key(|(position, note)| (note.start_tick, note.pitch, *position));
        let page: Vec<Value> = within
            .iter()
            .skip(offset)
            .take(NOTES_PER_ANSWER)
            .map(|(position, note)| {
                json!({
                    "position": position,
                    "pitch": note.pitch,
                    "velocity": note.velocity,
                    "start_tick": note.start_tick,
                    "duration_ticks": note.duration_ticks,
                })
            })
            .collect();
        let next_offset = offset + page.len();
        Ok(json!({
            "total": within.len(),
            "next_offset": (next_offset < within.len()).then_some(next_offset),
            "notes": page,
        }))
    }

    /// What `play` is to render: the window's own range when it names none; otherwise the range
    /// it names, once through, from the song's start or to its end where it names one side.
    fn preview_asked_for(
        &self,
        start_tick: Option<u64>,
        end_tick: Option<u64>,
    ) -> Result<PendingRender, String> {
        if start_tick.is_none() && end_tick.is_none() {
            return Ok(self.preview_action());
        }
        let start_tick = start_tick.unwrap_or(0);
        let song_end = self.project.end_tick();
        // The bar line after the last note: a range counted in bars ends there, not on the note.
        let last_bar_line = self.project.next_bar_tick();
        if let Some(end_tick) = end_tick {
            if end_tick <= start_tick {
                return Err(format!(
                    "The range ends at tick {end_tick}, which is not after its start at tick \
                     {start_tick}."
                ));
            }
            if end_tick > last_bar_line {
                return Err(format!(
                    "The range ends at tick {end_tick}, past the song's last bar line at tick \
                     {last_bar_line}."
                ));
            }
        }
        if start_tick >= song_end {
            return Err(format!(
                "The range starts at tick {start_tick}, and the song ends at tick {song_end}."
            ));
        }
        Ok(PendingRender::Preview {
            start_tick,
            end_tick,
            repeat: false,
            arrangement: self.mixer.arrangement(),
        })
    }

    /// Play, without the key's toggle and with an outcome that can be read: the key's own path
    /// reports a refusal on the status line and returns as if it had begun.
    fn play_as_asked(&mut self, preview: PendingRender) -> Value {
        let refused = |reason: String| json!({"outcome": "refused", "reason": reason});
        let mut answer = if self.window_is_hidden() {
            refused(
                "The MIDI Evil window is hidden, so playback cannot start. Bring it into view."
                    .to_owned(),
            )
        } else if let Some(sentence) = self.transport_refused_by_an_operation(false) {
            refused(sentence)
        } else if self.play_cancels_the_workers_work() {
            refused("MIDI Evil is making or reading a file. Wait for it, or cancel it.".to_owned())
        } else if self.renders_something_other_than_playback() {
            refused(OTHER_RENDER.to_owned())
        } else if self.queued_render.is_some()
            || !matches!(
                self.transport_phase(),
                PlayingState::Stopped | PlayingState::Cancelling
            )
        {
            json!({"outcome": "already_playing"})
        } else if !self.start_render_within(preview, Some(self.platform())) {
            refused(speech::TOO_MUCH_TO_PLAY.to_owned())
        } else if self.queued_render.is_some() {
            json!({"outcome": "queued"})
        } else if self.render_job.is_some() && !self.render_is_cancelling() {
            json!({"outcome": "rendering"})
        } else {
            refused(self.status.clone())
        };
        answer["transport"] = self.describe_transport();
        answer
    }

    /// Whether a render that is not playback runs or waits: a WAV export or a resample, which
    /// the window's own Play and Stop would end and which is not a terminal session's to end.
    fn renders_something_other_than_playback(&self) -> bool {
        let is_other = |action: &PendingRender| !matches!(action, PendingRender::Preview { .. });
        self.pending_render.as_ref().is_some_and(is_other)
            || self
                .queued_render
                .as_ref()
                .is_some_and(|queued| is_other(&queued.action))
    }

    /// Whether the song is sounding, or being rendered or queued to sound. A WAV export and a
    /// resample render too, and neither is heard.
    pub(super) fn playback_is_running_or_coming(&self) -> bool {
        let is_playback = |action: &PendingRender| matches!(action, PendingRender::Preview { .. });
        let rendering = self.render_job.is_some() && !self.render_is_cancelling();
        self.preview.is_some()
            || (rendering && self.pending_render.as_ref().is_some_and(is_playback))
            || self
                .queued_render
                .as_ref()
                .is_some_and(|queued| is_playback(&queued.action))
    }

    fn stop_as_asked(&mut self) -> Value {
        let idle = self.queued_render.is_none() && self.transport_phase() == PlayingState::Stopped;
        let mut answer = if self.renders_something_other_than_playback() {
            json!({"outcome": "refused", "reason": OTHER_RENDER})
        } else if idle {
            json!({"outcome": "already_stopped"})
        } else {
            self.stop_transport();
            // Read back, not assumed: a WAV export goes on until it is cancelled in the window.
            let stopped = self.queued_render.is_none()
                && matches!(
                    self.transport_phase(),
                    PlayingState::Stopped | PlayingState::Cancelling
                );
            if stopped {
                json!({"outcome": "stopped"})
            } else {
                json!({"outcome": "refused", "reason": self.status})
            }
        };
        answer["transport"] = self.describe_transport();
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::PreviewedRange;
    use crate::app::ResampleFor;
    use crate::app::harness::control::Control;
    use crate::app::question::Asking;
    use crate::app::test_harness::*;
    use crate::patch_lab::PatchLab;
    use eframe::egui;

    fn ask(harness: &mut Harness, request: &str) -> Value {
        let answer = harness
            .app
            .answer(request)
            .unwrap_or_else(|| panic!("{request} was left waiting"));
        serde_json::from_str(&answer).unwrap()
    }

    fn two_tracks() -> Harness {
        Harness::new(project_with(&[
            &[
                note_at(64, 480, 240),
                note_at(60, 0, 480),
                note_at(67, 480, 240),
            ],
            &[],
        ]))
    }

    #[test]
    fn the_fixture_the_tool_server_is_tested_on_is_every_request_this_side_reads() {
        for line in include_str!("control_fixture.jsonl").lines() {
            let call: Value = serde_json::from_str(line).unwrap();
            if let Some(answer) = call.get("answer") {
                // The tool server tells a refusal from an answer by `ok`, and reads no more.
                let refused: Value = serde_json::from_str(&refusal("busy", "x")).unwrap();
                let same_shape = answer.as_object().unwrap().keys().collect::<Vec<_>>()
                    == refused.as_object().unwrap().keys().collect::<Vec<_>>();
                assert_eq!(same_shape, answer["ok"] == false, "{line}");
                assert_eq!(call["is_error"], answer["ok"] == false, "{line}");
                continue;
            }
            // The composition the tool server sends: the tool's name, then its arguments.
            let mut request = call["arguments"].clone();
            request["command"] = call["tool"].clone();
            serde_json::from_value::<Request>(request)
                .unwrap_or_else(|error| panic!("{line}: {error}"));
        }
        for unknown in [
            r#"{"command":"song","extra":1}"#,
            r#"{"command":"save"}"#,
            r#"{"command":"notes","track":"0"}"#,
            "not json",
        ] {
            let mut harness = two_tracks();
            assert_eq!(ask(&mut harness, unknown)["error"], "invalid", "{unknown}");
        }
    }

    #[test]
    fn the_song_is_described_and_its_revision_moves_only_when_it_does() {
        let mut harness = two_tracks();
        let song = ask(&mut harness, r#"{"command":"song"}"#);
        assert_eq!(song["ok"], true);
        assert_eq!(song["name"], "Keys");
        assert_eq!(song["file"], Value::Null);
        assert_eq!(song["tracks"][0]["note_count"], 3);
        assert_eq!(song["tracks"][1]["instrument"]["source"]["patch"], "lead");
        assert_eq!(song["selection"]["track"], 0);
        assert_eq!(song["view"], "notes");
        assert_eq!(song["transport"]["state"], "stopped");
        assert_eq!(song["window_hidden"], false);
        let revision = song["revision"].clone();
        assert_eq!(
            ask(&mut harness, r#"{"command":"song"}"#)["revision"],
            revision
        );

        harness.app.project.tracks[1]
            .notes
            .push(note_at(72, 0, 120));
        let edited = ask(&mut harness, r#"{"command":"song"}"#)["revision"].clone();
        assert_ne!(edited, revision);
        harness.app.document += 1;
        let replaced = ask(&mut harness, r#"{"command":"song"}"#)["revision"].clone();
        assert_ne!(replaced, edited);

        // Another run of the application counts from one again, under another name.
        harness.app.chat.revisions = Revisions {
            run: "another-run".to_owned(),
            ..Revisions::default()
        };
        let restarted = ask(&mut harness, r#"{"command":"song"}"#)["revision"].clone();
        assert_eq!(restarted, "another-run-1");
        assert!(revision.as_str().unwrap().ends_with("-1"));
        assert_ne!(restarted, revision);
    }

    #[test]
    fn notes_come_in_time_order_with_their_positions_and_in_pages() {
        let mut harness = two_tracks();
        let all = ask(&mut harness, r#"{"command":"notes","track":0}"#);
        let positions: Vec<u64> = all["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|note| note["position"].as_u64().unwrap())
            .collect();
        assert_eq!(positions, [1, 0, 2]);
        assert_eq!(all["total"], 3);
        assert_eq!(all["next_offset"], Value::Null);

        let ranged = ask(
            &mut harness,
            r#"{"command":"notes","track":0,"start_tick":480,"end_tick":481,"offset":1}"#,
        );
        assert_eq!(ranged["total"], 2);
        assert_eq!(ranged["notes"].as_array().unwrap().len(), 1);
        assert_eq!(ranged["notes"][0]["pitch"], 67);

        harness.app.project.tracks[1].notes = (0..=NOTES_PER_ANSWER as u64)
            .map(|tick| note_at(60, tick, 1))
            .collect();
        let first = ask(&mut harness, r#"{"command":"notes","track":1}"#);
        assert_eq!(first["notes"].as_array().unwrap().len(), NOTES_PER_ANSWER);
        assert_eq!(first["next_offset"], NOTES_PER_ANSWER);

        for refused in [
            r#"{"command":"notes"}"#,
            r#"{"command":"notes","track":0,"pattern":0}"#,
            r#"{"command":"notes","track":9}"#,
            r#"{"command":"notes","pattern":0}"#,
        ] {
            assert_eq!(ask(&mut harness, refused)["error"], "invalid", "{refused}");
        }
    }

    #[test]
    fn play_says_what_happened_and_stop_says_whether_anything_was_running() {
        let mut harness = two_tracks();
        let _output = harness.play_on_a_scripted_output();
        let idle = ask(&mut harness, r#"{"command":"stop"}"#);
        assert_eq!(idle["outcome"], "already_stopped");
        let begun = ask(&mut harness, r#"{"command":"play"}"#);
        assert_eq!(begun["outcome"], "rendering");
        assert_eq!(begun["transport"]["state"], "rendering");
        let again = ask(&mut harness, r#"{"command":"play"}"#);
        assert_eq!(again["outcome"], "already_playing");
        let stopped = ask(&mut harness, r#"{"command":"stop"}"#);
        assert_eq!(stopped["outcome"], "stopped");
        assert_eq!(harness.notes(0).len(), 3);
    }

    #[test]
    fn a_named_range_is_played_once_and_leaves_the_windows_own_range_alone() {
        let mut harness = two_tracks();
        let output = harness.play_on_a_scripted_output();
        harness.app.transport.repeat = true;
        let windows_own = harness.app.transport;
        let begun = ask(
            &mut harness,
            r#"{"command":"play","start_tick":480,"end_tick":720}"#,
        );
        assert_eq!(begun["outcome"], "rendering");
        assert!(matches!(
            harness.app.pending_render,
            Some(PendingRender::Preview {
                start_tick: 480,
                end_tick: Some(720),
                repeat: false,
                ..
            })
        ));
        for _ in 0..500 {
            harness.run(Vec::new());
            if output.plays() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(output.plays(), 1);
        let playing = ask(&mut harness, r#"{"command":"song"}"#);
        assert_eq!(
            playing["transport"]["position_tick"], 480,
            "the playhead follows what sounds"
        );
        assert_eq!(harness.app.transport, windows_own);
        ask(&mut harness, r#"{"command":"stop"}"#);

        ask(&mut harness, r#"{"command":"play"}"#);
        assert!(
            matches!(
                harness.app.pending_render,
                Some(PendingRender::Preview {
                    start_tick: 0,
                    end_tick,
                    repeat: true,
                    ..
                }) if end_tick == Some(windows_own.end_tick)
            ),
            "the next play that names no range is the window's again"
        );
        harness.app.cancel_active_render();
    }

    #[test]
    fn a_range_played_once_ends_at_its_end_and_one_that_repeats_wraps() {
        let harness = two_tracks();
        let tick_after = |range: (u64, u64, bool), seconds: f64| {
            let (start_tick, end_tick, repeats) = range;
            harness.app.previewed_tick(
                PreviewedRange {
                    start_tick,
                    end_tick,
                    repeats,
                },
                seconds,
            )
        };
        // A quarter note is 480 ticks and half a second.
        assert_eq!(tick_after((480, 720, false), 0.125), 600);
        assert_eq!(tick_after((480, 720, false), 5.0), 720, "and stays there");
        assert_eq!(tick_after((480, 720, true), 0.375), 600, "round again");
        assert_eq!(tick_after((1_920, 720, false), 5.0), 1_920);
    }

    #[test]
    fn a_range_with_no_end_named_stops_the_playhead_at_the_songs() {
        let mut harness = two_tracks();
        harness.app.transport.repeat = true;
        let output = harness.play_on_a_scripted_output();
        ask(&mut harness, r#"{"command":"play","start_tick":480}"#);
        for _ in 0..500 {
            harness.run(Vec::new());
            if output.plays() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let range = harness.app.previewed_range.expect("what is playing");
        assert_eq!((range.start_tick, range.end_tick), (480, 720));
        assert!(!range.repeats);
        let summary = harness.app.song_capture();
        assert!(
            summary.contains("Loop setting true. Active range repeats: false."),
            "{summary}"
        );
    }

    #[test]
    fn one_side_of_a_range_is_enough_and_a_range_that_cannot_be_played_says_why() {
        let mut harness = two_tracks();
        for (request, expected) in [
            (r#"{"command":"play","start_tick":480}"#, (480, None)),
            (r#"{"command":"play","end_tick":1920}"#, (0, Some(1_920))),
        ] {
            assert_eq!(ask(&mut harness, request)["outcome"], "rendering");
            let Some(PendingRender::Preview {
                start_tick,
                end_tick,
                ..
            }) = harness.app.pending_render
            else {
                panic!("{request} renders no preview");
            };
            assert_eq!((start_tick, end_tick), expected, "{request}");
            harness.app.cancel_active_render();
            harness.app.render_job = None;
            harness.app.pending_render = None;
        }
        for (request, reason) in [
            (
                r#"{"command":"play","start_tick":480,"end_tick":480}"#,
                "not after its start",
            ),
            (
                r#"{"command":"play","start_tick":480,"end_tick":240}"#,
                "not after its start",
            ),
            (
                r#"{"command":"play","start_tick":0,"end_tick":1921}"#,
                "last bar line at tick 1920",
            ),
            (
                r#"{"command":"play","start_tick":720}"#,
                "the song ends at tick 720",
            ),
        ] {
            let refused = ask(&mut harness, request);
            assert_eq!(refused["error"], "invalid", "{request}");
            assert!(
                refused["message"].as_str().unwrap().contains(reason),
                "{request}: {}",
                refused["message"]
            );
            assert!(harness.app.render_job.is_none(), "{request}");
        }
    }

    #[test]
    fn neither_play_nor_stop_claims_anything_while_a_wav_export_runs() {
        let directory = tempfile::tempdir().unwrap();
        let mut harness = two_tracks();
        harness.app.project.tracks[0].notes = vec![note_at(60, 0, 50_000)];
        harness.app.project.tracks[1].notes = vec![note_at(64, 0, 50_000)];
        let plan = evil_render::stem_export_plan(&harness.app.project, None).unwrap();
        harness
            .app
            .start_wav_export_plan(directory.path().to_path_buf(), plan);

        let play = ask(&mut harness, r#"{"command":"play"}"#);
        assert_eq!(play["outcome"], "refused");
        assert!(play["reason"].as_str().unwrap().contains("WAV export"));
        let stop = ask(&mut harness, r#"{"command":"stop"}"#);
        assert_eq!(stop["outcome"], "refused");
        assert!(stop["reason"].as_str().unwrap().contains("WAV export"));
        assert!(harness.app.file_export_in_progress(), "the export goes on");
        harness.app.cancel_active_render();
    }

    #[test]
    fn a_resample_is_neither_called_playback_nor_cancelled() {
        let mut harness = two_tracks();
        harness.app.start_render(PendingRender::Resample {
            into: Box::new(ResampleFor::draft(&mut PatchLab::new_preset(0))),
            start_tick: 0,
            end_tick: None,
        });
        assert!(harness.app.render_job.is_some());
        for command in [r#"{"command":"play"}"#, r#"{"command":"stop"}"#] {
            let answer = ask(&mut harness, command);
            assert_eq!(answer["outcome"], "refused", "{command}");
            assert!(answer["reason"].as_str().unwrap().contains("resample"));
        }
        assert!(!harness.app.render_is_cancelling(), "the resample goes on");
        assert!(harness.app.queued_render.is_none());
        harness.app.cancel_active_render();
    }

    #[test]
    fn a_request_a_gesture_left_waiting_asks_for_another_frame_and_is_answered_after() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("control.sock");
        let mut harness = two_tracks();
        harness.app.chat.control = Control::start_at(path.clone(), || {}).unwrap();
        let place = egui::pos2(700.0, 450.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: place,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        harness.run_holding(vec![egui::Event::PointerMoved(place), button(true)]);

        let client = std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            let mut stream = std::os::unix::net::UnixStream::connect(path).unwrap();
            stream.write_all(b"{\"command\":\"song\"}\n").unwrap();
            let mut line = String::new();
            std::io::BufReader::new(stream)
                .read_line(&mut line)
                .unwrap();
            serde_json::from_str::<Value>(&line).unwrap()
        });
        let mut left_waiting = false;
        for _ in 0..200 {
            left_waiting = harness.app.serve_control();
            if left_waiting {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(left_waiting, "the held button leaves the request waiting");
        // The causes asked for before a frame are the ones the context reports during it.
        harness.run_holding(Vec::new());
        assert!(
            harness
                .context
                .repaint_causes()
                .iter()
                .any(|cause| cause.file.ends_with("harness/commands.rs")),
            "another frame is asked for, since nothing else will"
        );

        harness.run(vec![button(false)]);
        assert!(!harness.app.serve_control());
        assert_eq!(client.join().unwrap()["ok"], true);
    }

    #[test]
    fn a_hidden_window_refuses_play_instead_of_claiming_it() {
        let mut harness = two_tracks();
        let mut input = egui::RawInput::default();
        let window = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        window.minimized = Some(true);
        window.occluded = Some(false);
        let _ = crate::headless_frame::run(&harness.context, input, |_| {});
        let refused = ask(&mut harness, r#"{"command":"play"}"#);
        assert_eq!(refused["outcome"], "refused");
        assert!(refused["reason"].as_str().unwrap().contains("hidden"));
        assert_eq!(refused["transport"]["state"], "stopped");
        assert_eq!(
            ask(&mut harness, r#"{"command":"song"}"#)["window_hidden"],
            true
        );
    }

    #[test]
    fn requests_wait_for_a_gesture_and_changes_are_refused_while_a_question_is_open() {
        let mut harness = two_tracks();
        let place = egui::pos2(700.0, 450.0);
        harness.run_holding(vec![
            egui::Event::PointerMoved(place),
            egui::Event::PointerButton {
                pos: place,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        assert!(harness.app.answer(r#"{"command":"song"}"#).is_none());
        assert!(
            harness.app.answer("not json").is_none(),
            "nothing is read until the gesture ends"
        );
        harness.run(vec![egui::Event::PointerButton {
            pos: place,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert_eq!(ask(&mut harness, r#"{"command":"song"}"#)["ok"], true);

        harness
            .app
            .ask(Asking::DiscardForNew, "Unsaved", "Discard?".to_owned());
        assert_eq!(
            ask(&mut harness, r#"{"command":"play"}"#)["error"],
            "refused"
        );
        assert_eq!(
            ask(&mut harness, r#"{"command":"stop"}"#)["error"],
            "refused"
        );
        assert_eq!(ask(&mut harness, r#"{"command":"song"}"#)["ok"], true);
        assert_eq!(harness.app.transport_phase(), PlayingState::Stopped);
    }
}
