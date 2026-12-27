//! The Samples page: an oscillator's audio, its key zones and its slices.

use super::*;
use evil_synth::SampleData;

#[derive(Clone, Copy)]
pub(super) struct SliceControls {
    count: usize,
    low_key: u8,
    high_key: u8,
}

impl Default for SliceControls {
    fn default() -> Self {
        Self {
            count: 4,
            low_key: 0,
            high_key: 127,
        }
    }
}

/// The largest level of each sample drawn, the frame it is first reached in and its picture. A
/// sample is read for them once, and not in every frame it is drawn.
#[derive(Default)]
pub(super) struct Peaks(Vec<Peak>);

/// The most bars a picture has, however wide it is drawn.
const PICTURE_BARS: usize = 180;

struct Peak {
    samples: SampleData,
    right_samples: Option<SampleData>,
    loudest: Option<(f32, usize)>,
    /// The largest level under each bar, for the number of bars last drawn.
    bars: Vec<f32>,
    drawn: bool,
}

impl Peaks {
    fn of(&mut self, sample: &SampleOscillator) -> &mut Peak {
        let same = |peak: &Peak| {
            peak.samples.is_shared_with(&sample.samples)
                && match (&peak.right_samples, &sample.right_samples) {
                    (Some(peak), Some(sample)) => peak.is_shared_with(sample),
                    (None, None) => true,
                    _ => false,
                }
        };
        if let Some(place) = self.0.iter().position(same) {
            let peak = &mut self.0[place];
            peak.drawn = true;
            return peak;
        }
        let right = sample.right_samples.as_deref().unwrap_or_default();
        let mut loudest = (0.0_f32, 0);
        for channel in [&*sample.samples, right] {
            for (frame, level) in channel.iter().enumerate() {
                let level = level.abs();
                if level > loudest.0 || (level == loudest.0 && frame < loudest.1) {
                    loudest = (level, frame);
                }
            }
        }
        let loudest = (loudest.0 > 0.0).then_some(loudest);
        self.0.push(Peak {
            samples: sample.samples.clone(),
            right_samples: sample.right_samples.clone(),
            loudest,
            bars: Vec::new(),
            drawn: true,
        });
        self.0.last_mut().expect("one was just pushed")
    }

    fn loudest(&mut self, sample: &SampleOscillator) -> Option<(f32, usize)> {
        self.of(sample).loudest
    }

    fn bars(&mut self, sample: &SampleOscillator, count: usize) -> &[f32] {
        let peak = self.of(sample);
        if peak.bars.len() != count {
            let frame_count = sample.samples.len();
            peak.bars = (0..count)
                .map(|bar| {
                    let start = bar * frame_count / count;
                    let end = ((bar + 1) * frame_count / count)
                        .max(start + 1)
                        .min(frame_count);
                    sample.mono_display_peak(start, end).min(1.0)
                })
                .collect();
        }
        &peak.bars
    }

    /// Lets go of every sample not drawn since this was last called.
    pub fn forget_what_is_not_drawn(&mut self) {
        self.0.retain_mut(|peak| std::mem::take(&mut peak.drawn));
    }
}

/// What the page works with beside the patch.
pub(super) struct Bench<'a> {
    pub slicing: &'a mut SliceControls,
    pub peaks: &'a mut Peaks,
    pub commands: &'a mut Commands,
    /// Where a file is asked for, by whoever draws the view: its dialog stops the frame.
    pub load: Option<LoadInto>,
}

