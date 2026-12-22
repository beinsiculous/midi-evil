use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{self, OpenOptions};
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;
use std::path::PathBuf;

pub use evil_performance::{
    Aftertouch, ControllerEvent, EffectParameter, MixerAutomationEvent, MixerParameter, PitchBend,
    controller_is_rendered,
};
use evil_performance::{
    Performance, PerformanceNote, PerformanceTrack, TempoChange as PerformanceTempoChange,
};
use evil_synth::{SEND_COUNT, SendBus};
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod instrument;
mod legacy;
mod pattern;
mod sequence;

pub use instrument::{DEFAULT_DRUM_BASE_NOTE, DRUM_PAD_COUNT, Instrument, InstrumentSource};
pub use pattern::{Part, Pattern};
pub use sequence::{
    EventSequence, GridModifier, QuantizeSettings, clean_identical_events, clean_overlaps,
    clear_controller_events, clear_midi_controller, invert_note_selection, quantize_notes,
    quantize_notes_advanced, quantize_selected_notes, ramp_notes_velocity, scale_notes_velocity,
    select_all_notes, select_same_pitch_notes, set_notes_velocity, thin_aftertouch,
    thin_controller_events, thin_mixer_automation, thin_pitch_bends, transpose_notes,
    transpose_selected_notes,
};

pub const FORMAT_NAME: &str = "midi-evil-project";
pub const LEGACY_FORMAT_NAME: &str = "rusty-music-project";
pub const FORMAT_VERSION: u32 = 2;
/// The version a file declares when an insert's id is not its slot, or when a removed insert's id
/// is held back from the next one added. A build that knows no ids
/// would play such a song's automation on the wrong effects and drop the ids when it saved, so
/// the file is one it refuses. Loaded, the project is of the current version like any other.
const INSERT_IDS_VERSION: u32 = 3;
pub const FILE_EXTENSION: &str = "evil";
pub const LEGACY_FILE_EXTENSION: &str = "rmp";
pub const NEW_TRACK_INSTRUMENT: usize = usize::MAX;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid MIDI Evil project: {0}")]
    InvalidProject(String),
    #[error("not a MIDI Evil project JSON document")]
    InvalidFormat,
    #[error("unsupported MIDI Evil project version {0}")]
    UnsupportedVersion(u32),
    #[error("could not access {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not parse project JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub tempo_bpm: f32,
    /// Tempo changes after the initial tempo, ordered by tick.
    pub tempo_changes: Vec<TempoChange>,
    pub beats_per_bar: u32,
    pub beat_unit: u32,
    pub ticks_per_quarter: u16,
    pub sample_rate: u32,
    pub master_gain: f32,
    /// Two project-wide post-channel effect sends.
    pub send_buses: [SendBus; SEND_COUNT],
    /// Original MIDI file to update on save, if this project came from one.
    pub source_midi: Option<String>,
    pub instruments: Vec<Instrument>,
    pub patterns: Vec<Pattern>,
    pub tracks: Vec<Track>,
}

/// A sequencer track owns a unique timeline performance and may also repeat
/// shared patterns through arrangement parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub name: String,
    pub instrument: usize,
    pub muted: bool,
    pub notes: Vec<Note>,
    pub pitch_bends: Vec<PitchBend>,
    pub aftertouch: Vec<Aftertouch>,
    pub controllers: Vec<ControllerEvent>,
    pub mixer_automation: Vec<MixerAutomationEvent>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoChange {
    pub tick: u64,
    pub bpm: f32,
}

#[derive(Debug, Default)]
pub struct NoteEdit {
    pub pitch: Option<u8>,
    pub velocity: Option<u8>,
    pub start_tick: Option<u64>,
    pub duration_ticks: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppendReport {
    pub offset_ticks: u64,
    pub added_instruments: usize,
    pub added_tracks: usize,
    pub added_notes: usize,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format: FORMAT_NAME.to_owned(),
            version: FORMAT_VERSION,
            name: "Untitled".to_owned(),
            tempo_bpm: 120.0,
            tempo_changes: Vec::new(),
            beats_per_bar: 4,
            beat_unit: 4,
            ticks_per_quarter: evil_performance::DEFAULT_TICKS_PER_QUARTER,
            sample_rate: 48_000,
            master_gain: 0.8,
            send_buses: std::array::from_fn(|_| SendBus::default()),
            source_midi: None,
            instruments: Vec::new(),
            patterns: Vec::new(),
            tracks: Vec::new(),
        }
    }
}

impl Default for Track {
    fn default() -> Self {
        Self {
            name: "Track".to_owned(),
            instrument: NEW_TRACK_INSTRUMENT,
            muted: false,
            notes: Vec::new(),
            pitch_bends: Vec::new(),
            aftertouch: Vec::new(),
            controllers: Vec::new(),
            mixer_automation: Vec::new(),
            parts: Vec::new(),
        }
    }
}

impl Default for Note {
    fn default() -> Self {
        Self {
            pitch: 60,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 128,
        }
    }
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn from_performance(
        name: impl Into<String>,
        performance: &Performance,
    ) -> Result<Self, Error> {
        let mut instruments = Vec::with_capacity(performance.tracks.len());
        let mut tracks = Vec::with_capacity(performance.tracks.len());
        for performance_track in &performance.tracks {
            let instrument_index = instruments.len();
            let (instrument, track) = convert_performance_track(
                performance_track,
                instrument_index,
                performance.ticks_per_quarter,
                performance.ticks_per_quarter,
                0,
            )?;
            instruments.push(instrument);
            tracks.push(track);
        }
        let project = Self {
            name: name.into(),
            tempo_bpm: performance.tempo_bpm,
            tempo_changes: performance
                .tempo_changes
                .iter()
                .filter(|change| change.tick > 0)
                .map(|change| TempoChange {
                    tick: change.tick,
                    bpm: 60_000_000.0 / change.microseconds_per_quarter as f32,
                })
                .collect(),
            beats_per_bar: performance.beats_per_bar,
            beat_unit: performance.beat_unit,
            ticks_per_quarter: performance.ticks_per_quarter,
            instruments,
            tracks,
            ..Self::default()
        };
        project.validate()?;
        Ok(project)
    }

    /// Clear all song events, parts, patterns, and tempo changes while keeping instruments and mixer routing.
    pub fn clear_song(&mut self) {
        self.patterns.clear();
        self.tempo_changes.clear();
        self.tempo_bpm = 120.0;
        self.beats_per_bar = 4;
        self.beat_unit = 4;
        for track in &mut self.tracks {
            track.muted = false;
            track.notes.clear();
            track.pitch_bends.clear();
            track.aftertouch.clear();
            track.controllers.clear();
            track.mixer_automation.clear();
            track.parts.clear();
        }
    }

    /// Adds an insert at the end of an instrument's channel, under the lowest id free. Points
    /// that a removed insert of this instrument left never drive it; a shared pattern's points
    /// for an insert this instrument has never had do, as they drive the other instruments'.
    pub fn add_insert(&mut self, instrument: usize, effect: evil_synth::InsertEffect) {
        let automated = self.automated_insert_ids();
        let instrument = &mut self.instruments[instrument];
        instrument
            .retired_insert_ids
            .retain(|id| automated.contains(id));
        let free = |id: &u8| instrument.insert_slot(*id).is_none();
        let id = (0..=u8::MAX)
            .filter(free)
            .find(|id| !instrument.retired_insert_ids.contains(id))
            .or_else(|| (0..=u8::MAX).find(free))
            .expect("an instrument has far fewer inserts than there are ids");
        instrument.push_insert(effect, id);
    }

