use super::bank_loss::LosesTheBank;
use super::*;
use crate::accessibility::{Accessible, Refusable};
use crate::controls::{ListItems, ShowList};
use crate::instruments::{Collection, LoadedSound, Sound, cycle};
use crate::key_help::{self, AppCommand};
use crate::speech::sounds as said;
use crate::speech::{self, Unavailable};

impl StudioApp {
    pub(super) fn selected_sound(&self) -> Option<Sound> {
        self.project
            .instrument_for_track(self.roll.selected_track)
            .ok()
            .map(|instrument| Sound::from_source(&instrument.source, self.sound_base()))
    }

    /// Whether `command` may replace the selected track's sound and lose its unsaved draft.
    pub(super) fn can_replace_sound(&mut self, command: LosesTheBank) -> bool {
        if !self.structural_edit_allowed() {
            return false;
        }
        if self.platform().keeps_files_elsewhere() {
            return self.may_lose_the_bank(command);
        }
        self.confirm_sound_discard(self.has_a_synth_draft())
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

    /// From Pads to where the selected synth is edited, or played where nothing edits it.
    pub(super) fn leave_the_pads_for_a_synth(&mut self) {
        if self.view() == View::Pads && !self.select_view(View::Synth) {
            self.select_view(View::Keyboard);
        }
    }

    /// A synth track is never shown in Pads, nor a drum kit in Synth or Keyboard.
    pub(super) fn keep_view_with_sound_kind(&mut self) {
        if let Some(sound) = self.selected_sound() {
            match sound.kind {
                crate::instruments::SoundKind::Synth => self.leave_the_pads_for_a_synth(),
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
        self.keyboard_patch.let_go();
        self.beats.let_the_bank_go();
        self.invalidate_beats_link();
    }

    pub(super) fn load_sound_files(&mut self) {
        let Some(current) = self.selected_sound() else {
            return;
        };
        if !self.structural_edit_allowed() {
            return;
        }
        if self.platform().keeps_files_elsewhere() {
            self.load_files_elsewhere(current.kind);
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
        let outcome = match first {
            None => said::NOTHING_LOADED.to_owned(),
            Some(sound) => {
                self.sounds.query.clear();
                self.sounds.collection = Collection::User;
                if self.assign_sound(sound) {
                    said::loaded_and_assigned(count)
                } else {
                    said::loaded_into_the_library(count)
                }
            }
        };
        // The desktop names every failure after one "could not load", as it always has.
        let failures: Vec<String> = (!errors.is_empty())
            .then(|| format!("could not load {}", errors.join("; ")))
            .into_iter()
            .collect();
        self.report(said::load_outcome(&outcome, &failures));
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
        let sound = Sound {
            name: patch.name.clone(),
            ..Sound::file(&path, crate::instruments::SoundKind::Synth)
        };
        if !self.can_replace_sound(LosesTheBank::AssignSound(sound.clone())) {
            return;
        }
        self.sounds.remember(sound);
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
        if self.platform().keeps_files_elsewhere() && sound.user {
            if self
                .loaded_file_satisfying(sound.kind, &sound.reference)
                .is_none()
            {
                // The remedy's own full stop ends the sentence.
                self.report(format!(
                    "Could not load {}: {}",
                    sound.name,
                    said::not_loaded(&sound.reference)
                ));
                return false;
            }
            let track = self.roll.selected_track;
            return self.can_replace_sound(LosesTheBank::AssignSound(sound.clone()))
                && self.assign_loaded_file(track, &sound);
        }
        // Decode before touching the track or its draft: a missing file is recoverable.
        let loaded = match sound.load(self.instrument_sources().as_ref()) {
            Ok(loaded) => loaded,
            Err(error) => {
                self.report(format!("Could not load {}: {error}", sound.name));
                return false;
            }
        };
        let command = LosesTheBank::AssignSound(sound.clone());
        self.assign_loaded_sound(sound, loaded, command)
    }

    /// The library's choice of `sound`: assigned, and said with its place in the list.
    pub(super) fn assign_the_sound_chosen(&mut self, sound: Sound) {
        if self.assign_sound(sound) {
            let assigned = self.status.clone();
            match self.describe_selected_sound() {
                Some(place) => self.report(format!("{assigned}; {place}.")),
                None => self.report(assigned),
            }
        }
    }

    /// Assigns the loaded file that satisfies `sound`'s reference to `track_index`'s instrument,
    /// where files are kept elsewhere and nothing of a loaded file is in the application: no
    /// draft is made of it and nothing is loaded into the pads. The instrument's reference stays
    /// where the file already satisfies it, so a project keeps naming its folder; otherwise it
    /// becomes the file's bare name. A patch's program and sends are what its inspection found.
    /// The instrument's own draft is discarded with its sound, and no other's.
    pub(super) fn assign_loaded_file(&mut self, track_index: usize, sound: &Sound) -> bool {
        let kind = sound.kind.source_kind();
        let Some(loaded) = self
            .loaded_file_satisfying(sound.kind, &sound.reference)
            .cloned()
        else {
            return false;
        };
        let Ok(instrument) = self.project.instrument_for_track(track_index) else {
            return false;
        };
        let (current_kind, current_reference) =
            evil_render::instrument_reference(&instrument.source);
        let current_reference = current_reference.to_owned();
        if current_kind != kind || !self.structural_edit_allowed() {
            return false;
        }
        let satisfied = !self
            .files_broken(files_elsewhere::Broken::ReferenceRewrittenWhereSatisfied)
            && self
                .loaded_file_satisfying(sound.kind, &current_reference)
                .is_some_and(|current| current.held.number == loaded.held.number);
        let reference = if satisfied {
            current_reference
        } else {
            loaded.held.name.clone()
        };
        self.stop_preview();
        let assigned = self.project.tracks[track_index].instrument;
        let selected = self.project.tracks.get(self.roll.selected_track);
        if selected.is_some_and(|track| track.instrument == assigned) {
            self.discard_sound_drafts();
        }
        self.drafts.forget(assigned);
        let instrument = self.project.instrument_for_track_mut(track_index).unwrap();
        match &mut instrument.source {
            InstrumentSource::Synth { patch } => {
                *patch = reference;
                instrument.midi_program = loaded.inspected.midi_program;
                instrument.send_gains = loaded.inspected.send_gains;
            }
            InstrumentSource::DrumKit { kit, .. } => *kit = reference,
        }
        self.status = format!(
            "{} assigned to {}",
            loaded.inspected.name, self.project.tracks[track_index].name
        );
        self.sounds.remember(Sound {
            name: loaded.inspected.name,
            reference: loaded.held.name,
            kind: sound.kind,
            user: true,
        });
        self.dirty = true;
        true
    }

    /// The sounds Previous, Next and the library offer for `kind`. Where files are kept
    /// elsewhere, every reference one loaded file satisfies — the project's, however many, and
    /// the file's bare name — is one choice, under the name inside the file, at the place of the
    /// first of them: the selected track's own reference if it is one of them, so its sound is
    /// found where it is, otherwise the project's first, which is its identity of the sound.
    pub(super) fn sound_choices(&self, kind: crate::instruments::SoundKind) -> Vec<Sound> {
        let choices = self.sounds.choices(&self.project, self.sound_base(), kind);
        if !self.platform().keeps_files_elsewhere() {
            return choices;
        }
        let current = self.selected_sound().filter(|sound| sound.kind == kind);
        let is_current = |sound: &Sound| {
            current
                .as_ref()
                .is_some_and(|selected| selected.same_source(sound))
        };
        // Each choice kept, with the loaded file that satisfies it, if any.
        let mut kept: Vec<(Sound, Option<&files_elsewhere::LoadedFile>)> =
            Vec::with_capacity(choices.len());
        for sound in choices {
            let loaded = sound
                .user
                .then(|| self.loaded_file_satisfying(kind, &sound.reference))
                .flatten();
            let Some(loaded) = loaded else {
                kept.push((sound, None));
                continue;
            };
            let alias = kept
                .iter()
                .position(|(_, other)| {
                    other.is_some_and(|other| other.held.number == loaded.held.number)
                })
                .filter(|_| !self.files_broken(files_elsewhere::Broken::AliasesAreChoices));
            match alias {
                None => kept.push((sound, Some(loaded))),
                Some(place) => {
                    let standing = &kept[place].0;
                    let replaces = is_current(&sound)
                        || (!is_current(standing) && standing.reference == loaded.held.name);
                    if replaces {
                        kept[place].0 = sound;
                    }
                }
            }
        }
        kept.into_iter()
            .map(|(mut sound, loaded)| {
                if let Some(loaded) = loaded {
                    sound.name = loaded.inspected.name.clone();
                }
                sound
            })
            .collect()
    }

    /// Whether `sound` and `other` are one loaded file under two references.
    fn one_loaded_file(&self, sound: &Sound, other: &Sound) -> bool {
        if self.files_broken(files_elsewhere::Broken::AliasesAreChoices) {
            return false;
        }
        let held = |sound: &Sound| {
            sound
                .user
                .then(|| self.loaded_file_satisfying(sound.kind, &sound.reference))
                .flatten()
                .map(|loaded| loaded.held.number)
        };
        held(sound).is_some_and(|number| held(other) == Some(number))
    }

    /// Whether `sound` can be assigned: on the desktop, whether it loads; where files are kept
    /// elsewhere, whether it is a factory sound that loads or a file that is loaded.
    fn loadable(&self, sound: &Sound) -> Option<Option<LoadedSound>> {
        if self.platform().keeps_files_elsewhere() && sound.user {
            return self
                .loaded_file_satisfying(sound.kind, &sound.reference)
                .map(|_| None);
        }
        sound
            .load(self.instrument_sources().as_ref())
            .ok()
            .map(Some)
    }

    fn assign_loaded_sound(
        &mut self,
        sound: Sound,
        loaded: LoadedSound,
        command: LosesTheBank,
    ) -> bool {
        if !self.can_replace_sound(command) {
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
        let choices = self.sound_choices(current.kind);
        let mut cursor = current.clone();
        let mut skipped = 0;
        for _ in 0..choices.len() {
            let Some(sound) = cycle(&choices, &cursor, backwards) else {
                break;
            };
            cursor = sound.clone();
            if sound.same_source(&current) || self.one_loaded_file(sound, &current) {
                continue;
            }
            match self.loadable(sound) {
                Some(loaded) => {
                    let command = LosesTheBank::CycleSound { backwards };
                    let assigned = match loaded {
                        Some(loaded) => self.assign_loaded_sound(sound.clone(), loaded, command),
                        None => {
                            self.can_replace_sound(command)
                                && self.assign_loaded_file(self.roll.selected_track, sound)
                        }
                    };
                    if assigned {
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
                None => skipped += 1,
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
        let choices = self.sound_choices(current.kind);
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
        .on_hover_text(if self.platform().remembers_sounds() {
            "Load one or more instruments; remember them in your library"
        } else {
            crate::speech::sounds::BROWSER_LOAD_HOVER
        });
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
                        egui::ComboBox::from_id_salt("sound-track")
                            .width(135.0)
                            .selected_text(
                                self.project
                                    .tracks
                                    .get(selected_track)
                                    .map_or("Select track", |track| track.name.as_str()),
                            )
                            .show_list(ui, "Track whose sound is shown", "Tracks", |ui| {
                                for (index, track) in self.project.tracks.iter().enumerate() {
                                    ui.list_value(
                                        &mut next_track,
                                        index,
                                        format!("{:02}  {}", index + 1, track.name),
                                    );
                                }
                            });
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
                        let choices = self.sound_choices(current.kind);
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
