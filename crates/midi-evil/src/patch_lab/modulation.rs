//! The Modulation page: the auxiliary envelopes and the LFOs.

use super::voice::{envelope_plot, show_envelope_controls};
use super::*;

const LFO_LIMIT: usize = 8;

pub(super) fn show_motion(ui: &mut Ui, patch: &mut Patch, commands: &mut Commands) {
    ui.heading("Auxiliary envelopes / matrix");
    let lfo_count = patch.lfo_count();
    show_auxiliary_envelope(ui, 0, lfo_count, &mut patch.aux_envelope);
    ui.add_space(6.0);
    show_auxiliary_envelope(ui, 1, lfo_count, &mut patch.aux_envelope_2);

    ui.heading("LFO modulation");
    let mut remove = None;
    for index in 0..lfo_count {
        let owner = Owner::Lfo(index);
        fold(
            ui,
            ("lfo", index),
            speech::owner_name(owner),
            false,
            commands.goes_to(&[Stop::LfoDestination(index), Stop::RemoveLfo(index)]),
            |ui| {
                controls::owner(ui, ("lfo", index), |ui| {
                    if let Some(lfo) = patch.lfo_mut(index) {
                        show_lfo(ui, lfo, index, lfo_count, commands);
                    }
                    let name = speech::remove(owner);
                    let (button, pressed) =
                        controls::command(ui, "remove", None, egui::Button::new(&name), &name);
                    commands.arrive(Stop::RemoveLfo(index), &button);
                    if pressed {
                        remove = Some(index);
                    }
                });
            },
        );
    }
    let refused = (lfo_count >= LFO_LIMIT).then_some(Unavailable::AllLfosInUse);
    let (button, pressed) = controls::command(
        ui,
        "add-lfo",
        refused,
        egui::Button::new(speech::ADD_LFO),
        speech::ADD_LFO,
    );
    commands.arrive(Stop::AddLfo, &button);
    if pressed {
        patch.add_lfo();
        commands.say(speech::added(Owner::Lfo(lfo_count), lfo_count + 1));
        commands.go(Stop::LfoDestination(lfo_count));
    }
    if let Some(index) = remove {
        let routes = |patch: &Patch| {
            patch
                .performance
                .as_ref()
                .map_or(0, |patchbay| patchbay.routes.len())
        };
        let routes_before = routes(patch);
        patch.remove_lfo(index);
        let left = patch.lfo_count();
        commands.say(speech::lfo_removed(
            index,
            left,
            routes_before - routes(patch),
        ));
        commands.go_on_removing(index, left, Stop::RemoveLfo, Stop::AddLfo);
    }
}

/// The list that chooses which LFO an envelope or another LFO moves.
fn target_list(
    ui: &mut Ui,
    owner: Owner,
    target: &mut Option<usize>,
    offered: impl Iterator<Item = usize>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Target LFO");
        ComboBox::from_id_salt(("target-lfo", speech::owner_name(owner)))
            .selected_text(speech::target_lfo(*target))
            .show_list(
                ui,
                &control_name(owner, "target LFO"),
                &control_name(owner, "target LFOs"),
                |ui| {
                    for index in offered {
                        ui.list_value(target, Some(index), speech::target_lfo(Some(index)));
                    }
                },
            );
    });
}