    /// Removes an insert from an instrument's channel. The others keep their automation, and
    /// the removed one's stays where it is and drives nothing.
    pub fn remove_insert(&mut self, instrument: usize, slot: usize) -> evil_synth::InsertEffect {
        let automated = self.automated_insert_ids();
        let instrument = &mut self.instruments[instrument];
        let id = instrument.insert_id(slot);
        if automated.contains(&id) {
            instrument.retired_insert_ids.push(id);
        }
        instrument.take_insert(slot)
    }

    /// Every insert id that automation of a track or a pattern names.
    fn automated_insert_ids(&self) -> BTreeSet<u8> {
        let tracks = self.tracks.iter().flat_map(|track| &track.mixer_automation);
        let patterns = self
            .patterns
            .iter()
            .flat_map(|pattern| &pattern.mixer_automation);
        tracks
            .chain(patterns)
            .filter_map(|event| match event.parameter {
                MixerParameter::Insert { slot, .. } => Some(slot),
                _ => None,
            })
            .collect()
    }

    pub fn bar_ticks(&self) -> u64 {
        (u64::from(self.ticks_per_quarter) * 4 * u64::from(self.beats_per_bar)
            / u64::from(self.beat_unit.max(1)))
        .max(1)
    }

    pub fn end_tick(&self) -> u64 {
        let mut end = self
            .tempo_changes
            .iter()
            .map(|change| change.tick)
            .max()
            .unwrap_or(0);
        for track in &self.tracks {
            for note in &track.notes {
                end = end.max(note.start_tick.saturating_add(note.duration_ticks));
            }
            for event in &track.pitch_bends {
                end = end.max(event.tick);
            }
            for event in &track.aftertouch {
                end = end.max(event.tick);
            }
            for event in &track.controllers {
                end = end.max(event.tick);
            }
            for event in &track.mixer_automation {
                end = end.max(event.tick);
            }
            for part in &track.parts {
                let part_end = part.start_tick.saturating_add(part.length_ticks);
                end = end.max(self.part_note_end(*part, part_end).unwrap_or(part_end));
                end = end.max(part_end);
            }
        }
        end
    }

    /// Latest note end in a part, counting only notes that start before the cutoff.
    pub fn part_note_end(&self, part: Part, cutoff_tick: u64) -> Option<u64> {
        let pattern = self.patterns.get(part.pattern)?;
        let last_start = part
            .start_tick
            .saturating_add(part.length_ticks)
            .min(cutoff_tick)
            .checked_sub(1)?;
        // Only the last occurrence of each note can extend the sounding end.
        pattern
            .notes
            .iter()
            .filter_map(|note| {
                let first_start = part.start_tick.checked_add(note.start_tick)?;
                let repeats = last_start
                    .checked_sub(first_start)?
                    .checked_div(pattern.length_ticks)?;
                Some(
                    (first_start + repeats * pattern.length_ticks)
                        .saturating_add(note.duration_ticks),
                )
            })
            .max()
    }

    pub fn next_bar_tick(&self) -> u64 {
        let end = self.end_tick();
        if end == 0 {
            return 0;
        }
        let bar = self.bar_ticks();
        end.div_ceil(bar).saturating_mul(bar)
    }

    /// Append tracks and tempo transitions from a performance at the next bar boundary.
    pub fn append_performance(&mut self, performance: &Performance) -> Result<AppendReport, Error> {
        self.validate()?;
        if performance.ticks_per_quarter == 0 {
            return Err(invalid(
                "imported performance ticks_per_quarter must be > 0",
            ));
        }
        tempo_microseconds(performance.tempo_bpm)?;

        let mut updated = self.clone();
        let offset_ticks = updated.next_bar_tick();
        let src_tpq = performance.ticks_per_quarter;
        let dst_tpq = updated.ticks_per_quarter;
        let adopt_header =
            offset_ticks == 0 && updated.tracks.is_empty() && updated.tempo_changes.is_empty();

        if adopt_header {
            updated.tempo_bpm = performance.tempo_bpm;
            updated.beats_per_bar = performance.beats_per_bar;
            updated.beat_unit = performance.beat_unit;
        } else if offset_ticks > 0 {
            let active_bpm = updated.tempo_bpm_at(offset_ticks);
            if (active_bpm - performance.tempo_bpm).abs() > 0.001 {
                upsert_tempo_change(
                    &mut updated.tempo_changes,
                    offset_ticks,
                    performance.tempo_bpm,
                );
            }
        }

        for change in &performance.tempo_changes {
            if change.tick == 0 {
                continue;
            }
            if change.microseconds_per_quarter == 0 {
                return Err(invalid("tempo change microseconds_per_quarter must be > 0"));
            }
            let scaled = scale_tick(change.tick, src_tpq, dst_tpq)?;
            let tick = offset_ticks
                .checked_add(scaled)
                .ok_or_else(|| invalid("appended tempo change tick exceeds supported range"))?;
            let bpm = (60_000_000.0 / f64::from(change.microseconds_per_quarter)) as f32;
            upsert_tempo_change(&mut updated.tempo_changes, tick, bpm);
        }
        updated.tempo_changes.sort_by_key(|change| change.tick);

        let mut added_notes = 0;
        let mut added_instruments = 0;
        let mut added_tracks = 0;
        for performance_track in &performance.tracks {
            let instrument_index = updated.instruments.len();
            let (instrument, track) = convert_performance_track(
                performance_track,
                instrument_index,
                src_tpq,
                dst_tpq,
                offset_ticks,
            )?;
            added_notes += track.notes.len();
            updated.instruments.push(instrument);
            updated.tracks.push(track);
            added_instruments += 1;
            added_tracks += 1;
        }

        updated.validate()?;
        *self = updated;
        Ok(AppendReport {
            offset_ticks,
            added_instruments,
            added_tracks,
            added_notes,
        })
    }

    fn tempo_bpm_at(&self, tick: u64) -> f32 {
        self.tempo_changes
            .iter()
            .rfind(|change| change.tick <= tick)
            .map_or(self.tempo_bpm, |change| change.bpm)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let json = std::fs::read_to_string(path).map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_json(&json)
    }

    pub fn from_json(json: &str) -> Result<Self, Error> {
        // The version is read by a pass that builds nothing, and the text is then parsed once
        // into the project itself: building a whole document tree first doubled the time a
        // large project takes to open.
        let DeclaredVersion(version) = serde_json::from_str(json)?;
        let mut project = if version == 1 {
            let legacy: legacy::ProjectV1 = serde_json::from_str(json)?;
            if legacy.format != FORMAT_NAME && legacy.format != LEGACY_FORMAT_NAME {
                return Err(Error::InvalidFormat);
            }
            legacy.into_current()
        } else {
            serde_json::from_str::<Self>(json)?
        };
        if project.version == INSERT_IDS_VERSION {
            project.version = FORMAT_VERSION;
        }
        if project.format == LEGACY_FORMAT_NAME {
            project.format = FORMAT_NAME.to_owned();
        }
        project.validate()?;
        Ok(project)
    }

