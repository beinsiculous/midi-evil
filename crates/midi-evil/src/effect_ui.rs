use crate::controls::{self, Knob, ListItems, ShowList};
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

pub fn optional_effect_selector(
    ui: &mut Ui,
    id: &'static str,
    name: &str,
    effect: &mut Option<InsertEffect>,
) {
    let mut selected = effect.as_ref().map(EffectType::of);
    ComboBox::from_id_salt(id)
        .selected_text(selected.map_or("None", EffectType::label))
        .show_list(ui, name, "Effects", |ui| {
            ui.list_value(&mut selected, None, "None");
            for kind in EffectType::ALL {
                ui.list_value(&mut selected, Some(kind), kind.label());
            }
        });
    let selected_type = effect.as_ref().map(EffectType::of);
    if selected != selected_type {
        *effect = selected.map(EffectType::default_effect);
    }
}

pub fn effect_controls(ui: &mut Ui, effect: &mut InsertEffect) {
    controls::owner(ui, EffectType::of(effect).label(), |ui| match effect {
        InsertEffect::Waveshaper(effect) => waveshaper_controls(ui, effect),
        InsertEffect::Delay(effect) => delay_controls(ui, effect),
        InsertEffect::Bitcrush(effect) => {
            ui.horizontal_wrapped(|ui| {
                ui.add(Knob::new(&mut effect.bits, 1..=16, "bits", "BITS", "Bits"));
                ui.add(Knob::new(
                    &mut effect.downsample,
                    1..=64,
                    "downsample",
                    "DOWNSAMPLE",
                    "Downsample",
                ));
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    "Wet mix",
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
                        "Low gain",
                    )
                    .unit("dB")
                    .step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.mid_gain_db,
                        -24.0..=24.0,
                        "mid_gain_db",
                        "MID",
                        "Mid gain",
                    )
                    .unit("dB")
                    .step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.high_gain_db,
                        -24.0..=24.0,
                        "high_gain_db",
                        "HIGH",
                        "High gain",
                    )
                    .unit("dB")
                    .step(0.1),
                );
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    "Wet mix",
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
                        "Threshold",
                    )
                    .unit("dB")
                    .step(0.1),
                );
                ui.add(
                    Knob::new(&mut effect.ratio, 1.0..=20.0, "ratio", "RATIO", "Ratio").step(0.1),
                );
                ui.add(
                    Knob::new(
                        &mut effect.makeup_gain_db,
                        -12.0..=24.0,
                        "makeup_gain_db",
                        "MAKEUP",
                        "Makeup gain",
                    )
                    .unit("dB")
                    .step(0.1),
                );
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    "Wet mix",
                ));
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    Knob::new(
                        &mut effect.attack_seconds,
                        0.000_1..=1.0,
                        "attack",
                        "ATTACK",
                        "Compressor attack",
                    )
                    .unit("s")
                    .step(0.0001)
                    .logarithmic(),
                );
                ui.add(
                    Knob::new(
                        &mut effect.release_seconds,
                        0.001..=2.0,
                        "release",
                        "RELEASE",
                        "Compressor release",
                    )
                    .unit("s")
                    .step(0.001)
                    .logarithmic(),
                );
            });
        }
        InsertEffect::Chorus(effect) => modulation_controls(
            ui,
            &mut effect.rate_hz,
            &mut effect.depth_seconds,
            &mut effect.delay_seconds,
            &mut effect.feedback,
            &mut effect.mix,
        ),
        InsertEffect::Flanger(effect) => modulation_controls(
            ui,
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
                    "Room size",
                ));
                ui.add(Knob::new(
                    &mut effect.damping,
                    0.0..=1.0,
                    "damping",
                    "DAMPING",
                    "Damping",
                ));
                ui.add(Knob::new(
                    &mut effect.mix,
                    0.0..=1.0,
                    "mix",
                    "MIX",
                    "Wet mix",
                ));
            });
        }
    });
}

