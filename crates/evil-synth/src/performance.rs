//! Assignable XY-pad and performance-knob routing applied non-destructively at runtime.
use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::{
    Delay, Envelope, Error, Filter, Lfo, LfoDestination, Patch, SEND_COUNT, Waveform, Waveshaper,
};

pub const PERFORMANCE_SOURCE_COUNT: usize = 5;
pub const PERFORMANCE_ROUTE_LIMIT: usize = 12;
pub const CENTERED_PERFORMANCE_VALUES: [f32; PERFORMANCE_SOURCE_COUNT] =
    [0.5; PERFORMANCE_SOURCE_COUNT];
const MAX_PATCH_SECONDS: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceSource {
    Xy1X,
    Xy1Y,
    Xy2X,
    Xy2Y,
    Knob,
}

impl PerformanceSource {
    pub const ALL: [Self; PERFORMANCE_SOURCE_COUNT] =
        [Self::Xy1X, Self::Xy1Y, Self::Xy2X, Self::Xy2Y, Self::Knob];

    pub const fn index(self) -> usize {
        match self {
            Self::Xy1X => 0,
            Self::Xy1Y => 1,
            Self::Xy2X => 2,
            Self::Xy2Y => 3,
            Self::Knob => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Xy1X => "XY 1 X",
            Self::Xy1Y => "XY 1 Y",
            Self::Xy2X => "XY 2 X",
            Self::Xy2Y => "XY 2 Y",
            Self::Knob => "Knob",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Xy1X => "X",
            Self::Xy1Y => "Y",
            Self::Xy2X => "X",
            Self::Xy2Y => "Y",
            Self::Knob => "K",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceDestination {
    OscAAmplitude,
    OscBAmplitude,
    OscDetune,
    OscPulseWidth,
    OscSyncRatio,
    AmpAttack,
    AmpDecay,
    AmpSustain,
    AmpRelease,
    FilterCutoff,
    FilterResonance,
    FilterEnvelopeAmount,
    FilterEnvelopeAttack,
    FilterEnvelopeDecay,
    FilterEnvelopeRelease,
    LfoRate { lane: usize },
    LfoBeatsPerCycle { lane: usize },
    LfoDepth { lane: usize },
    WaveshaperDrive,
    WaveshaperContour,
    WaveshaperLevel,
    DelayTimeSeconds,
    DelayBeatsPerCycle,
    DelayFeedback,
    DelayMix,
    Send1,
    Send2,
}

impl PerformanceDestination {
    const STATIC: [Self; 24] = [
        Self::FilterCutoff,
        Self::FilterResonance,
        Self::FilterEnvelopeAmount,
        Self::FilterEnvelopeAttack,
        Self::FilterEnvelopeDecay,
        Self::FilterEnvelopeRelease,
        Self::OscAAmplitude,
        Self::OscBAmplitude,
        Self::OscDetune,
        Self::OscPulseWidth,
        Self::OscSyncRatio,
        Self::AmpAttack,
        Self::AmpDecay,
        Self::AmpSustain,
        Self::AmpRelease,
        Self::WaveshaperDrive,
        Self::WaveshaperContour,
        Self::WaveshaperLevel,
        Self::DelayTimeSeconds,
        Self::DelayBeatsPerCycle,
        Self::DelayFeedback,
        Self::DelayMix,
        Self::Send1,
        Self::Send2,
    ];

    pub fn all_for_patch(patch: &Patch) -> Vec<Self> {
        let mut destinations = Vec::with_capacity(Self::STATIC.len() + patch.lfo_count() * 3);
        destinations.extend_from_slice(&Self::STATIC);
        for lane in 0..patch.lfo_count() {
            destinations.push(Self::LfoRate { lane });
            destinations.push(Self::LfoBeatsPerCycle { lane });
            destinations.push(Self::LfoDepth { lane });
        }
        destinations
    }

    pub fn label(&self) -> String {
        match *self {
            Self::OscAAmplitude => "Osc A amplitude".to_owned(),
            Self::OscBAmplitude => "Osc B amplitude".to_owned(),
            Self::OscDetune => "Osc detune".to_owned(),
            Self::OscPulseWidth => "Osc pulse width".to_owned(),
            Self::OscSyncRatio => "Osc sync ratio".to_owned(),
            Self::AmpAttack => "Amp attack".to_owned(),
            Self::AmpDecay => "Amp decay".to_owned(),
            Self::AmpSustain => "Amp sustain".to_owned(),
            Self::AmpRelease => "Amp release".to_owned(),
            Self::FilterCutoff => "Filter cutoff".to_owned(),
            Self::FilterResonance => "Filter resonance".to_owned(),
            Self::FilterEnvelopeAmount => "Filter env amount".to_owned(),
            Self::FilterEnvelopeAttack => "Filter env attack".to_owned(),
            Self::FilterEnvelopeDecay => "Filter env decay".to_owned(),
            Self::FilterEnvelopeRelease => "Filter env release".to_owned(),
            Self::LfoRate { lane } => format!("LFO {} rate (Hz)", lane + 1),
            Self::LfoBeatsPerCycle { lane } => format!("LFO {} cycle (beats)", lane + 1),
            Self::LfoDepth { lane } => format!("LFO {} depth", lane + 1),
            Self::WaveshaperDrive => "Waveshaper drive".to_owned(),
            Self::WaveshaperContour => "Waveshaper contour".to_owned(),
            Self::WaveshaperLevel => "Waveshaper level".to_owned(),
            Self::DelayTimeSeconds => "Delay time (seconds)".to_owned(),
            Self::DelayBeatsPerCycle => "Delay cycle (beats)".to_owned(),
            Self::DelayFeedback => "Delay feedback".to_owned(),
            Self::DelayMix => "Delay mix".to_owned(),
            Self::Send1 => "Send 1".to_owned(),
            Self::Send2 => "Send 2".to_owned(),
        }
    }

    pub fn short_label(&self) -> String {
        match *self {
            Self::OscAAmplitude => "OSC A".to_owned(),
            Self::OscBAmplitude => "OSC B".to_owned(),
            Self::OscDetune => "DETUNE".to_owned(),
            Self::OscPulseWidth => "PW".to_owned(),
            Self::OscSyncRatio => "SYNC".to_owned(),
            Self::AmpAttack => "AMP A".to_owned(),
            Self::AmpDecay => "AMP D".to_owned(),
            Self::AmpSustain => "AMP S".to_owned(),
            Self::AmpRelease => "AMP R".to_owned(),
            Self::FilterCutoff => "CUTOFF".to_owned(),
            Self::FilterResonance => "RES".to_owned(),
            Self::FilterEnvelopeAmount => "F ENV".to_owned(),
            Self::FilterEnvelopeAttack => "F ATK".to_owned(),
            Self::FilterEnvelopeDecay => "F DEC".to_owned(),
            Self::FilterEnvelopeRelease => "F REL".to_owned(),
            Self::LfoRate { lane } => format!("L{} Hz", lane + 1),
            Self::LfoBeatsPerCycle { lane } => format!("L{} BT", lane + 1),
            Self::LfoDepth { lane } => format!("L{} AMT", lane + 1),
            Self::WaveshaperDrive => "DRIVE".to_owned(),
            Self::WaveshaperContour => "CONTOUR".to_owned(),
            Self::WaveshaperLevel => "WS LVL".to_owned(),
            Self::DelayTimeSeconds => "DLY SEC".to_owned(),
            Self::DelayBeatsPerCycle => "DLY BT".to_owned(),
            Self::DelayFeedback => "DLY FB".to_owned(),
            Self::DelayMix => "DLY MIX".to_owned(),
            Self::Send1 => "SEND 1".to_owned(),
            Self::Send2 => "SEND 2".to_owned(),
        }
    }

    pub const fn unit(&self) -> &'static str {
        match self {
            Self::FilterCutoff | Self::FilterEnvelopeAmount => "oct",
            Self::OscDetune => "ct",
            Self::AmpAttack
            | Self::AmpDecay
            | Self::AmpRelease
            | Self::FilterEnvelopeAttack
            | Self::FilterEnvelopeDecay
            | Self::FilterEnvelopeRelease
            | Self::DelayTimeSeconds => "s",
            Self::LfoRate { .. } => "Hz",
            Self::LfoBeatsPerCycle { .. } | Self::DelayBeatsPerCycle => "beats",
            _ => "",
        }
    }

    pub const fn depth_bounds(&self) -> (f32, f32) {
        match self {
            Self::OscAAmplitude
            | Self::OscBAmplitude
            | Self::OscPulseWidth
            | Self::AmpSustain
            | Self::FilterResonance
            | Self::LfoDepth { .. }
            | Self::WaveshaperLevel
            | Self::DelayFeedback
            | Self::DelayMix
            | Self::Send1
            | Self::Send2 => (-1.0, 1.0),
            Self::OscDetune => (-200.0, 200.0),
            Self::OscSyncRatio | Self::LfoBeatsPerCycle { .. } | Self::DelayBeatsPerCycle => {
                (-16.0, 16.0)
            }
            Self::AmpAttack
            | Self::AmpDecay
            | Self::AmpRelease
            | Self::FilterEnvelopeAttack
            | Self::FilterEnvelopeDecay
            | Self::FilterEnvelopeRelease => (-10.0, 10.0),
            Self::FilterCutoff => (-6.0, 6.0),
            Self::FilterEnvelopeAmount => (-12.0, 12.0),
            Self::LfoRate { .. } => (-20.0, 20.0),
            Self::WaveshaperDrive => (-31.0, 31.0),
            Self::WaveshaperContour | Self::DelayTimeSeconds => (-2.0, 2.0),
        }
    }

    pub const fn default_depth(&self) -> f32 {
        match self {
            Self::OscAAmplitude
            | Self::OscBAmplitude
            | Self::AmpSustain
            | Self::DelayMix
            | Self::Send1
            | Self::Send2 => 0.5,
            Self::OscDetune => 25.0,
            Self::OscPulseWidth | Self::FilterResonance | Self::DelayFeedback => 0.45,
            Self::OscSyncRatio => 2.0,
            Self::AmpAttack
            | Self::AmpDecay
            | Self::AmpRelease
            | Self::FilterEnvelopeAttack
            | Self::FilterEnvelopeDecay
            | Self::FilterEnvelopeRelease => 0.5,
            Self::FilterCutoff => 3.0,
            Self::FilterEnvelopeAmount => 2.0,
            Self::LfoRate { .. } => 4.0,
            Self::LfoBeatsPerCycle { .. } | Self::DelayBeatsPerCycle => 1.0,
            Self::LfoDepth { .. } => 0.65,
            Self::WaveshaperDrive => 6.0,
            Self::WaveshaperContour => 0.5,
            Self::WaveshaperLevel => 0.4,
            Self::DelayTimeSeconds => 0.4,
        }
    }

    pub fn is_active_for(&self, patch: &Patch) -> bool {
        self.inactive_reason(patch).is_none()
    }

    pub fn inactive_reason(&self, patch: &Patch) -> Option<&'static str> {
        match *self {
            Self::OscAAmplitude | Self::OscDetune | Self::OscPulseWidth => {
                patch.oscillators.is_empty().then_some("Add Osc A")
            }
            Self::OscBAmplitude => (patch.oscillators.len() < 2).then_some("Add Osc B"),
            Self::OscSyncRatio => {
                (!patch.uses_sync() || patch.sync.is_none()).then_some("Enable oscillator sync")
            }
            Self::AmpAttack | Self::AmpDecay | Self::AmpSustain | Self::AmpRelease => {
                patch.modal_one_shot.then_some("Disable modal one-shot")
            }
            Self::FilterCutoff | Self::FilterResonance | Self::FilterEnvelopeAmount => {
                patch.filter.is_none().then_some("Enable filter")
            }
            Self::FilterEnvelopeAttack
            | Self::FilterEnvelopeDecay
            | Self::FilterEnvelopeRelease => {
                if patch.filter.is_none() {
                    Some("Enable filter")
                } else if patch.filter_envelope.is_none() {
                    Some("Enable filter envelope")
                } else {
                    None
                }
            }
            Self::LfoRate { lane } => {
                let Some(lfo) = patch.lfos().nth(lane) else {
                    return Some("Add LFO lane");
                };
                lfo.beats_per_cycle.is_some().then_some("LFO uses beats")
            }
            Self::LfoBeatsPerCycle { lane } => {
                let Some(lfo) = patch.lfos().nth(lane) else {
                    return Some("Add LFO lane");
                };
                lfo.beats_per_cycle.is_none().then_some("LFO uses seconds")
            }
            Self::LfoDepth { lane } => patch.lfos().nth(lane).is_none().then_some("Add LFO lane"),
            Self::WaveshaperDrive | Self::WaveshaperContour | Self::WaveshaperLevel => {
                patch.waveshaper.is_none().then_some("Enable waveshaper")
            }
            Self::DelayTimeSeconds => {
                let Some(delay) = &patch.delay else {
                    return Some("Enable delay");
                };
                delay
                    .beats_per_cycle
                    .is_some()
                    .then_some("Delay uses beats")
            }
            Self::DelayBeatsPerCycle => {
                let Some(delay) = &patch.delay else {
                    return Some("Enable delay");
                };
                delay
                    .beats_per_cycle
                    .is_none()
                    .then_some("Delay uses seconds")
            }
            Self::DelayFeedback | Self::DelayMix => patch.delay.is_none().then_some("Enable delay"),
            Self::Send1 | Self::Send2 => None,
        }
    }

    pub fn format_offset(&self, offset: f32) -> String {
        let unit = self.unit();
        if matches!(self, Self::OscDetune) {
            format!("{offset:+.0} {unit}")
        } else if unit.is_empty() {
            format!("{offset:+.2}")
        } else {
            format!("{offset:+.2} {unit}")
        }
    }

    pub fn apply_lfo_depth(lfo: &mut Lfo, offset: f32) {
        match lfo.destination {
            LfoDestination::Pitch => {
                lfo.depth_cents = (lfo.depth_cents + offset * 100.0).clamp(-2_400.0, 2_400.0);
            }
            LfoDestination::PulseWidth => {
                lfo.pulse_width_depth = (lfo.pulse_width_depth + offset * 0.99).clamp(-0.99, 0.99);
            }
            LfoDestination::SyncRatio => {
                lfo.sync_ratio_depth = (lfo.sync_ratio_depth + offset * 4.0).clamp(-16.0, 16.0);
            }
            LfoDestination::FilterCutoff => {
                lfo.filter_cutoff_depth =
                    (lfo.filter_cutoff_depth + offset * 4.0).clamp(-12.0, 12.0);
            }
            LfoDestination::FilterResonance => {
                lfo.filter_resonance_depth = (lfo.filter_resonance_depth + offset).clamp(-1.0, 1.0);
            }
            LfoDestination::OscillatorMix => {
                lfo.oscillator_mix_depth = (lfo.oscillator_mix_depth + offset).clamp(-1.0, 1.0);
            }
            LfoDestination::Amplitude => {
                lfo.amplitude_depth = (lfo.amplitude_depth + offset).clamp(-1.0, 1.0);
            }
            LfoDestination::LfoRate => {
                lfo.lfo_rate_depth = (lfo.lfo_rate_depth + offset * 4.0).clamp(-4.0, 4.0);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerformanceRoute {
    pub source: PerformanceSource,
    pub destination: PerformanceDestination,
    /// Signed native-unit or octave depth; negative inverts direction.
    pub depth: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformancePatchbay {
    /// Controller positions in `0..=1`; `0.5` is centered and produces zero offset.
    pub values: [f32; PERFORMANCE_SOURCE_COUNT],
    pub routes: Vec<PerformanceRoute>,
}

impl Default for PerformancePatchbay {
    fn default() -> Self {
        Self {
            values: CENTERED_PERFORMANCE_VALUES,
            routes: legacy_routes(),
        }
    }
}

pub fn legacy_routes() -> Vec<PerformanceRoute> {
    vec![
        PerformanceRoute {
            source: PerformanceSource::Xy1X,
            destination: PerformanceDestination::FilterCutoff,
            depth: 3.0,
        },
        PerformanceRoute {
            source: PerformanceSource::Xy1Y,
            destination: PerformanceDestination::FilterResonance,
            depth: 0.45,
        },
        PerformanceRoute {
            source: PerformanceSource::Xy2X,
            destination: PerformanceDestination::DelayTimeSeconds,
            depth: 0.49,
        },
        PerformanceRoute {
            source: PerformanceSource::Xy2Y,
            destination: PerformanceDestination::DelayMix,
            depth: 0.50,
        },
    ]
}

impl PerformancePatchbay {
    pub fn is_centered(&self) -> bool {
        self.values == CENTERED_PERFORMANCE_VALUES
    }

    pub fn source_offset(&self, source: PerformanceSource) -> f32 {
        source_offset_for(&self.values, source)
    }

    pub fn validate(&self, lfo_count: usize) -> Result<(), Error> {
        validate_values(&self.values)?;
        if self.routes.len() > PERFORMANCE_ROUTE_LIMIT {
            return Err(Error::InvalidPatch(format!(
                "performance patchbay supports at most {PERFORMANCE_ROUTE_LIMIT} routes"
            )));
        }
        for route in &self.routes {
            let (min_depth, max_depth) = route.destination.depth_bounds();
            if !route.depth.is_finite() || !(min_depth..=max_depth).contains(&route.depth) {
                return Err(Error::InvalidPatch(format!(
                    "performance route depth for {} must be between {min_depth} and {max_depth}",
                    route.destination.label()
                )));
            }
            if let PerformanceDestination::LfoRate { lane }
            | PerformanceDestination::LfoBeatsPerCycle { lane }
            | PerformanceDestination::LfoDepth { lane } = route.destination
                && lane >= lfo_count
            {
                return Err(Error::InvalidPatch(format!(
                    "performance route references missing LFO lane {}",
                    lane + 1
                )));
            }
        }
        Ok(())
    }

    pub fn remove_lfo(&mut self, index: usize) {
        self.routes.retain(|route| match route.destination {
            PerformanceDestination::LfoRate { lane }
            | PerformanceDestination::LfoBeatsPerCycle { lane }
            | PerformanceDestination::LfoDepth { lane } => lane != index,
            _ => true,
        });
        for route in &mut self.routes {
            match &mut route.destination {
                PerformanceDestination::LfoRate { lane }
                | PerformanceDestination::LfoBeatsPerCycle { lane }
                | PerformanceDestination::LfoDepth { lane }
                    if *lane > index =>
                {
                    *lane -= 1;
                }
                _ => {}
            }
        }
    }
}

pub(crate) fn validate_values(values: &[f32; PERFORMANCE_SOURCE_COUNT]) -> Result<(), Error> {
    if values
        .iter()
        .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
    {
        return Err(Error::InvalidPatch(
            "performance controller values must be between 0 and 1".to_owned(),
        ));
    }
    Ok(())
}

pub fn source_offset_for(
    values: &[f32; PERFORMANCE_SOURCE_COUNT],
    source: PerformanceSource,
) -> f32 {
    values[source.index()] * 2.0 - 1.0
}

pub(crate) fn effective_routes_for(patch: &Patch) -> Cow<'_, [PerformanceRoute]> {
    match &patch.performance {
        Some(patchbay) => Cow::Borrowed(&patchbay.routes),
        None => Cow::Owned(legacy_routes()),
    }
}

pub fn send_gain_deltas(
    patch: &Patch,
    values: [f32; PERFORMANCE_SOURCE_COUNT],
) -> [f32; SEND_COUNT] {
    let mut deltas = [0.0_f32; SEND_COUNT];
    for route in effective_routes_for(patch).iter() {
        let offset = source_offset_for(&values, route.source) * route.depth;
        if offset == 0.0 {
            continue;
        }
        match route.destination {
            PerformanceDestination::Send1 => deltas[0] += offset,
            PerformanceDestination::Send2 => deltas[1] += offset,
            _ => {}
        }
    }
    deltas
}

pub fn apply_to_patch(patch: &Patch, values: [f32; PERFORMANCE_SOURCE_COUNT]) -> Patch {
    let mut effective = patch.clone();
    // Clear the nested patchbay so downstream dry/channel passes never apply routes twice.
    effective.performance = None;
    let routes = effective_routes_for(patch);
    let max_release = (MAX_PATCH_SECONDS - effective.duration_seconds).max(0.0);
    let max_cutoff = (effective.sample_rate as f32 * 0.49).max(20.0);

    for route in routes.iter() {
        let offset = source_offset_for(&values, route.source) * route.depth;
        if offset == 0.0 {
            continue;
        }
        apply_voice_route(
            &mut effective,
            route.destination,
            offset,
            max_release,
            max_cutoff,
        );
        match route.destination {
            PerformanceDestination::WaveshaperDrive => {
                if let Some(waveshaper) = &mut effective.waveshaper {
                    waveshaper.drive = (waveshaper.drive + offset).clamp(1.0, 32.0);
                }
            }
            PerformanceDestination::WaveshaperContour => {
                if let Some(waveshaper) = &mut effective.waveshaper {
                    waveshaper.contour = (waveshaper.contour + offset).clamp(-1.0, 1.0);
                }
            }
            PerformanceDestination::WaveshaperLevel => {
                if let Some(waveshaper) = &mut effective.waveshaper {
                    waveshaper.level = (waveshaper.level + offset).clamp(0.0, 1.0);
                }
            }
            PerformanceDestination::DelayTimeSeconds => {
                if let Some(delay) = &mut effective.delay
                    && delay.beats_per_cycle.is_none()
                {
                    let upper = delay.maximum_time_seconds.unwrap_or(2.0).clamp(0.001, 2.0);
                    delay.time_seconds = (delay.time_seconds + offset).clamp(0.001, upper);
                }
            }
            PerformanceDestination::DelayBeatsPerCycle => {
                if let Some(delay) = &mut effective.delay
                    && let Some(beats) = &mut delay.beats_per_cycle
                {
                    *beats = (*beats + offset).clamp(0.001, 64.0);
                }
            }
            PerformanceDestination::DelayFeedback => {
                if let Some(delay) = &mut effective.delay {
                    delay.feedback = (delay.feedback + offset).clamp(0.0, 0.95);
                }
            }
            PerformanceDestination::DelayMix => {
                if let Some(delay) = &mut effective.delay {
                    delay.mix = (delay.mix + offset).clamp(0.0, 1.0);
                }
            }
            PerformanceDestination::Send1 => {
                effective.send_gains[0] = (effective.send_gains[0] + offset).clamp(0.0, 1.0);
            }
            PerformanceDestination::Send2 => {
                effective.send_gains[1] = (effective.send_gains[1] + offset).clamp(0.0, 1.0);
            }
            _ => {}
        }
    }
    effective
}

pub(crate) fn apply_to_insert_effects(
    base_waveshaper: Option<&Waveshaper>,
    base_delay: Option<&Delay>,
    routes: &[PerformanceRoute],
    values: [f32; PERFORMANCE_SOURCE_COUNT],
) -> (Option<Waveshaper>, Option<Delay>) {
    let mut waveshaper = base_waveshaper.cloned();
    let mut delay = base_delay.cloned();
    for route in routes {
        let offset = source_offset_for(&values, route.source) * route.depth;
        if offset == 0.0 {
            continue;
        }
        match route.destination {
            PerformanceDestination::WaveshaperDrive => {
                if let Some(shaper) = &mut waveshaper {
                    shaper.drive = (shaper.drive + offset).clamp(1.0, 32.0);
                }
            }
            PerformanceDestination::WaveshaperContour => {
                if let Some(shaper) = &mut waveshaper {
                    shaper.contour = (shaper.contour + offset).clamp(-1.0, 1.0);
                }
            }
            PerformanceDestination::WaveshaperLevel => {
                if let Some(shaper) = &mut waveshaper {
                    shaper.level = (shaper.level + offset).clamp(0.0, 1.0);
                }
            }
            PerformanceDestination::DelayTimeSeconds => {
                if let Some(target) = &mut delay
                    && target.beats_per_cycle.is_none()
                {
                    let upper = target.maximum_time_seconds.unwrap_or(2.0).clamp(0.001, 2.0);
                    target.time_seconds = (target.time_seconds + offset).clamp(0.001, upper);
                }
            }
            PerformanceDestination::DelayBeatsPerCycle => {
                if let Some(target) = &mut delay
                    && let Some(beats) = &mut target.beats_per_cycle
                {
                    *beats = (*beats + offset).clamp(0.001, 64.0);
                }
            }
            PerformanceDestination::DelayFeedback => {
                if let Some(target) = &mut delay {
                    target.feedback = (target.feedback + offset).clamp(0.0, 0.95);
                }
            }
            PerformanceDestination::DelayMix => {
                if let Some(target) = &mut delay {
                    target.mix = (target.mix + offset).clamp(0.0, 1.0);
                }
            }
            _ => {}
        }
    }
    (waveshaper, delay)
}

/// Lightweight snapshot of only the scalar voice fields modulated at runtime,
/// avoiding sample buffer copies on per-gesture live updates.
#[derive(Clone)]
pub(crate) struct VoicePerformanceBase {
    oscillator_amplitudes: Vec<f32>,
    oscillator_detunes: Vec<f32>,
    oscillator_pulse_widths: Vec<f32>,
    sync_ratio: Option<f32>,
    envelope: Envelope,
    filter: Option<Filter>,
    filter_envelope: Option<Envelope>,
    lfos: Vec<Lfo>,
}

impl VoicePerformanceBase {
    pub(crate) fn from_patch(patch: &Patch) -> Self {
        Self {
            oscillator_amplitudes: patch.oscillators.iter().map(|osc| osc.amplitude).collect(),
            oscillator_detunes: patch
                .oscillators
                .iter()
                .map(|osc| osc.detune_cents)
                .collect(),
            oscillator_pulse_widths: patch
                .oscillators
                .iter()
                .map(|osc| osc.pulse_width)
                .collect(),
            sync_ratio: patch.sync.as_ref().map(|sync| sync.ratio),
            envelope: patch.envelope.clone(),
            filter: patch.filter.clone(),
            filter_envelope: patch.filter_envelope.clone(),
            lfos: patch.lfos().cloned().collect(),
        }
    }

    pub(crate) fn restore_onto(&self, target: &mut Patch) {
        for (index, osc) in target.oscillators.iter_mut().enumerate() {
            if let Some(&amplitude) = self.oscillator_amplitudes.get(index) {
                osc.amplitude = amplitude;
            }
            if let Some(&detune) = self.oscillator_detunes.get(index) {
                osc.detune_cents = detune;
            }
            if let Some(&pulse_width) = self.oscillator_pulse_widths.get(index) {
                osc.pulse_width = pulse_width;
            }
        }
        if let (Some(sync), Some(ratio)) = (&mut target.sync, self.sync_ratio) {
            sync.ratio = ratio;
        }
        target.envelope.clone_from(&self.envelope);
        target.filter.clone_from(&self.filter);
        target.filter_envelope.clone_from(&self.filter_envelope);
        for (index, base_lfo) in self.lfos.iter().enumerate() {
            if let Some(lfo) = target.lfo_mut(index) {
                lfo.clone_from(base_lfo);
            }
        }
    }

    pub(crate) fn update_filter(&mut self, filter: Option<Filter>) {
        self.filter = filter;
    }

    pub(crate) fn apply(
        &self,
        routes: &[PerformanceRoute],
        values: [f32; PERFORMANCE_SOURCE_COUNT],
        target: &mut Patch,
    ) {
        self.restore_onto(target);
        let max_release = (MAX_PATCH_SECONDS - target.duration_seconds).max(0.0);
        let max_cutoff = (target.sample_rate as f32 * 0.49).max(20.0);
        for route in routes {
            let offset = source_offset_for(&values, route.source) * route.depth;
            if offset != 0.0 {
                apply_voice_route(target, route.destination, offset, max_release, max_cutoff);
            }
        }
    }
}

fn apply_voice_route(
    patch: &mut Patch,
    destination: PerformanceDestination,
    offset: f32,
    max_release: f32,
    max_cutoff: f32,
) {
    match destination {
        PerformanceDestination::OscAAmplitude => {
            if let Some(oscillator) = patch.oscillators.first_mut() {
                oscillator.amplitude = (oscillator.amplitude + offset).clamp(0.0, 1.0);
            }
        }
        PerformanceDestination::OscBAmplitude => {
            if let Some(oscillator) = patch.oscillators.get_mut(1) {
                oscillator.amplitude = (oscillator.amplitude + offset).clamp(0.0, 1.0);
            }
        }
        PerformanceDestination::OscDetune => {
            if patch.oscillators.len() >= 2 {
                patch.oscillators[0].detune_cents =
                    (patch.oscillators[0].detune_cents - offset * 0.5).clamp(-1_200.0, 1_200.0);
                patch.oscillators[1].detune_cents =
                    (patch.oscillators[1].detune_cents + offset * 0.5).clamp(-1_200.0, 1_200.0);
            } else if let Some(oscillator) = patch.oscillators.first_mut() {
                oscillator.detune_cents =
                    (oscillator.detune_cents + offset).clamp(-1_200.0, 1_200.0);
            }
        }
        PerformanceDestination::OscPulseWidth => {
            let has_square = patch
                .oscillators
                .iter()
                .any(|oscillator| oscillator.waveform == Waveform::Square);
            for oscillator in patch.oscillators.iter_mut().take(2) {
                if !has_square || oscillator.waveform == Waveform::Square {
                    oscillator.pulse_width = (oscillator.pulse_width + offset).clamp(0.01, 0.99);
                }
            }
        }
        PerformanceDestination::OscSyncRatio => {
            if patch.uses_sync()
                && let Some(sync) = &mut patch.sync
            {
                sync.ratio = (sync.ratio + offset).clamp(0.01, 16.0);
            }
        }
        PerformanceDestination::AmpAttack if !patch.modal_one_shot => {
            patch.envelope.attack_seconds =
                (patch.envelope.attack_seconds + offset).clamp(0.0, MAX_PATCH_SECONDS);
        }
        PerformanceDestination::AmpDecay if !patch.modal_one_shot => {
            patch.envelope.decay_seconds =
                (patch.envelope.decay_seconds + offset).clamp(0.0, MAX_PATCH_SECONDS);
        }
        PerformanceDestination::AmpSustain if !patch.modal_one_shot => {
            patch.envelope.sustain_level = (patch.envelope.sustain_level + offset).clamp(0.0, 1.0);
        }
        PerformanceDestination::AmpRelease if !patch.modal_one_shot => {
            patch.envelope.release_seconds =
                (patch.envelope.release_seconds + offset).clamp(0.0, max_release);
        }
        PerformanceDestination::FilterCutoff => {
            if let Some(filter) = &mut patch.filter {
                filter.cutoff_hz =
                    (filter.cutoff_hz * 2.0_f32.powf(offset)).clamp(20.0, max_cutoff);
            }
        }
        PerformanceDestination::FilterResonance => {
            if let Some(filter) = &mut patch.filter {
                filter.resonance = (filter.resonance + offset).clamp(0.0, 1.0);
            }
        }
        PerformanceDestination::FilterEnvelopeAmount => {
            if let Some(filter) = &mut patch.filter {
                filter.envelope_amount = (filter.envelope_amount + offset).clamp(-12.0, 12.0);
            }
        }
        PerformanceDestination::FilterEnvelopeAttack => {
            if patch.filter.is_some()
                && let Some(envelope) = &mut patch.filter_envelope
            {
                envelope.attack_seconds =
                    (envelope.attack_seconds + offset).clamp(0.0, MAX_PATCH_SECONDS);
            }
        }
        PerformanceDestination::FilterEnvelopeDecay => {
            if patch.filter.is_some()
                && let Some(envelope) = &mut patch.filter_envelope
            {
                envelope.decay_seconds =
                    (envelope.decay_seconds + offset).clamp(0.0, MAX_PATCH_SECONDS);
            }
        }
        PerformanceDestination::FilterEnvelopeRelease => {
            if patch.filter.is_some()
                && let Some(envelope) = &mut patch.filter_envelope
            {
                envelope.release_seconds =
                    (envelope.release_seconds + offset).clamp(0.0, max_release);
            }
        }
        PerformanceDestination::LfoRate { lane } => {
            if let Some(lfo) = patch.lfo_mut(lane)
                && lfo.beats_per_cycle.is_none()
            {
                lfo.rate_hz = (lfo.rate_hz + offset).clamp(0.01, 40.0);
            }
        }
        PerformanceDestination::LfoBeatsPerCycle { lane } => {
            if let Some(lfo) = patch.lfo_mut(lane)
                && let Some(beats) = &mut lfo.beats_per_cycle
            {
                *beats = (*beats + offset).clamp(0.001, 64.0);
            }
        }
        PerformanceDestination::LfoDepth { lane } => {
            if let Some(lfo) = patch.lfo_mut(lane) {
                PerformanceDestination::apply_lfo_depth(lfo, offset);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DelayMode, FilterMode, LfoPhaseSync, LfoWaveform, Oscillator, OscillatorMode,
        OscillatorSync, render_notes,
    };

    fn full_feature_patch() -> Patch {
        Patch {
            sample_rate: 8_000,
            duration_seconds: 0.2,
            oscillator_mode: OscillatorMode::Sync,
            sync: Some(OscillatorSync {
                ratio: 2.0,
                ..OscillatorSync::default()
            }),
            oscillators: vec![
                Oscillator {
                    waveform: Waveform::Square,
                    amplitude: 0.5,
                    detune_cents: 0.0,
                    pulse_width: 0.5,
                    ..Oscillator::default()
                },
                Oscillator {
                    waveform: Waveform::Saw,
                    amplitude: 0.5,
                    detune_cents: 5.0,
                    ..Oscillator::default()
                },
            ],
            envelope: Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.05,
                sustain_level: 0.5,
                release_seconds: 0.1,
            },
            filter: Some(Filter {
                mode: FilterMode::LowPass,
                cutoff_hz: 1_200.0,
                envelope_amount: 1.5,
                resonance: 0.3,
                stages: 2,
                ..Filter::default()
            }),
            filter_envelope: Some(Envelope {
                attack_seconds: 0.02,
                decay_seconds: 0.05,
                sustain_level: 0.4,
                release_seconds: 0.1,
            }),
            lfo: Some(Lfo {
                rate_hz: 4.0,
                beats_per_cycle: None,
                phase_sync: LfoPhaseSync::Key,
                destination: LfoDestination::FilterCutoff,
                waveform: LfoWaveform::Sine,
                filter_cutoff_depth: 1.0,
                ..Lfo::default()
            }),
            modulation: vec![Lfo {
                rate_hz: 2.0,
                beats_per_cycle: Some(1.0),
                phase_sync: LfoPhaseSync::Beat,
                destination: LfoDestination::Amplitude,
                waveform: LfoWaveform::Sine,
                amplitude_depth: 0.4,
                ..Lfo::default()
            }],
            waveshaper: Some(Waveshaper {
                drive: 4.0,
                contour: 0.0,
                level: 0.7,
            }),
            delay: Some(Delay {
                time_seconds: 0.12,
                feedback: 0.3,
                mix: 0.25,
                mode: DelayMode::Mono,
                beats_per_cycle: None,
                maximum_time_seconds: Some(0.5),
                right_time_ratio: 1.0,
                tail_seconds: 0.0,
            }),
            ..Patch::default()
        }
    }

    #[test]
    fn legacy_patch_omits_performance_and_centered_is_a_no_op() {
        let legacy = Patch::default();
        let json = legacy.to_json_pretty().unwrap();
        assert!(!json.contains("performance"));
        assert!(Patch::from_json(&json).unwrap().performance.is_none());

        let with_centered = Patch {
            performance: Some(PerformancePatchbay::default()),
            ..legacy.clone()
        };
        let notes = [crate::SynthNote {
            start_seconds: 0.0,
            duration_seconds: 0.15,
            pitch: 60,
            velocity: 100,
        }];
        assert_eq!(
            render_notes(&with_centered, &notes).unwrap().samples,
            render_notes(&legacy, &notes).unwrap().samples
        );
    }

    #[test]
    fn every_destination_modulates_cleanly_at_high_and_low_with_negative_inversion() {
        let mut base = full_feature_patch();
        let mut all_destinations = PerformanceDestination::all_for_patch(&base);
        assert!(!all_destinations.is_empty());
        for destination in all_destinations.drain(..) {
            if matches!(
                destination,
                PerformanceDestination::LfoBeatsPerCycle { lane: 0 }
                    | PerformanceDestination::LfoRate { lane: 1 }
                    | PerformanceDestination::DelayBeatsPerCycle
            ) {
                continue;
            }
            assert!(
                destination.is_active_for(&base),
                "{destination:?} unexpectedly inactive"
            );
            let depth = destination.default_depth();
            base.performance = Some(PerformancePatchbay {
                values: [1.0, 0.5, 0.5, 0.5, 0.5],
                routes: vec![PerformanceRoute {
                    source: PerformanceSource::Xy1X,
                    destination,
                    depth,
                }],
            });
            let high = apply_to_patch(&base, [1.0, 0.5, 0.5, 0.5, 0.5]);
            let low = apply_to_patch(&base, [0.0, 0.5, 0.5, 0.5, 0.5]);
            let inverted = apply_to_patch(
                &Patch {
                    performance: Some(PerformancePatchbay {
                        values: [1.0, 0.5, 0.5, 0.5, 0.5],
                        routes: vec![PerformanceRoute {
                            source: PerformanceSource::Xy1X,
                            destination,
                            depth: -depth,
                        }],
                    }),
                    ..base.clone()
                },
                [1.0, 0.5, 0.5, 0.5, 0.5],
            );
            high.validate().unwrap();
            low.validate().unwrap();
            inverted.validate().unwrap();
            assert_ne!(high, low, "{destination:?} did not respond");
            assert_eq!(
                inverted, low,
                "{destination:?} negative depth did not invert"
            );
        }

        let mut beat_patch = base.clone();
        beat_patch.delay.as_mut().unwrap().beats_per_cycle = Some(0.5);
        assert!(PerformanceDestination::DelayBeatsPerCycle.is_active_for(&beat_patch));
        assert!(!PerformanceDestination::DelayTimeSeconds.is_active_for(&beat_patch));
        beat_patch.performance = Some(PerformancePatchbay {
            values: [1.0, 0.0, 0.5, 0.5, 0.5],
            routes: vec![
                PerformanceRoute {
                    source: PerformanceSource::Xy1X,
                    destination: PerformanceDestination::DelayBeatsPerCycle,
                    depth: 1.0,
                },
                PerformanceRoute {
                    source: PerformanceSource::Xy1Y,
                    destination: PerformanceDestination::LfoBeatsPerCycle { lane: 1 },
                    depth: 0.5,
                },
            ],
        });
        let applied = apply_to_patch(&beat_patch, [1.0, 0.0, 0.5, 0.5, 0.5]);
        assert!(applied.delay.as_ref().unwrap().beats_per_cycle.unwrap() > 1.0);
        assert!(applied.lfos().nth(1).unwrap().beats_per_cycle.unwrap() < 1.0);
    }

    #[test]
    fn fan_out_multi_source_clamping_and_disabled_targets_behave_safely() {
        let mut patch = Patch {
            sample_rate: 8_000,
            duration_seconds: 59.5,
            envelope: Envelope {
                release_seconds: 0.4,
                ..Envelope::default()
            },
            filter: None,
            delay: None,
            waveshaper: None,
            performance: Some(PerformancePatchbay {
                values: [1.0, 1.0, 0.0, 0.0, 1.0],
                routes: vec![
                    PerformanceRoute {
                        source: PerformanceSource::Xy1X,
                        destination: PerformanceDestination::AmpRelease,
                        depth: 10.0,
                    },
                    PerformanceRoute {
                        source: PerformanceSource::Xy1X,
                        destination: PerformanceDestination::FilterCutoff,
                        depth: 6.0,
                    },
                    PerformanceRoute {
                        source: PerformanceSource::Xy2X,
                        destination: PerformanceDestination::DelayTimeSeconds,
                        depth: 1.0,
                    },
                    PerformanceRoute {
                        source: PerformanceSource::Knob,
                        destination: PerformanceDestination::Send1,
                        depth: 0.4,
                    },
                    PerformanceRoute {
                        source: PerformanceSource::Xy1Y,
                        destination: PerformanceDestination::Send1,
                        depth: 0.3,
                    },
                ],
            }),
            ..Patch::default()
        };
        let clamped = apply_to_patch(&patch, [1.0, 1.0, 0.0, 0.0, 1.0]);
        clamped.validate().unwrap();
        assert!((clamped.envelope.release_seconds - 0.5).abs() < 1e-5);
        assert!(clamped.filter.is_none());
        assert!(clamped.delay.is_none());
        assert!((clamped.send_gains[0] - 0.7).abs() < 1e-5);

        patch.duration_seconds = 0.5;
        patch.filter = Some(Filter {
            cutoff_hz: 3_500.0,
            ..Filter::default()
        });
        patch.delay = Some(Delay {
            time_seconds: 0.25,
            maximum_time_seconds: Some(0.35),
            ..Delay::default()
        });
        patch.performance = Some(PerformancePatchbay {
            values: [1.0, 0.5, 1.0, 0.5, 0.5],
            routes: vec![
                PerformanceRoute {
                    source: PerformanceSource::Xy1X,
                    destination: PerformanceDestination::FilterCutoff,
                    depth: 6.0,
                },
                PerformanceRoute {
                    source: PerformanceSource::Xy2X,
                    destination: PerformanceDestination::DelayTimeSeconds,
                    depth: 2.0,
                },
            ],
        });
        let clamped_fx = apply_to_patch(&patch, [1.0, 0.5, 1.0, 0.5, 0.5]);
        clamped_fx.validate().unwrap();
        assert!(clamped_fx.filter.unwrap().cutoff_hz < 4_000.0);
        assert!((clamped_fx.delay.unwrap().time_seconds - 0.35).abs() < 1e-5);
    }

    #[test]
    fn validation_and_lfo_removal_preserve_route_invariants() {
        let mut patch = full_feature_patch();
        patch.add_lfo();
        patch.performance = Some(PerformancePatchbay {
            values: CENTERED_PERFORMANCE_VALUES,
            routes: vec![
                PerformanceRoute {
                    source: PerformanceSource::Xy2X,
                    destination: PerformanceDestination::LfoDepth { lane: 0 },
                    depth: 0.5,
                },
                PerformanceRoute {
                    source: PerformanceSource::Xy2Y,
                    destination: PerformanceDestination::LfoRate { lane: 2 },
                    depth: 2.0,
                },
                PerformanceRoute {
                    source: PerformanceSource::Knob,
                    destination: PerformanceDestination::LfoBeatsPerCycle { lane: 1 },
                    depth: 1.0,
                },
            ],
        });
        patch.validate().unwrap();
        patch.remove_lfo(1);
        patch.validate().unwrap();
        let routes = &patch.performance.as_ref().unwrap().routes;
        assert_eq!(routes.len(), 2);
        assert_eq!(
            routes[1].destination,
            PerformanceDestination::LfoRate { lane: 1 }
        );

        let mut too_many = full_feature_patch();
        too_many.performance = Some(PerformancePatchbay {
            values: CENTERED_PERFORMANCE_VALUES,
            routes: vec![
                PerformanceRoute {
                    source: PerformanceSource::Xy1X,
                    destination: PerformanceDestination::Send1,
                    depth: 0.5,
                };
                PERFORMANCE_ROUTE_LIMIT + 1
            ],
        });
        assert!(too_many.validate().is_err());

        let mut bad_lfo = full_feature_patch();
        bad_lfo.performance = Some(PerformancePatchbay {
            values: CENTERED_PERFORMANCE_VALUES,
            routes: vec![PerformanceRoute {
                source: PerformanceSource::Knob,
                destination: PerformanceDestination::LfoRate { lane: 9 },
                depth: 1.0,
            }],
        });
        assert!(bad_lfo.validate().is_err());

        let mut bad_value = full_feature_patch();
        bad_value.performance = Some(PerformancePatchbay {
            values: [1.5, 0.5, 0.5, 0.5, 0.5],
            routes: Vec::new(),
        });
        assert!(bad_value.validate().is_err());
    }
}
