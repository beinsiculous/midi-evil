//! What the browser judges of a zip of track stems or arrangement parts before its place is asked
//! for, in the command's frame: whether there is anything to export, whether any entry is more
//! than the worker renders alone, and whether the archive's bytes and its entries are within the
//! browser's limits. Nothing here lays a part out or reads a pattern's notes more than once:
//! every pattern is read once, every part and direct note once, and the tempo map is prepared
//! once and searched, so the whole is linear in the project but for the searches. An entry's
//! length runs to its notes' end and its sound's tail, as its render's does.
//!
//! The worker judges the archive's bytes and its entries again, exactly, as it makes them; what
//! is judged here may refuse a batch the worker would have made, since it counts the tracks and
//! parts the worker's plan skips for having no notes.

use std::borrow::Cow;

use evil_project::{Part, Pattern, Project, Track};

use super::work::{
    PatternFacts, RENDER_LIMIT_EVENTS, SongFacts, TEMPO_WORK_LIMIT, direct_event_count,
    tempo_steps, tempo_work,
};
use super::{
    EACH_TRACK_MEBIBYTES_A_MINUTE, Judged, KIT_TRACK_MEBIBYTES, KIT_TRACK_MEBIBYTES_A_MINUTE,
    LONGEST_TRACK_MEBIBYTES_A_MINUTE, MEASURED_SAMPLE_RATE, REQUEST_TIMES_OVER, SoundFiles,
    WAV_BYTES_MEBIBYTES_A_MINUTE, controller_index_mebibytes, expanded_event_mebibytes,
    plays_a_kit, uses_voice_controller_index, voice_controller_count,
};
use crate::render_elsewhere::ZipBatch;

/// The largest archive the browser makes, in bytes: at it, the whole browser grew by under a
/// gibibyte over the costliest entry's render, the copy to a place and the download, in both
/// browsers, the archive written to a file of the origin's private file system as it was made.
const ZIP_LIMIT_BYTES: u64 = 3 * 1_024 * 1_024 * 1_024;

/// The most entries a zip holds: the most at which the worker's work apart from rendering stayed
/// under ten minutes on a project at the open limit, and its memory within the bound.
const ZIP_LIMIT_ENTRIES: u64 = 5_000;

/// The most an entry's render is estimated to cost the worker, in mebibytes: under the WAV's
/// bound, since one browser keeps its copy of a WAV let go as the zip's worker begins.
const ZIP_ENTRY_MEBIBYTES: f64 = 768.0;

/// What the zip's worker holds apart from any entry, in mebibytes: a batch of a mebibyte or two
/// is under the module's own base.
const ZIP_WORKER_BASE_MEBIBYTES: f64 = 2.0;

/// A minute of sixteen-bit stereo at the rate the estimate's minutes are scaled to.
const WAV_BYTES_A_MINUTE: f64 = MEASURED_SAMPLE_RATE * 4.0 * 60.0;

/// The header of a WAV the worker encodes: sixteen-bit PCM, two channels.
pub(crate) const WAV_HEADER_BYTES: u64 = 44;

/// What a stored zip spends on an entry beside its name and its bytes — its local header and its
/// record in the directory — and on its end record. The pair of `evil-render-worker`'s `zip.rs`,
/// held to it by a test.
pub(crate) const ZIP_LOCAL_HEADER_BYTES: u64 = 30;
pub(crate) const ZIP_DIRECTORY_RECORD_BYTES: u64 = 46;
pub(crate) const ZIP_END_RECORD_BYTES: u64 = 22;

/// The limits a zip is judged by: the browser's own, or the gate's shrunk ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ZipLimits {
    pub(crate) bytes: u64,
    pub(crate) entries: u64,
}

impl Default for ZipLimits {
    fn default() -> Self {
        Self {
            bytes: ZIP_LIMIT_BYTES,
            entries: ZIP_LIMIT_ENTRIES,
        }
    }
}

/// What a zip is judged before, or once its request is gathered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ZipJudgement {
    Fits,
    /// An entry is more than the worker renders alone, lays out more events than a command may,
    /// or the batch walks the tempo map too far.
    TooMuchToRender,
    TooLarge,
    TooManyEntries,
}

/// Each way a negative control of the gate's breaks the estimate, to see a row fail; none,
/// outside the gate's bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct EstimateBroken {
    pub(crate) muted_tracks_left_out: bool,
    pub(crate) a_pattern_read_for_every_part: bool,
    pub(crate) events_unbounded: bool,
    pub(crate) repeats_uncounted: bool,
    pub(crate) tempo_work_unbounded: bool,
    pub(crate) events_left_out_of_the_tempo_work: bool,
    pub(crate) names_slugged_for_every_entry: bool,
    pub(crate) archive_without_tails: bool,
}

/// What a zip's batch is estimated to be, before its request is gathered.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ZipEstimate {
    /// The tracks or parts, those the worker will skip among them.
    entries: u64,
    /// The costliest entry's render, in mebibytes of the worker's memory, its request apart.
    costliest_entry_mebibytes: f64,
    /// The most events any one entry lays out.
    most_events: u64,
    tempo_work: u64,
    archive_bytes: u64,
    broken: EstimateBroken,
}

