//! Loading a project reads its text once, and validating it gathers each pattern once and searches it per part; these tests hold that
//! gathering to the walk it replaced, which is kept here, exactly as it was, as the reference.

use super::*;

/// The per-part walk as it stood before patterns were gathered: every note of the pattern, for
/// every part that uses it.
fn validate_part_by_walking(project: &Project, part: Part) -> Result<(), Error> {
    if part.pattern >= project.patterns.len() {
        return Err(invalid("part pattern does not exist"));
    }
    if part.length_ticks == 0 {
        return Err(invalid("part length must be greater than zero"));
    }
    let part_end = part
        .start_tick
        .checked_add(part.length_ticks)
        .ok_or_else(|| invalid("part end tick exceeds the supported range"))?;
    let pattern = &project.patterns[part.pattern];
    let last_occurrence = (part.length_ticks - 1) / pattern.length_ticks;
    let last_start = part
        .start_tick
        .checked_add(last_occurrence * pattern.length_ticks)
        .ok_or_else(|| invalid("part occurrence exceeds the supported range"))?;
    for note in &pattern.notes {
        let start = last_start
            .checked_add(note.start_tick)
            .ok_or_else(|| invalid("expanded note start exceeds the supported range"))?;
        if start < part_end {
            start
                .checked_add(note.duration_ticks)
                .ok_or_else(|| invalid("expanded note end exceeds the supported range"))?;
        }
    }
    Ok(())
}

/// What the walk says of a whole project whose every other field is valid: the first part it
/// refuses, in track and part order.
fn validate_parts_by_walking(project: &Project) -> Result<(), Error> {
    for track in &project.tracks {
        for part in &track.parts {
            validate_part_by_walking(project, *part)?;
        }
    }
    Ok(())
}

fn outcome(result: Result<(), Error>) -> Result<(), String> {
    result.map_err(|error| error.to_string())
}

fn note(start_tick: u64, duration_ticks: u64) -> Note {
    Note {
        start_tick,
        duration_ticks,
        ..Note::default()
    }
}

/// A project of one track whose parts all use one pattern of the given length and notes.
fn project_with(pattern_length: u64, notes: Vec<Note>, parts: Vec<(u64, u64)>) -> Project {
    let mut project = Project::new("Reach");
    project.add_track(Track::default()).unwrap();
    project.patterns.push(Pattern {
        length_ticks: pattern_length,
        notes,
        ..Pattern::default()
    });
    project.tracks[0].parts = parts
        .into_iter()
        .map(|(start_tick, length_ticks)| Part {
            pattern: 0,
            start_tick,
            length_ticks,
        })
        .collect();
    project
}

fn assert_same_as_the_walk(project: &Project) {
    let mut without_parts = project.clone();
    for track in &mut without_parts.tracks {
        track.parts.clear();
    }
    assert_eq!(
        outcome(without_parts.validate()),
        Ok(()),
        "the project must be valid but for its parts"
    );
    assert_eq!(
        outcome(project.validate()),
        outcome(validate_parts_by_walking(project)),
        "{project:?}"
    );
}

#[test]
fn a_note_starting_exactly_at_the_greatest_tick_is_accepted() {
    // A part shorter than its pattern: the note starts after the part ends, so only its start
    // is held to the range.
    let project = project_with(u64::MAX - 10, vec![note(u64::MAX - 20, 1)], vec![(20, 1)]);
    assert_same_as_the_walk(&project);
    assert!(project.validate().is_ok());
}

#[test]
fn a_note_starting_one_past_the_greatest_tick_is_refused_in_the_walks_words() {
    let project = project_with(u64::MAX - 10, vec![note(u64::MAX - 20, 1)], vec![(21, 1)]);
    assert_same_as_the_walk(&project);
    assert_eq!(
        outcome(project.validate()),
        Err(
            "invalid MIDI Evil project: expanded note start exceeds the supported range".to_owned()
        )
    );
}

#[test]
fn the_greatest_start_decides_the_start_boundary_wherever_it_was_entered() {
    for part_start in [18, 19, 20, 21, 22] {
        let project = project_with(
            u64::MAX - 10,
            vec![note(0, 1), note(u64::MAX - 20, 1), note(5, 1)],
            vec![(part_start, 1)],
        );
        assert_same_as_the_walk(&project);
    }
}

