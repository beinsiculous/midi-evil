//! The commands on the bank and on the chosen pad's sound, each of which says what it did, or why
//! it did nothing. Where files are kept elsewhere the application asks for each file and hands
//! over what it read; the dialogs here are the desktop's, and the browser's build has none.

use std::path::PathBuf;

use super::undo::{SampleUndo, SoundBefore};
use super::{Action, BankState, BeatsPage, FocusNext, kit_peaks};
use crate::dialogs::Dialogs;
#[cfg(not(target_arch = "wasm32"))]
use crate::dialogs::FileDialog;
use crate::effect_ui::EffectType;
use crate::file_names::bank_file_name;
use crate::speech::pads::{self as speech, NewBank, SampleEdit};
#[cfg(not(target_arch = "wasm32"))]
use evil_beats::StrikeWav;
use evil_beats::{DrumKit, DrumPad, KitPad};

impl BeatsPage {
    /// Does one command, every pad silent first, and gives what it says. A bank saved says
    /// nothing yet: the application does, once it is linked to its track.
    pub(super) fn action(&mut self, action: Action, dialogs: &mut dyn Dialogs) -> Option<String> {
        self.stop();
        let said = match action {
            Action::New | Action::Starter | Action::Open => {
                Some(self.replace_bank(action, dialogs))
            }
            Action::Save => self.save_bank(dialogs),
            Action::Import => Some(self.load_over_the_pad(dialogs)),
            Action::Crop => Some(self.edit_the_sound(SampleEdit::Crop)),
            Action::Normalize => Some(self.edit_the_sound(SampleEdit::Normalize)),
            Action::ApplyEffect => Some(self.edit_the_sound(SampleEdit::Effect)),
            Action::UndoSample => Some(self.undo_the_sample_edit()),
            Action::Export => Some(self.save_the_pad(dialogs)),
            Action::Clear => Some(self.clear_the_pad()),
        };
        self.peaks = kit_peaks(&self.kit);
        said
    }

    fn replace_bank(&mut self, action: Action, dialogs: &mut dyn Dialogs) -> String {
        if self.edits.unsaved()
            && !dialogs.confirm(speech::UNSAVED_BANK_TITLE, speech::REPLACE_UNSAVED_BANK)
        {
            return speech::KEPT_THE_BANK.to_owned();
        }
        match action {
            Action::New => self.new_bank(),
            Action::Starter => self.lab_kit(),
            _ => match open_bank_file(dialogs) {
                Ok(Some((kit, path))) => self.open_bank(kit, path),
                Ok(None) => speech::NOTHING_OPENED.to_owned(),
                Err(error) => speech::bank_not_replaced(&error),
            },
        }
    }

    /// Puts an empty bank in the place of the one in hand, whatever of it is unsaved.
    pub fn new_bank(&mut self) -> String {
        self.replace_with(DrumKit::empty("Untitled Kit"), None, NewBank::Empty)
    }

    pub fn lab_kit(&mut self) -> String {
        match evil_beats::maxwell_kit() {
            Ok(kit) => self.replace_with(kit, None, NewBank::LabKit),
            Err(error) => speech::bank_not_replaced(&error.to_string()),
        }
    }

    pub fn open_bank(&mut self, kit: DrumKit, path: PathBuf) -> String {
        self.replace_with(kit, Some(path.clone()), NewBank::File(&path))
    }

    fn replace_with(&mut self, kit: DrumKit, path: Option<PathBuf>, what: NewBank<'_>) -> String {
        self.stop();
        self.gives_way = false;
        self.take_up(kit, path);
        self.peaks = kit_peaks(&self.kit);
        speech::bank_replaced(
            what,
            self.kit.pads.iter().flatten().count(),
            self.track_index,
        )
    }

    /// The bank as it is now, to be written.
    pub fn bank(&self) -> DrumKit {
        self.kit.clone()
    }

    /// The file name the bank is offered under where a person cannot choose another: its file's,
    /// or its own name's once that was changed.
    pub fn offered_name(&self) -> String {
        match &self.path {
            Some(path) if self.kit.name == self.name_at_its_path => path.display().to_string(),
            _ => bank_file_name(&self.kit.name),
        }
    }

    /// The bank was written as `file_name`, named `name` and as it was at `written`.
    pub fn bank_written(&mut self, written: BankState, file_name: &str, name: &str) {
        if written.bank == self.edits.state().bank {
            self.edits.written(written);
            self.path = Some(PathBuf::from(file_name));
            name.clone_into(&mut self.name_at_its_path);
        }
    }

    /// Back to the bank's name, which is what a file is offered under.
    pub fn focus_the_name(&mut self) {
        self.focus_next = Some(FocusNext::BankName);
    }

