//! Where a project's patch and kit files come from. A project names its outside sounds by a
//! reference string — a patch whose name ends `.json`, or any kit that is not built in — and a
//! render, an export or a sound in the rack asks a set of sources for the bytes behind it: a
//! directory on the desktop, or a set held in memory where there is no file system.

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Read;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use evil_project::{InstrumentSource, Project};
use thiserror::Error;

/// The two kinds of outside reference a project can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceKind {
    Patch,
    Kit,
}

/// A source's bytes, and the file they were read from when they came from one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceBytes {
    /// Never more than the limit the reader was given plus one byte.
    pub bytes: Vec<u8>,
    /// A patch that turns out not to be text is reported by this path, as the desktop always has.
    pub path: Option<PathBuf>,
}

/// Why a set of sources could not give a reference's bytes.
#[derive(Debug, Error)]
pub enum SourceError {
    #[error("{reference} is not among the files given")]
    NotGiven { reference: String },
    #[error("could not read {reference} from {path}: {error}")]
    Io {
        reference: String,
        path: PathBuf,
        #[source]
        error: std::io::Error,
    },
}

impl SourceError {
    pub fn reference(&self) -> &str {
        match self {
            Self::NotGiven { reference } | Self::Io { reference, .. } => reference,
        }
    }
}

/// The files a project's references name. Built-in names never reach a set of sources.
pub trait InstrumentSources {
    /// Give the bytes `reference` names for `kind`, cut at `limit_bytes` plus one byte so a caller
    /// can tell an oversized source from one exactly at its limit without the whole of it being
    /// read. `u64::MAX` is no limit.
    fn read(
        &self,
        kind: SourceKind,
        reference: &str,
        limit_bytes: u64,
    ) -> Result<SourceBytes, SourceError>;

    /// An owned copy a render can keep beyond the borrow it was handed and send to another thread.
    fn shared(&self) -> Arc<dyn InstrumentSources + Send + Sync>;
}

impl InstrumentSources for Arc<dyn InstrumentSources + Send + Sync> {
    fn read(
        &self,
        kind: SourceKind,
        reference: &str,
        limit_bytes: u64,
    ) -> Result<SourceBytes, SourceError> {
        self.as_ref().read(kind, reference, limit_bytes)
    }

    fn shared(&self) -> Arc<dyn InstrumentSources + Send + Sync> {
        Arc::clone(self)
    }
}

/// A directory: each reference is joined onto it, exactly as the desktop always has, with nothing
/// normalised.
#[cfg(not(target_arch = "wasm32"))]
impl InstrumentSources for Path {
    fn read(
        &self,
        _kind: SourceKind,
        reference: &str,
        limit_bytes: u64,
    ) -> Result<SourceBytes, SourceError> {
        let path = self.join(reference);
        let bytes = std::fs::File::open(&path)
            .and_then(|file| read_at_most(file, limit_bytes))
            .map_err(|error| SourceError::Io {
                reference: reference.to_owned(),
                path: path.clone(),
                error,
            })?;
        Ok(SourceBytes {
            bytes,
            path: Some(path),
        })
    }

