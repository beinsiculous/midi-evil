//! The Synth view's patch: the draft in hand, what it is compared with and reset to, and the pages
//! that edit it.

use crate::controls::{self, Knob, ListItems, Rail, ShowList, Unit};
use crate::speech::Unavailable;
use crate::speech::mixer::EffectPlace;
use crate::speech::synth::{self as speech, Baseline, Owner, control_name};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::accessibility::Accessible;
use crate::effect_ui::EffectType;
use crate::{effect_ui, sample_recorder::SampleRecorder, theme};
use eframe::egui::{self, ComboBox, Ui};

use evil_synth::{
    AuxEnvelope, CENTERED_PERFORMANCE_VALUES, Delay, Envelope, FilterMode, Lfo, LfoDestination,
    LfoPhaseSync, LfoWaveform, Oscillator, OscillatorMode, PERFORMANCE_ROUTE_LIMIT, PartIdentity,
    Patch, PerformanceDestination, PerformanceRoute, PerformanceSource, SampleData,
    SampleDirection, SampleOscillator, SampleZone, VoiceMode, Waveform, Waveshaper,
};

mod commands;
mod modulation;
mod performance;
mod samples;
mod voice;
use commands::{Commands, Stop};
use modulation::show_motion;
use performance::show_performance_patchbay;
use samples::{Bench, Peaks, SliceControls, show_samples};
use voice::{show_shape, show_voice};

/// A step of a time.
const MILLISECOND: f64 = 0.001;

pub struct PatchLab {
    pub patch: Patch,
    pub file_name: String,
    pub track_index: usize,
    /// The draft's own, given when it is made and never to another.
    number: u64,
    /// How often the edited patch had changed when it was last looked at, and what it was then.
    edits: u64,
    counted: Patch,
    original_patch: Patch,
    baseline: Baseline,
    comparison: Option<Patch>,
    before_reset: Option<BeforeReset>,
    unassigned: bool,
    /// How often it was made a duplicate, which a save begun before is not a save of.
    duplications: u32,
    pub page: PatchPage,
    slicing: SliceControls,
    peaks: Peaks,
    commands: Commands,
    recording: Option<SampleRecorder>,
    /// The number of the loaded file its track played when it was taken up or saved, where files
    /// are kept elsewhere: with another there, the track plays another sound.
    pub loaded_from: Option<u64>,
}

/// Where a sound file, or a resampled section, goes in a patch.
#[derive(Debug, Clone, Copy)]
pub enum LoadInto {
    Oscillator(usize),
    /// The key zone, wherever it has moved to, and its place when it was asked for.
    Zone {
        identity: PartIdentity,
        place: usize,
    },
}

/// All that is written where a sound goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Replaced {
    Oscillator {
        sample: Option<SampleOscillator>,
        zones: Vec<SampleZone>,
        waveform: Waveform,
        identity: PartIdentity,
    },
    Zone(SampleOscillator),
}

impl Replaced {
    /// Whether both are of one oscillator, and not of two that had one place after each other. A
    /// zone is found by its identity already.
    pub fn is_of_the_same_part(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Oscillator { identity, .. },
                Self::Oscillator {
                    identity: other, ..
                },
            ) => identity.is(other),
            (Self::Zone(_), Self::Zone(_)) => true,
            _ => false,
        }
    }
}

/// The edited patch as it would be with a sound in its place, not yet the draft's.
pub struct WithSample {
    patch: Patch,
    /// What the draft would then hold in all.
    pub bytes: usize,
}

struct BeforeReset {
    patch: Patch,
    /// The count of edits once it had been reset.
    edits: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PatchPage {
    Voice,
    Samples,
    Modulation,
    Effects,
    Performance,
}

impl PatchPage {
    pub const ALL: [Self; 5] = [
        Self::Voice,
        Self::Samples,
        Self::Modulation,
        Self::Effects,
        Self::Performance,
    ];

    fn caption(self) -> &'static str {
        match self {
            Self::Voice => "VOICE & FILTER",
            Self::Samples => "SAMPLES",
            Self::Modulation => "MODULATION",
            Self::Effects => "INSERT FX",
            Self::Performance => "PERFORMANCE",
        }
    }
}

