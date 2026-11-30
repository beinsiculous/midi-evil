use super::*;
use crate::accessibility::{Accessible, Refusable};
use crate::instruments::{Collection, LoadedSound, Sound, cycle};
use crate::key_help::{self, AppCommand};
use crate::speech::{self, Unavailable};

impl StudioApp {
    pub(super) fn selected_sound(&self) -> Option<Sound> {
        self.project
            .instrument_for_track(self.roll.selected_track)
            .ok()
            .map(|instrument| Sound::from_source(&instrument.source, self.sound_base()))
    }

    pub(super) fn can_replace_sound(&mut self) -> bool {
        if !self.structural_edit_allowed() {
            return false;
        }
        let synth_dirty = self
            .patch_lab
            .as_ref()
            .is_some_and(PatchLab::has_unsaved_changes);
        self.confirm_sound_discard(synth_dirty)
    }

    pub(super) fn confirm_sound_discard(&mut self, synth_dirty: bool) -> bool {
        if !synth_dirty && !self.beats.has_unsaved_changes() {
            return true;
        }
        self.stop_keyboard();
        self.beats.stop();
        self.dialogs.confirm(
            "Unsaved instrument edits",
            "Replace the current sound draft? Save it in Synth or Pads first to keep your edits.",
        )
    }

    /// The one place the selected track changes, from whichever control asks: refused, and
    /// said, during a take; the sound drafts follow at once. Returns whether the track is now
    /// the one asked for.
    pub(super) fn select_sound_track(&mut self, index: usize) -> bool {
        if index == self.roll.selected_track {
            return true;
        }
        if !self.structural_edit_allowed() {
            return false;
        }
        self.stop_keyboard();
        self.beats.stop();
        self.roll.select_track(index);
        self.sync_sound_drafts();
        self.keep_view_with_sound_kind();
        true
    }

    /// A synth track is never shown in Pads, nor a drum kit in Synth or Keyboard.
    pub(super) fn keep_view_with_sound_kind(&mut self) {
        if let Some(sound) = self.selected_sound() {
            match sound.kind {
                crate::instruments::SoundKind::Synth if self.view() == View::Pads => {
                    self.select_view(View::Synth);
                }
                crate::instruments::SoundKind::Kit
                    if matches!(self.view(), View::Synth | View::Keyboard) =>
                {
                    self.select_view(View::Pads);
                }
                _ => {}
            }
        }
    }

    pub(super) fn discard_sound_drafts(&mut self) {
        self.stop_keyboard();
        self.patch_lab = None;
        self.beats.discard_draft();
        self.invalidate_beats_link();
    }

    pub(super) fn load_sound_files(&mut self) {
        let Some(current) = self.selected_sound() else {
            return;
        };
        if !self.structural_edit_allowed() {
            return;
        }
        let paths = self
            .file_dialog()
            .add_filter(current.kind.label(), &[current.kind.extension()])
            .pick_files()
            .unwrap_or_default();
        self.load_sound_paths(&paths, current.kind);
    }

    /// Remembers the sounds the dialog picked and assigns the first to the selected track,
    /// reporting what this load came to and nothing older.
    pub(super) fn load_sound_paths(
        &mut self,
        paths: &[PathBuf],
        kind: crate::instruments::SoundKind,
    ) {
        let mut first = None;
        let mut errors = Vec::new();
        let mut count = 0;
        for path in paths {
            let mut sound = Sound::file(path, kind);
            match sound.load(self.instrument_sources().as_ref()) {
                Ok(loaded) => {
                    sound.name = match loaded {
                        LoadedSound::Synth(patch) => patch.name,
                        LoadedSound::Kit(kit) => kit.name,
                    };
                    self.sounds.remember(sound.clone());
                    first.get_or_insert(sound);
                    count += 1;
                }
                Err(error) => errors.push(format!("{}: {error}", path.display())),
            }
        }
        let mut outcome = match first {
            None => "Nothing loaded".to_owned(),
            Some(sound) => {
                self.sounds.query.clear();
                self.sounds.collection = Collection::User;
                if self.assign_sound(sound) {
                    format!(
                        "Loaded {count} user instrument(s); Previous / Next cycles your library"
                    )
                } else {
                    format!(
                        "Loaded {count} user instrument(s) into your library; the track's sound \
                         is unchanged"
                    )
                }
            }
        };
        if !errors.is_empty() {
            outcome.push_str(&format!("; could not load {}", errors.join("; ")));
        }
        self.report(format!("{outcome}."));
    }

