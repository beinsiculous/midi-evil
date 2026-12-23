//! A zip of the track stems or the arrangement parts, made as the desktop makes their folder: the
//! batch planned with `evil-render`'s plan and named with its names, one snapshot resolved over
//! the planned scopes, and each entry in order rendered, encoded as the desktop's WAV, and handed
//! to a sink with its local header the moment it is made, so the worker never holds two entries.
//! The archive's bytes and its entries are counted exactly as it goes, and the batch refused the
//! moment it cannot fit the limits it was given.

use evil_project::Project;
use evil_render::{RenderCancellation, RenderProgress, RenderSnapshot};

use super::{failure, sources_of};
use crate::crc::crc32;
use crate::wire::{
    Answer, DosTime, Failure, FailureStage, GivenFile, MadeFigures, MadeKind, ZipBatch, ZipRefusal,
};
use crate::zip::{MOST_BYTES, MOST_ENTRIES, ZipError, ZipWriter};

/// Where a zip's bytes go, in order, each write at the end of the last.
pub trait Sink {
    /// Writes all of `bytes`, or says why it could not.
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError>;
}

/// Why a sink did not take its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SinkError {
    /// The store is full: the batch is refused, not failed.
    Full,
    /// Anything else, in the store's words.
    Failed(String),
}

/// A sink that keeps every byte in order: the native tests'.
#[derive(Debug, Default)]
pub struct Concatenating(pub Vec<u8>);

impl Sink for Concatenating {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkError> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

/// What the gate's worker is asked to do wrong while it makes a zip: a stand-in for a failure, or
/// a negative control's breakage. Nothing outside the gate's worker sets any of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ZipBreakage {
    /// Every entry's CRC written as zero.
    pub crc_of_zeros: bool,
    /// Each entry's size in the directory a byte more than its header's.
    pub size_wrong_in_the_directory: bool,
    pub bytes_limit_unheld: bool,
    pub entries_limit_unheld: bool,
    /// The render of the entry at this place in the plan fails, counted from zero.
    pub failing_entry: Option<usize>,
    /// The worker panics as it reaches the entry at this place, counted from zero: a trap
    /// mid-batch, after the entries before it were written.
    pub panicking_entry: Option<usize>,
}

/// What a zip's request orders, apart from where its bytes go.
pub struct ZipOrder {
    pub project_text: String,
    pub files: Vec<GivenFile>,
    pub batch: ZipBatch,
    pub modified: DosTime,
    pub limit_bytes: u64,
    pub limit_entries: u64,
}

/// The zip `order` asks for, written to `sink`: its figures once its directory is written, or
/// its refusal, or its failure. Whatever it answers, the sink may hold part of an archive: what
/// it is written to is the caller's to remove.
pub fn make_zip(order: ZipOrder, sink: &mut dyn Sink, breakage: ZipBreakage) -> Answer {
    make_zip_reporting(order, sink, breakage, &mut |_| {})
}

/// As `make_zip`, telling `report` how many entries are written, before the first and after each.
pub fn make_zip_reporting(
    order: ZipOrder,
    sink: &mut dyn Sink,
    breakage: ZipBreakage,
    report: &mut dyn FnMut(RenderProgress),
) -> Answer {
    match zip_batch(order, sink, breakage, report) {
        Ok(answer) => answer,
        Err(Ended::Refused(refusal)) => Answer::ZipRefused(refusal),
        Err(Ended::Failed(failure)) => Answer::Failed(failure),
        Err(Ended::FileChanged(place)) => Answer::FileChanged { place },
    }
}

/// How a batch ended before it was made.
enum Ended {
    Refused(ZipRefusal),
    Failed(Failure),
    /// The given file at this place is not what its inspection read.
    FileChanged(usize),
}

