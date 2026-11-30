//! The bank page's actions. Those that read or write a file are the desktop's alone: the browser
//! has no file system and its dialogs choose nothing, so there each ends as one that chose nothing.

use std::path::PathBuf;

use super::{Action, BeatsPage, SampleUndo, kit_peaks};
use crate::dialogs::Dialogs;
#[cfg(not(target_arch = "wasm32"))]
use crate::dialogs::FileDialog;
#[cfg(not(target_arch = "wasm32"))]
use evil_beats::DrumHit;
use evil_beats::{DrumKit, DrumPad, KitPad};

impl BeatsPage {
    pub(super) fn action(&mut self, action: Action, dialogs: &mut dyn Dialogs) {
        self.stop();
        let result: Result<(), String> = (|| {
            match action {
                Action::New | Action::Starter | Action::Open => {
                    if self.dirty
                        && !dialogs.confirm(
                            "Unsaved drum bank",
                            "Replace this bank and discard its unsaved changes?",
                        )
                    {
                        return Ok(());
                    }
                    let (kit, path) = match action {
                        Action::New => (DrumKit::empty("Untitled Kit"), None),
                        Action::Starter => {
                            (evil_beats::maxwell_kit().map_err(|e| e.to_string())?, None)
                        }
                        _ => {
                            let Some((kit, path)) = open_bank_file(dialogs)? else {
                                return Ok(());
                            };
                            (kit, Some(path))
                        }
                    };
                    self.kit = kit;
                    self.path = path;
                    self.dirty = false;
                    self.selected = 0;
                    self.sample_undo = None;
                    self.message = "Bank ready / Save bank to update its linked instrument".into();
                }
                Action::Save => {
                    let filename = self
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "maxwell-kit.evilkit".into());
                    let Some(path) = save_bank_file(dialogs, &self.kit, filename)? else {
                        return Ok(());
                    };
                    self.message = format!("Saved {}", path.display());
                    self.path = Some(path.clone());
                    self.saved_path = Some(path);
                    self.dirty = false;
                }
                Action::Import => {
                    let Some(voice) = import_pad_file(dialogs)? else {
                        return Ok(());
                    };
                    let channels = if voice.is_stereo() { "stereo" } else { "mono" };
                    self.sample_undo = None;
                    self.kit.pads[self.selected] = Some(KitPad::new(voice));
                    self.dirty = true;
                    self.message =
                        format!("Loaded {channels} audio into pad {:02}", self.selected + 1);
                }
                Action::Crop | Action::Normalize => {
                    let Some(pad) = &mut self.kit.pads[self.selected] else {
                        return Ok(());
                    };
                    let label = if action == Action::Crop {
                        "crop"
                    } else {
                        "normalization"
                    };
                    let undo = SampleUndo::capture(self.selected, &pad.voice, label);
                    let changed = if action == Action::Crop {
                        pad.voice.crop_to_playback_range()
                    } else {
                        pad.voice.normalize()
                    }
                    .map_err(|error| error.to_string())?;
                    if !changed {
                        self.message = if action == Action::Crop {
                            "Pad already uses the complete source".into()
                        } else {
                            "Pad is silent or already normalized".into()
                        };
                        return Ok(());
                    }
                    self.sample_undo = Some(undo);
                    self.dirty = true;
                    self.message = format!(
                        "{} complete on pad {:02} / one-step undo available",
                        if action == Action::Crop {
                            "Crop"
                        } else {
                            "Normalize"
                        },
                        self.selected + 1
                    );
                }
                Action::ApplyEffect => {
                    let Some(pad) = &mut self.kit.pads[self.selected] else {
                        return Ok(());
                    };
                    let undo = SampleUndo::capture(self.selected, &pad.voice, "effect");
                    if !pad
                        .voice
                        .apply_effect(&self.sample_effect, self.tempo_bpm)
                        .map_err(|error| error.to_string())?
                    {
                        self.message = "The selected effect leaves the sample unchanged".into();
                        return Ok(());
                    }
                    self.sample_undo = Some(undo);
                    self.dirty = true;
                    self.message = format!(
                        "Effect rendered into pad {:02} / one-step undo available",
                        self.selected + 1
                    );
                }
                Action::UndoSample => {
                    let Some(undo) = self.sample_undo.take() else {
                        self.message = "No sample edit to undo".into();
                        return Ok(());
                    };
                    let slot = undo.slot;
                    let label = undo.label;
                    let Some(pad) = &mut self.kit.pads[slot] else {
                        self.message = "The edited pad is no longer available".into();
                        return Ok(());
                    };
                    undo.restore(&mut pad.voice);
                    self.selected = slot;
                    self.dirty = true;
                    self.message = format!("Undid {label} on pad {:02}", slot + 1);
                }
                Action::Export => {
                    let Some(pad) = &self.kit.pads[self.selected] else {
                        return Ok(());
                    };
                    let Some(path) = export_pad_file(dialogs, pad)? else {
                        return Ok(());
                    };
                    self.message = format!("Saved {}", path.display());
                }
                Action::Clear => {
                    self.sample_undo = None;
                    self.kit.pads[self.selected] = None;
                    self.dirty = true;
                    self.message = format!("Pad {:02} cleared", self.selected + 1);
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.message = error;
        }
        self.peaks = kit_peaks(&self.kit);
    }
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
    let hit = [DrumHit {
        start_seconds: 0.0,
        duration_seconds: pad.gate_seconds,
        velocity: 127,
    }];
    if pad.voice.is_stereo() {
        pad.voice
            .render_stereo(&hit)
            .map_err(|e| e.to_string())?
            .write_wav(&path)
            .map_err(|e| e.to_string())?;
    } else {
        pad.voice
            .render(&hit)
            .map_err(|e| e.to_string())?
            .write_wav(&path)
            .map_err(|e| e.to_string())?;
    }
    Ok(Some(path))
}

#[cfg(target_arch = "wasm32")]
fn export_pad_file(_dialogs: &mut dyn Dialogs, _pad: &KitPad) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

#[cfg(test)]
impl BeatsPage {
    /// Whether a pad is held or the beat player is running: what `stop` silences.
    pub(crate) fn is_sounding(&self) -> bool {
        self.player.is_some() || self.held != 0 || self.midi_held != 0
    }
}