    pub(super) fn load_patch_draft(&mut self) {
        if !self.structural_edit_allowed() {
            return;
        }
        let Some(path) = self
            .file_dialog()
            .add_filter("Synth patch", &["json"])
            .pick_file()
        else {
            return;
        };
        self.load_patch_draft_from(path);
    }

    /// The browser has no file system, and its dialogs choose nothing, so no patch is opened there.
    #[cfg(target_arch = "wasm32")]
    fn load_patch_draft_from(&mut self, _path: PathBuf) {}

    #[cfg(not(target_arch = "wasm32"))]
    fn load_patch_draft_from(&mut self, path: PathBuf) {
        let patch = match evil_render::load_patch_file(&path) {
            Ok(patch) => patch,
            Err(error) => {
                self.status = format!("Could not load patch: {error}");
                return;
            }
        };
        if !self.can_replace_sound() {
            return;
        }
        self.sounds.remember(Sound {
            name: patch.name.clone(),
            ..Sound::file(&path, crate::instruments::SoundKind::Synth)
        });
        self.patch_lab = Some(PatchLab::draft(
            patch,
            path.to_string_lossy().into_owned(),
            self.roll.selected_track,
        ));
        self.status = "Patch opened as a draft; Save & assign updates the song".into();
    }

    pub(super) fn assign_sound(&mut self, sound: Sound) -> bool {
        if self
            .selected_sound()
            .is_none_or(|current| current.kind != sound.kind)
            || !self.structural_edit_allowed()
        {
            return false;
        }
        // Decode before touching the track or its draft: a missing file is recoverable.
        let loaded = match sound.load(self.instrument_sources().as_ref()) {
            Ok(loaded) => loaded,
            Err(error) => {
                self.report(format!("Could not load {}: {error}", sound.name));
                return false;
            }
        };
        self.assign_loaded_sound(sound, loaded)
    }

    fn assign_loaded_sound(&mut self, sound: Sound, loaded: LoadedSound) -> bool {
        if !self.can_replace_sound() {
            return false;
        }
        self.stop_preview();
        self.discard_sound_drafts();
        let track_index = self.roll.selected_track;
        let reference = sound.path().map_or_else(
            || sound.reference.clone(),
            |path| portable_file_reference(&path, self.patch_base()),
        );
        let instrument = self.project.instrument_for_track_mut(track_index).unwrap();
        match loaded {
            LoadedSound::Synth(patch) => {
                instrument.source = InstrumentSource::Synth {
                    patch: reference.clone(),
                };
                instrument.apply_patch_metadata(&patch);
                let file_name = if sound.user {
                    reference.clone()
                } else {
                    format!("{reference}-custom.json")
                };
                self.patch_lab = Some(PatchLab::new(*patch, file_name, track_index));
                self.keyboard_binding = Some((track_index, reference));
            }
            LoadedSound::Kit(kit) => {
                // A different kit does not change the notes that address its pads.
                if let InstrumentSource::DrumKit { kit: source, .. } = &mut instrument.source {
                    *source = reference.clone();
                }
                self.beats.load_instrument(*kit, sound.path(), track_index);
                self.beats_binding = Some((track_index, reference));
            }
        }
        self.status = format!(
            "{} assigned to {}",
            sound.name, self.project.tracks[track_index].name
        );
        self.sounds.remember(sound);
        self.dirty = true;
        true
    }

    pub(super) fn cycle_sound(&mut self, backwards: bool) {
        let Some(current) = self.selected_sound() else {
            return;
        };
        let choices = self
            .sounds
            .choices(&self.project, self.sound_base(), current.kind);
        let mut cursor = current.clone();
        let mut skipped = 0;
        for _ in 0..choices.len() {
            let Some(sound) = cycle(&choices, &cursor, backwards) else {
                break;
            };
            cursor = sound.clone();
            if sound.same_source(&current) {
                continue;
            }
            match sound.load(self.instrument_sources().as_ref()) {
                Ok(loaded) => {
                    if self.assign_loaded_sound(sound.clone(), loaded) {
                        let mut text = self
                            .describe_selected_sound()
                            .unwrap_or_else(|| self.status.clone());
                        if skipped > 0 {
                            text.push_str(&format!(" · skipped {skipped} unavailable sound(s)"));
                        }
                        self.report(text);
                    }
                    return;
                }
                Err(_) => skipped += 1,
            }
        }
        self.report(if skipped > 0 {
            format!(
                "No other loadable sound; {skipped} unavailable file(s). Load files or remove them from the library."
            )
        } else {
            speech::unavailable_reason(Unavailable::NoOtherSound).to_owned()
        });
    }

