//! The Voice & filter page: the oscillators, unison, glide and accent, the modal partials, the
//! amplitude envelope and the filter; and what every page with an envelope draws one with.

use super::*;

const OSCILLATOR_LIMIT: usize = 8;
const PARTIAL_LIMIT: usize = 16;

fn show_performance(ui: &mut Ui, patch: &mut Patch) {
    ui.heading("Velocity, glide & accent");
    let width = rail_width(ui);
    let name = |control: &str| control_name(Owner::Voice, control);
    ui.add(
        Rail::new(
            &mut patch.velocity_exponent,
            0.0..=4.0,
            "velocity-response",
            "VELOCITY",
            &name("velocity response"),
            width,
        )
        .step(0.05)
        .help("1 is linear; higher values make soft notes quieter."),
    );
    ui.add(
        Rail::new(
            &mut patch.velocity_filter_octaves,
            -4.0..=4.0,
            "velocity-cutoff",
            "VEL → CUTOFF",
            &name("velocity to filter cutoff"),
            width,
        )
        .unit(Unit::Octaves)
        .step(0.1),
    );
    ui.add(
        Rail::new(
            &mut patch.glide_seconds,
            0.0..=60.0,
            "glide",
            "GLIDE",
            &name("glide"),
            width,
        )
        .unit(Unit::Seconds)
        .step(MILLISECOND)
        .logarithmic_from(MILLISECOND),
    );
    ui.add(
        Rail::new(
            &mut patch.accent_velocity_threshold,
            0..=127,
            "accent-threshold",
            "ACCENT FROM",
            &name("accent from velocity"),
            width,
        )
        .help("Notes this hard or harder are brightened and boosted. Zero turns accent off."),
    );
    ui.add(
        Rail::new(
            &mut patch.accent_filter_octaves,
            -12.0..=12.0,
            "accent-cutoff",
            "ACCENT → CUTOFF",
            &name("accent to filter cutoff"),
            width,
        )
        .unit(Unit::Octaves)
        .step(0.1),
    );
    ui.add(
        Rail::new(
            &mut patch.accent_gain,
            0.0..=1.0,
            "accent-gain",
            "ACCENT GAIN",
            &name("accent gain"),
            width,
        )
        .unit(Unit::Percent),
    );
}

fn show_modal_partials(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    let count = patch.modal_partials.len();
    let opens = commands.goes_to(&[Stop::AddPartial])
        || (0..count).any(|index| {
            commands.goes_to(&[Stop::PartialRatio(index), Stop::RemovePartial(index)])
        });
    fold(
        ui,
        "modal-partials",
        format!("Modal partials ({count})"),
        false,
        opens,
        |ui| {
            controls::switch(
                ui,
                "modal-one-shot",
                &mut patch.modal_one_shot,
                "RING OUT",
                "Partials ring out after the note is let go",
            );
            ui.label(
                "Inharmonic, decaying tones for bells and mallets. Ratios follow the note pitch.",
            );
            let mut remove = None;
            for (index, partial) in patch.modal_partials.iter_mut().enumerate() {
                let owner = Owner::Partial(index);
                controls::owner(ui, ("partial", index), |ui| {
                    ui.separator();
                    let width = rail_width(ui);
                    theme::label(ui, speech::owner_name(owner));
                    let ratio = ui.add(
                        Rail::new(
                            &mut partial.ratio,
                            0.01..=64.0,
                            "ratio",
                            "RATIO",
                            &control_name(owner, "ratio"),
                            width,
                        )
                        .step(0.01),
                    );
                    commands.arrive(Stop::PartialRatio(index), &ratio);
                    ui.add(
                        Rail::new(
                            &mut partial.amplitude,
                            0.0..=1.0,
                            "level",
                            "LEVEL",
                            &control_name(owner, "level"),
                            width,
                        )
                        .unit(Unit::Percent),
                    );
                    ui.add(
                        Rail::new(
                            &mut partial.decay_seconds,
                            0.001..=60.0,
                            "decay",
                            "DECAY",
                            &control_name(owner, "decay"),
                            width,
                        )
                        .unit(Unit::Seconds)
                        .step(MILLISECOND)
                        .logarithmic_from(MILLISECOND),
                    );
                    ui.add(
                        Rail::new(
                            &mut partial.pitch_gain_per_octave,
                            -2.0..=2.0,
                            "gain-per-octave",
                            "GAIN / OCTAVE",
                            &control_name(owner, "gain per octave"),
                            width,
                        )
                        .step(0.01),
                    );
                    let name = speech::remove(owner);
                    let (button, pressed) =
                        controls::command(ui, "remove", None, egui::Button::new(&name), &name);
                    commands.arrive(Stop::RemovePartial(index), &button);
                    if pressed {
                        remove = Some(index);
                    }
                });
            }
            if let Some(index) = remove {
                patch.modal_partials.remove(index);
                let left = patch.modal_partials.len();
                commands.say(speech::removed(Owner::Partial(index), left));
                commands.go_on_removing(index, left, Stop::RemovePartial, Stop::AddPartial);
            }
            let refused = (count >= PARTIAL_LIMIT).then_some(Unavailable::AllPartialsInUse);
            let (button, pressed) = controls::command(
                ui,
                "add-partial",
                refused,
                egui::Button::new(speech::ADD_PARTIAL),
                speech::ADD_PARTIAL,
            );
            commands.arrive(Stop::AddPartial, &button);
            if pressed {
                patch.modal_partials.push(Default::default());
                commands.say(speech::added(Owner::Partial(count), count + 1));
                commands.go(Stop::PartialRatio(count));
            }
        },
    );
}

