use std::collections::{BTreeMap, HashMap};

use crate::buffer::lengthen;
use crate::delay::{apply_delay_with_cancellation, tempo_bpm_at};
use crate::insert_automation::{
    apply_delay_automation_with_cancellation, apply_waveshaper_automation_with_cancellation,
    has_delay_automation, has_waveshaper_automation,
};
use crate::polyphony;
use crate::voice::{VoiceControls, VoiceState, glide_offset_semitones};
use crate::waveshaper::apply_waveshaper_with_cancellation;
use crate::{
    Error, Lfo, LfoDestination, LfoPhaseSync, LfoWaveform, Patch, RenderCancellation, StereoSound,
    VoiceMode, Waveform,
};

const MAX_PERFORMANCE_SECONDS: f64 = 3_600.0;

pub struct RenderedSound {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthNote {
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthPitchBend {
    pub time_seconds: f64,
    pub value: i16,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthAftertouch {
    pub time_seconds: f64,
    pub note: Option<u8>,
    pub value: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct SynthController {
    pub time_seconds: f64,
    pub controller: u8,
    pub value: u8,
}

impl SynthController {
    pub(crate) fn validate_after(&self, previous_time: f64) -> Result<(), Error> {
        if !self.time_seconds.is_finite()
            || self.time_seconds < previous_time
            || self.controller > 127
            || self.value > 127
        {
            return Err(Error::InvalidAutomation(
                "controllers need ordered times and 7-bit numbers/values".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SynthTempoChange {
    pub time_seconds: f64,
    pub bpm: f32,
}

#[derive(Clone, Copy)]
struct VoiceAutomation<'a> {
    note_start_seconds: f64,
    note_pitch: u8,
    lfo_seed: u32,
    glide_from_pitch: Option<u8>,
    pitch_bends: &'a [SynthPitchBend],
    aftertouch: &'a [SynthAftertouch],
    controllers: &'a VoiceControllers<'a>,
    tempo_changes: &'a [SynthTempoChange],
}

pub fn render(patch: &Patch) -> Result<RenderedSound, Error> {
    patch.validate()?;
    let patch = patch.with_applied_performance();
    let patch = patch.as_ref();
    let controllers: &[SynthController] = &[];
    let mut samples = vec![0.0; voice_frame_count(patch)];
    render_voice_into(
        patch,
        0,
        &mut samples,
        VoiceAutomation {
            note_start_seconds: 0.0,
            note_pitch: 69,
            lfo_seed: patch.seed,
            glide_from_pitch: None,
            pitch_bends: &[],
            aftertouch: &[],
            controllers: &VoiceControllers::default(),
            tempo_changes: &[],
        },
    );
    apply_waveshaper_insert(patch, &mut samples, controllers);
    apply_delay_insert(patch, &mut samples, controllers, &[]);
    soft_limit(&mut samples, &RenderCancellation::default())?;
    if patch.uses_output_dc_block() {
        block_dc(
            &mut samples,
            patch.sample_rate,
            &RenderCancellation::default(),
        )?;
    }
    Ok(RenderedSound {
        samples,
        sample_rate: patch.sample_rate,
    })
}

/// Render overlapping notes as independent synth voices and mix them.
/// Oscillator frequencies are designed around A4 (MIDI note 69) when
/// `pitch_tracking` is enabled.
pub fn render_notes(patch: &Patch, notes: &[SynthNote]) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, &[], &[], &[], &[], true)
}

pub fn render_notes_with_tempo(
    patch: &Patch,
    notes: &[SynthNote],
    tempo_changes: &[SynthTempoChange],
) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, &[], &[], &[], tempo_changes, true)
}

/// Render notes without insert effects so a stereo mixer can apply them per track.
pub fn render_notes_dry(patch: &Patch, notes: &[SynthNote]) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, &[], &[], &[], &[], false)
}

pub fn render_notes_with_pitch_bend(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, pitch_bends, &[], &[], &[], true)
}

pub fn render_notes_dry_with_pitch_bend(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, pitch_bends, &[], &[], &[], false)
}

pub fn render_notes_with_automation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, pitch_bends, aftertouch, &[], &[], true)
}

pub fn render_notes_dry_with_automation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
) -> Result<RenderedSound, Error> {
    render_notes_inner(patch, notes, pitch_bends, aftertouch, &[], &[], false)
}

pub fn render_notes_with_full_automation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
) -> Result<RenderedSound, Error> {
    render_notes_inner(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        &[],
        true,
    )
}

pub fn render_notes_dry_with_full_automation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
) -> Result<RenderedSound, Error> {
    render_notes_inner(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        &[],
        false,
    )
}

pub fn render_notes_dry_with_tempo_and_full_automation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
) -> Result<RenderedSound, Error> {
    render_notes_inner(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        false,
    )
}

/// Render overlapping notes as independent stereo synth voices without insert effects.
pub fn render_notes_dry_with_tempo_and_full_automation_and_cancellation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<RenderedSound, Error> {
    render_notes_inner_with_cancellation(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        RenderOptions {
            apply_insert_effects: false,
            cancellation,
        },
    )
}

pub fn render_notes_stereo_dry(patch: &Patch, notes: &[SynthNote]) -> Result<StereoSound, Error> {
    render_notes_stereo_dry_with_tempo_and_full_automation(patch, notes, &[], &[], &[], &[])
}

/// Render overlapping stereo notes with tempo and controller automation, without insert effects.
pub fn render_notes_stereo_dry_with_tempo_and_full_automation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
) -> Result<StereoSound, Error> {
    let RenderBuffers::Stereo {
        mut left,
        mut right,
    } = render_notes_channels::<true>(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
    )?
    else {
        unreachable!("stereo render returns stereo buffers");
    };
    soft_limit(&mut left, &RenderCancellation::default())?;
    soft_limit(&mut right, &RenderCancellation::default())?;
    Ok(StereoSound {
        left,
        right,
        sample_rate: patch.sample_rate,
    })
}

pub fn render_notes_stereo_dry_with_tempo_and_full_automation_and_cancellation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<StereoSound, Error> {
    let RenderBuffers::Stereo {
        mut left,
        mut right,
    } = render_notes_channels_with_cancellation::<true>(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        cancellation,
    )?
    else {
        unreachable!("stereo render returns stereo buffers");
    };
    soft_limit(&mut left, cancellation)?;
    soft_limit(&mut right, cancellation)?;
    cancellation.check()?;
    Ok(StereoSound {
        left,
        right,
        sample_rate: patch.sample_rate,
    })
}

enum RenderBuffers {
    Mono(Vec<f32>),
    Stereo { left: Vec<f32>, right: Vec<f32> },
}

impl RenderBuffers {
    fn new(stereo: bool) -> Self {
        if stereo {
            Self::Stereo {
                left: Vec::new(),
                right: Vec::new(),
            }
        } else {
            Self::Mono(Vec::new())
        }
    }

    fn with_len(stereo: bool, len: usize) -> Self {
        if stereo {
            Self::Stereo {
                left: vec![0.0; len],
                right: vec![0.0; len],
            }
        } else {
            Self::Mono(vec![0.0; len])
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Mono(samples) => samples.len(),
            Self::Stereo { left, .. } => left.len(),
        }
    }

    fn resize(&mut self, len: usize) {
        match self {
            Self::Mono(samples) => lengthen(samples, len),
            Self::Stereo { left, right } => {
                lengthen(left, len);
                lengthen(right, len);
            }
        }
    }

    /// Room for `len` frames at once, so growing to them note by note copies nothing.
    fn reserve(&mut self, len: usize) {
        match self {
            Self::Mono(samples) => samples.reserve_exact(len),
            Self::Stereo { left, right } => {
                left.reserve_exact(len);
                right.reserve_exact(len);
            }
        }
    }

    fn add_slice(&mut self, start_frame: usize, count: usize, slice: &Self) {
        match (self, slice) {
            (Self::Mono(dst), Self::Mono(src)) => {
                for (offset, sample) in src.iter().take(count).enumerate() {
                    dst[start_frame + offset] += sample;
                }
            }
            (
                Self::Stereo { left, right },
                Self::Stereo {
                    left: src_left,
                    right: src_right,
                },
            ) => {
                for offset in 0..count.min(src_left.len()) {
                    left[start_frame + offset] += src_left[offset];
                    right[start_frame + offset] += src_right[offset];
                }
            }
            _ => unreachable!("mismatched mono/stereo render buffers"),
        }
    }

    /// The bytes the buffers hold.
    fn bytes(&self) -> usize {
        let channels = match self {
            Self::Mono(_) => 1,
            Self::Stereo { .. } => 2,
        };
        self.len()
            .saturating_mul(channels)
            .saturating_mul(std::mem::size_of::<f32>())
    }
}

/// The most bytes of rendered voices one track's render keeps to mix again where a note repeats.
/// A voice whose buffer would pass it is mixed and let go, and rendered again each time its note
/// repeats; one track renders at a time, so a render keeps no more than this at once. At half of
/// it, songs of long notes repeated over 16 to 64 keys rendered five to nine times slower than
/// with no bound; at it, within three hundredths.
pub const KEPT_VOICES_LIMIT_BYTES: usize = 128 * 1_048_576;

/// The browser gate's negative control: every voice a render meets kept, whatever its bytes.
#[cfg(feature = "gate")]
static KEPT_VOICES_UNBOUNDED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Has the renders that follow keep every voice they meet whatever its bytes, or, given `false`,
/// keep within `KEPT_VOICES_LIMIT_BYTES` again: the browser gate's negative control for the
/// budget, compiled into the gate's bundle alone.
#[cfg(feature = "gate")]
pub fn keep_voices_unbounded_for_the_gate(unbounded: bool) {
    KEPT_VOICES_UNBOUNDED.store(unbounded, std::sync::atomic::Ordering::Relaxed);
}

/// The most bytes of rendered voices a track's render keeps: the budget, unless the gate's
/// negative control has lifted it.
fn kept_voices_limit_bytes() -> usize {
    #[cfg(feature = "gate")]
    if KEPT_VOICES_UNBOUNDED.load(std::sync::atomic::Ordering::Relaxed) {
        return usize::MAX;
    }
    KEPT_VOICES_LIMIT_BYTES
}

/// The most voices a track's render looks up: past it, every note renders its own voice.
pub const KEPT_VOICES_LIMIT: usize = 128;

/// What a voice is kept by: its pitch, its frames rendered and gated, its length and velocity.
type VoiceKey = (u8, u32, u32, u32, u8);

/// A voice a render has met: the note whose voice it was first rendered as, and its buffers while
/// the budget held them.
struct KeptVoice {
    first_index: usize,
    buffers: Option<RenderBuffers>,
}

/// The voices one track's render has met, and the bytes of those it keeps.
struct KeptVoices {
    voices: HashMap<VoiceKey, KeptVoice>,
    kept_bytes: usize,
    limit_bytes: usize,
}

impl KeptVoices {
    fn within(limit_bytes: usize) -> Self {
        Self {
            voices: HashMap::new(),
            kept_bytes: 0,
            limit_bytes,
        }
    }

    /// Whether a note's voice is looked up at all: only while fewer voices than the limit have
    /// been met, kept or not.
    fn looks_up(&self) -> bool {
        self.voices.len() < KEPT_VOICES_LIMIT
    }

    /// Records the voice first rendered for note `index`, keeping its buffers if they fit.
    fn keep(&mut self, key: VoiceKey, index: usize, rendered: RenderBuffers) {
        let bytes = rendered.bytes();
        let fits = self
            .kept_bytes
            .checked_add(bytes)
            .is_some_and(|total| total <= self.limit_bytes);
        if fits {
            self.kept_bytes += bytes;
        }
        self.voices.insert(
            key,
            KeptVoice {
                first_index: index,
                buffers: fits.then_some(rendered),
            },
        );
    }
}

/// One voice rendered from its own start, as a kept voice is: no automation, its LFOs from the
/// note's own start.
fn render_voice_alone<const STEREO: bool>(
    voice: &Patch,
    pitch: u8,
    lfo_seed: u32,
    gate_seconds: f32,
    frame_count: usize,
    cancellation: &RenderCancellation,
) -> Result<RenderBuffers, Error> {
    let mut rendered = RenderBuffers::with_len(STEREO, frame_count);
    render_voice_into_with_timing::<STEREO>(
        voice,
        0,
        &mut rendered,
        VoiceAutomation {
            note_start_seconds: 0.0,
            note_pitch: pitch,
            lfo_seed,
            glide_from_pitch: None,
            pitch_bends: &[],
            aftertouch: &[],
            controllers: &VoiceControllers::default(),
            tempo_changes: &[],
        },
        gate_seconds,
        frame_count,
        cancellation,
    )?;
    Ok(rendered)
}

#[derive(Clone, Copy)]
struct VoiceRenderTiming {
    gate_frame_count: usize,
    release_frame_count: usize,
    audible_end_frame: usize,
}

fn render_notes_inner(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    apply_insert_effects: bool,
) -> Result<RenderedSound, Error> {
    render_notes_inner_with_cancellation(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        RenderOptions {
            apply_insert_effects,
            cancellation: &RenderCancellation::default(),
        },
    )
}

struct RenderOptions<'a> {
    apply_insert_effects: bool,
    cancellation: &'a RenderCancellation,
}

fn render_notes_inner_with_cancellation(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    options: RenderOptions<'_>,
) -> Result<RenderedSound, Error> {
    patch.validate()?;
    let patch = patch.with_applied_performance();
    let patch = patch.as_ref();
    let RenderBuffers::Mono(mut samples) = render_notes_channels_with_cancellation::<false>(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        options.cancellation,
    )?
    else {
        unreachable!("mono render returns mono buffers");
    };
    if options.apply_insert_effects {
        apply_waveshaper_insert_with_cancellation(
            patch,
            &mut samples,
            controllers,
            options.cancellation,
        )?;
        apply_delay_insert_with_cancellation(
            patch,
            &mut samples,
            controllers,
            tempo_changes,
            options.cancellation,
        )?;
    }
    soft_limit(&mut samples, options.cancellation)?;
    if options.apply_insert_effects && patch.uses_output_dc_block() {
        block_dc(&mut samples, patch.sample_rate, options.cancellation)?;
    }
    options.cancellation.check()?;
    Ok(RenderedSound {
        samples,
        sample_rate: patch.sample_rate,
    })
}

fn render_notes_channels<const STEREO: bool>(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
) -> Result<RenderBuffers, Error> {
    render_notes_channels_with_cancellation::<STEREO>(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        &RenderCancellation::default(),
    )
}

