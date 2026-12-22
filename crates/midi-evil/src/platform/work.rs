//! The events a render or an export lays out, counted without laying them out. Resolving a song
//! lays each part out repeat by repeat: a part costs its repeats, the last partial one whole,
//! times its pattern's events, so an empty pattern, which expansion skips, costs nothing; a track
//! costs that for each part and one for each of its own events. A pattern's events are counted
//! once a pattern and read once a pattern, never once a part, so no judge costs the parts times
//! their patterns' events; the walks the estimate makes of a song use the same facts.

use evil_project::{Part, Pattern, Project, Track};

use super::{automates_a_send, voice_controller_count};

/// The most events a browser render or export may lay out, counted as above, judged before any
/// walk of the project and before anything is gathered for it. The costliest shape to lay out on
/// the page is parts of a dense pattern overlapping one another: at four million the gather's
/// layout took 461 ms in Firefox and 251 in Chromium, under the half second a frame may take,
/// and at five million 607 in Firefox, over it. Notes alone took 133 ms at four million in
/// Firefox, and 184 at five. It is stricter than the project's own expansion budget of five
/// million, which every render on every platform meets as it expands parts: this one is the
/// browser's, judged before the page lays anything out, and it counts a track's own events too.
pub(super) const RENDER_LIMIT_EVENTS: u64 = 4_000_000;

/// The most steps of the tempo-map walks a command may take, about two minutes of the slower
/// browser's: a render finds an event's time by walking the map from its start, so its walks are
/// its events times the map's steps, as a zip's are its entries'.
pub(super) const TEMPO_WORK_LIMIT: u64 = 50_000_000_000;

/// The passes over the map a render of a range makes besides its events' walks: the table it
/// builds, and the lookup of the range's crop.
const RENDER_TEMPO_PASSES: u64 = 2;

/// The steps of one walk of `project`'s tempo map, its first tempo among them.
pub(super) fn tempo_steps(project: &Project) -> u64 {
    (project.tempo_changes.len() as u64).saturating_add(1)
}

/// The steps of the tempo-map walks of `passes` passes over a map of `steps` steps and of laying
/// out `events`: a note can walk the map for its start, end and start beat; other events need at
/// most one walk.
pub(super) fn tempo_work(steps: u64, passes: u64, events: u64) -> u64 {
    steps.saturating_mul(passes.saturating_add(events.saturating_mul(3)))
}

/// The steps of the tempo-map walks a render of `project` laying out `events` takes.
pub(super) fn render_tempo_work(project: &Project, events: u64) -> u64 {
    tempo_work(tempo_steps(project), RENDER_TEMPO_PASSES, events)
}

/// A track's own events before `end_tick`, its parts apart.
pub(super) fn direct_event_count(track: &Track, end_tick: Option<u64>) -> u64 {
    let before_end = |tick| end_tick.is_none_or(|end| tick < end);
    [
        track
            .notes
            .iter()
            .filter(|note| before_end(note.start_tick))
            .count(),
        track
            .pitch_bends
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
        track
            .aftertouch
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
        track
            .controllers
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
        track
            .mixer_automation
            .iter()
            .filter(|event| before_end(event.tick))
            .count(),
    ]
    .iter()
    .map(|count| *count as u64)
    .fold(0, u64::saturating_add)
}

/// The events a render or an export of `project` lays out before `end_tick`: every track's, or
/// every unmuted track's when muted ones are left out, as a render leaves them — silent, empty
/// and controller-only tracks alike, since each is laid out before it is known to be silent.
/// Counted from each pattern once and each part once, stopping as soon as the count passes the
/// browser's bound.
pub(super) fn expanded_event_count(
    project: &Project,
    end_tick: Option<u64>,
    muted_counted: bool,
) -> u64 {
    let pattern_events: Vec<u64> = project.patterns.iter().map(Pattern::event_count).collect();
    let mut events = 0_u64;
    for track in project
        .tracks
        .iter()
        .filter(|track| muted_counted || !track.muted)
    {
        events = events.saturating_add(direct_event_count(track, end_tick));
        for part in track
            .parts
            .iter()
            .filter(|part| end_tick.is_none_or(|end| part.start_tick < end))
        {
            let Some(pattern) = project.patterns.get(part.pattern) else {
                continue;
            };
            let repeats = part_length_before(part, end_tick).div_ceil(pattern.length_ticks.max(1));
            events = events.saturating_add(
                repeats.saturating_mul(pattern_events.get(part.pattern).copied().unwrap_or(0)),
            );
            if events > RENDER_LIMIT_EVENTS {
                return events;
            }
        }
    }
    events
}

