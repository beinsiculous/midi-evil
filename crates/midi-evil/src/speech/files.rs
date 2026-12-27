//! What the browser's file commands say: each state a person can be in while a project is opened,
//! imported or saved elsewhere, or a MIDI file, a WAV or a zip made, each refusal and each
//! failure, in a sentence. The desktop's own sentences stay with its commands, and none of these
//! is ever said there but the one a zip with nothing to export shares with the desktop's batches.

use crate::render_elsewhere::{ZipBatch, ZipRefusal};
use evil_render::RenderProgress;

/// The most a browser opens, as a sentence gives it: "19 MiB".
fn limit(bytes: u64) -> String {
    format!("{} MiB", bytes / 1_048_576)
}

/// Whether a picked file is read to open it as a project or to import it as a MIDI file, or is a
/// recording to recover a rhythm from, or a drum bank or a synth patch to open, or a sound to load
/// into a pad or a patch: an Import says what an Open says, with "import" for "open", a bank, a
/// patch and a sound what an Open says too, and a recording what an Open says of a file
/// refused by its size. A recording is never read by the application, so nothing else here is ever
/// said of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Open,
    Import,
    Recording,
    Bank,
    Patch,
    Sound,
}

impl Reading {
    fn verb(self) -> &'static str {
        match self {
            Self::Open | Self::Bank | Self::Patch => "open",
            Self::Sound => "load",
            Self::Import => "import",
            Self::Recording => "recover a rhythm from",
        }
    }

    fn present(self) -> &'static str {
        match self {
            Self::Open | Self::Bank | Self::Patch => "Opening",
            Self::Sound => "Loading",
            Self::Import => "Importing",
            Self::Recording => "Recovering a rhythm from",
        }
    }

    fn past(self) -> &'static str {
        match self {
            Self::Open | Self::Bank | Self::Patch => "opened",
            Self::Sound => "loaded",
            Self::Import => "imported",
            Self::Recording => "recovered from",
        }
    }

    fn browser_does(self) -> &'static str {
        match self {
            Self::Open => "opens",
            Self::Bank => "opens as a bank",
            Self::Patch => "opens as a patch",
            Self::Sound => "loads",
            Self::Import => "imports",
            Self::Recording => "recovers from",
        }
    }

    pub fn reading(self, name: &str) -> String {
        format!("{} {name}…", self.present())
    }

    pub fn too_large(self, name: &str, limit_bytes: u64) -> String {
        format!(
            "Could not {} {name}: it is larger than the browser {} ({}).",
            self.verb(),
            self.browser_does(),
            limit(limit_bytes)
        )
    }

    pub fn changed_while_reading(self, name: &str) -> String {
        format!(
            "Could not {} {name}: it changed while it was being {}.",
            self.verb(),
            self.past()
        )
    }

    pub fn not_given(self, name: &str) -> String {
        format!(
            "Could not {} {name}: the browser did not give the file.",
            self.verb()
        )
    }

    pub fn could_not(self, name: &str, cause: &str) -> String {
        format!("Could not {} {name}: {cause}.", self.verb())
    }

    pub fn still_reading(self, name: &str) -> String {
        format!("{} {name}; wait for it to finish.", self.present())
    }
}

pub fn not_a_project(name: &str) -> String {
    format!("Could not open {name}: it is not a MIDI Evil project.")
}

/// A MIDI file of more tracks than the browser imports; how many more is not counted.
pub fn too_many_tracks(name: &str, limit: u16) -> String {
    format!("Could not import {name}: it has more tracks than the browser imports ({limit}).")
}

/// A picked file refused unread for its name: the browser's filter is advice.
pub fn not_a_midi_name(name: &str) -> String {
    format!("Could not import {name}: it is not a .mid or .midi file.")
}

pub fn still_saving(name: &str) -> String {
    format!("Still saving {name}; wait for it to finish.")
}

pub fn saving(name: &str) -> String {
    format!("Saving {name}…")
}

pub fn could_not_save(name: &str, cause: &str) -> String {
    format!("Could not save {name}: {cause}.")
}

/// A body that could not be made after a picker had already made the file.
pub fn could_not_save_after_the_picker(name: &str, cause: &str) -> String {
    format!("Could not save {name}: {cause}. {name} may have been left empty.")
}

