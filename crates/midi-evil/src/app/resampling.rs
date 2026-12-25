//! Rendering a section of the song into oscillator A of the draft it was asked for: what is
//! refused before anything is rendered, and what becomes of the sound once it is, when the draft
//! may have been edited, put aside or replaced meanwhile. Where renders run elsewhere the front end
//! hands the sound over as the render ends, and it is held here while another question is open.

use evil_synth::{MAX_SAMPLE_SECONDS, SampleOscillator, StereoSound};

use std::collections::HashMap;

use super::question::{Asking, Reply};
use super::*;
use crate::files_elsewhere::LIVE_SAMPLE_LIMIT_BYTES;
use crate::patch_lab::{LoadInto, Replaced};
use crate::preview_output::PreviewSound;
use crate::speech::synth::{self as speech, WhichDraft};

const OSCILLATOR_A: LoadInto = LoadInto::Oscillator(0);

/// The draft a section renders for, found again by its number, and what a sound put into its
/// oscillator A would replace.
pub(super) struct ResampleFor {
    draft: u64,
    edits: u64,
    replaces: Option<Replaced>,
}

impl ResampleFor {
    pub fn draft(lab: &mut PatchLab) -> Self {
        Self {
            draft: lab.number(),
            edits: lab.count_edits(),
            replaces: lab.replaced_by(OSCILLATOR_A),
        }
    }

    fn was_changed_meanwhile(&self, lab: &mut PatchLab) -> bool {
        lab.count_edits() != self.edits && lab.replaced_by(OSCILLATOR_A) != self.replaces
    }
}

/// A section rendered and not yet in its draft: another question is open, or its own is.
pub(super) struct ResampledSection {
    asked: ResampleFor,
    sample: SampleOscillator,
    seconds: f64,
}

/// Where a synth draft is, found by its number.
pub(super) enum DraftIs {
    Shown,
    /// Kept for an instrument that is not the selected track's, and the first track that plays it.
    Parked {
        instrument: usize,
        track: String,
    },
}

impl DraftIs {
    /// The same as what a sentence says of a sound put into the draft.
    pub(super) fn which(&self, lab: &PatchLab) -> WhichDraft<'_> {
        match self {
            Self::Parked { track, .. } => WhichDraft::Parked { track },
            Self::Shown if lab.is_comparing() => WhichDraft::KeptAside,
            Self::Shown => WhichDraft::Shown,
        }
    }
}

impl StudioApp {
    /// Renders the transport's section to embed in `lab`'s patch. Refused aloud, with nothing ended
    /// and nothing rendered, when it is more than this platform renders.
    pub(super) fn resample_section(&mut self, lab: &mut PatchLab) {
        if self.resampled.take().is_some() {
            self.report(speech::EARLIER_SECTION_NOT_USED);
        }
        let (start_tick, end_tick) = self.transport.range();
        let resample = PendingRender::Resample {
            into: Box::new(ResampleFor::draft(lab)),
            start_tick,
            end_tick,
        };
        if !self.start_render_within(resample, Some(self.platform())) {
            self.report(crate::speech::TOO_MUCH_TO_RENDER);
        }
    }

    /// The bytes the application will hold of a section, beside what the render takes: all a
    /// sample may be where its length is not known before it is rendered.
    pub(super) fn section_bytes(&self, start_tick: u64, end_tick: Option<u64>) -> usize {
        let sample_rate = self.project.sample_rate;
        let most = most_frames(sample_rate);
        let frames = end_tick
            .and_then(|end| {
                let timing = self.project.timing().ok()?;
                let seconds = timing.seconds_at(end) - timing.seconds_at(start_tick);
                Some((seconds * f64::from(sample_rate)).round() as usize)
            })
            .map_or(most, |frames| frames.min(most));
        frames * 2 * size_of::<f32>()
    }