#[test]
fn a_note_that_does_not_sound_in_the_part_may_end_past_the_range() {
    // The note starts after the part has ended, so the walk never asks where it ends.
    let project = project_with(100, vec![note(50, u64::MAX - 60)], vec![(20, 10)]);
    assert_same_as_the_walk(&project);
    assert!(project.validate().is_ok());
    let sounding = project_with(100, vec![note(5, u64::MAX - 10)], vec![(20, 10)]);
    assert_same_as_the_walk(&sounding);
    assert!(sounding.validate().is_err());
}

#[test]
fn the_end_boundary_is_exact_on_both_sides() {
    for part_start in [0, 1, 2, 3] {
        let project = project_with(
            1_000,
            vec![note(10, 1), note(7, u64::MAX - 9), note(3, 4)],
            vec![(part_start, 20)],
        );
        assert_same_as_the_walk(&project);
    }
}

#[test]
fn only_notes_starting_before_the_part_ends_are_held_to_ending_in_range() {
    // A note at the part's last tick sounds and is held; one a tick later does not.
    for note_start in [18, 19, 20, 21] {
        let project = project_with(
            1_000,
            vec![note(note_start, u64::MAX - 1_000), note(0, 1)],
            vec![(1_000 - 100, 20)],
        );
        assert_same_as_the_walk(&project);
    }
}

#[test]
fn an_empty_pattern_and_a_repeated_pattern_are_accepted() {
    assert_same_as_the_walk(&project_with(1_920, Vec::new(), vec![(0, 1_920 * 4)]));
    assert_same_as_the_walk(&project_with(
        1_920,
        vec![note(1_900, 40), note(0, 1)],
        vec![(0, 1_920 * 3 + 1), (10_000, 1)],
    ));
}

#[test]
fn the_first_refused_part_gives_the_refusal_when_several_would() {
    let project = project_with(
        100,
        vec![note(90, 50)],
        vec![
            (0, 100),
            (u64::MAX - 120, 100),
            (u64::MAX - 60, 30),
            (u64::MAX - 5, 10),
        ],
    );
    assert_same_as_the_walk(&project);
    assert!(project.validate().is_err());
}

#[test]
fn a_pattern_used_by_many_parts_is_validated_without_walking_it_for_each() {
    // Twenty thousand notes times twenty thousand parts would take the walk minutes.
    let notes = (0..20_000).map(|index| note(index * 3, 2)).collect();
    let parts = (0..20_000).map(|index| (index * 60_000, 60_000)).collect();
    let project = project_with(60_000, notes, parts);
    let started = std::time::Instant::now();
    assert!(project.validate().is_ok());
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}

/// A small deterministic generator, so a failure names a seed that reproduces it.
struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    /// A tick that is small, near the greatest value, or anywhere, in about equal measure.
    fn tick(&mut self) -> u64 {
        match self.below(3) {
            0 => self.below(64),
            1 => u64::MAX - self.below(64),
            _ => self.next(),
        }
    }
}

#[test]
fn randomised_unsorted_patterns_near_the_greatest_tick_agree_with_the_walk() {
    let mut seen = std::collections::BTreeMap::new();
    for seed in 0..20_000 {
        let mut random = SplitMix(seed);
        let pattern_length = match random.below(3) {
            0 => 1 + random.below(64),
            1 => u64::MAX - random.below(64),
            _ => random.next().max(1),
        };
        let note_count = random.below(8);
        let notes = (0..note_count)
            .map(|_| {
                let start = random.tick() % pattern_length;
                let room = u64::MAX - start;
                let duration = 1 + random.tick() % room.max(1);
                note(start, duration.min(room).max(1))
            })
            .filter(|candidate| {
                candidate
                    .start_tick
                    .checked_add(candidate.duration_ticks)
                    .is_some()
            })
            .collect();
        let part_count = 1 + random.below(4);
        let parts = (0..part_count)
            .map(|_| {
                let start = random.tick();
                let length = match random.below(3) {
                    0 => 1 + random.below(pattern_length.min(64) * 3),
                    _ => random.tick().max(1),
                };
                (start, length)
            })
            .collect();
        let project = project_with(pattern_length, notes, parts);
        let walked = outcome(validate_parts_by_walking(&project));
        assert_eq!(outcome(project.validate()), walked, "seed {seed}");
        *seen.entry(walked).or_insert(0_u32) += 1;
    }
    // Every way the walk answers must have been met often, or the comparison proves little.
    for answer in [
        Ok(()),
        Err("invalid MIDI Evil project: part end tick exceeds the supported range".to_owned()),
        Err(
            "invalid MIDI Evil project: expanded note start exceeds the supported range".to_owned(),
        ),
        Err("invalid MIDI Evil project: expanded note end exceeds the supported range".to_owned()),
    ] {
        let count = seen.get(&answer).copied().unwrap_or(0);
        assert!(count >= 100, "{answer:?} met {count} times: {seen:?}");
    }
}

