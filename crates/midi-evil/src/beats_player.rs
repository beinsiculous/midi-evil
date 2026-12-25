use std::{
    num::NonZero,
    sync::{
        Arc, OnceLock,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    time::Duration,
};

use evil_beats::{BUS_COUNT, DrumBus, DrumKit, DrumMachine, PadInput, PreparedPad};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use web_time::Instant;

use crate::live_output::{LivePads, LiveState, PadStrike, RepeatHit};

enum Command {
    Pad(usize, Option<PreparedPad>),
    Buses([DrumBus; BUS_COUNT]),
    Input(PadInput),
    Gain(f32),
    Stop,
}

#[derive(Clone, Copy)]
struct AudioRepeat {
    slot: usize,
    frame: u64,
    velocity: u8,
}

/// What a player's sound goes to.
enum Output {
    Device {
        _stream: MixerDeviceSink,
        _player: Player,
    },
    /// No device: a test pulls the sound itself.
    #[cfg(test)]
    Pulled(Box<BeatsSource>),
}

#[cfg(not(test))]
const OPEN_OUTPUT: fn(BeatsSource) -> Result<Output, String> = open_device;
#[cfg(test)]
const OPEN_OUTPUT: fn(BeatsSource) -> Result<Output, String> = |source| {
    std::thread::sleep(tests::OPENING_TAKES.get());
    Ok(Output::Pulled(Box::new(source)))
};

#[cfg_attr(
    test,
    expect(dead_code, reason = "no test opens the machine's audio device")
)]
fn open_device(source: BeatsSource) -> Result<Output, String> {
    let mut stream = DeviceSinkBuilder::open_default_sink().map_err(|e| e.to_string())?;
    stream.log_on_drop(false);
    let player = Player::connect_new(stream.mixer());
    player.append(source);
    Ok(Output::Device {
        _stream: stream,
        _player: player,
    })
}

pub struct BeatsPlayer {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "held for as long as the pads are to sound")
    )]
    output: Output,
    sender: Sender<Command>,
    repeat_receiver: Receiver<AudioRepeat>,
    /// When the first frame was asked for, which opening a device may keep waiting.
    began_at: Arc<OnceLock<Instant>>,
    input: Option<PadInput>,
    /// The bank as it was last given.
    kit: DrumKit,
}

impl BeatsPlayer {
    pub fn new(kit: &DrumKit) -> Result<Self, String> {
        kit.validate().map_err(|e| e.to_string())?;
        let mut machine = DrumMachine::default();
        for (slot, pad) in kit.pads.iter().enumerate() {
            let prepared = pad
                .as_ref()
                .map(PreparedPad::new)
                .transpose()
                .map_err(|e| e.to_string())?;
            machine.set_pad(slot, prepared);
        }
        machine.set_gain(kit.gain);
        machine.set_buses(kit.buses);
        let (sender, receiver) = mpsc::channel();
        let (repeat_sender, repeat_receiver) = mpsc::channel();
        let began_at = Arc::<OnceLock<Instant>>::default();
        let output = OPEN_OUTPUT(BeatsSource {
            machine,
            receiver,
            repeat_sender,
            began_at: began_at.clone(),
            right: None,
            frame: 0,
        })?;
        Ok(Self {
            output,
            sender,
            repeat_receiver,
            began_at,
            input: None,
            kit: kit.clone(),
        })
    }

    fn send(&self, command: Command) -> Result<(), String> {
        self.sender.send(command).map_err(|error| error.to_string())
    }
}

impl LivePads for BeatsPlayer {
    /// The device was opened as the player was made.
    fn state(&self) -> LiveState {
        LiveState::Ready
    }

    fn update(&mut self, kit: &DrumKit) -> Result<(), String> {
        if *kit == self.kit {
            return Ok(());
        }
        let before = std::mem::replace(&mut self.kit, kit.clone());
        let mut sent = Ok(());
        if kit.gain != before.gain {
            sent = sent.and(self.send(Command::Gain(kit.gain)));
        }
        if kit.buses != before.buses {
            sent = sent.and(self.send(Command::Buses(kit.buses)));
        }
        for (slot, pad) in kit.pads.iter().enumerate() {
            if *pad != before.pads[slot] {
                let prepared = pad.as_ref().map(PreparedPad::new).transpose();
                sent = sent.and(
                    prepared
                        .map_err(|error| error.to_string())
                        .and_then(|pad| self.send(Command::Pad(slot, pad))),
                );
            }
        }
        sent
    }