impl PatchLab {
    pub fn new(patch: Patch, file_name: String, track_index: usize) -> Self {
        static NEXT_NUMBER: AtomicU64 = AtomicU64::new(0);
        Self {
            number: NEXT_NUMBER.fetch_add(1, Ordering::Relaxed),
            edits: 0,
            counted: patch.clone(),
            original_patch: patch.clone(),
            baseline: Baseline::Opened,
            comparison: None,
            before_reset: None,
            unassigned: false,
            duplications: 0,
            patch,
            file_name,
            track_index,
            page: PatchPage::Voice,
            slicing: SliceControls::default(),
            peaks: Peaks::default(),
            commands: Commands::default(),
            recording: None,
            loaded_from: None,
        }
    }

    pub fn draft(patch: Patch, file_name: String, track_index: usize) -> Self {
        let mut lab = Self::new(patch, file_name, track_index);
        lab.unassigned = true;
        lab
    }

    pub fn new_preset(track_index: usize) -> Self {
        let mut lab = Self::draft(Patch::default(), "untitled.json".to_owned(), track_index);
        lab.baseline = Baseline::New;
        lab
    }

    pub fn number(&self) -> u64 {
        self.number
    }

    pub fn duplications(&self) -> u32 {
        self.duplications
    }

    pub fn baseline(&self) -> Baseline {
        self.baseline
    }

    /// The patch being edited: the one kept aside while another is compared with it.
    pub fn edited_patch(&self) -> &Patch {
        self.comparison.as_ref().unwrap_or(&self.patch)
    }

    fn edited_patch_mut(&mut self) -> &mut Patch {
        self.comparison.as_mut().unwrap_or(&mut self.patch)
    }

    /// How often the edited patch has changed, by whatever changed it. A change taken back before
    /// this was asked again is none.
    pub fn count_edits(&mut self) -> u64 {
        let edited = self.comparison.as_ref().unwrap_or(&self.patch);
        if *edited != self.counted {
            self.counted = edited.clone();
            self.edits += 1;
        }
        self.edits
    }

    pub fn is_comparing(&self) -> bool {
        self.comparison.is_some()
    }

    pub fn toggle_compare(&mut self) {
        if let Some(edited) = self.comparison.take() {
            self.patch = edited;
        } else {
            self.comparison = Some(std::mem::replace(
                &mut self.patch,
                self.original_patch.clone(),
            ));
        }
    }

    fn restore_edited_patch(&mut self) {
        if self.is_comparing() {
            self.toggle_compare();
        }
    }

    pub fn duplicate(&mut self) {
        self.restore_edited_patch();
        self.unassigned = true;
        self.duplications += 1;
        self.file_name = duplicate_file_name(&self.file_name);
        self.original_patch = self.patch.clone();
        self.baseline = Baseline::Duplicated;
    }

    /// Goes back to the opened, duplicated or saved patch, keeping the edits for one
    /// [`Self::undo_reset`]. Says whether there was anything to go back from: a reset that changes
    /// nothing takes nothing away from the one before it.
    pub fn reset(&mut self) -> bool {
        self.restore_edited_patch();
        if self.patch == self.original_patch {
            return false;
        }
        let patch = std::mem::replace(&mut self.patch, self.original_patch.clone());
        self.before_reset = Some(BeforeReset {
            patch,
            edits: self.count_edits(),
        });
        true
    }

    pub fn can_undo_reset(&self) -> bool {
        self.before_reset.is_some()
    }

    /// Gives back what the last reset took, once, saying whether the patch was edited after it.
    pub fn undo_reset(&mut self) -> Option<bool> {
        let before = self.before_reset.take()?;
        let edited_since = self.count_edits() != before.edits;
        *self.edited_patch_mut() = before.patch;
        Some(edited_since)
    }