pub fn name_refused(name: &str) -> String {
    format!("Could not ask where to save {name}: the browser refused the name. Save again.")
}

pub fn still_written_by_an_abandoned_save(name: &str) -> String {
    format!("{name} is still being written by an earlier save; choose another name.")
}

pub fn could_not_confirm(name: &str) -> String {
    format!(
        "Could not confirm that {name} was saved: the write did not finish. Save it again, \
         under another name."
    )
}

pub fn abandoned_save_landed(name: &str) -> String {
    format!("The earlier save of {name} finished after all; it holds the project as it was then.")
}

pub fn abandoned_save_did_not_land(name: &str) -> String {
    format!("The earlier save of {name} did not finish.")
}

pub fn not_marked_saved(name: &str) -> String {
    format!("{name} was not marked as saved.")
}

pub fn saved_but_no_longer_open(name: &str) -> String {
    format!("Saved {name}; it is no longer the open project.")
}

pub fn downloaded_but_no_longer_open(name: &str) -> String {
    format!("Downloaded {name}; it is no longer the open project.")
}

/// A kept file found changed by a save of a project no longer open: nobody is asked whether to
/// replace it.
pub fn changed_and_no_longer_open(name: &str) -> String {
    format!("{name} was not saved: it has changed, and is no longer the open project.")
}

/// A picker that refused to open on a page that is not framed, and did not refuse the time before:
/// the operation ends, and nothing about the visit changes.
pub fn picker_would_not_ask(name: &str) -> String {
    format!("The browser would not ask where {name} goes; try again.")
}

/// A made file's place chosen over the open project's own file, which is left as it was.
pub fn the_open_projects_file(name: &str) -> String {
    format!("{name} is the open project's file; choose another.")
}

/// Once a visit, on the save the picker would not open for, where the page is framed or the
/// picker refused the time before too.
pub const PICKER_REFUSED: &str = "The browser would not ask where to save, so a new file is downloaded, now and for the \
     rest of this visit; a file already chosen is still written where it is.";

/// How a save ended without anything written that the application can vouch for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveEnding<'a> {
    NotSaved,
    Failed(&'a str),
    /// Failed after a picker had already made the file.
    FailedAfterThePicker(&'a str),
    NameRefused,
    /// The write did not close in time, and was abandoned.
    NotConfirmed,
    StillWrittenByAnEarlierSave,
}

impl SaveEnding<'_> {
    /// Said of a save whose document is no longer open: how it ended, and no advice, since the
    /// work it was saving is gone.
    pub fn no_longer_open(&self, name: &str) -> String {
        let ended = match self {
            Self::NotSaved => format!("{name} was not saved"),
            Self::Failed(cause) => format!("Could not save {name}: {cause}"),
            Self::FailedAfterThePicker(cause) => {
                format!("Could not save {name}: {cause}. {name} may have been left empty")
            }
            Self::NameRefused => format!("Could not save {name}: the browser refused the name"),
            Self::NotConfirmed => {
                format!("Could not confirm that {name} was saved: the write did not finish")
            }
            Self::StillWrittenByAnEarlierSave => {
                format!("{name} was not saved: an earlier save is still writing it")
            }
        };
        format!("{ended}; it is no longer the open project.")
    }
}

/// How a save that completed for the open document is said, from what was written and what the
/// document is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    /// Whether the document has changed since the save's snapshot was taken.
    pub changed_since: bool,
    /// More than the browser opens: the browser will not open it again.
    pub larger_than_limit: Option<u64>,
    /// The save made a new file, which does not keep the project's MIDI link.
    pub link_not_kept: bool,
    /// The save went to the kept place, whose MIDI file the browser does not write yet.
    pub linked_file_not_written: bool,
}

impl Saved {
    pub fn sentence(&self) -> String {
        let mut sentence = if self.changed_since {
            format!(
                "Saved {} as it was when Save was pressed; later changes are unsaved.",
                self.name
            )
        } else {
            format!("Saved {}.", self.name)
        };
        if let Some(limit_bytes) = self.larger_than_limit {
            sentence.push_str(&format!(
                " It is larger than the browser opens ({}); open it in the desktop application.",
                limit(limit_bytes)
            ));
        }
        if self.link_not_kept {
            sentence.push_str(" Its MIDI link was not kept in the copy.");
        }
        if self.linked_file_not_written {
            sentence.push_str(" Its linked MIDI file is not written in the browser yet.");
        }
        sentence
    }
}