pub(super) fn show_samples(ui: &mut Ui, patch: &mut Patch, bench: &mut Bench<'_>) {
    let records = crate::platform::shows(ui.ctx(), crate::platform::Shown::Microphone);
    ui.label(speech::how_audio_comes_in(records));
    ui.label(
        "One sample oscillator per patch · Save & assign keeps embedded audio with the patch.",
    );
    let sampled = sample_oscillator(patch);
    for (index, oscillator) in patch.oscillators.iter_mut().enumerate() {
        controls::owner(ui, ("samples-of", index), |ui| {
            ui.push_id(("sample", index), |ui| {
                ui.heading(speech::oscillator(index));
                // An oscillator with key zones loads its audio into them.
                if oscillator.sample_zones.is_empty() {
                    let refused = sampled
                        .is_some_and(|sampled| sampled != index)
                        .then_some(Unavailable::AnotherOscillatorSamples);
                    let name = speech::load_sample(index, oscillator.sample.is_some());
                    let (_, pressed) =
                        controls::command(ui, "load", refused, egui::Button::new(&name), &name);
                    if pressed {
                        bench.load = Some(LoadInto::Oscillator(index));
                    }
                }
                if oscillator.waveform == Waveform::Sample {
                    show_sample_mapping(ui, oscillator, index, bench);
                }
            });
        });
    }
}

fn show_sample_mapping(
    ui: &mut Ui,
    oscillator: &mut Oscillator,
    oscillator_index: usize,
    bench: &mut Bench<'_>,
) {
    if !oscillator.sample_zones.is_empty() {
        show_zones(ui, oscillator, bench);
        return;
    }
    let owner = Owner::Sample {
        oscillator: oscillator_index,
    };
    let Some(sample) = &mut oscillator.sample else {
        return;
    };
    show_sample_controls(ui, sample, owner, bench.peaks, bench.commands);
    let slice = ui
        .horizontal_wrapped(|ui| {
            slice_count(ui, &mut bench.slicing.count, owner);
            key_rail(
                ui,
                &mut bench.slicing.low_key,
                0..=bench.slicing.high_key.min(127),
                "SLICE FROM",
                &control_name(owner, "slices from key"),
            );
            key_rail(
                ui,
                &mut bench.slicing.high_key,
                bench.slicing.low_key..=127,
                "TO",
                &control_name(owner, "slices to key"),
            );
            let name = speech::slice(owner);
            controls::command(ui, "slice", None, egui::Button::new(&name), &name).1
        })
        .inner;
    if add_zone_button(ui, None) && add_sample_zone(oscillator).is_some() {
        bench.commands.say(speech::SPLIT_INTO_TWO_ZONES);
        bench.commands.go(Stop::ZoneLowestKey(0));
    } else if slice {
        let SliceControls {
            count,
            low_key,
            high_key,
        } = *bench.slicing;
        let keys = usize::from(high_key - low_key) + 1;
        let sliced = slice_legacy_sample(oscillator, low_key, high_key, count);
        say_what_was_sliced(oscillator, owner, 0, count, keys, sliced, bench.commands);
    }
}

fn add_zone_button(ui: &mut Ui, refused: Option<Unavailable>) -> bool {
    controls::command(
        ui,
        "add-zone",
        refused,
        egui::Button::new(speech::ADD_KEY_ZONE),
        speech::ADD_KEY_ZONE,
    )
    .1
}

/// Says what slicing came to, and goes to the first of the zones it made.
fn say_what_was_sliced(
    oscillator: &Oscillator,
    owner: Owner,
    first: usize,
    asked: usize,
    keys: usize,
    sliced: Result<usize, evil_synth::Error>,
    commands: &mut Commands,
) {
    match sliced {
        Ok(slices) => {
            commands.say(speech::sliced(owner, slices, oscillator.sample_zones.len()));
            commands.go(Stop::ZoneLowestKey(first));
        }
        Err(_) if asked > keys => commands.say(speech::too_few_keys(asked, keys)),
        Err(error) => commands.say(speech::not_sliced(&error.to_string())),
    }
}

/// What a zone's buttons asked for, carried out once every zone has been drawn.
enum ZoneCommand {
    Remove(usize),
    Slice(usize),
}

