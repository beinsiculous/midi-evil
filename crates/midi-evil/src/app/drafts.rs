use super::draft_loss::LosesADraft;
use super::*;
use crate::beats::BankState;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct SoundDrafts {
    synths: HashMap<usize, PatchLab>,
    kits: HashMap<usize, crate::beats::BeatsDraft>,
    synth_owner: Option<usize>,
    kit_owner: Option<usize>,
}

impl SoundDrafts {
    /// The instrument of the bank in the Pads view: the selected drum track's.
    pub(super) fn kit_owner(&self) -> Option<usize> {
        self.kit_owner
    }

    /// The instrument of the patch in hand: the selected synth track's.
    pub(super) fn synth_owner(&self) -> Option<usize> {
        self.synth_owner
    }

    /// Puts `lab` in place of the draft kept for `instrument`.
    pub(super) fn replace_synth(&mut self, instrument: usize, lab: PatchLab) {
        self.synths.insert(instrument, lab);
    }

    pub(super) fn parks(&self, instrument: usize) -> bool {
        self.synths.contains_key(&instrument) || self.kits.contains_key(&instrument)
    }

    pub(super) fn forget(&mut self, instrument: usize) {
        self.synths.remove(&instrument);
        self.kits.remove(&instrument);
    }

    /// A bank kept for its track was written as it was at `written`: with no edit since, its file
    /// is all of it, and it is kept no longer.
    pub(super) fn bank_written(&mut self, written: BankState, file_name: &str, name: &str) {
        self.kits
            .retain(|_, draft| draft.unsaved_after(written, file_name, name));
    }

    pub(super) fn parked_synths(&mut self) -> impl Iterator<Item = &mut PatchLab> {
        self.synths.values_mut()
    }

    /// The instrument the synth draft with this number is kept for, if it is.
    pub(super) fn instrument_of_a_parked_synth(&self, number: u64) -> Option<usize> {
        self.synths
            .iter()
            .find(|(_, lab)| lab.number() == number)
            .map(|(instrument, _)| *instrument)
    }

    #[cfg(test)]
    pub(super) fn keeps_no_synth(&self) -> bool {
        self.synths.is_empty()
    }
}

impl StudioApp {
    /// Instruments keep their indices when tracks move; drafts follow the instrument.
    pub(super) fn sync_sound_drafts(&mut self) {
        let track_index = self.roll.selected_track;
        let selected = self
            .project
            .tracks
            .get(track_index)
            .map(|track| track.instrument);
        let synth = selected.filter(|index| {
            matches!(
                self.project.instruments[*index].source,
                InstrumentSource::Synth { .. }
            )
        });
        let kit = selected.filter(|index| {
            matches!(
                self.project.instruments[*index].source,
                InstrumentSource::DrumKit { .. }
            )
        });
        let awaited = self.drafts_awaited();
        if self.drafts.synth_owner != synth {
            self.stop_keyboard();
            if let Some(lab) = self.patch_lab.take()
                && let Some(owner) = self.drafts.synth_owner
                && (lab.is_worth_keeping() || awaited.contains(&lab.number()))
            {
                self.drafts.synths.insert(owner, lab);
            }
            self.patch_lab = synth.and_then(|owner| self.drafts.synths.remove(&owner));
            // The file the draft is of, and not the last track's, says whether its track plays
            // another sound by now.
            self.keyboard_patch
                .hold(self.patch_lab.as_ref().and_then(|lab| lab.loaded_from));
            self.drafts.synth_owner = synth;
        }
        // One with nothing to lose is kept for the section or the file it awaits, and no longer.
        self.drafts
            .synths
            .retain(|_, lab| lab.is_worth_keeping() || awaited.contains(&lab.number()));
        if let Some(lab) = &mut self.patch_lab {
            lab.track_index = track_index;
        }
        if self.drafts.kit_owner != kit {
            if let Some(owner) = self.drafts.kit_owner
                && let Some(draft) = self.beats.take_draft()
            {
                self.drafts.kits.insert(owner, draft);
            }
            self.invalidate_beats_link();
            self.beats.discard_draft();
            if let Some(owner) = kit
                && let Some(draft) = self.drafts.kits.remove(&owner)
            {
                self.beats.restore_draft(draft, track_index);
                if let InstrumentSource::DrumKit { kit, .. } =
                    &self.project.instruments[owner].source
                {
                    self.beats_binding = Some((track_index, kit.clone()));
                }
            }
            self.drafts.kit_owner = kit;
        }
        if kit.is_some() {
            self.beats.relink_track(track_index);
        }
    }

    /// Whether the patch in hand is work that can be lost.
    pub(super) fn has_a_synth_draft(&self) -> bool {
        self.patch_lab
            .as_ref()
            .is_some_and(PatchLab::has_unsaved_changes)
    }

    pub(super) fn has_sound_drafts(&self) -> bool {
        self.has_synth_drafts() || self.has_unsaved_banks()
    }

    pub(super) fn has_unsaved_banks(&self) -> bool {
        self.beats.has_unsaved_changes() || !self.drafts.kits.is_empty()
    }