#[test]
fn the_gathered_reach_answers_exactly_when_the_walk_refuses() {
    let mut refused = 0;
    for seed in 0..50_000 {
        let mut random = SplitMix(seed ^ 0x5eed);
        let note_count = random.below(10);
        let notes: Vec<Note> = (0..note_count)
            .map(|_| {
                let start = random.tick();
                let room = u64::MAX - start;
                note(start, 1 + random.tick() % room.max(1))
            })
            .filter(|candidate| {
                candidate.duration_ticks > 0
                    && candidate
                        .start_tick
                        .checked_add(candidate.duration_ticks)
                        .is_some()
            })
            .collect();
        let pattern = Pattern {
            notes,
            ..Pattern::default()
        };
        let part_end = random.tick().max(1);
        let last_start = random.below(part_end);
        let walk_refuses = check_expanded_notes(&pattern, last_start, part_end).is_err();
        assert_eq!(
            PatternReach::of(&pattern).may_overflow(last_start, part_end),
            walk_refuses,
            "seed {seed}: last start {last_start}, part end {part_end}, {pattern:?}"
        );
        refused += usize::from(walk_refuses);
    }
    // Both answers must have been met often, or agreeing proves little.
    assert!(
        (5_000..45_000).contains(&refused),
        "{refused} of 50,000 refused"
    );
}

/// The smallest text the current format loads, with `fields` written first at its top level.
fn current_project_text(fields: &str) -> String {
    let text = Project::new("Song").to_json_pretty().unwrap();
    let rest = text.trim_start().strip_prefix('{').unwrap();
    format!("{{{fields}{rest}")
}