    /// The draft was written to `file_name` as `written`, which is what Reset returns to from now
    /// on, and what it is compared with. An edit made since the copy that was written stays an
    /// unsaved one.
    pub fn mark_written(&mut self, written: Patch, file_name: String) {
        if self.is_comparing() {
            self.patch = written.clone();
        }
        self.original_patch = written;
        self.unassigned = false;
        self.file_name = file_name;
        self.baseline = Baseline::Saved;
    }

    pub fn save_file_name(&self) -> &str {
        Path::new(&self.file_name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("untitled.json")
    }

    pub fn recording_active(&self) -> bool {
        self.recording.is_some()
    }

    /// Whether leaving the draft for another track would lose something: its edits, or those a
    /// reset took and can give back.
    pub fn is_worth_keeping(&self) -> bool {
        self.has_unsaved_changes() || self.can_undo_reset()
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.unassigned || self.edited_patch() != &self.original_patch || self.recording_active()
    }

    /// Why a sound cannot go there: another oscillator of the edited patch is the one that samples.
    pub fn refuses_a_sound(&self, into: LoadInto) -> Option<Unavailable> {
        let LoadInto::Oscillator(index) = into else {
            return None;
        };
        sample_oscillator(self.edited_patch())
            .is_some_and(|sampled| sampled != index)
            .then_some(Unavailable::AnotherOscillatorSamples)
    }

    /// Why oscillator A can be given no recording.
    pub fn refuses_a_recording(&self) -> Option<Unavailable> {
        self.refuses_a_sound(LoadInto::Oscillator(0))
    }

    pub fn start_recording(&mut self) -> Result<(), String> {
        if self.recording.is_some() {
            return Err("microphone recording is already active".to_owned());
        }
        self.recording = Some(SampleRecorder::start()?);
        Ok(())
    }

    pub fn stop_recording(&mut self) -> Result<(), String> {
        let recorder = self
            .recording
            .take()
            .ok_or_else(|| "microphone recording is not active".to_owned())?;
        let sample = recorder.finish()?;
        self.record_into_oscillator_a(sample);
        Ok(())
    }

    /// Makes `sample` all that oscillator A of the edited patch plays.
    pub fn record_into_oscillator_a(&mut self, sample: SampleOscillator) {
        if let Some(with) = self.with_sample(LoadInto::Oscillator(0), sample) {
            self.take(with);
        }
    }

    /// The place of the edited patch's zone a sound was asked for, now.
    pub fn place_of_zone(&self, identity: PartIdentity) -> Option<(usize, usize)> {
        let oscillators = self.edited_patch().oscillators.iter().enumerate();
        oscillators
            .flat_map(|(index, oscillator)| {
                let zones = oscillator.sample_zones.iter().enumerate();
                zones.map(move |(place, zone)| (index, place, zone))
            })
            .find(|(_, _, zone)| zone.identity.is(&identity))
            .map(|(index, place, _)| (index, place))
    }

    /// What a sound put there would replace; `None` where there is no such place.
    pub fn replaced_by(&self, into: LoadInto) -> Option<Replaced> {
        let oscillators = &self.edited_patch().oscillators;
        match into {
            LoadInto::Oscillator(index) => {
                oscillators
                    .get(index)
                    .map(|oscillator| Replaced::Oscillator {
                        sample: oscillator.sample.clone(),
                        zones: oscillator.sample_zones.clone(),
                        waveform: oscillator.waveform,
                        identity: oscillator.identity,
                    })
            }
            LoadInto::Zone { identity, .. } => {
                self.place_of_zone(identity).map(|(index, place)| {
                    Replaced::Zone(oscillators[index].sample_zones[place].sample.clone())
                })
            }
        }
    }

    /// The edited patch with `sample` there; `None` where there is no such place. Audio the draft
    /// holds already is shared and not held again.
    pub fn with_sample(&self, into: LoadInto, mut sample: SampleOscillator) -> Option<WithSample> {
        for channel in std::iter::once(&mut sample.samples).chain(&mut sample.right_samples) {
            if let Some(held) = each_audio_once(self.patches()).find(|held| *held == channel) {
                *channel = held.clone();
            }
        }
        let mut patch = self.edited_patch().clone();
        match into {
            LoadInto::Oscillator(index) => {
                let oscillator = patch.oscillators.get_mut(index)?;
                oscillator.sample = Some(sample);
                oscillator.sample_zones.clear();
                oscillator.waveform = Waveform::Sample;
            }
            LoadInto::Zone { identity, .. } => {
                let (index, place) = self.place_of_zone(identity)?;
                patch.oscillators[index].sample_zones[place].sample = sample;
            }
        }
        let before_reset = self.before_reset.as_ref().map(|before| &before.patch);
        let bytes = bytes_held(
            [&patch, &self.original_patch]
                .into_iter()
                .chain(before_reset),
        );
        Some(WithSample { patch, bytes })
    }

    pub fn take(&mut self, with: WithSample) {
        *self.edited_patch_mut() = with.patch;
    }

    /// Every patch the draft holds: what is shown, the edits kept aside while it is compared, what
    /// Reset returns to and what Undo reset does.
    fn patches(&self) -> impl Iterator<Item = &Patch> {
        [&self.patch, &self.original_patch]
            .into_iter()
            .chain(&self.comparison)
            .chain(self.before_reset.as_ref().map(|before| &before.patch))
    }

    /// The bytes of sampled audio the draft holds.
    #[cfg(test)]
    pub fn bytes_held(&self) -> usize {
        bytes_held(self.patches())
    }
}

/// The sampled audio these patches hold, each once however many zones and patches play it: what is
/// asked of every sample would otherwise be asked a hundred times over of one that is shared.
fn each_audio_once<'patch>(
    patches: impl Iterator<Item = &'patch Patch>,
) -> impl Iterator<Item = &'patch SampleData> {
    let mut met = std::collections::HashSet::new();
    patches
        .flat_map(Patch::sampled_audio)
        .filter(move |samples| met.insert(samples.as_ptr()))
}