    pub fn to_json_pretty(&self) -> Result<String, Error> {
        self.validate()?;
        let names_inserts_by_id = self.instruments.iter().any(|instrument| {
            !(instrument.insert_ids.is_empty() && instrument.retired_insert_ids.is_empty())
        });
        if names_inserts_by_id {
            let mut declaring = self.clone();
            declaring.version = INSERT_IDS_VERSION;
            return Ok(serde_json::to_string_pretty(&declaring)?);
        }
        Ok(serde_json::to_string_pretty(self)?)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let json = self.to_json_pretty()?;
        atomic_write(path, json.as_bytes())
    }

    pub fn add_instrument(&mut self, instrument: Instrument) -> Result<usize, Error> {
        instrument.validate()?;
        let index = self.instruments.len();
        self.instruments.push(instrument);
        Ok(index)
    }

    pub fn instrument_for_track(&self, track_index: usize) -> Result<&Instrument, Error> {
        let track = self
            .tracks
            .get(track_index)
            .ok_or_else(|| invalid(&format!("track {track_index} does not exist")))?;
        self.instruments
            .get(track.instrument)
            .ok_or_else(|| invalid(&format!("track {track_index} has no instrument")))
    }

    pub fn instrument_for_track_mut(
        &mut self,
        track_index: usize,
    ) -> Result<&mut Instrument, Error> {
        let index = self
            .tracks
            .get(track_index)
            .ok_or_else(|| invalid(&format!("track {track_index} does not exist")))?
            .instrument;
        self.instruments
            .get_mut(index)
            .ok_or_else(|| invalid(&format!("track {track_index} has no instrument")))
    }

    pub fn add_pattern(&mut self, pattern: Pattern) -> Result<usize, Error> {
        pattern.validate()?;
        let index = self.patterns.len();
        self.patterns.push(pattern);
        Ok(index)
    }

    pub fn add_part(&mut self, track_index: usize, part: Part) -> Result<usize, Error> {
        self.validate_part(part)?;
        let track = self.track_mut(track_index)?;
        let index = track.parts.len();
        track.parts.push(part);
        Ok(index)
    }

    pub fn add_track(&mut self, mut track: Track) -> Result<usize, Error> {
        validate_track(&track)?;
        if track.instrument == NEW_TRACK_INSTRUMENT {
            let instrument = Instrument {
                name: track.name.clone(),
                ..Instrument::default()
            };
            track.instrument = self.add_instrument(instrument)?;
        } else if track.instrument >= self.instruments.len() {
            return Err(invalid("track instrument does not exist"));
        }
        let index = self.tracks.len();
        self.tracks.push(track);
        Ok(index)
    }

    pub fn remove_track(&mut self, track_index: usize) -> Result<Track, Error> {
        if track_index >= self.tracks.len() {
            return Err(invalid(&format!("track {track_index} does not exist")));
        }
        Ok(self.tracks.remove(track_index))
    }

    pub fn duplicate_track(&mut self, track_index: usize) -> Result<usize, Error> {
        let mut track = self
            .tracks
            .get(track_index)
            .cloned()
            .ok_or_else(|| invalid(&format!("track {track_index} does not exist")))?;
        let mut instrument = self.instrument_for_track(track_index)?.clone();
        instrument.name = format!("{} Copy", instrument.name);
        track.instrument = self.add_instrument(instrument)?;
        track.name = format!("{} Copy", track.name);
        let new_index = track_index + 1;
        self.tracks.insert(new_index, track);
        Ok(new_index)
    }

    pub fn move_track(&mut self, track_index: usize, new_index: usize) -> Result<(), Error> {
        if track_index >= self.tracks.len() || new_index >= self.tracks.len() {
            return Err(invalid("track move is outside the track list"));
        }
        let track = self.tracks.remove(track_index);
        self.tracks.insert(new_index, track);
        Ok(())
    }

    pub fn add_note(&mut self, track_index: usize, note: Note) -> Result<usize, Error> {
        validate_note(&note)?;
        let track = self.track_mut(track_index)?;
        let index = track.notes.len();
        track.notes.push(note);
        Ok(index)
    }

    pub fn edit_note(
        &mut self,
        track_index: usize,
        note_index: usize,
        edit: NoteEdit,
    ) -> Result<(), Error> {
        if edit.pitch.is_none()
            && edit.velocity.is_none()
            && edit.start_tick.is_none()
            && edit.duration_ticks.is_none()
        {
            return Err(invalid("no note changes requested"));
        }
        let track = self.track_mut(track_index)?;
        let Some(existing) = track.notes.get(note_index).copied() else {
            return Err(invalid(&format!(
                "note {note_index} does not exist on track {track_index}"
            )));
        };
        let mut updated = existing;
        if let Some(pitch) = edit.pitch {
            updated.pitch = pitch;
        }
        if let Some(velocity) = edit.velocity {
            updated.velocity = velocity;
        }
        if let Some(start_tick) = edit.start_tick {
            updated.start_tick = start_tick;
        }
        if let Some(duration_ticks) = edit.duration_ticks {
            updated.duration_ticks = duration_ticks;
        }
        validate_note(&updated)?;
        track.notes[note_index] = updated;
        Ok(())
    }

    pub fn remove_note(&mut self, track_index: usize, note_index: usize) -> Result<Note, Error> {
        let track = self.track_mut(track_index)?;
        if note_index >= track.notes.len() {
            return Err(invalid(&format!(
                "note {note_index} does not exist on track {track_index}"
            )));
        }
        Ok(track.notes.remove(note_index))
    }

    pub fn set_track_muted(&mut self, track_index: usize, muted: bool) -> Result<(), Error> {
        self.track_mut(track_index)?.muted = muted;
        Ok(())
    }

    fn track_mut(&mut self, track_index: usize) -> Result<&mut Track, Error> {
        self.tracks
            .get_mut(track_index)
            .ok_or_else(|| invalid(&format!("track {track_index} does not exist")))
    }

    fn check_expansion_budget(&self, include_muted_track: Option<usize>) -> Result<(), Error> {
        let mut budget = pattern::ExpansionBudget::default();
        for (track_index, track) in self.tracks.iter().enumerate() {
            if track.muted && include_muted_track != Some(track_index) {
                continue;
            }
            for part in &track.parts {
                budget.reserve(&self.patterns[part.pattern], *part)?;
            }
        }
        Ok(())
    }

    /// Whether the parts of the tracks that sound expand to few enough events to play or export,
    /// which `validate` does not ask and `to_performance` requires. An editor asks before and
    /// after a change, so that the change is not what leaves a song unable to play.
    pub fn check_playback_expansion(&self) -> Result<(), Error> {
        self.check_expansion_budget(None)
    }