/// A MIDI file or a WAV made in the worker, and what each sentence about one says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Making {
    Midi,
    Wav,
    Zip(ZipBatch),
    /// A drum bank, a strike of a pad as a WAV, or a synth patch: each made on the page, with
    /// sentences of its own in `pads` and `synth` once it is written.
    MadeHere,
}

impl Making {
    /// Said once the request is with the worker.
    pub fn in_the_background(self) -> &'static str {
        match self {
            Self::Midi => "Exporting in the background…",
            Self::Wav | Self::Zip(_) | Self::MadeHere => super::RENDERING_ELSEWHERE,
        }
    }

    /// Said when Play's button or Space stops the work.
    pub fn stopped(self) -> &'static str {
        match self {
            Self::Midi => "Export stopped.",
            Self::Wav | Self::Zip(_) | Self::MadeHere => super::RENDER_STOPPED,
        }
    }

    /// "3 of 8 stems done": a WAV counts its tracks as Play does, and a zip its entries.
    fn progress(self, progress: RenderProgress) -> Option<String> {
        let entries = match self {
            Self::Midi | Self::MadeHere => return None,
            Self::Wav => return super::render_progress(progress),
            Self::Zip(ZipBatch::Stems) => "stems",
            Self::Zip(ZipBatch::Parts) => "parts",
        };
        (progress.tracks > 1).then(|| {
            format!(
                "{} of {} {entries} done",
                progress.rendered_tracks, progress.tracks
            )
        })
    }

    /// Said at intervals while the file's render goes on, as Play's is.
    pub fn still_rendering(self, progress: Option<RenderProgress>) -> String {
        progress
            .and_then(|progress| self.progress(progress))
            .map_or_else(
                || super::still_rendering(None),
                |progress| format!("Still rendering, {progress}."),
            )
    }

    /// The refusal of a command while the worker makes the file, and how far it has got.
    pub fn still_making(self, name: &str, progress: Option<RenderProgress>) -> String {
        let verb = match self {
            Self::Midi => "Exporting",
            Self::Wav | Self::Zip(_) => "Rendering",
            Self::MadeHere => return still_saving(name),
        };
        let progress = progress
            .and_then(|progress| self.progress(progress))
            .map_or_else(String::new, |progress| format!(" {progress}."));
        format!("{verb} {name}; stop it or wait for it to finish.{progress}")
    }

    fn again(self) -> &'static str {
        match self {
            Self::Midi => "Export it again",
            Self::Wav | Self::Zip(_) => "Render it again",
            Self::MadeHere => "Save it again",
        }
    }

    /// A picker that refused the name offered.
    pub fn name_refused(self, name: &str) -> String {
        format!(
            "Could not ask where {name} goes: the browser refused the name. {}.",
            self.again()
        )
    }

    /// A write that did not close in time, and was abandoned.
    pub fn could_not_confirm(self, name: &str) -> String {
        format!(
            "Could not confirm that {name} was written: the write did not finish. {}, under \
             another name.",
            self.again()
        )
    }

    /// The file written, with what the desktop says of it.
    pub fn written(self, name: &str, figures: &MadeFigures) -> String {
        match self {
            Self::Midi => figures.midi_suffix(format!("Exported {} to {name}.", figures.counted())),
            Self::Wav => figures.render_suffix(format!("Rendered {} to {name}", figures.counted())),
            Self::Zip(batch) => format!(
                "{}.",
                figures.zip_suffix(format!(
                    "Rendered {} to {name}",
                    entries(batch, figures.entries_made)
                ))
            ),
            Self::MadeHere => format!("Saved {name}."),
        }
    }

    /// The file handed to the browser to download, which is all the page can know of it.
    pub fn downloading(self, name: &str, figures: &MadeFigures) -> String {
        let counted = figures.counted();
        let said = match self {
            Self::Midi => figures.midi_suffix(format!("Downloading {name}: {counted}")),
            Self::Wav => figures.render_suffix(format!("Downloading {name}: {counted}")),
            Self::Zip(batch) => figures.zip_suffix(format!(
                "Downloading {name}: {}",
                entries(batch, figures.entries_made)
            )),
            Self::MadeHere => format!("Downloading {name}"),
        };
        format!("{said}.")
    }

    /// The worker failed: the desktop's sentence for an export, the render's own for a render.
    pub fn failed(self, cause: &str) -> String {
        match self {
            Self::Midi => format!("Could not export MIDI: {cause}."),
            Self::Wav | Self::Zip(_) => format!("Could not render audio: {cause}"),
            Self::MadeHere => format!("Could not save: {cause}."),
        }
    }
}