    fn play(&mut self, strikes: &[PadStrike], then: PadInput) {
        let strikes = strikes.iter().map(|strike| (strike.slot, strike.velocity));
        for input in then.after(self.input, strikes) {
            let _ = self.sender.send(Command::Input(input));
            self.input = Some(input);
        }
    }

    fn repeated_hits(&mut self) -> Vec<RepeatHit> {
        let Some(&began_at) = self.began_at.get() else {
            return Vec::new();
        };
        self.repeat_receiver
            .try_iter()
            .map(|event| RepeatHit {
                slot: event.slot as u8,
                velocity: event.velocity,
                at: began_at
                    + Duration::from_secs_f64(
                        event.frame as f64 / f64::from(DrumMachine::SAMPLE_RATE),
                    ),
            })
            .collect()
    }

    fn silence(&mut self) {
        let _ = self.sender.send(Command::Stop);
        self.input = None;
    }

    #[cfg(test)]
    fn pull(&mut self, frames: usize) -> Vec<f32> {
        let Output::Pulled(source) = &mut self.output else {
            unreachable!("a test's player opens no device");
        };
        (0..frames)
            .map(|_| {
                let sides = [source.next(), source.next()];
                sides
                    .into_iter()
                    .flatten()
                    .map(f32::abs)
                    .fold(0.0, f32::max)
            })
            .collect()
    }
}

struct BeatsSource {
    machine: DrumMachine,
    receiver: Receiver<Command>,
    repeat_sender: Sender<AudioRepeat>,
    began_at: Arc<OnceLock<Instant>>,
    right: Option<f32>,
    frame: u64,
}

impl Iterator for BeatsSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        if self.frame == 0 {
            self.began_at.get_or_init(Instant::now);
        }
        if self.frame.is_multiple_of(64) {
            for _ in 0..256 {
                match self.receiver.try_recv() {
                    Ok(Command::Pad(slot, pad)) => self.machine.set_pad(slot, pad),
                    Ok(Command::Buses(buses)) => self.machine.set_buses(buses),
                    Ok(Command::Input(PadInput {
                        held,
                        velocity,
                        repeat,
                        tempo,
                    })) => {
                        let _ = self.machine.set_input(held, velocity, repeat, tempo);
                    }
                    Ok(Command::Gain(gain)) => self.machine.set_gain(gain),
                    Ok(Command::Stop) => self.machine.stop(),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return None,
                }
            }
        }
        let ([left, right], repeated) = self.machine.next_frame_with_repeats();
        for slot in 0..evil_beats::PAD_COUNT {
            if repeated & (1 << slot) != 0 {
                let _ = self.repeat_sender.send(AudioRepeat {
                    slot,
                    frame: self.frame,
                    velocity: self.machine.input_velocity(),
                });
            }
        }
        self.frame = self.frame.wrapping_add(1);
        self.right = Some(right);
        Some(left)
    }
}

impl Source for BeatsSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> NonZero<u16> {
        NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> NonZero<u32> {
        NonZero::new(DrumMachine::SAMPLE_RATE).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        /// How long the output a test is given takes to open, as a device may.
        pub(super) static OPENING_TAKES: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    #[test]
    fn a_repeat_is_timed_from_the_first_sound_and_not_from_when_the_device_was_asked_for() {
        const SIXTEENTH: Duration = Duration::from_millis(125);
        OPENING_TAKES.set(Duration::from_millis(60));
        let mut player = BeatsPlayer::new(&crate::beats::tests::clicks()).unwrap();
        let opened_at = Instant::now();
        let strike = PadStrike {
            slot: 0,
            velocity: 100,
        };
        let playing = PadInput {
            held: 1,
            velocity: 100,
            repeat: Some(16),
            tempo: 120.0,
        };
        player.play(&[strike], playing);
        player.pull(6_001);
        let hits = player.repeated_hits();
        assert_eq!(hits.len(), 1);
        let early = (opened_at + SIXTEENTH).saturating_duration_since(hits[0].at);
        assert_eq!(early, Duration::ZERO);
    }
}