fn show_zones(ui: &mut Ui, oscillator: &mut Oscillator, bench: &mut Bench<'_>) {
    let in_order = |pair: &[SampleZone]| pair[0].low_key <= pair[1].low_key;
    if !oscillator.sample_zones.windows(2).all(in_order) {
        oscillator
            .sample_zones
            .sort_by_key(|zone| (zone.low_key, zone.high_key));
    }
    ui.label(
        egui::RichText::new("Inclusive MIDI key ranges · selected at note-on · gaps are silent")
            .small()
            .color(theme::MUTED),
    );
    let mut command = None;
    for index in 0..oscillator.sample_zones.len() {
        let zone = &oscillator.sample_zones[index];
        let title = format!(
            "{} · {} · keys {} to {}",
            speech::owner_name(Owner::Zone(index)),
            zone.sample.name,
            zone.low_key,
            zone.high_key
        );
        fold(
            ui,
            ("zone", index),
            title,
            true,
            bench
                .commands
                .goes_to(&[Stop::ZoneLowestKey(index), Stop::RemoveZone(index)]),
            |ui| {
                controls::owner(ui, ("zone", index), |ui| {
                    command = show_zone(ui, oscillator, index, bench).or(command.take());
                });
            },
        );
    }
    match command {
        Some(ZoneCommand::Remove(index)) => {
            oscillator.sample_zones.remove(index);
            let left = oscillator.sample_zones.len();
            bench
                .commands
                .say(speech::removed(Owner::Zone(index), left));
            bench
                .commands
                .go_on_removing(index, left, Stop::RemoveZone, Stop::ZoneLowestKey(0));
        }
        Some(ZoneCommand::Slice(index)) => {
            let zone = &oscillator.sample_zones[index];
            let keys = usize::from(zone.high_key - zone.low_key) + 1;
            let count = bench.slicing.count;
            let sliced = slice_existing_zone(oscillator, index, count);
            say_what_was_sliced(
                oscillator,
                Owner::Zone(index),
                index,
                count,
                keys,
                sliced,
                bench.commands,
            );
        }
        None => {}
    }
    let splits = oscillator
        .sample_zones
        .iter()
        .any(|zone| zone.high_key > zone.low_key);
    let refused = (!splits).then_some(Unavailable::EveryZoneIsOneKey);
    if add_zone_button(ui, refused)
        && let Some(split) = add_sample_zone(oscillator)
    {
        let count = oscillator.sample_zones.len();
        bench.commands.say(speech::zone_split(split, count));
        bench.commands.go(Stop::ZoneLowestKey(split + 1));
    }
}