    /// Why a section to resample is not rendered, where it is one: no note begins before its end,
    /// or it is longer than a sample is. To a loop end its length is known to the frame, since
    /// the render is cut there; without one only the last note's end is. What rings on from
    /// earlier notes is known once it is rendered, so a section of tails alone is rendered, and
    /// its length and its silence are judged then. A song that cannot be read is left for the
    /// render to refuse.
    pub(super) fn section_refused(&self, action: &PendingRender) -> Option<String> {
        let PendingRender::Resample {
            start_tick,
            end_tick,
            ..
        } = *action
        else {
            return None;
        };
        let timing = self.project.timing().ok()?;
        // A take still running may hold what sounds; it is judged once it is in the song.
        if !a_note_begins_before(&self.project, end_tick) && self.recorder.is_none() {
            return Some(speech::NOTHING_SOUNDS.to_owned());
        }
        let sample_rate = self.project.sample_rate;
        let frame = |tick| (timing.seconds_at(tick) * f64::from(sample_rate)).round() as usize;
        let end = end_tick
            .or_else(|| last_synth_note_ends(&self.project).filter(|end| *end > start_tick))?;
        if self.files_broken(files_elsewhere::Broken::SectionLengthJudgedOnceRendered) {
            return None;
        }
        too_long(frame(end).saturating_sub(frame(start_tick)), sample_rate)
    }

    /// The number of every draft a section is being rendered for, waits to be, or waits to go into.
    pub(super) fn drafts_awaiting_a_section(&self) -> impl Iterator<Item = u64> {
        let queued = self.queued_render.as_ref().map(|accepted| &accepted.action);
        let rendering = [self.pending_render.as_ref(), queued]
            .into_iter()
            .flatten()
            .filter_map(|action| match action {
                PendingRender::Resample { into, .. } => Some(into.draft),
                _ => None,
            });
        rendering.chain(self.resampled.as_ref().map(|section| section.asked.draft))
    }

    /// A section was rendered: its sound is the application's from here on, taken from the front
    /// end that holds it before anything is asked, so nothing played meanwhile takes it away.
    pub(super) fn section_rendered(&mut self, asked: ResampleFor, sound: PreviewSound) {
        let sound = match sound {
            PreviewSound::Samples(sound) => Ok(sound),
            PreviewSound::Held(held) => {
                let frames = usize::try_from(held.frames).unwrap_or(usize::MAX);
                match too_long(frames, held.sample_rate) {
                    Some(refusal) => {
                        self.render_elsewhere.let_go(held);
                        Err(refusal)
                    }
                    None => {
                        if self.files_broken(files_elsewhere::Broken::SectionLetGoUntaken) {
                            self.render_elsewhere.let_go(held);
                        }
                        self.render_elsewhere
                            .take(held)
                            .ok_or_else(|| speech::not_resampled("its sound is gone"))
                    }
                }
            }
        };
        match sound.and_then(|sound| section_of(asked, sound)) {
            Ok(section) => {
                self.resampled = Some(section);
                self.poll_the_section();
            }
            Err(refusal) => self.report(refusal),
        }
    }

    /// Puts a rendered section into the draft it was asked for once no question is open, wherever
    /// that draft now is, and says so; or asks first, or says why not.
    pub(super) fn poll_the_section(&mut self) {
        if self.question_is_open() {
            return;
        }
        let Some(section) = self.resampled.take() else {
            return;
        };
        if let Some(refusal) = self.section_not_wanted(&section) {
            self.report(refusal);
            return;
        }
        let changed = self
            .draft_numbered(section.asked.draft)
            .is_some_and(|lab| section.asked.was_changed_meanwhile(lab));
        if !changed || self.files_broken(files_elsewhere::Broken::PutWithoutLookingAgain) {
            self.put_the_section(section);
            return;
        }
        self.stop_keyboard();
        self.beats.stop();
        if self.platform().keeps_files_elsewhere() {
            self.resampled = Some(section);
            self.ask(
                Asking::ReplaceOscillatorA,
                speech::CHANGED_MEANWHILE_TITLE,
                speech::OSCILLATOR_A_CHANGED.to_owned(),
            );
            return;
        }
        // The desktop's question stops every frame until it is answered, so nothing held would be
        // let go meanwhile; nor can the draft change before the answer.
        self.keyboard.a_dialog_stopped_the_frame();
        if self.dialogs.confirm(
            speech::CHANGED_MEANWHILE_TITLE,
            speech::OSCILLATOR_A_CHANGED,
        ) {
            self.put_the_section(section);
        } else {
            self.report(speech::KEPT_OSCILLATOR_A);
        }
    }

