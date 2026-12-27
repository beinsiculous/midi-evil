use super::*;
use crate::preview_output::PreviewStart;
use crate::{
    beats::PadHit,
    keyboard::Made,
    midi_input::MidiReceived,
    note_sources::NoteEvent,
    recording::{InputEvent, PEDAL_DOWN, Recorder, RecordingTarget, SUSTAIN_PEDAL},
};

const ALL_SOUND_OFF: u8 = 120;
const ALL_NOTES_OFF: u8 = 123;

impl StudioApp {
    pub(super) fn toggle_recording(&mut self, platform: crate::platform::Platform) {
        if self.recorder.is_some() {
            self.stop_preview();
            return;
        }
        if let Some(sentence) = self.transport_refused_by_an_operation(true) {
            self.report(sentence);
            return;
        }
        if self.project.tracks.is_empty() {
            self.report("Add a track before recording.");
            return;
        }
        self.transport.repeat = true;
        self.transport.end_tick = self
            .transport
            .end_tick
            .max(self.transport.start_tick.saturating_add(1));
        let target = self.recording_target();
        let grid = self
            .record_quantize
            .then(|| (u64::from(self.project.ticks_per_quarter.max(1)) / 4).max(1));
        // A take goes on without a preview the platform will not render; whatever was playing
        // or rendering as a preview stops all the same, as the take's own render would stop it.
        let too_much = !self.preview_unless_too_much(platform);
        if too_much {
            self.stop_preview();
        }
        self.recording_snapshot = Some(self.editor_snapshot());
        self.recorder = Some(Recorder::new(
            target,
            self.transport.start_tick,
            self.transport.end_tick,
            grid,
        ));
        if too_much {
            self.recording_started_at = Some(web_time::Instant::now());
            self.report(crate::speech::recording_without_preview(
                crate::speech::TOO_MUCH_TO_PLAY,
            ));
            return;
        }
        let next_render = self
            .queued_render
            .as_ref()
            .map(|queued| &queued.action)
            .or(self.pending_render.as_ref());
        if matches!(next_render, Some(PendingRender::Preview { .. }))
            && !self.begins_takes_at_the_press()
        {
            self.take_waits_for_its_song = true;
            self.report(crate::speech::TAKE_WAITS_FOR_THE_SONG);
            return;
        }
        self.recording_started_at = Some(web_time::Instant::now());
        self.report(take_begun(target));
    }

    /// Begins a take that waits for its song: when the song's preview has started, with its
    /// clock set from the preview's own position as this frame sees it, so the take and the
    /// song agree to the sample the position reports; or at once, by its own clock, when the
    /// render or its hand-over ended without a sound, which has said why and that the take goes
    /// on.
    pub(super) fn begin_a_take_that_waits_for_its_song(&mut self) {
        if !self.take_waits_for_its_song {
            return;
        }
        let Some(target) = self.recorder.as_ref().map(Recorder::target) else {
            self.take_waits_for_its_song = false;
            return;
        };
        let now = web_time::Instant::now();
        let started_at = match &self.preview {
            Some(preview) if preview.start() == PreviewStart::Starting => return,
            Some(preview) => {
                let started_at = now.checked_sub(preview.position()).unwrap_or(now);
                self.report(take_begun(target));
                started_at
            }
            None if self.render_job.is_some() || self.queued_render.is_some() => return,
            None => now,
        };
        self.take_waits_for_its_song = false;
        self.recording_started_at = Some(started_at);
    }

    pub(super) fn record_note_events(&mut self, events: &[NoteEvent]) {
        if self.take_waits_for_its_song {
            return;
        }
        let tick = self.recording_tick();
        if events.contains(&NoteEvent::Panic)
            && self.recorder.is_some()
            && let Some(recorder) = &mut self.recorder
        {
            recorder.panic(tick);
        }
        let events: Vec<_> = events
            .iter()
            .filter_map(|event| match *event {
                NoteEvent::On(pitch, velocity) => Some(InputEvent::NoteOn { pitch, velocity }),
                NoteEvent::Off(pitch) => Some(InputEvent::NoteOff { pitch }),
                NoteEvent::Panic | NoteEvent::ReleaseSustained(_) => None,
            })
            .collect();
        self.record_input(&events);
    }

