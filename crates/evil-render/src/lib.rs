#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex, MutexGuard,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use evil_beats::{DrumKit, KitHit};
use evil_project::{Instrument, InstrumentSource, MixerAutomationEvent, MixerParameter, Project};
pub use evil_synth::RenderCancellation;
use evil_synth::{
    MonoTrack, Patch, SEND_COUNT, SendBus, StereoSound, StereoTrack, SynthAftertouch,
    SynthController, SynthNote, SynthPitchBend, SynthTempoChange, mix_stereo_analyzed,
    mix_stereo_with_sends_and_tempo_analyzed,
    mix_stereo_with_sends_and_tempo_analyzed_range_and_cancellation,
};
use thiserror::Error;

mod export;
mod sources;
mod tails;

pub use export::{
    ExportPlan, ExportSpec, part_export_plan, part_file_name, stem_export_plan, stem_file_name,
};
use sources::built_in_kit;
pub use sources::{
    InstrumentSources, MemorySources, SourceBytes, SourceError, SourceKind, instrument_reference,
    is_built_in, required_sources,
};
pub use tails::{
    SoundCosts, built_in_sound_costs, built_in_tail_seconds, channel_tail_seconds,
    send_tail_seconds,
};

/// Selects the original project material included in a render.
/// Track and timeline-part indices are zero-based positions in the original project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderScope {
    FullMix,
    Track {
        track_index: usize,
    },
    TrackPart {
        track_index: usize,
        part_index: usize,
    },
}

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] evil_project::Error),
    #[error(transparent)]
    Synth(#[from] evil_synth::Error),
    #[error(transparent)]
    Beats(#[from] evil_beats::Error),
    #[error("could not read synth patch {path}: {source}")]
    PatchIo {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("the project has no unmuted notes to render")]
    NoNotes,
    #[error("invalid playback range: {0}")]
    InvalidSection(String),
    #[error("invalid render selection: {0}")]
    InvalidSelection(String),
    #[error("render selection is empty: {0}")]
    EmptySelection(String),
    #[error("could not resolve instrument source {source}: {error}")]
    InstrumentResolution {
        source: String,
        #[source]
        error: Box<Error>,
    },
    /// A file the project names that the sources given do not hold.
    #[error(transparent)]
    Source(SourceError),
}

enum ResolvedInstrument {
    Synth(Box<Patch>),
    DrumKit(Box<DrumKit>),
}

/// A project, the sources its references resolve against, requested scopes, and cached
/// instrument resolutions.
pub struct RenderSnapshot {
    project: Project,
    sources: Arc<dyn InstrumentSources + Send + Sync>,
    scopes: Vec<RenderScope>,
    range: Option<(u64, Option<u64>)>,
    instruments: Mutex<Vec<Option<Arc<ResolvedInstrument>>>>,
    initial_resolution_complete: AtomicBool,
    loads_in_progress: AtomicUsize,
}

impl RenderSnapshot {
    pub fn new(project: Project, sources: impl InstrumentSources + Send + Sync + 'static) -> Self {
        Self::with_scopes(project, sources, vec![RenderScope::FullMix])
    }

    pub fn with_scopes(
        project: Project,
        sources: impl InstrumentSources + Send + Sync + 'static,
        scopes: Vec<RenderScope>,
    ) -> Self {
        Self::with_scopes_and_range(project, sources, scopes, None)
    }

    pub fn with_range(
        project: Project,
        sources: impl InstrumentSources + Send + Sync + 'static,
        start_tick: u64,
        end_tick: Option<u64>,
    ) -> Self {
        Self::with_scopes_and_range(
            project,
            sources,
            vec![RenderScope::FullMix],
            Some((start_tick, end_tick)),
        )
    }

    pub fn with_scopes_and_range(
        project: Project,
        sources: impl InstrumentSources + Send + Sync + 'static,
        scopes: Vec<RenderScope>,
        range: Option<(u64, Option<u64>)>,
    ) -> Self {
        let instrument_count = project.instruments.len();
        Self {
            project,
            sources: sources.shared(),
            scopes,
            range,
            instruments: Mutex::new((0..instrument_count).map(|_| None).collect()),
            initial_resolution_complete: AtomicBool::new(false),
            loads_in_progress: AtomicUsize::new(0),
        }
    }

    pub fn is_resolved(&self) -> bool {
        self.initial_resolution_complete.load(Ordering::Acquire)
    }

    pub fn is_resolving(&self) -> bool {
        self.loads_in_progress.load(Ordering::Acquire) != 0
    }

    fn begin_resolution(&self) -> ResolutionActivity<'_> {
        self.loads_in_progress.fetch_add(1, Ordering::AcqRel);
        ResolutionActivity(self)
    }

    fn instruments(&self) -> MutexGuard<'_, Vec<Option<Arc<ResolvedInstrument>>>> {
        self.instruments
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn resolve(&self, cancellation: &RenderCancellation) -> Result<(), Error> {
        cancellation.check()?;
        if self.is_resolved() {
            return Ok(());
        }
        let _activity = self.begin_resolution();
        let end_tick = self.range.and_then(|(_, end_tick)| end_tick);
        let required_tracks =
            tracks_a_render_resolves(&self.project, &self.scopes, end_tick, cancellation)?;
        for (track_index, required) in required_tracks.into_iter().enumerate() {
            if required {
                self.resolve_instrument(self.project.tracks[track_index].instrument, cancellation)?;
            }
        }
        self.initial_resolution_complete
            .store(true, Ordering::Release);
        Ok(())
    }

    fn resolve_instrument(
        &self,
        instrument: usize,
        cancellation: &RenderCancellation,
    ) -> Result<Arc<ResolvedInstrument>, Error> {
        cancellation.check()?;
        if let Some(resolved) = self
            .instruments()
            .get(instrument)
            .and_then(Option::as_ref)
            .cloned()
        {
            return Ok(resolved);
        }
        let _activity = self.begin_resolution();
        let settings = self.project.instruments.get(instrument).ok_or_else(|| {
            Error::InvalidSelection(format!("instrument index {instrument} does not exist"))
        })?;
        let source = match &settings.source {
            InstrumentSource::Synth { patch } => patch,
            InstrumentSource::DrumKit { kit, .. } => kit,
        };
        let resolved = match &settings.source {
            InstrumentSource::Synth { patch } => load_patch(patch, self.sources.as_ref())
                .map(|patch| ResolvedInstrument::Synth(Box::new(patch))),
            InstrumentSource::DrumKit { kit, .. } => load_drum_kit(kit, self.sources.as_ref())
                .map(|kit| ResolvedInstrument::DrumKit(Box::new(kit))),
        }
        .map_err(|error| Error::InstrumentResolution {
            source: source.clone(),
            error: Box::new(error),
        })?;
        cancellation.check()?;
        let resolved = Arc::new(resolved);
        let mut instruments = self.instruments();
        Ok(instruments[instrument]
            .get_or_insert_with(|| resolved.clone())
            .clone())
    }

    fn resolved_instrument(
        &self,
        instrument: usize,
        cancellation: &RenderCancellation,
    ) -> Result<Arc<ResolvedInstrument>, Error> {
        self.resolve_instrument(instrument, cancellation)
    }
}

/// Which of `project`'s tracks a render of `scopes`, cut at `end_tick` when it has one, resolves
/// the instrument of: each track the scoped performance still holds once the timeline is cut at
/// the end. A muted track outside an explicit stem, a track with nothing to perform and one whose
/// every event is at or after the end are left out; a track with an event before the end is kept,
/// a controller before the section's start among them, since it shapes what the section plays.
/// `RenderSnapshot::resolve` resolves by this, and a front end that gathers a render's files
/// elsewhere asks it which to send.
pub fn tracks_a_render_resolves(
    project: &Project,
    scopes: &[RenderScope],
    end_tick: Option<u64>,
    cancellation: &RenderCancellation,
) -> Result<Vec<bool>, Error> {
    project.validate()?;
    let mut required_tracks = vec![false; project.tracks.len()];
    for &scope in scopes {
        cancellation.check()?;
        let mut input = scoped_project(project, scope)?;
        if let Some(end) = end_tick {
            input.truncate_timeline(end);
        }
        for track in input.to_performance()?.tracks {
            required_tracks[track.track_index] = true;
        }
    }
    Ok(required_tracks)
}

struct ResolutionActivity<'a>(&'a RenderSnapshot);

impl Drop for ResolutionActivity<'_> {
    fn drop(&mut self) {
        self.0.loads_in_progress.fetch_sub(1, Ordering::AcqRel);
    }
}

/// How far a render has got: how many of its tracks are rendered. Once all of them are, they are
/// being mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderProgress {
    pub rendered_tracks: usize,
    pub tracks: usize,
}

pub struct RenderOutput {
    pub sound: StereoSound,
    pub mix_analysis: evil_synth::MixAnalysis,
    pub channel_meters: Vec<(usize, evil_synth::ChannelMeter)>,
    pub note_count: usize,
    pub track_count: usize,
    pub unsupported_controller_events: usize,
    pub unsupported_mixer_automation_events: usize,
    pub skipped_drum_notes: usize,
}