    pub(super) fn replace_oscillator_a_answered(&mut self, reply: Reply) {
        let Some(section) = self.resampled.take() else {
            return;
        };
        if reply == Reply::No {
            self.report(speech::KEPT_OSCILLATOR_A);
            return;
        }
        match self.section_not_wanted(&section) {
            Some(refusal) => self.report(refusal),
            None => self.put_the_section(section),
        }
    }

    fn section_not_wanted(&mut self, section: &ResampledSection) -> Option<String> {
        if self.where_the_draft_is(section.asked.draft).is_none() {
            return Some(speech::RESAMPLED_DRAFT_IS_GONE.to_owned());
        }
        self.draft_numbered(section.asked.draft)?
            .refuses_a_sound(OSCILLATOR_A)
            .map(|reason| crate::speech::unavailable_reason(reason).to_owned())
    }

    fn put_the_section(&mut self, section: ResampledSection) {
        let said = self.put_the_section_in_its_draft(section);
        self.report(said);
    }

    fn put_the_section_in_its_draft(&mut self, section: ResampledSection) -> String {
        // The desktop's sounds are played from the memory they are in, whatever they come to.
        let most = if self.platform().keeps_files_elsewhere() {
            LIVE_SAMPLE_LIMIT_BYTES
        } else {
            usize::MAX
        };
        let gone = || speech::RESAMPLED_DRAFT_IS_GONE.to_owned();
        let Some(whose) = self.where_the_draft_is(section.asked.draft) else {
            return gone();
        };
        let Some(lab) = self.draft_numbered(section.asked.draft) else {
            return gone();
        };
        let Some(with) = lab.with_sample(OSCILLATOR_A, section.sample) else {
            return gone();
        };
        if with.bytes > most {
            return speech::no_room_for(speech::SECTION, with.bytes, most);
        }
        lab.take(with);
        speech::resampled(section.seconds, whose.which(lab))
    }

    pub(super) fn draft_numbered(&mut self, number: u64) -> Option<&mut PatchLab> {
        self.patch_lab
            .as_mut()
            .into_iter()
            .chain(self.drafts.parked_synths())
            .find(|lab| lab.number() == number)
    }

    /// Where the draft with this number is; `None` where it is gone, or where its track was
    /// deleted: nothing shows it again but an undo of that.
    pub(super) fn where_the_draft_is(&self, number: u64) -> Option<DraftIs> {
        if self
            .patch_lab
            .as_ref()
            .is_some_and(|lab| lab.number() == number)
        {
            return Some(DraftIs::Shown);
        }
        let instrument = self.drafts.instrument_of_a_parked_synth(number)?;
        let track = self.track_playing(instrument)?;
        Some(DraftIs::Parked { instrument, track })
    }

    /// The name of the first track that plays an instrument.
    pub(super) fn track_playing(&self, instrument: usize) -> Option<String> {
        self.project
            .tracks
            .iter()
            .find(|track| track.instrument == instrument)
            .map(|track| track.name.clone())
    }
}

/// Whether any track that is not muted has a note that begins before `end_tick`. No pattern is laid
/// out, and each is looked at once, here and in [`last_synth_note_ends`]: a long song has millions
/// of notes, and both are asked where a frame waits for the answer.
pub(super) fn a_note_begins_before(project: &Project, end_tick: Option<u64>) -> bool {
    let end_tick = end_tick.unwrap_or(u64::MAX);
    let first = |notes: &[evil_project::Note]| notes.iter().map(|note| note.start_tick).min();
    let first_of_patterns: Vec<_> = project
        .patterns
        .iter()
        .map(|pattern| first(&pattern.notes))
        .collect();
    let sounding = project.tracks.iter().filter(|track| !track.muted);
    sounding
        .flat_map(|track| {
            let of_its_parts = track.parts.iter().filter_map(|part| {
                first_of_patterns[part.pattern]
                    .filter(|first| *first < part.length_ticks)
                    .map(|first| part.start_tick.saturating_add(first))
            });
            of_its_parts.chain(first(&track.notes))
        })
        .any(|start| start < end_tick)
}