    pub fn to_performance(&self) -> Result<Performance, Error> {
        self.validate()?;
        self.check_playback_expansion()?;
        let tracks = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(track_index, track)| {
                if track.muted {
                    return None;
                }
                let instrument = &self.instruments[track.instrument];
                let mut notes = track.notes.clone();
                let mut pitch_bends = track.pitch_bends.clone();
                let mut aftertouch = track.aftertouch.clone();
                let mut controllers = track.controllers.clone();
                let mut mixer_automation = track.mixer_automation.clone();
                for part in &track.parts {
                    pattern::expand_part(
                        &self.patterns[part.pattern],
                        *part,
                        &mut notes,
                        &mut pitch_bends,
                        &mut aftertouch,
                        &mut controllers,
                        &mut mixer_automation,
                    );
                }
                if notes.is_empty()
                    && pitch_bends.is_empty()
                    && aftertouch.is_empty()
                    && controllers.is_empty()
                    && mixer_automation.is_empty()
                {
                    return None;
                }
                notes.sort_by_key(|note| note.start_tick);
                pitch_bends.sort_by_key(|event| event.tick);
                aftertouch.sort_by_key(|event| event.tick);
                controllers.sort_by_key(|event| event.tick);
                mixer_automation.sort_by_key(|event| event.tick);
                Some(PerformanceTrack {
                    track_index,
                    name: track.name.clone(),
                    notes: notes
                        .iter()
                        .map(|note| PerformanceNote {
                            note: note.pitch,
                            velocity: note.velocity,
                            start_tick: note.start_tick,
                            duration_ticks: note.duration_ticks,
                        })
                        .collect(),
                    pitch_bends,
                    aftertouch,
                    controllers,
                    mixer_automation,
                    pitch_bend_range_semitones: instrument.pitch_bend_range_semitones,
                    skipped_controller_events: 0,
                    program: instrument.midi_program,
                    volume: Some((instrument.gain * 127.0).round() as u8),
                    pan: Some(((instrument.pan + 1.0) * 63.5).round() as u8),
                })
            })
            .collect();
        Ok(Performance {
            tracks,
            ..self.timing()?
        })
    }

    /// The project's meter and tempo map with no tracks: what converting between ticks and
    /// seconds needs, without expanding a single pattern. A playhead asks for it every frame.
    pub fn timing(&self) -> Result<Performance, Error> {
        self.validate_timing()?;
        let mut tempo_changes = Vec::with_capacity(self.tempo_changes.len() + 1);
        tempo_changes.push(PerformanceTempoChange {
            tick: 0,
            microseconds_per_quarter: tempo_microseconds(self.tempo_bpm)?,
        });
        for change in &self.tempo_changes {
            tempo_changes.push(PerformanceTempoChange {
                tick: change.tick,
                microseconds_per_quarter: tempo_microseconds(change.bpm)?,
            });
        }
        Ok(Performance {
            tempo_bpm: self.tempo_bpm,
            beats_per_bar: self.beats_per_bar,
            beat_unit: self.beat_unit,
            ticks_per_quarter: self.ticks_per_quarter,
            tempo_changes,
            tracks: Vec::new(),
        })
    }

    /// Limit arrangement playback without modifying shared pattern contents.
    pub fn truncate_timeline(&mut self, end_tick: u64) {
        for track in &mut self.tracks {
            track.notes.retain(|note| note.start_tick < end_tick);
            track.pitch_bends.retain(|event| event.tick < end_tick);
            track.aftertouch.retain(|event| event.tick < end_tick);
            track.controllers.retain(|event| event.tick < end_tick);
            track.mixer_automation.retain(|event| event.tick < end_tick);
            for part in &mut track.parts {
                part.length_ticks = part
                    .length_ticks
                    .min(end_tick.saturating_sub(part.start_tick));
            }
            track.parts.retain(|part| part.length_ticks > 0);
        }
    }

    /// What converting between ticks and seconds relies on: a tempo map in strictly increasing
    /// order, a meter, and a tick division that is not zero. Unordered tempo changes would
    /// underflow the subtraction between them.
    fn validate_timing(&self) -> Result<(), Error> {
        tempo_microseconds(self.tempo_bpm)?;
        let mut previous_tick = 0;
        for change in &self.tempo_changes {
            if change.tick == 0 || change.tick <= previous_tick {
                return Err(invalid(
                    "tempo changes must have strictly increasing ticks greater than zero",
                ));
            }
            tempo_microseconds(change.bpm)?;
            previous_tick = change.tick;
        }
        if self.beats_per_bar == 0 {
            return Err(invalid("beats_per_bar must be greater than zero"));
        }
        if self.beat_unit == 0 || !self.beat_unit.is_power_of_two() {
            return Err(invalid("beat_unit must be a power of two"));
        }
        if self.ticks_per_quarter == 0 {
            return Err(invalid("ticks_per_quarter must be greater than zero"));
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), Error> {
        if self.format != FORMAT_NAME {
            return Err(Error::InvalidFormat);
        }
        if self.version != FORMAT_VERSION {
            return Err(Error::UnsupportedVersion(self.version));
        }
        if self.name.trim().is_empty() {
            return Err(invalid("project name cannot be empty"));
        }
        self.validate_timing()?;
        if !(8_000..=192_000).contains(&self.sample_rate) {
            return Err(invalid("sample_rate must be between 8000 and 192000"));
        }
        if !self.master_gain.is_finite() || !(0.0..=1.0).contains(&self.master_gain) {
            return Err(invalid("master_gain must be between 0 and 1"));
        }
        for bus in &self.send_buses {
            bus.validate()
                .map_err(|error| invalid(&error.to_string()))?;
        }
        if self.source_midi.as_deref().is_some_and(str::is_empty) {
            return Err(invalid("source_midi cannot be empty when present"));
        }
        for instrument in &self.instruments {
            instrument.validate()?;
        }
        for pattern in &self.patterns {
            pattern.validate()?;
        }
        // A pattern used by many parts is gathered once, so the cost of validating is bounded
        // by the file's size rather than by its notes times its parts.
        let mut reaches: Vec<Option<PatternReach>> = Vec::new();
        reaches.resize_with(self.patterns.len(), || None);
        for track in &self.tracks {
            validate_track(track)?;
            if track.instrument >= self.instruments.len() {
                return Err(invalid("track instrument does not exist"));
            }
            for part in &track.parts {
                let (last_start, part_end) = self.part_bounds(*part)?;
                let pattern = &self.patterns[part.pattern];
                let reach = reaches[part.pattern].get_or_insert_with(|| PatternReach::of(pattern));
                if reach.may_overflow(last_start, part_end) {
                    // The walk is only reached for a part that is refused, so it runs at most
                    // once, and the refusal is in exactly the words it has always had.
                    check_expanded_notes(pattern, last_start, part_end)?;
                }
            }
        }
        Ok(())
    }

    fn validate_part(&self, part: Part) -> Result<(), Error> {
        let (last_start, part_end) = self.part_bounds(part)?;
        check_expanded_notes(&self.patterns[part.pattern], last_start, part_end)
    }

    /// The start of the part's last occurrence of its pattern and the tick the part ends at,
    /// once the part is known to name a pattern and to fit the tick range.
    fn part_bounds(&self, part: Part) -> Result<(u64, u64), Error> {
        if part.pattern >= self.patterns.len() {
            return Err(invalid("part pattern does not exist"));
        }
        if part.length_ticks == 0 {
            return Err(invalid("part length must be greater than zero"));
        }
        let part_end = part
            .start_tick
            .checked_add(part.length_ticks)
            .ok_or_else(|| invalid("part end tick exceeds the supported range"))?;
        let pattern = &self.patterns[part.pattern];
        let last_occurrence = (part.length_ticks - 1) / pattern.length_ticks;
        let last_start = part
            .start_tick
            .checked_add(last_occurrence * pattern.length_ticks)
            .ok_or_else(|| invalid("part occurrence exceeds the supported range"))?;
        Ok((last_start, part_end))
    }
}