fn show_auxiliary_envelope(
    ui: &mut Ui,
    index: usize,
    lfo_count: usize,
    slot: &mut Option<AuxEnvelope>,
) {
    let owner = Owner::AuxiliaryEnvelope(index);
    let title = speech::owner_name(owner);
    ui.heading(&title);
    let mut enabled = slot.is_some();
    if controls::switch(
        ui,
        ("aux-envelope-enable", index),
        &mut enabled,
        "AUX ADSR",
        &title,
    )
    .changed()
    {
        *slot = enabled.then_some(AuxEnvelope::default());
    }
    let Some(aux) = slot else {
        return;
    };
    envelope_plot(ui, &aux.envelope, false);
    show_envelope_controls(ui, &mut aux.envelope, owner);
    ui.label("Signed depths add to existing envelopes and LFO modulation");
    controls::owner(ui, ("aux-envelope", index), |ui| {
        let width = rail_width(ui);
        for (depth, most, unit, step, caption, words) in [
            (
                &mut aux.amplitude_depth,
                1.0,
                Unit::Percent,
                0.01,
                "AMPLITUDE",
                "amplitude depth",
            ),
            (
                &mut aux.pitch_depth_cents,
                2_400.0,
                Unit::Cents,
                1.0,
                "PITCH",
                "pitch depth",
            ),
            (
                &mut aux.pulse_width_depth,
                0.99,
                Unit::Percent,
                0.01,
                "PULSE WIDTH",
                "pulse width depth",
            ),
            (
                &mut aux.sync_ratio_depth,
                16.0,
                Unit::None,
                0.1,
                "SYNC RATIO",
                "sync ratio depth",
            ),
            (
                &mut aux.filter_cutoff_depth_octaves,
                12.0,
                Unit::Octaves,
                0.1,
                "CUTOFF",
                "filter cutoff depth",
            ),
            (
                &mut aux.filter_resonance_depth,
                1.0,
                Unit::Percent,
                0.01,
                "RESONANCE",
                "filter resonance depth",
            ),
            (
                &mut aux.oscillator_mix_depth,
                1.0,
                Unit::Percent,
                0.01,
                "A/B MIX",
                "oscillator mix depth",
            ),
        ] {
            depth_rail(ui, depth, most, unit, step, caption, owner, words, width);
        }
        let refused = (lfo_count == 0).then_some(Unavailable::NoLfo);
        controls::unavailable_while(ui, refused, |ui| {
            if depth_rail(
                ui,
                &mut aux.lfo_rate_depth,
                4.0,
                Unit::None,
                0.1,
                "LFO RATE",
                owner,
                "LFO rate depth",
                width,
            )
            .changed()
            {
                // A depth moves nothing until it has an LFO to move.
                aux.target_lfo.get_or_insert(0);
            }
            target_list(ui, owner, &mut aux.target_lfo, 0..lfo_count);
        });
    });
}

/// A signed depth, as far one way as the other.
#[allow(clippy::too_many_arguments)]
fn depth_rail(
    ui: &mut Ui,
    depth: &mut f32,
    most: f32,
    unit: Unit,
    step: f64,
    caption: &str,
    owner: Owner,
    words: &'static str,
    width: f32,
) -> egui::Response {
    ui.add(
        Rail::new(
            depth,
            -most..=most,
            words,
            caption,
            &control_name(owner, words),
            width,
        )
        .unit(unit)
        .step(step),
    )
}

