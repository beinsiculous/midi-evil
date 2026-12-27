//! Streaming bridge: UI commands are consumed at audio-block boundaries.
use std::num::NonZero;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

use evil_beats::DrumKit;
use evil_synth::{LiveControls, LiveSynth, PERFORMANCE_SOURCE_COUNT, Patch};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};

use crate::beats_player::BeatsPlayer;
use crate::live_output::{LiveInstrument, LiveOutput, LivePads, LiveState};
use crate::note_sources::NoteEvent;

enum Command {
    Note(NoteEvent),
    Sustain(bool),
    PerformanceValues([f32; PERFORMANCE_SOURCE_COUNT]),
    Controls(LiveControls),
    Patch(Box<Patch>),
}

/// Plays through the default audio device.
pub struct DeviceLiveOutput;

impl LiveOutput for DeviceLiveOutput {
    fn start(
        &mut self,
        patch: &Patch,
        controls: &LiveControls,
    ) -> Result<Box<dyn LiveInstrument>, String> {
        Ok(Box::new(LivePlayer::new(patch.clone(), controls.clone())?))
    }

    fn start_pads(&mut self, kit: &DrumKit) -> Result<Box<dyn LivePads>, String> {
        Ok(Box::new(BeatsPlayer::new(kit)?))
    }
}

struct LivePlayer {
    _stream: MixerDeviceSink,
    _player: Player,
    sender: Sender<Command>,
    performance_values: [f32; PERFORMANCE_SOURCE_COUNT],
    controls: LiveControls,
    sustain: bool,
    patch: Patch,
}

impl LivePlayer {
    fn new(patch: Patch, controls: LiveControls) -> Result<Self, String> {
        let performance_values = controls
            .performance_values
            .unwrap_or_else(|| patch.effective_performance_values());
        patch.validate().map_err(|error| error.to_string())?;
        let mut synth = LiveSynth::new(patch.clone()).map_err(|error| error.to_string())?;
        synth
            .set_controls(controls.clone())
            .map_err(|error| error.to_string())?;
        let mut stream =
            DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        stream.log_on_drop(false);
        let player = Player::connect_new(stream.mixer());
        let (sender, receiver) = mpsc::channel();
        player.append(LiveSource {
            synth,
            receiver,
            right: None,
            frame: 0,
        });
        Ok(Self {
            _stream: stream,
            _player: player,
            sender,
            performance_values,
            controls,
            sustain: false,
            patch,
        })
    }
}

impl LiveInstrument for LivePlayer {
    /// The device was opened as the player was made.
    fn state(&self) -> LiveState {
        LiveState::Ready
    }

    fn sample_rate(&self) -> u32 {
        self.patch.sample_rate
    }

    fn update_performance_only(
        &mut self,
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String> {
        if values
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err("performance controller values must be between 0 and 1".to_owned());
        }
        if values != self.performance_values {
            let _ = self.sender.send(Command::PerformanceValues(values));
            self.performance_values = values;
            self.controls.performance_values = Some(values);
        }
        if controls != self.controls {
            let _ = self.sender.send(Command::Controls(controls.clone()));
            self.controls = controls;
        }
        if sustain != self.sustain {
            let _ = self.sender.send(Command::Sustain(sustain));
            self.sustain = sustain;
        }
        for event in events {
            let _ = self.sender.send(Command::Note(event));
        }
        Ok(())
    }

    fn update(
        &mut self,
        patch: &Patch,
        controls: LiveControls,
        sustain: bool,
        events: Vec<NoteEvent>,
    ) -> Result<(), String> {
        let values = patch.effective_performance_values();
        if patch != &self.patch {
            patch.validate().map_err(|error| error.to_string())?;
            let _ = self.sender.send(Command::Patch(Box::new(patch.clone())));
            self.patch.clone_from(patch);
            self.performance_values = values;
        } else if values != self.performance_values {
            let _ = self.sender.send(Command::PerformanceValues(values));
            self.performance_values = values;
        }
        if controls != self.controls {
            let _ = self.sender.send(Command::Controls(controls.clone()));
            self.controls = controls;
        }
        if sustain != self.sustain {
            let _ = self.sender.send(Command::Sustain(sustain));
            self.sustain = sustain;
        }
        for event in events {
            let _ = self.sender.send(Command::Note(event));
        }
        Ok(())
    }
}

struct LiveSource {
    synth: LiveSynth,
    receiver: Receiver<Command>,
    right: Option<f32>,
    frame: u64,
}