    /// The pad the controls edit: its number and what is in it.
    pub fn chosen_pad(&self) -> (usize, Option<&KitPad>) {
        (self.selected, self.kit.pads[self.selected].as_ref())
    }

    pub fn pad_in(&self, slot: usize) -> Option<&KitPad> {
        self.kit.pads[slot].as_ref()
    }

    /// How many samples `slot` may take beside what the other pads hold, of `limit` in all.
    pub fn room_for(&self, slot: usize, limit: usize) -> usize {
        let its_own = self.kit.pads[slot]
            .as_ref()
            .map_or(0, |pad| pad.voice.sample_count());
        limit.saturating_sub(self.kit.sample_count() - its_own)
    }

    fn save_bank(&mut self, dialogs: &mut dyn Dialogs) -> Option<String> {
        let file_name = self
            .path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "maxwell-kit.evilkit".into());
        match save_bank_file(dialogs, &self.kit, file_name) {
            Ok(Some(path)) => {
                self.path = Some(path.clone());
                self.saved_path = Some(path);
                self.edits.keep_all();
                None
            }
            Ok(None) => Some(speech::NOT_SAVED.to_owned()),
            Err(error) => Some(speech::bank_not_saved(&error)),
        }
    }

    fn load_over_the_pad(&mut self, dialogs: &mut dyn Dialogs) -> String {
        let slot = self.selected;
        match import_pad_file(dialogs) {
            Ok(Some(voice)) => self.load_into(slot, voice),
            Ok(None) => speech::NOTHING_LOADED.to_owned(),
            Err(error) => speech::could_not(SampleEdit::Load, slot, self.pad_name(slot), &error),
        }
    }

    /// Puts a sound read from a file in `slot`, every pad silent first, whatever was there.
    pub fn load_into(&mut self, slot: usize, voice: DrumPad) -> String {
        self.stop();
        let said = speech::loaded(slot, &voice.name, voice.is_stereo(), seconds_of(&voice));
        let before = self.kit.pads[slot].replace(KitPad::new(voice));
        self.sample_undo = Some(SampleUndo::of_the_pad(slot, SampleEdit::Load, before));
        self.edits.pad_edited(slot);
        self.peaks = kit_peaks(&self.kit);
        said
    }

    fn clear_the_pad(&mut self) -> String {
        let slot = self.selected;
        let Some(before) = self.kit.pads[slot].take() else {
            return speech::already_empty(slot);
        };
        let said = speech::cleared(slot, &before.voice.name);
        self.sample_undo = Some(SampleUndo::of_the_pad(
            slot,
            SampleEdit::Clear,
            Some(before),
        ));
        self.edits.pad_edited(slot);
        said
    }

    /// Crop, Normalize or the effect, on the chosen pad's sound.
    fn edit_the_sound(&mut self, edit: SampleEdit) -> String {
        let slot = self.selected;
        let room = self
            .sample_limit
            .map(|limit| (self.room_for(slot, limit), limit));
        let Some(pad) = &mut self.kit.pads[slot] else {
            return speech::pad_is_empty(slot);
        };
        let voice = &mut pad.voice;
        let effect = EffectType::of(&self.sample_effect);
        let before = SoundBefore::capture(voice);
        let changed = match edit {
            SampleEdit::Crop => voice.crop_to_playback_range(),
            SampleEdit::Normalize => voice.normalize(),
            _ => voice.apply_effect(&self.sample_effect, self.tempo_bpm),
        };
        let name = voice.name.as_str();
        match (changed, edit) {
            (Err(error), _) => return speech::could_not(edit, slot, name, &error.to_string()),
            (Ok(false), SampleEdit::Crop) => return speech::nothing_to_crop(slot, name),
            (Ok(false), SampleEdit::Normalize) if is_silent(voice) => {
                return speech::silent(slot, name);
            }
            (Ok(false), SampleEdit::Normalize) => return speech::already_normalized(slot, name),
            (Ok(false), _) => return speech::effect_changes_nothing(effect, slot, name),
            (Ok(true), _) => {}
        }
        // An effect's tail makes the sound longer: a bank that can be made can also be saved.
        if let Some((room, limit)) = room
            && voice.sample_count() > room
        {
            before.restore(voice);
            return speech::effect_too_long(effect, slot, &voice.name, limit);
        }
        self.sample_undo = Some(SampleUndo::of_the_sound(slot, edit, before));
        self.edits.pad_edited(slot);
        match edit {
            SampleEdit::Crop => speech::cropped(slot, name, seconds_of(voice)),
            SampleEdit::Normalize => speech::normalized(slot, name),
            _ => speech::effect_applied(effect, slot, name),
        }
    }

    fn undo_the_sample_edit(&mut self) -> String {
        let Some(undo) = self.sample_undo.take() else {
            return speech::NOTHING_TO_UNDO.to_owned();
        };
        let (slot, edit) = (undo.slot(), undo.edit());
        undo.restore(&mut self.kit);
        self.choose(slot);
        self.edits.pad_edited(slot);
        let name = self.kit.pads[slot].as_ref();
        speech::undid(edit, slot, name.map(|pad| pad.voice.name.as_str()))
    }

    fn save_the_pad(&mut self, dialogs: &mut dyn Dialogs) -> String {
        let slot = self.selected;
        let Some(pad) = &self.kit.pads[slot] else {
            return speech::pad_is_empty(slot);
        };
        let name = pad.voice.name.as_str();
        match export_pad_file(dialogs, pad) {
            Ok(Some(path)) => speech::pad_saved(slot, name, &path),
            Ok(None) => speech::NOT_SAVED.to_owned(),
            Err(error) => speech::pad_not_saved(slot, name, &error),
        }
    }

    fn pad_name(&self, slot: usize) -> &str {
        self.kit.pads[slot]
            .as_ref()
            .map_or("", |pad| pad.voice.name.as_str())
    }
}

