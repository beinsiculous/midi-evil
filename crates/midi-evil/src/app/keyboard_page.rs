use super::files_elsewhere::PatchReading;
use super::*;
use crate::files_elsewhere::HeldFile;
use crate::keyboard::{self, Made, Surroundings};
use crate::live_output::{LiveInstrument, LiveOutput, LiveRefusal, LiveState};
use crate::note_sources::NoteEvent;
use crate::platform::Shown;
use crate::speech::keyboard as speech;

/// Which of the instrument's two updates a surface makes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PatchIs {
    /// Only the pads and the knob move it.
    Played,
    /// Any of it may have been edited.
    Edited,
}

/// Where the patch in hand came from, where the application holds no loaded file's bytes: the one
/// file it was read out of, or the reading of it under way.
#[derive(Default)]
pub(super) struct PatchInHand {
    /// The number of the held file it was read from, or is being read from.
    file: Option<u64>,
    reading: Option<PatchReading>,
    /// Retry was pressed for it, and is answered when it is here.
    retried: bool,
}

impl PatchInHand {
    pub(super) fn let_go(&mut self) {
        *self = Self::default();
    }

    /// The patch in hand is of this file, read already.
    pub(super) fn hold(&mut self, file: Option<u64>) {
        *self = Self {
            file,
            ..Self::default()
        };
    }
}

/// How the keyboard stands to the selected track's sound.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bound {
    NoSynth,
    /// Its patch is being read.
    Reading,
    /// It could not be had, for the reason the application keeps.
    Failed,
    Ready,
}

impl StudioApp {
    /// Live notes from now on play through `output`, which a front end whose sound is not the
    /// default audio device hands over as it makes the application.
    pub fn playing_live_through(mut self, output: Box<dyn LiveOutput>) -> Self {
        self.live_output = output;
        self
    }

    pub(super) fn stop_keyboard(&mut self) {
        self.end_the_instrument();
        self.keyboard_binding = None;
        self.keyboard_error = None;
        self.keyboard_sound.another_sound();
        if self.keyboard_patch.reading.is_some() {
            self.keyboard_patch.let_go();
        }
    }

    /// Ends the instrument and everything held on it. A take is given what was still to be
    /// played first, at the times it came.
    fn end_the_instrument(&mut self) {
        self.give_the_take_what_waits();
        if self.keyboard_player.is_some() || self.keyboard_binding.is_some() {
            self.record_note_events(&[NoteEvent::Panic]);
        }
        self.keyboard_player = None;
        self.reset_the_keyboard();
    }

    /// Forgets everything held. While a keyboard is shown a take is given what that put back; a
    /// view that is left gives it nothing.
    fn reset_the_keyboard(&mut self) {
        let put_back = self.keyboard.reset();
        if self.a_keyboard_is_shown() {
            self.record_made(&put_back, false);
        }
    }

    /// Gives a take the notes made since the keyboard was last played, which the take's end, or
    /// the keyboard's, comes before. They stay to be played if the keyboard goes on.
    pub(super) fn give_the_take_what_waits(&mut self) {
        let playable = self.keyboard_error.is_none()
            && match &self.keyboard_player {
                Some(player) => player.state() == LiveState::Ready,
                // One that starts with a note would have been asked for, for the first of them.
                None => !self.live_output.starts_with_the_view(),
            };
        let made = self.keyboard.made().to_vec();
        self.record_made(&made, playable);
    }

    /// Neither keyboard is shown: what is held ends, and coming back to one says again why it
    /// cannot play.
    pub(super) fn leave_the_keyboard(&mut self) {
        self.stop_keyboard();
        self.keyboard.is_left();
        self.no_synth_said_for = None;
    }