/// How many notes sound at once and how the oscillators are put together.
fn show_voice_mode(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Voice mode");
        ComboBox::from_id_salt("voice_mode")
            .selected_text(speech::voice_mode(patch.voice_mode))
            .show_list(ui, "Voice mode", "Voice modes", |ui| {
                for mode in [VoiceMode::Poly, VoiceMode::Mono, VoiceMode::Legato] {
                    ui.list_value(&mut patch.voice_mode, mode, speech::voice_mode(mode));
                }
            });
        if patch.voice_mode == VoiceMode::Poly {
            let mut limited = patch.polyphony.is_some();
            if controls::switch(
                ui,
                "limit-polyphony",
                &mut limited,
                "POLY LIMIT",
                &control_name(Owner::Voice, "count is limited"),
            )
            .explained(
                "When limited, repeated pitches replace earlier voices. Otherwise pitches render \
                 independently, with 32 live voices.",
            )
            .changed()
            {
                patch.polyphony = limited.then_some(32);
            }
            if let Some(voices) = &mut patch.polyphony {
                ui.add(Rail::new(
                    voices,
                    1..=32,
                    "polyphony",
                    "VOICES",
                    &control_name(Owner::Voice, "limit"),
                    190.0,
                ));
            }
        }
        const CAPTION: &str = "Osc A/B mode";
        let mut mode = patch.effective_oscillator_mode();
        let previous_mode = mode;
        /// The caption and its box, which go to the next row together.
        const BOTH: f32 = 210.0;
        if ui.available_size_before_wrap().x < BOTH {
            ui.end_row();
        }
        ui.horizontal(|ui| {
            ui.label(CAPTION);
            ComboBox::from_id_salt("oscillator_mode")
                .selected_text(speech::oscillator_mode(mode))
                .show_list(ui, "Osc A/B mode", "Osc A/B modes", |ui| {
                    for value in [
                        OscillatorMode::Mix,
                        OscillatorMode::Sync,
                        OscillatorMode::Ring,
                        OscillatorMode::Ring2,
                    ] {
                        ui.list_value(&mut mode, value, speech::oscillator_mode(value));
                    }
                });
        });
        if mode != previous_mode {
            patch.oscillator_mode = mode;
            patch.sync =
                (mode == OscillatorMode::Sync).then(|| patch.sync.clone().unwrap_or_default());
            if mode != OscillatorMode::Mix && patch.oscillators.len() < 2 {
                patch.oscillators.push(Default::default());
                commands.say(speech::added(Owner::Oscillator(1), 2));
            }
        }
    });
}

