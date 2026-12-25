use crate::controls::{self, Knob, ListItems, ShowList, Unit};
use crate::speech::Unavailable;
use crate::speech::mixer::{self as speech, EffectControl, EffectPlace};
use eframe::egui::{ComboBox, Ui};
use evil_synth::{
    Bitcrush, Chorus, Compressor, Delay, DelayMode, Equalizer, Flanger, InsertEffect, Reverb,
    Waveshaper,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectType {
    Waveshaper,
    Delay,
    Bitcrush,
    Equalizer,
    Compressor,
    Chorus,
    Flanger,
    Reverb,
}

impl EffectType {
    pub const ALL: [Self; 8] = [
        Self::Waveshaper,
        Self::Delay,
        Self::Bitcrush,
        Self::Equalizer,
        Self::Compressor,
        Self::Chorus,
        Self::Flanger,
        Self::Reverb,
    ];

    /// The effect's name, as its lists show it and every control's name says it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Waveshaper => "Waveshaper",
            Self::Delay => "Delay",
            Self::Bitcrush => "Bitcrush",
            Self::Equalizer => "Equalizer",
            Self::Compressor => "Compressor",
            Self::Chorus => "Chorus",
            Self::Flanger => "Flanger",
            Self::Reverb => "Reverb",
        }
    }

    pub fn of(effect: &InsertEffect) -> Self {
        match effect {
            InsertEffect::Waveshaper(_) => Self::Waveshaper,
            InsertEffect::Delay(_) => Self::Delay,
            InsertEffect::Bitcrush(_) => Self::Bitcrush,
            InsertEffect::Equalizer(_) => Self::Equalizer,
            InsertEffect::Compressor(_) => Self::Compressor,
            InsertEffect::Chorus(_) => Self::Chorus,
            InsertEffect::Flanger(_) => Self::Flanger,
            InsertEffect::Reverb(_) => Self::Reverb,
        }
    }

    pub fn default_effect(self) -> InsertEffect {
        match self {
            Self::Waveshaper => InsertEffect::Waveshaper(Waveshaper::default()),
            Self::Delay => InsertEffect::Delay(Delay::default()),
            Self::Bitcrush => InsertEffect::Bitcrush(Bitcrush::default()),
            Self::Equalizer => InsertEffect::Equalizer(Equalizer::default()),
            Self::Compressor => InsertEffect::Compressor(Compressor::default()),
            Self::Chorus => InsertEffect::Chorus(Chorus::default()),
            Self::Flanger => InsertEffect::Flanger(Flanger::default()),
            Self::Reverb => InsertEffect::Reverb(Reverb::default()),
        }
    }
}

/// A list of every effect and none, named `name`, whose open list is named `menu`. Says
/// whether the effect changed.
pub fn optional_effect_selector(
    ui: &mut Ui,
    id: &'static str,
    effect: &mut Option<InsertEffect>,
    name: &str,
    menu: &str,
) -> bool {
    let mut selected = effect.as_ref().map(EffectType::of);
    ComboBox::from_id_salt(id)
        .selected_text(selected.map_or(speech::NO_EFFECT, EffectType::label))
        .show_list(ui, name, menu, |ui| {
            ui.list_value(&mut selected, None, speech::NO_EFFECT);
            for kind in EffectType::ALL {
                ui.list_value(&mut selected, Some(kind), kind.label());
            }
        });
    let selected_type = effect.as_ref().map(EffectType::of);
    if selected != selected_type {
        *effect = selected.map(EffectType::default_effect);
        return true;
    }
    false
}