/// `count` entries of `batch`, as a zip's sentences name them.
fn entries(batch: ZipBatch, count: usize) -> String {
    match batch {
        ZipBatch::Stems => super::counted(count, "track stem"),
        ZipBatch::Parts => super::counted(count, "arrangement part"),
    }
}

/// The sentence for a batch of stems or parts with nothing to export, the desktop's and the
/// browser's zip's.
pub const NOTHING_TO_EXPORT: &str = "No track or arrangement part with notes to export.";

/// A zip refused, before its place or by its worker, in a sentence of its own.
pub fn zip_refused(batch: ZipBatch, refusal: ZipRefusal) -> String {
    let (what, counted) = match batch {
        ZipBatch::Stems => ("stems", "track"),
        ZipBatch::Parts => ("parts", "arrangement part"),
    };
    match refusal {
        ZipRefusal::TooLarge { limit_bytes } => format!(
            "The {what} would make a zip larger than the browser makes ({}).",
            limit(limit_bytes)
        ),
        ZipRefusal::TooManyEntries { limit } => {
            format!(
                "More than {}; the browser's zip does not hold them.",
                super::counted(limit as usize, counted)
            )
        }
        ZipRefusal::NothingToExport => NOTHING_TO_EXPORT.to_owned(),
        ZipRefusal::NoRoom => {
            "Not enough room in the browser's storage to make the zip.".to_owned()
        }
        ZipRefusal::NoStore => {
            "This window keeps no storage to make a zip in; a normal window does.".to_owned()
        }
    }
}

/// A zip refused while an earlier write of a body held in memory is unsettled: the two together
/// are more than the browser's memory bound.
pub fn still_writing_from_before(name: &str) -> String {
    format!("Still writing {name} from before.")
}

/// What a zip made in the browser's storage says, after "Could not render audio: ", when the page
/// could not take the file the worker wrote, or took one of another size than the worker counted.
pub fn zip_not_taken(cause: &str) -> String {
    format!("the zip made in the browser's storage could not be taken: {cause}")
}

/// What a made file's sentence reports beside its counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MadeFigures {
    pub note_count: usize,
    pub track_count: usize,
    pub native_only_automation_events: usize,
    pub unsupported_controller_events: usize,
    pub unsupported_mixer_automation_events: usize,
    pub skipped_drum_notes: usize,
    pub entries_made: usize,
    pub entries_skipped: usize,
}

impl MadeFigures {
    /// "3 notes from 1 track".
    fn counted(&self) -> String {
        format!(
            "{} from {}",
            super::notes_counted(self.note_count),
            super::counted(self.track_count, "track")
        )
    }

    /// A zip's: the entries skipped for having no notes, then what the renders left out, summed.
    fn zip_suffix(&self, said: String) -> String {
        let said = if self.entries_skipped > 0 {
            format!("{said}, skipped {} with no notes", self.entries_skipped)
        } else {
            said
        };
        self.render_suffix(said)
    }

    fn midi_suffix(&self, said: String) -> String {
        crate::automation::midi_export_status(said, self.native_only_automation_events)
    }

    fn render_suffix(&self, said: String) -> String {
        crate::automation::render_status(
            said,
            self.unsupported_controller_events,
            self.unsupported_mixer_automation_events,
            self.skipped_drum_notes,
        )
    }
}

/// Refused while the transport renders, hands over or records: a file is the page's one render.
pub const RENDERING_FIRST: &str = "Rendering; stop it first.";
pub const RECORDING_FIRST: &str = "Recording; stop the take first.";

/// Play, Record and the file commands while a made file's place is chosen.
pub fn choosing_where(name: &str) -> String {
    format!("Choosing where {name} goes; finish that first.")
}