    /// Bind both keyboard surfaces to the selected track without discarding its draft.
    fn bind_the_keyboard(&mut self) -> Bound {
        let index = self.roll.selected_track;
        let source = self
            .project
            .instrument_for_track(index)
            .ok()
            .and_then(|instrument| instrument.patch())
            .map(str::to_owned);
        let Some(source) = source else {
            self.stop_keyboard();
            return Bound::NoSynth;
        };
        self.no_synth_said_for = None;
        let file = self.loaded_patch_file(&source);
        let binding = (index, source);
        // A file loaded, forgotten or replaced since is another sound under the same name. A draft
        // with something to lose stays in hand all the same: only the commands that ask first take
        // it away.
        let stays = self.platform().keeps_files_elsewhere()
            && self
                .patch_lab
                .as_ref()
                .is_some_and(|lab| lab.track_index == index && lab.is_worth_keeping());
        let same_file = stays || self.keyboard_patch.file == file.as_ref().map(|file| file.number);
        if self.keyboard_binding.as_ref() != Some(&binding) || !same_file {
            let source_changed = self
                .keyboard_binding
                .as_ref()
                .is_some_and(|old| old.1 != binding.1)
                || !same_file;
            self.end_the_instrument();
            self.keyboard_sound.another_sound();
            let retrying = self.keyboard_error.take().is_some();
            let not_in_hand = self
                .patch_lab
                .as_ref()
                .is_none_or(|lab| lab.track_index != index);
            if !stays && (source_changed || retrying || not_in_hand) {
                let view = self.view();
                self.keyboard_patch.let_go();
                if let Some(file) = file {
                    self.read_the_loaded_patch(file, retrying);
                } else if !self.open_patch_lab() {
                    self.keyboard_error = Some(self.status.clone());
                } else if retrying && let Some(lab) = &self.patch_lab {
                    let loaded = speech::instrument_loaded(&lab.patch.name);
                    // The Retry that had the focus is gone.
                    self.keyboard.focus_the_piano();
                    self.report_after_the_name(loaded);
                }
                self.select_view(view);
            }
            self.keyboard_binding = Some(binding);
        }
        self.take_up_the_loaded_patch();
        if self.keyboard_patch.reading.is_some() {
            Bound::Reading
        } else if self.keyboard_error.is_some() {
            Bound::Failed
        } else {
            Bound::Ready
        }
    }

    pub(super) fn prepare_keyboard(&mut self, ui: &mut egui::Ui) -> bool {
        match self.bind_the_keyboard() {
            Bound::NoSynth => {
                let message = ui.button(speech::SELECT_A_SYNTH);
                // Said once for each choice of the view or of the track, and at each press.
                let chosen = Some((self.view(), self.roll.selected_track));
                if self.no_synth_said_for != chosen || message.clicked() {
                    self.no_synth_said_for = chosen;
                    self.report(speech::SELECT_A_SYNTH);
                }
                false
            }
            Bound::Reading => {
                self.show_the_sound(ui);
                let unplayed = self.compact_keyboard(ui);
                self.hear_the_compact_keyboard(ui, unplayed);
                self.play_nothing_while_the_patch_is_read();
                false
            }
            Bound::Failed => {
                if let Some(error) = &self.keyboard_error {
                    ui.colored_label(theme::RED_TEXT, error);
                }
                let retry = ui.button(speech::RETRY_INSTRUMENT);
                if retry.clicked() {
                    self.keyboard_binding = None;
                }
                self.play_nothing_after_a_failure();
                false
            }
            Bound::Ready => self.patch_lab.is_some(),
        }
    }

    fn play_nothing_while_the_patch_is_read(&mut self) {
        let made = self.keyboard.take_made();
        let struck = self.keyboard.struck_by(&made);
        self.record_made(&made, false);
        self.keyboard.were_not_heard(&made);
        self.follow_the_sound(Some(&LiveState::Loading), struck);
    }

    /// Nothing plays what a device sends meanwhile, but a release ends what it began in another
    /// view.
    fn play_nothing_after_a_failure(&mut self) {
        self.give_the_take_what_waits();
        self.reset_the_keyboard();
    }