    /// Gives a take these, each at the time its input came. One that came before the take began is
    /// not its own. Where nothing `heard` them, a take is given no attack, but all that ends a
    /// note: one struck before still ends when it was let go.
    pub(super) fn record_made(&mut self, made: &[(Made, web_time::Instant)], heard: bool) {
        let Some(started_at) = self.recording_started_at else {
            return;
        };
        for &(made, at) in made {
            let Some(elapsed) = at.checked_duration_since(started_at) else {
                continue;
            };
            let tick = self.tick_at_elapsed(elapsed.as_secs_f64());
            let Some(recorder) = &mut self.recorder else {
                return;
            };
            let event = match made {
                Made::ForTheTake(event) => event,
                Made::CameToRest(what) => {
                    recorder.came_to_rest(what, tick, &self.project);
                    continue;
                }
                Made::Note(NoteEvent::On(pitch, velocity)) if heard => {
                    InputEvent::NoteOn { pitch, velocity }
                }
                Made::Note(NoteEvent::Off(pitch)) => InputEvent::NoteOff { pitch },
                Made::Note(NoteEvent::Panic) => {
                    recorder.panic(tick);
                    continue;
                }
                Made::Note(NoteEvent::On(..) | NoteEvent::ReleaseSustained(_)) => continue,
            };
            recorder.input(event, tick, &self.project);
        }
    }

    pub(super) fn record_pad_hits(&mut self, hits: &[PadHit]) {
        if hits.is_empty() || self.take_waits_for_its_song {
            return;
        }
        let Some(target_track) = self.recorder.as_ref().map(Recorder::target_track) else {
            return;
        };
        let Ok(instrument) = self.project.instrument_for_track(target_track) else {
            return;
        };
        let Some(base_note) = (match &instrument.source {
            InstrumentSource::DrumKit { base_note, .. } => Some(*base_note),
            _ => None,
        }) else {
            return;
        };
        let now = web_time::Instant::now();
        for hit in hits {
            // One that sounded before the take began is not its own.
            if self.recording_started_at.is_none_or(|began| hit.at < began) {
                continue;
            }
            let offset_seconds = hit.at.checked_duration_since(now).map_or_else(
                || -now.duration_since(hit.at).as_secs_f64(),
                |duration| duration.as_secs_f64(),
            );
            let tick = self.recording_tick_offset(offset_seconds);
            if let Some(recorder) = &mut self.recorder {
                recorder.hit(
                    base_note + hit.slot.min(15),
                    hit.velocity,
                    tick,
                    &self.project,
                );
            }
        }
    }

    /// What the MIDI input has said since it was last asked, reported.
    pub(super) fn report_midi_input(&mut self) {
        for sentence in self.midi_input.take_sentences() {
            self.report(sentence);
        }
    }

