//! What the browser's file commands say: each state a person can be in while a project is opened
//! or saved elsewhere, each refusal and each failure, in a sentence. The desktop's own sentences
//! stay with its commands; none of these is ever said there.

/// The most a browser opens, as a sentence gives it: "19 MiB".
fn limit(bytes: u64) -> String {
    format!("{} MiB", bytes / 1_048_576)
}

pub fn opening(name: &str) -> String {
    format!("Opening {name}…")
}

pub fn too_large_to_open(name: &str, limit_bytes: u64) -> String {
    format!(
        "Could not open {name}: it is larger than the browser opens ({}).",
        limit(limit_bytes)
    )
}

pub fn changed_while_opening(name: &str) -> String {
    format!("Could not open {name}: it changed while it was being opened.")
}

pub fn not_given(name: &str) -> String {
    format!("Could not open {name}: the browser did not give the file.")
}

pub fn not_a_project(name: &str) -> String {
    format!("Could not open {name}: it is not a MIDI Evil project.")
}

pub fn could_not_open(name: &str, cause: &str) -> String {
    format!("Could not open {name}: {cause}.")
}

pub fn still_opening(name: &str) -> String {
    format!("Opening {name}; wait for it to finish.")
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

/// Once a visit, on the save the picker would not open for.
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

/// The three questions the browser's file commands ask, each a title and a sentence.
pub const DISCARD_TITLE: &str = "Unsaved changes";
pub const DISCARD_QUESTION: &str = "Discard unsaved changes?";
pub const CHANGED_TITLE: &str = "File changed";
pub const KEPT_TITLE: &str = "Was the file kept?";

pub fn replace_changed(name: &str) -> String {
    format!("{name} has changed since it was saved here. Replace it?")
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
