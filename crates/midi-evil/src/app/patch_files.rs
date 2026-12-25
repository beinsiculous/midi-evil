//! The Synth view's files on the desktop: a patch opened as a draft, a sound loaded into it, and a
//! draft saved and given to its track, each by a dialog that stops the frame. Where files are kept
//! elsewhere the same commands are `files_elsewhere/patches.rs`'s.

use super::*;
use crate::patch_lab::LoadInto;
use crate::speech::synth as said;

impl StudioApp {
    pub(super) fn save_patch_lab(&mut self, lab: &mut PatchLab) {
        if self.instrument_resolution_in_progress() {
            self.report_source_write_refusal("a patch");
            return;
        }
        if lab.track_index >= self.project.tracks.len() {
            self.report(said::ITS_TRACK_IS_GONE);
            return;
        }
        let Some(output) = self
            .file_dialog()
            .add_filter("Synth patch", &["json"])
            .set_file_name(lab.save_file_name())
            .save_file()
        else {
            self.report(said::NOT_SAVED);
            return;
        };
        self.save_patch_lab_to(lab, output);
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
            self.report(said::NOTHING_OPENED);
            return;
        };
        self.load_patch_draft_from(path);
    }

    /// Asks for a sound file and loads it into the draft, giving what that came to.
    pub(super) fn load_a_sound(&mut self, lab: &mut PatchLab, into: LoadInto) -> String {
        let kind = crate::files_elsewhere::FileKind::Audio;
        match self
            .file_dialog()
            .add_filter(kind.description(), kind.extensions())
            .pick_file()
        {
            None => said::NOTHING_LOADED.to_owned(),
            Some(path) => load_a_sound_from(lab, into, &path),
        }
    }

    /// The browser has no file system, and its dialogs choose nothing: these are never reached there.
    #[cfg(target_arch = "wasm32")]
    fn save_patch_lab_to(&mut self, _lab: &mut PatchLab, _output: PathBuf) {}
    #[cfg(target_arch = "wasm32")]
    fn load_patch_draft_from(&mut self, _path: PathBuf) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn save_patch_lab_to(&mut self, lab: &mut PatchLab, output: PathBuf) {
        // The edits, also while they are kept aside for a comparison.
        let written = lab.edited_patch().clone();
        let json = match written.to_json_pretty() {
            Ok(json) => json,
            Err(error) => {
                self.report(said::not_saved(&error.to_string()));
                return;
            }
        };
        if let Err(error) = evil_project::atomic_write(&output, json.as_bytes()) {
            self.report(said::not_saved(&error.to_string()));
            return;
        }
        let patch_base = self.patch_base();
        let reference = portable_file_reference(&output, patch_base);
        let instrument = match self.project.instrument_for_track_mut(lab.track_index) {
            Ok(instrument) => instrument,
            Err(error) => {
                self.report(said::not_saved(&error.to_string()));
                return;
            }
        };
        instrument.source = InstrumentSource::Synth {
            patch: reference.clone(),
        };
        instrument.apply_patch_metadata(&written);
        self.keyboard_binding = Some((lab.track_index, reference.clone()));
        self.sounds.remember(crate::instruments::Sound {
            name: written.name.clone(),
            ..crate::instruments::Sound::file(&output, crate::instruments::SoundKind::Synth)
        });
        lab.mark_written(written, reference);
        self.dirty = true;
        let file = output
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let track = self.project.tracks[lab.track_index].name.clone();
        self.report(said::saved(&file, &track));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn load_patch_draft_from(&mut self, path: PathBuf) {
        use super::draft_loss::LosesADraft;
        use crate::instruments::{Sound, SoundKind};

        let patch = match evil_render::load_patch_file(&path) {
            Ok(patch) => patch,
            Err(error) => {
                self.report(said::patch_not_opened(&error.to_string()));
                return;
            }
        };
        let sound = Sound {
            name: patch.name.clone(),
            ..Sound::file(&path, SoundKind::Synth)
        };
        if !self.can_replace_sound(LosesADraft::AssignSound(sound.clone())) {
            self.report(said::KEPT_THE_DRAFT);
            return;
        }
        self.sounds.remember(sound);
        let name = patch.name.clone();
        self.patch_lab = Some(PatchLab::draft(
            patch,
            path.to_string_lossy().into_owned(),
            self.roll.selected_track,
        ));
        let track = self.project.tracks[self.roll.selected_track].name.clone();
        self.report(said::patch_opened(&name, &track));
    }
}

#[cfg(target_arch = "wasm32")]
fn load_a_sound_from(_lab: &mut PatchLab, _into: LoadInto, _path: &std::path::Path) -> String {
    said::NOTHING_LOADED.to_owned()
}

#[cfg(not(target_arch = "wasm32"))]
fn load_a_sound_from(lab: &mut PatchLab, into: LoadInto, path: &std::path::Path) -> String {
    use crate::speech::synth::WhichDraft;

    let sample = match evil_synth::SampleOscillator::read(path) {
        Ok(sample) => sample,
        Err(error) => {
            return match into {
                LoadInto::Oscillator(index) => said::sample_not_loaded(index, &error.to_string()),
                LoadInto::Zone { place, .. } => said::zone_not_loaded(place, &error.to_string()),
            };
        }
    };
    let name = sample.name.clone();
    // Nothing is read or edited while the dialog is open, so what the button was for is there.
    if let Some(with) = lab.with_sample(into, sample) {
        lab.take(with);
    }
    match into {
        LoadInto::Oscillator(index) => said::sample_loaded(&name, index, WhichDraft::Shown),
        LoadInto::Zone { place, .. } => said::zone_loaded(&name, place, WhichDraft::Shown),
    }
}
