use evil_synth::{INSERT_LIMIT, InsertEffect, Patch, SEND_COUNT};
use serde::{Deserialize, Serialize};

use crate::{Error, invalid};

pub const DEFAULT_DRUM_BASE_NOTE: u8 = 36;
pub const DRUM_PAD_COUNT: u8 = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Instrument {
    pub name: String,
    pub source: InstrumentSource,
    /// General MIDI program to preserve on export, overriding the patch default.
    pub midi_program: Option<u8>,
    pub gain: f32,
    pub pan: f32,
    pub pitch_bend_range_semitones: f32,
    /// Ordered channel inserts applied after the instrument's legacy patch effects.
    pub inserts: Vec<InsertEffect>,
    /// The id mixer automation addresses each insert by, in the inserts' order. Empty when every
    /// id is the insert's own slot, as in every file written before inserts had ids: change the
    /// inserts through `move_insert`, `Project::remove_insert` and `Project::add_insert`, which
    /// keep them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub insert_ids: Vec<u8>,
    /// Ids of removed inserts that automation still named: no insert added later takes one while
    /// it does, or points left behind would drive an effect they were not written for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub retired_insert_ids: Vec<u8>,
    pub send_gains: [f32; SEND_COUNT],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InstrumentSource {
    Synth {
        patch: String,
    },
    DrumKit {
        kit: String,
        #[serde(default = "default_drum_base_note")]
        base_note: u8,
    },
}

impl Default for Instrument {
    fn default() -> Self {
        Self {
            name: "Instrument".to_owned(),
            source: InstrumentSource::Synth {
                patch: "lead".to_owned(),
            },
            midi_program: None,
            gain: 0.8,
            pan: 0.0,
            pitch_bend_range_semitones: 2.0,
            inserts: Vec::new(),
            insert_ids: Vec::new(),
            retired_insert_ids: Vec::new(),
            send_gains: [0.0; SEND_COUNT],
        }
    }
}

impl Instrument {
    pub fn synth(name: impl Into<String>, patch: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source: InstrumentSource::Synth {
                patch: patch.into(),
            },
            ..Self::default()
        }
    }

    pub fn apply_patch_metadata(&mut self, patch: &Patch) {
        self.midi_program = patch.midi_program;
        self.send_gains = patch.send_gains;
    }

    pub fn drum_kit(name: impl Into<String>, kit: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source: InstrumentSource::DrumKit {
                kit: kit.into(),
                base_note: DEFAULT_DRUM_BASE_NOTE,
            },
            ..Self::default()
        }
    }

    pub fn patch(&self) -> Option<&str> {
        match &self.source {
            InstrumentSource::Synth { patch } => Some(patch),
            InstrumentSource::DrumKit { .. } => None,
        }
    }

    /// The id of the insert in a slot.
    pub fn insert_id(&self, slot: usize) -> u8 {
        self.insert_ids.get(slot).copied().unwrap_or(slot as u8)
    }

    /// The slot of the insert with this id, or none when the instrument has no such insert.
    pub fn insert_slot(&self, id: u8) -> Option<usize> {
        (0..self.inserts.len()).find(|&slot| self.insert_id(slot) == id)
    }

    /// Swaps two inserts, each keeping its id.
    pub fn move_insert(&mut self, from: usize, to: usize) {
        let mut ids = self.every_insert_id();
        self.inserts.swap(from, to);
        ids.swap(from, to);
        self.keep_insert_ids(ids);
    }

    /// Removes an insert; the others keep their ids.
    pub(crate) fn take_insert(&mut self, slot: usize) -> InsertEffect {
        let mut ids = self.every_insert_id();
        ids.remove(slot);
        let removed = self.inserts.remove(slot);
        self.keep_insert_ids(ids);
        removed
    }

    pub(crate) fn push_insert(&mut self, effect: InsertEffect, id: u8) {
        let mut ids = self.every_insert_id();
        ids.push(id);
        self.inserts.push(effect);
        self.keep_insert_ids(ids);
    }

    fn every_insert_id(&self) -> Vec<u8> {
        (0..self.inserts.len())
            .map(|slot| self.insert_id(slot))
            .collect()
    }

    fn keep_insert_ids(&mut self, ids: Vec<u8>) {
        let each_is_its_slot = ids
            .iter()
            .enumerate()
            .all(|(slot, &id)| usize::from(id) == slot);
        self.insert_ids = if each_is_its_slot { Vec::new() } else { ids };
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        if self.name.trim().is_empty() {
            return Err(invalid("instrument name cannot be empty"));
        }
        match &self.source {
            InstrumentSource::Synth { patch } if patch.trim().is_empty() => {
                return Err(invalid("instrument patch cannot be empty"));
            }
            InstrumentSource::DrumKit { kit, .. } if kit.trim().is_empty() => {
                return Err(invalid("drum-kit path cannot be empty"));
            }
            InstrumentSource::DrumKit { base_note, .. }
                if *base_note > 127 - DRUM_PAD_COUNT + 1 =>
            {
                return Err(invalid("drum base note leaves fewer than 16 MIDI pads"));
            }
            _ => {}
        }
        if self.midi_program.is_some_and(|program| program > 127) {
            return Err(invalid("instrument midi_program must be between 0 and 127"));
        }
        if !self.gain.is_finite() || !(0.0..=1.0).contains(&self.gain) {
            return Err(invalid("instrument gain must be between 0 and 1"));
        }
        if !self.pan.is_finite() || !(-1.0..=1.0).contains(&self.pan) {
            return Err(invalid("instrument pan must be between -1 and 1"));
        }
        if !self.pitch_bend_range_semitones.is_finite()
            || self.pitch_bend_range_semitones <= 0.0
            || self.pitch_bend_range_semitones > 24.0
        {
            return Err(invalid(
                "pitch bend range must be between 0 and 24 semitones",
            ));
        }
        if self.inserts.len() > INSERT_LIMIT {
            return Err(invalid("an instrument supports at most four inserts"));
        }
        let repeats_an_id = (1..self.insert_ids.len())
            .any(|slot| self.insert_ids[..slot].contains(&self.insert_ids[slot]));
        if repeats_an_id
            || (!self.insert_ids.is_empty() && self.insert_ids.len() != self.inserts.len())
        {
            return Err(invalid("instrument insert_ids must name each insert once"));
        }
        for effect in &self.inserts {
            effect
                .validate()
                .map_err(|error| invalid(&error.to_string()))?;
        }
        if self
            .send_gains
            .iter()
            .any(|gain| !gain.is_finite() || !(0.0..=1.0).contains(gain))
        {
            return Err(invalid("instrument send gains must be between 0 and 1"));
        }
        Ok(())
    }
}

const fn default_drum_base_note() -> u8 {
    DEFAULT_DRUM_BASE_NOTE
}