fn seconds_of(voice: &DrumPad) -> f64 {
    voice.samples.len() as f64 / f64::from(voice.sample_rate)
}

fn is_silent(voice: &DrumPad) -> bool {
    voice
        .samples
        .iter()
        .chain(voice.right_samples.iter().flat_map(|right| right.iter()))
        .all(|sample| *sample == 0.0)
}

/// Asks for a bank file and reads it; `None` when nothing was chosen.
#[cfg(not(target_arch = "wasm32"))]
fn open_bank_file(dialogs: &mut dyn Dialogs) -> Result<Option<(DrumKit, PathBuf)>, String> {
    let Some(path) = FileDialog::new(dialogs)
        .add_filter("Evil drum bank", &["evilkit"])
        .pick_file()
    else {
        return Ok(None);
    };
    Ok(Some((
        DrumKit::read(&path).map_err(|e| e.to_string())?,
        path,
    )))
}

#[cfg(target_arch = "wasm32")]
fn open_bank_file(_dialogs: &mut dyn Dialogs) -> Result<Option<(DrumKit, PathBuf)>, String> {
    Ok(None)
}

/// Asks where to save the bank and writes it there; `None` when nothing was chosen.
#[cfg(not(target_arch = "wasm32"))]
fn save_bank_file(
    dialogs: &mut dyn Dialogs,
    kit: &DrumKit,
    file_name: String,
) -> Result<Option<PathBuf>, String> {
    let Some(path) = FileDialog::new(dialogs)
        .add_filter("Evil drum bank", &["evilkit"])
        .set_file_name(file_name)
        .save_file()
    else {
        return Ok(None);
    };
    let json = kit.to_json().map_err(|e| e.to_string())?;
    evil_project::atomic_write(&path, json.as_bytes()).map_err(|e| e.to_string())?;
    Ok(Some(path))
}

#[cfg(target_arch = "wasm32")]
fn save_bank_file(
    _dialogs: &mut dyn Dialogs,
    _kit: &DrumKit,
    _file_name: String,
) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

/// Asks for an audio file and reads it as a pad's voice; `None` when nothing was chosen.
#[cfg(not(target_arch = "wasm32"))]
fn import_pad_file(dialogs: &mut dyn Dialogs) -> Result<Option<DrumPad>, String> {
    let Some(path) = FileDialog::new(dialogs)
        .add_filter("WAV / AIFF audio", &["wav", "aif", "aiff", "aifc"])
        .pick_file()
    else {
        return Ok(None);
    };
    DrumPad::read(&path).map(Some).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
fn import_pad_file(_dialogs: &mut dyn Dialogs) -> Result<Option<DrumPad>, String> {
    Ok(None)
}

/// Asks where to save one full-velocity hit of the pad and writes it there as a WAV; `None` when
/// nothing was chosen.
#[cfg(not(target_arch = "wasm32"))]
fn export_pad_file(dialogs: &mut dyn Dialogs, pad: &KitPad) -> Result<Option<PathBuf>, String> {
    let Some(path) = FileDialog::new(dialogs)
        .add_filter("WAV audio", &["wav"])
        .set_file_name("pad.wav")
        .save_file()
    else {
        return Ok(None);
    };
    let strike = StrikeWav::new(pad).map_err(|error| error.to_string())?;
    std::fs::write(&path, strike.finish()).map_err(|error| error.to_string())?;
    Ok(Some(path))
}

#[cfg(target_arch = "wasm32")]
fn export_pad_file(_dialogs: &mut dyn Dialogs, _pad: &KitPad) -> Result<Option<PathBuf>, String> {
    Ok(None)
}