/// An effect's controls, named for `place`, where they are drawn.
pub fn effect_controls(ui: &mut Ui, effect: &mut InsertEffect, place: EffectPlace) {
    let name = |control| speech::effect_control_name(place, control);
    controls::owner(ui, EffectType::of(effect).label(), |ui| match effect {
        InsertEffect::Waveshaper(effect) => waveshaper_controls(ui, effect, place),
        InsertEffect::Delay(effect) => delay_controls(ui, effect, place),
        InsertEffect::Bitcrush(effect) => {
            ui.horizontal_wrapped(|ui| {
                ui.add(Knob::new(
                    &mut effect.bits,
                    1..=16,
                    "bits",
                    "BITS",
                    &name(EffectControl::Bits),
                ));
                ui.add(Knob::new(
                    &mut effect.downsample,
                    1..=64,
                    "downsample",
                    "DOWNSAMPLE",
                    &name(EffectControl::Downsample),
                ));
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    &name(EffectControl::WetMix),
                ));
            });
        }
        InsertEffect::Equalizer(effect) => {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    Knob::new(
                        &mut effect.low_gain_db,
                        -24.0..=24.0,
                        "low_gain_db",
                        "LOW",
                        &name(EffectControl::LowGain),
                    )
                    .unit(Unit::Decibels)
                    .step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.mid_gain_db,
                        -24.0..=24.0,
                        "mid_gain_db",
                        "MID",
                        &name(EffectControl::MidGain),
                    )
                    .unit(Unit::Decibels)
                    .step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.high_gain_db,
                        -24.0..=24.0,
                        "high_gain_db",
                        "HIGH",
                        &name(EffectControl::HighGain),
                    )
                    .unit(Unit::Decibels)
                    .step(0.1),
                );
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    &name(EffectControl::WetMix),
                ));
            });
        }
        InsertEffect::Compressor(effect) => {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    Knob::new(
                        &mut effect.threshold_db,
                        -60.0..=0.0,
                        "threshold_db",
                        "THRESHOLD",
                        &name(EffectControl::Threshold),
                    )
                    .unit(Unit::Decibels)
                    .step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.ratio,
                        1.0..=20.0,
                        "ratio",
                        "RATIO",
                        &name(EffectControl::Ratio),
                    )
                    .step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.makeup_gain_db,
                        -12.0..=24.0,
                        "makeup_gain_db",
                        "MAKEUP",
                        &name(EffectControl::MakeupGain),
                    )
                    .unit(Unit::Decibels)
                    .step(0.1),
                );
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    &name(EffectControl::WetMix),
                ));
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    Knob::new(
                        &mut effect.attack_seconds,
                        0.000_1..=1.0,
                        "attack",
                        "ATTACK",
                        &name(EffectControl::CompressorAttack),
                    )
                    .unit(Unit::Seconds)
                    .step(0.0001)
                    .logarithmic(),
                );
                ui.add(
                    Knob::new(
                        &mut effect.release_seconds,
                        0.001..=2.0,
                        "release",
                        "RELEASE",
                        &name(EffectControl::CompressorRelease),
                    )
                    .unit(Unit::Seconds)
                    .step(0.001)
                    .logarithmic(),
                );
            });
        }
        InsertEffect::Chorus(effect) => modulation_controls(
            ui,
            place,
            &mut effect.rate_hz,
            &mut effect.depth_seconds,
            &mut effect.delay_seconds,
            &mut effect.feedback,
            &mut effect.mix,
        ),
        InsertEffect::Flanger(effect) => modulation_controls(
            ui,
            place,
            &mut effect.rate_hz,
            &mut effect.depth_seconds,
            &mut effect.delay_seconds,
            &mut effect.feedback,
            &mut effect.mix,
        ),
        InsertEffect::Reverb(effect) => {
            ui.horizontal_wrapped(|ui| {
                ui.add(Knob::new(
                    &mut effect.room_size,
                    0.0..=1.0,
                    "room_size",
                    "ROOM",
                    &name(EffectControl::RoomSize),
                ));
                ui.add(Knob::new(
                    &mut effect.damping,
                    0.0..=1.0,
                    "damping",
                    "DAMPING",
                    &name(EffectControl::Damping),
                ));
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    &name(EffectControl::WetMix),
                ));
            });
        }
    });
}

pub fn waveshaper_controls(ui: &mut Ui, effect: &mut Waveshaper, place: EffectPlace) {
    let name = |control| speech::effect_control_name(place, control);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            Knob::new(
                &mut effect.drive,
                1.0..=32.0,
                "drive",
                "DRIVE",
                &name(EffectControl::Drive),
            )
            .step(0.1),
        );
        ui.add(Knob::new(
            &mut effect.contour,
            -1.0..=1.0,
            "contour",
            "CONTOUR",
            &name(EffectControl::Contour),
        ));
        ui.add(Knob::new(
            &mut effect.level,
            0.0..=1.0,
            "level",
            "LEVEL",
            &name(EffectControl::Level),
        ));
    });
}