fn render_notes_channels_with_cancellation<const STEREO: bool>(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<RenderBuffers, Error> {
    render_notes_channels_keeping_within::<STEREO>(
        patch,
        notes,
        pitch_bends,
        aftertouch,
        controllers,
        tempo_changes,
        cancellation,
        kept_voices_limit_bytes(),
    )
}

/// As `render_notes_channels_with_cancellation`, keeping no more than `kept_limit_bytes` of
/// rendered voices.
#[allow(clippy::too_many_arguments)]
fn render_notes_channels_keeping_within<const STEREO: bool>(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
    kept_limit_bytes: usize,
) -> Result<RenderBuffers, Error> {
    cancellation.check()?;
    patch.validate()?;
    let patch = patch.with_applied_performance();
    let patch = patch.as_ref();
    validate_pitch_bends(pitch_bends)?;
    validate_aftertouch(aftertouch)?;
    let voice_controllers = validate_controllers(controllers)?;
    validate_tempo_changes(tempo_changes)?;
    if patch.voice_mode != VoiceMode::Poly {
        for (index, note) in notes.iter().enumerate() {
            validate_note(note, index)?;
        }
        return render_single_voice::<STEREO>(
            patch,
            notes,
            pitch_bends,
            aftertouch,
            &voice_controllers,
            tempo_changes,
            cancellation,
        );
    }
    let sample_rate = patch.sample_rate;
    if patch.polyphony.is_some() {
        for (index, note) in notes.iter().enumerate() {
            validate_note(note, index)?;
        }
    }
    let allocations = patch.polyphony.map(|limit| {
        polyphony::allocate(notes, sample_rate, patch.envelope.release_seconds, limit)
    });
    let cacheable = patch.glide_seconds == 0.0
        && pitch_bends.is_empty()
        && aftertouch.is_empty()
        && controllers.is_empty()
        && (tempo_changes.is_empty() || patch.lfos().all(|lfo| lfo.beats_per_cycle.is_none()))
        && patch.lfos().all(|lfo| lfo.phase_sync == LfoPhaseSync::Key)
        && patch
            .oscillators
            .iter()
            .all(|oscillator| !matches!(oscillator.waveform, Waveform::Noise));
    let mut kept = KeptVoices::within(kept_limit_bytes);
    let mut buffers = RenderBuffers::new(STEREO);
    // To the last note's release, up to the first note the loop refuses. A voice counts its own
    // frames from a shorter float, so one may still pass this by a few and lengthen the buffers.
    let last_end_seconds = notes
        .iter()
        .enumerate()
        .map_while(|(index, note)| validate_note(note, index).ok().map(|()| note))
        .map(|note| note.start_seconds + note.duration_seconds)
        .fold(0.0, f64::max);
    if !notes.is_empty() {
        let seconds = last_end_seconds + f64::from(patch.envelope.release_seconds);
        buffers.reserve((seconds * f64::from(sample_rate)).round() as usize + 1);
    }
    for (index, note) in notes.iter().enumerate() {
        cancellation.check()?;
        validate_note(note, index)?;

        let voice = voice_patch(patch, note, index)?;
        let end_seconds = note.start_seconds + note.duration_seconds;
        let required_frames = ((end_seconds + f64::from(patch.envelope.release_seconds))
            * f64::from(sample_rate))
        .round() as usize;
        if buffers.len() < required_frames {
            buffers.resize(required_frames);
        }
        let start_frame = (note.start_seconds * f64::from(sample_rate)).round() as usize;
        let timing = allocations.as_ref().map(|allocations| {
            let allocation = allocations[index];
            VoiceRenderTiming {
                gate_frame_count: allocation.gate_frame.saturating_sub(start_frame),
                release_frame_count: allocation.release_end_frame.saturating_sub(start_frame),
                audible_end_frame: allocation.audible_end_frame,
            }
        });
        if timing.is_some_and(|timing| timing.audible_end_frame <= start_frame) {
            continue;
        }
        let render_frame_count = timing.map_or_else(
            || voice_frame_count(&voice),
            |timing| timing.release_frame_count,
        );
        let end_frame = start_frame + render_frame_count;
        let gate_seconds = timing.map_or(voice.duration_seconds, |timing| {
            timing.gate_frame_count as f32 / sample_rate as f32
        });
        let mix_frame_count = |rendered: &RenderBuffers| {
            timing.map_or(rendered.len(), |timing| {
                timing
                    .audible_end_frame
                    .saturating_sub(start_frame)
                    .min(rendered.len())
            })
        };
        if buffers.len() < end_frame {
            buffers.resize(end_frame);
        }
        if cacheable && kept.looks_up() {
            let key = (
                note.pitch,
                render_frame_count as u32,
                timing.map_or(0, |timing| timing.gate_frame_count) as u32,
                voice.duration_seconds.to_bits(),
                note.velocity,
            );
            let alone = |voice: &Patch| {
                render_voice_alone::<STEREO>(
                    voice,
                    note.pitch,
                    patch.seed,
                    gate_seconds,
                    render_frame_count,
                    cancellation,
                )
            };
            match kept.voices.get(&key) {
                Some(KeptVoice {
                    buffers: Some(rendered),
                    ..
                }) => buffers.add_slice(start_frame, mix_frame_count(rendered), rendered),
                Some(KeptVoice {
                    first_index,
                    buffers: None,
                }) => {
                    // Rendered again as the voice it would have been kept as, so a voice the
                    // budget passed sounds as a kept one does, sample for sample.
                    let rendered = alone(&voice_patch(patch, note, *first_index)?)?;
                    buffers.add_slice(start_frame, mix_frame_count(&rendered), &rendered);
                }
                None => {
                    let rendered = alone(&voice)?;
                    buffers.add_slice(start_frame, mix_frame_count(&rendered), &rendered);
                    kept.keep(key, index, rendered);
                }
            }
        } else if timing.is_some() {
            let mut rendered = RenderBuffers::with_len(STEREO, render_frame_count);
            render_voice_into_with_timing::<STEREO>(
                &voice,
                0,
                &mut rendered,
                VoiceAutomation {
                    note_start_seconds: note.start_seconds,
                    note_pitch: note.pitch,
                    lfo_seed: patch.seed,
                    glide_from_pitch: notes[..index]
                        .iter()
                        .rev()
                        .find(|previous| previous.start_seconds < note.start_seconds)
                        .map(|previous| previous.pitch),
                    pitch_bends,
                    aftertouch,
                    controllers: &voice_controllers,
                    tempo_changes,
                },
                gate_seconds,
                render_frame_count,
                cancellation,
            )?;
            buffers.add_slice(start_frame, mix_frame_count(&rendered), &rendered);
        } else {
            render_voice_into_channels::<STEREO>(
                &voice,
                start_frame,
                &mut buffers,
                VoiceAutomation {
                    note_start_seconds: note.start_seconds,
                    note_pitch: note.pitch,
                    lfo_seed: patch.seed,
                    glide_from_pitch: notes[..index]
                        .iter()
                        .rev()
                        .find(|previous| previous.start_seconds < note.start_seconds)
                        .map(|previous| previous.pitch),
                    pitch_bends,
                    aftertouch,
                    controllers: &voice_controllers,
                    tempo_changes,
                },
                cancellation,
            )?;
        }
    }
    cancellation.check()?;
    Ok(buffers)
}

fn voice_patch(patch: &Patch, note: &SynthNote, index: usize) -> Result<Patch, Error> {
    let sample_rate = patch.sample_rate;
    let mut voice = patch.clone();
    voice.duration_seconds = note.duration_seconds as f32;
    let velocity = f32::from(note.velocity) / 127.0;
    voice.gain *= if patch.velocity_exponent == 1.0 {
        velocity
    } else {
        velocity.powf(patch.velocity_exponent)
    };
    let pitch_gain =
        2.0_f32.powf((60.0 - f32::from(note.pitch)) / 12.0 * patch.pitch_gain_per_octave);
    voice.gain = (voice.gain * pitch_gain).min(1.0);
    voice.seed ^= (index as u32).wrapping_mul(0x9e37_79b9);
    let pitch_ratio = 2.0_f32.powf((f32::from(note.pitch) - 69.0) / 12.0);
    let filter_pitch_ratio = 2.0_f32.powf((f32::from(note.pitch) - 60.0) / 12.0);
    if patch.pitch_tracking {
        for oscillator in &mut voice.oscillators {
            if !matches!(oscillator.waveform, Waveform::Noise) {
                oscillator.start_frequency_hz *= pitch_ratio;
                oscillator.end_frequency_hz *= pitch_ratio;
            }
        }
    }
    if let Some(filter) = &mut voice.filter
        && filter.key_tracking
    {
        filter.cutoff_hz = (filter.cutoff_hz * filter_pitch_ratio.powf(filter.key_tracking_ratio))
            .min(sample_rate as f32 * 0.49);
    }
    if patch.velocity_filter_octaves != 0.0
        && let Some(filter) = &mut voice.filter
    {
        filter.cutoff_hz = (filter.cutoff_hz
            * (f32::from(note.velocity) / 127.0).powf(patch.velocity_filter_octaves))
        .min(sample_rate as f32 * 0.49);
    }
    if patch.accent_velocity_threshold > 0 && note.velocity >= patch.accent_velocity_threshold {
        voice.gain = (voice.gain * (1.0 + patch.accent_gain)).min(1.0);
        if let Some(filter) = &mut voice.filter {
            filter.cutoff_hz = (filter.cutoff_hz * 2.0_f32.powf(patch.accent_filter_octaves))
                .min(sample_rate as f32 * 0.49);
        }
    }
    voice.validate().map_err(|error| Error::InvalidNote {
        index,
        message: error.to_string(),
    })?;
    Ok(voice)
}

#[derive(Clone, Copy)]
enum SingleVoiceEvent {
    Start(usize),
    End(usize),
}

struct SingleVoice {
    pitch: u8,
    note_start_seconds: f64,
    glide_from_semitones: f32,
    /// The voice's frame at which its latest note began.
    glide_start_frame: u64,
    patch: Patch,
    state: VoiceState,
    modulation: ModulationState,
    frame: u64,
    gate: Option<f32>,
}

impl SingleVoice {
    fn new(
        patch: Patch,
        note: &SynthNote,
        glide_from_semitones: f32,
        tempo_changes: &[SynthTempoChange],
        lfo_seed: u32,
    ) -> Self {
        let modulation = ModulationState::at_with_seed(
            &patch,
            lfo_seed,
            note.start_seconds,
            beats_at(tempo_changes, note.start_seconds),
        );
        Self {
            pitch: note.pitch,
            note_start_seconds: note.start_seconds,
            glide_from_semitones,
            glide_start_frame: 0,
            state: VoiceState::new(&patch, note.pitch),
            modulation,
            patch,
            frame: 0,
            gate: None,
        }
    }

    fn time(&self) -> f32 {
        self.frame as f32 / self.patch.sample_rate as f32
    }

    fn glide_elapsed_seconds(&self) -> f32 {
        (self.frame - self.glide_start_frame) as f32 / self.patch.sample_rate as f32
    }

    /// The pitch being heard, which a glide not yet over has still to bring to `pitch`.
    fn sounding_pitch(&self) -> f32 {
        f32::from(self.pitch)
            + glide_offset_semitones(
                &self.patch,
                self.glide_from_semitones,
                self.glide_elapsed_seconds(),
            )
    }

    fn finished(&self) -> bool {
        self.gate
            .is_some_and(|gate| self.time() >= gate + self.patch.envelope.release_seconds)
    }
}

fn render_single_voice<const STEREO: bool>(
    patch: &Patch,
    notes: &[SynthNote],
    pitch_bends: &[SynthPitchBend],
    aftertouch: &[SynthAftertouch],
    controllers: &VoiceControllers<'_>,
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<RenderBuffers, Error> {
    let sample_rate = patch.sample_rate;
    let mut events = BTreeMap::<usize, Vec<SingleVoiceEvent>>::new();
    let mut frame_count = 0;
    for (index, note) in notes.iter().enumerate() {
        let start = (note.start_seconds * f64::from(sample_rate)).round() as usize;
        let end = ((note.start_seconds + note.duration_seconds) * f64::from(sample_rate)).round()
            as usize;
        events
            .entry(start)
            .or_default()
            .push(SingleVoiceEvent::Start(index));
        events
            .entry(end)
            .or_default()
            .push(SingleVoiceEvent::End(index));
        let required_frames = ((note.start_seconds
            + note.duration_seconds
            + f64::from(patch.envelope.release_seconds))
            * f64::from(sample_rate))
        .round() as usize;
        let voice_end = start
            + ((note.duration_seconds + f64::from(patch.envelope.release_seconds))
                * f64::from(sample_rate))
            .round() as usize;
        frame_count = frame_count.max(required_frames).max(voice_end);
    }
    let first_frame = events.keys().next().copied().unwrap_or(0);
    let mut buffers = RenderBuffers::with_len(STEREO, frame_count);
    let mut voice = None::<SingleVoice>;
    for frame in first_frame..frame_count {
        cancellation.check_frame(frame)?;
        if voice.as_ref().is_some_and(SingleVoice::finished) {
            voice = None;
        }
        if let Some(frame_events) = events.remove(&frame) {
            for start in [false, true] {
                for event in &frame_events {
                    let index = match (start, event) {
                        (true, SingleVoiceEvent::Start(index))
                        | (false, SingleVoiceEvent::End(index)) => *index,
                        _ => continue,
                    };
                    let note = &notes[index];
                    if !start {
                        if voice
                            .as_ref()
                            .is_some_and(|voice| voice.pitch == note.pitch)
                        {
                            let time = voice.as_ref().expect("voice checked above").time();
                            voice.as_mut().expect("voice checked above").gate = Some(time);
                        }
                        continue;
                    }
                    let glide_from_semitones = voice
                        .as_ref()
                        .map_or(0.0, |voice| voice.sounding_pitch() - f32::from(note.pitch));
                    let next_patch = voice_patch(patch, note, 0)?;
                    match patch.voice_mode {
                        VoiceMode::Mono => {
                            voice = Some(SingleVoice::new(
                                next_patch,
                                note,
                                glide_from_semitones,
                                tempo_changes,
                                patch.seed,
                            ));
                        }
                        VoiceMode::Legato => {
                            if let Some(current) = &mut voice {
                                current.pitch = note.pitch;
                                current.glide_from_semitones = glide_from_semitones;
                                current.glide_start_frame = current.frame;
                                current.patch = next_patch;
                                current.state.select_note(&current.patch, note.pitch);
                                current.gate = None;
                            } else {
                                voice = Some(SingleVoice::new(
                                    next_patch,
                                    note,
                                    glide_from_semitones,
                                    tempo_changes,
                                    patch.seed,
                                ));
                            }
                        }
                        VoiceMode::Poly => unreachable!("polyphonic rendering uses note voices"),
                    }
                }
            }
        }
        if let Some(current) = &mut voice {
            let time = current.time();
            let absolute_time = current.note_start_seconds + f64::from(time);
            let modulation = current.modulation.next(
                &current.patch,
                sample_rate,
                time,
                current.gate.unwrap_or(f32::INFINITY),
                modulation_depth(controllers, absolute_time),
                tempo_bpm_at(tempo_changes, absolute_time) / 60.0,
            );
            let controls = VoiceControls {
                modulation,
                bend_semitones: f32::from(pitch_bend_at(pitch_bends, absolute_time))
                    * current.patch.pitch_bend_range_semitones
                    / 8192.0,
                glide_from_semitones: current.glide_from_semitones,
                glide_elapsed_seconds: current.glide_elapsed_seconds(),
                pressure: aftertouch_gain(aftertouch, current.pitch, absolute_time),
                expression: expression_gain(controllers, absolute_time),
            };
            let gate = current.gate.unwrap_or(f32::INFINITY);
            match &mut buffers {
                RenderBuffers::Mono(samples) => {
                    samples[frame] = current.state.sample(&current.patch, time, gate, controls);
                }
                RenderBuffers::Stereo { left, right } => {
                    let [l, r] = current
                        .state
                        .sample_stereo(&current.patch, time, gate, controls);
                    left[frame] = l;
                    right[frame] = r;
                }
            }
            current.frame += 1;
        }
    }
    Ok(buffers)
}

fn validate_pitch_bends(pitch_bends: &[SynthPitchBend]) -> Result<(), Error> {
    let mut previous_time = 0.0;
    for bend in pitch_bends {
        if !bend.time_seconds.is_finite()
            || bend.time_seconds < previous_time
            || !(-8192..=8191).contains(&bend.value)
        {
            return Err(Error::InvalidAutomation(
                "events need ordered nonnegative times and signed 14-bit values".to_owned(),
            ));
        }
        previous_time = bend.time_seconds;
    }
    Ok(())
}

fn pitch_bend_at(pitch_bends: &[SynthPitchBend], time_seconds: f64) -> i16 {
    let index = pitch_bends.partition_point(|bend| bend.time_seconds <= time_seconds);
    index
        .checked_sub(1)
        .map_or(0, |index| pitch_bends[index].value)
}

fn validate_aftertouch(aftertouch: &[SynthAftertouch]) -> Result<(), Error> {
    let mut previous_time = 0.0;
    for pressure in aftertouch {
        if !pressure.time_seconds.is_finite()
            || pressure.time_seconds < previous_time
            || pressure.value > 127
            || pressure.note.is_some_and(|note| note > 127)
        {
            return Err(Error::InvalidAutomation(
                "aftertouch needs ordered times and 7-bit notes/values".to_owned(),
            ));
        }
        previous_time = pressure.time_seconds;
    }
    Ok(())
}

fn aftertouch_gain(aftertouch: &[SynthAftertouch], pitch: u8, time_seconds: f64) -> f32 {
    let index = aftertouch.partition_point(|pressure| pressure.time_seconds <= time_seconds);
    aftertouch[..index]
        .iter()
        .rev()
        .find(|pressure| pressure.note.is_none_or(|note| note == pitch))
        .map_or(1.0, |pressure| f32::from(pressure.value) / 127.0)
}

const MODULATION_WHEEL: u8 = 1;
const EXPRESSION: u8 = 11;

/// Whether an event contributes to the per-track index used by voice rendering.
pub fn controller_is_voice_automation(controller: u8) -> bool {
    matches!(controller, MODULATION_WHEEL | EXPRESSION)
}

#[derive(Default)]
struct VoiceControllers<'a> {
    events: &'a [SynthController],
    modulation: Vec<usize>,
    expression: Vec<usize>,
}

fn validate_controllers(events: &[SynthController]) -> Result<VoiceControllers<'_>, Error> {
    let mut previous_time = 0.0;
    let mut modulation_count = 0;
    let mut expression_count = 0;
    for event in events {
        event.validate_after(previous_time)?;
        previous_time = event.time_seconds;
        modulation_count += usize::from(event.controller == MODULATION_WHEEL);
        expression_count += usize::from(event.controller == EXPRESSION);
    }
    let mut controllers = VoiceControllers {
        events,
        ..VoiceControllers::default()
    };
    if modulation_count == 0 && expression_count == 0 {
        return Ok(controllers);
    }
    controllers
        .modulation
        .try_reserve_exact(modulation_count)
        .map_err(Error::ControllerIndexAllocation)?;
    controllers
        .expression
        .try_reserve_exact(expression_count)
        .map_err(Error::ControllerIndexAllocation)?;
    for (index, event) in events.iter().enumerate() {
        match event.controller {
            MODULATION_WHEEL => controllers.modulation.push(index),
            EXPRESSION => controllers.expression.push(index),
            _ => {}
        }
    }
    Ok(controllers)
}