impl ZipEstimate {
    /// The estimate of a zip of `batch` of `project`, or `None` when there is nothing to export:
    /// no track with a direct note or a part, or for parts no part.
    /// Its loaded sound files' tails are read from `files`.
    pub(crate) fn of(
        project: &Project,
        files: &dyn SoundFiles,
        batch: ZipBatch,
        broken: EstimateBroken,
    ) -> Option<Self> {
        let candidates: Vec<(usize, &Track)> = project
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| match batch {
                ZipBatch::Stems => !track.notes.is_empty() || !track.parts.is_empty(),
                ZipBatch::Parts => !track.parts.is_empty(),
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let timing = PreparedTiming::of(project);
        let song = Judged::of(project, SongFacts::of(project), files);
        // The pattern's facts, borrowed since a part may share them with thousands of others,
        // and under the gate's control the events the part lays out, counted by laying it out.
        let facts_of = |part: &Part| -> (Cow<'_, PatternFacts>, Option<u64>) {
            let pattern = project.patterns.get(part.pattern);
            match pattern {
                Some(pattern) if broken.a_pattern_read_for_every_part => (
                    Cow::Owned(PatternFacts::of(pattern)),
                    Some(laid_out_events(pattern, part)),
                ),
                _ => match song.facts.of_part(part) {
                    Some(facts) => (Cow::Borrowed(facts), None),
                    None => (Cow::Owned(PatternFacts::default()), None),
                },
            }
        };
        let mut all_events: u64 = 0;
        let mut estimate = Self {
            entries: 0,
            costliest_entry_mebibytes: 0.0,
            most_events: 0,
            tempo_work: 0,
            archive_bytes: ZIP_END_RECORD_BYTES,
            broken,
        };
        let pattern_slugs: Vec<u64> = match batch {
            ZipBatch::Stems => Vec::new(),
            ZipBatch::Parts => project
                .patterns
                .iter()
                .map(|pattern| pattern_slug_bytes(&pattern.name))
                .collect(),
        };
        for (track_index, track) in candidates {
            let estimated = !(broken.muted_tracks_left_out && track.muted);
            let uses_controller_index = uses_voice_controller_index(project, track);
            let kit = plays_a_kit(project, track);
            let tail = song.tail(track) + song.send_tail;
            let archived_tail = if broken.archive_without_tails {
                0.0
            } else {
                tail
            };
            let (stem_bytes, track_slug) = stem_name_bytes(track_index, &track.name);
            let parts = track.parts.iter().map(|part| {
                let (facts, laid_out) = facts_of(part);
                let repeats = if broken.repeats_uncounted {
                    1
                } else {
                    facts.repeats(part, None)
                };
                (
                    part,
                    PartFacts {
                        bound_tick: part
                            .start_tick
                            .saturating_add(part.length_ticks)
                            .saturating_add(facts.longest_note_ticks),
                        events: laid_out.unwrap_or(repeats.saturating_mul(facts.events)),
                        voice_controllers: if uses_controller_index {
                            repeats.saturating_mul(facts.voice_controllers)
                        } else {
                            0
                        },
                    },
                )
            });
            match batch {
                ZipBatch::Stems => {
                    let mut bound_tick = track
                        .notes
                        .iter()
                        .map(|note| note.start_tick.saturating_add(note.duration_ticks))
                        .max()
                        .unwrap_or(0);
                    let mut events = direct_event_count(track, None);
                    let mut voice_controllers = if uses_controller_index {
                        voice_controller_count(&track.controllers, None)
                    } else {
                        0
                    };
                    for (_, part) in parts {
                        bound_tick = bound_tick.max(part.bound_tick);
                        events = events.saturating_add(part.events);
                        voice_controllers =
                            voice_controllers.saturating_add(part.voice_controllers);
                    }
                    let name_bytes = if broken.names_slugged_for_every_entry {
                        evil_render::stem_file_name(track_index, &track.name).len() as u64
                    } else {
                        stem_bytes
                    };
                    let bytes =
                        (timing.minutes_to(bound_tick) + archived_tail) * WAV_BYTES_A_MINUTE;
                    estimate.count(name_bytes, bytes, events, &mut all_events);
                    if estimated {
                        estimate.charge(
                            &timing,
                            0,
                            (bound_tick, tail),
                            events,
                            voice_controllers,
                            kit,
                        );
                    }
                }
                ZipBatch::Parts => {
                    for (part_index, (part, facts)) in parts.enumerate() {
                        let name_bytes = if broken.names_slugged_for_every_entry {
                            let pattern_name = project
                                .patterns
                                .get(part.pattern)
                                .map_or("", |pattern| pattern.name.as_str());
                            evil_render::part_file_name(
                                track_index,
                                &track.name,
                                part_index,
                                pattern_name,
                            )
                            .len() as u64
                        } else {
                            let pattern_slug = pattern_slugs
                                .get(part.pattern)
                                .copied()
                                .unwrap_or(FALLBACK_PART_SLUG_BYTES);
                            part_name_bytes(track_index, track_slug, part_index, pattern_slug)
                        };
                        let end_tick = part.start_tick.saturating_add(part.length_ticks);
                        let bytes = (timing.minutes_to(end_tick) + archived_tail
                            - timing.minutes_to(part.start_tick))
                            * WAV_BYTES_A_MINUTE;
                        estimate.count(name_bytes, bytes, facts.events, &mut all_events);
                        if estimated {
                            estimate.charge(
                                &timing,
                                part.start_tick,
                                (facts.bound_tick, tail),
                                facts.events,
                                facts.voice_controllers,
                                kit,
                            );
                        }
                    }
                }
            }
        }
        // The table is built in one pass. A part also looks up its crop start.
        let walks_per_entry = if batch == ZipBatch::Parts { 2 } else { 1 };
        let event_walks = if broken.events_left_out_of_the_tempo_work {
            0
        } else {
            all_events
        };
        estimate.tempo_work = tempo_work(
            tempo_steps(project),
            estimate.entries.saturating_mul(walks_per_entry),
            event_walks,
        );
        Some(estimate)
    }

    /// Counts one entry whose name is `name_bytes` long and about `bytes` of sound, laying out
    /// `events`.
    fn count(&mut self, name_bytes: u64, bytes: f64, events: u64, all_events: &mut u64) {
        let entry_bytes = ZIP_LOCAL_HEADER_BYTES
            .saturating_add(ZIP_DIRECTORY_RECORD_BYTES)
            .saturating_add(name_bytes.saturating_mul(2))
            .saturating_add(WAV_HEADER_BYTES)
            .saturating_add(bytes.max(0.0).ceil() as u64);
        self.entries = self.entries.saturating_add(1);
        self.archive_bytes = self.archive_bytes.saturating_add(entry_bytes);
        *all_events = all_events.saturating_add(events);
    }

    /// Charges the worker for an entry rendered alone from the song's start to `bound_tick` and
    /// its tail of `tail` minutes past it, laying out `events`, keeping the sound from
    /// `kept_from_tick`: the WAV's terms, one track the longest and the only one, no silence past
    /// it, a kit's own cost when it plays one, and the events'.
    fn charge(
        &mut self,
        timing: &PreparedTiming,
        kept_from_tick: u64,
        (bound_tick, tail): (u64, f64),
        events: u64,
        voice_controllers: u64,
        kit: bool,
    ) {
        let length = timing.minutes_to(bound_tick) + tail;
        let kept = (length - timing.minutes_to(kept_from_tick)).max(0.0);
        let kit_mebibytes = if kit {
            KIT_TRACK_MEBIBYTES_A_MINUTE * length + KIT_TRACK_MEBIBYTES
        } else {
            0.0
        };
        let mebibytes = (LONGEST_TRACK_MEBIBYTES_A_MINUTE + EACH_TRACK_MEBIBYTES_A_MINUTE) * length
            + kit_mebibytes
            + WAV_BYTES_MEBIBYTES_A_MINUTE * kept
            + ZIP_WORKER_BASE_MEBIBYTES
            + controller_index_mebibytes(voice_controllers)
            + expanded_event_mebibytes(events);
        self.costliest_entry_mebibytes = self.costliest_entry_mebibytes.max(mebibytes);
        self.most_events = self.most_events.max(events);
    }

    /// Whether the batch fits `limits` and the worker, its request of `request_bytes` sent to
    /// every entry's render.
    pub(crate) fn judge(&self, limits: ZipLimits, request_bytes: usize) -> ZipJudgement {
        let request_mebibytes = request_bytes as f64 / 1_048_576.0;
        if self.entries > limits.entries {
            ZipJudgement::TooManyEntries
        } else if self.costliest_entry_mebibytes + REQUEST_TIMES_OVER * request_mebibytes
            > ZIP_ENTRY_MEBIBYTES
            || (!self.broken.events_unbounded && self.most_events > RENDER_LIMIT_EVENTS)
            || (!self.broken.tempo_work_unbounded && self.tempo_work > TEMPO_WORK_LIMIT)
        {
            ZipJudgement::TooMuchToRender
        } else if self.archive_bytes > limits.bytes {
            ZipJudgement::TooLarge
        } else {
            ZipJudgement::Fits
        }
    }
}

/// The byte length of a part's name when its pattern is missing: evil-render's fallback slug.
const FALLBACK_PART_SLUG_BYTES: u64 = "part".len() as u64;
/// What a name holds besides its slugs: `.wav` after them.
const WAV_SUFFIX_BYTES: u64 = ".wav".len() as u64;

/// A count shown with at least `width` digits, as a file name's `{:0width$}` writes it.
fn digits(count: usize, width: u64) -> u64 {
    (count.checked_ilog10().unwrap_or(0) as u64 + 1).max(width)
}

/// A track's stem's name's length and its slug's, the name made once by evil-render itself: a
/// name of megabytes is read once a track, never once an entry.
fn stem_name_bytes(track_index: usize, track_name: &str) -> (u64, u64) {
    let stem = evil_render::stem_file_name(track_index, track_name).len() as u64;
    // `{:02}-{slug}.wav`
    (
        stem,
        stem - digits(track_index + 1, 2) - 1 - WAV_SUFFIX_BYTES,
    )
}

/// A pattern's slug's length in a part's name, the name made once by evil-render itself.
fn pattern_slug_bytes(pattern_name: &str) -> u64 {
    // `01-track__part-0001-{slug}.wav`
    let around = "01-track__part-0001-".len() as u64 + WAV_SUFFIX_BYTES;
    evil_render::part_file_name(0, "", 0, pattern_name).len() as u64 - around
}

/// A part's name's length, `{:02}-{track}__part-{:04}-{pattern}.wav`, from its slugs' lengths.
fn part_name_bytes(
    track_index: usize,
    track_slug: u64,
    part_index: usize,
    pattern_slug: u64,
) -> u64 {
    digits(track_index + 1, 2)
        + 1
        + track_slug
        + "__part-".len() as u64
        + digits(part_index + 1, 4)
        + 1
        + pattern_slug
        + WAV_SUFFIX_BYTES
}

/// What a part lays out, without laying it out.
struct PartFacts {
    /// Where its sound may last ring: its end and its pattern's longest note past it, since a
    /// note may begin at its last tick.
    bound_tick: u64,
    events: u64,
    voice_controllers: u64,
}

/// The events a part lays out, counted by laying out every repeat of its pattern event by event:
/// what the estimate must never do, the gate's control's mistake, costing the parts times their
/// repeats times the pattern's events.
fn laid_out_events(pattern: &Pattern, part: &Part) -> u64 {
    let length_ticks = pattern.length_ticks.max(1);
    let mut events: u64 = 0;
    let mut repeat_tick: u64 = 0;
    while repeat_tick < part.length_ticks {
        let inside = |tick: u64| repeat_tick.saturating_add(tick) < part.length_ticks;
        events += pattern
            .notes
            .iter()
            .filter(|note| inside(note.start_tick))
            .count() as u64
            + pattern
                .pitch_bends
                .iter()
                .filter(|event| inside(event.tick))
                .count() as u64
            + pattern
                .aftertouch
                .iter()
                .filter(|event| inside(event.tick))
                .count() as u64
            + pattern
                .controllers
                .iter()
                .filter(|event| inside(event.tick))
                .count() as u64
            + pattern
                .mixer_automation
                .iter()
                .filter(|event| inside(event.tick))
                .count() as u64;
        repeat_tick = repeat_tick.saturating_add(length_ticks);
    }
    events
}

/// The project's tempo map turned to seconds once, so a tick is turned to minutes by a search
/// rather than a walk: each change's tick, the seconds from the song's start to it, and the tempo
/// from it on, summed in the order `Performance::seconds_at` sums them.
struct PreparedTiming {
    changes: Vec<(u64, f64, u32)>,
    ticks_per_quarter: f64,
    sample_rate: f64,
}

impl PreparedTiming {
    /// The project's map; an invalid one counts nothing, which the render refuses and says why.
    fn of(project: &Project) -> Self {
        let mut changes = Vec::new();
        let mut ticks_per_quarter = 1.0;
        if let Ok(timing) = project.timing() {
            ticks_per_quarter = f64::from(timing.ticks_per_quarter);
            changes = timing
                .timed_tempo_changes()
                .map(|(change, elapsed)| (change.tick, elapsed, change.microseconds_per_quarter))
                .collect();
        }
        Self {
            changes,
            ticks_per_quarter,
            sample_rate: f64::from(project.sample_rate),
        }
    }