fn show_oscillator(
    ui: &mut Ui,
    oscillator: &mut Oscillator,
    index: usize,
    highest_frequency: f32,
    another_samples: bool,
    commands: &mut Commands,
) {
    let owner = Owner::Oscillator(index);
    let name = |control: &str| control_name(owner, control);
    controls::owner(ui, ("oscillator", index), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Waveform");
            let list = ComboBox::from_id_salt(("waveform", index))
                .selected_text(speech::waveform(oscillator.waveform))
                .show_list(ui, &name("waveform"), &name("waveforms"), |ui| {
                    let sampled =
                        oscillator.sample.is_some() || !oscillator.sample_zones.is_empty();
                    let offered = Waveform::BASIC
                        .into_iter()
                        .chain([Waveform::SquareNaive])
                        .chain((sampled && !another_samples).then_some(Waveform::Sample));
                    for waveform in offered {
                        ui.list_value(
                            &mut oscillator.waveform,
                            waveform,
                            speech::waveform(waveform),
                        );
                    }
                });
            commands.arrive(Stop::OscillatorWaveform(index), &list.response);
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                Knob::new(
                    &mut oscillator.amplitude,
                    0.0..=1.0,
                    "amplitude",
                    "LEVEL",
                    &name("level"),
                )
                .unit(Unit::Percent),
            );
            for (frequency, id, caption, words) in [
                (
                    &mut oscillator.start_frequency_hz,
                    "start-frequency",
                    "START",
                    "start frequency",
                ),
                (
                    &mut oscillator.end_frequency_hz,
                    "end-frequency",
                    "END",
                    "end frequency",
                ),
            ] {
                ui.add(
                    Knob::new(
                        frequency,
                        0.01..=highest_frequency,
                        id,
                        caption,
                        &name(words),
                    )
                    .unit(Unit::Hertz)
                    .step(1.0)
                    .logarithmic(),
                );
            }
            ui.add(
                Knob::new(
                    &mut oscillator.detune_cents,
                    -2_400.0..=2_400.0,
                    "detune",
                    "DETUNE",
                    &name("detune"),
                )
                .unit(Unit::Cents)
                .step(1.0),
            );
            if matches!(
                oscillator.waveform,
                Waveform::Square | Waveform::SquareNaive
            ) {
                ui.add(
                    Knob::new(
                        &mut oscillator.pulse_width,
                        0.01..=0.99,
                        "pulse-width",
                        "WIDTH",
                        &name("pulse width"),
                    )
                    .unit(Unit::Percent),
                );
            }
        });
    });
    if oscillator.waveform == Waveform::Sample {
        ui.label("Edit audio, playback bounds and key zones in Samples.");
    }
}

fn add_and_remove_oscillators(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    ui.horizontal_wrapped(|ui| {
        let count = patch.oscillators.len();
        let refused = (count >= OSCILLATOR_LIMIT).then_some(Unavailable::AllOscillatorsInUse);
        let (_, add) = controls::command(
            ui,
            "add-oscillator",
            refused,
            egui::Button::new(speech::ADD_OSCILLATOR),
            speech::ADD_OSCILLATOR,
        );
        // Only the last can go, so its button is the one before's once it has: it keeps the focus.
        let last = Owner::Oscillator(count.saturating_sub(1));
        let rings = matches!(
            patch.effective_oscillator_mode(),
            OscillatorMode::Ring | OscillatorMode::Ring2
        );
        let refused = if count <= 1 {
            Some(Unavailable::OnlyOneOscillator)
        } else {
            (rings && count == 2).then_some(Unavailable::RingNeedsTwoOscillators)
        };
        let name = speech::remove(last);
        let (_, remove) = controls::command(
            ui,
            "remove-oscillator",
            refused,
            egui::Button::new(&name),
            &name,
        );
        if add {
            patch.oscillators.push(Default::default());
            commands.say(speech::added(Owner::Oscillator(count), count + 1));
            commands.go(Stop::OscillatorWaveform(count));
        }
        if remove {
            patch.oscillators.pop();
            commands.say(speech::removed(last, count - 1));
        }
    });
}

pub(super) fn show_voice(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    show_voice_mode(ui, patch, commands);
    ui.heading("Oscillators");
    let sampled = sample_oscillator(patch);
    let highest_frequency = patch.sample_rate as f32 * 0.49;
    for (index, oscillator) in patch.oscillators.iter_mut().enumerate() {
        fold(
            ui,
            ("oscillator", index),
            speech::oscillator(index),
            true,
            commands.goes_to(&[Stop::OscillatorWaveform(index)]),
            |ui| {
                show_oscillator(
                    ui,
                    oscillator,
                    index,
                    highest_frequency,
                    sampled.is_some_and(|sampled| sampled != index),
                    commands,
                );
            },
        );
    }
    add_and_remove_oscillators(ui, patch, commands);

    if patch.uses_sync() {
        // A patch may sync without saying how. A route to the ratio plays only once the settings
        // are written, which can change its sound, so writing them here is an edit like another.
        show_sync(
            ui,
            &mut patch.oscillators,
            patch.sync.get_or_insert_with(Default::default),
        );
    }

    ui.heading("Unison");
    let mut unison_enabled = patch.unison.is_some();
    if controls::switch(ui, "enable-unison", &mut unison_enabled, "UNISON", "Unison").changed() {
        patch.unison = unison_enabled.then(Default::default);
    }
    if let Some(unison) = &mut patch.unison {
        ui.horizontal_wrapped(|ui| {
            ui.add(Knob::new(
                &mut unison.voices,
                1..=8,
                "unison-voices",
                "VOICES",
                &control_name(Owner::Unison, "voices"),
            ));
            ui.add(
                Knob::new(
                    &mut unison.detune_cents,
                    0.0..=100.0,
                    "unison-detune",
                    "DETUNE",
                    &control_name(Owner::Unison, "detune"),
                )
                .unit(Unit::Cents)
                .step(1.0),
            );
        });
    }
    show_performance(ui, patch);
    show_modal_partials(ui, patch, commands);
}