/// The version a project file's top level declares, read without keeping anything else of it.
/// A file that declares none, or one that is not a whole number, is the first format's; of a
/// version written twice the last counts.
struct DeclaredVersion(u64);

impl<'de> Deserialize<'de> for DeclaredVersion {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TopLevel;

        impl<'de> serde::de::Visitor<'de> for TopLevel {
            type Value = DeclaredVersion;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a project")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut fields: A,
            ) -> Result<Self::Value, A::Error> {
                let mut version = None;
                while let Some(name) = fields.next_key::<String>()? {
                    if name == "version" {
                        version = fields.next_value::<serde_json::Value>()?.as_u64();
                    } else {
                        fields.next_value::<serde::de::IgnoredAny>()?;
                    }
                }
                Ok(DeclaredVersion(version.unwrap_or(1)))
            }
        }

        deserializer.deserialize_map(TopLevel)
    }
}

/// Every note of the pattern's occurrence at `last_start` must start within the tick range, and
/// one that starts before `part_end` must also end within it. The last occurrence is the one
/// that reaches furthest, so it stands for all of them.
fn check_expanded_notes(pattern: &Pattern, last_start: u64, part_end: u64) -> Result<(), Error> {
    for note in &pattern.notes {
        let start = last_start
            .checked_add(note.start_tick)
            .ok_or_else(|| invalid("expanded note start exceeds the supported range"))?;
        if start < part_end {
            start
                .checked_add(note.duration_ticks)
                .ok_or_else(|| invalid("expanded note end exceeds the supported range"))?;
        }
    }
    Ok(())
}

/// How far a pattern's notes reach, gathered once per pattern so that each part using it asks
/// with a search instead of a walk. Answers exactly what `check_expanded_notes` would refuse.
struct PatternReach {
    greatest_start: Option<u64>,
    /// The notes' starts in ascending order: a pattern keeps its notes in the order entered.
    ascending_starts: Vec<u64>,
    /// For each position in `ascending_starts`, the greatest start plus duration among the notes
    /// up to it; wider than a tick so that the sum itself cannot overflow.
    running_greatest_end: Vec<u128>,
}

impl PatternReach {
    fn of(pattern: &Pattern) -> Self {
        let mut notes: Vec<(u64, u64)> = pattern
            .notes
            .iter()
            .map(|note| (note.start_tick, note.duration_ticks))
            .collect();
        notes.sort_unstable();
        let mut greatest_end = 0_u128;
        let running_greatest_end = notes
            .iter()
            .map(|&(start, duration)| {
                greatest_end = greatest_end.max(u128::from(start) + u128::from(duration));
                greatest_end
            })
            .collect();
        Self {
            greatest_start: notes.last().map(|&(start, _)| start),
            ascending_starts: notes.into_iter().map(|(start, _)| start).collect(),
            running_greatest_end,
        }
    }

    fn may_overflow(&self, last_start: u64, part_end: u64) -> bool {
        let room = u64::MAX - last_start;
        if self.greatest_start.is_some_and(|start| start > room) {
            return true;
        }
        // `last_start < part_end` always, so only notes starting before this many ticks into the
        // occurrence sound inside the part and must also end in range.
        let sounding_before = part_end - last_start;
        let sounding = self
            .ascending_starts
            .partition_point(|&start| start < sounding_before);
        sounding > 0 && self.running_greatest_end[sounding - 1] > u128::from(room)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn atomic_write(path: impl AsRef<Path>, data: &[u8]) -> Result<(), Error> {
    let path = path.as_ref();
    let permissions = match fs::metadata(path) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(source) => {
            return Err(Error::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| invalid("output path must have a UTF-8 file name"))?;
    let temporary_path = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)
            .map_err(|source| Error::Io {
                path: temporary_path.clone(),
                source,
            })?;
        file.write_all(data)
            .and_then(|()| file.sync_all())
            .map_err(|source| Error::Io {
                path: temporary_path.clone(),
                source,
            })?;
        if let Some(permissions) = permissions {
            fs::set_permissions(&temporary_path, permissions).map_err(|source| Error::Io {
                path: temporary_path.clone(),
                source,
            })?;
        }
        drop(file);
        fs::rename(&temporary_path, path).map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary_path);
    }
    result
}

fn validate_track(track: &Track) -> Result<(), Error> {
    if track.name.trim().is_empty() {
        return Err(invalid("track name cannot be empty"));
    }
    pattern::validate_events(
        1,
        &track.notes,
        &track.pitch_bends,
        &track.aftertouch,
        &track.controllers,
        &track.mixer_automation,
    )
}

pub(crate) fn validate_note(note: &Note) -> Result<(), Error> {
    if note.pitch > 127 || note.velocity == 0 || note.velocity > 127 {
        return Err(invalid(
            "note pitch must be 0..=127 and velocity must be 1..=127",
        ));
    }
    if note.duration_ticks == 0 {
        return Err(invalid("note duration must be greater than zero"));
    }
    note.start_tick
        .checked_add(note.duration_ticks)
        .ok_or_else(|| invalid("note end tick exceeds the supported range"))?;
    Ok(())
}

fn tempo_microseconds(tempo_bpm: f32) -> Result<u32, Error> {
    if !tempo_bpm.is_finite() || tempo_bpm <= 0.0 {
        return Err(invalid("tempo_bpm must be finite and positive"));
    }
    let microseconds = (60_000_000.0 / f64::from(tempo_bpm)).round();
    if !(1.0..=0x00ff_ffff as f64).contains(&microseconds) {
        return Err(invalid("tempo_bpm is outside the MIDI-compatible range"));
    }
    Ok(microseconds as u32)
}

pub(crate) fn invalid(message: &str) -> Error {
    Error::InvalidProject(message.to_owned())
}

fn scale_tick(tick: u64, src_tpq: u16, dst_tpq: u16) -> Result<u64, Error> {
    if src_tpq == dst_tpq {
        return Ok(tick);
    }
    let scaled =
        (u128::from(tick) * u128::from(dst_tpq) + u128::from(src_tpq / 2)) / u128::from(src_tpq);
    u64::try_from(scaled).map_err(|_| invalid("scaled tick exceeds supported range"))
}

fn shift_tick(tick: u64, src_tpq: u16, dst_tpq: u16, offset_ticks: u64) -> Result<u64, Error> {
    offset_ticks
        .checked_add(scale_tick(tick, src_tpq, dst_tpq)?)
        .ok_or_else(|| invalid("appended event tick exceeds supported range"))
}

fn upsert_tempo_change(changes: &mut Vec<TempoChange>, tick: u64, bpm: f32) {
    if let Some(existing) = changes.iter_mut().find(|change| change.tick == tick) {
        existing.bpm = bpm;
    } else {
        changes.push(TempoChange { tick, bpm });
    }
}