/// The bytes these patches' sampled audio takes.
fn bytes_held<'patch>(patches: impl Iterator<Item = &'patch Patch>) -> usize {
    each_audio_once(patches)
        .map(|samples| size_of_val(&**samples))
        .sum()
}

/// The oscillator that plays audio: a patch has one at the most.
fn sample_oscillator(patch: &Patch) -> Option<usize> {
    patch
        .oscillators
        .iter()
        .position(|oscillator| oscillator.waveform == Waveform::Sample)
}

fn duplicate_file_name(file_name: &str) -> String {
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("untitled");
    let duplicate = format!("{stem}-copy.json");
    path.with_file_name(duplicate)
        .to_string_lossy()
        .into_owned()
}

/// The buttons that show a page each, in the row the caller has begun. Gives the one of the page shown.
/// The pages as a list in what is left of the row, where a row of buttons has no room.
pub fn page_list(ui: &mut Ui, lab: &mut PatchLab) -> egui::Id {
    const LEAST: f32 = 120.0;
    if ui.available_size_before_wrap().x < LEAST {
        ui.end_row();
    }
    crate::layout::part(ui, "patch-page-list", |ui| {
        let left = ui.available_size_before_wrap().x;
        ComboBox::from_id_salt("patch-page")
            .width(left.max(LEAST) - 2.0 * ui.spacing().button_padding.x)
            .truncate()
            .selected_text(lab.page.caption())
            .show_list(ui, "Page", "Pages", |ui| {
                for page in PatchPage::ALL {
                    ui.list_value(&mut lab.page, page, page.caption())
                        .named(speech::page_name(page));
                }
            })
            .response
            .id
    })
}

pub fn tabs(ui: &mut Ui, lab: &mut PatchLab) -> egui::Id {
    let mut shown = egui::Id::NULL;
    for page in PatchPage::ALL {
        crate::layout::wrap_before_a_button(ui, page.caption());
        let button = egui::Button::new(page.caption())
            .selected(lab.page == page)
            .wrap_mode(egui::TextWrapMode::Extend);
        let (button, pressed) =
            controls::readable(ui, ("page", page), button, speech::page_name(page));
        if pressed {
            lab.page = page;
        }
        if lab.page == page {
            shown = button.id;
        }
    }
    shown
}