    /// Which sound the selected track has and where it is in the list Previous and Next walk,
    /// for the sound bar's name and for the announcement after a cycle.
    pub(super) fn describe_selected_sound(&self) -> Option<String> {
        let current = self.selected_sound()?;
        let choices = self
            .sounds
            .choices(&self.project, self.sound_base(), current.kind);
        let position = choices.iter().position(|sound| sound.same_source(&current));
        let name = position.map_or(current.name.as_str(), |index| choices[index].name.as_str());
        Some(speech::describe_sound(
            name,
            position,
            choices.len(),
            current.kind.label(),
        ))
    }

    fn load_files_button(&mut self, ui: &mut egui::Ui, recording: bool) {
        let load = Refusable::add(
            ui,
            recording.then_some(Unavailable::WhileRecording),
            egui::Button::new("Load files…"),
        )
        .on_hover_text("Load one or more instruments; remember them in your library");
        if load.clicked() {
            self.load_sound_files();
        }
        self.report_refusal(&load);
    }

    pub(super) fn sound_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("sound-bar")
            .frame(
                theme::panel()
                    .fill(theme::BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                crate::regions::group(ui, crate::regions::Region::Toolbar, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        theme::label(ui, "SOUND");
                        let selected_track = self.roll.selected_track;
                        let mut next_track = selected_track;
                        let sound_track = egui::ComboBox::from_id_salt("sound-track")
                            .width(135.0)
                            .selected_text(
                                self.project
                                    .tracks
                                    .get(selected_track)
                                    .map_or("Select track", |track| track.name.as_str()),
                            )
                            .show_ui(ui, |ui| {
                                for (index, track) in self.project.tracks.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut next_track,
                                        index,
                                        format!("{:02}  {}", index + 1, track.name),
                                    );
                                }
                            });
                        let sound_track = sound_track.response.named("Track whose sound is shown");
                        crate::accessibility::name_menu(ui.ctx(), &sound_track, "Tracks");
                        if next_track != selected_track {
                            self.select_sound_track(next_track);
                        }
                        let add_menu = ui.menu_button("+ Track", |ui| {
                            let refused = self.structure_refused();
                            let synth =
                                Refusable::add(ui, refused, egui::Button::new("Synth track"));
                            if synth.clicked() {
                                ui.close();
                                self.add_track();
                            }
                            self.report_refusal(&synth);
                            let drum = Refusable::add(ui, refused, egui::Button::new("Drum track"));
                            if drum.clicked() {
                                ui.close();
                                self.add_drum_track();
                            }
                            self.report_refusal(&drum);
                        });
                        crate::accessibility::name_menu(
                            ui.ctx(),
                            &add_menu.response,
                            "+ Track menu",
                        );
                        let Some(current) = self.selected_sound() else {
                            ui.label("Add a synth or drum track to load sounds.");
                            return;
                        };
                        let choices =
                            self.sounds
                                .choices(&self.project, self.sound_base(), current.kind);
                        let recording = self.recorder.is_some();
                        let no_other = !choices.iter().any(|sound| !sound.same_source(&current));
                        let cycle_refused = [
                            (recording, Unavailable::WhileRecording),
                            (no_other, Unavailable::NoOtherSound),
                        ]
                        .into_iter()
                        .find_map(|(holds, reason)| holds.then_some(reason));
                        let platform = crate::platform::of(ui.ctx());
                        let previous =
                            Refusable::add(ui, cycle_refused, egui::Button::new("‹ Previous"))
                                .on_hover_text(key_help::hover_text(
                                    "Previous sound in the filtered library",
                                    AppCommand::PreviousSound,
                                    egui::Key::ArrowLeft,
                                    platform,
                                ))
                                .named("Previous sound");
                        if previous.clicked() {
                            self.cycle_sound(true);
                        }
                        self.report_refusal(&previous);
                        let name = choices
                            .iter()
                            .find(|sound| sound.same_source(&current))
                            .map_or(current.name.as_str(), |sound| sound.name.as_str());
                        let described = self.describe_selected_sound().unwrap_or_default();
                        if ui
                            .add_sized(
                                [180.0, 30.0],
                                egui::Button::new(
                                    RichText::new(format!("{name}…")).color(theme::IVORY),
                                )
                                .truncate(),
                            )
                            .on_hover_text(format!(
                                "Browse {} sounds\n{}",
                                current.kind.label(),
                                current.reference
                            ))
                            .named(format!("Sound: {described}; opens the sound library"))
                            .clicked()
                        {
                            if self.sounds.open {
                                self.sounds.open = false;
                                self.report("The Sound library window is closed.");
                            } else {
                                self.open_sound_library();
                            }
                        }
                        let next = Refusable::add(ui, cycle_refused, egui::Button::new("Next ›"))
                            .on_hover_text(key_help::hover_text(
                                "Next sound in the filtered library",
                                AppCommand::NextSound,
                                egui::Key::ArrowRight,
                                platform,
                            ))
                            .named("Next sound");
                        if next.clicked() {
                            self.cycle_sound(false);
                        }
                        self.report_refusal(&next);
                        if crate::platform::shows(ui.ctx(), crate::platform::Shown::LoadSoundFiles)
                        {
                            self.load_files_button(ui, recording);
                        }
                        theme::label(
                            ui,
                            format!("{} · {} sounds", current.kind.label(), choices.len()),
                        );
                        if self.recorder.is_some() {
                            ui.label("Finish take to change sounds");
                        }
                    });
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instruments::SoundKind;

    #[test]
    fn cycling_skips_missing_files_and_wraps_without_changing_track_settings() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        let directory = tempfile::tempdir().unwrap();
        let first = Sound::file(&directory.path().join("first.json"), SoundKind::Synth);
        let missing = Sound::file(&directory.path().join("missing.json"), SoundKind::Synth);
        let last = Sound::file(&directory.path().join("last.json"), SoundKind::Synth);
        for sound in [&first, &last] {
            std::fs::write(
                &sound.reference,
                evil_synth::Patch::default().to_json_pretty().unwrap(),
            )
            .unwrap();
        }
        for sound in [&first, &missing, &last] {
            app.sounds.remember(sound.clone());
        }
        app.sounds.collection = Collection::User;
        let instrument = app.project.instrument_for_track_mut(0).unwrap();
        instrument.gain = 0.42;
        instrument.pan = -0.3;
        assert!(app.assign_sound(first.clone()));
        app.cycle_sound(false);
        assert!(app.selected_sound().unwrap().same_source(&last));
        assert!(app.status.contains("skipped 1"));
        assert_eq!(app.project.instrument_for_track(0).unwrap().gain, 0.42);
        assert_eq!(app.project.instrument_for_track(0).unwrap().pan, -0.3);
        app.cycle_sound(false);
        assert!(app.selected_sound().unwrap().same_source(&first));
        app.sounds.forget(&missing);
        assert!(!app.sounds.is_remembered(&missing));
    }

    #[test]
    fn assigning_a_synth_applies_preset_send_defaults_and_preserves_channel_trim() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("send-preset.json");
        let patch = evil_synth::Patch {
            midi_program: Some(42),
            send_gains: [0.25, 0.75],
            ..evil_synth::Patch::default()
        };
        std::fs::write(&path, patch.to_json_pretty().unwrap()).unwrap();
        let instrument = app.project.instrument_for_track_mut(0).unwrap();
        instrument.gain = 0.4;
        instrument.pan = -0.3;

        assert!(app.assign_sound(Sound::file(&path, SoundKind::Synth)));
        let instrument = app.project.instrument_for_track(0).unwrap();
        assert_eq!(instrument.send_gains, [0.25, 0.75]);
        assert_eq!(instrument.midi_program, Some(42));
        assert_eq!(instrument.gain, 0.4);
        assert_eq!(instrument.pan, -0.3);
    }

    #[test]
    fn invalid_sound_keeps_the_assigned_instrument_and_its_unsaved_draft() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        assert!(app.open_patch_lab());
        app.patch_lab.as_mut().unwrap().patch.name = "Keep this draft".into();
        let project = app.project.clone();
        let directory = tempfile::tempdir().unwrap();
        assert!(!app.assign_sound(Sound::file(
            &directory.path().join("absent.json"),
            SoundKind::Synth
        )));
        assert_eq!(app.project, project);
        assert_eq!(
            app.patch_lab.as_ref().unwrap().patch.name,
            "Keep this draft"
        );
    }
}