pub fn delay_controls(ui: &mut Ui, effect: &mut Delay, place: EffectPlace) {
    let name = |control| speech::effect_control_name(place, control);
    let mut beat_sync = effect.beats_per_cycle.is_some();
    if controls::switch(
        ui,
        "delay-beat-sync",
        &mut beat_sync,
        "SYNC",
        &name(EffectControl::BeatSync),
    )
    .changed()
    {
        effect.beats_per_cycle = beat_sync.then_some(1.0);
    }
    ui.horizontal_wrapped(|ui| {
        if let Some(beats) = &mut effect.beats_per_cycle {
            ui.add(
                Knob::new(
                    beats,
                    0.001..=64.0,
                    "delay-beats",
                    "BEATS",
                    &name(EffectControl::DelayCycle),
                )
                .unit(Unit::Beats)
                .step(0.125),
            );
        }
        let time_name = name(EffectControl::DelayTime);
        let time = Knob::new(
            &mut effect.time_seconds,
            0.001..=2.0,
            "delay-time",
            "TIME",
            &time_name,
        )
        .unit(Unit::Seconds)
        .step(0.001)
        .logarithmic();
        if matches!(place, EffectPlace::Patch { .. }) {
            let refused = beat_sync.then_some(Unavailable::FollowsTheBeat);
            controls::unavailable_while(ui, refused, |ui| ui.add(time));
        } else {
            ui.add_enabled(!beat_sync, time);
        }
        ui.add(Knob::new(
            &mut effect.feedback,
            0.0..=0.95,
            "feedback",
            "FEEDBACK",
            &name(EffectControl::Feedback),
        ));
        ui.add(Knob::new(
            &mut effect.mix,
            0.0..=1.0,
            "mix",
            "MIX",
            &name(EffectControl::WetMix),
        ));
    });
    ui.horizontal(|ui| {
        ui.label(speech::DELAY_MODE_CAPTION);
        ComboBox::from_id_salt("delay-mode")
            .selected_text(speech::delay_mode_name(effect.mode))
            .show_list(
                ui,
                &name(EffectControl::DelayMode),
                &speech::delay_modes_menu(place),
                |ui| {
                    for mode in [DelayMode::Mono, DelayMode::StereoCross, DelayMode::PingPong] {
                        ui.list_value(&mut effect.mode, mode, speech::delay_mode_name(mode));
                    }
                },
            );
    });
    if effect.mode != DelayMode::Mono {
        ui.add(Knob::new(
            &mut effect.right_time_ratio,
            0.05..=1.0,
            "right_time_ratio",
            "RATIO",
            &name(EffectControl::RightTimeRatio),
        ));
    }
}

fn modulation_controls(
    ui: &mut Ui,
    place: EffectPlace,
    rate_hz: &mut f32,
    depth_seconds: &mut f32,
    delay_seconds: &mut f32,
    feedback: &mut f32,
    mix: &mut f32,
) {
    let name = |control| speech::effect_control_name(place, control);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            Knob::new(
                rate_hz,
                0.01..=20.0,
                "rate_hz",
                "RATE",
                &name(EffectControl::ModulationRate),
            )
            .unit(Unit::Hertz)
            .step(0.01)
            .logarithmic(),
        );
        ui.add(
            Knob::new(
                depth_seconds,
                0.0..=0.03,
                "depth_seconds",
                "DEPTH",
                &name(EffectControl::ModulationDepth),
            )
            .unit(Unit::Seconds)
            .step(0.0001),
        );
        ui.add(
            Knob::new(
                delay_seconds,
                0.001..=0.1,
                "delay_seconds",
                "DELAY",
                &name(EffectControl::ModulationDelay),
            )
            .unit(Unit::Seconds)
            .step(0.0001),
        );
        ui.add(Knob::new(
            feedback,
            0.0..=0.95,
            "feedback",
            "FEEDBACK",
            &name(EffectControl::Feedback),
        ));
        ui.add(Knob::new(
            mix,
            0.0..=1.0,
            "mix",
            "MIX",
            &name(EffectControl::WetMix),
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_selectable_effect_has_valid_defaults_and_a_stable_type() {
        for kind in EffectType::ALL {
            let effect = kind.default_effect();
            effect.validate().unwrap();
            assert_eq!(EffectType::of(&effect), kind);
        }
    }
}

#[cfg(test)]
#[path = "controls/effect_tests.rs"]
mod hardware_tests;