/// A built-in preset by name, or a patch file the sources hold. A patch is read whole, with no
/// limit.
pub fn load_patch(
    source: &str,
    sources: &(impl InstrumentSources + ?Sized),
) -> Result<Patch, Error> {
    if is_built_in(SourceKind::Patch, source) {
        return Ok(evil_synth::preset(source)?);
    }
    let read = sources
        .read(SourceKind::Patch, source, u64::MAX)
        .map_err(|error| match error {
            SourceError::Io { path, error, .. } => Error::PatchIo {
                path,
                source: error,
            },
            not_given @ SourceError::NotGiven { .. } => Error::Source(not_given),
        })?;
    let path = read.path.unwrap_or_else(|| PathBuf::from(source));
    patch_from_bytes(&read.bytes, path)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_patch_file(path: &Path) -> Result<Patch, Error> {
    let bytes = std::fs::read(path).map_err(|source| Error::PatchIo {
        path: path.to_path_buf(),
        source,
    })?;
    patch_from_bytes(&bytes, path.to_path_buf())
}

/// What reading a file that is not text has always said, in the standard library's words. A patch
/// given as bytes is checked where it lies, with no copy, and says the same.
const NOT_TEXT: &str = "stream did not contain valid UTF-8";

/// A patch's bytes as text, reported by `path` when they are not text.
fn patch_from_bytes(bytes: &[u8], path: PathBuf) -> Result<Patch, Error> {
    let json = std::str::from_utf8(bytes).map_err(|_| Error::PatchIo {
        path,
        source: std::io::Error::new(std::io::ErrorKind::InvalidData, NOT_TEXT),
    })?;
    Ok(Patch::from_json(json)?)
}

/// A built-in kit by name, or a bank file the sources hold, read under the bank's limit.
pub fn load_drum_kit(
    source: &str,
    sources: &(impl InstrumentSources + ?Sized),
) -> Result<DrumKit, Error> {
    if let Some(built_in) = built_in_kit(source) {
        return Ok(evil_beats::kit_preset(built_in)?);
    }
    let read = sources
        .read(SourceKind::Kit, source, evil_beats::MAX_BANK_BYTES)
        .map_err(|error| match error {
            SourceError::Io { error, .. } => {
                Error::Beats(evil_beats::Error::InvalidKit(error.to_string()))
            }
            not_given @ SourceError::NotGiven { .. } => Error::Source(not_given),
        })?;
    Ok(DrumKit::from_bytes(&read.bytes)?)
}

pub fn render_audition(patch: &Patch) -> Result<RenderOutput, Error> {
    patch.validate()?;
    let patch = patch.with_applied_performance();
    let patch = patch.as_ref();
    let notes = [SynthNote {
        start_seconds: 0.0,
        duration_seconds: f64::from(patch.duration_seconds),
        pitch: 60,
        velocity: 100,
    }];
    let mixed = if patch.has_stereo_sample() {
        let sound = evil_synth::render_notes_stereo_dry(patch, &notes)?;
        mix_stereo_with_sends_and_tempo_analyzed(
            &[],
            &[StereoTrack {
                sound: &sound,
                gain: 1.0,
                pan: 0.0,
                waveshaper: patch.waveshaper.as_ref(),
                delay: patch.delay.as_ref(),
                controllers: &[],
                automation: &[],
                inserts: &[],
                send_gains: [0.0; SEND_COUNT],
                dc_block: patch.uses_output_dc_block(),
            }],
            &[SendBus::default(), SendBus::default()],
            1.0,
            &[],
        )?
    } else {
        let sound = evil_synth::render_notes_dry(patch, &notes)?;
        mix_stereo_analyzed(
            &[MonoTrack {
                sound: &sound,
                gain: 1.0,
                pan: 0.0,
                waveshaper: patch.waveshaper.as_ref(),
                delay: patch.delay.as_ref(),
                controllers: &[],
                automation: &[],
                inserts: &[],
                send_gains: [0.0; SEND_COUNT],
                dc_block: patch.uses_output_dc_block(),
            }],
            1.0,
        )?
    };
    Ok(RenderOutput {
        sound: mixed.sound,
        mix_analysis: mixed.analysis,
        channel_meters: vec![(
            0,
            mixed
                .channel_meters
                .into_iter()
                .next()
                .expect("one audition channel"),
        )],
        note_count: 1,
        track_count: 1,
        unsupported_controller_events: 0,
        unsupported_mixer_automation_events: 0,
        skipped_drum_notes: 0,
    })
}

/// Render a full mix, one temporarily-unmuted original track, or one original timeline part.
/// Scoped renders are solo exports: other tracks are excluded, sends contain only the selected
/// track's contribution, and the input project is never modified. Part renders start at frame zero
/// at the part start and play through the complete note, release, insert, and send tail.
/// Master processing is applied independently to every stem, so summing separately saturated stems
/// is not guaranteed to reproduce the full mix.
pub fn render_project_scoped(
    project: &Project,
    sources: &(impl InstrumentSources + ?Sized),
    scope: RenderScope,
) -> Result<RenderOutput, Error> {
    let snapshot = RenderSnapshot::with_scopes(project.clone(), sources.shared(), vec![scope]);
    render_snapshot_scoped(&snapshot, scope, &RenderCancellation::default())
}

pub fn render_snapshot_scoped(
    snapshot: &RenderSnapshot,
    scope: RenderScope,
    cancellation: &RenderCancellation,
) -> Result<RenderOutput, Error> {
    if let RenderScope::TrackPart {
        track_index,
        part_index,
    } = scope
    {
        let part = snapshot
            .project
            .tracks
            .get(track_index)
            .and_then(|track| track.parts.get(part_index))
            .copied()
            .ok_or_else(|| {
                Error::InvalidSelection(format!(
                    "arrangement part index {part_index} does not exist on track index {track_index}"
                ))
            })?;
        return render_snapshot_scoped_range(snapshot, scope, part.start_tick, None, cancellation);
    }
    let input = scoped_project(&snapshot.project, scope)?;
    render_project_with_analysis_range(snapshot, &input, None, cancellation, &mut |_| {})
}

/// Render from a timeline tick, optionally stopping at a loop boundary.
/// Earlier notes and automation are rendered before cropping so sustained
/// voices, LFO phase, tempo changes, and effect tails retain their state.
pub fn render_project_range(
    project: &Project,
    sources: &(impl InstrumentSources + ?Sized),
    start_tick: u64,
    end_tick: Option<u64>,
) -> Result<RenderOutput, Error> {
    render_project_scoped_range(project, sources, RenderScope::FullMix, start_tick, end_tick)
}

pub fn render_snapshot_range(
    snapshot: &RenderSnapshot,
    start_tick: u64,
    end_tick: Option<u64>,
    cancellation: &RenderCancellation,
) -> Result<RenderOutput, Error> {
    render_snapshot_range_reporting(snapshot, start_tick, end_tick, cancellation, &mut |_| {})
}

/// As `render_snapshot_range`, telling `report` how far it has got: before the first track, and as
/// each is rendered. The sound is the same whatever `report` does.
pub fn render_snapshot_range_reporting(
    snapshot: &RenderSnapshot,
    start_tick: u64,
    end_tick: Option<u64>,
    cancellation: &RenderCancellation,
    report: &mut dyn FnMut(RenderProgress),
) -> Result<RenderOutput, Error> {
    render_scoped_range_reporting(
        snapshot,
        RenderScope::FullMix,
        start_tick,
        end_tick,
        cancellation,
        report,
    )
}

/// Exact-range variant of scoped rendering. Unlike a complete part render, an explicit range can
/// crop a part to arbitrary boundaries; track stems retain the full-mix range semantics.
pub fn render_project_scoped_range(
    project: &Project,
    sources: &(impl InstrumentSources + ?Sized),
    scope: RenderScope,
    start_tick: u64,
    end_tick: Option<u64>,
) -> Result<RenderOutput, Error> {
    let snapshot = RenderSnapshot::with_scopes_and_range(
        project.clone(),
        sources.shared(),
        vec![scope],
        Some((start_tick, end_tick)),
    );
    render_snapshot_scoped_range(
        &snapshot,
        scope,
        start_tick,
        end_tick,
        &RenderCancellation::default(),
    )
}

pub fn render_snapshot_scoped_range(
    snapshot: &RenderSnapshot,
    scope: RenderScope,
    start_tick: u64,
    end_tick: Option<u64>,
    cancellation: &RenderCancellation,
) -> Result<RenderOutput, Error> {
    render_scoped_range_reporting(
        snapshot,
        scope,
        start_tick,
        end_tick,
        cancellation,
        &mut |_| {},
    )
}

fn render_scoped_range_reporting(
    snapshot: &RenderSnapshot,
    scope: RenderScope,
    start_tick: u64,
    end_tick: Option<u64>,
    cancellation: &RenderCancellation,
    report: &mut dyn FnMut(RenderProgress),
) -> Result<RenderOutput, Error> {
    if end_tick.is_some_and(|end| end <= start_tick) {
        return Err(Error::InvalidSection(
            "end tick must be greater than start tick".to_owned(),
        ));
    }
    let mut input = scoped_project(&snapshot.project, scope)?;
    let timing = input.timing()?;
    let start_seconds = timing.seconds_at(start_tick);
    let end_seconds = end_tick.map(|end| timing.seconds_at(end));
    let sample_rate = snapshot.project.sample_rate;
    let start_frame = (start_seconds * f64::from(sample_rate)).round() as usize;
    let end_frame = end_seconds.map(|seconds| (seconds * f64::from(sample_rate)).round() as usize);
    if let Some(end) = end_tick {
        input.truncate_timeline(end);
    }
    let performance = input.to_performance()?;
    let note_count = performance
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .filter(|note| {
            note.start_tick < end_tick.unwrap_or(u64::MAX)
                && note.start_tick.saturating_add(note.duration_ticks) > start_tick
        })
        .count();
    drop(performance);
    let mut output = render_project_with_analysis_range(
        snapshot,
        &input,
        Some((start_frame, end_frame.unwrap_or(usize::MAX))),
        cancellation,
        report,
    )?;
    if let Some(end_frame) = end_frame
        && end_frame > output.sound.left.len()
    {
        evil_synth::lengthen(&mut output.sound.left, end_frame);
        evil_synth::lengthen(&mut output.sound.right, end_frame);
    }
    let start_frame = start_frame.min(output.sound.left.len());
    let end_frame = end_frame.unwrap_or(output.sound.left.len());
    evil_synth::crop(&mut output.sound.left, start_frame, end_frame);
    evil_synth::crop(&mut output.sound.right, start_frame, end_frame);
    output.note_count = note_count;
    Ok(output)
}

pub fn render_project(
    project: &Project,
    sources: &(impl InstrumentSources + ?Sized),
) -> Result<RenderOutput, Error> {
    render_project_scoped(project, sources, RenderScope::FullMix)
}

/// Clone and isolate a selection while retaining original track/instrument indices and mix routing.
fn scoped_project(project: &Project, scope: RenderScope) -> Result<Project, Error> {
    project.validate()?;
    let selected_track = match scope {
        RenderScope::FullMix => return Ok(project.clone()),
        RenderScope::Track { track_index } | RenderScope::TrackPart { track_index, .. } => {
            track_index
        }
    };
    export::validate_track(project, selected_track)?;
    let selected_part = match scope {
        RenderScope::TrackPart { part_index, .. } => Some(
            project.tracks[selected_track]
                .parts
                .get(part_index)
                .copied()
                .ok_or_else(|| {
                    Error::InvalidSelection(format!(
                        "arrangement part index {part_index} does not exist on track index {selected_track}"
                    ))
                })?,
        ),
        _ => None,
    };
    if !export::scope_has_notes(project, scope) {
        let selection = match scope {
            RenderScope::Track { track_index } => {
                format!("track index {track_index} has no notes to render")
            }
            RenderScope::TrackPart {
                track_index,
                part_index,
            } => format!(
                "arrangement part index {part_index} on track index {track_index} has no notes to render"
            ),
            RenderScope::FullMix => unreachable!("full mix returned above"),
        };
        return Err(Error::EmptySelection(selection));
    }

    let mut input = project.clone();
    for (index, track) in input.tracks.iter_mut().enumerate() {
        track.muted = index != selected_track;
    }
    if let Some(part) = selected_part {
        let track = &mut input.tracks[selected_track];
        track.notes.clear();
        track.pitch_bends.clear();
        track.aftertouch.clear();
        track.controllers.clear();
        track.mixer_automation.clear();
        track.parts = vec![part];
    }
    Ok(input)
}

struct StereoRenderedTrack {
    sound: StereoSound,
    gain: f32,
    pan: f32,
    waveshaper: Option<evil_synth::Waveshaper>,
    delay: Option<evil_synth::Delay>,
    controllers: Vec<SynthController>,
    automation: Vec<evil_synth::SynthMixerAutomation>,
    inserts: Vec<evil_synth::InsertEffect>,
    send_gains: [f32; SEND_COUNT],
    dc_block: bool,
}

/// A track's mixer automation as the synthesizer's mix takes it, each insert named by the slot it
/// is in now. Automation of an insert the instrument no longer has is given a slot no channel
/// has, which the mix counts as not rendered.
fn channel_automation(
    instrument: &Instrument,
    events: &[MixerAutomationEvent],
    seconds_at: impl Fn(u64) -> f64,
) -> Vec<evil_synth::SynthMixerAutomation> {
    events
        .iter()
        .map(|event| evil_synth::SynthMixerAutomation {
            time_seconds: seconds_at(event.tick),
            parameter: match event.parameter {
                MixerParameter::Insert {
                    slot: id,
                    parameter,
                } => MixerParameter::Insert {
                    slot: instrument
                        .insert_slot(id)
                        .unwrap_or(evil_synth::INSERT_LIMIT) as u8,
                    parameter,
                },
                parameter => parameter,
            },
            value: event.value,
        })
        .collect()
}

fn render_project_with_analysis_range(
    snapshot: &RenderSnapshot,
    project: &Project,
    analysis_range: Option<(usize, usize)>,
    cancellation: &RenderCancellation,
    report: &mut dyn FnMut(RenderProgress),
) -> Result<RenderOutput, Error> {
    snapshot.resolve(cancellation)?;
    let performance = project.to_performance()?;
    if performance.note_count() == 0 {
        return Err(Error::NoNotes);
    }
    let mut rendered = Vec::new();
    let mut stereo_rendered: Vec<StereoRenderedTrack> = Vec::new();
    let mut rendered_track_indices = Vec::new();
    let mut stereo_track_indices = Vec::new();
    let mut note_count = 0;
    let mut skipped_drum_notes = 0;
    let mut unsupported_controller_events = 0;
    let tempo_changes: Vec<_> = performance
        .timed_tempo_changes()
        .map(|(change, time_seconds)| SynthTempoChange {
            time_seconds,
            bpm: 60_000_000.0 / change.microseconds_per_quarter as f32,
        })
        .collect();
    let mut progress = RenderProgress {
        rendered_tracks: 0,
        tracks: performance.tracks.len(),
    };
    report(progress);
    for track in &performance.tracks {
        cancellation.check()?;
        let settings = project.instrument_for_track(track.track_index)?;
        let instrument = project.tracks[track.track_index].instrument;
        let resolved = snapshot.resolved_instrument(instrument, cancellation)?;
        match (&settings.source, resolved.as_ref()) {
            (InstrumentSource::Synth { .. }, ResolvedInstrument::Synth(resolved)) => {
                let mut patch = (**resolved).clone();
                patch.sample_rate = project.sample_rate;
                patch.pitch_bend_range_semitones = settings.pitch_bend_range_semitones;
                patch.validate()?;
                let send_deltas = patch.performance_send_deltas();
                let mut effective_send_gains = settings.send_gains;
                for (gain, delta) in effective_send_gains.iter_mut().zip(send_deltas) {
                    *gain = (*gain + delta).clamp(0.0, 1.0);
                }
                let patch = patch.with_applied_performance();
                let patch = patch.as_ref();
                let notes: Vec<_> = track
                    .notes
                    .iter()
                    .map(|note| {
                        let (start_seconds, duration_seconds) = performance.note_timing(note);
                        SynthNote {
                            start_seconds,
                            duration_seconds,
                            pitch: note.note,
                            velocity: note.velocity,
                        }
                    })
                    .collect();
                note_count += notes.len();
                let pitch_bends: Vec<_> = track
                    .pitch_bends
                    .iter()
                    .map(|bend| SynthPitchBend {
                        time_seconds: performance.seconds_at(bend.tick),
                        value: bend.value,
                    })
                    .collect();
                let aftertouch: Vec<_> = track
                    .aftertouch
                    .iter()
                    .map(|pressure| SynthAftertouch {
                        time_seconds: performance.seconds_at(pressure.tick),
                        note: pressure.note,
                        value: pressure.value,
                    })
                    .collect();
                let controllers: Vec<_> = track
                    .controllers
                    .iter()
                    .map(|event| SynthController {
                        time_seconds: performance.seconds_at(event.tick),
                        controller: event.controller,
                        value: event.value,
                    })
                    .collect();
                let mixer_automation =
                    channel_automation(settings, &track.mixer_automation, |tick| {
                        performance.seconds_at(tick)
                    });
                unsupported_controller_events += track
                    .controllers
                    .iter()
                    .filter(|event| !evil_project::controller_is_rendered(event.controller))
                    .count();
                if patch.has_stereo_sample() {
                    let sound = evil_synth::render_notes_stereo_dry_with_tempo_and_full_automation_and_cancellation(
                        patch,
                        &notes,
                        &pitch_bends,
                        &aftertouch,
                        &controllers,
                        &tempo_changes,
                        cancellation,
                    )?;
                    stereo_track_indices.push(track.track_index);
                    stereo_rendered.push(StereoRenderedTrack {
                        sound,
                        gain: settings.gain,
                        pan: settings.pan,
                        waveshaper: patch.waveshaper.clone(),
                        delay: patch.delay.clone(),
                        controllers,
                        automation: mixer_automation,
                        inserts: settings.inserts.clone(),
                        send_gains: effective_send_gains,
                        dc_block: patch.uses_output_dc_block(),
                    });
                } else {
                    let sound = evil_synth::render_notes_dry_with_tempo_and_full_automation_and_cancellation(
                        patch,
                        &notes,
                        &pitch_bends,
                        &aftertouch,
                        &controllers,
                        &tempo_changes,
                        cancellation,
                    )?;
                    rendered_track_indices.push(track.track_index);
                    rendered.push((
                        sound,
                        settings.gain,
                        settings.pan,
                        patch.waveshaper.clone(),
                        patch.delay.clone(),
                        controllers,
                        mixer_automation,
                        settings.inserts.clone(),
                        effective_send_gains,
                        patch.uses_output_dc_block(),
                    ));
                }
            }
            (InstrumentSource::DrumKit { base_note, .. }, ResolvedInstrument::DrumKit(kit)) => {
                let mut hits = Vec::new();
                for note in &track.notes {
                    let Some(pad_index) = note
                        .note
                        .checked_sub(*base_note)
                        .filter(|offset| *offset < evil_project::DRUM_PAD_COUNT)
                    else {
                        skipped_drum_notes += 1;
                        continue;
                    };
                    if kit.pads[usize::from(pad_index)].is_none() {
                        skipped_drum_notes += 1;
                        continue;
                    }
                    let (start_seconds, _) = performance.note_timing(note);
                    hits.push(KitHit {
                        pad_index: usize::from(pad_index),
                        start_seconds,
                        duration_seconds: None,
                        velocity: note.velocity,
                    });
                }
                note_count += hits.len();
                unsupported_controller_events += track.controllers.len();
                let sound = evil_beats::render_kit_with_cancellation(
                    kit,
                    &hits,
                    project.sample_rate,
                    cancellation,
                )?;
                let mixer_automation =
                    channel_automation(settings, &track.mixer_automation, |tick| {
                        performance.seconds_at(tick)
                    });
                stereo_track_indices.push(track.track_index);
                stereo_rendered.push(StereoRenderedTrack {
                    sound,
                    gain: settings.gain,
                    pan: settings.pan,
                    waveshaper: None,
                    delay: None,
                    controllers: Vec::new(),
                    automation: mixer_automation,
                    inserts: settings.inserts.clone(),
                    send_gains: settings.send_gains,
                    dc_block: false,
                });
            }
            _ => {
                return Err(Error::InvalidSelection(format!(
                    "resolved instrument index {instrument} does not match its project source"
                )));
            }
        }
        cancellation.check()?;
        progress.rendered_tracks += 1;
        report(progress);
    }

    cancellation.check()?;
    let tracks: Vec<_> = rendered
        .iter()
        .map(
            |(
                sound,
                gain,
                pan,
                waveshaper,
                delay,
                controllers,
                automation,
                inserts,
                send_gains,
                dc_block,
            )| {
                MonoTrack {
                    sound,
                    gain: *gain,
                    pan: *pan,
                    waveshaper: waveshaper.as_ref(),
                    delay: delay.as_ref(),
                    controllers,
                    automation,
                    inserts,
                    send_gains: *send_gains,
                    dc_block: *dc_block,
                }
            },
        )
        .collect();
    let stereo_tracks: Vec<_> = stereo_rendered
        .iter()
        .map(|track| StereoTrack {
            sound: &track.sound,
            gain: track.gain,
            pan: track.pan,
            waveshaper: track.waveshaper.as_ref(),
            delay: track.delay.as_ref(),
            controllers: &track.controllers,
            automation: &track.automation,
            inserts: &track.inserts,
            send_gains: track.send_gains,
            dc_block: track.dc_block,
        })
        .collect();
    let track_count = tracks.len() + stereo_tracks.len();
    let mixed = mix_stereo_with_sends_and_tempo_analyzed_range_and_cancellation(
        &tracks,
        &stereo_tracks,
        &project.send_buses,
        project.master_gain,
        &tempo_changes,
        analysis_range,
        cancellation,
    )?;
    let channel_meters = rendered_track_indices
        .into_iter()
        .chain(stereo_track_indices)
        .zip(mixed.channel_meters)
        .collect();
    Ok(RenderOutput {
        sound: mixed.sound,
        mix_analysis: mixed.analysis,
        channel_meters,
        note_count,
        track_count,
        unsupported_controller_events,
        unsupported_mixer_automation_events: mixed.unsupported_mixer_automation_events,
        skipped_drum_notes,
    })
}

#[cfg(test)]
mod tests {
    use evil_project::{Note, Track};

    use super::*;

    fn assert_stem_matches_manually_soloed_clone(project: &Project, track_index: usize) {
        let original = project.clone();
        let mut solo = project.clone();
        for (index, track) in solo.tracks.iter_mut().enumerate() {
            track.muted = index != track_index;
        }
        let expected = render_project(&solo, Path::new(".")).unwrap();
        let stem =
            render_project_scoped(project, Path::new("."), RenderScope::Track { track_index })
                .unwrap();
        assert_eq!(stem.sound.left, expected.sound.left);
        assert_eq!(stem.sound.right, expected.sound.right);
        assert_eq!(stem.mix_analysis, expected.mix_analysis);
        assert_eq!(stem.note_count, expected.note_count);
        assert_eq!(stem.track_count, 1);
        assert_eq!(stem.channel_meters[0].0, track_index);
        assert_eq!(
            stem.unsupported_controller_events,
            expected.unsupported_controller_events
        );
        assert_eq!(
            stem.unsupported_mixer_automation_events,
            expected.unsupported_mixer_automation_events
        );
        assert_eq!(stem.skipped_drum_notes, expected.skipped_drum_notes);
        assert_eq!(
            project, &original,
            "scoped rendering must not mutate its input"
        );

        let expected_range = render_project_range(&solo, Path::new("."), 0, Some(960)).unwrap();
        let stem_range = render_project_scoped_range(
            project,
            Path::new("."),
            RenderScope::Track { track_index },
            0,
            Some(960),
        )
        .unwrap();
        assert_eq!(stem_range.sound.left, expected_range.sound.left);
        assert_eq!(stem_range.sound.right, expected_range.sound.right);
    }

    #[test]
    fn a_hundred_thousand_tempo_changes_after_a_short_note_preserve_the_audio() {
        let mut project = Project::new("Dense tempo map");
        let click = project
            .add_instrument(evil_project::Instrument::synth("Click", "click"))
            .unwrap();
        project
            .add_track(Track {
                instrument: click,
                notes: vec![Note {
                    duration_ticks: 24,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let plain = render_project(&project, Path::new(".")).unwrap();

        project.tempo_changes = (1..=100_000)
            .map(|index| evil_project::TempoChange {
                tick: 480 + index,
                bpm: if index % 2 == 0 { 112.5 } else { 120.0 },
            })
            .collect();
        let dense = render_project(&project, Path::new(".")).unwrap();
        assert_eq!(dense.sound.left, plain.sound.left);
        assert_eq!(dense.sound.right, plain.sound.right);
    }

    #[test]
    fn renders_native_tracks_with_embedded_mix_settings() {
        let mut project = Project::new("Render Test");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].pan = -0.5;
        let output = render_project(&project, Path::new(".")).unwrap();
        assert_eq!(output.note_count, 1);
        assert_eq!(output.track_count, 1);
        assert_eq!(output.sound.sample_rate, 48_000);
        assert_eq!(output.sound.left.len(), output.sound.right.len());
        assert!(output.sound.left.iter().any(|sample| sample.abs() > 0.001));
        assert!(output.sound.left != output.sound.right);
    }

    #[test]
    fn long_empty_repeats_preserve_the_render_and_sparse_repeats_are_refused() {
        use evil_project::{Part, Pattern};

        let mut project = Project::new("Repeats");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        let sources = MemorySources::default();
        let expected = render_project(&project, &sources).unwrap();
        let pattern = project
            .add_pattern(Pattern {
                length_ticks: 480,
                ..Pattern::default()
            })
            .unwrap();
        let part_length = 1_000_000_000_000;
        project
            .add_part(
                0,
                Part {
                    pattern,
                    start_tick: 0,
                    length_ticks: part_length,
                },
            )
            .unwrap();

        let rendered = render_project(&project, &sources).unwrap();
        assert_eq!(rendered.note_count, 1);
        assert_eq!(rendered.sound.left, expected.sound.left);
        assert_eq!(rendered.sound.right, expected.sound.right);

        project.patterns[pattern].notes.push(Note {
            duration_ticks: 300,
            ..Note::default()
        });
        assert_eq!(project.end_tick(), part_length + 140);
        let error = render_project(&project, &sources).err().unwrap();
        assert!(
            error
                .to_string()
                .contains("arrangement parts expand to too many events")
        );
    }

    #[test]
    fn audition_uses_current_synthesis_parameters() {
        use evil_synth::{Delay, Filter, Lfo};

        let plain = Patch::default();
        let baseline = render_audition(&plain).unwrap().sound.left;
        let variations = [
            Patch {
                gain: 0.25,
                ..plain.clone()
            },
            Patch {
                envelope: evil_synth::Envelope {
                    attack_seconds: 0.1,
                    ..plain.envelope.clone()
                },
                ..plain.clone()
            },
            Patch {
                filter: Some(Filter::default()),
                ..plain.clone()
            },
            Patch {
                lfo: Some(Lfo {
                    rate_hz: 8.0,
                    depth_cents: 100.0,
                    ..Lfo::default()
                }),
                ..plain.clone()
            },
            Patch {
                delay: Some(Delay::default()),
                ..plain.clone()
            },
        ];
        for variation in &variations {
            let audition = render_audition(variation).unwrap();
            assert_eq!(audition.note_count, 1);
            assert_ne!(audition.sound.left, baseline);
        }
    }

    #[test]
    fn insert_waveshaper_precedes_delay_and_can_silence_the_whole_tail() {
        let delayed = Patch {
            duration_seconds: 0.01,
            envelope: evil_synth::Envelope {
                release_seconds: 0.0,
                ..evil_synth::Envelope::default()
            },
            delay: Some(evil_synth::Delay::default()),
            ..Patch::default()
        };
        let baseline = render_audition(&delayed).unwrap().sound.left;
        assert!(baseline.iter().any(|sample| sample.abs() > 0.001));

        let silenced = Patch {
            waveshaper: Some(evil_synth::Waveshaper {
                level: 0.0,
                ..evil_synth::Waveshaper::default()
            }),
            ..delayed.clone()
        };
        assert!(
            render_audition(&silenced)
                .unwrap()
                .sound
                .left
                .iter()
                .all(|sample| *sample == 0.0)
        );
        let enabled = Patch {
            waveshaper: Some(evil_synth::Waveshaper::default()),
            ..delayed
        };
        assert_ne!(render_audition(&enabled).unwrap().sound.left, baseline);
    }

    #[test]
    fn audition_respects_pitch_tracking() {
        let tracked = Patch::default();
        let fixed = Patch {
            pitch_tracking: false,
            ..Patch::default()
        };
        assert_ne!(
            render_audition(&tracked).unwrap().sound.left,
            render_audition(&fixed).unwrap().sound.left
        );
    }

    #[test]
    fn range_crops_exact_frames_and_preserves_sustained_note_state() {
        let mut project = Project::new("Section");
        project
            .add_track(Track {
                notes: vec![
                    Note {
                        start_tick: 0,
                        duration_ticks: 960,
                        ..Note::default()
                    },
                    Note {
                        start_tick: 960,
                        duration_ticks: 480,
                        ..Note::default()
                    },
                ],
                ..Track::default()
            })
            .unwrap();
        let full = render_project(&project, Path::new(".")).unwrap();
        let section = render_project_range(&project, Path::new("."), 480, Some(960)).unwrap();
        assert_eq!(section.sound.left.len(), 24_000);
        assert_eq!(section.sound.left, full.sound.left[24_000..48_000]);
        assert!(
            section.mix_analysis.pre_saturator_peak[0] <= full.mix_analysis.pre_saturator_peak[0]
        );
        assert!(section.mix_analysis.clipped_frames <= full.mix_analysis.clipped_frames);
        assert_eq!(section.note_count, 1);

        let rest = render_project_range(&project, Path::new("."), 480, None).unwrap();
        assert_eq!(rest.sound.left, full.sound.left[24_000..]);
        assert_eq!(rest.note_count, 2);
        assert!(render_project_range(&project, Path::new("."), 960, Some(480)).is_err());
    }

    #[test]
    fn a_section_expands_only_the_part_before_its_end() {
        let mut project = Project::new("Long part");
        let pattern = project
            .add_pattern(evil_project::Pattern {
                length_ticks: 120,
                notes: (0..20)
                    .map(|index| Note {
                        pitch: 48 + index,
                        start_tick: 119,
                        duration_ticks: 1,
                        ..Note::default()
                    })
                    .collect(),
                ..evil_project::Pattern::default()
            })
            .unwrap();
        project
            .add_track(Track {
                parts: vec![evil_project::Part {
                    pattern,
                    start_tick: 0,
                    length_ticks: 120 * 1_000_000,
                }],
                ..Track::default()
            })
            .unwrap();

        let started = std::time::Instant::now();
        let section = render_project_range(&project, Path::new("."), 0, Some(1_920)).unwrap();
        assert_eq!(section.note_count, 320);
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn project_sections_resample_into_valid_embedded_oscillator_audio() {
        let mut project = Project::new("Resample");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].pan = -0.75;
        let rendered = render_project_range(&project, Path::new("."), 0, Some(480)).unwrap();
        let right = rendered.sound.right.clone();
        let sample =
            evil_synth::SampleOscillator::from_stereo("Resampled bar", rendered.sound).unwrap();
        assert_eq!(sample.name, "Resampled bar");
        assert_eq!(sample.sample_rate, project.sample_rate);
        assert_eq!(sample.samples.len(), 24_000);
        assert_eq!(sample.right_samples.as_deref(), Some(right.as_slice()));
        assert!(sample.is_stereo());
        assert_ne!(*sample.samples, *right);
        assert!(sample.samples.iter().any(|sample| sample.abs() > 0.001));
        sample.validate().unwrap();
    }

    #[test]
    fn project_pitch_bend_changes_rendered_audio() {
        let mut project = Project::new("Bend");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                pitch_bends: vec![evil_project::PitchBend {
                    tick: 0,
                    value: 8191,
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].pitch_bend_range_semitones = 12.0;
        let bent = render_project(&project, Path::new(".")).unwrap();
        project.tracks[0].pitch_bends.clear();
        let plain = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(bent.sound.left, plain.sound.left);
    }

    #[test]
    fn configured_polyphony_survives_project_reload_and_changes_native_render() {
        let directory = tempfile::tempdir().unwrap();
        let patch = Patch {
            polyphony: Some(1),
            ..Patch::default()
        };
        std::fs::write(
            directory.path().join("limited.json"),
            patch.to_json_pretty().unwrap(),
        )
        .unwrap();
        let mut project = Project::new("Limited polyphony");
        project
            .add_track(Track {
                notes: [60, 62, 64]
                    .into_iter()
                    .map(|pitch| Note {
                        pitch,
                        start_tick: 0,
                        duration_ticks: 240,
                        velocity: 100,
                    })
                    .collect(),
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].source = InstrumentSource::Synth {
            patch: "limited.json".to_owned(),
        };
        let project_path = directory.path().join("song.evil");
        project.save(&project_path).unwrap();
        let reloaded = Project::load(&project_path).unwrap();
        assert_eq!(
            load_patch("limited.json", directory.path())
                .unwrap()
                .polyphony,
            Some(1)
        );
        let limited = render_project(&reloaded, directory.path()).unwrap();
        assert_eq!(limited.note_count, 3);

        let mut legacy = reloaded;
        std::fs::write(
            directory.path().join("limited.json"),
            Patch {
                polyphony: None,
                ..patch
            }
            .to_json_pretty()
            .unwrap(),
        )
        .unwrap();
        let uncapped = render_project(&legacy, directory.path()).unwrap();
        assert_ne!(limited.sound.left, uncapped.sound.left);

        legacy.tracks[0].notes.push(Note {
            pitch: 60,
            start_tick: 120,
            duration_ticks: 240,
            velocity: 100,
        });
        legacy.instruments[0].source = InstrumentSource::Synth {
            patch: "lead".to_owned(),
        };
        assert_eq!(
            load_patch("lead", directory.path()).unwrap().polyphony,
            None
        );
        let named = render_project(&legacy, directory.path()).unwrap();
        std::fs::write(
            directory.path().join("legacy.json"),
            evil_synth::preset("lead")
                .unwrap()
                .to_json_pretty()
                .unwrap(),
        )
        .unwrap();
        legacy.instruments[0].source = InstrumentSource::Synth {
            patch: "legacy.json".to_owned(),
        };
        let explicit_legacy = render_project(&legacy, directory.path()).unwrap();
        assert_eq!(named.sound.left, explicit_legacy.sound.left);
        assert_eq!(named.sound.right, explicit_legacy.sound.right);
        assert_eq!(named.mix_analysis, explicit_legacy.mix_analysis);

        let mut overlap = legacy;
        overlap.instruments[0].source = InstrumentSource::Synth {
            patch: "limited.json".to_owned(),
        };
        std::fs::write(
            directory.path().join("limited.json"),
            Patch {
                polyphony: Some(32),
                ..Patch::default()
            }
            .to_json_pretty()
            .unwrap(),
        )
        .unwrap();
        let configured_overlap = render_project(&overlap, directory.path()).unwrap();
        std::fs::write(
            directory.path().join("limited.json"),
            Patch::default().to_json_pretty().unwrap(),
        )
        .unwrap();
        let independent_overlap = render_project(&overlap, directory.path()).unwrap();
        assert_ne!(
            configured_overlap.sound.left,
            independent_overlap.sound.left
        );
    }

    #[test]
    fn project_aftertouch_changes_rendered_audio() {
        let mut project = Project::new("Pressure");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                aftertouch: vec![evil_project::Aftertouch {
                    tick: 0,
                    note: None,
                    value: 32,
                }],
                ..Track::default()
            })
            .unwrap();
        let pressed = render_project(&project, Path::new(".")).unwrap();
        project.tracks[0].aftertouch.clear();
        let plain = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(pressed.sound.left, plain.sound.left);
    }

    #[test]
    fn project_controller_events_change_rendered_audio() {
        let mut project = Project::new("Controllers");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                controllers: vec![evil_project::ControllerEvent {
                    tick: 0,
                    controller: 11,
                    value: 32,
                }],
                ..Track::default()
            })
            .unwrap();
        let controlled = render_project(&project, Path::new(".")).unwrap();
        project.tracks[0].controllers.clear();
        let plain = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(controlled.sound.left, plain.sound.left);
    }

    #[test]
    fn project_insert_automation_changes_audio_and_reports_only_unknown_controllers() {
        let directory = tempfile::tempdir().unwrap();
        let patch = Patch {
            waveshaper: Some(evil_synth::Waveshaper::default()),
            delay: Some(evil_synth::Delay::default()),
            ..Patch::default()
        };
        std::fs::write(
            directory.path().join("insert.json"),
            patch.to_json_pretty().unwrap(),
        )
        .unwrap();
        let mut project = Project::new("Insert automation");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].source = evil_project::InstrumentSource::Synth {
            patch: "insert.json".to_owned(),
        };
        let plain = render_project(&project, directory.path()).unwrap();

        project.tracks[0].controllers = (20..=25)
            .map(|controller| evil_project::ControllerEvent {
                tick: 0,
                controller,
                value: 127,
            })
            .collect();
        project.tracks[0]
            .controllers
            .push(evil_project::ControllerEvent {
                tick: 0,
                controller: 101,
                value: 0,
            });
        project.tracks[0]
            .controllers
            .extend((20..=25).map(|controller| evil_project::ControllerEvent {
                tick: 240,
                controller,
                value: 0,
            }));
        let automated = render_project(&project, directory.path()).unwrap();
        assert_ne!(automated.sound.left, plain.sound.left);
        assert_eq!(automated.unsupported_controller_events, 1);
    }

    #[test]
    fn native_typed_mixer_automation_renders_and_reports_stale_insert_targets() {
        use evil_project::{EffectParameter, MixerAutomationEvent, MixerParameter};

        let mut project = Project::new("Typed mixer automation");
        project
            .add_track(Track {
                notes: vec![Note {
                    duration_ticks: 1_920,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].inserts = vec![evil_synth::InsertEffect::Reverb(
            evil_synth::Reverb::default(),
        )];
        project.tracks[0].mixer_automation = vec![
            MixerAutomationEvent {
                tick: 0,
                parameter: MixerParameter::Gain,
                value: 1.0,
            },
            MixerAutomationEvent {
                tick: 0,
                parameter: MixerParameter::Insert {
                    slot: 0,
                    parameter: EffectParameter::ReverbMix,
                },
                value: 0.0,
            },
            MixerAutomationEvent {
                tick: 960,
                parameter: MixerParameter::Gain,
                value: 0.25,
            },
            MixerAutomationEvent {
                tick: 960,
                parameter: MixerParameter::Insert {
                    slot: 0,
                    parameter: EffectParameter::ReverbMix,
                },
                value: 0.75,
            },
        ];
        let plain = render_project(&project, Path::new(".")).unwrap();
        project.tracks[0].mixer_automation.clear();
        let static_mix = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(plain.sound.left, static_mix.sound.left);
        assert_eq!(plain.unsupported_mixer_automation_events, 0);

        project.tracks[0]
            .mixer_automation
            .push(MixerAutomationEvent {
                tick: 0,
                parameter: MixerParameter::Insert {
                    slot: 1,
                    parameter: EffectParameter::DelayMix,
                },
                value: 1.0,
            });
        let unsupported = render_project(&project, Path::new(".")).unwrap();
        assert_eq!(unsupported.unsupported_mixer_automation_events, 1);
    }

    /// The sound of a song whose two instruments play one pattern, which automates the first
    /// insert of each, after `change` has been made to the first instrument.
    fn shared_automation_render(change: impl Fn(&mut Project)) -> RenderOutput {
        use evil_project::EffectParameter;
        use evil_synth::{Bitcrush, InsertEffect, Reverb};

        let mut project = Project::new("Shared automation");
        let part = evil_project::Part {
            pattern: 0,
            start_tick: 0,
            length_ticks: 480,
        };
        project
            .add_pattern(evil_project::Pattern {
                length_ticks: 480,
                notes: vec![Note::default()],
                ..evil_project::Pattern::default()
            })
            .unwrap();
        for instrument in 0..2 {
            project.add_track(Track::default()).unwrap();
            project.add_part(instrument, part).unwrap();
            let reverb = Reverb {
                mix: 0.0,
                ..Reverb::default()
            };
            // The bypassed neighbour changes no sound wherever it sits.
            let bypassed = Bitcrush {
                mix: 0.0,
                ..Bitcrush::default()
            };
            project.add_insert(instrument, InsertEffect::Reverb(reverb));
            project.add_insert(instrument, InsertEffect::Bitcrush(bypassed));
        }
        project.patterns[0].mixer_automation = vec![MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::ReverbMix,
            },
            value: 0.9,
        }];
        change(&mut project);
        render_project(&project, Path::new(".")).unwrap()
    }

    #[test]
    fn shared_automation_follows_a_moved_insert_and_still_drives_the_other_instruments() {
        let before = shared_automation_render(|_| {});
        assert_eq!(before.unsupported_mixer_automation_events, 0);
        let moved = shared_automation_render(|project| project.instruments[0].move_insert(0, 1));
        assert_eq!(moved.unsupported_mixer_automation_events, 0);
        assert_eq!(moved.sound.left, before.sound.left);

        // With its effect gone the first instrument's lane drives nothing, and says so; the
        // effect that took the slot is left alone and the second instrument plays as before.
        let removed = shared_automation_render(|project| {
            project.remove_insert(0, 0);
        });
        assert_eq!(removed.unsupported_mixer_automation_events, 1);
        assert_ne!(removed.sound.left, before.sound.left);
        let replaced = shared_automation_render(|project| {
            project.remove_insert(0, 0);
            project.add_insert(
                0,
                evil_synth::InsertEffect::Reverb(evil_synth::Reverb {
                    mix: 0.0,
                    ..evil_synth::Reverb::default()
                }),
            );
        });
        assert_eq!(replaced.unsupported_mixer_automation_events, 1);
        assert_eq!(replaced.sound.left, removed.sound.left);
    }

    #[test]
    fn render_reports_only_controllers_without_synth_mappings() {
        let mut project = Project::new("Controller report");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                controllers: vec![
                    evil_project::ControllerEvent {
                        tick: 0,
                        controller: 1,
                        value: 32,
                    },
                    evil_project::ControllerEvent {
                        tick: 0,
                        controller: 2,
                        value: 32,
                    },
                    evil_project::ControllerEvent {
                        tick: 0,
                        controller: 11,
                        value: 100,
                    },
                    evil_project::ControllerEvent {
                        tick: 0,
                        controller: 101,
                        value: 0,
                    },
                ],
                ..Track::default()
            })
            .unwrap();
        let rendered = render_project(&project, Path::new(".")).unwrap();
        assert_eq!(rendered.unsupported_controller_events, 2);
    }

    #[test]
    fn project_render_loads_trimmed_reverse_looped_drum_kits() {
        let directory = tempfile::tempdir().unwrap();
        let mut kit = evil_beats::DrumKit::empty("Playback modes");
        kit.gain = 1.0;
        let mut pad = evil_beats::KitPad::new(evil_beats::DrumPad::new(
            vec![0.0, 0.25, 0.5, 0.75, 1.0],
            48_000,
        ));
        pad.voice.envelope.release_seconds = 0.0;
        pad.voice.playback_start_frame = 1;
        pad.voice.playback_end_frame = Some(4);
        pad.voice.direction = evil_beats::SampleDirection::Reverse;
        pad.voice.loop_enabled = true;
        pad.gate_seconds = Some(0.01);
        pad.choke_group = 1;
        kit.pads[0] = Some(pad);
        std::fs::write(directory.path().join("kit.evilkit"), kit.to_json().unwrap()).unwrap();

        let mut project = Project::new("Drum playback modes");
        let instrument = project
            .add_instrument(evil_project::Instrument::drum_kit("Kit", "kit.evilkit"))
            .unwrap();
        project
            .add_track(Track {
                instrument,
                notes: vec![Note {
                    pitch: 36,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let reversed = render_project(&project, directory.path()).unwrap();
        assert_eq!(reversed.note_count, 1);
        assert!(reversed.sound.left.iter().any(|sample| *sample != 0.0));

        kit.pads[0].as_mut().unwrap().voice.direction = evil_beats::SampleDirection::Forward;
        std::fs::write(directory.path().join("kit.evilkit"), kit.to_json().unwrap()).unwrap();
        let forward = render_project(&project, directory.path()).unwrap();
        assert_ne!(reversed.sound.left, forward.sound.left);
    }

    #[test]
    fn project_beat_synced_delay_follows_the_tempo_map() {
        let mut project = Project::new("Beat delay");
        project.sample_rate = 8_000;
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].inserts = vec![evil_synth::InsertEffect::Delay(evil_synth::Delay {
            beats_per_cycle: Some(1.0),
            feedback: 0.0,
            mix: 1.0,
            mode: evil_synth::DelayMode::Mono,
            ..evil_synth::Delay::default()
        })];
        let fast = render_project(&project, Path::new(".")).unwrap();
        project.tempo_bpm = 60.0;
        let slow = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(fast.sound.left, slow.sound.left);
        assert!(slow.sound.left.len() > fast.sound.left.len());

        project.tempo_changes.push(evil_project::TempoChange {
            tick: 480,
            bpm: 240.0,
        });
        let mapped = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(mapped.sound.left, slow.sound.left);
    }

    #[test]
    fn project_channel_inserts_and_send_buses_change_rendered_audio() {
        let mut project = Project::new("Channel graph");
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        let dry = render_project(&project, Path::new(".")).unwrap();
        project.instruments[0].inserts =
            vec![evil_synth::InsertEffect::Bitcrush(evil_synth::Bitcrush {
                bits: 2,
                downsample: 1,
                mix: 0.5,
            })];
        let inserted = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(dry.sound.left, inserted.sound.left);

        project.instruments[0].send_gains = [0.5, 0.0];
        project.send_buses[0].gain = 0.5;
        let mut project = Project::from_json(&project.to_json_pretty().unwrap()).unwrap();
        let sent = render_project(&project, Path::new(".")).unwrap();
        assert_ne!(
            inserted.sound.left,
            sent.sound.left,
            "send gain {} / sends {:?} / energy {} vs {}",
            project.send_buses[0].gain,
            project.instruments[0].send_gains,
            inserted
                .sound
                .left
                .iter()
                .map(|sample| sample.abs())
                .sum::<f32>(),
            sent.sound
                .left
                .iter()
                .map(|sample| sample.abs())
                .sum::<f32>()
        );
        assert_eq!(sent.note_count, 1);

        project.instruments[0].send_gains = [0.0; evil_synth::SEND_COUNT];
        project.instruments[0].inserts = vec![evil_synth::InsertEffect::Reverb(
            evil_synth::Reverb::default(),
        )];
        let reverbed = render_project(&project, Path::new(".")).unwrap();
        assert!(reverbed.sound.left.len() > sent.sound.left.len());
        assert!(reverbed.sound.left.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn project_render_loads_filtered_trg_bus_sends_and_tails() {
        let directory = tempfile::tempdir().unwrap();
        let mut kit = evil_beats::DrumKit::empty("Filtered bus");
        kit.gain = 1.0;
        let mut pad = evil_beats::KitPad::new(evil_beats::DrumPad::new(vec![0.3], 48_000));
        pad.voice.gain = 1.0;
        pad.voice.envelope.release_seconds = 0.0;
        pad.pan = -1.0;
        pad.bus_sends[0] = 1.0;
        kit.pads[0] = Some(pad);
        kit.buses[0].filter = Some(evil_beats::DrumFilter {
            cutoff_hz: 800.0,
            resonance: 0.2,
            ..evil_beats::DrumFilter::default()
        });
        kit.buses[0].pan = 1.0;
        std::fs::write(directory.path().join("kit.evilkit"), kit.to_json().unwrap()).unwrap();

        let mut project = Project::new("Filtered TRG bus");
        let instrument = project
            .add_instrument(evil_project::Instrument::drum_kit("Kit", "kit.evilkit"))
            .unwrap();
        project
            .add_track(Track {
                instrument,
                notes: vec![Note {
                    pitch: 36,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let unprocessed = render_project(&project, directory.path()).unwrap();
        project.instruments[0].inserts =
            vec![evil_synth::InsertEffect::Bitcrush(evil_synth::Bitcrush {
                bits: 2,
                downsample: 1,
                mix: 0.5,
            })];
        let filtered = render_project(&project, directory.path()).unwrap();
        assert_ne!(unprocessed.sound.left, filtered.sound.left);
        assert!(filtered.sound.left.len() > 1);
        assert!(
            filtered.sound.right.iter().any(|sample| *sample != 0.0),
            "unprocessed right {:?} / filtered right {:?}",
            &unprocessed.sound.right[..unprocessed.sound.right.len().min(8)],
            &filtered.sound.right[..filtered.sound.right.len().min(8)]
        );

        kit.buses[0].muted = true;
        std::fs::write(directory.path().join("kit.evilkit"), kit.to_json().unwrap()).unwrap();
        let muted = render_project(&project, directory.path()).unwrap();
        assert_eq!(muted.sound.left.len(), 1);
        assert!(muted.sound.right.iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn renders_drum_kit_tracks_and_reports_unmapped_notes() {
        let mut project = Project::new("Drums");
        let instrument = project
            .add_instrument(evil_project::Instrument::drum_kit("Kit", "maxwell"))
            .unwrap();
        project
            .add_track(Track {
                instrument,
                notes: vec![
                    Note {
                        pitch: 36,
                        ..Note::default()
                    },
                    Note {
                        pitch: 60,
                        ..Note::default()
                    },
                ],
                controllers: vec![evil_project::ControllerEvent {
                    tick: 0,
                    controller: 1,
                    value: 100,
                }],
                ..Track::default()
            })
            .unwrap();
        let output = render_project(&project, Path::new(".")).unwrap();
        assert_eq!(output.note_count, 1);
        assert_eq!(output.skipped_drum_notes, 1);
        assert_eq!(output.unsupported_controller_events, 1);
        assert_eq!(output.track_count, 1);
        assert!(output.sound.left.iter().any(|sample| sample.abs() > 0.001));
        assert_eq!(output.sound.left.len(), output.sound.right.len());
    }

    #[test]
    fn native_parity_chiptune_builtin_renders_a_dense_sixteen_pad_pattern() {
        let kit = load_drum_kit("chiptune", Path::new(".")).unwrap();
        assert_eq!(kit.name, "MIDI Evil / Chiptune");
        assert!(kit.pads.iter().all(Option::is_some));
        assert_eq!(kit.pads[2].as_ref().unwrap().choke_group, 1);
        assert_eq!(kit.pads[3].as_ref().unwrap().choke_group, 1);

        let mut project = Project::new("Chiptune audit");
        let instrument = project
            .add_instrument(evil_project::Instrument::drum_kit("Chiptune", "chiptune"))
            .unwrap();
        project
            .add_track(Track {
                instrument,
                notes: (0..64)
                    .map(|index| Note {
                        pitch: 36 + (index % 16) as u8,
                        start_tick: index * 30,
                        duration_ticks: 30,
                        velocity: 40 + ((index * 3) % 88) as u8,
                    })
                    .collect(),
                ..Track::default()
            })
            .unwrap();
        let first = render_project(&project, Path::new(".")).unwrap();
        let second = render_project(&project, Path::new(".")).unwrap();
        assert_eq!(first.note_count, 64);
        assert_eq!(first.skipped_drum_notes, 0);
        assert_eq!(first.sound.left, second.sound.left);
        assert_eq!(first.sound.right, second.sound.right);
        assert!(first.sound.left.iter().any(|sample| sample.abs() > 0.001));
        assert!(
            first
                .sound
                .left
                .iter()
                .chain(&first.sound.right)
                .all(|sample| sample.is_finite())
        );
    }

    #[test]
    fn every_factory_drum_kit_renders_a_sixteen_pad_project_groove_cleanly() {
        for &slug in evil_beats::KIT_PRESET_NAMES {
            assert!(
                built_in_tail_seconds(SourceKind::Kit, slug).is_some(),
                "{slug} tail should resolve"
            );
            let mut project = Project::new(format!("Groove {slug}"));
            let instrument = project
                .add_instrument(evil_project::Instrument::drum_kit(slug, slug))
                .unwrap();
            let notes = (0..16)
                .map(|pad_index| Note {
                    pitch: 36 + pad_index,
                    start_tick: u64::from(pad_index) * 240,
                    duration_ticks: 120,
                    velocity: 96,
                })
                .collect();
            project
                .add_track(Track {
                    name: slug.to_owned(),
                    instrument,
                    notes,
                    ..Track::default()
                })
                .unwrap();
            let rendered = render_project(&project, &MemorySources::default()).unwrap();
            assert_eq!(rendered.note_count, 16, "{slug} note count");
            assert_eq!(rendered.skipped_drum_notes, 0, "{slug} skipped notes");
            assert_eq!(rendered.mix_analysis.clipped_frames, 0, "{slug} clipped");
            assert!(
                rendered
                    .sound
                    .left
                    .iter()
                    .chain(&rendered.sound.right)
                    .any(|sample| sample.abs() > 0.005),
                "{slug} rendered silence"
            );
            assert!(
                rendered
                    .sound
                    .left
                    .iter()
                    .chain(&rendered.sound.right)
                    .all(|sample| sample.is_finite() && sample.abs() <= 1.0),
                "{slug} sample out of bounds"
            );
        }
    }

    #[test]
    fn stems_match_soloed_clones_for_shared_instruments_and_originally_muted_tracks() {
        let mut project = Project::new("Solo stems");
        let shared = project
            .add_instrument(evil_project::Instrument::synth("Shared", "lead"))
            .unwrap();
        project
            .add_track(Track {
                name: "Lead".to_owned(),
                instrument: shared,
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project
            .add_track(Track {
                name: "Muted harmony".to_owned(),
                instrument: shared,
                muted: true,
                notes: vec![Note {
                    pitch: 67,
                    start_tick: 480,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        assert_stem_matches_manually_soloed_clone(&project, 0);
        assert_stem_matches_manually_soloed_clone(&project, 1);
    }

    #[test]
    fn synth_and_drum_stems_keep_their_original_routing_and_warning_counts() {
        let mut project = Project::new("Synth and drums");
        project
            .add_track(Track {
                name: "Synth".to_owned(),
                notes: vec![Note::default()],
                controllers: vec![evil_project::ControllerEvent {
                    tick: 0,
                    controller: 2,
                    value: 1,
                }],
                ..Track::default()
            })
            .unwrap();
        let drums = project
            .add_instrument(evil_project::Instrument::drum_kit("Kit", "maxwell"))
            .unwrap();
        project
            .add_track(Track {
                name: "Drums".to_owned(),
                instrument: drums,
                notes: vec![
                    Note {
                        pitch: 36,
                        ..Note::default()
                    },
                    Note {
                        pitch: 127,
                        ..Note::default()
                    },
                ],
                ..Track::default()
            })
            .unwrap();
        assert_stem_matches_manually_soloed_clone(&project, 0);
        assert_stem_matches_manually_soloed_clone(&project, 1);
        let drum_stem = render_project_scoped(
            &project,
            Path::new("."),
            RenderScope::Track { track_index: 1 },
        )
        .unwrap();
        assert_eq!(drum_stem.note_count, 1);
        assert_eq!(drum_stem.skipped_drum_notes, 1);
    }

    #[test]
    fn stems_include_only_selected_send_contribution_inserts_master_and_complete_tails() {
        let mut project = Project::new("Stem graph");
        project.master_gain = 0.65;
        project
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project
            .add_track(Track {
                name: "Other".to_owned(),
                notes: vec![Note {
                    pitch: 72,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].inserts = vec![evil_synth::InsertEffect::Reverb(
            evil_synth::Reverb::default(),
        )];
        project.instruments[0].send_gains = [0.5, 0.0];
        project.instruments[1].send_gains = [1.0, 0.0];
        project.send_buses[0].gain = 0.5;
        project.send_buses[0].effect = Some(evil_synth::InsertEffect::Reverb(
            evil_synth::Reverb::default(),
        ));
        assert_stem_matches_manually_soloed_clone(&project, 0);
        let stem = render_project_scoped(
            &project,
            Path::new("."),
            RenderScope::Track { track_index: 0 },
        )
        .unwrap();
        assert!(stem.sound.left.len() > 24_000);
        assert!(
            stem.sound.left[24_000..]
                .iter()
                .any(|sample| *sample != 0.0)
        );
    }

    #[test]
    fn part_render_isolates_cropped_repetitions_at_frame_zero_with_a_full_tail() {
        use evil_project::{Part, Pattern};

        let mut project = Project::new("Part stem");
        project
            .add_track(Track {
                name: "Lead".to_owned(),
                notes: vec![Note {
                    pitch: 72,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let pattern = project
            .add_pattern(Pattern {
                name: "Verse".to_owned(),
                length_ticks: 480,
                notes: vec![
                    Note {
                        start_tick: 0,
                        duration_ticks: 120,
                        ..Note::default()
                    },
                    Note {
                        start_tick: 240,
                        duration_ticks: 60,
                        ..Note::default()
                    },
                ],
                ..Pattern::default()
            })
            .unwrap();
        let selected = Part {
            pattern,
            start_tick: 480,
            length_ticks: 720,
        };
        project.add_part(0, selected).unwrap();
        project
            .add_part(
                0,
                Part {
                    pattern,
                    start_tick: 2_400,
                    length_ticks: 480,
                },
            )
            .unwrap();
        project
            .add_track(Track {
                name: "Other".to_owned(),
                notes: vec![Note {
                    start_tick: 480,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].inserts = vec![evil_synth::InsertEffect::Reverb(
            evil_synth::Reverb::default(),
        )];

        let mut isolated = project.clone();
        isolated.tracks[1].muted = true;
        isolated.tracks[0].notes.clear();
        isolated.tracks[0].parts = vec![selected];
        let expected = render_project_range(&isolated, Path::new("."), 480, None).unwrap();
        let part = render_project_scoped(
            &project,
            Path::new("."),
            RenderScope::TrackPart {
                track_index: 0,
                part_index: 0,
            },
        )
        .unwrap();
        assert_eq!(
            part.note_count, 3,
            "two full occurrences and one cropped repeat"
        );
        assert_eq!(part.sound.left, expected.sound.left);
        assert_eq!(part.sound.right, expected.sound.right);
        assert_eq!(part.sound.left.len(), expected.sound.left.len());
        let part_end_frame = 60_000;
        assert!(part.sound.left.len() > part_end_frame);
        assert!(
            part.sound.left[part_end_frame..]
                .iter()
                .any(|sample| *sample != 0.0),
            "the export continues beyond the arrangement part boundary"
        );
    }

    #[test]
    fn invalid_and_explicitly_empty_scopes_are_clear_errors() {
        let mut project = Project::new("Invalid scopes");
        project.add_track(Track::default()).unwrap();
        assert!(matches!(
            render_project_scoped(
                &project,
                Path::new("."),
                RenderScope::Track { track_index: 3 }
            ),
            Err(Error::InvalidSelection(_))
        ));
        assert!(matches!(
            render_project_scoped(
                &project,
                Path::new("."),
                RenderScope::Track { track_index: 0 }
            ),
            Err(Error::EmptySelection(_))
        ));
        assert!(matches!(
            render_project_scoped(
                &project,
                Path::new("."),
                RenderScope::TrackPart {
                    track_index: 0,
                    part_index: 0,
                }
            ),
            Err(Error::InvalidSelection(_))
        ));
        assert!(matches!(
            render_project_scoped_range(
                &project,
                Path::new("."),
                RenderScope::TrackPart {
                    track_index: 0,
                    part_index: 0,
                },
                0,
                None,
            ),
            Err(Error::InvalidSelection(_))
        ));
    }

    #[test]
    fn empty_or_fully_muted_projects_return_a_clear_error() {
        let project = Project::new("Empty");
        assert!(matches!(
            render_project(&project, Path::new(".")),
            Err(Error::NoNotes)
        ));
    }

    #[test]
    fn stereo_sample_synth_preserves_stereo_through_project_mix_stems_and_audition() {
        let directory = tempfile::tempdir().unwrap();
        let patch = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.05,
            oscillators: vec![evil_synth::Oscillator {
                waveform: evil_synth::Waveform::Sample,
                sample: Some(evil_synth::SampleOscillator {
                    loop_enabled: true,
                    ..evil_synth::SampleOscillator::new_stereo(
                        vec![0.4, 0.2, -0.4, -0.2],
                        vec![-0.1, 0.5, 0.1, -0.5],
                        8_000,
                    )
                }),
                ..evil_synth::Oscillator::default()
            }],
            delay: Some(evil_synth::Delay {
                time_seconds: 0.01,
                feedback: 0.25,
                mix: 0.3,
                ..evil_synth::Delay::default()
            }),
            ..Patch::default()
        };
        std::fs::write(
            directory.path().join("stereo.json"),
            patch.to_json_pretty().unwrap(),
        )
        .unwrap();

        let audition = render_audition(&patch).unwrap();
        assert_ne!(audition.sound.left, audition.sound.right);

        let mut project = Project::new("Stereo Sample");
        project.sample_rate = 8_000;
        project
            .add_track(Track {
                notes: vec![Note {
                    duration_ticks: 120,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].source = InstrumentSource::Synth {
            patch: "stereo.json".to_owned(),
        };
        let full = render_project(&project, directory.path()).unwrap();
        assert_ne!(full.sound.left, full.sound.right);
        let stem = render_project_scoped(
            &project,
            directory.path(),
            RenderScope::Track { track_index: 0 },
        )
        .unwrap();
        assert_eq!(stem.sound.left, full.sound.left);
        assert_eq!(stem.sound.right, full.sound.right);

        project.instruments[0].pan = -1.0;
        let left_only = render_project(&project, directory.path()).unwrap();
        assert!(left_only.sound.right.iter().all(|sample| *sample == 0.0));
        assert!(
            left_only
                .sound
                .left
                .iter()
                .any(|sample| sample.abs() > 0.01)
        );
    }

    #[test]
    fn resolved_snapshot_reuses_shared_instruments_after_sources_change() {
        let directory = tempfile::tempdir().unwrap();
        let patch_path = directory.path().join("shared.json");
        std::fs::write(&patch_path, Patch::default().to_json_pretty().unwrap()).unwrap();
        let mut project = Project::new("Resolved snapshot");
        project
            .add_track(Track {
                name: "First".to_owned(),
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project
            .add_track(Track {
                name: "Second".to_owned(),
                notes: vec![Note {
                    pitch: 72,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].source = InstrumentSource::Synth {
            patch: "shared.json".to_owned(),
        };
        let snapshot = RenderSnapshot::new(project, directory.path().to_path_buf());
        let cancellation = RenderCancellation::default();
        snapshot.resolve(&cancellation).unwrap();
        std::fs::remove_file(patch_path).unwrap();

        for track_index in 0..2 {
            let rendered = render_snapshot_scoped(
                &snapshot,
                RenderScope::Track { track_index },
                &cancellation,
            )
            .unwrap();
            assert_eq!(rendered.note_count, 1);
            assert!(rendered.sound.left.iter().any(|sample| *sample != 0.0));
        }
    }

    #[test]
    fn snapshot_resolution_surfaces_missing_malformed_and_cancelled_sources() {
        let directory = tempfile::tempdir().unwrap();
        let mut missing = Project::new("Missing");
        missing
            .add_track(Track {
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        missing.instruments[0].source = InstrumentSource::Synth {
            patch: "missing.json".to_owned(),
        };
        let error = RenderSnapshot::new(missing.clone(), directory.path().to_path_buf())
            .resolve(&RenderCancellation::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains("missing.json"), "{error}");

        std::fs::write(directory.path().join("missing.json"), "{").unwrap();
        let malformed = RenderSnapshot::new(missing, directory.path().to_path_buf())
            .resolve(&RenderCancellation::default())
            .unwrap_err()
            .to_string();
        assert!(!malformed.is_empty());

        let cancellation = RenderCancellation::default();
        cancellation.cancel();
        assert!(matches!(
            RenderSnapshot::new(Project::new("Cancelled"), directory.path().to_path_buf())
                .resolve(&cancellation),
            Err(Error::Synth(evil_synth::Error::RenderCancelled))
        ));
    }

    #[test]
    fn scoped_resolution_skips_muted_and_empty_sources_but_explicit_stems_load() {
        let directory = tempfile::tempdir().unwrap();
        let mut project = Project::new("Scoped sources");
        project
            .add_track(Track {
                name: "Audible".to_owned(),
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        let muted = project
            .add_instrument(evil_project::Instrument::synth(
                "Muted",
                "muted-missing.json",
            ))
            .unwrap();
        project
            .add_track(Track {
                name: "Muted".to_owned(),
                instrument: muted,
                notes: vec![Note::default()],
                muted: true,
                ..Track::default()
            })
            .unwrap();
        let empty = project
            .add_instrument(evil_project::Instrument::synth(
                "Empty",
                "empty-missing.json",
            ))
            .unwrap();
        project
            .add_track(Track {
                name: "Empty".to_owned(),
                instrument: empty,
                ..Track::default()
            })
            .unwrap();

        let full = render_project(&project, directory.path()).unwrap();
        assert_eq!(full.note_count, 1);
        let valid = render_project_scoped(
            &project,
            directory.path(),
            RenderScope::Track { track_index: 0 },
        )
        .unwrap();
        assert_eq!(valid.sound.left, full.sound.left);
        let error = match render_project_scoped(
            &project,
            directory.path(),
            RenderScope::Track { track_index: 1 },
        ) {
            Ok(_) => panic!("missing muted-stem source unexpectedly rendered"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("muted-missing.json"));
        assert!(matches!(
            render_project_scoped(
                &project,
                directory.path(),
                RenderScope::Track { track_index: 2 },
            ),
            Err(Error::EmptySelection(_))
        ));

        std::fs::write(
            directory.path().join("muted-missing.json"),
            Patch::default().to_json_pretty().unwrap(),
        )
        .unwrap();
        let snapshot = RenderSnapshot::new(project.clone(), directory.path().to_path_buf());
        snapshot.resolve(&RenderCancellation::default()).unwrap();
        let muted_stem = render_snapshot_scoped(
            &snapshot,
            RenderScope::Track { track_index: 1 },
            &RenderCancellation::default(),
        )
        .unwrap();
        assert_eq!(muted_stem.note_count, 1);

        let later = project
            .add_instrument(evil_project::Instrument::synth(
                "Later",
                "later-missing.json",
            ))
            .unwrap();
        project
            .add_track(Track {
                name: "Later".to_owned(),
                instrument: later,
                notes: vec![Note {
                    start_tick: 960,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let section = render_project_range(&project, directory.path(), 0, Some(480)).unwrap();
        assert_eq!(section.sound.left.len(), 24_000);

        let controlled = project
            .add_instrument(evil_project::Instrument::synth(
                "Controlled",
                "controlled-missing.json",
            ))
            .unwrap();
        project
            .add_track(Track {
                name: "Controlled".to_owned(),
                instrument: controlled,
                notes: vec![Note {
                    start_tick: 960,
                    ..Note::default()
                }],
                controllers: vec![evil_project::ControllerEvent {
                    tick: 0,
                    controller: 11,
                    value: 100,
                }],
                ..Track::default()
            })
            .unwrap();
        let error = match render_project_range(&project, directory.path(), 0, Some(480)) {
            Ok(_) => panic!("early controller source was not resolved"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("controlled-missing.json"));
        std::fs::write(
            directory.path().join("controlled-missing.json"),
            Patch::default().to_json_pretty().unwrap(),
        )
        .unwrap();
        let controlled_section =
            render_project_range(&project, directory.path(), 0, Some(480)).unwrap();
        assert_eq!(controlled_section.sound.left.len(), 24_000);
        assert!(!snapshot.is_resolving());
    }

    #[test]
    fn persisted_performance_values_modulate_audition_project_mix_and_sends() {
        let directory = tempfile::tempdir().unwrap();
        let base_patch = evil_synth::preset("lead").unwrap();
        let mut modulated_patch = evil_synth::Patch {
            performance: Some(evil_synth::PerformancePatchbay {
                values: [0.95, 0.8, 0.5, 0.5, 1.0],
                routes: vec![
                    evil_synth::PerformanceRoute {
                        source: evil_synth::PerformanceSource::Xy1X,
                        destination: evil_synth::PerformanceDestination::FilterCutoff,
                        depth: 2.0,
                    },
                    evil_synth::PerformanceRoute {
                        source: evil_synth::PerformanceSource::Knob,
                        destination: evil_synth::PerformanceDestination::Send1,
                        depth: 0.75,
                    },
                ],
            }),
            ..base_patch.clone()
        };

        let base_audition = render_audition(&base_patch).unwrap();
        let mod_audition = render_audition(&modulated_patch).unwrap();
        assert_ne!(base_audition.sound.left, mod_audition.sound.left);

        let patch_path = directory.path().join("perf.json");
        std::fs::write(&patch_path, base_patch.to_json_pretty().unwrap()).unwrap();
        let mut project = Project::new("Performance Render");
        let instrument = project
            .add_instrument(evil_project::Instrument::synth("Perf", "perf.json"))
            .unwrap();
        project.send_buses[0].effect = Some(evil_synth::InsertEffect::Reverb(Default::default()));
        project.send_buses[0].gain = 0.8;
        project.instruments[instrument].send_gains = [0.0, 0.0];
        project
            .add_track(Track {
                instrument,
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        let base_mix = render_project(&project, directory.path()).unwrap();

        modulated_patch.performance = Some(evil_synth::PerformancePatchbay {
            values: [0.5, 0.5, 0.5, 0.5, 1.0],
            routes: vec![evil_synth::PerformanceRoute {
                source: evil_synth::PerformanceSource::Knob,
                destination: evil_synth::PerformanceDestination::Send1,
                depth: 0.75,
            }],
        });
        std::fs::write(&patch_path, modulated_patch.to_json_pretty().unwrap()).unwrap();
        let mod_mix = render_project(&project, directory.path()).unwrap();
        assert_ne!(base_mix.sound.left, mod_mix.sound.left);
    }
}