/// The file commands while a made file is written.
pub fn still_writing(name: &str) -> String {
    format!("Writing {name}; wait for it to finish.")
}

/// A place for a made file that is named as a project is: the page cannot tell it from the open
/// project's own file, so the name is what is refused.
pub fn a_projects_name(name: &str) -> String {
    format!("{name} is a project's name; choose another.")
}

/// A chosen place whose file could not be looked at, in the browser's words or none.
pub fn could_not_look(name: &str, cause: Option<&str>) -> String {
    format!(
        "Could not look at {name}: {}.",
        cause.unwrap_or("the browser did not answer")
    )
}

/// Said where a picker made the file and nothing was written to it.
pub fn may_be_empty(name: &str) -> String {
    format!("{name} may have been left empty.")
}

pub fn could_not_write(name: &str, cause: &str) -> String {
    format!("Could not write {name}: {cause}.")
}

pub fn abandoned_write_landed(name: &str) -> String {
    format!("The earlier write of {name} finished after all.")
}

pub fn abandoned_write_did_not_land(name: &str) -> String {
    format!("The earlier write of {name} did not finish.")
}

/// The three questions the browser's file commands ask, each a title and a sentence.
pub const DISCARD_TITLE: &str = "Unsaved changes";
pub const DISCARD_QUESTION: &str = "Discard unsaved changes?";
pub const CHANGED_TITLE: &str = "File changed";
pub const KEPT_TITLE: &str = "Was the file kept?";

pub fn replace_changed(name: &str) -> String {
    format!("{name} has changed since it was saved here. Replace it?")
}

/// The question for a made file's place that changed after it was chosen.
pub fn replace_changed_since_chosen(name: &str) -> String {
    format!("{name} has changed since it was chosen. Replace it?")
}

pub fn was_it_kept(name: &str) -> String {
    format!(
        "{name} was handed to the browser to download. Once it has finished, is it in your \
         downloads? Say Yes only if you can see it there, whole; the browser may have changed its \
         name."
    )
}

/// A question as the bridge is told it when it opens: its title, then its sentence.
pub fn question_opened(title: &str, sentence: &str) -> String {
    if title.ends_with('?') {
        format!("{title} {sentence}")
    } else {
        format!("{title}. {sentence}")
    }
}

/// What the help says Save does, by how the browser saves.
pub fn save_does(saves_by: crate::files_elsewhere::SavesBy) -> &'static str {
    use crate::files_elsewhere::SavesBy;
    match saves_by {
        SavesBy::Writing => "Save writes the file you chose",
        SavesBy::Downloading => "Save downloads the file, and asks whether you kept it",
        SavesBy::DownloadingNewFiles => {
            "Save writes a file already chosen where it is, and downloads a new one, asking \
             whether you kept it"
        }
    }
}