impl From<Failure> for Ended {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

impl From<SinkError> for Ended {
    fn from(error: SinkError) -> Self {
        match error {
            SinkError::Full => Self::Refused(ZipRefusal::NoRoom),
            SinkError::Failed(message) => Self::Failed(failure(FailureStage::Render, message)),
        }
    }
}

fn zip_batch(
    order: ZipOrder,
    sink: &mut dyn Sink,
    breakage: ZipBreakage,
    report: &mut dyn FnMut(RenderProgress),
) -> Result<Answer, Ended> {
    let ZipOrder {
        project_text,
        files,
        batch,
        modified,
        limit_bytes,
        limit_entries,
    } = order;
    let project = Project::from_json(&project_text)
        .map_err(|error| failure(FailureStage::Resolution, error))?;
    drop(project_text);
    let plan = match batch {
        ZipBatch::Stems => evil_render::stem_export_plan(&project, None),
        ZipBatch::Parts => evil_render::part_export_plan(&project, None, None),
    }
    .map_err(|error| failure(FailureStage::Resolution, error))?;
    if plan.exports.is_empty() {
        return Err(Ended::Refused(ZipRefusal::NothingToExport));
    }
    let entries = plan.exports.len() as u64;
    if entries > MOST_ENTRIES || (entries > limit_entries && !breakage.entries_limit_unheld) {
        return Err(Ended::Refused(ZipRefusal::TooManyEntries {
            limit: if entries > MOST_ENTRIES {
                MOST_ENTRIES
            } else {
                limit_entries
            },
        }));
    }
    let scopes = plan.exports.iter().map(|export| export.scope).collect();
    let sources = sources_of(files).map_err(Ended::FileChanged)?;
    let snapshot = RenderSnapshot::with_scopes(project, sources, scopes);
    // Nothing cancels a batch here: the page cancels one by ending the worker.
    let cancellation = RenderCancellation::default();
    snapshot
        .resolve(&cancellation)
        .map_err(|error| failure(FailureStage::Resolution, error))?;
    let mut writer = ZipWriter::new(modified);
    let mut figures = MadeFigures {
        kind: MadeKind::Zip {
            entries_made: 0,
            entries_skipped: plan.skipped,
        },
        note_count: 0,
        track_count: 0,
        native_only_automation_events: 0,
        unsupported_controller_events: 0,
        unsupported_mixer_automation_events: 0,
        skipped_drum_notes: 0,
    };
    let mut progress = RenderProgress {
        rendered_tracks: 0,
        tracks: plan.exports.len(),
    };
    report(progress);
    for (place, export) in plan.exports.iter().enumerate() {
        let entry_failed = |error: &dyn std::fmt::Display| {
            failure(
                FailureStage::Render,
                format!("{}: {error}", export.file_name),
            )
        };
        if breakage.failing_entry == Some(place) {
            return Err(entry_failed(&"the gate failed this entry's render").into());
        }
        if breakage.panicking_entry == Some(place) {
            panic!("the gate asked for a panic");
        }
        let output = evil_render::render_snapshot_scoped(&snapshot, export.scope, &cancellation)
            .map_err(|error| entry_failed(&error))?;
        let bytes = output
            .sound
            .to_wav_bytes_with_cancellation(&cancellation)
            .map_err(|error| entry_failed(&error))?;
        figures.note_count += output.note_count;
        figures.track_count += output.track_count;
        figures.unsupported_controller_events += output.unsupported_controller_events;
        figures.unsupported_mixer_automation_events += output.unsupported_mixer_automation_events;
        figures.skipped_drum_notes += output.skipped_drum_notes;
        // The sound is let go before its bytes are written: the entry's bytes are all it holds.
        drop(output);
        let size = bytes.len() as u64;
        let refused_as_too_large = Ended::Refused(ZipRefusal::TooLarge {
            limit_bytes: limit_bytes.min(MOST_BYTES),
        });
        match writer.bytes_with(&export.file_name, size) {
            Ok(total) if total > limit_bytes && !breakage.bytes_limit_unheld => {
                return Err(refused_as_too_large);
            }
            Ok(_) => {}
            Err(ZipError::TooLarge) => return Err(refused_as_too_large),
            Err(error) => return Err(failure(FailureStage::Render, error).into()),
        }
        let crc = if breakage.crc_of_zeros {
            0
        } else {
            crc32(&bytes)
        };
        let header = writer
            .local_header(&export.file_name, size, crc)
            .map_err(|error| failure(FailureStage::Render, error))?;
        #[cfg(feature = "gate")]
        if breakage.size_wrong_in_the_directory {
            writer.misstate_the_last_size();
        }
        sink.write(&header)?;
        sink.write(&bytes)?;
        if let MadeKind::Zip { entries_made, .. } = &mut figures.kind {
            *entries_made += 1;
        }
        progress.rendered_tracks += 1;
        report(progress);
    }
    sink.write(&writer.directory())?;
    Ok(Answer::MadeInStore {
        figures,
        size: writer.bytes_with_the_directory(),
    })
}