/// What the judges need of a pattern, read once.
#[derive(Debug, Clone, Default)]
pub(super) struct PatternFacts {
    pub(super) length_ticks: u64,
    /// Every kind of event `expand_part` lays out for each repeat.
    pub(super) events: u64,
    pub(super) voice_controllers: u64,
    pub(super) longest_note_ticks: u64,
    pub(super) automates_a_send: bool,
    /// Note starts within the pattern's length in order, with the latest end of the notes up to
    /// and including each and of those from each on.
    starts: Vec<u64>,
    latest_end_up_to: Vec<u64>,
    latest_end_from: Vec<u64>,
    /// The longest note that starts past the pattern's length, which only an invalid pattern
    /// holds.
    longest_past_the_length: Option<u64>,
}

impl PatternFacts {
    pub(super) fn of(pattern: &Pattern) -> Self {
        let read = read_events(pattern);
        let length_ticks = pattern.length_ticks.max(1);
        let mut inside: Vec<(u64, u64)> = read
            .notes
            .iter()
            .filter(|note| note.start_tick < length_ticks)
            .map(|note| {
                (
                    note.start_tick,
                    note.start_tick.saturating_add(note.duration_ticks),
                )
            })
            .collect();
        inside.sort_unstable();
        let mut latest_end_up_to = Vec::with_capacity(inside.len());
        let mut latest = 0;
        for (_, end) in &inside {
            latest = latest.max(*end);
            latest_end_up_to.push(latest);
        }
        let mut latest_end_from = vec![0; inside.len()];
        let mut latest = 0;
        for (index, (_, end)) in inside.iter().enumerate().rev() {
            latest = latest.max(*end);
            latest_end_from[index] = latest;
        }
        Self {
            length_ticks,
            events: pattern.event_count(),
            voice_controllers: voice_controller_count(read.controllers, None),
            longest_note_ticks: read
                .notes
                .iter()
                .map(|note| note.duration_ticks)
                .max()
                .unwrap_or(0),
            automates_a_send: automates_a_send(read.mixer_automation),
            starts: inside.iter().map(|(start, _)| *start).collect(),
            latest_end_up_to,
            latest_end_from,
            longest_past_the_length: read
                .notes
                .iter()
                .filter(|note| note.start_tick >= length_ticks)
                .map(|note| note.duration_ticks)
                .max(),
        }
    }

    /// The pattern's length, at least a tick: the facts of a part whose pattern is missing are
    /// the default ones, of no length and no events, and cost nothing.
    fn length(&self) -> u64 {
        self.length_ticks.max(1)
    }

    /// The repeats of this pattern `part` lays out before `end_tick`, the last partial one whole.
    pub(super) fn repeats(&self, part: &Part, end_tick: Option<u64>) -> u64 {
        part_length_before(part, end_tick).div_ceil(self.length())
    }

    /// Where the last of `part`'s notes ends, of those that start before `end_tick` and before
    /// the part's own end; none when none does. Each note of the pattern ends latest in the last
    /// repeat in which it still starts in time: the notes that start up to the last tick's place
    /// in the last repeat end there, and the rest a repeat earlier.
    pub(super) fn last_note_end(&self, part: &Part, end_tick: u64) -> Option<u64> {
        let last_start = part
            .start_tick
            .saturating_add(part.length_ticks)
            .min(end_tick)
            .checked_sub(1)?;
        let offset = last_start.checked_sub(part.start_tick)?;
        let last_repeat = offset / self.length();
        let place = offset % self.length();
        let repeat_start = |repeat: u64| {
            part.start_tick
                .saturating_add(repeat.saturating_mul(self.length()))
        };
        let in_time = self.starts.partition_point(|start| *start <= place);
        let in_the_last = in_time
            .checked_sub(1)
            .map(|index| repeat_start(last_repeat).saturating_add(self.latest_end_up_to[index]));
        let in_the_one_before = last_repeat.checked_sub(1).and_then(|earlier| {
            let latest = *self.latest_end_from.get(in_time)?;
            Some(repeat_start(earlier).saturating_add(latest))
        });
        let past_the_length = self
            .longest_past_the_length
            .map(|duration| last_start.saturating_add(duration));
        [in_the_last, in_the_one_before, past_the_length]
            .into_iter()
            .flatten()
            .max()
    }
}