fn show_sync(ui: &mut Ui, oscillators: &mut [Oscillator], sync: &mut evil_synth::OscillatorSync) {
    ui.heading("Oscillator sync");
    if let [master, _, ..] = oscillators {
        let mut master_sounds = master.amplitude > 0.0;
        if controls::switch(
            ui,
            "sync-master-sounds",
            &mut master_sounds,
            "OSC A SOUNDS",
            &control_name(Owner::Sync, "Osc A master sounds"),
        )
        .explained(
            "With two or more oscillators, Osc A resets Osc B and also mixes at Osc A level; \
             turn off to zero Osc A level for silent-master hard sync",
        )
        .changed()
        {
            master.amplitude = if master_sounds { 0.5 } else { 0.0 };
        }
    } else {
        ui.label("Single oscillator: Osc A syncs to its own fundamental with no unsynced master.");
    }
    let width = rail_width(ui);
    ui.add(
        Rail::new(
            &mut sync.ratio,
            0.01..=16.0,
            "sync-ratio",
            "RATIO",
            &control_name(Owner::Sync, "ratio"),
            width,
        )
        .step(0.01),
    );
    controls::switch(
        ui,
        "octave-sync-modulation",
        &mut sync.modulation_octaves,
        "OCT SYNC",
        &control_name(Owner::Sync, "modulation counts in octaves"),
    );
    ui.add(
        Rail::new(
            &mut sync.dc_block_hz,
            0.0..=200.0,
            "sync-dc-block",
            "DC BLOCK",
            &control_name(Owner::Sync, "low cut"),
            width,
        )
        .unit(Unit::Hertz)
        .step(0.5)
        .explained(
            "High-pass filter per voice before the envelope to clean up collapsed sync waveforms; \
         zero disables it",
        ),
    );
}

fn show_filter(ui: &mut Ui, filter: &mut evil_synth::Filter, highest_frequency: f32) {
    let name = |control: &str| control_name(Owner::Filter, control);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            Knob::new(
                &mut filter.cutoff_hz,
                1.0..=highest_frequency,
                "filter-cutoff",
                "CUTOFF",
                &name("cutoff"),
            )
            .unit(Unit::Hertz)
            .step(1.0)
            .logarithmic_from(1.0),
        );
        ui.add(
            Knob::new(
                &mut filter.envelope_amount,
                -12.0..=12.0,
                "filter-envelope",
                "ENV",
                &name("envelope amount"),
            )
            .unit(Unit::Octaves)
            .step(1.0 / 12.0),
        );
        ui.add(
            Knob::new(
                &mut filter.resonance,
                0.0..=1.0,
                "filter-resonance",
                "RES",
                &name("resonance"),
            )
            .unit(Unit::Percent),
        );
        if filter.key_tracking {
            ui.add(
                Knob::new(
                    &mut filter.key_tracking_ratio,
                    0.0..=2.0,
                    "filter-tracking",
                    "TRACK",
                    &name("key tracking amount"),
                )
                .unit(Unit::Percent),
            );
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Mode");
        ComboBox::from_id_salt("filter-mode")
            .selected_text(speech::filter_mode(filter.mode))
            .show_list(ui, &name("mode"), &name("modes"), |ui| {
                for mode in [
                    FilterMode::LowPass,
                    FilterMode::BandPass,
                    FilterMode::HighPass,
                ] {
                    ui.list_value(&mut filter.mode, mode, speech::filter_mode(mode));
                }
            });
        ui.label("Slope");
        ComboBox::from_id_salt("filter-slope")
            .selected_text(speech::filter_slope(filter.stages))
            .show_list(ui, &name("slope"), &name("slopes"), |ui| {
                for stages in 1..=4 {
                    ui.list_value(&mut filter.stages, stages, speech::filter_slope(stages));
                }
            })
            .response
            .explained("Band-pass skirts are half the nominal slope.");
        controls::switch(
            ui,
            "track-keys",
            &mut filter.key_tracking,
            "KEY TRACK",
            &name("key tracking"),
        );
    });
}