impl Iterator for LiveSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        if self.frame.is_multiple_of(64) {
            // Bound work per audio block even during rapid pointer updates.
            for _ in 0..256 {
                match self.receiver.try_recv() {
                    Ok(Command::Note(NoteEvent::On(pitch, velocity))) => {
                        let _ = self.synth.note_on(pitch, velocity);
                    }
                    Ok(Command::Note(NoteEvent::Off(pitch))) => self.synth.note_off(pitch),
                    Ok(Command::Note(NoteEvent::Panic)) => self.synth.all_notes_off(),
                    Ok(Command::Note(NoteEvent::ReleaseSustained(pitch))) => {
                        self.synth.release_sustained(pitch);
                    }
                    Ok(Command::Sustain(sustain)) => self.synth.set_sustain(sustain),
                    Ok(Command::PerformanceValues(values)) => {
                        let _ = self.synth.set_performance_values(values);
                    }
                    Ok(Command::Controls(controls)) => {
                        let _ = self.synth.set_controls(controls);
                    }
                    Ok(Command::Patch(patch)) => {
                        let _ = self.synth.set_patch(*patch);
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return None,
                }
            }
        }
        self.frame = self.frame.wrapping_add(1);
        let [left, right] = self.synth.next_frame();
        self.right = Some(right);
        Some(left)
    }
}

impl Source for LiveSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> NonZero<u16> {
        NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(self.synth.sample_rate()).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_accepts_note_release_and_stops_when_ui_disconnects() {
        let (sender, receiver) = mpsc::channel();
        let mut source = LiveSource {
            synth: LiveSynth::new(Patch::default()).unwrap(),
            receiver,
            right: None,
            frame: 0,
        };
        sender.send(Command::Note(NoteEvent::On(60, 100))).unwrap();
        assert!(source.by_ref().take(2000).any(|sample| sample.abs() > 0.01));
        sender.send(Command::Note(NoteEvent::Panic)).unwrap();
        for _ in 0..128 {
            source.next();
        }
        assert!(source.by_ref().take(1000).all(|sample| sample == 0.0));
        drop(sender);
        assert!(source.take(130).count() < 130);
    }

    #[test]
    fn performance_values_command_updates_active_source_without_patching() {
        let patch = Patch {
            sample_rate: 8_000,
            filter: Some(evil_synth::Filter {
                cutoff_hz: 400.0,
                ..evil_synth::Filter::default()
            }),
            ..Patch::default()
        };
        let (sender, receiver) = mpsc::channel();
        let mut source = LiveSource {
            synth: LiveSynth::new(patch.clone()).unwrap(),
            receiver,
            right: None,
            frame: 0,
        };
        let (_, ref_rx) = mpsc::channel();
        let mut reference = LiveSource {
            synth: LiveSynth::new(patch).unwrap(),
            receiver: ref_rx,
            right: None,
            frame: 0,
        };
        sender.send(Command::Note(NoteEvent::On(60, 100))).unwrap();
        reference.synth.note_on(60, 100).unwrap();
        for _ in 0..256 {
            source.next();
            reference.next();
        }
        sender
            .send(Command::PerformanceValues([0.95, 0.8, 0.5, 0.5, 0.5]))
            .unwrap();
        let active: Vec<f32> = source.by_ref().take(512).collect();
        let baseline: Vec<f32> = reference.by_ref().take(512).collect();
        assert_ne!(active, baseline);
    }

    #[test]
    fn letting_go_one_sustained_pitch_leaves_the_others_and_the_sustain() {
        let patch = Patch {
            sample_rate: 8_000,
            ..Patch::default()
        };
        let (sender, receiver) = mpsc::channel();
        let mut source = LiveSource {
            synth: LiveSynth::new(patch).unwrap(),
            receiver,
            right: None,
            frame: 0,
        };
        let mut voices_after = |commands: Vec<Command>| {
            for command in commands {
                sender.send(command).unwrap();
            }
            // Two seconds, past the end of the release.
            for _ in 0..32_000 {
                source.next();
            }
            source.synth.voice_count()
        };
        let note = |event| Command::Note(event);
        let struck_and_let_go = [60, 64]
            .into_iter()
            .flat_map(|pitch| [note(NoteEvent::On(pitch, 100)), note(NoteEvent::Off(pitch))]);
        assert_eq!(
            voices_after(
                std::iter::once(Command::Sustain(true))
                    .chain(struck_and_let_go)
                    .collect()
            ),
            2,
            "the sustain holds both"
        );
        assert_eq!(voices_after(vec![note(NoteEvent::ReleaseSustained(64))]), 1);
        assert_eq!(voices_after(vec![Command::Sustain(false)]), 0);
    }
}