    fn shared(&self) -> Arc<dyn InstrumentSources + Send + Sync> {
        Arc::new(self.to_path_buf())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl InstrumentSources for PathBuf {
    fn read(
        &self,
        kind: SourceKind,
        reference: &str,
        limit_bytes: u64,
    ) -> Result<SourceBytes, SourceError> {
        self.as_path().read(kind, reference, limit_bytes)
    }

    fn shared(&self) -> Arc<dyn InstrumentSources + Send + Sync> {
        Arc::new(self.clone())
    }
}

/// Read at most `limit_bytes` plus one byte, asking the reader for no more than that.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_at_most(reader: impl Read, limit_bytes: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(limit_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Files held in memory, keyed by kind and by the project's reference string byte for byte: a
/// patch and a kit may share a name, and a `../` or an absolute reference is a key like any
/// other. A share is what the set held when it was taken; an insert afterwards copies the map,
/// never the audio, and is seen only by later shares.
#[derive(Clone, Default)]
pub struct MemorySources {
    files: Arc<BTreeMap<SourceKey, Arc<[u8]>>>,
}

/// A kind and the reference string a project names it by.
type SourceKey = (SourceKind, String);

impl MemorySources {
    pub fn insert(
        &mut self,
        kind: SourceKind,
        reference: impl Into<String>,
        bytes: impl Into<Arc<[u8]>>,
    ) {
        Arc::make_mut(&mut self.files).insert((kind, reference.into()), bytes.into());
    }
}

impl InstrumentSources for MemorySources {
    fn read(
        &self,
        kind: SourceKind,
        reference: &str,
        limit_bytes: u64,
    ) -> Result<SourceBytes, SourceError> {
        let bytes = self
            .files
            .get(&(kind, reference.to_owned()))
            .ok_or_else(|| SourceError::NotGiven {
                reference: reference.to_owned(),
            })?;
        let kept = usize::try_from(limit_bytes.saturating_add(1)).unwrap_or(usize::MAX);
        Ok(SourceBytes {
            bytes: bytes[..bytes.len().min(kept)].to_vec(),
            path: None,
        })
    }

    fn shared(&self) -> Arc<dyn InstrumentSources + Send + Sync> {
        Arc::new(self.clone())
    }
}

/// The kits that ship inside the program, by the exact lowercase name a project gives them.
pub(crate) fn built_in_kit(name: &str) -> Option<&'static str> {
    evil_beats::KIT_PRESET_NAMES
        .iter()
        .copied()
        .find(|&preset| preset == name)
}

/// Whether a reference names something built in rather than a file. The two kinds differ: a patch
/// is a file when its name ends `.json` in any case, and a kit is a file unless it is exactly the
/// name of a built-in kit, so a kit named `drums` is a file.
pub fn is_built_in(kind: SourceKind, reference: &str) -> bool {
    match kind {
        SourceKind::Patch => !reference.to_ascii_lowercase().ends_with(".json"),
        SourceKind::Kit => built_in_kit(reference).is_some(),
    }
}

/// The kind and the reference string an instrument names.
pub fn instrument_reference(source: &InstrumentSource) -> (SourceKind, &str) {
    match source {
        InstrumentSource::Synth { patch } => (SourceKind::Patch, patch),
        InstrumentSource::DrumKit { kit, .. } => (SourceKind::Kit, kit),
    }
}

/// Every file a project names, once each, in instrument order — whether or not a track sounds it,
/// since this is what the project names. A render resolves only what it plays, so a missing file
/// that nothing plays does not stop one.
pub fn required_sources(project: &Project) -> Vec<(SourceKind, String)> {
    let mut required: Vec<(SourceKind, String)> = Vec::new();
    for instrument in &project.instruments {
        let (kind, reference) = instrument_reference(&instrument.source);
        if is_built_in(kind, reference)
            || required
                .iter()
                .any(|(known_kind, known)| *known_kind == kind && known == reference)
        {
            continue;
        }
        required.push((kind, reference.to_owned()));
    }
    required
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use evil_beats::{DrumKit, DrumPad, KitPad, MAX_BANK_BYTES};
    use evil_project::{Instrument, Note, Track};

    use super::*;

    fn patch_bytes() -> Vec<u8> {
        evil_synth::preset("lead")
            .unwrap()
            .to_json_pretty()
            .unwrap()
            .into_bytes()
    }

    fn kit_bytes() -> Vec<u8> {
        let mut kit = DrumKit::empty("Memory");
        kit.pads[0] = Some(KitPad::new(DrumPad::new(vec![0.5, -0.5, 0.25], 48_000)));
        kit.to_json().unwrap().into_bytes()
    }

    fn project_naming(patch: &str, kit: &str) -> Project {
        let mut project = Project::new("Sources");
        let lead = project
            .add_instrument(Instrument::synth("Lead", patch))
            .unwrap();
        let drums = project
            .add_instrument(Instrument::drum_kit("Drums", kit))
            .unwrap();
        for (name, instrument, pitch) in [("Lead", lead, 60), ("Drums", drums, 36)] {
            project
                .add_track(Track {
                    name: name.to_owned(),
                    instrument,
                    notes: vec![Note {
                        pitch,
                        duration_ticks: 60,
                        ..Note::default()
                    }],
                    ..Track::default()
                })
                .unwrap();
        }
        project
    }

    /// Records the furthest position into its source it was asked to read to.
    struct CountingReader<'a> {
        inner: &'a [u8],
        handed: usize,
        furthest_asked: usize,
    }