#[test]
fn a_project_loads_by_the_version_it_declares_wherever_that_is_written() {
    let written = Project::new("Song").to_json_pretty().unwrap();
    assert_eq!(Project::from_json(&written).unwrap(), Project::new("Song"));
    let legacy = Project::from_json(r#"{"name":"Old","format":"rusty-music-project"}"#).unwrap();
    assert_eq!(legacy.name, "Old");
    let declared_last =
        Project::from_json(r#"{"name":"Old","format":"rusty-music-project","version":1}"#);
    assert_eq!(declared_last.unwrap().name, "Old");
}

#[test]
fn a_version_that_is_not_a_whole_number_is_the_first_format() {
    for version in [r#""2""#, "2.5", "-2", "null", "[2]", r#"{"version":2}"#] {
        let text =
            format!(r#"{{"version":{version},"name":"Old","format":"rusty-music-project"}}"#);
        // The first format's own reader then judges the field, as it always has.
        let directly = serde_json::from_str::<legacy::ProjectV1>(&text).is_ok();
        assert_eq!(Project::from_json(&text).is_ok(), directly, "{version}");
    }
}

#[test]
fn text_that_is_not_a_project_is_refused() {
    for text in [
        "",
        "[]",
        "3",
        r#""project""#,
        "null",
        "{",
        r#"{"version":2"#,
        "{} {}",
    ] {
        assert!(Project::from_json(text).is_err(), "{text}");
    }
}

/// Reading the text once has the reader of each type meet a repeated field, where the document
/// tree it used to be read through kept only the last. Only a field the format knows is refused.
#[test]
fn a_known_field_written_twice_is_refused_at_any_depth() {
    let at_the_top = current_project_text(r#""name":"First","#);
    assert!(matches!(
        Project::from_json(&at_the_top),
        Err(Error::Json(_))
    ));
    let mut project = Project::new("Song");
    project.tempo_changes.push(TempoChange {
        tick: 960,
        bpm: 100.0,
    });
    let written = project.to_json_pretty().unwrap();
    assert_eq!(written.matches(r#""tick": 960,"#).count(), 1);
    let nested = written.replace(r#""tick": 960,"#, r#""tick": 960, "tick": 960,"#);
    assert!(matches!(Project::from_json(&nested), Err(Error::Json(_))));
}

#[test]
fn a_repeated_field_is_reported_before_a_version_that_is_not_supported() {
    let text = current_project_text(r#""name":"First","#).replace(
        &format!(r#""version": {FORMAT_VERSION}"#),
        r#""version": 99"#,
    );
    assert!(text.contains(r#""version": 99"#));
    assert!(matches!(Project::from_json(&text), Err(Error::Json(_))));
}

/// A field the format does not know is passed over without being read as a value, so what it
/// holds is checked only for being JSON: a number too great for a float no longer refuses the
/// file, as it did when the whole text was first built into a document tree.
#[test]
fn a_field_the_format_does_not_know_is_passed_over_whatever_it_holds() {
    for unknown in [r#""later":1,"later":2,"#, r#""later":{"gain":1e400},"#] {
        let loaded = Project::from_json(&current_project_text(unknown)).unwrap();
        assert_eq!(loaded, Project::new("Song"), "{unknown}");
    }
    let known = Project::new("Song")
        .to_json_pretty()
        .unwrap()
        .replace(r#""master_gain": 0.8"#, r#""master_gain": 1e400"#);
    assert!(known.contains("1e400"));
    assert!(Project::from_json(&known).is_err());
}

fn reverb() -> evil_synth::InsertEffect {
    evil_synth::InsertEffect::Reverb(evil_synth::Reverb::default())
}

fn bitcrush() -> evil_synth::InsertEffect {
    evil_synth::InsertEffect::Bitcrush(evil_synth::Bitcrush::default())
}

fn reverb_mix(slot: u8) -> MixerAutomationEvent {
    MixerAutomationEvent {
        tick: 0,
        parameter: MixerParameter::Insert {
            slot,
            parameter: EffectParameter::ReverbMix,
        },
        value: 0.5,
    }
}

#[test]
fn an_insert_keeps_its_id_when_moved_and_a_file_holds_ids_only_when_they_are_not_the_slots() {
    let mut project = Project::new("Inserts");
    project.add_track(Track::default()).unwrap();
    project.add_insert(0, reverb());
    project.add_insert(0, bitcrush());
    assert!(!project.to_json_pretty().unwrap().contains("insert_ids"));

    project.instruments[0].move_insert(0, 1);
    let moved = project.to_json_pretty().unwrap();
    assert!(
        moved.contains(r#""version": 3"#),
        "a build that knows no insert ids must refuse the file"
    );
    let loaded = Project::from_json(&moved).unwrap();
    assert_eq!(loaded, project);
    assert_eq!(loaded.instruments[0].insert_slot(0), Some(1));
    assert_eq!(loaded.instruments[0].insert_slot(1), Some(0));

    project.instruments[0].move_insert(1, 0);
    let back = project.to_json_pretty().unwrap();
    assert!(!back.contains("insert_ids"));
    assert!(back.contains(r#""version": 2"#));
}

#[test]
fn an_insert_added_after_one_was_removed_is_not_driven_by_the_points_left_behind() {
    let mut project = Project::new("Inserts");
    project.add_track(Track::default()).unwrap();
    project.add_insert(0, bitcrush());
    project.add_insert(0, reverb());
    project.tracks[0].mixer_automation = vec![reverb_mix(1)];
    project.remove_insert(0, 1);
    // What holds the id back must survive a save made before the next insert is added.
    let saved = project.to_json_pretty().unwrap();
    assert!(saved.contains(r#""version": 3"#));
    let mut project = Project::from_json(&saved).unwrap();
    project.add_insert(0, reverb());
    assert_eq!(project.instruments[0].insert_slot(1), None);
    assert_eq!(project.instruments[0].insert_id(1), 2);
    project.validate().unwrap();

    // With the points gone their id is free again.
    project.tracks[0].mixer_automation.clear();
    project.remove_insert(0, 1);
    project.add_insert(0, reverb());
    assert_eq!(project.instruments[0].insert_id(1), 1);
    assert!(project.instruments[0].retired_insert_ids.is_empty());
}

#[test]
fn an_instruments_first_insert_is_driven_by_a_pattern_another_instrument_automated() {
    let mut project = Project::new("Inserts");
    for _ in 0..2 {
        project.add_track(Track::default()).unwrap();
    }
    project.add_insert(0, reverb());
    project
        .add_pattern(Pattern {
            mixer_automation: vec![reverb_mix(0)],
            ..Pattern::default()
        })
        .unwrap();
    project.add_insert(1, reverb());
    assert_eq!(project.instruments[1].insert_slot(0), Some(0));
}

#[test]
fn insert_ids_that_do_not_name_each_insert_once_are_refused() {
    let mut project = Project::new("Inserts");
    project.add_track(Track::default()).unwrap();
    project.add_insert(0, reverb());
    project.add_insert(0, bitcrush());
    for ids in [vec![1], vec![3, 3], vec![0, 1, 2]] {
        project.instruments[0].insert_ids = ids.clone();
        assert!(project.validate().is_err(), "{ids:?}");
    }
    project.instruments[0].insert_ids = vec![7, 3];
    project.validate().unwrap();
}