/// What the help says in both browsers of a file open in two tabs.
pub const TWO_TABS: &str = "the same file open in two tabs is not noticed, and the last save wins";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zip_says_its_entries_what_it_skipped_and_what_its_renders_left_out() {
        let figures = MadeFigures {
            entries_made: 3,
            entries_skipped: 1,
            unsupported_controller_events: 2,
            ..MadeFigures::default()
        };
        let stems = Making::Zip(ZipBatch::Stems);
        assert_eq!(
            stems.written("Stems.zip", &figures),
            "Rendered 3 track stems to Stems.zip, skipped 1 with no notes; 2 CC/RPN event(s) \
             preserved for MIDI export but not rendered."
        );
        let plain = MadeFigures {
            entries_made: 2,
            ..MadeFigures::default()
        };
        let parts = Making::Zip(ZipBatch::Parts);
        assert_eq!(
            parts.written("Parts.zip", &plain),
            "Rendered 2 arrangement parts to Parts.zip."
        );
        assert_eq!(
            parts.downloading("Parts.zip", &figures),
            "Downloading Parts.zip: 3 arrangement parts, skipped 1 with no notes; 2 CC/RPN \
             event(s) preserved for MIDI export but not rendered."
        );
        assert_eq!(stems.in_the_background(), "Rendering in the background…");
        assert_eq!(stems.stopped(), "Render stopped.");
        assert_eq!(
            stems.failed("01-lead.wav: the patch is missing"),
            "Could not render audio: 01-lead.wav: the patch is missing"
        );
    }

    #[test]
    fn a_zips_refusals_are_sentences_of_their_own() {
        let stems = |refusal| zip_refused(ZipBatch::Stems, refusal);
        let parts = |refusal| zip_refused(ZipBatch::Parts, refusal);
        assert_eq!(
            stems(ZipRefusal::TooLarge {
                limit_bytes: 3 * 1_024 * 1_048_576
            }),
            "The stems would make a zip larger than the browser makes (3072 MiB)."
        );
        assert_eq!(
            parts(ZipRefusal::TooLarge {
                limit_bytes: 1_048_576
            }),
            "The parts would make a zip larger than the browser makes (1 MiB)."
        );
        assert_eq!(
            stems(ZipRefusal::TooManyEntries { limit: 5_000 }),
            "More than 5000 tracks; the browser's zip does not hold them."
        );
        assert_eq!(
            parts(ZipRefusal::TooManyEntries { limit: 2 }),
            "More than 2 arrangement parts; the browser's zip does not hold them."
        );
        assert_eq!(
            parts(ZipRefusal::NothingToExport),
            "No track or arrangement part with notes to export."
        );
        assert_eq!(
            stems(ZipRefusal::NoRoom),
            "Not enough room in the browser's storage to make the zip."
        );
        assert_eq!(
            stems(ZipRefusal::NoStore),
            "This window keeps no storage to make a zip in; a normal window does."
        );
        assert_eq!(
            still_writing_from_before("mix.wav"),
            "Still writing mix.wav from before."
        );
    }

    #[test]
    fn a_completed_save_says_what_was_written_and_what_was_not() {
        let saved = Saved {
            name: "song.evil".to_owned(),
            changed_since: false,
            larger_than_limit: None,
            link_not_kept: false,
            linked_file_not_written: false,
        };
        assert_eq!(saved.sentence(), "Saved song.evil.");
        let changed = Saved {
            changed_since: true,
            link_not_kept: true,
            ..saved.clone()
        };
        assert_eq!(
            changed.sentence(),
            "Saved song.evil as it was when Save was pressed; later changes are unsaved. Its \
             MIDI link was not kept in the copy."
        );
        let larger = Saved {
            larger_than_limit: Some(19 * 1_048_576),
            linked_file_not_written: true,
            ..saved
        };
        assert_eq!(
            larger.sentence(),
            "Saved song.evil. It is larger than the browser opens (19 MiB); open it in the \
             desktop application. Its linked MIDI file is not written in the browser yet."
        );
    }

    #[test]
    fn an_import_says_what_an_open_says_with_import_for_open() {
        let limit_bytes = 4 * 1_048_576;
        assert_eq!(Reading::Open.reading("a.evil"), "Opening a.evil…");
        assert_eq!(Reading::Import.reading("a.mid"), "Importing a.mid…");
        assert_eq!(
            Reading::Open.too_large("a.evil", 19 * 1_048_576),
            "Could not open a.evil: it is larger than the browser opens (19 MiB)."
        );
        assert_eq!(
            Reading::Import.too_large("a.mid", limit_bytes),
            "Could not import a.mid: it is larger than the browser imports (4 MiB)."
        );
        assert_eq!(
            Reading::Import.changed_while_reading("a.mid"),
            "Could not import a.mid: it changed while it was being imported."
        );
        assert_eq!(
            Reading::Open.changed_while_reading("a.evil"),
            "Could not open a.evil: it changed while it was being opened."
        );
        assert_eq!(
            Reading::Import.not_given("a.mid"),
            "Could not import a.mid: the browser did not give the file."
        );
        assert_eq!(
            Reading::Import.could_not("a.mid", "NotReadableError"),
            "Could not import a.mid: NotReadableError."
        );
        assert_eq!(
            Reading::Import.still_reading("a.mid"),
            "Importing a.mid; wait for it to finish."
        );
        assert_eq!(
            not_a_midi_name("a.txt"),
            "Could not import a.txt: it is not a .mid or .midi file."
        );
    }

    #[test]
    fn a_made_file_says_each_stage_and_ending_in_its_own_words() {
        let figures = MadeFigures {
            note_count: 634,
            track_count: 2,
            ..MadeFigures::default()
        };
        assert_eq!(
            Making::Midi.written("Untitled.mid", &figures),
            "Exported 634 notes from 2 tracks to Untitled.mid."
        );
        assert_eq!(
            Making::Wav.written("Untitled.wav", &figures),
            "Rendered 634 notes from 2 tracks to Untitled.wav"
        );
        assert_eq!(
            Making::Midi.downloading("Untitled.mid", &figures),
            "Downloading Untitled.mid: 634 notes from 2 tracks."
        );
        let with_automation = MadeFigures {
            native_only_automation_events: 3,
            skipped_drum_notes: 2,
            ..figures
        };
        assert_eq!(
            Making::Midi.downloading("a.mid", &with_automation),
            "Downloading a.mid: 634 notes from 2 tracks; 3 typed effect/send automation event(s) \
             remain in the .evil project and are not MIDI events."
        );
        assert_eq!(
            Making::Wav.downloading("a.wav", &with_automation),
            "Downloading a.wav: 634 notes from 2 tracks; 2 drum note(s) outside the kit mapping \
             or on empty pads."
        );
        assert_eq!(
            Making::Midi.in_the_background(),
            "Exporting in the background…"
        );
        assert_eq!(
            Making::Wav.in_the_background(),
            "Rendering in the background…"
        );
        assert_eq!(Making::Midi.stopped(), "Export stopped.");
        assert_eq!(Making::Wav.stopped(), "Render stopped.");
        assert_eq!(
            Making::Midi.still_making("a.mid", None),
            "Exporting a.mid; stop it or wait for it to finish."
        );
        assert_eq!(
            Making::Wav.still_making("a.wav", None),
            "Rendering a.wav; stop it or wait for it to finish."
        );
        assert_eq!(
            Making::Wav.could_not_confirm("a.wav"),
            "Could not confirm that a.wav was written: the write did not finish. Render it \
             again, under another name."
        );
        assert_eq!(
            Making::Midi.could_not_confirm("a.mid"),
            "Could not confirm that a.mid was written: the write did not finish. Export it \
             again, under another name."
        );
        assert_eq!(
            Making::Midi.name_refused("Untitled.mid"),
            "Could not ask where Untitled.mid goes: the browser refused the name. Export it again."
        );
        assert_eq!(
            Making::Midi.failed("too many melodic instruments"),
            "Could not export MIDI: too many melodic instruments."
        );
        assert_eq!(
            Making::Wav.failed("the render worker stopped"),
            "Could not render audio: the render worker stopped"
        );
        assert_eq!(
            choosing_where("Section.wav"),
            "Choosing where Section.wav goes; finish that first."
        );
        assert_eq!(
            still_writing("a.wav"),
            "Writing a.wav; wait for it to finish."
        );
        assert_eq!(
            a_projects_name("song.EVIL"),
            "song.EVIL is a project's name; choose another."
        );
        assert_eq!(
            could_not_look("a.wav", Some("NotFoundError")),
            "Could not look at a.wav: NotFoundError."
        );
        assert_eq!(
            could_not_look("a.wav", None),
            "Could not look at a.wav: the browser did not answer."
        );
        assert_eq!(may_be_empty("a.wav"), "a.wav may have been left empty.");
        assert_eq!(
            could_not_write("a.wav", "QuotaExceededError"),
            "Could not write a.wav: QuotaExceededError."
        );
        assert_eq!(
            abandoned_write_landed("a.wav"),
            "The earlier write of a.wav finished after all."
        );
        assert_eq!(
            abandoned_write_did_not_land("a.wav"),
            "The earlier write of a.wav did not finish."
        );
        assert_eq!(
            picker_would_not_ask("Untitled.evil"),
            "The browser would not ask where Untitled.evil goes; try again."
        );
        assert_eq!(RENDERING_FIRST, "Rendering; stop it first.");
        assert_eq!(RECORDING_FIRST, "Recording; stop the take first.");
    }

    #[test]
    fn a_question_is_said_title_first() {
        assert_eq!(
            question_opened(DISCARD_TITLE, DISCARD_QUESTION),
            "Unsaved changes. Discard unsaved changes?"
        );
        assert!(
            question_opened(KEPT_TITLE, &was_it_kept("a.evil"))
                .starts_with("Was the file kept? a.evil was handed")
        );
    }
}
