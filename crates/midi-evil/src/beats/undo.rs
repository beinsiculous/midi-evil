//! The one-step undo of the sample commands. Undoing an edit of a pad's sound gives back the
//! sound and its trim, and keeps whatever else was changed on the pad since; undoing Clear, or a
//! file loaded over a pad, gives the pad back whole. Either way every other pad keeps its changes.

use evil_beats::{DrumKit, DrumPad, KitPad};
use evil_synth::SampleData;

use crate::speech::pads::SampleEdit;

pub(super) struct SampleUndo {
    slot: usize,
    edit: SampleEdit,
    before: Before,
}

enum Before {
    Sound(SoundBefore),
    /// `None` where a file was loaded into an empty pad.
    Pad(Option<Box<KitPad>>),
}

pub(super) struct SoundBefore {
    samples: SampleData,
    right_samples: Option<SampleData>,
    playback_start_frame: usize,
    playback_end_frame: Option<usize>,
}

impl SoundBefore {
    pub fn capture(pad: &DrumPad) -> Self {
        Self {
            samples: pad.samples.clone(),
            right_samples: pad.right_samples.clone(),
            playback_start_frame: pad.playback_start_frame,
            playback_end_frame: pad.playback_end_frame,
        }
    }

    pub fn restore(self, pad: &mut DrumPad) {
        pad.samples = self.samples;
        pad.right_samples = self.right_samples;
        pad.playback_start_frame = self.playback_start_frame;
        pad.playback_end_frame = self.playback_end_frame;
    }
}

impl SampleUndo {
    pub fn of_the_sound(slot: usize, edit: SampleEdit, before: SoundBefore) -> Self {
        Self {
            slot,
            edit,
            before: Before::Sound(before),
        }
    }

    pub fn of_the_pad(slot: usize, edit: SampleEdit, before: Option<KitPad>) -> Self {
        Self {
            slot,
            edit,
            before: Before::Pad(before.map(Box::new)),
        }
    }

    pub fn slot(&self) -> usize {
        self.slot
    }

    pub fn edit(&self) -> SampleEdit {
        self.edit
    }

    pub fn restore(self, kit: &mut DrumKit) {
        let pad = &mut kit.pads[self.slot];
        match self.before {
            Before::Pad(before) => *pad = before.map(|before| *before),
            Before::Sound(before) => {
                if let Some(pad) = pad {
                    before.restore(&mut pad.voice);
                }
            }
        }
    }
}