fn show_lfo(ui: &mut Ui, lfo: &mut Lfo, index: usize, lfo_count: usize, commands: &mut Commands) {
    let owner = Owner::Lfo(index);
    let name = |control: &str| control_name(owner, control);
    ui.horizontal_wrapped(|ui| {
        let list = ComboBox::from_id_salt(("lfo-destination", index))
            .selected_text(speech::lfo_destination(lfo.destination))
            .show_list(ui, &name("destination"), &name("destinations"), |ui| {
                for destination in [
                    LfoDestination::Pitch,
                    LfoDestination::PulseWidth,
                    LfoDestination::SyncRatio,
                    LfoDestination::FilterCutoff,
                    LfoDestination::FilterResonance,
                    LfoDestination::OscillatorMix,
                    LfoDestination::Amplitude,
                ] {
                    ui.list_value(
                        &mut lfo.destination,
                        destination,
                        speech::lfo_destination(destination),
                    );
                }
                let refused = (lfo_count < 2).then_some(Unavailable::NoOtherLfo);
                controls::unavailable_while(ui, refused, |ui| {
                    if ui
                        .list_value(
                            &mut lfo.destination,
                            LfoDestination::LfoRate,
                            speech::lfo_destination(LfoDestination::LfoRate),
                        )
                        .changed()
                    {
                        lfo.target_lfo = (0..lfo_count).find(|target| *target != index);
                    }
                });
            });
        commands.arrive(Stop::LfoDestination(index), &list.response);
        ComboBox::from_id_salt(("lfo-waveform", index))
            .selected_text(speech::lfo_waveform(lfo.waveform))
            .show_list(ui, &name("waveform"), &name("waveforms"), |ui| {
                for waveform in [
                    LfoWaveform::Sine,
                    LfoWaveform::SawDown,
                    LfoWaveform::SawUp,
                    LfoWaveform::Triangle,
                    LfoWaveform::Square,
                    LfoWaveform::RandomStep,
                    LfoWaveform::RandomRamp,
                ] {
                    ui.list_value(&mut lfo.waveform, waveform, speech::lfo_waveform(waveform));
                }
            });
        ComboBox::from_id_salt(("lfo-phase-sync", index))
            .selected_text(speech::lfo_phase_sync(lfo.phase_sync))
            .show_list(ui, &name("phase sync"), &name("phase syncs"), |ui| {
                for sync in [LfoPhaseSync::Off, LfoPhaseSync::Key, LfoPhaseSync::Beat] {
                    if ui
                        .list_value(&mut lfo.phase_sync, sync, speech::lfo_phase_sync(sync))
                        .changed()
                    {
                        match sync {
                            LfoPhaseSync::Off => lfo.beats_per_cycle = None,
                            LfoPhaseSync::Key => {}
                            LfoPhaseSync::Beat => {
                                lfo.beats_per_cycle.get_or_insert(1.0);
                            }
                        }
                    }
                }
            });
    });
    let width = rail_width(ui);
    if lfo.phase_sync != LfoPhaseSync::Beat {
        let mut synced = lfo.beats_per_cycle.is_some();
        if controls::switch(ui, "tempo-sync", &mut synced, "SYNC", &name("tempo sync")).changed() {
            lfo.beats_per_cycle = synced.then_some(1.0);
        }
    }
    let follows_the_beat = lfo.beats_per_cycle.is_some();
    if let Some(beats) = &mut lfo.beats_per_cycle {
        ui.add(
            Rail::new(
                beats,
                0.001..=64.0,
                "beats-in-a-cycle",
                "BEATS",
                &name("beats in a cycle"),
                width,
            )
            .unit(Unit::Beats)
            .step(0.125),
        );
    }
    let refused = follows_the_beat.then_some(Unavailable::FollowsTheBeat);
    controls::unavailable_while(ui, refused, |ui| {
        ui.add(
            Rail::new(
                &mut lfo.rate_hz,
                0.0..=100.0,
                "rate",
                "RATE",
                &name("rate"),
                width,
            )
            .unit(Unit::Hertz)
            .step(0.01)
            .logarithmic_from(0.01),
        );
    });
    ui.add(
        Rail::new(
            &mut lfo.fade_in_seconds,
            0.0..=60.0,
            "fade-in",
            "FADE-IN",
            &name("fade-in"),
            width,
        )
        .unit(Unit::Seconds)
        .step(MILLISECOND)
        .logarithmic_from(MILLISECOND),
    )
    .on_hover_text("Fade this LFO in after each note starts; zero is immediate");
    let (depth, most, unit, step, caption, words) = match lfo.destination {
        LfoDestination::Pitch => (
            &mut lfo.depth_cents,
            2_400.0,
            Unit::Cents,
            1.0,
            "PITCH",
            "pitch depth",
        ),
        LfoDestination::PulseWidth => (
            &mut lfo.pulse_width_depth,
            0.99,
            Unit::Percent,
            0.01,
            "PULSE WIDTH",
            "pulse width depth",
        ),
        LfoDestination::SyncRatio => (
            &mut lfo.sync_ratio_depth,
            16.0,
            Unit::None,
            0.1,
            "SYNC RATIO",
            "sync ratio depth",
        ),
        LfoDestination::FilterCutoff => (
            &mut lfo.filter_cutoff_depth,
            12.0,
            Unit::Octaves,
            0.1,
            "CUTOFF",
            "filter cutoff depth",
        ),
        LfoDestination::FilterResonance => (
            &mut lfo.filter_resonance_depth,
            1.0,
            Unit::Percent,
            0.01,
            "RESONANCE",
            "filter resonance depth",
        ),
        LfoDestination::OscillatorMix => (
            &mut lfo.oscillator_mix_depth,
            1.0,
            Unit::Percent,
            0.01,
            "A/B MIX",
            "oscillator mix depth",
        ),
        LfoDestination::Amplitude => (
            &mut lfo.amplitude_depth,
            1.0,
            Unit::Percent,
            0.01,
            "AMPLITUDE",
            "amplitude depth",
        ),
        LfoDestination::LfoRate => (
            &mut lfo.lfo_rate_depth,
            4.0,
            Unit::None,
            0.1,
            "LFO RATE",
            "LFO rate depth",
        ),
    };
    depth_rail(ui, depth, most, unit, step, caption, owner, words, width);
    match lfo.destination {
        LfoDestination::Amplitude => {
            ui.add(
                Rail::new(
                    &mut lfo.amplitude_transition_seconds,
                    0.0..=0.1,
                    "smoothing",
                    "SMOOTHING",
                    &name("amplitude smoothing"),
                    width,
                )
                .unit(Unit::Seconds)
                .step(MILLISECOND),
            )
            .on_hover_text("Smooth amplitude transitions; zero keeps the original LFO shape");
        }
        LfoDestination::LfoRate => {
            let others = (0..lfo_count).filter(|target| *target != index);
            target_list(ui, owner, &mut lfo.target_lfo, others);
        }
        _ => {}
    }
}