fn validate_tempo_changes(tempo_changes: &[SynthTempoChange]) -> Result<(), Error> {
    let mut previous_time = 0.0;
    for event in tempo_changes {
        if !event.time_seconds.is_finite()
            || event.time_seconds < previous_time
            || !event.bpm.is_finite()
            || event.bpm <= 0.0
        {
            return Err(Error::InvalidAutomation(
                "tempo events need ordered nonnegative times and positive BPM".to_owned(),
            ));
        }
        previous_time = event.time_seconds;
    }
    Ok(())
}

fn beats_at(tempo_changes: &[SynthTempoChange], time_seconds: f64) -> f64 {
    let mut beats = 0.0;
    let mut previous_time = 0.0;
    let mut bpm = 120.0;
    for change in tempo_changes {
        if change.time_seconds > time_seconds {
            break;
        }
        beats += (change.time_seconds - previous_time) * f64::from(bpm) / 60.0;
        previous_time = change.time_seconds;
        bpm = change.bpm;
    }
    beats + (time_seconds - previous_time) * f64::from(bpm) / 60.0
}

fn modulation_depth(controllers: &VoiceControllers<'_>, time_seconds: f64) -> f32 {
    if controllers.modulation.is_empty() {
        1.0
    } else {
        controller_gain(
            controllers.events,
            &controllers.modulation,
            time_seconds,
            0.0,
        )
    }
}

fn expression_gain(controllers: &VoiceControllers<'_>, time_seconds: f64) -> f32 {
    controller_gain(
        controllers.events,
        &controllers.expression,
        time_seconds,
        1.0,
    )
}

fn controller_gain(
    events: &[SynthController],
    indices: &[usize],
    time_seconds: f64,
    default: f32,
) -> f32 {
    let after = indices.partition_point(|&index| events[index].time_seconds <= time_seconds);
    after.checked_sub(1).map_or(default, |index| {
        f32::from(events[indices[index]].value) / 127.0
    })
}

fn validate_note(note: &SynthNote, index: usize) -> Result<(), Error> {
    if !note.start_seconds.is_finite() || note.start_seconds < 0.0 {
        return Err(invalid_note(
            index,
            "start time must be finite and nonnegative",
        ));
    }
    if !note.duration_seconds.is_finite() || note.duration_seconds <= 0.0 {
        return Err(invalid_note(index, "duration must be finite and positive"));
    }
    if note.pitch > 127 || note.velocity == 0 || note.velocity > 127 {
        return Err(invalid_note(
            index,
            "pitch must be 0..=127 and velocity must be 1..=127",
        ));
    }
    if note.start_seconds + note.duration_seconds > MAX_PERFORMANCE_SECONDS {
        return Err(Error::PerformanceTooLong);
    }
    Ok(())
}

fn invalid_note(index: usize, message: &str) -> Error {
    Error::InvalidNote {
        index,
        message: message.to_owned(),
    }
}

fn voice_frame_count(patch: &Patch) -> usize {
    ((patch.duration_seconds + patch.envelope.release_seconds) * patch.sample_rate as f32).round()
        as usize
}

#[derive(Default)]
pub(crate) struct Modulation {
    pub(crate) pitch_cents: f32,
    pub(crate) pulse_width: f32,
    pub(crate) sync_ratio: f32,
    pub(crate) filter_cutoff_octaves: f32,
    pub(crate) filter_resonance: f32,
    pub(crate) oscillator_mix: f32,
    pub(crate) amplitude: f32,
}

pub(crate) struct ModulationState {
    lfo_phases: Vec<f32>,
    lfo_cycles: Vec<u64>,
    lfo_seeds: Vec<u32>,
}

impl ModulationState {
    #[cfg(test)]
    pub(crate) fn new(patch: &Patch) -> Self {
        Self::at(patch, 0.0, 0.0)
    }

    pub(crate) fn at(patch: &Patch, time_seconds: f64, beats: f64) -> Self {
        Self::at_with_seed(patch, patch.seed, time_seconds, beats)
    }

    fn at_with_seed(patch: &Patch, seed: u32, time_seconds: f64, beats: f64) -> Self {
        let mut state = Self {
            lfo_phases: vec![0.0; patch.lfo_count()],
            lfo_cycles: vec![0; patch.lfo_count()],
            lfo_seeds: patch
                .lfos()
                .map(|lfo| {
                    if lfo.phase_sync == LfoPhaseSync::Key {
                        patch.seed
                    } else {
                        seed
                    }
                })
                .collect(),
        };
        for (index, lfo) in patch.lfos().enumerate() {
            let cycles = match lfo.phase_sync {
                LfoPhaseSync::Off => time_seconds * f64::from(lfo.rate_hz),
                LfoPhaseSync::Key => 0.0,
                LfoPhaseSync::Beat => integrated_beat_cycles(patch, index, lfo, beats),
            };
            state.lfo_phases[index] = cycles.fract() as f32;
            state.lfo_cycles[index] = cycles.floor().max(0.0) as u64;
        }
        state
    }

    pub(crate) fn next(
        &mut self,
        patch: &Patch,
        sample_rate: u32,
        time: f32,
        gate_seconds: f32,
        depth: f32,
        quarter_hz: f32,
    ) -> Modulation {
        let mut modulation = Modulation::default();
        let mut rate_multipliers = [1.0; 8];
        for (index, lfo) in patch.lfos().enumerate() {
            if lfo.destination == LfoDestination::LfoRate
                && let Some(target) = lfo.target_lfo
            {
                let value = modulated_lfo_value(
                    lfo,
                    self.lfo_phases[index],
                    self.lfo_cycles[index],
                    self.lfo_seeds[index],
                    index,
                ) * lfo_fade_in(lfo, time);
                rate_multipliers[target] += depth * lfo.lfo_rate_depth * value;
            }
        }
        for aux in [patch.aux_envelope.as_ref(), patch.aux_envelope_2.as_ref()]
            .into_iter()
            .flatten()
        {
            if let Some(target) = aux.target_lfo {
                let level = aux.envelope.amplitude(time, gate_seconds);
                rate_multipliers[target] += aux.lfo_rate_depth * level;
            }
        }
        for (index, lfo) in patch.lfos().enumerate() {
            let base_rate = if lfo.phase_sync == LfoPhaseSync::Off {
                lfo.rate_hz
            } else {
                lfo.beats_per_cycle
                    .map_or(lfo.rate_hz, |beats| quarter_hz / beats)
            };
            let rate = (base_rate * rate_multipliers[index]).max(0.0);
            let phase_step = rate / sample_rate as f32;
            let value = if lfo.destination == LfoDestination::Amplitude
                && lfo.amplitude_transition_seconds > 0.0
            {
                bandlimited_amplitude_lfo_value(
                    lfo,
                    self.lfo_phases[index],
                    self.lfo_cycles[index],
                    self.lfo_seeds[index],
                    index,
                    phase_step * (lfo.amplitude_transition_seconds * sample_rate as f32),
                )
            } else {
                modulated_lfo_value(
                    lfo,
                    self.lfo_phases[index],
                    self.lfo_cycles[index],
                    self.lfo_seeds[index],
                    index,
                )
            } * lfo_fade_in(lfo, time);
            match lfo.destination {
                LfoDestination::Pitch => modulation.pitch_cents += lfo.depth_cents * value,
                LfoDestination::PulseWidth => {
                    modulation.pulse_width += lfo.pulse_width_depth * value;
                }
                LfoDestination::SyncRatio => {
                    modulation.sync_ratio += lfo.sync_ratio_depth * value;
                }
                LfoDestination::FilterCutoff => {
                    modulation.filter_cutoff_octaves += lfo.filter_cutoff_depth * value;
                }
                LfoDestination::FilterResonance => {
                    modulation.filter_resonance += lfo.filter_resonance_depth * value;
                }
                LfoDestination::OscillatorMix => {
                    modulation.oscillator_mix += lfo.oscillator_mix_depth * value;
                }
                LfoDestination::Amplitude => {
                    modulation.amplitude += lfo.amplitude_depth * value;
                }
                LfoDestination::LfoRate => {}
            }
            let next_phase = self.lfo_phases[index] + phase_step;
            self.lfo_cycles[index] =
                self.lfo_cycles[index].wrapping_add(next_phase.floor().max(0.0) as u64);
            self.lfo_phases[index] = next_phase.fract();
        }
        modulation.pitch_cents *= depth;
        modulation.pulse_width *= depth;
        modulation.sync_ratio *= depth;
        modulation.filter_cutoff_octaves *= depth;
        modulation.filter_resonance *= depth;
        modulation.oscillator_mix *= depth;
        modulation.amplitude *= depth;
        modulation
    }
}

fn modulated_lfo_value(lfo: &Lfo, phase: f32, cycle: u64, seed: u32, index: usize) -> f32 {
    match lfo.waveform {
        LfoWaveform::Sine => (2.0 * std::f32::consts::PI * phase).sin(),
        LfoWaveform::SawDown => 1.0 - 2.0 * phase,
        LfoWaveform::SawUp => 2.0 * phase - 1.0,
        LfoWaveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
        LfoWaveform::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::RandomStep => random_lfo_value(seed, index, cycle),
        LfoWaveform::RandomRamp => {
            let current = random_lfo_value(seed, index, cycle);
            let next = random_lfo_value(seed, index, cycle.wrapping_add(1));
            current + (next - current) * phase
        }
    }
}

fn random_lfo_value(seed: u32, index: usize, cycle: u64) -> f32 {
    let mut value = u64::from(seed)
        ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ cycle.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 40) as f32 / 8_388_607.5 - 1.0
}

