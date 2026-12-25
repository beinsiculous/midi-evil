//! Reading a synth patch or a drum kit out of a loaded file, for a view that plays it: where files
//! are kept elsewhere the application holds none of a loaded file's bytes, so the one file of the
//! sound in hand is read when it is needed. The reading belongs to whoever holds it: let go, for
//! another track, file or document, what it still answers goes nowhere.

use std::time::Duration;

use evil_synth::Patch;
use web_time::Instant;

use super::{FilesKeptElsewhere, last_component};
use crate::files_elsewhere::{
    HeldFile, LIVE_PATCH_LIMIT_BYTES, LIVE_SAMPLE_LIMIT_BYTES, ReadAnswer, ReadHandle,
};
use crate::speech;

/// One loaded file being read whole.
pub(in crate::app) struct LoadedFileReading {
    file: HeldFile,
    handle: Box<dyn ReadHandle>,
    since: Instant,
    deadline: Duration,
}

impl LoadedFileReading {
    pub(super) fn begin(files: &mut FilesKeptElsewhere, file: HeldFile) -> Self {
        Self {
            // One byte more, so that a file that grew is told from one that did not.
            handle: files.seam.read(&file, file.size + 1),
            file,
            since: Instant::now(),
            deadline: files.deadline,
        }
    }

    /// Nothing yet, then once the file's bytes, or none where it could not be read or has changed.
    pub(super) fn answer(&mut self) -> Option<Option<Vec<u8>>> {
        match self.handle.answer() {
            None if self.since.elapsed() < self.deadline => None,
            None | Some(ReadAnswer::Failed(_)) => Some(None),
            Some(ReadAnswer::Read(bytes)) => {
                Some((bytes.len() as u64 == self.file.size).then_some(bytes))
            }
        }
    }
}

pub(in crate::app) struct PatchReading(LoadedFileReading);

impl PatchReading {
    /// Begins to read `file`, or says why it is not read.
    pub(in crate::app) fn begin(
        files: &mut FilesKeptElsewhere,
        file: HeldFile,
    ) -> Result<Self, String> {
        // Its size bounds how long reading its text holds a frame, before a byte of it is here.
        if file.size > LIVE_PATCH_LIMIT_BYTES {
            return Err(speech::keyboard::SAMPLES_TOO_LARGE.to_owned());
        }
        Ok(Self(LoadedFileReading::begin(files, file)))
    }

    /// Nothing yet, then once the patch, or the sentence that says why there is none.
    pub(in crate::app) fn answer(&mut self) -> Option<Result<Patch, String>> {
        Some(match self.0.answer()? {
            Some(bytes) => parsed(&bytes),
            None => {
                let name = last_component(&self.0.file.name);
                Err(speech::keyboard::patch_not_loaded(
                    &speech::sounds::loaded_file_unread(name),
                ))
            }
        })
    }
}

fn parsed(bytes: &[u8]) -> Result<Patch, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| speech::keyboard::patch_not_loaded(&error.to_string()))?;
    Patch::from_json_within(text, LIVE_SAMPLE_LIMIT_BYTES).map_err(|error| match error {
        evil_synth::Error::SamplesTooLarge => speech::keyboard::SAMPLES_TOO_LARGE.to_owned(),
        error => speech::keyboard::patch_not_loaded(&error.to_string()),
    })
}