/// Draws the page shown. While another patch is compared, its controls say that patch's values
/// and change none. Gives what the page's commands did, and where a file is asked for.
pub fn show(ui: &mut Ui, lab: &mut PatchLab) -> (Option<String>, Option<LoadInto>) {
    let comparing = lab.is_comparing().then_some(Unavailable::ComparingPatches);
    // Drawn from a copy, so that nothing a page writes can reach the patch compared with.
    let mut compared = comparing.map(|_| lab.patch.clone());
    let page = lab.page;
    let patch = compared.as_mut().unwrap_or(&mut lab.patch);
    let mut bench = Bench {
        slicing: &mut lab.slicing,
        peaks: &mut lab.peaks,
        commands: &mut lab.commands,
        load: None,
    };
    controls::unavailable_while(ui, comparing, |ui| show_page(ui, page, patch, &mut bench));
    let load = bench.load;
    lab.peaks.forget_what_is_not_drawn();
    if lab.commands.is_going() {
        // Where the focus goes may be drawn only in the next frame.
        ui.ctx().request_repaint();
    }
    (lab.commands.finish(), load)
}

fn oscillators(ui: &mut Ui, patch: &mut Patch, bench: &mut Bench<'_>) {
    crate::layout::part(ui, "oscillators", |ui| {
        theme::section(ui, "01 / OSCILLATOR BANK", theme::RED, |ui| {
            show_voice(ui, patch, bench.commands)
        });
    });
}

fn shape(ui: &mut Ui, patch: &mut Patch) {
    crate::layout::part(ui, "shape", |ui| {
        theme::section(ui, "02 / ENVELOPE & FILTER", theme::IVORY, |ui| {
            show_shape(ui, patch)
        });
    });
}

fn show_page(ui: &mut Ui, page: PatchPage, patch: &mut Patch, bench: &mut Bench<'_>) {
    fold(
        ui,
        "preset-and-output",
        "Preset and output",
        false,
        false,
        |ui| show_output(ui, patch),
    );
    ui.add_space(8.0);
    match page {
        PatchPage::Voice => {
            if crate::layout::of(ui.ctx()).is_wide() {
                ui.columns(2, |columns| {
                    oscillators(&mut columns[0], patch, bench);
                    shape(&mut columns[1], patch);
                });
            } else {
                oscillators(ui, patch, bench);
                ui.add_space(10.0);
                shape(ui, patch);
            }
        }
        PatchPage::Samples => {
            theme::section(ui, "SAMPLE OSCILLATOR / KEY MAPPING", theme::RED, |ui| {
                show_samples(ui, patch, bench)
            })
        }
        PatchPage::Modulation => {
            theme::section(ui, "ENVELOPES / MODULATION MATRIX", theme::PURPLE, |ui| {
                show_motion(ui, patch, bench.commands)
            })
        }
        PatchPage::Effects => theme::section(ui, "INSTRUMENT INSERTS", theme::GREEN, |ui| {
            show_effects(ui, patch)
        }),
        PatchPage::Performance => theme::section(ui, "PERFORMANCE PATCHBAY", theme::PURPLE, |ui| {
            show_performance_patchbay(ui, patch, bench.commands)
        }),
    }
}

/// How wide a rail is here: the page, up to where a longer one would be no easier to set.
fn rail_width(ui: &Ui) -> f32 {
    ui.available_width().min(460.0)
}

/// A heading that shows and hides what is under it and says which, open at first where
/// `open_at_first`, and opened by `opens`, for a control under it that is given the focus. What it
/// shows is all there at once: a control still unfolding could not be reached by the next key.
fn fold(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    title: impl Into<String>,
    open_at_first: bool,
    opens: bool,
    contents: impl FnOnce(&mut Ui),
) {
    let title = title.into();
    let heading = egui::CollapsingHeader::new(&title)
        .id_salt(id)
        .default_open(open_at_first)
        .open(opens.then_some(true))
        .show(ui, contents)
        .header_response;
    let context = ui.ctx();
    let shown = egui::collapsing_header::CollapsingState::load(context, heading.id)
        .map_or(open_at_first, |state| state.is_open());
    context.animate_bool_with_time(heading.id, shown, 0.0);
    if heading.changed() {
        context.request_repaint();
    }
    heading.named(speech::fold(&title, shown));
}