pub fn waveshaper_controls(ui: &mut Ui, effect: &mut Waveshaper) {
    ui.horizontal_wrapped(|ui| {
        ui.add(Knob::new(&mut effect.drive, 1.0..=32.0, "drive", "DRIVE", "Drive").step(0.1));
        ui.add(Knob::new(
            &mut effect.contour,
            -1.0..=1.0,
            "contour",
            "CONTOUR",
            "Contour",
        ));
        ui.add(Knob::new(
            &mut effect.level,
            0.0..=1.0,
            "level",
            "LEVEL",
            "Level",
        ));
    });
}

pub fn delay_controls(ui: &mut Ui, effect: &mut Delay) {
    let mut beat_sync = effect.beats_per_cycle.is_some();
    if controls::switch(ui, "delay-beat-sync", &mut beat_sync, "SYNC", "Beat sync").changed() {
        effect.beats_per_cycle = beat_sync.then_some(1.0);
    }
    ui.horizontal_wrapped(|ui| {
        if let Some(beats) = &mut effect.beats_per_cycle {
            ui.add(
                Knob::new(beats, 0.001..=64.0, "delay-beats", "BEATS", "Delay cycle")
                    .unit("beats")
                    .step(0.125),
            );
        }
        ui.add_enabled(
            !beat_sync,
            Knob::new(
                &mut effect.time_seconds,
                0.001..=2.0,
                "delay-time",
                "TIME",
                "Delay time",
            )
            .unit("s")
            .step(0.001)
            .logarithmic(),
        );
        ui.add(Knob::new(
            &mut effect.feedback,
            0.0..=0.95,
            "feedback",
            "FEEDBACK",
            "Feedback",
        ));
        ui.add(Knob::new(
            &mut effect.mix,
            0.0..=1.0,
            "mix",
            "MIX",
            "Wet mix",
        ));
    });
    ComboBox::from_label("Delay mode")
        .selected_text(match effect.mode {
            DelayMode::Mono => "Mono / dual mono",
            DelayMode::StereoCross => "Stereo cross",
            DelayMode::PingPong => "Ping-pong",
        })
        .show_list(ui, "Delay mode", "Delay modes", |ui| {
            ui.list_value(&mut effect.mode, DelayMode::Mono, "Mono / dual mono");
            ui.list_value(&mut effect.mode, DelayMode::StereoCross, "Stereo cross");
            ui.list_value(&mut effect.mode, DelayMode::PingPong, "Ping-pong");
        });
    if effect.mode != DelayMode::Mono {
        ui.add(Knob::new(
            &mut effect.right_time_ratio,
            0.05..=1.0,
            "right_time_ratio",
            "RATIO",
            "Right time ratio",
        ));
    }
}

fn modulation_controls(
    ui: &mut Ui,
    rate_hz: &mut f32,
    depth_seconds: &mut f32,
    delay_seconds: &mut f32,
    feedback: &mut f32,
    mix: &mut f32,
) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            Knob::new(rate_hz, 0.01..=20.0, "rate_hz", "RATE", "Modulation rate")
                .unit("Hz")
                .step(0.01)
                .logarithmic(),
        );
        ui.add(
            Knob::new(
                depth_seconds,
                0.0..=0.03,
                "depth_seconds",
                "DEPTH",
                "Modulation depth",
            )
            .unit("s")
            .step(0.0001),
        );
        ui.add(
            Knob::new(
                delay_seconds,
                0.001..=0.1,
                "delay_seconds",
                "DELAY",
                "Modulation delay",
            )
            .unit("s")
            .step(0.0001),
        );
        ui.add(Knob::new(
            feedback,
            0.0..=0.95,
            "feedback",
            "FEEDBACK",
            "Feedback",
        ));
        ui.add(Knob::new(mix, 0.0..=1.0, "mix", "MIX", "Wet mix"));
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