    /// The keyboard of a view that a panel covers: heard and played, and not drawn.
    pub(super) fn play_the_covered_keyboard(&mut self, ui: &egui::Ui) {
        let bound = self.bind_the_keyboard();
        match bound {
            Bound::NoSynth => return,
            Bound::Failed => return self.play_nothing_after_a_failure(),
            Bound::Reading | Bound::Ready => {}
        }
        let behind_a_question = self.question_holds_the_application();
        let said = keyboard::play_covered(
            ui,
            &mut self.keyboard,
            self.frame_began_behind_a_popup,
            behind_a_question,
        );
        if let Some(said) = said {
            self.report(said);
        }
        if bound == Bound::Reading {
            self.play_nothing_while_the_patch_is_read();
        } else if let Some(lab) = self.patch_lab.take() {
            let patch_is = if self.view() == View::Synth {
                PatchIs::Edited
            } else {
                PatchIs::Played
            };
            self.play_the_keyboard(&lab.patch, patch_is);
            self.patch_lab = Some(lab);
        }
    }

    /// The loaded file this patch is to be read from: none for a patch that is built in, or where
    /// the application reads its files itself.
    fn loaded_patch_file(&self, reference: &str) -> Option<HeldFile> {
        if !self.platform().keeps_files_elsewhere() || is_built_in(SourceKind::Patch, reference) {
            return None;
        }
        self.loaded_file_satisfying(crate::instruments::SoundKind::Synth, reference)
            .map(|loaded| loaded.held.clone())
    }

    fn read_the_loaded_patch(&mut self, file: HeldFile, retried: bool) {
        self.patch_lab = None;
        let number = file.number;
        let reading = match PatchReading::begin(&mut self.files, file) {
            Ok(reading) => Some(reading),
            Err(sentence) => {
                self.keyboard_error = Some(sentence.clone());
                self.report(sentence);
                None
            }
        };
        if retried && reading.is_some() {
            // The Retry that had the focus is gone.
            self.keyboard.focus_the_piano();
        }
        self.keyboard_patch = PatchInHand {
            file: Some(number),
            reading,
            retried,
        };
    }

    /// Takes up the loaded patch once its reading has ended.
    fn take_up_the_loaded_patch(&mut self) {
        let Some(answer) = self
            .keyboard_patch
            .reading
            .as_mut()
            .and_then(PatchReading::answer)
        else {
            return;
        };
        self.keyboard_patch.reading = None;
        let retried = std::mem::take(&mut self.keyboard_patch.retried);
        match answer {
            Ok(patch) => {
                if retried {
                    self.report(speech::instrument_loaded(&patch.name));
                }
                let file_name = self
                    .keyboard_binding
                    .as_ref()
                    .map(|(_, source)| source.clone())
                    .unwrap_or_default();
                let mut lab = PatchLab::new(patch, file_name, self.roll.selected_track);
                lab.loaded_from = self.keyboard_patch.file;
                self.patch_lab = Some(lab);
            }
            Err(sentence) => {
                self.keyboard_error = Some(sentence.clone());
                self.report(sentence);
            }
        }
    }

    /// Why nothing is heard, and how many notes are at once: lines above the controls that come
    /// and go, and take no stop but Retry's.
    fn show_the_sound(&mut self, ui: &mut egui::Ui) {
        let why = self.keyboard_sound.why_silent().map(str::to_owned);
        let notes = self
            .keyboard_player
            .as_ref()
            .and_then(|player| player.notes_at_once());
        if why.is_none() && notes.is_none() {
            // The controls after these lines keep their names for egui, and so the focus.
            ui.skip_ahead_auto_ids(1);
            return;
        }
        ui.scope(|ui| {
            if let Some(why) = why {
                ui.colored_label(theme::RED_TEXT, why);
                if self.keyboard_sound.has_failed() && ui.button(speech::RETRY_INSTRUMENT).clicked()
                {
                    let said = self.keyboard_sound.retry();
                    // The Retry that had the focus goes.
                    self.keyboard.focus_the_piano();
                    self.report_after_the_name(said);
                }
            }
            if let Some(notes) = notes {
                ui.label(
                    RichText::new(speech::notes_at_once(notes))
                        .small()
                        .color(theme::MUTED),
                );
            }
        });
    }

    fn follow_the_sound(
        &mut self,
        state: Option<&LiveState>,
        struck: Option<crate::live_sound::StruckBy>,
    ) {
        if let Some(said) = self.keyboard_sound.follow(state, struck) {
            self.report(said);
        }
    }