/// When the last note of the tracks that play a synth is let go, if there is one. Drum notes say
/// nothing of a song's length: a pad rings for as long as its sample does, and one that is empty,
/// or that the kit does not have, does not ring.
pub(super) fn last_synth_note_ends(project: &Project) -> Option<u64> {
    let mut looked_at = HashMap::new();
    let mut last = None;
    for track in project.tracks.iter().filter(|track| !track.muted) {
        if let InstrumentSource::DrumKit { .. } = project.instruments[track.instrument].source {
            continue;
        }
        last = last.max(NotesEnd::of(&track.notes).begun_by(u64::MAX));
        for part in &track.parts {
            let pattern = &project.patterns[part.pattern];
            let Some(room) = part.length_ticks.checked_sub(1) else {
                continue;
            };
            let Some(repeats) = room.checked_div(pattern.length_ticks) else {
                continue;
            };
            let notes = looked_at
                .entry(part.pattern)
                .or_insert_with(|| NotesEnd::of(&pattern.notes));
            let last_repeat = part.start_tick + repeats * pattern.length_ticks;
            let in_the_last = notes
                .begun_by(room % pattern.length_ticks)
                .map(|end| last_repeat.saturating_add(end));
            // Its later notes are cut from the last repeat, and are whole in the one before.
            let in_the_one_before = notes
                .begun_by(u64::MAX)
                .filter(|_| repeats > 0)
                .map(|end| (last_repeat - pattern.length_ticks).saturating_add(end));
            last = last.max(in_the_last).max(in_the_one_before);
        }
    }
    last
}

/// Each start of some notes, in order, with when the last of those begun by then is let go.
struct NotesEnd(Vec<(u64, u64)>);

impl NotesEnd {
    fn of(notes: &[evil_project::Note]) -> Self {
        let mut ends: Vec<_> = notes
            .iter()
            .map(|note| {
                let end = note.start_tick.saturating_add(note.duration_ticks);
                (note.start_tick, end)
            })
            .collect();
        ends.sort_unstable();
        let mut last = 0;
        for (_, end) in &mut ends {
            last = last.max(*end);
            *end = last;
        }
        Self(ends)
    }

    fn begun_by(&self, tick: u64) -> Option<u64> {
        let begun = self.0.partition_point(|(start, _)| *start <= tick);
        self.0[..begun].last().map(|(_, end)| *end)
    }
}

/// Whether a sound stays under half a step of 16-bit audio, as the end of a release does long
/// before it is truly nothing.
fn is_silent(sound: &StereoSound) -> bool {
    const HALF_A_STEP: f32 = 0.5 / 32_768.0;
    sound
        .left
        .iter()
        .chain(&sound.right)
        .all(|sample| sample.abs() < HALF_A_STEP)
}

/// The sound of a section as a sample, or why it is none.
fn section_of(asked: ResampleFor, sound: StereoSound) -> Result<ResampledSection, String> {
    if let Some(refusal) = too_long(sound.left.len(), sound.sample_rate) {
        return Err(refusal);
    }
    if is_silent(&sound) {
        return Err(speech::NOTHING_SOUNDS.to_owned());
    }
    let seconds = sound.left.len() as f64 / f64::from(sound.sample_rate);
    let sample = SampleOscillator::from_stereo("Project section", sound)
        .map_err(|error| speech::not_resampled(&error.to_string()))?;
    Ok(ResampledSection {
        asked,
        sample,
        seconds,
    })
}

fn most_frames(sample_rate: u32) -> usize {
    sample_rate as usize * MAX_SAMPLE_SECONDS as usize
}

fn too_long(frames: usize, sample_rate: u32) -> Option<String> {
    (frames > most_frames(sample_rate)).then(|| {
        speech::section_too_long(frames as f64 / f64::from(sample_rate), MAX_SAMPLE_SECONDS)
    })
}