    /// As `platform::minutes_to`.
    fn minutes_to(&self, tick: u64) -> f64 {
        let after = self
            .changes
            .partition_point(|(change_tick, _, _)| *change_tick <= tick);
        let Some((change_tick, elapsed, microseconds)) = after
            .checked_sub(1)
            .and_then(|index| self.changes.get(index))
        else {
            return 0.0;
        };
        let seconds = elapsed
            + (tick - change_tick) as f64 * f64::from(*microseconds)
                / (self.ticks_per_quarter * 1_000_000.0);
        seconds * self.sample_rate / MEASURED_SAMPLE_RATE / 60.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::NoSoundFiles;
    use evil_project::{ControllerEvent, Instrument, Note, PitchBend, TempoChange};

    fn note(start_tick: u64, duration_ticks: u64) -> Note {
        Note {
            pitch: 60,
            velocity: 100,
            start_tick,
            duration_ticks,
        }
    }

    /// A project at 120 beats a minute, 48 kHz, so 480 ticks are half a second.
    fn project() -> Project {
        let mut project = Project::new("Zip");
        project.sample_rate = 48_000;
        project
    }

    fn add_track(project: &mut Project, name: &str, track: Track) -> usize {
        let instrument = project
            .add_instrument(Instrument::synth(name, "lead"))
            .unwrap();
        project
            .add_track(Track {
                name: name.to_owned(),
                instrument,
                ..track
            })
            .unwrap();
        project.tracks.len() - 1
    }

    fn pattern(project: &mut Project, length_ticks: u64, notes: Vec<Note>) -> usize {
        project
            .add_pattern(Pattern {
                name: "Pattern".to_owned(),
                length_ticks,
                notes,
                ..Pattern::default()
            })
            .unwrap()
    }

    fn part(pattern: usize, start_tick: u64, length_ticks: u64) -> Part {
        Part {
            pattern,
            start_tick,
            length_ticks,
        }
    }

    fn estimate(project: &Project, batch: ZipBatch) -> ZipEstimate {
        ZipEstimate::of(project, &NoSoundFiles, batch, EstimateBroken::default()).unwrap()
    }

    /// A built-in sound's tail, in minutes at 48 kHz.
    fn tail_of(kind: evil_render::SourceKind, reference: &str) -> f64 {
        evil_render::built_in_tail_seconds(kind, reference).unwrap() / 60.0
    }

    /// The built-in lead's tail, in minutes at 48 kHz.
    fn lead_tail() -> f64 {
        tail_of(evil_render::SourceKind::Patch, "lead")
    }

    /// Minutes at 120 beats a minute.
    fn minutes(ticks: u64) -> f64 {
        ticks as f64 / 480.0 / 2.0 / 60.0
    }

    #[test]
    fn the_headers_counted_are_the_workers_own() {
        use evil_render_worker::zip;
        assert_eq!(ZIP_LOCAL_HEADER_BYTES, zip::LOCAL_HEADER_BYTES);
        assert_eq!(ZIP_DIRECTORY_RECORD_BYTES, zip::DIRECTORY_RECORD_BYTES);
        assert_eq!(ZIP_END_RECORD_BYTES, zip::END_RECORD_BYTES);
        let sound = evil_synth::StereoSound {
            left: vec![0.0; 100],
            right: vec![0.0; 100],
            sample_rate: 48_000,
        };
        assert_eq!(
            sound.to_wav_bytes().unwrap().len() as u64,
            WAV_HEADER_BYTES + 100 * 4
        );
    }

    #[test]
    fn nothing_to_export_is_no_track_with_a_note_or_a_part_and_for_parts_no_part() {
        let mut empty = project();
        add_track(&mut empty, "Silent", Track::default());
        assert!(
            ZipEstimate::of(
                &empty,
                &NoSoundFiles,
                ZipBatch::Stems,
                EstimateBroken::default()
            )
            .is_none()
        );
        let mut direct = project();
        add_track(
            &mut direct,
            "Direct",
            Track {
                notes: vec![note(0, 480)],
                ..Track::default()
            },
        );
        assert!(
            ZipEstimate::of(
                &direct,
                &NoSoundFiles,
                ZipBatch::Stems,
                EstimateBroken::default()
            )
            .is_some()
        );
        assert!(
            ZipEstimate::of(
                &direct,
                &NoSoundFiles,
                ZipBatch::Parts,
                EstimateBroken::default()
            )
            .is_none()
        );
        // A part whose pattern has no note is still a part: the worker's plan finds it empty.
        let mut empty_part = project();
        let silent = pattern(&mut empty_part, 1_920, Vec::new());
        add_track(
            &mut empty_part,
            "Parts",
            Track {
                parts: vec![part(silent, 0, 1_920)],
                ..Track::default()
            },
        );
        assert_eq!(estimate(&empty_part, ZipBatch::Parts).entries, 1);
        assert_eq!(estimate(&empty_part, ZipBatch::Stems).entries, 1);
    }

    #[test]
    fn a_parts_bound_is_its_end_and_its_patterns_longest_note_and_a_tracks_the_later_of_its_own() {
        let mut project = project();
        // A one-beat part whose pattern's note lasts a minute: it may ring a minute past the part.
        let long_note = pattern(&mut project, 480, vec![note(0, 480), note(0, 57_600)]);
        add_track(
            &mut project,
            "Short part",
            Track {
                notes: vec![note(0, 480)],
                parts: vec![part(long_note, 960, 480)],
                ..Track::default()
            },
        );
        let parts = estimate(&project, ZipBatch::Parts);
        let bound = 960 + 480 + 57_600;
        // Each entry runs on to its sound's tail, and lays out its notes.
        let length = minutes(bound) + lead_tail();
        let expected = (LONGEST_TRACK_MEBIBYTES_A_MINUTE + EACH_TRACK_MEBIBYTES_A_MINUTE) * length
            + WAV_BYTES_MEBIBYTES_A_MINUTE * (length - minutes(960))
            + ZIP_WORKER_BASE_MEBIBYTES
            + expanded_event_mebibytes(2);
        assert!(
            (parts.costliest_entry_mebibytes - expected).abs() < 1e-9,
            "{} {expected}",
            parts.costliest_entry_mebibytes
        );
        let stems = estimate(&project, ZipBatch::Stems);
        let expected = (LONGEST_TRACK_MEBIBYTES_A_MINUTE
            + EACH_TRACK_MEBIBYTES_A_MINUTE
            + WAV_BYTES_MEBIBYTES_A_MINUTE)
            * length
            + ZIP_WORKER_BASE_MEBIBYTES
            + expanded_event_mebibytes(3);
        assert!((stems.costliest_entry_mebibytes - expected).abs() < 1e-9);
    }

    #[test]
    fn a_kits_stem_is_charged_a_kits_cost_beside_a_synths() {
        let mut project = project();
        let length = 3 * 60 * 2 * 480;
        add_track(
            &mut project,
            "Lead",
            Track {
                notes: vec![note(0, length)],
                ..Track::default()
            },
        );
        let synth = estimate(&project, ZipBatch::Stems).costliest_entry_mebibytes;
        project.instruments[0] = Instrument::drum_kit("Kit", "maxwell");
        let kit = estimate(&project, ZipBatch::Stems).costliest_entry_mebibytes;
        // Each runs on to its own sound's tail.
        let kit_tail = tail_of(evil_render::SourceKind::Kit, "maxwell");
        let longer = (LONGEST_TRACK_MEBIBYTES_A_MINUTE
            + EACH_TRACK_MEBIBYTES_A_MINUTE
            + WAV_BYTES_MEBIBYTES_A_MINUTE)
            * (kit_tail - lead_tail());
        let expected = longer
            + KIT_TRACK_MEBIBYTES_A_MINUTE * (minutes(length) + kit_tail)
            + KIT_TRACK_MEBIBYTES;
        assert!((kit - synth - expected).abs() < 1e-9, "{kit} {synth}");
    }

    #[test]
    fn a_stem_is_refused_from_about_seven_minutes_of_its_track_muted_or_not() {
        for muted in [false, true] {
            for (minutes_long, fits) in [(7, true), (8, false)] {
                let mut project = project();
                add_track(
                    &mut project,
                    "Long",
                    Track {
                        muted,
                        notes: vec![note(0, minutes_long * 60 * 2 * 480)],
                        ..Track::default()
                    },
                );
                add_track(
                    &mut project,
                    "Short",
                    Track {
                        notes: vec![note(0, 480)],
                        ..Track::default()
                    },
                );
                let judged = estimate(&project, ZipBatch::Stems).judge(ZipLimits::default(), 0);
                assert_eq!(
                    judged == ZipJudgement::Fits,
                    fits,
                    "{minutes_long} minutes, muted {muted}: {judged:?}"
                );
            }
        }
    }

    #[test]
    fn the_request_is_charged_four_and_a_half_times_over_to_the_costliest_entry() {
        let mut project = project();
        add_track(
            &mut project,
            "Long",
            Track {
                notes: vec![note(0, 7 * 60 * 2 * 480)],
                ..Track::default()
            },
        );
        let estimate = estimate(&project, ZipBatch::Stems);
        assert_eq!(estimate.judge(ZipLimits::default(), 0), ZipJudgement::Fits);
        assert_eq!(
            estimate.judge(ZipLimits::default(), 10 * 1_048_576),
            ZipJudgement::TooMuchToRender
        );
    }

    #[test]
    fn zip_charges_the_scoped_controller_index_for_stems_and_parts() {
        let mut project = project();
        let pattern = pattern(&mut project, 100, vec![note(0, 10)]);
        let track = add_track(
            &mut project,
            "Muted",
            Track {
                muted: true,
                notes: vec![note(0, 10)],
                parts: vec![part(pattern, 0, 250)],
                ..Track::default()
            },
        );
        let plain_stem = estimate(&project, ZipBatch::Stems).costliest_entry_mebibytes;
        let plain_part = estimate(&project, ZipBatch::Parts).costliest_entry_mebibytes;
        let controller = ControllerEvent {
            tick: 0,
            controller: 1,
            value: 64,
        };
        project.tracks[track].controllers = vec![controller; 2];
        project.patterns[pattern].controllers.push(ControllerEvent {
            controller: 11,
            ..controller
        });

        // Each controller is laid out as an event besides: five for the stem, three for the part.
        let stem = estimate(&project, ZipBatch::Stems).costliest_entry_mebibytes;
        let part = estimate(&project, ZipBatch::Parts).costliest_entry_mebibytes;
        let stem_index = stem - plain_stem - expanded_event_mebibytes(5);
        let part_index = part - plain_part - expanded_event_mebibytes(3);
        assert!((stem_index - 5.0 * 4.0 / 1_048_576.0).abs() < 1e-12);
        assert!((part_index - 3.0 * 4.0 / 1_048_576.0).abs() < 1e-12);

        project.tracks[track].instrument = project
            .add_instrument(Instrument::drum_kit("Drums", "maxwell"))
            .unwrap();
        let kit_stem = estimate(&project, ZipBatch::Stems).costliest_entry_mebibytes;
        let kit_part = estimate(&project, ZipBatch::Parts).costliest_entry_mebibytes;
        // A kit costs more than the plain synth, but no index: the same kit without them costs
        // the same but for their events.
        project.tracks[track].controllers.clear();
        project.patterns[pattern].controllers.clear();
        let without = estimate(&project, ZipBatch::Stems).costliest_entry_mebibytes;
        assert!((without - (kit_stem - expanded_event_mebibytes(5))).abs() < 1e-12);
        let without = estimate(&project, ZipBatch::Parts).costliest_entry_mebibytes;
        assert!((without - (kit_part - expanded_event_mebibytes(3))).abs() < 1e-12);
    }

    #[test]
    fn a_parts_events_are_its_repeats_the_last_partial_one_whole_by_every_kind_of_its_patterns() {
        let mut project = project();
        let busy = project
            .add_pattern(Pattern {
                name: "Busy".to_owned(),
                length_ticks: 100,
                notes: vec![note(0, 10), note(50, 10)],
                pitch_bends: vec![PitchBend { tick: 5, value: 1 }],
                controllers: vec![
                    ControllerEvent {
                        tick: 5,
                        controller: 1,
                        value: 1,
                    },
                    ControllerEvent {
                        tick: 99,
                        controller: 11,
                        value: 1,
                    },
                ],
                ..Pattern::default()
            })
            .unwrap();
        add_track(
            &mut project,
            "Parts",
            Track {
                notes: vec![note(0, 10)],
                controllers: vec![ControllerEvent {
                    tick: 0,
                    controller: 1,
                    value: 0,
                }],
                // Two and a half repeats, counted three; and one of exactly two.
                parts: vec![part(busy, 0, 250), part(busy, 1_000, 200)],
                ..Track::default()
            },
        );
        assert_eq!(estimate(&project, ZipBatch::Parts).most_events, 3 * 5);
        assert_eq!(
            estimate(&project, ZipBatch::Stems).most_events,
            2 + 3 * 5 + 2 * 5
        );
        let uncounted = ZipEstimate::of(
            &project,
            &NoSoundFiles,
            ZipBatch::Parts,
            EstimateBroken {
                repeats_uncounted: true,
                ..EstimateBroken::default()
            },
        )
        .unwrap();
        assert_eq!(uncounted.most_events, 5);
    }

    /// A muted track of `parts` parts, each repeating a one-tick pattern of one note over
    /// `length_ticks`, in a short song.
    fn repeated(parts: usize, length_ticks: u64) -> Project {
        let mut project = project();
        // Ticks as fine as a project has, so five million of them are well under a minute.
        project.ticks_per_quarter = u16::MAX;
        let tick = pattern(&mut project, 1, vec![note(0, 1)]);
        add_track(
            &mut project,
            "Repeats",
            Track {
                muted: true,
                parts: (0..parts).map(|_| part(tick, 0, length_ticks)).collect(),
                ..Track::default()
            },
        );
        project
    }

    #[test]
    fn an_entry_over_the_events_limit_is_too_much_and_a_batch_is_judged_by_its_own_entries() {
        let at = estimate(&repeated(1, RENDER_LIMIT_EVENTS), ZipBatch::Parts);
        assert_eq!(at.judge(ZipLimits::default(), 0), ZipJudgement::Fits);
        let over = estimate(&repeated(1, RENDER_LIMIT_EVENTS + 1), ZipBatch::Parts);
        assert_eq!(
            over.judge(ZipLimits::default(), 0),
            ZipJudgement::TooMuchToRender
        );
        // Three parts each within the limit, whose track's sum is not: their parts are made, and
        // their stem is not.
        let three = repeated(3, RENDER_LIMIT_EVENTS / 2);
        assert_eq!(
            estimate(&three, ZipBatch::Parts).judge(ZipLimits::default(), 0),
            ZipJudgement::Fits
        );
        assert_eq!(
            estimate(&three, ZipBatch::Stems).judge(ZipLimits::default(), 0),
            ZipJudgement::TooMuchToRender
        );
        let unbounded = ZipEstimate::of(
            &repeated(1, RENDER_LIMIT_EVENTS + 1),
            &NoSoundFiles,
            ZipBatch::Parts,
            EstimateBroken {
                events_unbounded: true,
                ..EstimateBroken::default()
            },
        )
        .unwrap();
        assert_eq!(unbounded.judge(ZipLimits::default(), 0), ZipJudgement::Fits);
    }

    /// `tracks` tracks of one note each over `changes` tempo changes, one every beat.
    fn over_tempo_changes(tracks: usize, changes: u64) -> Project {
        let mut project = project();
        project.tempo_changes = (1..=changes)
            .map(|change| TempoChange {
                tick: change * 480,
                bpm: if change % 2 == 0 { 120.0 } else { 121.0 },
            })
            .collect();
        for track in 0..tracks {
            add_track(
                &mut project,
                &format!("Track {track}"),
                Track {
                    notes: vec![note(0, 480)],
                    ..Track::default()
                },
            );
        }
        project
    }

    #[test]
    fn the_tempo_budget_counts_table_passes_and_event_walks() {
        let project = over_tempo_changes(3, 9);
        let estimate = estimate(&project, ZipBatch::Stems);
        // Ten steps a walk, the first tempo among them; three entries of one note each.
        assert_eq!(estimate.tempo_work, 10 * (3 + 3 * 3));
        let left_out = ZipEstimate::of(
            &project,
            &NoSoundFiles,
            ZipBatch::Stems,
            EstimateBroken {
                events_left_out_of_the_tempo_work: true,
                ..EstimateBroken::default()
            },
        )
        .unwrap();
        assert_eq!(left_out.tempo_work, 10 * 3);
    }

    #[test]
    fn the_tempo_budget_admits_dense_maps_but_still_bounds_event_walks() {
        assert_eq!(
            estimate(&over_tempo_changes(39, 36_000), ZipBatch::Stems)
                .judge(ZipLimits::default(), 0),
            ZipJudgement::Fits
        );

        let mut over = over_tempo_changes(1, 20_000);
        let repeated = pattern(&mut over, 1, vec![note(0, 1); 20]);
        over.tracks[0].parts.push(part(repeated, 0, 65_000));
        for batch in [ZipBatch::Stems, ZipBatch::Parts] {
            assert_eq!(
                estimate(&over, batch).judge(ZipLimits::default(), 0),
                ZipJudgement::TooMuchToRender
            );
            let unbounded = ZipEstimate::of(
                &over,
                &NoSoundFiles,
                batch,
                EstimateBroken {
                    tempo_work_unbounded: true,
                    ..EstimateBroken::default()
                },
            )
            .unwrap();
            assert_eq!(unbounded.judge(ZipLimits::default(), 0), ZipJudgement::Fits);
            let left_out = ZipEstimate::of(
                &over,
                &NoSoundFiles,
                batch,
                EstimateBroken {
                    events_left_out_of_the_tempo_work: true,
                    ..EstimateBroken::default()
                },
            )
            .unwrap();
            assert_eq!(left_out.judge(ZipLimits::default(), 0), ZipJudgement::Fits);
        }
    }

    #[test]
    fn five_thousand_one_note_parts_over_three_thousand_changes_pass() {
        let mut project = over_tempo_changes(0, 3_000);
        let one = pattern(&mut project, 480, vec![note(0, 480)]);
        add_track(
            &mut project,
            "Parts",
            Track {
                muted: true,
                // Each at the song's start: a part is rendered from there, so a late one costs
                // the worker the minutes before it.
                parts: (0..5_000).map(|_| part(one, 0, 480)).collect(),
                ..Track::default()
            },
        );
        assert_eq!(
            estimate(&project, ZipBatch::Parts).judge(ZipLimits::default(), 0),
            ZipJudgement::Fits
        );
    }

    #[test]
    fn the_prepared_map_turns_ticks_to_the_minutes_the_walk_does() {
        let project = over_tempo_changes(1, 200);
        let timing = PreparedTiming::of(&project);
        for tick in [0, 1, 479, 480, 481, 50_000, 96_000, 96_001, 1_000_000] {
            assert_eq!(
                timing.minutes_to(tick),
                super::super::minutes_to(&project, tick)
            );
        }
        let mut invalid = project.clone();
        invalid.tempo_changes[0].tick = 0;
        assert_eq!(PreparedTiming::of(&invalid).minutes_to(96_000), 0.0);
    }

    #[test]
    fn the_archives_bytes_are_each_entrys_minutes_at_the_projects_rate_with_the_headers() {
        let mut project = project();
        project.sample_rate = 44_100;
        let one = pattern(&mut project, 480, vec![note(0, 480)]);
        add_track(
            &mut project,
            "A",
            Track {
                notes: vec![note(0, 480 * 120)],
                parts: vec![part(one, 0, 480 * 2)],
                ..Track::default()
            },
        );
        add_track(
            &mut project,
            "B",
            Track {
                parts: vec![part(one, 480 * 4, 480)],
                ..Track::default()
            },
        );
        // Every entry's sound runs on to the lead's tail.
        let tail = lead_tail() * 60.0;
        let sound = |seconds: f64| ((seconds + tail) * 44_100.0 * 4.0) as u64;
        let header = |name: &str| {
            ZIP_LOCAL_HEADER_BYTES
                + ZIP_DIRECTORY_RECORD_BYTES
                + 2 * name.len() as u64
                + WAV_HEADER_BYTES
        };
        // Each entry's sound is rounded up from the minutes: a byte or two over, never under.
        let within_rounding = |estimated: u64, exact: u64| {
            assert!(
                (exact..=exact + 2).contains(&estimated),
                "{estimated} for {exact}"
            );
        };
        let stems = estimate(&project, ZipBatch::Stems);
        // A stem runs from the song's start to its track's bound, the second track's its part's
        // end and its pattern's longest note.
        within_rounding(
            stems.archive_bytes,
            ZIP_END_RECORD_BYTES
                + header("01-a.wav")
                + sound(60.0)
                + header("02-b.wav")
                + sound(2.0 + 0.5 + 0.5),
        );
        // A part is its own length.
        let parts = estimate(&project, ZipBatch::Parts);
        within_rounding(
            parts.archive_bytes,
            ZIP_END_RECORD_BYTES
                + header("01-a__part-0001-pattern.wav")
                + sound(1.0)
                + header("02-b__part-0001-pattern.wav")
                + sound(0.5),
        );
        let limits = ZipLimits {
            bytes: parts.archive_bytes,
            entries: 2,
        };
        assert_eq!(parts.judge(limits, 0), ZipJudgement::Fits);
        let smaller = ZipLimits {
            bytes: parts.archive_bytes - 1,
            entries: 2,
        };
        assert_eq!(parts.judge(smaller, 0), ZipJudgement::TooLarge);
        let fewer = ZipLimits {
            bytes: u64::MAX,
            entries: 1,
        };
        assert_eq!(parts.judge(fewer, 0), ZipJudgement::TooManyEntries);
    }

    #[test]
    fn a_muted_track_left_out_of_the_estimate_lets_its_long_stem_through() {
        let mut project = project();
        add_track(
            &mut project,
            "Long",
            Track {
                muted: true,
                notes: vec![note(0, 10 * 60 * 2 * 480)],
                ..Track::default()
            },
        );
        assert_eq!(
            estimate(&project, ZipBatch::Stems).judge(ZipLimits::default(), 0),
            ZipJudgement::TooMuchToRender
        );
        let broken = EstimateBroken {
            muted_tracks_left_out: true,
            ..EstimateBroken::default()
        };
        assert_eq!(
            ZipEstimate::of(&project, &NoSoundFiles, ZipBatch::Stems, broken)
                .unwrap()
                .judge(ZipLimits::default(), 0),
            ZipJudgement::Fits
        );
    }

    #[test]
    fn the_estimate_reads_each_pattern_once_however_many_parts_share_it() {
        // Twenty thousand parts of a pattern of twenty thousand notes: four hundred million
        // notes, were each part to read its pattern. Read once a pattern, it is quick.
        let mut project = project();
        let notes = (0..20_000).map(|index| note(index, 1)).collect();
        let dense = pattern(&mut project, 20_000, notes);
        add_track(
            &mut project,
            "Dense",
            Track {
                parts: (0..20_000).map(|index| part(dense, index, 1)).collect(),
                ..Track::default()
            },
        );
        let started = std::time::Instant::now();
        let estimate = estimate(&project, ZipBatch::Parts);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(estimate.entries, 20_000);
    }

    #[test]
    fn the_controls_lay_out_counts_the_events_of_whole_repeats_and_never_more_than_the_estimate() {
        // The gate's control is to cost what laying every part out costs, not to answer otherwise:
        // a part of whole repeats lays out the events the estimate counts, and a part that cuts
        // its last repeat short lays out fewer than the estimate's bound.
        for (part_ticks, laid_out) in [(2_880, 2_880), (2_885, 2_885)] {
            let mut project = project();
            let packed = pattern(
                &mut project,
                10,
                (0..10).map(|tick| note(tick, 1)).collect(),
            );
            add_track(
                &mut project,
                "Packed",
                Track {
                    parts: vec![part(packed, 0, part_ticks)],
                    ..Track::default()
                },
            );
            let counted = estimate(&project, ZipBatch::Parts).most_events;
            let broken = EstimateBroken {
                a_pattern_read_for_every_part: true,
                ..EstimateBroken::default()
            };
            let by_laying_out = ZipEstimate::of(&project, &NoSoundFiles, ZipBatch::Parts, broken)
                .unwrap()
                .most_events;
            assert_eq!(by_laying_out, laid_out);
            assert_eq!(counted, part_ticks.div_ceil(10) * 10);
            assert!(by_laying_out <= counted);
        }
    }

    /// Names no slug reads well: empty, all separators, beyond ASCII, controls, over the slug's
    /// bound, and the bound's edge where a separator falls at its last byte.
    const HOSTILE_NAMES: [&str; 9] = [
        "",
        "///",
        "a/b\\c:d",
        "..",
        "ctl\u{1}\u{1f}\u{7f}",
        "éééé",
        "Long xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
        "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstu x yz",
        "Twin",
    ];

    #[test]
    fn each_names_length_is_evil_renders_names_length() {
        for track_index in [0, 8, 9, 98, 99, 999, 12_345] {
            for track_name in HOSTILE_NAMES {
                let (stem, track_slug) = stem_name_bytes(track_index, track_name);
                assert_eq!(
                    stem,
                    evil_render::stem_file_name(track_index, track_name).len() as u64,
                    "{track_index} {track_name:?}"
                );
                for part_index in [0, 8, 9, 998, 9_998, 9_999, 123_456] {
                    for pattern_name in HOSTILE_NAMES {
                        let name = evil_render::part_file_name(
                            track_index,
                            track_name,
                            part_index,
                            pattern_name,
                        );
                        assert_eq!(
                            part_name_bytes(
                                track_index,
                                track_slug,
                                part_index,
                                pattern_slug_bytes(pattern_name)
                            ),
                            name.len() as u64,
                            "{name}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_long_name_shared_by_every_part_is_slugged_once() {
        // Five thousand parts of one pattern on one track, both named by four mebibytes of
        // separators, which a slug reads to their end: twenty gigabytes read, were each entry
        // slugged; read once a name, it is quick.
        let mut project = project();
        let long = "-".repeat(4 * 1_048_576);
        let beat = pattern(&mut project, 480, vec![note(0, 480)]);
        project.patterns[beat].name = long.clone();
        add_track(
            &mut project,
            &long,
            Track {
                parts: (0..5_000).map(|_| part(beat, 0, 480)).collect(),
                ..Track::default()
            },
        );
        let started = std::time::Instant::now();
        let estimate = estimate(&project, ZipBatch::Parts);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(estimate.entries, 5_000);
    }

    #[test]
    fn names_slugged_once_count_the_bytes_names_slugged_for_every_entry_do() {
        let mut project = project();
        for (index, name) in HOSTILE_NAMES.iter().enumerate() {
            let pattern = pattern(&mut project, 480, vec![note(0, 480)]);
            project.patterns[pattern].name = (*name).to_owned();
            add_track(
                &mut project,
                &format!("{name}."),
                Track {
                    notes: vec![note(0, 480)],
                    parts: (0..=index).map(|_| part(pattern, 0, 480)).collect(),
                    ..Track::default()
                },
            );
        }
        for batch in [ZipBatch::Stems, ZipBatch::Parts] {
            let slugged = ZipEstimate::of(
                &project,
                &NoSoundFiles,
                batch,
                EstimateBroken {
                    names_slugged_for_every_entry: true,
                    ..EstimateBroken::default()
                },
            )
            .unwrap();
            assert_eq!(
                estimate(&project, batch).archive_bytes,
                slugged.archive_bytes,
                "{batch:?}"
            );
        }
    }

    /// A loaded patch of the tail it holds, in seconds, for every reference.
    struct LoadedTail(f64);

    impl SoundFiles for LoadedTail {
        fn tail_seconds(&self, _kind: evil_render::SourceKind, _reference: &str) -> Option<f64> {
            Some(self.0)
        }
    }

    #[test]
    fn stems_that_each_fit_but_whose_tails_pass_the_archive_s_size_are_too_large() {
        let mut project = project();
        for index in 0..300 {
            let instrument = project
                .add_instrument(Instrument::synth("Long", "long.json"))
                .unwrap();
            project
                .add_track(Track {
                    name: format!("T{index}"),
                    instrument,
                    notes: vec![note(0, 960)],
                    ..Track::default()
                })
                .unwrap();
        }
        let judged = |files: &dyn SoundFiles| {
            ZipEstimate::of(&project, files, ZipBatch::Stems, EstimateBroken::default())
                .unwrap()
                .judge(ZipLimits::default(), 0)
        };
        // A minute and ten seconds of tail on each: 300 stems of about 13.6 MB.
        assert_eq!(judged(&LoadedTail(70.0)), ZipJudgement::TooLarge);
        assert_eq!(judged(&NoSoundFiles), ZipJudgement::Fits);
        // The gate's control counts the archive without the tails each entry is still charged.
        let without_tails = ZipEstimate::of(
            &project,
            &LoadedTail(70.0),
            ZipBatch::Stems,
            EstimateBroken {
                archive_without_tails: true,
                ..EstimateBroken::default()
            },
        )
        .unwrap();
        assert_eq!(
            without_tails.judge(ZipLimits::default(), 0),
            ZipJudgement::Fits
        );
    }

    #[test]
    fn a_part_naming_a_missing_pattern_costs_nothing_and_divides_by_nothing() {
        let mut project = project();
        let track = add_track(
            &mut project,
            "Lost",
            Track {
                notes: vec![note(0, 480)],
                ..Track::default()
            },
        );
        let missing = project.patterns.len() + 7;
        project.tracks[track].parts.push(part(missing, 0, 960));
        // The stem lays out its own note alone, and the part nothing.
        assert_eq!(estimate(&project, ZipBatch::Stems).most_events, 1);
        assert_eq!(estimate(&project, ZipBatch::Parts).most_events, 0);
        let browser = crate::platform::Platform::Browser;
        assert!(!browser.renders_too_much(&project, &NoSoundFiles, None, 0, Default::default()));
        assert!(!browser.wav_renders_too_much(
            &project,
            &NoSoundFiles,
            0,
            None,
            0,
            Default::default()
        ));
        assert!(!browser.exports_too_much(&project, 0, Default::default()));
    }
}