    /// Hears what the device sent since the last frame, and of a leaving of the page that no
    /// frame may have seen, in the order they came.
    pub(super) fn poll_midi_input(&mut self) {
        self.midi_input.wake();
        self.report_midi_input();
        let received = self.midi_input.poll();
        // Asked for whatever is shown: one that comes while no keyboard is has nothing to end.
        let mut left_at = self.live_output.take_leaving();
        if self.a_keyboard_is_shown() {
            for (received, at) in received {
                if let Some(left_at) = left_at.take_if(|left_at| *left_at <= at) {
                    self.keyboard.page_was_left(left_at);
                }
                self.midi_to_the_keyboard(received, at);
            }
            if let Some(left_at) = left_at {
                self.keyboard.page_was_left(left_at);
            }
            return;
        }
        if received.is_empty() && left_at.is_none() {
            return;
        }
        if left_at.is_some() {
            self.beats.page_was_left();
        }
        let events: Vec<_> = received
            .into_iter()
            .filter_map(|(received, at)| match received {
                MidiReceived::Event(event) => Some((event, at)),
                MidiReceived::Gone => None,
            })
            .collect();
        let made: Vec<_> = events
            .iter()
            .map(|&(event, at)| (Made::ForTheTake(event), at))
            .collect();
        self.record_made(&made, true);
        let Ok(instrument) = self.project.instrument_for_track(self.roll.selected_track) else {
            return;
        };
        match &instrument.source {
            InstrumentSource::DrumKit { base_note, .. } if self.view() == View::Pads => {
                // What came before the page was left ended with it.
                for (event, _) in events
                    .into_iter()
                    .filter(|(_, at)| left_at.is_none_or(|left_at| *at >= left_at))
                {
                    match event {
                        InputEvent::NoteOn { pitch, velocity }
                            if pitch >= *base_note && pitch - *base_note < 16 =>
                        {
                            self.beats.midi_input(
                                pitch - *base_note,
                                velocity > 0,
                                velocity.max(1),
                            );
                        }
                        InputEvent::NoteOff { pitch }
                            if pitch >= *base_note && pitch - *base_note < 16 =>
                        {
                            self.beats.midi_input(pitch - *base_note, false, 0);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether the selected track is a synth's and its view has a keyboard, which MIDI then
    /// plays.
    pub(super) fn a_keyboard_is_shown(&self) -> bool {
        matches!(self.view(), View::Synth | View::Keyboard)
            && self
                .project
                .instrument_for_track(self.roll.selected_track)
                .is_ok_and(|instrument| matches!(instrument.source, InstrumentSource::Synth { .. }))
    }

    /// One message from the device while a keyboard is shown, all of it the keyboard's: a take is
    /// given what the keyboard made, in one order.
    fn midi_to_the_keyboard(&mut self, received: MidiReceived, at: web_time::Instant) {
        let event = match received {
            MidiReceived::Event(event) => event,
            MidiReceived::Gone => {
                self.keyboard.midi_emptied(at);
                return;
            }
        };
        if !matches!(
            event,
            InputEvent::NoteOn { .. } | InputEvent::NoteOff { .. }
        ) {
            // Whether or not anything here can play: a wheel or a pedal left moved would bend or
            // sustain all the rest of the take. Before the keyboard hears it, since the take's
            // last word is then the device's own where it is the device that puts one back.
            self.keyboard.midi_for_the_take(event, at);
        }
        match event {
            InputEvent::NoteOn { pitch, velocity } if velocity > 0 => {
                self.keyboard.midi_pressed(pitch, velocity, at);
            }
            InputEvent::NoteOn { pitch, .. } | InputEvent::NoteOff { pitch } => {
                self.keyboard.midi_released(pitch, at);
            }
            InputEvent::PitchBend { value } => {
                let whole = if value < 0 { 8192.0 } else { 8191.0 };
                self.keyboard.midi_bent(f32::from(value) / whole, at);
            }
            InputEvent::Controller {
                controller: SUSTAIN_PEDAL,
                value,
            } => self.keyboard.midi_sustained(value >= PEDAL_DOWN, at),
            InputEvent::Controller {
                controller: ALL_SOUND_OFF | ALL_NOTES_OFF,
                ..
            } => self.keyboard.midi_emptied(at),
            InputEvent::Controller { .. } | InputEvent::Aftertouch { .. } => {}
        }
    }

    pub(super) fn finish_recording(&mut self) {
        self.give_the_take_what_waits();
        let hits = self.beats.finish_the_take();
        self.record_pad_hits(&hits);
        let Some(recorder) = self.recorder.take() else {
            return;
        };
        self.recording_snapshot = None;
        if std::mem::take(&mut self.take_waits_for_its_song) {
            // Nothing is taken before a take begins, so there is nothing to commit.
            self.report(crate::speech::TAKE_STOPPED_BEFORE_IT_BEGAN);
            self.recording_commit_status = Some(self.status.clone());
            return;
        }
        let tick = self.recording_tick();
        self.recording_started_at = None;
        match recorder.finish(tick, &mut self.project) {
            Ok(take) => self.report(format!(
                "Recorded {} and {}; Undo removes the take.",
                crate::speech::notes_counted(take.notes),
                crate::speech::counted(take.controllers, "controller event")
            )),
            Err(error) => self.report(format!("Could not commit the recording: {error}.")),
        }
        self.recording_commit_status = Some(self.status.clone());
    }

    fn record_input(&mut self, events: &[InputEvent]) {
        if events.is_empty() || self.take_waits_for_its_song {
            return;
        }
        let tick = self.recording_tick();
        if let Some(recorder) = &mut self.recorder {
            for &event in events {
                recorder.input(event, tick, &self.project);
            }
        }
    }

    /// Whether takes begin at the press wherever the song renders: only the gate's negative
    /// control, which shows its row would see a take whose clock starts too soon, asks for it.
    #[cfg(not(feature = "gate"))]
    fn begins_takes_at_the_press(&self) -> bool {
        false
    }

    fn recording_target(&self) -> RecordingTarget {
        let track = self.roll.selected_track;
        self.roll
            .selected_part
            .filter(|part| self.project.tracks[track].parts.get(*part).is_some())
            .map_or(RecordingTarget::Track(track), |part| {
                RecordingTarget::Part { track, part }
            })
    }
}

/// What a take says when it begins.
fn take_begun(target: RecordingTarget) -> &'static str {
    match target {
        RecordingTarget::Track(_) => {
            "Recording the unique timeline with the independent recording clock."
        }
        RecordingTarget::Part { .. } => "Recording loop overdub into the selected shared pattern.",
    }
}