fn lfo_fade_in(lfo: &Lfo, time: f32) -> f32 {
    if lfo.fade_in_seconds > 0.0 {
        (time / lfo.fade_in_seconds).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

fn bandlimited_amplitude_lfo_value(
    lfo: &Lfo,
    phase: f32,
    cycle: u64,
    seed: u32,
    index: usize,
    phase_step: f32,
) -> f32 {
    let value = modulated_lfo_value(lfo, phase, cycle, seed, index);
    match lfo.waveform {
        LfoWaveform::SawDown => value + crate::oscillator::poly_blep(phase, phase_step),
        LfoWaveform::SawUp => value - crate::oscillator::poly_blep(phase, phase_step),
        LfoWaveform::Square => {
            value + crate::oscillator::poly_blep(phase, phase_step)
                - crate::oscillator::poly_blep((phase + 0.5).fract(), phase_step)
        }
        LfoWaveform::Sine
        | LfoWaveform::Triangle
        | LfoWaveform::RandomStep
        | LfoWaveform::RandomRamp => value,
    }
}

#[derive(Default)]
pub(crate) struct DcBlocker {
    previous_input: f32,
    previous_output: f32,
}

impl DcBlocker {
    pub(crate) fn process(&mut self, input: f32, sample_rate: u32) -> f32 {
        self.process_with_cutoff(input, sample_rate, 10.0)
    }

    pub(crate) fn process_with_cutoff(
        &mut self,
        input: f32,
        sample_rate: u32,
        cutoff_hz: f32,
    ) -> f32 {
        let coefficient =
            (1.0 - 2.0 * std::f32::consts::PI * cutoff_hz / sample_rate as f32).clamp(0.0, 0.999_9);
        let output = input - self.previous_input + coefficient * self.previous_output;
        self.previous_input = input;
        self.previous_output = output;
        output
    }
}

fn integrated_beat_cycles(patch: &Patch, index: usize, lfo: &Lfo, beats: f64) -> f64 {
    let cycles_per_beat_divisor = f64::from(lfo.beats_per_cycle.unwrap_or(1.0));
    let mut modulators = patch.lfos().filter(|modulator| {
        modulator.destination == LfoDestination::LfoRate && modulator.target_lfo == Some(index)
    });
    let (Some(modulator), None) = (modulators.next(), modulators.next()) else {
        return beats / cycles_per_beat_divisor;
    };
    if modulator.phase_sync != LfoPhaseSync::Beat
        || modulator.waveform != LfoWaveform::Square
        || modulator.fade_in_seconds != 0.0
    {
        return beats / cycles_per_beat_divisor;
    }
    let Some(period_beats) = modulator.beats_per_cycle else {
        return beats / cycles_per_beat_divisor;
    };
    let period = f64::from(period_beats);
    let half_period = period * 0.5;
    let high_rate = (1.0 + f64::from(modulator.lfo_rate_depth)).max(0.0);
    let low_rate = (1.0 - f64::from(modulator.lfo_rate_depth)).max(0.0);
    let full_cycles = (beats / period).floor().max(0.0);
    let remainder = (beats - full_cycles * period).max(0.0);
    let effective_beats = full_cycles * half_period * (high_rate + low_rate)
        + remainder.min(half_period) * high_rate
        + (remainder - half_period).max(0.0) * low_rate;
    effective_beats / cycles_per_beat_divisor
}

pub(crate) fn block_dc(
    samples: &mut [f32],
    sample_rate: u32,
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    let mut blocker = DcBlocker::default();
    for (frame, sample) in samples.iter_mut().enumerate() {
        cancellation.check_frame(frame)?;
        *sample = blocker.process(*sample, sample_rate);
    }
    Ok(())
}

fn render_voice_into(
    patch: &Patch,
    start_frame: usize,
    samples: &mut [f32],
    automation: VoiceAutomation<'_>,
) {
    let mut voice = VoiceState::new(patch, automation.note_pitch);
    let mut modulation_state = ModulationState::at_with_seed(
        patch,
        automation.lfo_seed,
        automation.note_start_seconds,
        beats_at(automation.tempo_changes, automation.note_start_seconds),
    );
    let gate_seconds = patch.duration_seconds;
    let frame_count = voice_frame_count(patch);
    for frame in 0..frame_count {
        let time = frame as f32 / patch.sample_rate as f32;
        let controls = voice_controls_at(
            patch,
            &mut modulation_state,
            &automation,
            time,
            gate_seconds,
        );
        samples[start_frame + frame] += voice.sample(patch, time, gate_seconds, controls);
    }
}

fn render_voice_into_channels<const STEREO: bool>(
    patch: &Patch,
    start_frame: usize,
    buffers: &mut RenderBuffers,
    automation: VoiceAutomation<'_>,
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    render_voice_into_with_timing::<STEREO>(
        patch,
        start_frame,
        buffers,
        automation,
        patch.duration_seconds,
        voice_frame_count(patch),
        cancellation,
    )?;
    Ok(())
}

fn render_voice_into_with_timing<const STEREO: bool>(
    patch: &Patch,
    start_frame: usize,
    buffers: &mut RenderBuffers,
    automation: VoiceAutomation<'_>,
    gate_seconds: f32,
    frame_count: usize,
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    let mut voice = VoiceState::new(patch, automation.note_pitch);
    let mut modulation_state = ModulationState::at_with_seed(
        patch,
        automation.lfo_seed,
        automation.note_start_seconds,
        beats_at(automation.tempo_changes, automation.note_start_seconds),
    );
    for frame in 0..frame_count {
        cancellation.check_frame(frame)?;
        let time = frame as f32 / patch.sample_rate as f32;
        let controls = voice_controls_at(
            patch,
            &mut modulation_state,
            &automation,
            time,
            gate_seconds,
        );
        match buffers {
            RenderBuffers::Mono(samples) => {
                samples[start_frame + frame] += voice.sample(patch, time, gate_seconds, controls);
            }
            RenderBuffers::Stereo { left, right } => {
                let [l, r] = voice.sample_stereo(patch, time, gate_seconds, controls);
                left[start_frame + frame] += l;
                right[start_frame + frame] += r;
            }
        }
    }
    Ok(())
}

fn voice_controls_at(
    patch: &Patch,
    modulation_state: &mut ModulationState,
    automation: &VoiceAutomation<'_>,
    time: f32,
    gate_seconds: f32,
) -> VoiceControls {
    let absolute_time = automation.note_start_seconds + f64::from(time);
    let modulation = modulation_state.next(
        patch,
        patch.sample_rate,
        time,
        gate_seconds,
        modulation_depth(automation.controllers, absolute_time),
        tempo_bpm_at(automation.tempo_changes, absolute_time) / 60.0,
    );
    VoiceControls {
        modulation,
        bend_semitones: f32::from(pitch_bend_at(automation.pitch_bends, absolute_time))
            * patch.pitch_bend_range_semitones
            / 8192.0,
        glide_from_semitones: automation.glide_from_pitch.map_or(0.0, |pitch| {
            f32::from(pitch) - f32::from(automation.note_pitch)
        }),
        glide_elapsed_seconds: time,
        pressure: aftertouch_gain(automation.aftertouch, automation.note_pitch, absolute_time),
        expression: expression_gain(automation.controllers, absolute_time),
    }
}

fn apply_waveshaper_insert(patch: &Patch, samples: &mut [f32], controllers: &[SynthController]) {
    let _ = apply_waveshaper_insert_with_cancellation(
        patch,
        samples,
        controllers,
        &RenderCancellation::default(),
    );
}

fn apply_waveshaper_insert_with_cancellation(
    patch: &Patch,
    samples: &mut [f32],
    controllers: &[SynthController],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    if let Some(waveshaper) = &patch.waveshaper {
        soft_limit(samples, cancellation)?;
        if has_waveshaper_automation(controllers) {
            apply_waveshaper_automation_with_cancellation(
                samples,
                patch.sample_rate,
                waveshaper,
                controllers,
                cancellation,
            )?;
        } else {
            apply_waveshaper_with_cancellation(patch, samples, cancellation)?;
        }
    }
    Ok(())
}

fn apply_delay_insert(
    patch: &Patch,
    samples: &mut Vec<f32>,
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
) {
    let _ = apply_delay_insert_with_cancellation(
        patch,
        samples,
        controllers,
        tempo_changes,
        &RenderCancellation::default(),
    );
}

fn apply_delay_insert_with_cancellation(
    patch: &Patch,
    samples: &mut Vec<f32>,
    controllers: &[SynthController],
    tempo_changes: &[SynthTempoChange],
    cancellation: &RenderCancellation,
) -> Result<(), Error> {
    if let Some(delay) = &patch.delay
        && has_delay_automation(controllers)
    {
        apply_delay_automation_with_cancellation(
            samples,
            patch.sample_rate,
            delay,
            controllers,
            tempo_changes,
            cancellation,
        )?;
    } else {
        apply_delay_with_cancellation(patch, samples, tempo_changes, cancellation)?;
    }
    Ok(())
}

fn soft_limit(samples: &mut [f32], cancellation: &RenderCancellation) -> Result<(), Error> {
    for (frame, sample) in samples.iter_mut().enumerate() {
        cancellation.check_frame(frame)?;
        *sample = sample.tanh();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AuxEnvelope, Envelope, Filter, Lfo, LfoDestination, LfoPhaseSync, LfoWaveform,
        ModalPartial, Oscillator, OscillatorSync, PRESET_NAMES, SampleOscillator, Unison, Waveform,
        preset,
    };

    #[test]
    fn soft_limit_checks_cancellation_and_preserves_tanh_output() {
        let source: [f32; 5] = [-2.0, -0.5, 0.0, 0.5, 2.0];
        let expected = source.map(|sample| sample.tanh());
        let mut limited = source;
        soft_limit(&mut limited, &RenderCancellation::default()).unwrap();
        assert_eq!(limited, expected);

        let cancellation = RenderCancellation::default();
        cancellation.cancel();
        assert!(matches!(
            soft_limit(&mut source.to_vec(), &cancellation),
            Err(Error::RenderCancelled)
        ));
    }

    #[test]
    fn final_dc_block_checks_cancellation_and_preserves_deterministic_output() {
        let source = vec![0.5; 1_024];
        let mut expected = source.clone();
        let mut blocker = DcBlocker::default();
        for sample in &mut expected {
            *sample = blocker.process(*sample, 48_000);
        }
        let mut blocked = source.clone();
        block_dc(&mut blocked, 48_000, &RenderCancellation::default()).unwrap();
        assert_eq!(blocked, expected);

        let cancellation = RenderCancellation::default();
        cancellation.cancel();
        assert!(matches!(
            block_dc(&mut source.clone(), 48_000, &cancellation),
            Err(Error::RenderCancelled)
        ));
    }

    #[test]
    fn every_preset_renders_finite_bounded_audio() {
        for name in PRESET_NAMES {
            let patch = preset(name).unwrap();
            let sound = render(&patch).unwrap();
            assert!(sound.samples.len() >= voice_frame_count(&patch));
            assert_eq!(sound.sample_rate, 48_000);
            assert!(sound.samples.iter().all(|sample| sample.is_finite()));
            assert!(sound.samples.iter().all(|sample| sample.abs() <= 1.0));
            assert!(sound.samples.iter().any(|sample| sample.abs() > 0.001));
        }
    }

    #[test]
    fn amplitude_lfo_transition_is_deterministic_and_opt_in() {
        let lfo = Lfo {
            rate_hz: 4.0,
            destination: LfoDestination::Amplitude,
            waveform: LfoWaveform::SawDown,
            amplitude_depth: 0.95,
            ..Lfo::default()
        };
        let mut patch = Patch {
            lfo: Some(lfo.clone()),
            ..Patch::default()
        };
        let mut raw_state = ModulationState::new(&patch);
        let raw = raw_state.next(&patch, 48_000, 0.0, 1.0, 1.0, 2.0);
        assert_eq!(raw.amplitude, 0.95);

        patch.lfo = Some(Lfo {
            amplitude_transition_seconds: 2.0 / 48_000.0,
            ..lfo.clone()
        });
        let phase_step = lfo.rate_hz / 48_000.0 * 2.0;
        let corrected = bandlimited_amplitude_lfo_value(&lfo, 0.0, 0, patch.seed, 0, phase_step);
        assert!(corrected.abs() < 0.000_001);
        assert_eq!(
            corrected,
            bandlimited_amplitude_lfo_value(&lfo, 0.0, 0, patch.seed, 0, phase_step)
        );
        let mut smoothed_state = ModulationState::new(&patch);
        let first = smoothed_state.next(&patch, 48_000, 0.0, 1.0, 1.0, 2.0);
        let mut repeated_state = ModulationState::new(&patch);
        let repeated = repeated_state.next(&patch, 48_000, 0.0, 1.0, 1.0, 2.0);
        assert_eq!(first.amplitude, repeated.amplitude);
        assert!(first.amplitude.abs() < 0.000_001);
    }

    #[test]
    fn lfo_fade_in_scales_modulation_from_note_on() {
        let patch = Patch {
            lfo: Some(Lfo {
                waveform: LfoWaveform::SawDown,
                amplitude_depth: 0.8,
                destination: LfoDestination::Amplitude,
                fade_in_seconds: 0.5,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        for (time, expected) in [(0.0, 0.0), (0.25, 0.4), (0.5, 0.8), (2.0, 0.8)] {
            let mut state = ModulationState::new(&patch);
            let modulation = state.next(&patch, 48_000, time, 1.0, 1.0, 2.0);
            assert_eq!(modulation.amplitude, expected);
        }
        let immediate = Patch {
            lfo: Some(Lfo {
                fade_in_seconds: 0.0,
                ..patch.lfo.clone().unwrap()
            }),
            ..patch
        };
        let mut state = ModulationState::new(&immediate);
        assert_eq!(
            state.next(&immediate, 48_000, 0.0, 1.0, 1.0, 2.0).amplitude,
            0.8
        );
    }

    #[test]
    fn random_lfos_hold_or_interpolate_seeded_cycle_values() {
        let patch = Patch {
            seed: 42,
            lfo: Some(Lfo {
                rate_hz: 1.0,
                waveform: LfoWaveform::RandomStep,
                destination: LfoDestination::Amplitude,
                amplitude_depth: 1.0,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let stepped: Vec<_> = {
            let mut state = ModulationState::new(&patch);
            (0..5)
                .map(|frame| {
                    state
                        .next(&patch, 4, frame as f32 / 4.0, 1.0, 1.0, 1.0)
                        .amplitude
                })
                .collect()
        };
        assert!(stepped[..4].iter().all(|value| *value == stepped[0]));
        assert_ne!(stepped[0], stepped[4]);

        let ramped = Patch {
            lfo: Some(Lfo {
                waveform: LfoWaveform::RandomRamp,
                ..patch.lfo.clone().unwrap()
            }),
            ..patch.clone()
        };
        let ramped: Vec<_> = {
            let mut state = ModulationState::new(&ramped);
            (0..5)
                .map(|frame| {
                    state
                        .next(&ramped, 4, frame as f32 / 4.0, 1.0, 1.0, 1.0)
                        .amplitude
                })
                .collect()
        };
        assert_eq!(ramped[2], (ramped[0] + ramped[4]) * 0.5);
        assert!(ramped.windows(2).any(|pair| pair[0] != pair[1]));

        let reseeded = Patch {
            seed: patch.seed + 1,
            ..patch.clone()
        };
        let mut original_state = ModulationState::new(&patch);
        let mut changed_state = ModulationState::new(&reseeded);
        let mut repeated_state = ModulationState::new(&reseeded);
        let original = original_state.next(&patch, 4, 0.0, 1.0, 1.0, 1.0);
        let changed = changed_state.next(&reseeded, 4, 0.0, 1.0, 1.0, 1.0);
        assert_ne!(original.amplitude, changed.amplitude);
        assert_eq!(
            changed.amplitude,
            repeated_state
                .next(&reseeded, 4, 0.0, 1.0, 1.0, 1.0)
                .amplitude
        );
    }

    #[test]
    fn key_and_global_random_lfos_keep_their_seed_scope() {
        let note = SynthNote {
            start_seconds: 0.25,
            duration_seconds: 0.25,
            pitch: 69,
            velocity: 100,
        };
        for phase_sync in [LfoPhaseSync::Key, LfoPhaseSync::Off] {
            let patch = Patch {
                lfo: Some(Lfo {
                    phase_sync,
                    waveform: LfoWaveform::RandomStep,
                    destination: LfoDestination::Amplitude,
                    amplitude_depth: 1.0,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            let second_voice = voice_patch(&patch, &note, 1).unwrap();
            let mut first = ModulationState::at_with_seed(&patch, patch.seed, 0.25, 0.5);
            let mut second = ModulationState::at_with_seed(&second_voice, patch.seed, 0.25, 0.5);
            let first = first.next(&patch, 48_000, 0.25, 1.0, 1.0, 2.0);
            let second = second.next(&second_voice, 48_000, 0.25, 1.0, 1.0, 2.0);
            if phase_sync == LfoPhaseSync::Key {
                assert_ne!(first.amplitude, second.amplitude);
            } else {
                assert_eq!(first.amplitude, second.amplitude);
            }
        }
    }

    #[test]
    fn seeded_noise_is_reproducible() {
        let patch = preset("explosion").unwrap();
        assert_eq!(
            render(&patch).unwrap().samples,
            render(&patch).unwrap().samples
        );
    }

    #[test]
    fn same_pitch_notes_are_independent_voices() {
        let patch = Patch::default();
        let sound = render_notes(
            &patch,
            &[
                SynthNote {
                    start_seconds: 0.0,
                    duration_seconds: 0.25,
                    pitch: 69,
                    velocity: 127,
                },
                SynthNote {
                    start_seconds: 0.1,
                    duration_seconds: 0.25,
                    pitch: 69,
                    velocity: 64,
                },
            ],
        )
        .unwrap();
        assert_eq!(sound.samples.len(), 21_600);
        assert!(sound.samples.iter().all(|sample| sample.is_finite()));
        assert!(sound.samples.iter().all(|sample| sample.abs() <= 1.0));
        assert!(sound.samples.iter().any(|sample| sample.abs() > 0.001));
    }

    #[test]
    fn fixed_pitch_effects_ignore_midi_pitch() {
        let patch = Patch {
            pitch_tracking: false,
            ..Patch::default()
        };
        let low = render_notes(&patch, &[note(40)]).unwrap();
        let high = render_notes(&patch, &[note(100)]).unwrap();
        assert_eq!(low.samples, high.samples);
    }

    #[test]
    fn sample_oscillator_loops_or_ends_at_the_source_boundary() {
        let base = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.001,
            gain: 1.0,
            oscillators: vec![Oscillator {
                waveform: Waveform::Sample,
                sample: Some(SampleOscillator::new(vec![0.25, -0.5, 0.75, -0.25], 8_000)),
                ..Oscillator::default()
            }],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.0,
            },
            ..Patch::default()
        };
        let one_shot = render(&base).unwrap().samples;
        assert_eq!(&one_shot[4..], &[0.0; 4]);

        let looped = render(&Patch {
            oscillators: vec![Oscillator {
                sample: Some(SampleOscillator {
                    loop_enabled: true,
                    ..base.oscillators[0].sample.clone().unwrap()
                }),
                ..base.oscillators[0].clone()
            }],
            ..base
        })
        .unwrap()
        .samples;
        assert_eq!(&looped[..4], &looped[4..]);
        assert_ne!(one_shot, looped);
    }

    #[test]
    fn sample_loop_point_defaults_and_disabled_loops_preserve_existing_audio() {
        for loop_enabled in [false, true] {
            let base = sample_test_patch(loop_enabled);
            let explicit_full_source = Patch {
                oscillators: vec![Oscillator {
                    sample: Some(SampleOscillator {
                        loop_end_frame: Some(32),
                        ..base.oscillators[0].sample.clone().unwrap()
                    }),
                    ..base.oscillators[0].clone()
                }],
                ..base.clone()
            };
            assert_eq!(
                render(&base).unwrap().samples,
                render(&explicit_full_source).unwrap().samples
            );
        }

        let one_shot = sample_test_patch(false);
        let retained_points = Patch {
            oscillators: vec![Oscillator {
                sample: Some(SampleOscillator {
                    loop_start_frame: 5,
                    loop_end_frame: Some(7),
                    ..one_shot.oscillators[0].sample.clone().unwrap()
                }),
                ..one_shot.oscillators[0].clone()
            }],
            ..one_shot.clone()
        };
        assert_eq!(
            render(&one_shot).unwrap().samples,
            render(&retained_points).unwrap().samples
        );
    }

    #[test]
    fn custom_sample_loops_retain_the_intro_and_wrap_at_the_exclusive_end() {
        let base = sample_test_patch(true);
        let custom = Patch {
            oscillators: vec![Oscillator {
                sample: Some(SampleOscillator {
                    loop_start_frame: 5,
                    loop_end_frame: Some(7),
                    ..base.oscillators[0].sample.clone().unwrap()
                }),
                ..base.oscillators[0].clone()
            }],
            ..base
        };
        let samples = render(&custom).unwrap().samples;
        let source = &custom.oscillators[0].sample.as_ref().unwrap().samples;
        let gain = custom.gain;
        let expected = [0, 1, 2, 3, 4, 5, 6, 5, 6, 5, 6, 5];
        for (index, source_index) in expected.into_iter().enumerate() {
            assert_eq!(samples[index], (source[source_index] * gain).tanh());
        }
    }

    #[test]
    fn sample_oscillator_uses_the_shared_pitch_tracking_switch() {
        let tracked = sample_test_patch(true);
        let low = render_notes(&tracked, &[note(48)]).unwrap().samples;
        let high = render_notes(&tracked, &[note(72)]).unwrap().samples;
        assert_ne!(low, high);

        let fixed = Patch {
            pitch_tracking: false,
            ..tracked
        };
        assert_eq!(
            render_notes(&fixed, &[note(48)]).unwrap().samples,
            render_notes(&fixed, &[note(72)]).unwrap().samples
        );
    }

    #[test]
    fn one_explicit_full_keyboard_zone_matches_legacy_sample_audio() {
        for loop_enabled in [false, true] {
            for pitch_tracking in [false, true] {
                let legacy = Patch {
                    pitch_tracking,
                    ..sample_test_patch(loop_enabled)
                };
                let source = legacy.oscillators[0].sample.clone().unwrap();
                let zoned = Patch {
                    oscillators: vec![Oscillator {
                        sample: None,
                        sample_zones: source.keyboard_slices(0, 127, 1).unwrap(),
                        ..legacy.oscillators[0].clone()
                    }],
                    ..legacy.clone()
                };
                assert_eq!(
                    render(&legacy).unwrap().samples,
                    render(&zoned).unwrap().samples
                );
                for pitch in [0, 48, 59, 60, 72] {
                    assert_eq!(
                        render_notes_dry(&legacy, &[note(pitch)]).unwrap().samples,
                        render_notes_dry(&zoned, &[note(pitch)]).unwrap().samples,
                        "zone-equivalence mismatch at pitch {pitch}"
                    );
                }
            }
        }
    }

    #[test]
    fn sample_zone_boundaries_select_the_expected_source_and_leave_gaps_silent() {
        let base = Patch {
            pitch_tracking: false,
            ..sample_test_patch(false)
        };
        let low = SampleOscillator {
            name: "looped low".to_owned(),
            loop_enabled: true,
            loop_start_frame: 2,
            loop_end_frame: Some(8),
            ..base.oscillators[0].sample.clone().unwrap()
        };
        let high = SampleOscillator {
            name: "one-shot high".to_owned(),
            samples: (0..32).map(|index| 0.75 - index as f32 / 64.0).collect(),
            ..base.oscillators[0].sample.clone().unwrap()
        };
        let zoned = Patch {
            oscillators: vec![Oscillator {
                sample: None,
                sample_zones: vec![
                    crate::SampleZone::new(61, 127, high.clone()),
                    crate::SampleZone::new(0, 59, low.clone()),
                ],
                ..base.oscillators[0].clone()
            }],
            ..base.clone()
        };
        for (pitch, source) in [(0, &low), (59, &low), (61, &high), (127, &high)] {
            let single = Patch {
                oscillators: vec![Oscillator {
                    sample: Some(source.clone()),
                    sample_zones: Vec::new(),
                    ..base.oscillators[0].clone()
                }],
                ..base.clone()
            };
            assert_eq!(
                render_notes_dry(&zoned, &[note(pitch)]).unwrap().samples,
                render_notes_dry(&single, &[note(pitch)]).unwrap().samples,
                "wrong source at pitch {pitch}"
            );
        }
        assert!(
            render_notes_dry(&zoned, &[note(60)])
                .unwrap()
                .samples
                .iter()
                .all(|sample| *sample == 0.0)
        );
    }

    #[test]
    fn keyboard_slices_select_the_exact_source_range_at_key_boundaries() {
        let base = Patch {
            pitch_tracking: false,
            ..sample_test_patch(false)
        };
        let source = base.oscillators[0].sample.clone().unwrap();
        let zones = source.keyboard_slices(60, 62, 2).unwrap();
        let zoned = Patch {
            oscillators: vec![Oscillator {
                sample: None,
                sample_zones: zones.clone(),
                ..base.oscillators[0].clone()
            }],
            ..base.clone()
        };
        for (pitch, zone) in [(60, &zones[0]), (61, &zones[0]), (62, &zones[1])] {
            let single = Patch {
                oscillators: vec![Oscillator {
                    sample: Some(zone.sample.clone()),
                    sample_zones: Vec::new(),
                    ..base.oscillators[0].clone()
                }],
                ..base.clone()
            };
            let expected = render_notes_dry(&single, &[note(pitch)]).unwrap().samples;
            assert_eq!(
                expected,
                render_notes_dry(&single, &[note(pitch)]).unwrap().samples
            );
            assert_eq!(
                render_notes_dry(&zoned, &[note(pitch)]).unwrap().samples,
                expected,
                "wrong slice at pitch {pitch}"
            );
        }
        for pitch in [59, 63] {
            assert!(
                render_notes_dry(&zoned, &[note(pitch)])
                    .unwrap()
                    .samples
                    .iter()
                    .all(|sample| *sample == 0.0)
            );
        }
    }

    #[test]
    fn pitch_modulation_does_not_change_a_voices_sample_zone() {
        let base = sample_test_patch(true);
        let low = SampleOscillator {
            name: "low".to_owned(),
            samples: vec![-0.75; 32].into(),
            ..base.oscillators[0].sample.clone().unwrap()
        };
        let high = SampleOscillator {
            name: "high".to_owned(),
            samples: vec![0.5; 32].into(),
            loop_start_frame: 3,
            loop_end_frame: Some(11),
            ..base.oscillators[0].sample.clone().unwrap()
        };
        let zoned = Patch {
            pitch_bend_range_semitones: 24.0,
            lfo: Some(Lfo {
                rate_hz: 97.0,
                depth_cents: -2_400.0,
                waveform: LfoWaveform::SawDown,
                ..Lfo::default()
            }),
            oscillators: vec![Oscillator {
                sample: None,
                sample_zones: vec![
                    crate::SampleZone::new(0, 59, low),
                    crate::SampleZone::new(60, 127, high.clone()),
                ],
                ..base.oscillators[0].clone()
            }],
            ..base
        };
        let single = Patch {
            oscillators: vec![Oscillator {
                sample: Some(high),
                sample_zones: Vec::new(),
                ..zoned.oscillators[0].clone()
            }],
            ..zoned.clone()
        };
        let bends = [
            SynthPitchBend {
                time_seconds: 0.0,
                value: 0,
            },
            SynthPitchBend {
                time_seconds: 0.05,
                value: -8192,
            },
        ];
        assert_eq!(
            render_notes_dry_with_pitch_bend(&zoned, &[note(72)], &bends)
                .unwrap()
                .samples,
            render_notes_dry_with_pitch_bend(&single, &[note(72)], &bends)
                .unwrap()
                .samples
        );
    }

    #[test]
    fn tracked_instruments_follow_midi_pitch() {
        let patch = Patch::default();
        let low = render_notes(&patch, &[note(40)]).unwrap();
        let high = render_notes(&patch, &[note(100)]).unwrap();
        assert_ne!(low.samples, high.samples);
    }

    #[test]
    fn pitch_gain_per_octave_scales_notes_around_middle_c() {
        let patch = Patch {
            gain: 0.1,
            pitch_gain_per_octave: 0.5,
            ..Patch::default()
        };
        let low = render_notes(&patch, &[note(48)]).unwrap();
        let high = render_notes(&patch, &[note(72)]).unwrap();
        let energy = |sound: &RenderedSound| {
            sound
                .samples
                .iter()
                .map(|sample| sample * sample)
                .sum::<f32>()
        };
        let ratio = (energy(&low) / energy(&high)).sqrt();
        assert!(
            (ratio - 2.0).abs() < 0.05,
            "unexpected pitch-gain ratio: {ratio}"
        );
    }

    #[test]
    fn velocity_exponent_is_deterministic_and_defaults_to_legacy_linear_gain() {
        let linear = Patch {
            gain: 0.5,
            ..Patch::default()
        };
        let explicit_linear = Patch {
            velocity_exponent: 1.0,
            ..linear.clone()
        };
        let soft_note = SynthNote {
            velocity: 64,
            ..note(60)
        };
        assert_eq!(
            render_notes(&linear, &[soft_note]).unwrap().samples,
            render_notes(&explicit_linear, &[soft_note])
                .unwrap()
                .samples
        );
        let softened = Patch {
            velocity_exponent: 0.12,
            ..linear
        };
        let soft = render_notes(&softened, &[soft_note]).unwrap();
        assert_eq!(
            soft.samples,
            render_notes(&softened, &[soft_note]).unwrap().samples
        );
        let linear_energy = render_notes(&explicit_linear, &[soft_note])
            .unwrap()
            .samples
            .iter()
            .map(|sample| sample * sample)
            .sum::<f32>();
        let softened_energy = soft
            .samples
            .iter()
            .map(|sample| sample * sample)
            .sum::<f32>();
        assert!(softened_energy > linear_energy);
    }

    #[test]
    fn velocity_filter_route_is_opt_in_and_deterministic() {
        let legacy = Patch {
            filter: Some(Filter::default()),
            ..Patch::default()
        };
        let explicit_legacy = Patch {
            velocity_filter_octaves: 0.0,
            ..legacy.clone()
        };
        let soft = SynthNote {
            velocity: 64,
            ..note(60)
        };
        assert_eq!(
            render_notes(&legacy, &[soft]).unwrap().samples,
            render_notes(&explicit_legacy, &[soft]).unwrap().samples
        );
        let routed = Patch {
            velocity_filter_octaves: 0.5,
            ..legacy
        };
        let first = render_notes(&routed, &[soft]).unwrap().samples;
        assert_eq!(first, render_notes(&routed, &[soft]).unwrap().samples);
        assert_ne!(
            first,
            render_notes(&explicit_legacy, &[soft]).unwrap().samples
        );
    }

    #[test]
    fn modal_one_shot_and_pitch_gain_are_opt_in_and_deterministic() {
        let legacy = Patch {
            duration_seconds: 0.1,
            gain: 0.5,
            oscillators: vec![Oscillator {
                amplitude: 0.0,
                ..Oscillator::default()
            }],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.05,
            },
            modal_partials: vec![ModalPartial {
                amplitude: 0.05,
                decay_seconds: 4.0,
                ..ModalPartial::default()
            }],
            ..Patch::default()
        };
        let explicit_legacy = Patch {
            modal_one_shot: false,
            ..legacy.clone()
        };
        assert_eq!(
            render(&legacy).unwrap().samples,
            render(&explicit_legacy).unwrap().samples
        );
        let one_shot = Patch {
            modal_one_shot: true,
            ..legacy
        };
        let held = render(&one_shot).unwrap().samples;
        assert_eq!(held, render(&one_shot).unwrap().samples);
        assert!(held[6_000..].iter().any(|sample| sample.abs() > 0.001));

        let pitched = Patch {
            modal_partials: vec![ModalPartial {
                pitch_gain_per_octave: 1.0,
                ..one_shot.modal_partials[0]
            }],
            ..one_shot
        };
        let low = render_notes(&pitched, &[note(48)]).unwrap().samples;
        let high = render_notes(&pitched, &[note(72)]).unwrap().samples;
        let energy = |samples: &[f32]| samples.iter().map(|sample| sample * sample).sum::<f32>();
        let ratio = energy(&low) / energy(&high);
        assert!(
            (ratio - 16.0).abs() < 0.1,
            "unexpected modal pitch-gain energy ratio: {ratio}"
        );
        assert_eq!(low, render_notes(&pitched, &[note(48)]).unwrap().samples);
    }

    #[test]
    fn a_legato_note_glides_however_long_its_voice_has_sounded() {
        let patch = Patch {
            glide_seconds: 0.1,
            voice_mode: VoiceMode::Legato,
            ..Patch::default()
        };
        let notes = [(0.0, 60), (1.0, 72)].map(|(start_seconds, pitch)| SynthNote {
            start_seconds,
            duration_seconds: 1.0,
            pitch,
            velocity: 100,
        });
        let samples = render_notes(&patch, &notes).unwrap().samples;
        let hz = |from: usize, frames: usize| {
            let rises = samples[from..from + frames]
                .windows(2)
                .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
                .count();
            rises as f32 * patch.sample_rate as f32 / frames as f32
        };
        // An octave's glide passes its middle, 370 Hz, half way through.
        let middle = hz(48_000, 4_800);
        assert!((340.0..=420.0).contains(&middle), "glided at {middle} Hz");
        let settled = hz(60_000, 24_000);
        assert!((settled - 523.25).abs() < 4.0, "settled at {settled} Hz");
    }

    #[test]
    fn glide_changes_only_the_transition_into_later_notes() {
        let gliding = Patch {
            glide_seconds: 0.1,
            ..Patch::default()
        };
        let mut plain = gliding.clone();
        plain.glide_seconds = 0.0;
        let notes = [
            SynthNote {
                start_seconds: 0.0,
                duration_seconds: 0.1,
                pitch: 60,
                velocity: 100,
            },
            SynthNote {
                start_seconds: 0.1,
                duration_seconds: 0.25,
                pitch: 64,
                velocity: 100,
            },
        ];
        let glided = render_notes(&gliding, &notes).unwrap().samples;
        let unglided = render_notes(&plain, &notes).unwrap().samples;
        assert_eq!(glided[..4_800], unglided[..4_800]);
        assert_ne!(glided[4_800..], unglided[4_800..]);
    }

    #[test]
    fn accent_changes_filter_and_gain_only_above_the_velocity_threshold() {
        let accented = Patch {
            accent_velocity_threshold: 110,
            accent_filter_octaves: 1.0,
            accent_gain: 0.2,
            filter: Some(Filter::default()),
            ..Patch::default()
        };
        let soft = render_notes(&accented, &[note(60)]).unwrap().samples;
        let loud = render_notes(
            &accented,
            &[SynthNote {
                velocity: 110,
                ..note(60)
            }],
        )
        .unwrap()
        .samples;
        assert_ne!(soft, loud);

        let mut unaccented = accented.clone();
        unaccented.accent_velocity_threshold = 0;
        let baseline = render_notes(&unaccented, &[note(60)]).unwrap().samples;
        let also_baseline = render_notes(
            &unaccented,
            &[SynthNote {
                velocity: 110,
                ..note(60)
            }],
        )
        .unwrap()
        .samples;
        assert_ne!(baseline, also_baseline);
        assert_ne!(loud, also_baseline);
    }

    #[test]
    fn modal_partials_decay_independently() {
        let patch = Patch {
            duration_seconds: 1.0,
            oscillators: vec![Oscillator {
                amplitude: 0.0,
                ..Oscillator::default()
            }],
            modal_partials: vec![
                ModalPartial {
                    ratio: 1.0,
                    amplitude: 1.0,
                    decay_seconds: 0.05,
                    ..ModalPartial::default()
                },
                ModalPartial {
                    ratio: 2.0,
                    amplitude: 0.5,
                    decay_seconds: 0.2,
                    ..ModalPartial::default()
                },
            ],
            ..Patch::default()
        };
        let sound = render(&patch).unwrap();
        let early = sound.samples[..2_400]
            .iter()
            .map(|sample| sample * sample)
            .sum::<f32>();
        let late = sound.samples[24_000..]
            .iter()
            .map(|sample| sample * sample)
            .sum::<f32>();
        assert!(early > late);
        assert!(late > 0.0);
    }

    #[test]
    fn beat_synced_lfos_follow_tempo_and_tempo_changes() {
        let synced = Patch {
            lfo: Some(Lfo {
                beats_per_cycle: Some(0.25),
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::SawDown,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let mut fixed = synced.clone();
        fixed.lfo.as_mut().unwrap().rate_hz = 8.0;
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.5,
            pitch: 69,
            velocity: 100,
        }];
        let initial_tempo = [SynthTempoChange {
            time_seconds: 0.0,
            bpm: 120.0,
        }];
        assert_eq!(
            render_notes(&fixed, &notes).unwrap().samples,
            render_notes_with_tempo(&synced, &notes, &initial_tempo)
                .unwrap()
                .samples
        );

        let tempo_change = [
            initial_tempo[0],
            SynthTempoChange {
                time_seconds: 0.25,
                bpm: 240.0,
            },
        ];
        let changed = render_notes_with_tempo(&synced, &notes, &tempo_change)
            .unwrap()
            .samples;
        let steady = render_notes_with_tempo(&synced, &notes, &initial_tempo)
            .unwrap()
            .samples;
        assert_eq!(changed[..12_000], steady[..12_000]);
        assert_ne!(changed[12_000..], steady[12_000..]);
    }

    #[test]
    fn phase_synced_lfos_share_the_song_clock_at_delayed_note_on() {
        let tempo = [
            SynthTempoChange {
                time_seconds: 0.0,
                bpm: 120.0,
            },
            SynthTempoChange {
                time_seconds: 0.1,
                bpm: 240.0,
            },
        ];
        for phase_sync in [LfoPhaseSync::Off, LfoPhaseSync::Beat] {
            for waveform in [LfoWaveform::SawUp, LfoWaveform::RandomStep] {
                let patch = Patch {
                    duration_seconds: 0.75,
                    lfo: Some(Lfo {
                        rate_hz: 2.0,
                        beats_per_cycle: (phase_sync == LfoPhaseSync::Beat).then_some(1.0),
                        phase_sync,
                        waveform,
                        destination: LfoDestination::Amplitude,
                        amplitude_depth: 0.75,
                        ..Lfo::default()
                    }),
                    envelope: Envelope {
                        attack_seconds: 0.0,
                        decay_seconds: 0.0,
                        sustain_level: 1.0,
                        release_seconds: 0.0,
                    },
                    ..Patch::default()
                };
                let reference = render_notes_with_tempo(
                    &patch,
                    &[SynthNote {
                        start_seconds: 0.0,
                        duration_seconds: 0.75,
                        pitch: 69,
                        velocity: 100,
                    }],
                    &tempo,
                )
                .unwrap();
                let delayed = render_notes_with_tempo(
                    &patch,
                    &[SynthNote {
                        start_seconds: 0.25,
                        duration_seconds: 0.125,
                        pitch: 69,
                        velocity: 100,
                    }],
                    &tempo,
                )
                .unwrap();
                let start = 12_000;
                for (frame, (actual, expected)) in delayed.samples[start..start + 6_000]
                    .iter()
                    .zip(&reference.samples[start..start + 6_000])
                    .enumerate()
                {
                    assert!(
                        (actual - expected).abs() < 0.0005,
                        "{phase_sync:?} {waveform:?} diverged at frame {frame}: {actual} != {expected}"
                    );
                }
            }
        }

        let mut key_reset = Patch {
            lfo: Some(Lfo {
                rate_hz: 2.0,
                waveform: LfoWaveform::SawUp,
                destination: LfoDestination::Amplitude,
                amplitude_depth: 0.75,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let mut state = ModulationState::at(&key_reset, 0.25, 0.5);
        assert_eq!(
            state.next(&key_reset, 48_000, 0.0, 1.0, 1.0, 2.0).amplitude,
            -0.75
        );
        key_reset.lfo.as_mut().unwrap().phase_sync = LfoPhaseSync::Off;
        let mut state = ModulationState::at(&key_reset, 0.25, 0.5);
        assert!(
            state
                .next(&key_reset, 48_000, 0.0, 1.0, 1.0, 2.0)
                .amplitude
                .abs()
                < 0.0001
        );
    }

    #[test]
    fn beat_synced_rate_modulated_lfo_integrates_initial_phase() {
        let patch = Patch {
            lfo: Some(Lfo {
                rate_hz: 6.0,
                beats_per_cycle: Some(1.0 / 3.0),
                phase_sync: LfoPhaseSync::Beat,
                waveform: LfoWaveform::SawDown,
                destination: LfoDestination::SyncRatio,
                sync_ratio_depth: 2.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 1.0,
                beats_per_cycle: Some(2.0),
                phase_sync: LfoPhaseSync::Beat,
                waveform: LfoWaveform::Square,
                destination: LfoDestination::LfoRate,
                target_lfo: Some(0),
                lfo_rate_depth: 1.0 / 3.0,
                ..Lfo::default()
            }],
            ..Patch::default()
        };
        let sample_rate = 32_768;
        let quarter_hz = 2.0;
        let mut stepped = ModulationState::at(&patch, 0.0, 0.0);
        let mut stepped_at = Vec::new();
        for frame in 0..=34_000 {
            let time = frame as f32 / sample_rate as f32;
            let phase_before = stepped.lfo_phases[0];
            let value = stepped
                .next(&patch, sample_rate, time, f32::INFINITY, 1.0, quarter_hz)
                .sync_ratio;
            if matches!(
                frame,
                0 | 8_192 | 9_000 | 16_384 | 17_200 | 20_480 | 24_576 | 25_400 | 32_768 | 33_600
            ) {
                stepped_at.push((frame, phase_before, value));
            }
        }
        for (frame, expected_phase, expected_value) in stepped_at {
            let time = f64::from(frame) / f64::from(sample_rate);
            let beat = time * f64::from(quarter_hz);
            let mut direct = ModulationState::at(&patch, time, beat);
            let direct_phase = direct.lfo_phases[0];
            let wrapped_delta = (direct_phase - expected_phase).rem_euclid(1.0);
            let circular_phase_error = wrapped_delta.min(1.0 - wrapped_delta);
            assert!(
                circular_phase_error < 0.0005,
                "frame {frame} (beat {beat}): phase {direct_phase} != {expected_phase}"
            );
            if !matches!(frame, 8_192 | 16_384 | 24_576 | 32_768) {
                let actual = direct
                    .next(&patch, sample_rate, 0.0, f32::INFINITY, 1.0, quarter_hz)
                    .sync_ratio;
                assert!(
                    (actual - expected_value).abs() < 0.002,
                    "frame {frame} (beat {beat}): direct {actual} != stepped {expected_value}"
                );
            }
        }
    }

    #[test]
    fn eden_parameters_change_the_audio() {
        let plain = Patch::default();
        let detuned = Patch {
            oscillators: vec![Oscillator {
                detune_cents: 100.0,
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        assert_ne!(
            render(&plain).unwrap().samples,
            render(&detuned).unwrap().samples
        );

        let narrow = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                pulse_width: 0.25,
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        let wide = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                pulse_width: 0.75,
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        assert_ne!(
            render(&narrow).unwrap().samples,
            render(&wide).unwrap().samples
        );

        let filtered = Patch {
            filter: Some(Filter {
                envelope_amount: 2.0,
                ..Filter::default()
            }),
            ..Patch::default()
        };
        assert_ne!(
            render(&plain).unwrap().samples,
            render(&filtered).unwrap().samples
        );

        let modulated = Patch {
            lfo: Some(Lfo {
                rate_hz: 10.0,
                depth_cents: 100.0,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        assert_ne!(
            render(&plain).unwrap().samples,
            render(&modulated).unwrap().samples
        );
    }

    #[test]
    fn independent_filter_envelope_preserves_legacy_routing() {
        let base = Patch {
            duration_seconds: 0.12,
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.02,
            },
            filter: Some(Filter {
                cutoff_hz: 400.0,
                envelope_amount: 4.0,
                resonance: 0.3,
                stages: 2,
                ..Filter::default()
            }),
            ..Patch::default()
        };
        let legacy = render(&base).unwrap().samples;
        let explicit_amp_route = Patch {
            filter_envelope: Some(base.envelope.clone()),
            ..base.clone()
        };
        assert_eq!(legacy, render(&explicit_amp_route).unwrap().samples);

        let independent = Patch {
            filter_envelope: Some(Envelope {
                attack_seconds: 0.04,
                decay_seconds: 0.04,
                sustain_level: 0.1,
                release_seconds: 0.02,
            }),
            ..base.clone()
        };
        assert_ne!(legacy, render(&independent).unwrap().samples);

        let mut unmodulated_base = base;
        unmodulated_base.filter.as_mut().unwrap().envelope_amount = 0.0;
        let mut unmodulated_independent = independent;
        unmodulated_independent
            .filter
            .as_mut()
            .unwrap()
            .envelope_amount = 0.0;
        assert_eq!(
            render(&unmodulated_base).unwrap().samples,
            render(&unmodulated_independent).unwrap().samples
        );
    }

    #[test]
    fn disabled_auxiliary_envelopes_preserve_legacy_modulated_audio() {
        let base = auxiliary_test_patch();
        let baseline = render(&base).unwrap().samples;
        assert_eq!(baseline, render(&base).unwrap().samples);

        let zero_depth = Patch {
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.04,
                    decay_seconds: 0.02,
                    sustain_level: 0.1,
                    release_seconds: 0.03,
                },
                target_lfo: Some(0),
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.01,
                    decay_seconds: 0.05,
                    sustain_level: 0.8,
                    release_seconds: 0.02,
                },
                target_lfo: Some(0),
                ..AuxEnvelope::default()
            }),
            ..base
        };
        assert_eq!(baseline, render(&zero_depth).unwrap().samples);

        let first_only = Patch {
            aux_envelope: Some(AuxEnvelope {
                amplitude_depth: -0.3,
                pitch_depth_cents: 250.0,
                filter_cutoff_depth_octaves: 1.5,
                ..AuxEnvelope::default()
            }),
            ..auxiliary_test_patch()
        };
        let legacy = render(&first_only).unwrap().samples;
        let second_zero = Patch {
            aux_envelope_2: Some(AuxEnvelope::default()),
            ..first_only
        };
        assert_eq!(legacy, render(&second_zero).unwrap().samples);
    }

    #[test]
    fn both_auxiliary_matrix_slots_add_signed_routes_alongside_existing_modulation() {
        let base = auxiliary_test_patch();
        for second in [false, true] {
            for (route, label, depths) in [
                (0, "amplitude", [-0.6, 0.6]),
                (1, "pitch", [-600.0, 600.0]),
                (2, "filter cutoff", [-3.0, 3.0]),
                (3, "pulse width", [-0.4, 0.4]),
                (4, "sync ratio", [-0.8, 0.8]),
                (5, "LFO rate", [-1.0, 1.0]),
                (6, "filter resonance", [-0.6, 0.6]),
                (7, "oscillator mix", [-0.6, 0.6]),
            ] {
                let mut route_base = base.clone();
                if matches!(route, 3 | 4) {
                    route_base.oscillators[0].waveform = Waveform::Square;
                }
                if route == 4 {
                    route_base.sync = Some(OscillatorSync {
                        ratio: 2.0,
                        ..OscillatorSync::default()
                    });
                }
                if route == 7 {
                    route_base.oscillators.push(Oscillator {
                        start_frequency_hz: 660.0,
                        end_frequency_hz: 660.0,
                        amplitude: 0.5,
                        ..Oscillator::default()
                    });
                }
                let baseline = render(&route_base).unwrap().samples;
                let mut routed = Vec::new();
                for depth in depths {
                    let mut patch = route_base.clone();
                    let mut aux = AuxEnvelope {
                        envelope: Envelope {
                            attack_seconds: 0.02,
                            decay_seconds: 0.04,
                            sustain_level: 0.25,
                            release_seconds: 0.03,
                        },
                        ..AuxEnvelope::default()
                    };
                    match route {
                        0 => aux.amplitude_depth = depth,
                        1 => aux.pitch_depth_cents = depth,
                        2 => aux.filter_cutoff_depth_octaves = depth,
                        3 => aux.pulse_width_depth = depth,
                        4 => aux.sync_ratio_depth = depth,
                        5 => {
                            aux.target_lfo = Some(0);
                            aux.lfo_rate_depth = depth;
                        }
                        6 => aux.filter_resonance_depth = depth,
                        7 => aux.oscillator_mix_depth = depth,
                        _ => unreachable!(),
                    }
                    if second {
                        patch.aux_envelope_2 = Some(aux);
                    } else {
                        patch.aux_envelope = Some(aux);
                    }
                    let samples = render(&patch).unwrap().samples;
                    assert!(samples.iter().all(|sample| sample.is_finite()));
                    assert_ne!(
                        samples,
                        baseline,
                        "slot {} {label} depth {depth} was not audible",
                        usize::from(second) + 1
                    );
                    routed.push(samples);
                }
                assert_ne!(
                    routed[0],
                    routed[1],
                    "slot {} {label} depth sign had no effect",
                    usize::from(second) + 1
                );
            }
        }
    }

    #[test]
    fn two_auxiliary_envelopes_sum_all_routes_deterministically() {
        let shared = AuxEnvelope {
            envelope: Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.02,
                sustain_level: 0.5,
                release_seconds: 0.03,
            },
            amplitude_depth: 0.2,
            pitch_depth_cents: 180.0,
            pulse_width_depth: 0.2,
            sync_ratio_depth: 0.4,
            filter_cutoff_depth_octaves: 1.25,
            filter_resonance_depth: 0.2,
            oscillator_mix_depth: 0.3,
            target_lfo: Some(0),
            lfo_rate_depth: 0.5,
        };
        let mut base = auxiliary_test_patch();
        base.oscillators[0].waveform = Waveform::Square;
        base.sync = Some(OscillatorSync {
            ratio: 2.0,
            ..OscillatorSync::default()
        });
        let combined = Patch {
            aux_envelope: Some(shared.clone()),
            aux_envelope_2: Some(shared.clone()),
            ..base.clone()
        };
        let merged_depths = Patch {
            aux_envelope: Some(AuxEnvelope {
                amplitude_depth: shared.amplitude_depth * 2.0,
                pitch_depth_cents: shared.pitch_depth_cents * 2.0,
                pulse_width_depth: shared.pulse_width_depth * 2.0,
                sync_ratio_depth: shared.sync_ratio_depth * 2.0,
                filter_cutoff_depth_octaves: shared.filter_cutoff_depth_octaves * 2.0,
                filter_resonance_depth: shared.filter_resonance_depth * 2.0,
                oscillator_mix_depth: shared.oscillator_mix_depth * 2.0,
                lfo_rate_depth: shared.lfo_rate_depth * 2.0,
                ..shared
            }),
            ..base
        };
        let samples = render(&combined).unwrap().samples;
        assert_eq!(samples, render(&combined).unwrap().samples);
        assert_eq!(samples, render(&merged_depths).unwrap().samples);
    }

    #[test]
    fn auxiliary_filter_resonance_sums_before_the_final_clamp() {
        let mut base = auxiliary_test_patch();
        base.envelope.release_seconds = 0.0;
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        for (depth, clamped_resonance) in [(0.75, 1.0), (-0.75, 0.0)] {
            let aux = AuxEnvelope {
                envelope: envelope.clone(),
                filter_resonance_depth: depth,
                ..AuxEnvelope::default()
            };
            let routed = Patch {
                aux_envelope: Some(aux.clone()),
                aux_envelope_2: Some(aux),
                ..base.clone()
            };
            let clamped = Patch {
                filter: Some(Filter {
                    resonance: clamped_resonance,
                    ..base.filter.clone().unwrap()
                }),
                ..base.clone()
            };
            let expected = render(&clamped).unwrap().samples;
            let actual = render(&routed).unwrap().samples;
            assert_eq!(actual, expected, "depth {depth} did not clamp exactly");
            assert_eq!(actual, render(&routed).unwrap().samples);
        }
    }

    #[test]
    fn filter_resonance_lfo_sums_with_auxiliary_envelopes_before_clamp() {
        let mut base = auxiliary_test_patch();
        base.envelope.release_seconds = 0.0;
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        for (depth, clamped_resonance) in [(0.5, 1.0), (-0.5, 0.0)] {
            let aux = AuxEnvelope {
                envelope: envelope.clone(),
                filter_resonance_depth: depth,
                ..AuxEnvelope::default()
            };
            let mut routed = Patch {
                aux_envelope: Some(aux.clone()),
                aux_envelope_2: Some(aux),
                ..base.clone()
            };
            routed.modulation.push(Lfo {
                rate_hz: 0.0,
                destination: LfoDestination::FilterResonance,
                waveform: LfoWaveform::SawDown,
                filter_resonance_depth: depth,
                ..Lfo::default()
            });
            let clamped = Patch {
                filter: Some(Filter {
                    resonance: clamped_resonance,
                    ..base.filter.clone().unwrap()
                }),
                ..base.clone()
            };
            let expected = render(&clamped).unwrap().samples;
            let actual = render(&routed).unwrap().samples;
            assert_eq!(actual, expected, "depth {depth} did not clamp exactly");
            assert_eq!(actual, render(&routed).unwrap().samples);
        }
    }

    #[test]
    fn opposing_auxiliary_routes_cancel_with_performance_modulation() {
        let envelope = Envelope {
            attack_seconds: 0.015,
            decay_seconds: 0.025,
            sustain_level: 0.6,
            release_seconds: 0.03,
        };
        let mut routed = Patch {
            glide_seconds: 0.04,
            aux_envelope: Some(AuxEnvelope {
                envelope: envelope.clone(),
                amplitude_depth: 0.35,
                pitch_depth_cents: 420.0,
                pulse_width_depth: 0.35,
                sync_ratio_depth: 0.75,
                filter_cutoff_depth_octaves: 2.5,
                filter_resonance_depth: 0.5,
                oscillator_mix_depth: 0.4,
                target_lfo: Some(0),
                lfo_rate_depth: 0.75,
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope,
                amplitude_depth: -0.35,
                pitch_depth_cents: -420.0,
                pulse_width_depth: -0.35,
                sync_ratio_depth: -0.75,
                filter_cutoff_depth_octaves: -2.5,
                filter_resonance_depth: -0.5,
                oscillator_mix_depth: -0.4,
                target_lfo: Some(0),
                lfo_rate_depth: -0.75,
            }),
            ..auxiliary_test_patch()
        };
        routed.oscillators[0].waveform = Waveform::Square;
        routed.sync = Some(OscillatorSync {
            ratio: 2.0,
            ..OscillatorSync::default()
        });
        let plain = Patch {
            aux_envelope: None,
            aux_envelope_2: None,
            ..routed.clone()
        };
        let notes = [
            SynthNote {
                start_seconds: 0.0,
                duration_seconds: 0.12,
                pitch: 60,
                velocity: 100,
            },
            SynthNote {
                start_seconds: 0.06,
                duration_seconds: 0.12,
                pitch: 67,
                velocity: 110,
            },
        ];
        let bends = [
            SynthPitchBend {
                time_seconds: 0.0,
                value: 3_000,
            },
            SynthPitchBend {
                time_seconds: 0.09,
                value: -4_096,
            },
        ];
        let pressure = [SynthAftertouch {
            time_seconds: 0.03,
            note: None,
            value: 90,
        }];
        let expression = [
            SynthController {
                time_seconds: 0.0,
                controller: 11,
                value: 127,
            },
            SynthController {
                time_seconds: 0.1,
                controller: 11,
                value: 70,
            },
        ];
        let expected =
            render_notes_dry_with_full_automation(&plain, &notes, &bends, &pressure, &expression)
                .unwrap()
                .samples;
        let actual =
            render_notes_dry_with_full_automation(&routed, &notes, &bends, &pressure, &expression)
                .unwrap()
                .samples;
        assert_eq!(actual, expected);
        assert_eq!(
            actual,
            render_notes_dry_with_full_automation(&routed, &notes, &bends, &pressure, &expression,)
                .unwrap()
                .samples
        );
    }

    #[test]
    fn filter_resonance_lfo_cancels_with_auxiliaries_and_honors_wheel_depth() {
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        let lfo = Lfo {
            rate_hz: 0.0,
            destination: LfoDestination::FilterResonance,
            waveform: LfoWaveform::SawDown,
            filter_resonance_depth: 0.8,
            ..Lfo::default()
        };
        let mut base = auxiliary_test_patch();
        base.envelope.release_seconds = 0.0;
        let mut cancelled = Patch {
            aux_envelope: Some(AuxEnvelope {
                envelope: envelope.clone(),
                filter_resonance_depth: -0.4,
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope,
                filter_resonance_depth: -0.4,
                ..AuxEnvelope::default()
            }),
            ..base.clone()
        };
        cancelled.modulation.push(lfo.clone());
        let expected = render(&base).unwrap().samples;
        assert_eq!(render(&cancelled).unwrap().samples, expected);
        cancelled
            .modulation
            .last_mut()
            .unwrap()
            .filter_resonance_depth = 0.4;
        assert_ne!(render(&cancelled).unwrap().samples, expected);

        let mut wheel_routed = Patch {
            aux_envelope: None,
            aux_envelope_2: None,
            ..base.clone()
        };
        wheel_routed.modulation.push(lfo);
        let notes = [note(60)];
        let no_wheel = [SynthController {
            time_seconds: 0.0,
            controller: 1,
            value: 0,
        }];
        assert_eq!(
            render_notes_dry_with_full_automation(&wheel_routed, &notes, &[], &[], &no_wheel)
                .unwrap()
                .samples,
            render_notes_dry_with_full_automation(&base, &notes, &[], &[], &no_wheel)
                .unwrap()
                .samples
        );
        assert_ne!(
            render_notes_dry(&wheel_routed, &notes).unwrap().samples,
            render_notes_dry(&base, &notes).unwrap().samples
        );
    }

    #[test]
    fn oscillator_mix_routes_cancel_and_clamp_to_exact_a_or_b() {
        let mut base = auxiliary_test_patch();
        base.envelope.release_seconds = 0.0;
        base.oscillators.push(Oscillator {
            waveform: Waveform::Saw,
            start_frequency_hz: 660.0,
            end_frequency_hz: 660.0,
            amplitude: 0.5,
            ..Oscillator::default()
        });
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        let lfo = Lfo {
            rate_hz: 0.0,
            destination: LfoDestination::OscillatorMix,
            waveform: LfoWaveform::SawDown,
            oscillator_mix_depth: 0.5,
            ..Lfo::default()
        };
        for (depth, muted_oscillator) in [(0.5, 0), (-0.5, 1)] {
            let aux = AuxEnvelope {
                envelope: envelope.clone(),
                oscillator_mix_depth: depth,
                ..AuxEnvelope::default()
            };
            let mut routed = Patch {
                aux_envelope: Some(aux.clone()),
                aux_envelope_2: Some(aux),
                ..base.clone()
            };
            routed.modulation.push(Lfo {
                oscillator_mix_depth: depth,
                ..lfo.clone()
            });
            let mut expected_patch = base.clone();
            expected_patch.oscillators[muted_oscillator].amplitude = 0.0;
            let expected = render(&expected_patch).unwrap().samples;
            let actual = render(&routed).unwrap().samples;
            assert_eq!(actual, expected, "depth {depth} did not clamp exactly");
            assert_eq!(actual, render(&routed).unwrap().samples);
        }

        let mut cancelled = Patch {
            aux_envelope: Some(AuxEnvelope {
                envelope: envelope.clone(),
                oscillator_mix_depth: -0.4,
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope,
                oscillator_mix_depth: -0.4,
                ..AuxEnvelope::default()
            }),
            ..base.clone()
        };
        cancelled.modulation.push(Lfo {
            oscillator_mix_depth: 0.8,
            ..lfo
        });
        assert_eq!(
            render(&cancelled).unwrap().samples,
            render(&base).unwrap().samples
        );
    }

    #[test]
    fn pulse_width_lfo_changes_square_wave_audio() {
        let plain = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        let modulated = Patch {
            lfo: Some(Lfo {
                destination: LfoDestination::PulseWidth,
                waveform: LfoWaveform::SawDown,
                pulse_width_depth: 0.4,
                ..Lfo::default()
            }),
            ..plain.clone()
        };
        assert_ne!(
            render(&plain).unwrap().samples,
            render(&modulated).unwrap().samples
        );
    }

    #[test]
    fn auxiliary_pulse_width_sums_with_and_cancels_lfo_modulation() {
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        let plain = Patch {
            duration_seconds: 0.12,
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                ..Oscillator::default()
            }],
            envelope: envelope.clone(),
            lfo: Some(Lfo {
                rate_hz: 0.0,
                destination: LfoDestination::PulseWidth,
                waveform: LfoWaveform::SawDown,
                pulse_width_depth: -0.4,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let cancelled = Patch {
            aux_envelope: Some(AuxEnvelope {
                envelope: envelope.clone(),
                pulse_width_depth: 0.2,
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope,
                pulse_width_depth: 0.2,
                ..AuxEnvelope::default()
            }),
            ..plain.clone()
        };
        let unmodulated = Patch {
            lfo: None,
            ..plain.clone()
        };
        let expected = render(&unmodulated).unwrap().samples;
        assert_ne!(render(&plain).unwrap().samples, expected);
        assert_eq!(render(&cancelled).unwrap().samples, expected);
        assert_eq!(render(&cancelled).unwrap().samples, expected);
    }

    #[test]
    fn auxiliary_sync_ratio_sums_with_and_cancels_lfo_modulation() {
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        let plain = Patch {
            duration_seconds: 0.12,
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                ..Oscillator::default()
            }],
            sync: Some(OscillatorSync {
                ratio: 2.0,
                ..OscillatorSync::default()
            }),
            envelope: envelope.clone(),
            lfo: Some(Lfo {
                rate_hz: 0.0,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::SawDown,
                sync_ratio_depth: -0.8,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let cancelled = Patch {
            aux_envelope: Some(AuxEnvelope {
                envelope: envelope.clone(),
                sync_ratio_depth: 0.4,
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope,
                sync_ratio_depth: 0.4,
                ..AuxEnvelope::default()
            }),
            ..plain.clone()
        };
        let unmodulated = Patch {
            lfo: None,
            ..plain.clone()
        };
        let expected = render(&unmodulated).unwrap().samples;
        assert_ne!(render(&plain).unwrap().samples, expected);
        assert_eq!(render(&cancelled).unwrap().samples, expected);
        assert_eq!(render(&cancelled).unwrap().samples, expected);
    }

    #[test]
    fn auxiliary_lfo_rates_sum_with_and_cancel_lfo_modulation() {
        let envelope = Envelope {
            attack_seconds: 0.0,
            decay_seconds: 0.0,
            sustain_level: 1.0,
            release_seconds: 0.0,
        };
        let plain = Patch {
            duration_seconds: 0.12,
            envelope: envelope.clone(),
            lfo: Some(Lfo {
                rate_hz: 7.0,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::SawDown,
                depth_cents: 40.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 0.0,
                destination: LfoDestination::LfoRate,
                waveform: LfoWaveform::Square,
                target_lfo: Some(0),
                lfo_rate_depth: -1.5,
                ..Lfo::default()
            }],
            ..Patch::default()
        };
        let cancelled = Patch {
            aux_envelope: Some(AuxEnvelope {
                envelope: envelope.clone(),
                target_lfo: Some(0),
                lfo_rate_depth: 0.75,
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                envelope,
                target_lfo: Some(0),
                lfo_rate_depth: 0.75,
                ..AuxEnvelope::default()
            }),
            ..plain.clone()
        };
        let unmodulated = Patch {
            modulation: Vec::new(),
            ..plain.clone()
        };
        let expected = render(&unmodulated).unwrap().samples;
        assert_ne!(render(&plain).unwrap().samples, expected);
        assert_eq!(render(&cancelled).unwrap().samples, expected);
        assert_eq!(render(&cancelled).unwrap().samples, expected);
    }

    #[test]
    fn oscillator_sync_and_sync_lfo_change_the_audio() {
        let plain = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        let synced = Patch {
            sync: Some(OscillatorSync::default()),
            ..plain.clone()
        };
        let modulated = Patch {
            lfo: Some(Lfo {
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::SawDown,
                ..Lfo::default()
            }),
            ..synced.clone()
        };
        assert_ne!(
            render(&plain).unwrap().samples,
            render(&synced).unwrap().samples
        );
        assert_ne!(
            render(&synced).unwrap().samples,
            render(&modulated).unwrap().samples
        );
    }

    #[test]
    fn synced_oscillators_do_not_accumulate_dc_offset() {
        let patch = Patch {
            oscillators: vec![Oscillator {
                waveform: Waveform::Square,
                ..Oscillator::default()
            }],
            sync: Some(OscillatorSync::default()),
            ..Patch::default()
        };
        let sound = render(&patch).unwrap();
        let steady = &sound.samples[4_800..12_000];
        let mean = steady.iter().sum::<f32>() / steady.len() as f32;
        assert!(mean.abs() < 0.001, "unexpected DC offset: {mean}");
    }

    #[test]
    fn key_tracked_cutoff_clamps_for_high_notes() {
        let patch = Patch {
            filter: Some(Filter {
                cutoff_hz: 20_000.0,
                key_tracking: true,
                ..Filter::default()
            }),
            ..Patch::default()
        };
        let sound = render_notes(
            &patch,
            &[SynthNote {
                start_seconds: 0.0,
                duration_seconds: 0.1,
                pitch: 96,
                velocity: 100,
            }],
        )
        .unwrap();
        assert!(sound.samples.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn resonance_changes_the_filter_audio_and_stays_stable() {
        let clean = Patch {
            filter: Some(Filter {
                cutoff_hz: 1_000.0,
                stages: 2,
                ..Filter::default()
            }),
            ..Patch::default()
        };
        let resonant = Patch {
            filter: Some(Filter {
                resonance: 0.9,
                ..clean.filter.clone().unwrap()
            }),
            ..clean.clone()
        };
        let clean_audio = render(&clean).unwrap();
        let resonant_audio = render(&resonant).unwrap();
        assert_ne!(clean_audio.samples, resonant_audio.samples);
        assert!(
            resonant_audio
                .samples
                .iter()
                .all(|sample| sample.is_finite())
        );
        assert!(
            resonant_audio
                .samples
                .iter()
                .all(|sample| sample.abs() <= 1.0)
        );
    }

    #[test]
    fn unison_detunes_and_normalizes_multiple_voices() {
        let plain = Patch::default();
        let single = Patch {
            unison: Some(Unison {
                voices: 1,
                detune_cents: 30.0,
            }),
            ..plain.clone()
        };
        let wide = Patch {
            unison: Some(Unison {
                voices: 4,
                detune_cents: 30.0,
            }),
            ..plain.clone()
        };
        assert_eq!(
            render(&plain).unwrap().samples,
            render(&single).unwrap().samples
        );
        let audio = render(&wide).unwrap();
        assert_ne!(render(&plain).unwrap().samples, audio.samples);
        assert!(audio.samples.iter().all(|sample| sample.is_finite()));
        assert!(audio.samples.iter().all(|sample| sample.abs() <= 1.0));
    }

    #[test]
    fn multiple_lfo_lanes_drive_cutoff_and_amplitude() {
        let plain = Patch {
            filter: Some(Filter::default()),
            ..Patch::default()
        };
        let cutoff = Patch {
            lfo: Some(Lfo {
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::SawUp,
                ..Lfo::default()
            }),
            ..plain.clone()
        };
        assert_ne!(
            render(&plain).unwrap().samples,
            render(&cutoff).unwrap().samples
        );

        let one_lane = Patch {
            lfo: Some(Lfo {
                destination: LfoDestination::Amplitude,
                amplitude_depth: 0.2,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let two_lanes = Patch {
            modulation: vec![Lfo {
                destination: LfoDestination::Amplitude,
                amplitude_depth: 0.2,
                ..Lfo::default()
            }],
            ..one_lane.clone()
        };
        assert_ne!(
            render(&Patch::default()).unwrap().samples,
            render(&one_lane).unwrap().samples
        );
        assert_ne!(
            render(&one_lane).unwrap().samples,
            render(&two_lanes).unwrap().samples
        );
    }

    #[test]
    fn lfo_rate_modulation_changes_the_target_lane() {
        let base = Patch {
            sync: Some(OscillatorSync::default()),
            modulation: vec![Lfo {
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::SawDown,
                ..Lfo::default()
            }],
            ..Patch::default()
        };
        let with_meta_lfo = Patch {
            modulation: vec![
                base.modulation[0].clone(),
                Lfo {
                    rate_hz: 20.0,
                    destination: LfoDestination::LfoRate,
                    waveform: LfoWaveform::Square,
                    target_lfo: Some(0),
                    lfo_rate_depth: 1.0,
                    ..Lfo::default()
                },
            ],
            ..base.clone()
        };
        assert_ne!(
            render(&base).unwrap().samples,
            render(&with_meta_lfo).unwrap().samples
        );
    }

    #[test]
    fn lfo_rate_modulation_preserves_target_phase() {
        let patch = Patch {
            lfo: Some(Lfo {
                rate_hz: 4.0,
                destination: LfoDestination::SyncRatio,
                waveform: LfoWaveform::SawUp,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 20.0,
                destination: LfoDestination::LfoRate,
                waveform: LfoWaveform::Square,
                target_lfo: Some(0),
                lfo_rate_depth: 1.0,
                ..Lfo::default()
            }],
            aux_envelope: Some(AuxEnvelope {
                envelope: Envelope {
                    attack_seconds: 0.005,
                    decay_seconds: 0.01,
                    sustain_level: 0.5,
                    release_seconds: 0.0,
                },
                target_lfo: Some(0),
                lfo_rate_depth: 0.75,
                ..AuxEnvelope::default()
            }),
            aux_envelope_2: Some(AuxEnvelope {
                target_lfo: Some(0),
                lfo_rate_depth: -0.25,
                ..AuxEnvelope::default()
            }),
            ..Patch::default()
        };
        let mut state = ModulationState::new(&patch);
        let mut previous_phase = 0.0;
        for frame in 0..=1_200 {
            state.next(
                &patch,
                48_000,
                frame as f32 / 48_000.0,
                f32::INFINITY,
                1.0,
                2.0,
            );
            let phase = state.lfo_phases[0];
            let maximum_step = 12.0 / 48_000.0 + f32::EPSILON;
            assert!(
                (phase - previous_phase).abs() <= maximum_step,
                "target phase jumped at frame {frame}: {previous_phase} -> {phase}"
            );
            previous_phase = phase;
        }
    }

    #[test]
    fn filter_key_tracking_is_independent_of_oscillator_pitch_tracking() {
        let patch = Patch {
            pitch_tracking: false,
            filter: Some(Filter {
                cutoff_hz: 500.0,
                key_tracking: true,
                ..Filter::default()
            }),
            ..Patch::default()
        };
        assert_ne!(
            render_notes(&patch, &[note(40)]).unwrap().samples,
            render_notes(&patch, &[note(100)]).unwrap().samples
        );

        let mut middle_c_untracked = patch.clone();
        middle_c_untracked.filter.as_mut().unwrap().key_tracking = false;
        assert_eq!(
            render_notes(&patch, &[note(60)]).unwrap().samples,
            render_notes(&middle_c_untracked, &[note(60)])
                .unwrap()
                .samples
        );
    }

    #[test]
    fn filter_key_tracking_ratio_scales_pitch_response() {
        let full = Patch {
            pitch_tracking: false,
            filter: Some(Filter {
                cutoff_hz: 500.0,
                key_tracking: true,
                ..Filter::default()
            }),
            ..Patch::default()
        };
        let mut half = full.clone();
        half.filter.as_mut().unwrap().key_tracking_ratio = 0.5;
        let mut middle_c = full.clone();
        middle_c.filter.as_mut().unwrap().key_tracking_ratio = 0.0;
        assert_ne!(
            render_notes(&full, &[note(72)]).unwrap().samples,
            render_notes(&half, &[note(72)]).unwrap().samples
        );
        assert_eq!(
            render_notes(&middle_c, &[note(60)]).unwrap().samples,
            render_notes(&middle_c, &[note(72)]).unwrap().samples
        );
    }

    #[test]
    fn pitch_bend_changes_audio_only_from_its_event_time() {
        let patch = Patch {
            duration_seconds: 0.5,
            pitch_bend_range_semitones: 12.0,
            ..Patch::default()
        };
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.5,
            pitch: 69,
            velocity: 100,
        }];
        let bends = [SynthPitchBend {
            time_seconds: 0.25,
            value: 8191,
        }];
        let plain = render_notes(&patch, &notes).unwrap();
        let bent = render_notes_with_pitch_bend(&patch, &notes, &bends).unwrap();
        assert_eq!(plain.samples[..12_000], bent.samples[..12_000]);
        assert_ne!(plain.samples[12_000..], bent.samples[12_000..]);
    }

    #[test]
    fn aftertouch_is_timed_and_scoped_to_its_note_or_channel() {
        let patch = Patch {
            duration_seconds: 0.5,
            ..Patch::default()
        };
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.5,
            pitch: 60,
            velocity: 100,
        }];
        let pressure = [SynthAftertouch {
            time_seconds: 0.25,
            note: Some(60),
            value: 0,
        }];
        let plain = render_notes(&patch, &notes).unwrap();
        let pressed = render_notes_with_automation(&patch, &notes, &[], &pressure).unwrap();
        assert_eq!(plain.samples[..12_000], pressed.samples[..12_000]);
        assert_ne!(plain.samples[12_000..], pressed.samples[12_000..]);

        let other_notes = [SynthNote {
            pitch: 62,
            ..notes[0]
        }];
        let other_plain = render_notes(&patch, &other_notes).unwrap();
        let other_pressed =
            render_notes_with_automation(&patch, &other_notes, &[], &pressure).unwrap();
        assert_eq!(other_plain.samples, other_pressed.samples);

        let channel_pressure = [SynthAftertouch {
            note: None,
            ..pressure[0]
        }];
        let channel_pressed =
            render_notes_with_automation(&patch, &other_notes, &[], &channel_pressure).unwrap();
        assert_ne!(other_plain.samples, channel_pressed.samples);
    }

    #[test]
    fn modulation_wheel_and_expression_follow_controller_events() {
        let patch = Patch {
            duration_seconds: 0.5,
            lfo: Some(Lfo {
                destination: LfoDestination::Amplitude,
                amplitude_depth: 0.5,
                ..Lfo::default()
            }),
            ..Patch::default()
        };
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.5,
            pitch: 69,
            velocity: 100,
        }];
        let wheel = [
            SynthController {
                time_seconds: 0.0,
                controller: 1,
                value: 127,
            },
            SynthController {
                time_seconds: 0.25,
                controller: 1,
                value: 0,
            },
        ];
        let modulated = render_notes(&patch, &notes).unwrap();
        let unmodulated = render_notes(
            &Patch {
                lfo: None,
                ..patch.clone()
            },
            &notes,
        )
        .unwrap();
        let controlled =
            render_notes_with_full_automation(&patch, &notes, &[], &[], &wheel).unwrap();
        assert_eq!(controlled.samples[..12_000], modulated.samples[..12_000]);
        assert_eq!(controlled.samples[12_000..], unmodulated.samples[12_000..]);

        let expression = [SynthController {
            time_seconds: 0.25,
            controller: 11,
            value: 0,
        }];
        let plain = render_notes(&Patch::default(), &notes).unwrap();
        let expressed =
            render_notes_with_full_automation(&Patch::default(), &notes, &[], &[], &expression)
                .unwrap();
        assert_eq!(plain.samples[..12_000], expressed.samples[..12_000]);
        assert_ne!(plain.samples[12_000..], expressed.samples[12_000..]);
    }

    #[test]
    fn dense_single_controller_tracks_render_like_sparse_tracks() {
        let notes = [SynthNote {
            duration_seconds: 0.25,
            ..note(69)
        }];
        for (controller, voice_mode) in [(1, VoiceMode::Poly), (11, VoiceMode::Mono)] {
            let patch = Patch {
                voice_mode,
                lfo: Some(Lfo {
                    destination: LfoDestination::Amplitude,
                    amplitude_depth: 0.5,
                    ..Lfo::default()
                }),
                ..Patch::default()
            };
            let event = SynthController {
                time_seconds: 0.0625,
                controller,
                value: 64,
            };
            let sparse =
                render_notes_with_full_automation(&patch, &notes, &[], &[], &[event]).unwrap();
            for event_count in [250_000, 1_000_000] {
                let dense: Vec<_> = (0..event_count)
                    .map(|index| SynthController {
                        time_seconds: event.time_seconds
                            + 0.125 * f64::from(index) / f64::from(event_count),
                        ..event
                    })
                    .collect();
                let rendered =
                    render_notes_with_full_automation(&patch, &notes, &[], &[], &dense).unwrap();
                assert_eq!(rendered.samples, sparse.samples);
            }
        }
    }

    #[test]
    fn mixed_controller_lanes_preserve_audio_across_long_gaps_and_ties() {
        let notes = [SynthNote {
            duration_seconds: 0.25,
            ..note(69)
        }];
        let expression = SynthController {
            time_seconds: 0.0625,
            controller: 11,
            value: 64,
        };
        let modulation = SynthController {
            time_seconds: 0.125_01,
            controller: 1,
            value: 127,
        };
        let mut dense = vec![
            SynthController {
                value: 0,
                ..expression
            },
            SynthController {
                value: 32,
                ..expression
            },
            expression,
            SynthController {
                value: 0,
                ..modulation
            },
            SynthController {
                value: 64,
                ..modulation
            },
        ];
        dense.extend((0..25_000).map(|event| SynthController {
            time_seconds: modulation.time_seconds + f64::from(event) / 400_000.0,
            ..modulation
        }));

        for voice_mode in [VoiceMode::Mono, VoiceMode::Poly] {
            let mut patch = Patch {
                voice_mode,
                ..Patch::default()
            };
            let unmodulated = render_notes(&patch, &notes).unwrap();
            patch.lfo = Some(Lfo {
                destination: LfoDestination::Amplitude,
                amplitude_depth: 0.5,
                ..Lfo::default()
            });
            let sparse = render_notes_with_full_automation(
                &patch,
                &notes,
                &[],
                &[],
                &[expression, modulation],
            )
            .unwrap();
            let mixed =
                render_notes_with_full_automation(&patch, &notes, &[], &[], &dense).unwrap();
            let before_expression =
                (expression.time_seconds * f64::from(patch.sample_rate)) as usize;
            assert_eq!(
                mixed.samples[..before_expression],
                unmodulated.samples[..before_expression]
            );
            assert_eq!(mixed.samples, sparse.samples);
        }
    }

    #[test]
    fn invalid_notes_are_rejected() {
        let mut invalid = note(69);
        invalid.velocity = 0;
        assert!(render_notes(&Patch::default(), &[invalid]).is_err());
    }

    #[test]
    fn configured_polyphony_validates_notes_before_allocation() {
        let patch = Patch {
            polyphony: Some(1),
            ..Patch::default()
        };
        let invalid = SynthNote {
            start_seconds: f64::INFINITY,
            duration_seconds: 1.0,
            pitch: 60,
            velocity: 100,
        };
        assert!(render_notes_dry(&patch, &[invalid]).is_err());
    }

    #[test]
    fn configured_polyphony_cache_distinguishes_original_sweep_durations() {
        let patch = Patch {
            sample_rate: 8_000,
            polyphony: Some(1),
            oscillators: vec![Oscillator {
                start_frequency_hz: 440.0,
                end_frequency_hz: 880.0,
                ..Oscillator::default()
            }],
            ..Patch::default()
        };
        let notes = [
            SynthNote {
                start_seconds: 0.0,
                duration_seconds: 0.5,
                pitch: 60,
                velocity: 100,
            },
            SynthNote {
                start_seconds: 0.25,
                duration_seconds: 1.0,
                pitch: 60,
                velocity: 100,
            },
            SynthNote {
                start_seconds: 2.0,
                duration_seconds: 0.25,
                pitch: 60,
                velocity: 100,
            },
        ];
        let cached = render_notes_dry(&patch, &notes).unwrap().samples;
        let uncached = render_notes_dry_with_full_automation(
            &patch,
            &notes,
            &[],
            &[],
            &[SynthController {
                time_seconds: 0.0,
                controller: 11,
                value: 127,
            }],
        )
        .unwrap()
        .samples;
        assert_eq!(cached, uncached);
    }

    /// The frames a render of one half-second note on `patch` makes, with its inserts, against
    /// those its tail allows.
    fn frames_and_allowed(patch: &Patch) -> (usize, f64) {
        let note = SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.5,
            pitch: 60,
            velocity: 100,
        };
        let rendered = render_notes(patch, &[note]).unwrap().samples.len();
        (
            rendered,
            (0.5 + patch.tail_seconds()) * f64::from(patch.sample_rate),
        )
    }

    #[test]
    fn no_presets_render_runs_past_its_tail() {
        for name in PRESET_NAMES {
            let patch = preset(name).unwrap();
            let (rendered, allowed) = frames_and_allowed(&patch);
            assert!(rendered as f64 <= allowed, "{name}: {rendered} > {allowed}");
        }
    }

    #[test]
    fn a_tail_is_the_release_a_route_makes_and_the_delays_longest() {
        let mut patch = Patch {
            sample_rate: 8_000,
            ..Patch::default()
        };
        patch.envelope.release_seconds = 1.0;
        let plain = patch.tail_seconds();
        assert!((plain - 1.0).abs() < 0.001, "{plain}");
        // A route raising the release, at the value the patch keeps, is what renders.
        patch.performance = Some(crate::PerformancePatchbay {
            values: [1.0; crate::PERFORMANCE_SOURCE_COUNT],
            routes: vec![crate::PerformanceRoute {
                source: crate::PerformanceSource::Knob,
                destination: crate::PerformanceDestination::AmpRelease,
                depth: 10.0,
            }],
        });
        let raised = patch.tail_seconds();
        assert!((raised - 11.0).abs() < 0.001, "{raised}");
        let (rendered, allowed) = frames_and_allowed(&patch);
        assert!(rendered as f64 <= allowed && rendered as f64 >= allowed - 2.0);
        // A delay that names its tail adds it; one that does not, its taps at two seconds.
        patch.delay = Some(crate::Delay {
            time_seconds: 0.1,
            tail_seconds: 60.0,
            ..crate::Delay::default()
        });
        assert!((patch.tail_seconds() - 71.0).abs() < 0.001);
        let (rendered, allowed) = frames_and_allowed(&patch);
        assert!(rendered as f64 <= allowed && rendered as f64 >= allowed - 2.0);
        patch.delay = Some(crate::Delay {
            time_seconds: 0.1,
            ..crate::Delay::default()
        });
        assert!((patch.tail_seconds() - 43.0).abs() < 0.001);
        let (rendered, allowed) = frames_and_allowed(&patch);
        assert!(rendered as f64 <= allowed);
    }

    #[test]
    fn an_envelope_other_than_the_amplitudes_rings_no_further() {
        let mut patch = Patch {
            sample_rate: 8_000,
            ..Patch::default()
        };
        patch.envelope.release_seconds = 0.1;
        let short = frames_and_allowed(&patch).0;
        let mut long = crate::AuxEnvelope::default();
        long.envelope.release_seconds = 50.0;
        long.amplitude_depth = 1.0;
        patch.aux_envelope = Some(long);
        patch.filter_envelope = Some(crate::Envelope {
            release_seconds: 50.0,
            ..crate::Envelope::default()
        });
        assert_eq!(frames_and_allowed(&patch).0, short);
        assert!((patch.tail_seconds() - 0.1).abs() < 0.001);
    }

    #[test]
    fn a_render_keeps_voices_within_the_budget_by_default() {
        assert_eq!(kept_voices_limit_bytes(), KEPT_VOICES_LIMIT_BYTES);
    }

    /// Renders `notes` keeping no more than `limit_bytes` of voices, mono.
    fn rendered_keeping_within(patch: &Patch, notes: &[SynthNote], limit_bytes: usize) -> Vec<f32> {
        let RenderBuffers::Mono(samples) = render_notes_channels_keeping_within::<false>(
            patch,
            notes,
            &[],
            &[],
            &[],
            &[],
            &RenderCancellation::default(),
            limit_bytes,
        )
        .unwrap() else {
            unreachable!("mono render returns mono buffers");
        };
        samples
    }

    /// Each of three voices repeated twice.
    fn repeated_voices() -> Vec<SynthNote> {
        (0..6)
            .map(|index| SynthNote {
                start_seconds: f64::from(index) * 0.1,
                duration_seconds: 0.25,
                pitch: 60 + (index % 3) as u8,
                velocity: 100,
            })
            .collect()
    }

    #[test]
    fn voices_past_the_kept_budget_sound_as_kept_ones_sample_for_sample() {
        // A random lane at the note's own phase is seeded by the note's place, so a voice
        // rendered again for a later note must be rendered as the note it was first kept for.
        for lfo in [
            None,
            Some(Lfo {
                rate_hz: 20.0,
                waveform: LfoWaveform::RandomStep,
                destination: LfoDestination::Amplitude,
                amplitude_depth: 1.0,
                ..Lfo::default()
            }),
        ] {
            let patch = Patch {
                sample_rate: 8_000,
                lfo,
                ..Patch::default()
            };
            let notes = repeated_voices();
            let voice_bytes = voice_frame_count(&voice_patch(&patch, &notes[0], 0).unwrap())
                * std::mem::size_of::<f32>();
            let unbounded = rendered_keeping_within(&patch, &notes, usize::MAX);
            assert_eq!(rendered_keeping_within(&patch, &notes, 0), unbounded);
            // At the budget's edge: one voice kept exactly, then one byte short of it.
            assert_eq!(
                rendered_keeping_within(&patch, &notes, voice_bytes),
                unbounded
            );
            assert_eq!(
                rendered_keeping_within(&patch, &notes, voice_bytes - 1),
                unbounded
            );
            assert_eq!(
                rendered_keeping_within(&patch, &notes, 2 * voice_bytes + 1),
                unbounded
            );
        }
    }

    #[test]
    fn the_kept_voices_hold_no_more_bytes_than_their_budget() {
        let patch = Patch {
            sample_rate: 8_000,
            ..Patch::default()
        };
        let notes = repeated_voices();
        let voice_bytes = voice_frame_count(&voice_patch(&patch, &notes[0], 0).unwrap())
            * std::mem::size_of::<f32>();
        for (limit_bytes, kept) in [
            (0, 0),
            (voice_bytes - 1, 0),
            (voice_bytes, 1),
            (2 * voice_bytes + 1, 2),
            (usize::MAX, 3),
        ] {
            let mut voices = KeptVoices::within(limit_bytes);
            for (index, note) in notes.iter().enumerate() {
                let voice = voice_patch(&patch, note, index).unwrap();
                let key = (
                    note.pitch,
                    0,
                    0,
                    voice.duration_seconds.to_bits(),
                    note.velocity,
                );
                if !voices.voices.contains_key(&key) {
                    voices.keep(
                        key,
                        index,
                        RenderBuffers::with_len(false, voice_frame_count(&voice)),
                    );
                }
            }
            let held = voices
                .voices
                .values()
                .filter(|voice| voice.buffers.is_some())
                .count();
            assert_eq!(held, kept, "{limit_bytes}");
            assert!(voices.kept_bytes <= limit_bytes);
            assert_eq!(voices.voices.len(), 3);
        }
    }

    fn sample_test_patch(loop_enabled: bool) -> Patch {
        Patch {
            sample_rate: 8_000,
            duration_seconds: 0.01,
            oscillators: vec![Oscillator {
                waveform: Waveform::Sample,
                sample: Some(SampleOscillator {
                    samples: (0..32)
                        .map(|index| (index % 9) as f32 / 8.0 - 0.5)
                        .collect(),
                    sample_rate: 8_000,
                    loop_enabled,
                    ..SampleOscillator::default()
                }),
                ..Oscillator::default()
            }],
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 1.0,
                release_seconds: 0.002,
            },
            ..Patch::default()
        }
    }

    #[test]
    fn insert_automation_matches_static_extremes_and_follows_event_times() {
        let patch = Patch {
            sample_rate: 8_000,
            duration_seconds: 0.05,
            waveshaper: Some(crate::Waveshaper {
                drive: 32.0,
                contour: 1.0,
                level: 1.0,
            }),
            delay: Some(crate::Delay {
                time_seconds: 2.0,
                feedback: 0.95,
                mix: 1.0,
                ..crate::Delay::default()
            }),
            ..Patch::default()
        };
        let notes = [SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.05,
            pitch: 60,
            velocity: 100,
        }];
        let static_audio = render_notes(&patch, &notes).unwrap().samples;
        let extreme = (20..=25)
            .map(|controller| SynthController {
                time_seconds: 0.0,
                controller,
                value: 127,
            })
            .collect::<Vec<_>>();
        let dynamic = render_notes_with_full_automation(&patch, &notes, &[], &[], &extreme)
            .unwrap()
            .samples;
        assert_eq!(dynamic, static_audio);

        let mut changed = extreme;
        changed.extend((20..=25).map(|controller| SynthController {
            time_seconds: 0.02,
            controller,
            value: 0,
        }));
        let automated = render_notes_with_full_automation(&patch, &notes, &[], &[], &changed)
            .unwrap()
            .samples;
        assert_eq!(automated[..160], static_audio[..160]);
        assert_ne!(automated, static_audio);
        assert_eq!(
            automated,
            render_notes_with_full_automation(&patch, &notes, &[], &[], &changed)
                .unwrap()
                .samples
        );
    }

    fn auxiliary_test_patch() -> Patch {
        Patch {
            duration_seconds: 0.12,
            envelope: Envelope {
                attack_seconds: 0.0,
                decay_seconds: 0.0,
                sustain_level: 0.9,
                release_seconds: 0.03,
            },
            filter: Some(Filter {
                cutoff_hz: 600.0,
                envelope_amount: 1.5,
                resonance: 0.25,
                stages: 2,
                key_tracking: true,
                ..Filter::default()
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.01,
                decay_seconds: 0.03,
                sustain_level: 0.4,
                release_seconds: 0.03,
            }),
            lfo: Some(Lfo {
                rate_hz: 7.0,
                destination: LfoDestination::Pitch,
                waveform: LfoWaveform::SawDown,
                depth_cents: 20.0,
                ..Lfo::default()
            }),
            modulation: vec![
                Lfo {
                    rate_hz: 5.0,
                    destination: LfoDestination::FilterCutoff,
                    waveform: LfoWaveform::Triangle,
                    filter_cutoff_depth: 0.7,
                    ..Lfo::default()
                },
                Lfo {
                    rate_hz: 3.0,
                    destination: LfoDestination::Amplitude,
                    waveform: LfoWaveform::SawUp,
                    amplitude_depth: 0.15,
                    ..Lfo::default()
                },
            ],
            ..Patch::default()
        }
    }

    fn note(pitch: u8) -> SynthNote {
        SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.25,
            pitch,
            velocity: 100,
        }
    }
}