    pub(super) fn keyboard_panel(&mut self, ui: &mut egui::Ui) {
        if !self.prepare_keyboard(ui) {
            return;
        }
        let index = self.roll.selected_track;
        let track_name = self.project.tracks[index].name.clone();
        let Some(mut lab) = self.patch_lab.take() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            keyboard::letters_switch(ui, &mut self.keyboard);
            theme::label(ui, format!("TRACK {:02}  /  {}", index + 1, track_name));
            if crate::platform::shows(ui.ctx(), Shown::View(View::Synth))
                && ui.button("Edit / save synth patch").clicked()
            {
                self.select_view(View::Synth);
            }
            ui.label(
                RichText::new("XY pads and knob modulate live without changing base defaults")
                    .small()
                    .color(theme::MUTED),
            );
        });
        self.show_the_sound(ui);
        let bend_range = self
            .project
            .instrument_for_track(index)
            .unwrap()
            .pitch_bend_range_semitones;
        let behind_a_question = self.question_holds_the_application();
        let said = keyboard::show(
            ui,
            &mut lab.patch,
            &mut self.keyboard,
            &self.keyboard_badge,
            bend_range,
            Surroundings {
                announcer: &mut self.announcer,
                behind_a_popup: self.frame_began_behind_a_popup,
                behind_a_question,
            },
        );
        if let Some(said) = said {
            self.report(said);
        }
        self.play_the_keyboard(&lab.patch, PatchIs::Played);
        self.patch_lab = Some(lab);
    }

    /// The keyboard under the Synth view, drawn before the patch above it, for
    /// [`Self::hear_the_compact_keyboard`] once that is drawn too.
    pub(super) fn compact_keyboard(&mut self, ui: &mut egui::Ui) -> keyboard::Unplayed {
        let behind_a_question = self.question_holds_the_application();
        keyboard::show_compact(
            ui,
            &mut self.keyboard,
            Surroundings {
                announcer: &mut self.announcer,
                behind_a_popup: self.frame_began_behind_a_popup,
                behind_a_question,
            },
        )
    }

    pub(super) fn hear_the_compact_keyboard(
        &mut self,
        ui: &egui::Ui,
        unplayed: keyboard::Unplayed,
    ) {
        if let Some(said) = unplayed.play(ui, &mut self.keyboard) {
            self.report(said);
        }
    }

    pub(super) fn play_the_compact_keyboard(&mut self, patch: &evil_synth::Patch) {
        self.play_the_keyboard(patch, PatchIs::Edited);
    }

    fn keyboard_live_controls(
        &self,
        patch: &evil_synth::Patch,
        performance_values: [f32; evil_synth::PERFORMANCE_SOURCE_COUNT],
    ) -> Option<evil_synth::LiveControls> {
        let index = self.roll.selected_track;
        let instrument = self.project.instrument_for_track(index).ok()?;
        Some(evil_synth::LiveControls {
            bend: self.keyboard.bend(),
            bend_range_semitones: instrument.pitch_bend_range_semitones,
            gain: if self.project.tracks[index].muted {
                0.0
            } else {
                instrument.gain * self.project.master_gain
            },
            pan: instrument.pan,
            tempo_bpm: self.project.tempo_bpm,
            song_beat: self.song_playhead_tick() as f64 / f64::from(self.project.ticks_per_quarter),
            filter: patch.filter.clone(),
            waveshaper: patch.waveshaper.clone(),
            delay: patch.delay.clone(),
            inserts: instrument.inserts.clone(),
            performance_values: Some(performance_values),
        })
    }

    /// Plays the notes made since the last frame, then gives a take the ones the instrument took:
    /// it holds what sounded.
    fn play_the_keyboard(&mut self, patch: &evil_synth::Patch, patch_is: PatchIs) {
        let performance_values = patch.effective_performance_values();
        let Some(controls) = self.keyboard_live_controls(patch, performance_values) else {
            return;
        };
        if self
            .keyboard_player
            .as_ref()
            .is_some_and(|player| player.sample_rate() != patch.sample_rate)
        {
            self.end_the_instrument();
        }
        let made = self.keyboard.take_made();
        let notes = made
            .iter()
            .filter_map(|(made, _)| match *made {
                Made::Note(note) => Some(note),
                Made::ForTheTake(_) | Made::CameToRest(_) => None,
            })
            .collect();
        let struck = self.keyboard.struck_by(&made);
        let state = self.send_to_the_instrument(patch, patch_is, controls, notes);
        let heard = matches!(state, Ok(Some(LiveState::Ready)));
        self.record_made(&made, heard);
        let state = match state {
            Ok(state) => state,
            Err(sentence) => return self.keyboard_failed(sentence),
        };
        if !heard {
            self.keyboard.were_not_heard(&made);
            if self.keyboard_sound.was_playing() {
                // What was held is let go, and stays silent until it is struck again.
                self.record_note_events(&[NoteEvent::Panic]);
                self.keyboard.silence();
            }
        }
        self.follow_the_sound(state.as_ref(), struck);
        let refused = self
            .keyboard_player
            .as_mut()
            .and_then(|player| player.take_refused_change());
        if let Some(refused) = refused {
            self.report(match refused {
                LiveRefusal::SamplesTooLarge => speech::SAMPLES_TOO_LARGE.to_owned(),
                LiveRefusal::Because(reason) => speech::audio_not_updated(&reason),
            });
        }
    }

    /// Sends the notes to the instrument, starting one for the first note or, where it takes a
    /// while to come up, for the view. Gives its state, which is Ready when it took the notes,
    /// none when there is no instrument, or says why there can be none.
    fn send_to_the_instrument(
        &mut self,
        patch: &evil_synth::Patch,
        patch_is: PatchIs,
        controls: evil_synth::LiveControls,
        mut notes: Vec<NoteEvent>,
    ) -> Result<Option<LiveState>, String> {
        let wanted = if self.live_output.starts_with_the_view() {
            !self.keyboard_sound.has_failed()
        } else {
            notes.iter().any(|note| matches!(note, NoteEvent::On(..)))
        };
        if self.keyboard_player.is_none() && wanted {
            let started = self.live_output.start(patch, &controls);
            self.keyboard_player =
                Some(started.map_err(|error| speech::audio_not_started(&error))?);
        }
        let Some(player) = &mut self.keyboard_player else {
            return Ok(None);
        };
        let state = player.state();
        if let LiveState::Failed(reason) = &state {
            return Err(speech::audio_not_started(reason));
        }
        match state {
            LiveState::Ready => {}
            // What it was playing as it fell asleep must not go on once it wakes.
            LiveState::Suspended => notes.retain(|note| *note == NoteEvent::Panic),
            _ => notes.clear(),
        }
        let sustain = self.keyboard.sustain();
        match patch_is {
            PatchIs::Played => player.update_performance_only(
                patch.effective_performance_values(),
                controls,
                sustain,
                notes,
            ),
            PatchIs::Edited => player.update(patch, controls, sustain, notes),
        }
        .map_err(|error| speech::audio_not_updated(&error))?;
        Ok(Some(state))
    }

    /// Ends the instrument, so releases cannot be lost behind the failure, and says why. What is
    /// held stays silent until it is let go, so a key held down asks for no new instrument, and
    /// the failure is said once a press.
    fn keyboard_failed(&mut self, sentence: String) {
        if self.live_output.starts_with_the_view() {
            self.keyboard_sound.failed(sentence.clone());
        }
        self.report(sentence);
        self.keyboard_player = None;
        self.keyboard.silence();
        let made = self.keyboard.take_made();
        self.record_made(&made, false);
    }
}

/// What plays live unless a front end hands over its own.
pub(super) fn default_live_output() -> Box<dyn LiveOutput> {
    Box::new(crate::live_player::DeviceLiveOutput)
}

/// The instrument that plays, once one has been started.
pub(super) type KeyboardPlayer = Option<Box<dyn LiveInstrument>>;

#[cfg(test)]
mod tests;