fn show_output(ui: &mut Ui, patch: &mut Patch) {
    let name = |control: &str| control_name(Owner::Patch, control);
    let width = rail_width(ui);
    ui.horizontal_wrapped(|ui| {
        ui.label("Patch name");
        controls::field(ui, "patch-name", &mut patch.name, &name("name"), 200.0);
    });
    ui.add(
        Rail::new(
            &mut patch.gain,
            0.0..=1.0,
            "patch-gain",
            "GAIN",
            &name("gain"),
            width,
        )
        .unit(Unit::Percent),
    );
    ui.add(
        Rail::new(
            &mut patch.sample_rate,
            8_000..=192_000,
            "sample-rate",
            "SAMPLE RATE",
            &name("sample rate"),
            width,
        )
        .unit(Unit::Hertz)
        .step(50.0),
    );
    controls::switch(
        ui,
        "pitch-tracking",
        &mut patch.pitch_tracking,
        "KEY TRACK",
        &name("follows the keys' pitch"),
    );
    ui.add(
        Rail::new(
            &mut patch.duration_seconds,
            0.001..=60.0,
            "duration",
            "DURATION",
            &name("duration"),
            width,
        )
        .unit(Unit::Seconds)
        .step(MILLISECOND)
        .logarithmic_from(MILLISECOND),
    );
    for (index, gain) in patch.send_gains.iter_mut().enumerate() {
        ui.add(
            Rail::new(
                gain,
                0.0..=1.0,
                ("patch-send", index),
                &format!("SEND {}", crate::speech::mixer::send_letter(index)),
                &name(&speech::send_level(index)),
                width,
            )
            .unit(Unit::Percent)
            .explained(
                "Saved with the patch and applied when it is assigned; later mixer edits stay with \
             the project",
            ),
        );
    }
    ui.horizontal_wrapped(|ui| {
        let mut has_program = patch.midi_program.is_some();
        if controls::switch(
            ui,
            "general-midi-program",
            &mut has_program,
            "GM",
            &name("has a General MIDI program"),
        )
        .changed()
        {
            patch.midi_program = has_program.then_some(80);
        }
        if let Some(program) = &mut patch.midi_program {
            ui.add(Rail::new(
                program,
                0..=127,
                "midi-program",
                "PROGRAM",
                &name("General MIDI program"),
                240.0,
            ));
        }
    });
    ui.add(
        Rail::new(
            &mut patch.pitch_bend_range_semitones,
            0.01..=24.0,
            "bend-range",
            "BEND RANGE",
            &name("bend range"),
            width,
        )
        .unit(Unit::Semitones)
        .explained(
        "Standalone patch default. The track's Performance bend range controls the live keyboard.",
    ),
    );
    ui.add(
        Rail::new(
            &mut patch.pitch_gain_per_octave,
            -2.0..=2.0,
            "gain-per-octave",
            "GAIN / OCTAVE",
            &name("gain per octave"),
            width,
        )
        .step(0.01)
        .explained("Positive values favor low notes; zero keeps gain even across the keyboard"),
    );
    ui.add(Rail::new(
        &mut patch.seed,
        0..=u32::MAX,
        "noise-seed",
        "NOISE SEED",
        &name("noise seed"),
        width,
    ));
    ui.label(
        egui::RichText::new(
            "Voice edits sound on the next note · Save & assign updates this draft to the track",
        )
        .small()
        .color(theme::MUTED),
    );
}