    /// Every synth draft something under way will answer to.
    fn drafts_awaited(&self) -> Vec<u64> {
        self.drafts_awaiting_a_section()
            .chain(self.files.drafts_awaiting_a_file())
            .collect()
    }

    /// Every synth draft not saved, and how often each had been edited.
    pub(super) fn unsaved_synths(&mut self) -> Vec<(u64, u64)> {
        self.patch_lab
            .iter_mut()
            .chain(self.drafts.synths.values_mut())
            .filter(|lab| lab.has_unsaved_changes())
            .map(|lab| (lab.number(), lab.count_edits()))
            .collect()
    }

    pub(super) fn has_synth_drafts(&self) -> bool {
        self.has_a_synth_draft()
            || self
                .drafts
                .synths
                .values()
                .any(PatchLab::has_unsaved_changes)
    }

    /// Every bank not saved: the one in the view, and each kept for its track.
    pub(super) fn unsaved_banks(&self) -> Vec<BankState> {
        let shown = self.beats.has_unsaved_changes().then(|| self.beats.state());
        shown
            .into_iter()
            .chain(self.drafts.kits.values().map(|draft| draft.state()))
            .collect()
    }

    pub(super) fn clear_all_sound_drafts(&mut self) {
        self.discard_sound_drafts();
        self.drafts = SoundDrafts::default();
    }

    /// Whether `change`, an undo or a redo, may discard the unsaved drafts.
    pub(super) fn confirm_history_change(&mut self, change: LosesADraft) -> bool {
        if self.platform().keeps_files_elsewhere() {
            return self.may_lose_a_draft(change);
        }
        if !self.has_sound_drafts() {
            return true;
        }
        self.stop_keyboard();
        self.beats.stop();
        self.dialogs.confirm(
            "Unsaved instrument drafts",
            "This undo or redo changes the project's instruments. Discard unsaved instrument drafts? Save them first to keep your edits.",
        )
    }

    pub(super) fn history_preserves_sound_drafts(&self, target: Option<&Project>) -> bool {
        target.is_some_and(|project| project.instruments == self.project.instruments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_undo_and_redo_preserve_active_and_parked_sound_drafts() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        assert!(app.open_patch_lab());
        app.patch_lab.as_mut().unwrap().patch.gain = 0.123;
        app.add_track();
        assert!(app.open_patch_lab());
        app.patch_lab.as_mut().unwrap().patch.gain = 0.456;
        app.history
            .record(app.project.clone(), app.editor_selection(), None);
        app.project.tracks[1]
            .notes
            .push(evil_project::Note::default());
        app.undo();
        assert!(app.project.tracks[1].notes.is_empty());
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.456);
        app.redo();
        assert_eq!(app.project.tracks[1].notes.len(), 1);
        app.select_sound_track(0);
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.123);
        let mut changed_sound = app.project.clone();
        changed_sound.instruments[0].source = InstrumentSource::Synth {
            patch: "bass".into(),
        };
        assert!(!app.history_preserves_sound_drafts(Some(&changed_sound)));
    }

    #[test]
    fn undo_during_the_first_recording_preserves_the_unsaved_patch() {
        use crate::recording::{Recorder, RecordingTarget};

        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        assert!(app.open_patch_lab());
        app.patch_lab.as_mut().unwrap().patch.gain = 0.123;
        let mut recorder = Recorder::new(RecordingTarget::Track(0), 0, 1920, None);
        recorder.hit(60, 100, 0, &app.project);
        app.recording_snapshot = Some(app.editor_snapshot());
        app.recorder = Some(recorder);
        assert!(!app.history.can_undo());
        app.undo();
        assert!(app.recorder.is_none());
        assert!(app.project.tracks[0].notes.is_empty());
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.123);
        assert!(app.patch_lab.as_ref().unwrap().has_unsaved_changes());
        app.redo();
        assert_eq!(app.project.tracks[0].notes.len(), 1);
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.123);
    }

    #[test]
    fn synth_drafts_follow_instruments_across_navigation_and_reordering() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        assert!(app.open_patch_lab());
        app.patch_lab.as_mut().unwrap().patch.gain = 0.123;
        app.add_track();
        assert!(app.open_patch_lab());
        app.patch_lab.as_mut().unwrap().patch.gain = 0.456;
        app.select_sound_track(0);
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.123);
        app.move_selected_track(1);
        assert_eq!(app.roll.selected_track, 1);
        assert_eq!(app.patch_lab.as_ref().unwrap().track_index, 1);
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.123);
        app.select_sound_track(0);
        assert_eq!(app.patch_lab.as_ref().unwrap().patch.gain, 0.456);
        assert!(app.has_sound_drafts());
        app.clear_all_sound_drafts();
        assert!(!app.has_sound_drafts());
    }

    #[test]
    fn adding_a_synth_from_pads_changes_the_workspace() {
        let context = egui::Context::default();
        let mut app = StudioApp::create(&context, None, LaunchOptions::default(), None);
        app.add_drum_track();
        assert!(app.view() == View::Pads);
        app.add_track();
        assert!(app.view() == View::Synth);
        assert!(app.open_patch_lab());
    }
}
