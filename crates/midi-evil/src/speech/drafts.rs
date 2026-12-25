//! The questions before a command that takes an unsaved patch or bank with it, and what the No to
//! each keeps.

use super::pads;

/// What a command would lose that is not saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsaved {
    Patch,
    Bank,
    PatchAndBank,
}

impl Unsaved {
    /// "patch", "bank", "patch and bank".
    fn words(self) -> &'static str {
        match self {
            Self::Patch => "patch",
            Self::Bank => "bank",
            Self::PatchAndBank => "patch and bank",
        }
    }

    /// The same as what a track loses: "its patch's unsaved changes".
    fn of_its_track(self) -> &'static str {
        match self {
            Self::Patch => "its patch's unsaved changes",
            Self::Bank => "its bank's unsaved changes",
            Self::PatchAndBank => "the unsaved changes of its patch and of the drum bank",
        }
    }
}

pub fn title(unsaved: Unsaved) -> &'static str {
    match unsaved {
        Unsaved::Patch => "Unsaved synth patch",
        Unsaved::Bank => pads::UNSAVED_BANK_TITLE,
        Unsaved::PatchAndBank => "Unsaved synth patch and drum bank",
    }
}

pub fn replace(unsaved: Unsaved) -> String {
    format!(
        "Replace this {} and discard its unsaved changes?",
        unsaved.words()
    )
}

pub fn discard_for_history(unsaved: Unsaved) -> String {
    format!(
        "This undo or redo changes the project's instruments. Discard every unsaved {}?",
        unsaved.words()
    )
}

pub fn discard_with_its_track(unsaved: Unsaved) -> String {
    format!("Delete the track and discard {}?", unsaved.of_its_track())
}

pub fn discard_for_a_sound(unsaved: Unsaved) -> String {
    format!(
        "Change the track's sound and discard {}?",
        unsaved.of_its_track()
    )
}

pub fn kept(unsaved: Unsaved) -> String {
    format!("Kept the unsaved {}.", unsaved.words())
}

pub fn kept_nothing_undone(unsaved: Unsaved) -> String {
    format!("{} Nothing was undone.", kept(unsaved))
}

pub fn kept_nothing_redone(unsaved: Unsaved) -> String {
    format!("{} Nothing was redone.", kept(unsaved))
}

pub fn kept_the_track(unsaved: Unsaved) -> String {
    format!("Kept the unsaved {} and its track.", unsaved.words())
}

pub fn kept_the_sound(unsaved: Unsaved) -> String {
    format!("{} The track's sound is unchanged.", kept(unsaved))
}