    impl Read for CountingReader<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            self.furthest_asked = self.furthest_asked.max(self.handed + buffer.len());
            let count = self.inner.read(buffer)?;
            self.handed += count;
            Ok(count)
        }
    }

    #[test]
    fn the_bounded_read_asks_for_no_more_than_the_limit_and_one_byte() {
        let source = vec![7_u8; 1 << 16];
        for limit in [0_u64, 1, 100, 4_095, 4_096, 60_000] {
            let mut reader = CountingReader {
                inner: &source,
                handed: 0,
                furthest_asked: 0,
            };
            let bytes = read_at_most(&mut reader, limit).unwrap();
            assert_eq!(bytes.len() as u64, limit + 1);
            assert!(reader.furthest_asked as u64 <= limit + 1, "limit {limit}");
        }
        assert_eq!(read_at_most(&source[..10], u64::MAX).unwrap().len(), 10);
    }

    #[test]
    fn a_directory_and_a_memory_set_cut_a_source_at_the_limit_and_one_byte() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("ten.evilkit"), [1_u8; 10]).unwrap();
        let mut memory = MemorySources::default();
        memory.insert(SourceKind::Kit, "ten.evilkit", vec![1_u8; 10]);
        let directory_path = directory.path().to_path_buf();
        for (limit, kept) in [(0, 1), (4, 5), (9, 10), (10, 10), (u64::MAX, 10)] {
            for sources in [
                &directory_path as &dyn InstrumentSources,
                &memory as &dyn InstrumentSources,
            ] {
                let read = sources.read(SourceKind::Kit, "ten.evilkit", limit).unwrap();
                assert_eq!(read.bytes.len(), kept, "limit {limit}");
            }
        }
        assert_eq!(
            directory
                .path()
                .read(SourceKind::Kit, "ten.evilkit", 0)
                .unwrap()
                .path,
            Some(directory.path().join("ten.evilkit"))
        );
    }

    #[test]
    fn a_bank_over_the_limit_from_memory_is_refused_and_one_not_text_says_so_first() {
        let mut long = vec![b' '; MAX_BANK_BYTES as usize + 1];
        let mut memory = MemorySources::default();
        memory.insert(SourceKind::Kit, "long.evilkit", long.clone());
        assert_eq!(
            crate::load_drum_kit("long.evilkit", &memory)
                .unwrap_err()
                .to_string(),
            "invalid drum bank: bank exceeds 128 MiB"
        );
        long[0] = 0xff;
        memory.insert(SourceKind::Kit, "long.evilkit", long);
        assert_eq!(
            crate::load_drum_kit("long.evilkit", &memory)
                .unwrap_err()
                .to_string(),
            "invalid drum bank: stream did not contain valid UTF-8"
        );
    }

    #[test]
    fn a_patch_larger_than_a_bank_may_be_still_loads_from_a_directory_and_from_memory() {
        let mut large = patch_bytes();
        large.resize(MAX_BANK_BYTES as usize + 2, b' ');
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("large.json"), &large).unwrap();
        let expected = evil_synth::preset("lead").unwrap();
        assert_eq!(
            crate::load_patch("large.json", directory.path()).unwrap(),
            expected
        );
        let mut memory = MemorySources::default();
        memory.insert(SourceKind::Patch, "large.json", large);
        assert_eq!(crate::load_patch("large.json", &memory).unwrap(), expected);
    }

    #[test]
    fn a_patch_in_memory_that_is_not_text_is_named_by_its_reference() {
        let mut memory = MemorySources::default();
        memory.insert(SourceKind::Patch, "binary.json", vec![0xff, 0xfe]);
        assert_eq!(
            crate::load_patch("binary.json", &memory)
                .unwrap_err()
                .to_string(),
            "could not read synth patch binary.json: stream did not contain valid UTF-8"
        );
    }

    #[test]
    fn a_patch_and_a_kit_under_one_reference_are_two_entries_and_both_resolve() {
        let mut memory = MemorySources::default();
        memory.insert(SourceKind::Patch, "shared.json", patch_bytes());
        memory.insert(SourceKind::Kit, "shared.json", kit_bytes());
        assert_eq!(
            crate::load_patch("shared.json", &memory).unwrap(),
            evil_synth::preset("lead").unwrap()
        );
        assert_eq!(
            crate::load_drum_kit("shared.json", &memory).unwrap(),
            DrumKit::from_bytes(&kit_bytes()).unwrap()
        );
        let render = crate::render_project(&project_naming("shared.json", "shared.json"), &memory);
        assert!(render.is_ok());
    }

    #[test]
    fn a_share_holds_what_the_set_held_when_it_was_taken() {
        let mut memory = MemorySources::default();
        memory.insert(SourceKind::Patch, "lead.json", patch_bytes());
        let before = memory.shared();
        memory.insert(SourceKind::Kit, "drums.evilkit", kit_bytes());
        let after = memory.shared();
        assert!(
            before
                .read(SourceKind::Patch, "lead.json", u64::MAX)
                .is_ok()
        );
        assert!(matches!(
            before.read(SourceKind::Kit, "drums.evilkit", u64::MAX),
            Err(SourceError::NotGiven { .. })
        ));
        assert!(
            after
                .read(SourceKind::Kit, "drums.evilkit", u64::MAX)
                .is_ok()
        );
        let snapshot =
            crate::RenderSnapshot::new(project_naming("lead.json", "drums.evilkit"), before);
        assert!(
            snapshot
                .resolve(&crate::RenderCancellation::default())
                .is_err()
        );
    }

    #[test]
    fn a_reference_is_a_key_byte_for_byte_and_one_not_held_is_named_once() {
        for (patch, kit) in [
            ("lead.json", "drums.evilkit"),
            ("../lead.json", "../kits/drums.evilkit"),
            ("/srv/sounds/lead.json", "/srv/sounds/drums.evilkit"),
        ] {
            let project = project_naming(patch, kit);
            let mut memory = MemorySources::default();
            memory.insert(SourceKind::Patch, patch, patch_bytes());
            memory.insert(SourceKind::Kit, kit, kit_bytes());
            assert!(crate::render_project(&project, &memory).is_ok(), "{patch}");

            let mut without_kit = MemorySources::default();
            without_kit.insert(SourceKind::Patch, patch, patch_bytes());
            without_kit.insert(SourceKind::Kit, format!("./{kit}"), kit_bytes());
            without_kit.insert(SourceKind::Patch, kit, kit_bytes());
            assert_eq!(
                crate::render_project(&project, &without_kit)
                    .err()
                    .unwrap()
                    .to_string(),
                format!(
                    "could not resolve instrument source {kit}: {kit} is not among the files given"
                )
            );
            assert_eq!(
                crate::load_patch(patch, &MemorySources::default())
                    .unwrap_err()
                    .to_string(),
                format!("{patch} is not among the files given")
            );
            assert!(matches!(
                crate::load_drum_kit(kit, &MemorySources::default()),
                Err(crate::Error::Source(SourceError::NotGiven { .. }))
            ));
        }
    }

    #[test]
    fn required_sources_are_the_files_a_project_names_once_each_in_instrument_order() {
        let mut project = Project::new("Required");
        for instrument in [
            Instrument::drum_kit("Bank", "drums"),
            Instrument::synth("Upper", "Lead.JSON"),
            Instrument::synth("Preset", "lead"),
            Instrument::synth("Capitalised preset", "Lead"),
            Instrument::drum_kit("Built in", "maxwell"),
            Instrument::drum_kit("Capitalised built in", "Chiptune"),
            Instrument::synth("Repeat", "Lead.JSON"),
            Instrument::drum_kit("Kit named like a patch", "Lead.JSON"),
            Instrument::drum_kit("Repeat kit", "drums"),
            Instrument::synth("Silent", "unplayed.json"),
        ] {
            project.add_instrument(instrument).unwrap();
        }
        assert_eq!(
            required_sources(&project),
            vec![
                (SourceKind::Kit, "drums".to_owned()),
                (SourceKind::Patch, "Lead.JSON".to_owned()),
                (SourceKind::Kit, "Chiptune".to_owned()),
                (SourceKind::Kit, "Lead.JSON".to_owned()),
                (SourceKind::Patch, "unplayed.json".to_owned()),
            ]
        );
        assert!(is_built_in(SourceKind::Patch, "Lead"));
        assert!(!is_built_in(SourceKind::Patch, "lead.Json"));
        assert!(is_built_in(SourceKind::Kit, "chiptune"));
        assert!(!is_built_in(SourceKind::Kit, "Maxwell"));
    }

    #[test]
    fn built_in_kits_match_every_registry_slug_in_exact_lowercase_only() {
        for &slug in evil_beats::KIT_PRESET_NAMES {
            assert!(
                is_built_in(SourceKind::Kit, slug),
                "{slug} should be built in"
            );
        }
        for mixed_case in ["Maxwell", "Chiptune", "Breakbeat", "Analog-808", "Glitch"] {
            assert!(
                !is_built_in(SourceKind::Kit, mixed_case),
                "{mixed_case} must remain an external file reference"
            );
        }
    }
}