fn show_zone(
    ui: &mut Ui,
    oscillator: &mut Oscillator,
    index: usize,
    bench: &mut Bench<'_>,
) -> Option<ZoneCommand> {
    let owner = Owner::Zone(index);
    let zone_count = oscillator.sample_zones.len();
    let lowest = index
        .checked_sub(1)
        .map_or(0, |previous| oscillator.sample_zones[previous].high_key + 1);
    let highest = oscillator
        .sample_zones
        .get(index + 1)
        .map_or(127, |next| next.low_key - 1);
    let zone = &mut oscillator.sample_zones[index];
    let mut command = None;
    ui.horizontal_wrapped(|ui| {
        let first = key_rail(
            ui,
            &mut zone.low_key,
            lowest..=zone.high_key,
            "FROM KEY",
            &control_name(owner, "lowest key"),
        );
        bench.commands.arrive(Stop::ZoneLowestKey(index), &first);
        key_rail(
            ui,
            &mut zone.high_key,
            zone.low_key..=highest,
            "TO KEY",
            &control_name(owner, "highest key"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        let name = speech::load_zone(index);
        if controls::command(ui, "load", None, egui::Button::new(&name), &name).1 {
            bench.load = Some(LoadInto::Zone {
                identity: zone.identity,
                place: index,
            });
        }
        let name = speech::remove(owner);
        let refused = (zone_count == 1).then_some(Unavailable::OnlyOneZone);
        let (button, pressed) =
            controls::command(ui, "remove", refused, egui::Button::new(&name), &name);
        bench.commands.arrive(Stop::RemoveZone(index), &button);
        if pressed {
            command = Some(ZoneCommand::Remove(index));
        }
    });
    ui.horizontal_wrapped(|ui| {
        slice_count(ui, &mut bench.slicing.count, owner);
        let name = speech::slice(owner);
        if controls::command(ui, "slice", None, egui::Button::new(&name), &name).1 {
            command = Some(ZoneCommand::Slice(index));
        }
    });
    show_sample_controls(ui, &mut zone.sample, owner, bench.peaks, bench.commands);
    command
}

fn slice_count(ui: &mut Ui, count: &mut usize, owner: Owner) {
    ui.add(Rail::new(
        count,
        1..=128,
        "slices",
        "SLICES",
        &control_name(owner, "slices"),
        190.0,
    ));
}

fn key_rail(
    ui: &mut Ui,
    key: &mut u8,
    range: std::ops::RangeInclusive<u8>,
    caption: &str,
    name: &str,
) -> egui::Response {
    ui.add(
        Rail::new(key, range, name.to_owned(), caption, name, 240.0)
            .words(&|key| speech::key_value(key as u8))
            .help(speech::KEY_HELP),
    )
}

fn slice_legacy_sample(
    oscillator: &mut Oscillator,
    low_key: u8,
    high_key: u8,
    count: usize,
) -> Result<usize, evil_synth::Error> {
    let sample = oscillator.sample.as_ref().ok_or_else(|| {
        evil_synth::Error::InvalidPatch("keyboard slicing needs an embedded WAV".to_owned())
    })?;
    let zones = sample.keyboard_slices(low_key, high_key, count)?;
    let count = zones.len();
    oscillator.sample = None;
    oscillator.sample_zones = zones;
    Ok(count)
}

fn slice_existing_zone(
    oscillator: &mut Oscillator,
    zone_index: usize,
    count: usize,
) -> Result<usize, evil_synth::Error> {
    let zone = oscillator.sample_zones.get(zone_index).ok_or_else(|| {
        evil_synth::Error::InvalidPatch("keyboard slicing needs an existing zone".to_owned())
    })?;
    let zones = zone
        .sample
        .keyboard_slices(zone.low_key, zone.high_key, count)?;
    let count = zones.len();
    oscillator
        .sample_zones
        .splice(zone_index..zone_index + 1, zones);
    Ok(count)
}

/// Splits the widest zone in two, or the whole keyboard where there is none yet, and gives the one
/// that kept the lower keys; `None` where no zone can be split.
fn add_sample_zone(oscillator: &mut Oscillator) -> Option<usize> {
    if oscillator.sample_zones.is_empty() {
        let sample = oscillator.sample.take()?;
        oscillator.sample_zones = vec![
            SampleZone::new(0, 59, sample.clone()),
            SampleZone::new(60, 127, sample),
        ];
        return Some(0);
    }

    let zone_width = |zone: &SampleZone| u16::from(zone.high_key - zone.low_key) + 1;
    let mut widest = 0;
    for index in 1..oscillator.sample_zones.len() {
        if zone_width(&oscillator.sample_zones[index])
            > zone_width(&oscillator.sample_zones[widest])
        {
            widest = index;
        }
    }
    if zone_width(&oscillator.sample_zones[widest]) == 1 {
        return None;
    }
    let zone = &oscillator.sample_zones[widest];
    let high_key = zone.high_key;
    let midpoint = zone.low_key + (zone.high_key - zone.low_key) / 2;
    let sample = zone.sample.clone();
    oscillator.sample_zones[widest].high_key = midpoint;
    oscillator
        .sample_zones
        .insert(widest + 1, SampleZone::new(midpoint + 1, high_key, sample));
    Some(widest)
}

/// A point of the sample, in frames that are said with their time.
fn frame_rail(
    ui: &mut Ui,
    frame: &mut usize,
    range: std::ops::RangeInclusive<usize>,
    caption: &str,
    name: &str,
    sample_rate: u32,
) -> bool {
    let width = rail_width(ui);
    // A frame is too little to hear moved: a step is a thousandth of a second of them.
    let step = (f64::from(sample_rate) * MILLISECOND).round().max(1.0);
    let id = name.to_owned();
    ui.add(
        Rail::new(frame, range, id, caption, name, width)
            .step(step)
            .words(&|frame| crate::speech::pads::trim_value(frame as usize, sample_rate))
            .help(&crate::speech::pads::trim_help(sample_rate)),
    )
    .changed()
}

pub(super) fn show_sample_controls(
    ui: &mut Ui,
    sample: &mut SampleOscillator,
    owner: Owner,
    peaks: &mut Peaks,
    commands: &mut Commands,
) {
    let name = |control: &str| control_name(owner, control);
    let frame_count = sample.samples.len();
    let sample_rate = sample.sample_rate;
    ui.horizontal_wrapped(|ui| {
        if controls::switch(ui, "loop", &mut sample.loop_enabled, "LOOP", &name("loop")).changed()
            && !sample.loop_enabled
        {
            sample.direction = SampleDirection::Forward;
        }
        ComboBox::from_id_salt("sample-direction")
            .selected_text(speech::sample_direction(sample.direction))
            .show_list(ui, &name("direction"), &name("directions"), |ui| {
                for direction in [
                    SampleDirection::Forward,
                    SampleDirection::ForwardReverse,
                    SampleDirection::ReverseForward,
                ] {
                    if ui
                        .list_value(
                            &mut sample.direction,
                            direction,
                            speech::sample_direction(direction),
                        )
                        .changed()
                        && direction.is_bidirectional()
                    {
                        sample.loop_enabled = true;
                    }
                }
            });
    });

    let playback = sample.playback_range();
    let mut playback_start = playback.start;
    let mut playback_end = playback.end;
    let start_moved = frame_rail(
        ui,
        &mut playback_start,
        0..=frame_count - 1,
        "PLAY FROM",
        &name("playback start"),
        sample_rate,
    );
    let end_moved = frame_rail(
        ui,
        &mut playback_end,
        1..=frame_count,
        "PLAY TO",
        &name("playback end"),
        sample_rate,
    );
    if start_moved {
        playback_end = playback_end.max(playback_start + 1).min(frame_count);
    }
    if end_moved {
        playback_start = playback_start.min(playback_end - 1);
    }
    if start_moved || end_moved {
        sample.playback_start_frame = playback_start;
        sample.playback_end_frame = Some(playback_end);
        sample.loop_start_frame = sample
            .loop_start_frame
            .clamp(playback_start, playback_end - 1);
        let loop_end = sample
            .loop_end_frame
            .unwrap_or(playback.end)
            .clamp(sample.loop_start_frame + 1, playback_end);
        sample.loop_end_frame = Some(loop_end);
    }
    sample_waveform(ui, sample, peaks);
    let about = speech::about_button(owner);
    let reading = speech::about_sample(&speech::SampleReading {
        name: &sample.name,
        frames: frame_count,
        sample_rate,
        stereo: sample.is_stereo(),
        loudest: peaks.loudest(sample),
        playing: sample.playback_range(),
        looping: sample
            .loop_enabled
            .then(|| (sample.loop_range(), sample.direction)),
    });
    let (_, pressed) = controls::readable(
        ui,
        "about",
        egui::Button::new("About this sample"),
        &format!("{about}: {reading}"),
    );
    if pressed {
        commands.say(reading);
    }

    let playback = sample.playback_range();
    let mut start = sample.loop_start_frame;
    let mut end = sample.loop_range().end;
    let start_moved = frame_rail(
        ui,
        &mut start,
        playback.start..=playback.end - 1,
        "LOOP FROM",
        &name("loop start"),
        sample_rate,
    );
    let end_moved = frame_rail(
        ui,
        &mut end,
        playback.start + 1..=playback.end,
        "LOOP TO",
        &name("loop end"),
        sample_rate,
    );
    if start_moved {
        end = end.max(start + 1).min(playback.end);
    }
    if end_moved {
        start = start.min(end - 1);
    }
    if start_moved || end_moved {
        sample.loop_start_frame = start;
        sample.loop_end_frame = Some(end);
    }
    ui.horizontal_wrapped(|ui| {
        let whole = speech::play_the_whole_source(owner);
        if controls::command(
            ui,
            "play-the-whole-source",
            None,
            egui::Button::new("Play the whole source"),
            &whole,
        )
        .1
        {
            sample.playback_start_frame = 0;
            sample.playback_end_frame = None;
            commands.say(speech::plays_the_whole_source(owner));
        }
        let all = speech::loop_all_that_plays(owner);
        if controls::command(
            ui,
            "loop-all-that-plays",
            None,
            egui::Button::new("Loop all it plays"),
            &all,
        )
        .1
        {
            let playback = sample.playback_range();
            sample.loop_start_frame = playback.start;
            sample.loop_end_frame = None;
            commands.say(speech::loops_all_that_plays(owner));
        }
        ui.label(
            egui::RichText::new("One-shots play the selected range and retain loop points")
                .small()
                .color(theme::MUTED),
        );
    });
    let maximum_root = sample.sample_rate as f32 / 2.0;
    let width = rail_width(ui);
    ui.add(
        Rail::new(
            &mut sample.root_frequency_hz,
            0.01..=maximum_root,
            "root-frequency",
            "ROOT",
            &name("root frequency"),
            width,
        )
        .unit(Unit::Hertz)
        .step(1.0),
    );
}

fn sample_waveform(ui: &mut Ui, sample: &SampleOscillator, peaks: &mut Peaks) {
    let (response, painter) =
        ui.allocate_painter(egui::vec2(ui.available_width(), 88.0), egui::Sense::hover());
    painter.rect_filled(response.rect, 3.0, theme::BACKGROUND);
    let plot = response.rect.shrink(8.0);
    let frame_count = sample.samples.len();
    if frame_count == 0 || plot.width() <= 0.0 {
        return;
    }
    let frame_x = |frame: usize| plot.left() + frame as f32 / frame_count as f32 * plot.width();
    let playback_range = sample.playback_range();
    if playback_range.start < playback_range.end && playback_range.end <= frame_count {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(frame_x(playback_range.start), plot.top()),
                egui::pos2(frame_x(playback_range.end), plot.bottom()),
            ),
            0.0,
            theme::GREEN.gamma_multiply(0.05),
        );
    }
    let loop_range = sample.loop_range();
    if sample.loop_enabled && loop_range.start < loop_range.end && loop_range.end <= frame_count {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(frame_x(loop_range.start), plot.top()),
                egui::pos2(frame_x(loop_range.end), plot.bottom()),
            ),
            0.0,
            theme::PURPLE.gamma_multiply(0.12),
        );
    }
    painter.line_segment(
        [
            egui::pos2(plot.left(), plot.center().y),
            egui::pos2(plot.right(), plot.center().y),
        ],
        egui::Stroke::new(1.0, theme::BORDER.gamma_multiply(0.5)),
    );
    let bars = plot.width().min(PICTURE_BARS as f32) as usize;
    for (bar, peak) in peaks.bars(sample, bars).iter().enumerate() {
        let x = plot.left() + bar as f32 / bars as f32 * plot.width();
        let height = (peak * plot.height() * 0.45).max(0.5);
        painter.line_segment(
            [
                egui::pos2(x, plot.center().y - height),
                egui::pos2(x, plot.center().y + height),
            ],
            egui::Stroke::new(1.0, theme::IVORY.gamma_multiply(0.75)),
        );
    }
    for (frame, label, color, alignment) in [
        (loop_range.start, "S", theme::GREEN, egui::Align2::LEFT_TOP),
        (loop_range.end, "E", theme::RED, egui::Align2::RIGHT_TOP),
        (
            playback_range.start,
            "P",
            theme::IVORY,
            egui::Align2::LEFT_BOTTOM,
        ),
        (
            playback_range.end,
            "X",
            theme::IVORY,
            egui::Align2::RIGHT_BOTTOM,
        ),
    ] {
        if frame > frame_count {
            continue;
        }
        let color = if sample.loop_enabled || matches!(label, "P" | "X") {
            color
        } else {
            theme::MUTED
        };
        let x = frame_x(frame);
        painter.line_segment(
            [egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())],
            egui::Stroke::new(1.5, color),
        );
        painter.text(
            egui::pos2(x, plot.top() + 2.0),
            alignment,
            label,
            egui::FontId::monospace(11.0),
            theme::text_color(color),
        );
    }
    response.on_hover_text("P and X: where it plays from and to. S and E: where it loops.");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loads the file as the application does, into a draft of nothing but this oscillator.
    fn import(
        oscillator: &mut Oscillator,
        zone: Option<usize>,
        path: &Path,
    ) -> Result<(), evil_synth::Error> {
        let sample = SampleOscillator::read(path)?;
        let mut lab = PatchLab::new_preset(0);
        lab.patch.oscillators[0] = oscillator.clone();
        let into = zone.map_or(LoadInto::Oscillator(0), |place| LoadInto::Zone {
            identity: oscillator.sample_zones[place].identity,
            place,
        });
        let with = lab.with_sample(into, sample).unwrap();
        lab.take(with);
        *oscillator = lab.patch.oscillators[0].clone();
        Ok(())
    }

    #[test]
    fn a_picture_is_drawn_from_the_sample_it_is_of_at_the_width_it_is_drawn() {
        let of = |levels: [f32; 4]| SampleOscillator::new(levels.to_vec(), 48_000);
        let (mut peaks, first) = (Peaks::default(), of([0.1, -0.4, 0.2, 0.3]));
        assert_eq!(peaks.bars(&first, 2), [0.4, 0.3]);
        assert_eq!(peaks.bars(&first, 4), [0.1, 0.4, 0.2, 0.3], "another width");
        let second = of([0.5, 0.0, 0.0, 0.0]);
        assert_eq!(peaks.bars(&second, 4), [0.5, 0.0, 0.0, 0.0]);
        assert_eq!(peaks.bars(&first.clone(), 4), [0.1, 0.4, 0.2, 0.3]);
        assert_eq!(peaks.0.len(), 2, "a copy is the same sample");
    }

    #[test]
    fn sample_import_selects_the_waveform_and_embeds_wav_audio() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("oscillator.wav");
        evil_synth::RenderedSound {
            samples: vec![0.125],
            sample_rate: 48_000,
        }
        .write_wav(&path)
        .unwrap();

        let mut oscillator = Oscillator::default();
        import(&mut oscillator, None, &path).unwrap();
        assert_eq!(oscillator.waveform, Waveform::Sample);
        let sample = oscillator.sample.unwrap();
        assert_eq!(sample.name, "oscillator");
        assert_eq!(sample.samples, vec![0.125].into());
        assert_eq!(sample.loop_range(), 0..1);

        let mut unchanged = Oscillator::default();
        assert!(import(&mut unchanged, None, &directory.path().join("missing.wav")).is_err());
        assert_eq!(unchanged, Oscillator::default());
    }

    #[test]
    fn aiff_sample_import_uses_the_shared_embedded_oscillator() {
        fn chunk(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
            let mut bytes = id.to_vec();
            bytes.extend((data.len() as u32).to_be_bytes());
            bytes.extend(data);
            bytes
        }

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("oscillator.aiff");
        let mut common = Vec::new();
        common.extend(1_u16.to_be_bytes());
        common.extend(2_u32.to_be_bytes());
        common.extend(16_u16.to_be_bytes());
        common.extend([0x40, 0x0e, 0xbb, 0x80, 0, 0, 0, 0, 0, 0]);
        let mut sound = vec![0; 8];
        sound.extend(16_384_i16.to_be_bytes());
        sound.extend((-16_384_i16).to_be_bytes());
        let mut chunks = chunk(b"COMM", &common);
        chunks.extend(chunk(b"SSND", &sound));
        let mut bytes = b"FORM".to_vec();
        bytes.extend((chunks.len() as u32 + 4).to_be_bytes());
        bytes.extend(b"AIFF");
        bytes.extend(chunks);
        std::fs::write(&path, bytes).unwrap();

        let mut oscillator = Oscillator::default();
        import(&mut oscillator, None, &path).unwrap();
        assert_eq!(oscillator.waveform, Waveform::Sample);
        assert_eq!(oscillator.sample.unwrap().samples, vec![0.5, -0.5].into());
    }

    #[test]
    fn sample_zone_editing_splits_safely_and_replaces_only_the_selected_zone() {
        let directory = tempfile::tempdir().unwrap();
        let first_path = directory.path().join("first.wav");
        evil_synth::RenderedSound {
            samples: vec![0.125, -0.125],
            sample_rate: 8_000,
        }
        .write_wav(&first_path)
        .unwrap();
        let second_path = directory.path().join("second.wav");
        evil_synth::RenderedSound {
            samples: vec![0.5],
            sample_rate: 48_000,
        }
        .write_wav(&second_path)
        .unwrap();

        let mut oscillator = Oscillator::default();
        import(&mut oscillator, None, &first_path).unwrap();
        let original = oscillator.sample.clone().unwrap();
        assert!(add_sample_zone(&mut oscillator).is_some());
        assert!(oscillator.sample.is_none());
        assert_eq!(oscillator.sample_zones.len(), 2);
        assert_eq!(oscillator.sample_zones[0].low_key, 0);
        assert_eq!(oscillator.sample_zones[0].high_key, 59);
        assert_eq!(oscillator.sample_zones[1].low_key, 60);
        assert_eq!(oscillator.sample_zones[1].high_key, 127);
        for key in 0..=127 {
            assert_eq!(oscillator.sample_for_key(key), Some(&original));
        }

        oscillator.sample_zones.remove(0);
        assert!(oscillator.sample_for_key(59).is_none());
        import(&mut oscillator, Some(0), &second_path).unwrap();
        assert_eq!(oscillator.sample_zones[0].low_key, 60);
        assert_eq!(oscillator.sample_zones[0].high_key, 127);
        assert_eq!(oscillator.sample_zones[0].sample.name, "second");
        assert_eq!(
            oscillator.sample_for_key(60).unwrap().samples,
            vec![0.5].into()
        );

        let unchanged = oscillator.clone();
        assert!(
            import(
                &mut oscillator,
                Some(0),
                &directory.path().join("missing.wav")
            )
            .is_err()
        );
        assert_eq!(oscillator, unchanged);
    }

    #[test]
    fn keyboard_slicing_is_transactional_and_retains_manual_zone_editing() {
        let source = SampleOscillator {
            name: "source".to_owned(),
            root_frequency_hz: 220.0,
            ..SampleOscillator::new((0..10).map(|value| value as f32 / 10.0).collect(), 8_000)
        };
        let mut oscillator = Oscillator {
            waveform: Waveform::Sample,
            sample: Some(source.clone()),
            ..Oscillator::default()
        };
        assert_eq!(slice_legacy_sample(&mut oscillator, 10, 14, 3).unwrap(), 3);
        assert!(oscillator.sample.is_none());
        assert_eq!(
            oscillator
                .sample_zones
                .iter()
                .map(|zone| (zone.low_key, zone.high_key))
                .collect::<Vec<_>>(),
            vec![(10, 11), (12, 13), (14, 14)]
        );
        assert!(
            oscillator
                .sample_zones
                .iter()
                .all(|zone| zone.sample.samples == source.samples)
        );

        let unchanged = oscillator.clone();
        assert!(slice_legacy_sample(&mut oscillator, 0, 127, 4).is_err());
        assert!(slice_existing_zone(&mut oscillator, 1, 4).is_err());
        assert_eq!(oscillator, unchanged);

        let first = oscillator.sample_zones[0].clone();
        let last = oscillator.sample_zones[2].clone();
        assert_eq!(slice_existing_zone(&mut oscillator, 1, 2).unwrap(), 2);
        assert_eq!(oscillator.sample_zones.len(), 4);
        assert_eq!(oscillator.sample_zones[0], first);
        assert_eq!(oscillator.sample_zones[3], last);
        assert_eq!(
            (
                oscillator.sample_zones[1].low_key,
                oscillator.sample_zones[1].high_key
            ),
            (12, 12)
        );
        assert_eq!(
            (
                oscillator.sample_zones[2].low_key,
                oscillator.sample_zones[2].high_key
            ),
            (13, 13)
        );
        assert_eq!(oscillator.sample_zones[1].sample.playback_range(), 4..6);
        assert_eq!(oscillator.sample_zones[2].sample.playback_range(), 6..7);

        assert!(add_sample_zone(&mut oscillator).is_some());
        assert_eq!(oscillator.sample_zones.len(), 5);
        oscillator.sample_zones.remove(0);
        assert_eq!(oscillator.sample_zones.len(), 4);
    }
}