fn convert_performance_track(
    track: &PerformanceTrack,
    instrument_index: usize,
    src_tpq: u16,
    dst_tpq: u16,
    offset_ticks: u64,
) -> Result<(Instrument, Track), Error> {
    let instrument = Instrument {
        name: track.name.clone(),
        midi_program: track.program,
        gain: track.volume.map_or(0.8, |volume| f32::from(volume) / 127.0),
        pan: track.pan.map_or(0.0, |pan| match pan {
            64 => 0.0,
            0..=63 => f32::from(pan) / 64.0 - 1.0,
            _ => f32::from(pan - 64) / 63.0,
        }),
        pitch_bend_range_semitones: track.pitch_bend_range_semitones,
        ..Instrument::default()
    };
    let notes = track
        .notes
        .iter()
        .map(|note| {
            Ok(Note {
                pitch: note.note,
                velocity: note.velocity,
                start_tick: shift_tick(note.start_tick, src_tpq, dst_tpq, offset_ticks)?,
                duration_ticks: scale_tick(note.duration_ticks, src_tpq, dst_tpq)?.max(1),
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let pitch_bends = track
        .pitch_bends
        .iter()
        .map(|event| {
            Ok(PitchBend {
                tick: shift_tick(event.tick, src_tpq, dst_tpq, offset_ticks)?,
                value: event.value,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let aftertouch = track
        .aftertouch
        .iter()
        .map(|event| {
            Ok(Aftertouch {
                tick: shift_tick(event.tick, src_tpq, dst_tpq, offset_ticks)?,
                note: event.note,
                value: event.value,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let controllers = track
        .controllers
        .iter()
        .map(|event| {
            Ok(ControllerEvent {
                tick: shift_tick(event.tick, src_tpq, dst_tpq, offset_ticks)?,
                controller: event.controller,
                value: event.value,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let mixer_automation = track
        .mixer_automation
        .iter()
        .map(|event| {
            Ok(MixerAutomationEvent {
                tick: shift_tick(event.tick, src_tpq, dst_tpq, offset_ticks)?,
                parameter: event.parameter,
                value: event.value,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok((
        instrument,
        Track {
            name: track.name.clone(),
            instrument: instrument_index,
            notes,
            pitch_bends,
            aftertouch,
            controllers,
            mixer_automation,
            ..Track::default()
        },
    ))
}

#[cfg(test)]
mod validation_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_project_round_trips_and_converts_to_performance() {
        let mut project = Project::new("Test Song");
        project.ticks_per_quarter = 128;
        project.source_midi = Some("song.mid".to_owned());
        let track = project
            .add_track(Track {
                name: "Lead".to_owned(),
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].pan = -0.25;
        project.instruments[0].inserts =
            vec![evil_synth::InsertEffect::Bitcrush(evil_synth::Bitcrush {
                bits: 6,
                downsample: 2,
                mix: 0.75,
            })];
        project.instruments[0].send_gains = [0.25, 0.5];
        project.send_buses[0].effect = Some(evil_synth::InsertEffect::Waveshaper(
            evil_synth::Waveshaper::default(),
        ));
        project.send_buses[0].gain = 0.5;
        project
            .add_note(
                track,
                Note {
                    pitch: 69,
                    velocity: 110,
                    start_tick: 128,
                    duration_ticks: 64,
                },
            )
            .unwrap();
        let json = project.to_json_pretty().unwrap();
        let decoded = Project::from_json(&json).unwrap();
        let performance = decoded.to_performance().unwrap();
        let timing = decoded.timing().unwrap();
        assert!(timing.tracks.is_empty(), "timing expands no pattern");
        assert_eq!(timing.tempo_changes, performance.tempo_changes);
        assert_eq!(timing.seconds_at(1_920), performance.seconds_at(1_920));
        let mut unordered = decoded.clone();
        unordered.tempo_changes = vec![
            TempoChange {
                tick: 960,
                bpm: 100.0,
            },
            TempoChange {
                tick: 480,
                bpm: 90.0,
            },
        ];
        assert!(unordered.timing().is_err(), "unordered tempo changes");
        let mut undivided = decoded.clone();
        undivided.ticks_per_quarter = 0;
        assert!(undivided.timing().is_err(), "a zero tick division");
        assert_eq!(performance.note_count(), 1);
        assert_eq!(performance.tracks[0].name, "Lead");
        let (start, duration) = performance.note_timing(&performance.tracks[0].notes[0]);
        assert!((start - 0.5).abs() < 0.000_001);
        assert!((duration - 0.25).abs() < 0.000_001);
        assert_eq!(decoded.instruments[0].pan, -0.25);
        assert_eq!(
            decoded.instruments[0].inserts,
            project.instruments[0].inserts
        );
        assert_eq!(decoded.instruments[0].send_gains, [0.25, 0.5]);
        assert_eq!(decoded.send_buses, project.send_buses);
        assert_eq!(decoded.source_midi.as_deref(), Some("song.mid"));
    }

    #[test]
    fn version_one_tracks_migrate_to_instruments_without_losing_performance() {
        let project = Project::from_json(
            r#"{
                "format":"midi-evil-project","version":1,"name":"Old Song",
                "tracks":[{"name":"Lead","patch":"nasty","gain":0.5,"pan":-0.25,
                    "pitch_bend_range_semitones":7.0,
                    "notes":[{"pitch":69,"velocity":110,"start_tick":128,"duration_ticks":64}]}]
            }"#,
        )
        .unwrap();
        assert_eq!(project.version, FORMAT_VERSION);
        assert_eq!(project.instruments[0].patch(), Some("nasty"));
        assert_eq!(project.instruments[0].pitch_bend_range_semitones, 7.0);
        assert_eq!(project.to_performance().unwrap().note_count(), 1);
        assert_eq!(project.tracks[0].instrument, 0);
        assert!(project.instruments[0].inserts.is_empty());
        assert_eq!(project.instruments[0].send_gains, [0.0; SEND_COUNT]);
        assert!(project.send_buses.iter().all(|bus| bus.gain == 0.0));
    }

    #[test]
    fn shared_patterns_expand_into_repeated_and_cropped_parts() {
        let mut project = Project::new("Patterns");
        project.add_track(Track::default()).unwrap();
        let pattern = project
            .add_pattern(Pattern {
                name: "Beat".to_owned(),
                length_ticks: 480,
                notes: vec![Note {
                    start_tick: 120,
                    duration_ticks: 600,
                    ..Note::default()
                }],
                controllers: vec![ControllerEvent {
                    tick: 120,
                    controller: 1,
                    value: 90,
                }],
                ..Pattern::default()
            })
            .unwrap();
        project
            .add_part(
                0,
                Part {
                    pattern,
                    start_tick: 480,
                    length_ticks: 900,
                },
            )
            .unwrap();
        let performance = project.to_performance().unwrap();
        let starts: Vec<_> = performance.tracks[0]
            .notes
            .iter()
            .map(|note| note.start_tick)
            .collect();
        assert_eq!(starts, [600, 1080]);
        assert_eq!(performance.tracks[0].notes[0].duration_ticks, 600);
        assert_eq!(performance.tracks[0].controllers.len(), 2);
        project.truncate_timeline(1_000);
        assert_eq!(project.to_performance().unwrap().note_count(), 1);
    }

    #[test]
    fn part_expansion_rejects_note_end_overflow_without_adding_the_part() {
        let mut project = Project::new("Overflow");
        project.add_track(Track::default()).unwrap();
        let pattern = project
            .add_pattern(Pattern {
                notes: vec![Note {
                    duration_ticks: 100,
                    ..Note::default()
                }],
                ..Pattern::default()
            })
            .unwrap();
        let result = project.add_part(
            0,
            Part {
                pattern,
                start_tick: u64::MAX - 5,
                length_ticks: 5,
            },
        );
        assert!(result.is_err());
        assert!(project.tracks[0].parts.is_empty());
    }

    #[test]
    fn tracks_can_share_an_instrument_and_scale_beyond_midi_channels() {
        let mut project = Project::new("Shared");
        let instrument = project.add_instrument(Instrument::default()).unwrap();
        for index in 0..64 {
            project
                .add_track(Track {
                    name: format!("Track {index}"),
                    instrument,
                    notes: vec![Note::default()],
                    ..Track::default()
                })
                .unwrap();
        }
        assert_eq!(project.instruments.len(), 1);
        assert_eq!(project.to_performance().unwrap().note_count(), 64);
    }

    #[test]
    fn native_capacity_covers_instruments_patterns_events_and_parts() {
        let mut project = Project::new("Capacity");
        let instruments: Vec<_> = (0..16)
            .map(|index| {
                project
                    .add_instrument(Instrument::synth(format!("Instrument {index}"), "lead"))
                    .unwrap()
            })
            .collect();
        for index in 0..64 {
            project
                .add_track(Track {
                    name: format!("Track {index}"),
                    instrument: instruments[index % 16],
                    ..Track::default()
                })
                .unwrap();
        }
        for index in 0..100 {
            let event_count = if index == 99 { 1_000 } else { 1 };
            project
                .add_pattern(Pattern {
                    name: format!("Pattern {index}"),
                    notes: (0..event_count)
                        .map(|_| Note {
                            duration_ticks: 1,
                            ..Note::default()
                        })
                        .collect(),
                    ..Pattern::default()
                })
                .unwrap();
        }
        for index in 0..1_000 {
            project
                .add_part(
                    index % 64,
                    Part {
                        pattern: index % 99,
                        start_tick: 0,
                        length_ticks: 1_920,
                    },
                )
                .unwrap();
        }
        project
            .add_part(
                0,
                Part {
                    pattern: 99,
                    start_tick: 0,
                    length_ticks: 1_920,
                },
            )
            .unwrap();
        let performance = project.to_performance().unwrap();
        assert_eq!(project.instruments.len(), 16);
        assert_eq!(project.tracks.len(), 64);
        assert_eq!(project.patterns.len(), 100);
        assert_eq!(project.patterns[99].notes.len(), 1_000);
        assert_eq!(
            project
                .tracks
                .iter()
                .map(|track| track.parts.len())
                .sum::<usize>(),
            1_001
        );
        assert_eq!(performance.tracks.len(), 64);
        assert_eq!(performance.note_count(), 2_000);
    }

    #[test]
    fn muted_tracks_are_excluded_from_performance() {
        let mut project = Project::new("Muted");
        project
            .add_track(Track {
                muted: true,
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        assert_eq!(project.to_performance().unwrap().note_count(), 0);
    }

    #[test]
    fn note_editing_and_mute_changes_are_validated() {
        let mut project = Project::new("Editing");
        project.add_track(Track::default()).unwrap();
        project.add_note(0, Note::default()).unwrap();
        project
            .edit_note(
                0,
                0,
                NoteEdit {
                    pitch: Some(62),
                    velocity: Some(90),
                    start_tick: Some(256),
                    duration_ticks: Some(64),
                },
            )
            .unwrap();
        assert_eq!(project.tracks[0].notes[0].pitch, 62);
        assert_eq!(project.tracks[0].notes[0].start_tick, 256);
        assert_eq!(project.tracks[0].notes[0].duration_ticks, 64);
        assert!(
            project
                .edit_note(
                    0,
                    0,
                    NoteEdit {
                        duration_ticks: Some(0),
                        ..NoteEdit::default()
                    }
                )
                .is_err()
        );
        assert_eq!(project.tracks[0].notes[0].duration_ticks, 64);
        assert!(project.remove_note(0, 99).is_err());
        assert_eq!(project.remove_note(0, 0).unwrap().pitch, 62);
        project.set_track_muted(0, true).unwrap();
        assert!(project.tracks[0].muted);
        project.set_track_muted(0, false).unwrap();
        assert!(!project.tracks[0].muted);
    }

    #[test]
    fn track_management_duplicates_reorders_and_removes_tracks() {
        let mut project = Project::new("Tracks");
        project
            .add_track(Track {
                name: "Lead".to_owned(),
                notes: vec![Note::default()],
                ..Track::default()
            })
            .unwrap();
        project
            .add_track(Track {
                name: "Bass".to_owned(),
                ..Track::default()
            })
            .unwrap();
        assert_eq!(project.duplicate_track(0).unwrap(), 1);
        assert_eq!(project.tracks[1].name, "Lead Copy");
        assert_eq!(project.tracks[1].notes.len(), 1);
        assert_ne!(project.tracks[0].instrument, project.tracks[1].instrument);
        project.move_track(2, 0).unwrap();
        assert_eq!(project.tracks[0].name, "Bass");
        assert_eq!(project.remove_track(1).unwrap().name, "Lead");
        assert_eq!(project.tracks.len(), 2);
        assert!(project.move_track(99, 0).is_err());
    }

    #[test]
    fn track_automation_round_trips_through_native_json() {
        let mut project = Project::new("Bend");
        project.add_track(Track::default()).unwrap();
        project.instruments[0].pitch_bend_range_semitones = 7.0;
        project.tracks[0].pitch_bends = vec![PitchBend {
            tick: 240,
            value: -4096,
        }];
        project.tracks[0].aftertouch = vec![Aftertouch {
            tick: 240,
            note: Some(60),
            value: 96,
        }];
        project.tracks[0].controllers = vec![ControllerEvent {
            tick: 240,
            controller: 1,
            value: 96,
        }];
        project.tracks[0].mixer_automation = vec![
            MixerAutomationEvent {
                tick: 0,
                parameter: MixerParameter::Gain,
                value: 0.75,
            },
            MixerAutomationEvent {
                tick: 480,
                parameter: MixerParameter::Insert {
                    slot: 0,
                    parameter: EffectParameter::ReverbMix,
                },
                value: 0.5,
            },
        ];
        let decoded = Project::from_json(&project.to_json_pretty().unwrap()).unwrap();
        assert_eq!(decoded.tracks[0].pitch_bends, project.tracks[0].pitch_bends);
        assert_eq!(decoded.tracks[0].aftertouch, project.tracks[0].aftertouch);
        assert_eq!(decoded.tracks[0].controllers, project.tracks[0].controllers);
        assert_eq!(
            decoded.tracks[0].mixer_automation,
            project.tracks[0].mixer_automation
        );
        assert_eq!(decoded.instruments[0].pitch_bend_range_semitones, 7.0);
    }

    #[test]
    fn performance_import_preserves_tempo_changes() {
        let performance = Performance {
            tempo_bpm: 120.0,
            beats_per_bar: 4,
            beat_unit: 4,
            ticks_per_quarter: 128,
            tempo_changes: vec![
                PerformanceTempoChange {
                    tick: 0,
                    microseconds_per_quarter: 500_000,
                },
                PerformanceTempoChange {
                    tick: 128,
                    microseconds_per_quarter: 250_000,
                },
            ],
            tracks: vec![PerformanceTrack {
                track_index: 5,
                name: "Imported".to_owned(),
                notes: vec![PerformanceNote {
                    note: 60,
                    velocity: 100,
                    start_tick: 128,
                    duration_ticks: 128,
                }],
                pitch_bends: Vec::new(),
                aftertouch: Vec::new(),
                controllers: Vec::new(),
                mixer_automation: Vec::new(),
                pitch_bend_range_semitones: 2.0,
                skipped_controller_events: 0,
                program: Some(80),
                volume: Some(100),
                pan: Some(64),
            }],
        };
        let project = Project::from_performance("MIDI", &performance).unwrap();
        assert_eq!(project.tracks[0].name, "Imported");
        assert_eq!(project.instruments[0].midi_program, Some(80));
        assert_eq!(project.instruments[0].pan, 0.0);
        assert_eq!(project.tempo_changes.len(), 1);
        assert_eq!(project.tempo_changes[0].tick, 128);
        assert_eq!(project.tempo_changes[0].bpm, 240.0);
        let performance = project.to_performance().unwrap();
        let (start, duration) = performance.note_timing(&performance.tracks[0].notes[0]);
        assert!((start - 0.5).abs() < 0.000_001);
        assert!((duration - 0.25).abs() < 0.000_001);
    }

    #[test]
    fn legacy_project_json_is_migrated_to_the_evil_format() {
        let project =
            Project::from_json(r#"{"format":"rusty-music-project","name":"Legacy Song"}"#).unwrap();
        assert_eq!(project.format, FORMAT_NAME);
        assert_eq!(project.name, "Legacy Song");
        assert!(
            project
                .to_json_pretty()
                .unwrap()
                .contains("midi-evil-project")
        );
    }

    #[test]
    fn save_and_load_round_trip_through_the_filesystem() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("song.evil");
        let project = Project::new("Saved Song");
        project.save(&path).unwrap();
        assert_eq!(Project::load(&path).unwrap().name, "Saved Song");
        project.save(&path).unwrap();
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn channel_and_send_graph_settings_are_validated() {
        let mut project = Project::new("Invalid graph");
        project.add_track(Track::default()).unwrap();
        project.instruments[0].inserts = (0..5)
            .map(|_| evil_synth::InsertEffect::Bitcrush(evil_synth::Bitcrush::default()))
            .collect();
        assert!(project.validate().is_err());
        project.instruments[0].inserts.truncate(4);
        project.instruments[0].send_gains[0] = f32::NAN;
        assert!(project.validate().is_err());
        project.instruments[0].send_gains[0] = 0.0;
        project.send_buses[1].gain = -0.1;
        assert!(project.validate().is_err());
    }

    #[test]
    fn invalid_notes_and_versions_are_rejected() {
        let mut project = Project::new("Invalid");
        assert!(
            project
                .add_note(
                    0,
                    Note {
                        duration_ticks: 0,
                        ..Note::default()
                    }
                )
                .is_err()
        );
        project.version = 99;
        assert!(matches!(
            project.validate(),
            Err(Error::UnsupportedVersion(99))
        ));
    }

    #[test]
    fn clear_song_resets_sequence_and_tempo_while_preserving_instruments_and_mixer() {
        let mut project = Project::new("Clear song");
        project.tempo_bpm = 138.0;
        project.beats_per_bar = 3;
        project.beat_unit = 4;
        project.tempo_changes.push(TempoChange {
            tick: 480,
            bpm: 150.0,
        });
        project.master_gain = 0.65;
        project.send_buses[0].gain = 0.4;
        let pattern = project
            .add_pattern(Pattern {
                name: "Loop".into(),
                notes: vec![Note::default()],
                ..Pattern::default()
            })
            .unwrap();
        project
            .add_track(Track {
                name: "Synth".into(),
                muted: true,
                notes: vec![Note::default()],
                parts: vec![Part {
                    pattern,
                    start_tick: 0,
                    length_ticks: 480,
                }],
                ..Track::default()
            })
            .unwrap();
        project.instruments[0].gain = 0.55;
        project.instruments[0].send_gains = [0.3, 0.2];

        project.clear_song();
        assert!(project.patterns.is_empty());
        assert!(project.tempo_changes.is_empty());
        assert_eq!(project.tempo_bpm, 120.0);
        assert_eq!((project.beats_per_bar, project.beat_unit), (4, 4));
        assert_eq!(project.tracks.len(), 1);
        assert!(!project.tracks[0].muted);
        assert!(project.tracks[0].notes.is_empty());
        assert!(project.tracks[0].parts.is_empty());
        assert_eq!(project.instruments[0].gain, 0.55);
        assert_eq!(project.instruments[0].send_gains, [0.3, 0.2]);
        assert_eq!(project.master_gain, 0.65);
        assert_eq!(project.send_buses[0].gain, 0.4);
    }

    #[test]
    fn append_performance_offsets_to_next_bar_scales_tpq_and_preserves_tempo() {
        let mut project = Project::new("Base");
        project.tempo_bpm = 100.0;
        project
            .add_track(Track {
                name: "Existing".into(),
                notes: vec![Note {
                    start_tick: 0,
                    duration_ticks: 600,
                    ..Note::default()
                }],
                ..Track::default()
            })
            .unwrap();
        let performance = Performance {
            tempo_bpm: 140.0,
            beats_per_bar: 4,
            beat_unit: 4,
            ticks_per_quarter: 240,
            tempo_changes: vec![
                PerformanceTempoChange {
                    tick: 0,
                    microseconds_per_quarter: 428_571,
                },
                PerformanceTempoChange {
                    tick: 240,
                    microseconds_per_quarter: 375_000,
                },
            ],
            tracks: vec![PerformanceTrack {
                track_index: 0,
                name: "Appended".into(),
                notes: vec![PerformanceNote {
                    note: 67,
                    velocity: 110,
                    start_tick: 120,
                    duration_ticks: 240,
                }],
                pitch_bends: Vec::new(),
                aftertouch: Vec::new(),
                controllers: Vec::new(),
                mixer_automation: Vec::new(),
                pitch_bend_range_semitones: 2.0,
                skipped_controller_events: 0,
                program: Some(12),
                volume: Some(127),
                pan: Some(64),
            }],
        };

        let report = project.append_performance(&performance).unwrap();
        assert_eq!(report.offset_ticks, 1920);
        assert_eq!(report.added_tracks, 1);
        assert_eq!(report.added_notes, 1);
        assert_eq!(project.tempo_bpm, 100.0);
        assert_eq!(project.tempo_changes.len(), 2);
        assert_eq!(project.tempo_changes[0].tick, 1920);
        assert_eq!(project.tempo_changes[0].bpm, 140.0);
        assert_eq!(project.tempo_changes[1].tick, 2400);
        assert_eq!(project.tempo_changes[1].bpm, 160.0);
        assert_eq!(project.tracks[1].notes[0].start_tick, 2160);
        assert_eq!(project.tracks[1].notes[0].duration_ticks, 480);
        assert_eq!(project.instruments[1].midi_program, Some(12));
        project.to_performance().unwrap();
    }
}
