//! The sound files loaded this visit, where the platform keeps files elsewhere: each a file the
//! front end holds, known by its kind and its file name, with what a worker's inspection learned
//! of it. None of its bytes are here. A project's reference is satisfied by the loaded file of its
//! kind whose name is the reference's last component, since the browser has no directory to look
//! in; the files last for the visit, across documents, until one is replaced or forgotten.

use std::collections::BTreeMap;

use evil_render::SourceKind;

use crate::files_elsewhere::{HeldFile, Inspected};

/// A loaded file: the file the front end holds and what its inspection found.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct LoadedFile {
    pub(in crate::app) held: HeldFile,
    pub(in crate::app) inspected: Inspected,
}

/// How a reference is matched with a loaded file's name: by its last component, or, for the
/// gate's negative controls, whole or split on `/` alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::app) enum Matching {
    #[default]
    LastComponent,
    Whole,
    SlashAlone,
}

/// The loaded files, by kind and name.
#[derive(Default)]
pub(in crate::app) struct LoadedFiles {
    files: BTreeMap<(SourceKind, String), LoadedFile>,
    pub(in crate::app) matching: Matching,
}

/// What follows the last `/` or `\` of `reference`, whichever system wrote it: the file name a
/// loaded file must have to satisfy it.
pub(in crate::app) fn last_component(reference: &str) -> &str {
    reference.rsplit(['/', '\\']).next().unwrap_or(reference)
}

impl LoadedFiles {
    /// Keeps `held` as the loaded file of `kind` named as it is, answering the file it replaces,
    /// which the caller lets go.
    pub(in crate::app) fn insert(
        &mut self,
        kind: SourceKind,
        held: HeldFile,
        inspected: Inspected,
    ) -> Option<HeldFile> {
        self.files
            .insert((kind, held.name.clone()), LoadedFile { held, inspected })
            .map(|replaced| replaced.held)
    }

    /// The loaded file of `kind` named `name`.
    pub(in crate::app) fn get(&self, kind: SourceKind, name: &str) -> Option<&LoadedFile> {
        self.files.get(&(kind, name.to_owned()))
    }

    /// The loaded file that satisfies `reference`: of its kind, and named as its last component,
    /// compared byte for byte.
    pub(in crate::app) fn satisfying(
        &self,
        kind: SourceKind,
        reference: &str,
    ) -> Option<&LoadedFile> {
        let name = match self.matching {
            Matching::LastComponent => last_component(reference),
            Matching::Whole => reference,
            Matching::SlashAlone => reference.rsplit('/').next().unwrap_or(reference),
        };
        self.get(kind, name)
    }

    /// Forgets the loaded file of `kind` named `name`, answering it for the caller to let go.
    pub(in crate::app) fn forget(&mut self, kind: SourceKind, name: &str) -> Option<HeldFile> {
        self.files
            .remove(&(kind, name.to_owned()))
            .map(|forgotten| forgotten.held)
    }

    /// Every loaded file's held file, none loaded afterwards.
    pub(in crate::app) fn take_all(&mut self) -> Vec<HeldFile> {
        std::mem::take(&mut self.files)
            .into_values()
            .map(|loaded| loaded.held)
            .collect()
    }

    /// How many files are loaded.
    #[cfg(any(test, feature = "gate"))]
    pub(in crate::app) fn len(&self) -> usize {
        self.files.len()
    }
}

impl crate::platform::SoundFiles for LoadedFiles {
    fn sound_costs(&self, kind: SourceKind, reference: &str) -> Option<evil_render::SoundCosts> {
        LoadedFiles::satisfying(self, kind, reference).map(|loaded| loaded.inspected.costs)
    }
}

impl crate::render_elsewhere::GivenFiles for LoadedFiles {
    fn satisfying(&self, kind: SourceKind, reference: &str) -> Option<(HeldFile, u32)> {
        LoadedFiles::satisfying(self, kind, reference)
            .map(|loaded| (loaded.held.clone(), loaded.inspected.crc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(number: u64, name: &str) -> HeldFile {
        HeldFile {
            number,
            name: name.to_owned(),
            size: 10,
        }
    }

    fn inspected(name: &str, crc: u32) -> Inspected {
        Inspected {
            name: name.to_owned(),
            midi_program: None,
            send_gains: [0.0; evil_synth::SEND_COUNT],
            crc,
            costs: crate::platform::NO_COSTS,
        }
    }

    fn with_lead() -> LoadedFiles {
        let mut loaded = LoadedFiles::default();
        assert_eq!(
            loaded.insert(
                SourceKind::Patch,
                held(1, "lead.json"),
                inspected("Lead", 7)
            ),
            None
        );
        loaded
    }

    #[test]
    fn a_reference_is_satisfied_by_its_last_component_of_either_system_and_its_kind() {
        let loaded = with_lead();
        for reference in [
            "lead.json",
            "patches/lead.json",
            "../x/lead.json",
            "patches\\lead.json",
            "C:\\Music\\patches\\lead.json",
            "/srv/music/lead.json",
        ] {
            assert_eq!(
                loaded
                    .satisfying(SourceKind::Patch, reference)
                    .map(|file| file.held.number),
                Some(1),
                "{reference}"
            );
        }
        for reference in ["Lead.json", "patches/lead.JSON", "lead.json/", "lead"] {
            assert!(
                loaded.satisfying(SourceKind::Patch, reference).is_none(),
                "{reference}"
            );
        }
        assert!(loaded.satisfying(SourceKind::Kit, "lead.json").is_none());
    }

    #[test]
    fn the_gates_controls_compare_the_reference_whole_or_split_on_a_slash_alone() {
        let mut loaded = with_lead();
        loaded.matching = Matching::Whole;
        assert!(
            loaded
                .satisfying(SourceKind::Patch, "patches/lead.json")
                .is_none()
        );
        loaded.matching = Matching::SlashAlone;
        assert!(
            loaded
                .satisfying(SourceKind::Patch, "patches/lead.json")
                .is_some()
        );
        assert!(
            loaded
                .satisfying(SourceKind::Patch, "patches\\lead.json")
                .is_none()
        );
    }

    #[test]
    fn a_later_file_of_one_kind_and_name_replaces_the_earlier_which_is_answered_to_let_go() {
        let mut loaded = with_lead();
        let replaced = loaded.insert(SourceKind::Patch, held(2, "lead.json"), inspected("New", 9));
        assert_eq!(replaced.map(|file| file.number), Some(1));
        let now = loaded.satisfying(SourceKind::Patch, "lead.json").unwrap();
        assert_eq!((now.held.number, now.inspected.crc), (2, 9));
        assert_eq!(
            loaded.insert(SourceKind::Kit, held(3, "lead.json"), inspected("Kit", 1)),
            None,
            "another kind is another file"
        );
        assert_eq!(loaded.len(), 2);
    }

    #[test]
    fn forgetting_answers_the_held_file_and_leaves_nothing_satisfied() {
        let mut loaded = with_lead();
        assert_eq!(loaded.forget(SourceKind::Kit, "lead.json"), None);
        assert_eq!(
            loaded
                .forget(SourceKind::Patch, "lead.json")
                .map(|file| file.number),
            Some(1)
        );
        assert!(
            loaded
                .satisfying(SourceKind::Patch, "patches/lead.json")
                .is_none()
        );
        assert_eq!(loaded.len(), 0);
    }
}