/// The ticks of `part` before `end_tick`.
fn part_length_before(part: &Part, end_tick: Option<u64>) -> u64 {
    end_tick.map_or(part.length_ticks, |end| {
        part.length_ticks.min(end.saturating_sub(part.start_tick))
    })
}

/// A pattern's events as the judges read them: in tests, counted, so a test can hold that no
/// judge reads a pattern's events more than once a pattern.
struct ReadEvents<'a> {
    notes: &'a [evil_project::Note],
    controllers: &'a [evil_project::ControllerEvent],
    mixer_automation: &'a [evil_project::MixerAutomationEvent],
}

fn read_events(pattern: &Pattern) -> ReadEvents<'_> {
    #[cfg(test)]
    PATTERN_READS.with(|reads| reads.set(reads.get() + 1));
    ReadEvents {
        notes: &pattern.notes,
        controllers: &pattern.controllers,
        mixer_automation: &pattern.mixer_automation,
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static PATTERN_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What the judges know of a project's patterns, each read once.
pub(super) struct SongFacts {
    pub(super) patterns: Vec<PatternFacts>,
}

impl SongFacts {
    pub(super) fn of(project: &Project) -> Self {
        Self {
            patterns: project.patterns.iter().map(PatternFacts::of).collect(),
        }
    }

    /// The facts of `part`'s pattern; none when the part names no pattern, which its render
    /// refuses.
    pub(super) fn of_part(&self, part: &Part) -> Option<&PatternFacts> {
        self.patterns.get(part.pattern)
    }

    /// Where `project` ends, as `Project::end_tick` finds it, without laying a part out.
    pub(super) fn end_tick(&self, project: &Project) -> u64 {
        let tempo_end = project
            .tempo_changes
            .iter()
            .map(|change| change.tick)
            .max()
            .unwrap_or(0);
        project
            .tracks
            .iter()
            .flat_map(|track| {
                let notes = track
                    .notes
                    .iter()
                    .map(|note| note.start_tick.saturating_add(note.duration_ticks));
                let events = track
                    .pitch_bends
                    .iter()
                    .map(|event| event.tick)
                    .chain(track.aftertouch.iter().map(|event| event.tick))
                    .chain(track.controllers.iter().map(|event| event.tick))
                    .chain(track.mixer_automation.iter().map(|event| event.tick));
                let parts = track.parts.iter().flat_map(|part| {
                    let part_end = part.start_tick.saturating_add(part.length_ticks);
                    let notes_end = self
                        .of_part(part)
                        .and_then(|facts| facts.last_note_end(part, u64::MAX));
                    std::iter::once(part_end).chain(notes_end)
                });
                notes.chain(events).chain(parts)
            })
            .fold(tempo_end, u64::max)
    }
}

#[cfg(test)]
mod tests {
    use evil_project::{Instrument, Note, Part, Pattern, Project, Track};

    use super::*;
    use crate::platform::{NoSoundFiles, Platform, WorkBroken, ZipEstimate};
    use crate::render_elsewhere::ZipBatch;

    fn note(start_tick: u64, duration_ticks: u64) -> Note {
        Note {
            pitch: 60,
            velocity: 100,
            start_tick,
            duration_ticks,
        }
    }

    /// One track of `parts` parts of one pattern of `notes`, `length_ticks` long, each part
    /// `part_ticks` long.
    fn parts_of(notes: Vec<Note>, length_ticks: u64, parts: u64, part_ticks: u64) -> Project {
        let mut project = Project::new("Work");
        let instrument = project
            .add_instrument(Instrument::synth("Lead", "lead"))
            .unwrap();
        let pattern = project
            .add_pattern(Pattern {
                name: "Pattern".to_owned(),
                length_ticks,
                notes,
                ..Pattern::default()
            })
            .unwrap();
        project
            .add_track(Track {
                name: "Parts".to_owned(),
                instrument,
                parts: (0..parts)
                    .map(|index| Part {
                        pattern,
                        start_tick: index * part_ticks,
                        length_ticks: part_ticks,
                    })
                    .collect(),
                ..Track::default()
            })
            .unwrap();
        project
    }

    #[test]
    fn a_part_costs_its_repeats_the_last_partial_one_whole_times_its_events() {
        let project = parts_of(vec![note(0, 1), note(5, 1), note(9, 1)], 10, 1, 25);
        assert_eq!(expanded_event_count(&project, None, false), 3 * 3);
        assert_eq!(expanded_event_count(&project, Some(11), false), 2 * 3);
        // Expansion skips an empty pattern, however many repeats it has.
        let empty = parts_of(Vec::new(), 1, 1, 1_000_000);
        assert_eq!(expanded_event_count(&empty, None, false), 0);
    }

    #[test]
    fn muted_tracks_are_uncounted_for_a_render_and_counted_for_an_export() {
        let mut project = parts_of(vec![note(0, 1)], 1, 1, 100);
        project.tracks[0].muted = true;
        project.tracks[0].notes = vec![note(0, 1); 7];
        assert_eq!(expanded_event_count(&project, None, false), 0);
        assert_eq!(expanded_event_count(&project, None, true), 107);
    }

    #[test]
    fn the_song_s_end_is_found_as_laying_it_out_finds_it() {
        for (notes, length, parts, part_ticks) in [
            (vec![note(0, 3), note(7, 40), note(9, 1)], 10, 4, 25),
            (vec![note(2, 1), note(8, 500)], 10, 3, 18),
            (vec![note(0, 1)], 960, 2, 7),
            (Vec::new(), 4, 3, 9),
            (vec![note(3, 2), note(3, 30), note(1, 1)], 5, 5, 11),
        ] {
            let project = parts_of(notes, length, parts, part_ticks);
            let facts = SongFacts::of(&project);
            assert_eq!(facts.end_tick(&project), project.end_tick());
            for end_tick in 1..parts * part_ticks + 2 {
                let laid_out = project.tracks[0]
                    .parts
                    .iter()
                    .filter_map(|part| {
                        let pattern = &project.patterns[part.pattern];
                        let part_end = (part.start_tick + part.length_ticks).min(end_tick);
                        (part.start_tick..part_end)
                            .step_by(pattern.length_ticks as usize)
                            .flat_map(|repeat| {
                                pattern
                                    .notes
                                    .iter()
                                    .filter(move |note| repeat + note.start_tick < part_end)
                                    .map(move |note| repeat + note.start_tick + note.duration_ticks)
                            })
                            .max()
                    })
                    .max();
                let counted = project.tracks[0]
                    .parts
                    .iter()
                    .filter(|part| part.start_tick < end_tick)
                    .filter_map(|part| facts.of_part(part)?.last_note_end(part, end_tick))
                    .max();
                assert_eq!(counted, laid_out, "to {end_tick}");
            }
        }
    }

    #[test]
    fn no_judge_reads_a_pattern_s_events_more_than_once_a_pattern() {
        let project = parts_of(vec![note(0, 1); 50], 10, 10_000, 10);
        let reads_of = |judge: &dyn Fn()| {
            PATTERN_READS.with(|reads| reads.set(0));
            judge();
            PATTERN_READS.with(|reads| reads.get())
        };
        let browser = Platform::Browser;
        assert_eq!(
            reads_of(&|| {
                browser.renders_too_much(&project, &NoSoundFiles, None, 0, Default::default());
            }),
            1
        );
        assert_eq!(
            reads_of(&|| {
                browser.wav_renders_too_much(
                    &project,
                    &NoSoundFiles,
                    0,
                    None,
                    0,
                    Default::default(),
                );
            }),
            1
        );
        // An export's judge counts each pattern's events by its lengths and reads none.
        assert_eq!(
            reads_of(&|| {
                browser.exports_too_much(&project, 0, Default::default());
            }),
            0
        );
        for batch in [ZipBatch::Stems, ZipBatch::Parts] {
            assert_eq!(
                reads_of(&|| {
                    ZipEstimate::of(&project, &NoSoundFiles, batch, Default::default());
                }),
                1
            );
        }
    }

    #[test]
    fn one_unit_over_the_ceiling_is_refused_by_every_command_and_at_it_none_is() {
        let at = parts_of(vec![note(0, 1)], 1, 1, RENDER_LIMIT_EVENTS);
        let over = parts_of(vec![note(0, 1)], 1, 1, RENDER_LIMIT_EVENTS + 1);
        let browser = Platform::Browser;
        assert!(!browser.exports_too_much(&at, 0, Default::default()));
        assert!(browser.exports_too_much(&over, 0, Default::default()));
        assert!(browser.renders_too_much(&over, &NoSoundFiles, None, 0, Default::default()));
        assert!(browser.wav_renders_too_much(&over, &NoSoundFiles, 0, None, 0, Default::default()));
        assert!(!Platform::Desktop.renders_too_much(
            &over,
            &NoSoundFiles,
            None,
            0,
            Default::default()
        ));
        assert!(!Platform::Desktop.exports_too_much(&over, 0, Default::default()));
    }

    /// One track repeating a one-tick pattern of a hundred notes `repeats` times, beside a note
    /// a beat of its own for `beats` beats: the browser gate's shape of laid-out work.
    fn a_hundred_notes_repeated(repeats: u64, beats: u64) -> Project {
        let mut project = parts_of(vec![note(0, 1); 100], 1, 1, repeats);
        project.tracks[0].notes = (0..beats).map(|beat| note(beat * 480, 480)).collect();
        project
    }

    #[test]
    fn a_hundred_notes_on_forty_thousand_repeats_are_admitted_and_an_event_more_is_refused() {
        let browser = Platform::Browser;
        let at = a_hundred_notes_repeated(40_000, 0);
        assert_eq!(expanded_event_count(&at, None, false), RENDER_LIMIT_EVENTS);
        assert!(!browser.renders_too_much(&at, &NoSoundFiles, None, 0, Default::default()));
        assert!(!browser.wav_renders_too_much(&at, &NoSoundFiles, 0, None, 0, Default::default()));
        let over = a_hundred_notes_repeated(40_000, 1);
        let uncounted = WorkBroken {
            uncounted: true,
            ..WorkBroken::default()
        };
        for work in [WorkBroken::default(), uncounted] {
            let refused = work == WorkBroken::default();
            assert_eq!(
                browser.renders_too_much(&over, &NoSoundFiles, None, 0, work),
                refused
            );
            assert_eq!(
                browser.wav_renders_too_much(&over, &NoSoundFiles, 0, None, 0, work),
                refused
            );
            assert_eq!(browser.exports_too_much(&over, 0, work), refused);
        }
    }

    #[test]
    fn work_at_the_ceiling_beside_a_song_at_the_limit_is_refused_by_its_term_alone() {
        let browser = Platform::Browser;
        let too_much = |project: &Project, work| {
            browser.renders_too_much(project, &NoSoundFiles, None, 0, work)
        };
        let mut beats = 1;
        while !too_much(&a_hundred_notes_repeated(0, beats + 1), Default::default()) {
            beats += 1;
        }
        let repeats = (RENDER_LIMIT_EVENTS - beats) / 100;
        let beside = a_hundred_notes_repeated(repeats, beats);
        assert!(expanded_event_count(&beside, None, false) <= RENDER_LIMIT_EVENTS);
        assert!(too_much(&beside, Default::default()));
        let term_left_out = WorkBroken {
            term_left_out: true,
            ..WorkBroken::default()
        };
        assert!(!too_much(&beside, term_left_out));
    }
}