fn show_effects(ui: &mut Ui, patch: &mut Patch) {
    ui.heading("Insert 1 · Waveshaper");
    let mut waveshaper_enabled = patch.waveshaper.is_some();
    if controls::switch(
        ui,
        "enable-waveshaper",
        &mut waveshaper_enabled,
        "DRIVE",
        "Waveshaper",
    )
    .changed()
    {
        patch.waveshaper = waveshaper_enabled.then_some(Waveshaper::default());
    }
    if let Some(waveshaper) = &mut patch.waveshaper {
        controls::owner(ui, "waveshaper", |ui| {
            let effect = EffectType::Waveshaper;
            effect_ui::waveshaper_controls(ui, waveshaper, EffectPlace::Patch { effect })
        });
    }

    ui.label(
        egui::RichText::new("Timeline CC: 20 drive · 21 contour · 22 level")
            .small()
            .color(theme::MUTED),
    );
    ui.heading("Insert 2 · Delay");
    let mut delay_enabled = patch.delay.is_some();
    if controls::switch(ui, "enable-delay", &mut delay_enabled, "DELAY", "Delay").changed() {
        patch.delay = delay_enabled.then_some(Delay::default());
    }
    if let Some(delay) = &mut patch.delay {
        controls::owner(ui, "delay", |ui| {
            let effect = EffectType::Delay;
            effect_ui::delay_controls(ui, delay, EffectPlace::Patch { effect })
        });
        ui.label(
            egui::RichText::new(
                "Timeline CC: 23 time (overrides beat sync) · 24 feedback · 25 wet mix",
            )
            .small()
            .color(theme::MUTED),
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resetting_an_unassigned_draft_does_not_claim_it_is_saved() {
        let mut lab = super::PatchLab::new_preset(0);
        lab.patch.gain = 0.123;
        lab.reset();
        assert!(lab.has_unsaved_changes());
        lab.mark_written(lab.patch.clone(), "saved.json".into());
        assert!(!lab.has_unsaved_changes());
        lab.duplicate();
        lab.reset();
        assert!(lab.has_unsaved_changes());
    }

    use super::*;

    #[test]
    fn duplicate_and_reset_preserve_identity_and_track_assignment() {
        let patch = Patch {
            name: "Preserved name".to_owned(),
            midi_program: Some(42),
            ..Patch::default()
        };
        let mut lab = PatchLab::new(patch.clone(), "patches/lead.json".to_owned(), 2);
        lab.patch.gain = 0.4;
        lab.duplicate();
        let duplicated = lab.patch.clone();

        assert_eq!(lab.file_name, "patches/lead-copy.json");
        assert_eq!(lab.save_file_name(), "lead-copy.json");
        assert_eq!(lab.patch.name, "Preserved name");
        assert_eq!(lab.patch.midi_program, Some(42));
        assert_eq!(lab.track_index, 2);

        lab.patch.name = "Temporary edit".to_owned();
        lab.patch.midi_program = None;
        lab.reset();
        assert_eq!(lab.patch, duplicated);
        assert_eq!(lab.file_name, "patches/lead-copy.json");
        assert_eq!(lab.track_index, 2);
        assert_ne!(lab.patch, patch);
    }

    #[test]
    fn compare_parks_and_restores_edits_without_losing_dirty_state() {
        let original = Patch {
            name: "Original".to_owned(),
            gain: 0.8,
            ..Patch::default()
        };
        let mut lab = PatchLab::new(original.clone(), "lead.json".to_owned(), 0);
        lab.patch.gain = 0.25;
        lab.patch.send_gains = [0.5, 0.75];

        lab.toggle_compare();
        assert!(lab.is_comparing());
        assert_eq!(lab.patch, original);
        assert!(lab.has_unsaved_changes());

        lab.toggle_compare();
        assert!(!lab.is_comparing());
        assert_eq!(lab.patch.gain, 0.25);
        assert_eq!(lab.patch.send_gains, [0.5, 0.75]);
        assert!(lab.has_unsaved_changes());

        lab.toggle_compare();
        lab.reset();
        assert!(!lab.is_comparing());
        assert_eq!(lab.patch, original);
        assert!(!lab.has_unsaved_changes());
    }

    #[test]
    #[ignore = "requires a virtual ALSA null input and MIDI_EVIL_VIRTUAL_AUDIO_SMOKE=1"]
    fn virtual_microphone_records_and_embeds_in_osc_a() {
        assert!(
            std::env::var_os("MIDI_EVIL_VIRTUAL_AUDIO_SMOKE").is_some(),
            "set MIDI_EVIL_VIRTUAL_AUDIO_SMOKE=1 only with a virtual ALSA null input"
        );
        let mut lab = PatchLab::new_preset(0);
        lab.start_recording().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        lab.stop_recording().unwrap();
        let oscillator = &lab.patch.oscillators[0];
        assert_eq!(oscillator.waveform, Waveform::Sample);
        let sample = oscillator.sample.as_ref().unwrap();
        assert_eq!(sample.name, "Microphone");
        assert!(!sample.samples.is_empty());
        assert!(sample.samples.iter().all(|sample| sample.is_finite()));
        assert!((8_000..=192_000).contains(&sample.sample_rate));
        assert!(sample.samples.len() <= sample.sample_rate as usize * 30);
        sample.validate().unwrap();
    }

    #[test]
    fn saving_establishes_a_new_reset_point_without_changing_the_track() {
        let mut lab = PatchLab::new_preset(1);
        lab.patch.name = "Saved patch".to_owned();
        lab.mark_written(lab.patch.clone(), "patches/saved.json".to_owned());
        lab.patch.name = "Unsaved edit".to_owned();
        lab.reset();

        assert_eq!(lab.patch.name, "Saved patch");
        assert_eq!(lab.file_name, "patches/saved.json");
        assert_eq!(lab.track_index, 1);
    }

    #[test]
    fn performance_tab_manages_twelve_routes_and_compare_reset_save() {
        let context = egui::Context::default();
        context.enable_accesskit();
        theme::install(&context);
        let mut lab = PatchLab::new(
            evil_synth::preset("lead").unwrap(),
            "lead.json".to_owned(),
            0,
        );
        lab.page = PatchPage::Performance;

        let click_button =
            |ui_events: &mut Vec<egui::Event>, output: &egui::FullOutput, label: &str| {
                let update = output.platform_output.accesskit_update.as_ref().unwrap();
                let node_id = update
                    .nodes
                    .iter()
                    .find_map(|(id, node)| (node.label() == Some(label)).then_some(*id))
                    .unwrap_or_else(|| panic!("missing button {label}"));
                ui_events.push(egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target_tree: egui::accesskit::TreeId::ROOT,
                        target_node: node_id,
                        data: None,
                    },
                ));
            };

        // Opening the Performance tab keeps legacy `performance: None`.
        let mut output = crate::headless_frame::run(
            &context,
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1_000.0, 700.0),
                )),
                ..Default::default()
            },
            |ui| {
                show(ui, &mut lab);
            },
        );
        assert!(lab.patch.performance.is_none());

        // Add routes up to the 12-route limit via UI actions.
        while lab.patch.effective_performance_routes().len() < PERFORMANCE_ROUTE_LIMIT {
            let mut events = Vec::new();
            click_button(&mut events, &output, "Add route");
            output = crate::headless_frame::run(
                &context,
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1_000.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    show(ui, &mut lab);
                },
            );
        }
        assert_eq!(
            lab.patch.performance.as_ref().unwrap().routes.len(),
            PERFORMANCE_ROUTE_LIMIT
        );
        lab.patch.performance_mut_or_insert_legacy().values[4] = 0.85;
        let base_filter = lab.patch.filter.clone();

        // Compare swaps back to original without losing edited performance routes, and Save keeps both.
        lab.toggle_compare();
        assert!(lab.patch.performance.is_none());
        lab.toggle_compare();
        assert_eq!(
            lab.patch.performance.as_ref().unwrap().routes.len(),
            PERFORMANCE_ROUTE_LIMIT
        );
        assert_eq!(lab.patch.filter, base_filter);

        lab.mark_written(lab.patch.clone(), "saved.json".to_owned());
        assert!(!lab.has_unsaved_changes());
        lab.patch.performance_mut_or_insert_legacy().values[0] = 0.1;
        assert!(lab.has_unsaved_changes());
        lab.reset();
        assert!(!lab.has_unsaved_changes());
        assert!((lab.patch.effective_performance_values()[4] - 0.85).abs() < 1e-6);
    }
}

#[cfg(test)]
#[path = "controls/patch_tests.rs"]
mod hardware_tests;