pub(super) fn show_shape(ui: &mut Ui, patch: &mut Patch) {
    envelope_plot(ui, &patch.envelope, patch.invert_amp_envelope);
    theme::label(ui, "AMPLITUDE ENVELOPE");
    show_envelope_controls(ui, &mut patch.envelope, Owner::AmplitudeEnvelope);
    controls::switch(
        ui,
        "invert-amplitude-envelope",
        &mut patch.invert_amp_envelope,
        "INVERT",
        &control_name(Owner::AmplitudeEnvelope, "inverted"),
    );

    ui.heading("Filter");
    let mut filter_enabled = patch.filter.is_some();
    if controls::switch(ui, "enable-filter", &mut filter_enabled, "FILTER", "Filter").changed() {
        patch.filter = filter_enabled.then(Default::default);
    }
    let highest_frequency = patch.sample_rate as f32 * 0.49;
    if let Some(filter) = &mut patch.filter {
        show_filter(ui, filter, highest_frequency);
    }

    ui.heading("Filter envelope");
    let mut independent = patch.filter_envelope.is_some();
    if controls::switch(
        ui,
        "independent-filter-adsr",
        &mut independent,
        "OWN ADSR",
        &control_name(Owner::FilterEnvelope, "of its own"),
    )
    .changed()
    {
        patch.filter_envelope = independent.then(|| patch.envelope.clone());
    }
    if let Some(envelope) = &mut patch.filter_envelope {
        envelope_plot(ui, envelope, false);
        show_envelope_controls(ui, envelope, Owner::FilterEnvelope);
    } else {
        ui.label("Routed from the amplitude envelope");
    }
}

pub(super) fn show_envelope_controls(ui: &mut Ui, envelope: &mut Envelope, owner: Owner) {
    let time = |ui: &mut Ui, seconds: &mut f32, id: &str, caption: &str| {
        ui.add(
            Knob::new(seconds, 0.0..=60.0, id, caption, &control_name(owner, id))
                .unit(Unit::Seconds)
                .step(MILLISECOND)
                .logarithmic_from(MILLISECOND),
        );
    };
    controls::owner(ui, ("envelope", speech::owner_name(owner)), |ui| {
        ui.horizontal_wrapped(|ui| {
            time(ui, &mut envelope.attack_seconds, "attack", "ATTACK");
            time(ui, &mut envelope.decay_seconds, "decay", "DECAY");
            ui.add(
                Knob::new(
                    &mut envelope.sustain_level,
                    0.0..=1.0,
                    "sustain",
                    "SUSTAIN",
                    &control_name(owner, "sustain"),
                )
                .unit(Unit::Percent),
            );
            time(ui, &mut envelope.release_seconds, "release", "RELEASE");
        });
    });
}

/// The envelope drawn for the eye: each of its values is a control beside it, so it has no name
/// and takes no stop.
pub(super) fn envelope_plot(ui: &mut Ui, envelope: &Envelope, inverted: bool) {
    let (response, painter) =
        ui.allocate_painter(egui::vec2(ui.available_width(), 88.0), egui::Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, 3.0, theme::BACKGROUND);
    let plot = rect.shrink(12.0);
    let hold = 0.25;
    let total =
        (envelope.attack_seconds + envelope.decay_seconds + hold + envelope.release_seconds)
            .max(0.01);
    let point = |t: f32, level: f32| {
        egui::pos2(
            plot.left() + t / total * plot.width(),
            plot.bottom() - level * plot.height(),
        )
    };
    let sustain_at = envelope.attack_seconds + envelope.decay_seconds;
    let shape = |level| if inverted { 1.0 - level } else { level };
    let points = vec![
        point(0.0, shape(0.0)),
        point(envelope.attack_seconds, shape(1.0)),
        point(sustain_at, shape(envelope.sustain_level)),
        point(sustain_at + hold, shape(envelope.sustain_level)),
        point(total, shape(0.0)),
    ];
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(2.0, theme::IVORY),
    ));
    response.on_hover_text("Attack, decay, sustain and release; the sustain is drawn for 0.25 s");
}
