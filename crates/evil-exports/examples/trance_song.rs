//! Deterministic 138 BPM A-minor uplifting trance composition built purely with native
//! `evil-*` crates, presets, channel inserts, send buses, and automation.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use evil_performance::{
    ControllerEvent, EffectParameter, MixerAutomationEvent, MixerParameter, PitchBend,
};
use evil_project::{Instrument, Note, Part, Pattern, Project, Track};
use evil_synth::{
    Chorus, Compressor, Delay, DelayMode, Equalizer, InsertEffect, Reverb, SendBus, Waveshaper,
};

const TICKS_PER_BEAT: u64 = 480;
const TICKS_PER_BAR: u64 = TICKS_PER_BEAT * 4;
const TEMPO_BPM: f32 = 138.0;
const SAMPLE_RATE: u32 = 48_000;
const SONG_BARS: u64 = 40;

// Drum pad pitches with base note 36 (C2).
const KICK: u8 = 36;
const CLAP_SNARE: u8 = 37;
const CLOSED_HAT: u8 = 38;
const OPEN_HAT: u8 = 39;
const LOW_TOM: u8 = 40;
const MID_TOM: u8 = 41;
const HIGH_TOM: u8 = 42;
const WIDE_CLAP: u8 = 43;
const ROLL_SNARE: u8 = 44;
const RIDE: u8 = 45;
const SHAKER: u8 = 46;
const TAMBOURINE: u8 = 47;
const HORIZON_IMPACT: u8 = 48;
const WOOD_PERC: u8 = 49;
const REVERSE_SWELL: u8 = 50;
const CRASH: u8 = 51;

// Bass presets detune one octave down internally, so MIDI 45 (A2) sounds A1 (55.0 Hz).
const BASS_E: u8 = 40;
const BASS_F: u8 = 41;
const BASS_FS: u8 = 42;
const BASS_G: u8 = 43;
const BASS_GS: u8 = 44;
const BASS_A: u8 = 45;
const BASS_B: u8 = 47;
const BASS_C: u8 = 48;
const BASS_D: u8 = 50;
const BASS_E_HIGH: u8 = 52;
const BASS_A_HIGH: u8 = 57;

fn note(pitch: u8, start_tick: u64, duration_ticks: u64, velocity: u8) -> Note {
    Note {
        pitch,
        velocity,
        start_tick,
        duration_ticks,
    }
}

fn bar_tick(bar_one_based: u64) -> u64 {
    (bar_one_based - 1) * TICKS_PER_BAR
}

fn add_part(
    project: &mut Project,
    track_index: usize,
    pattern_index: usize,
    bar_one_based: u64,
    bars: u64,
) -> Result<(), Box<dyn Error>> {
    project.add_part(
        track_index,
        Part {
            pattern: pattern_index,
            start_tick: bar_tick(bar_one_based),
            length_ticks: bars * TICKS_PER_BAR,
        },
    )?;
    Ok(())
}

fn add_pattern(
    project: &mut Project,
    name: &str,
    bars: u64,
    mut notes: Vec<Note>,
) -> Result<usize, Box<dyn Error>> {
    notes.sort_by_key(|event| (event.start_tick, event.pitch));
    Ok(project.add_pattern(Pattern {
        name: name.to_owned(),
        length_ticks: bars * TICKS_PER_BAR,
        notes,
        pitch_bends: Vec::new(),
        aftertouch: Vec::new(),
        controllers: Vec::new(),
        mixer_automation: Vec::new(),
    })?)
}

fn build_intro_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(HORIZON_IMPACT, base, 600, 92));
        }
        // Filtered four-on-the-floor pulse enters immediately with gentle shaker air.
        for beat in 0..4_u64 {
            notes.push(note(KICK, base + beat * TICKS_PER_BEAT, 180, 108));
            notes.push(note(
                CLOSED_HAT,
                base + beat * TICKS_PER_BEAT + 240,
                80,
                if beat % 2 == 0 { 66 } else { 58 },
            ));
        }
        if bar >= 2 {
            for step in 0..16_u64 {
                if step % 4 != 0 {
                    notes.push(note(
                        SHAKER,
                        base + step * 120,
                        60,
                        if step % 4 == 2 { 56 } else { 42 },
                    ));
                }
            }
            notes.push(note(WOOD_PERC, base + TICKS_PER_BEAT * 2 + 240, 80, 62));
        }
        if bar == 3 {
            notes.push(note(
                REVERSE_SWELL,
                base + TICKS_PER_BEAT * 2,
                TICKS_PER_BEAT * 2,
                86,
            ));
        }
    }
    notes
}

fn build_groove_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(CRASH, base, 600, 86));
        }
        for beat in 0..4_u64 {
            let beat_tick = base + beat * TICKS_PER_BEAT;
            notes.push(note(KICK, beat_tick, 190, 120));
            if beat == 1 || beat == 3 {
                notes.push(note(CLAP_SNARE, beat_tick, 220, 108));
            }
            notes.push(note(OPEN_HAT, beat_tick + 240, 220, 92));
            notes.push(note(CLOSED_HAT, beat_tick + 120, 60, 58));
            notes.push(note(CLOSED_HAT, beat_tick + 360, 60, 68));
            notes.push(note(SHAKER, beat_tick + 120, 50, 54));
            notes.push(note(SHAKER, beat_tick + 240, 50, 68));
            notes.push(note(SHAKER, beat_tick + 360, 50, 60));
        }
        if bar % 2 == 1 {
            notes.push(note(TAMBOURINE, base + TICKS_PER_BEAT + 240, 120, 72));
            notes.push(note(TAMBOURINE, base + TICKS_PER_BEAT * 3 + 240, 120, 76));
            notes.push(note(WOOD_PERC, base + TICKS_PER_BEAT * 2 + 120, 80, 68));
        }
        if bar == 3 {
            notes.push(note(HIGH_TOM, base + TICKS_PER_BEAT * 3, 120, 88));
            notes.push(note(MID_TOM, base + TICKS_PER_BEAT * 3 + 160, 120, 94));
            notes.push(note(LOW_TOM, base + TICKS_PER_BEAT * 3 + 320, 160, 102));
        }
    }
    notes
}

fn build_breakdown_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(HORIZON_IMPACT, base, 600, 78));
            notes.push(note(CRASH, base, 600, 72));
        }
        notes.push(note(WOOD_PERC, base + TICKS_PER_BEAT * 2 + 240, 90, 56));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT + 240, 60, 44));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 3 + 240, 60, 48));
    }
    notes
}

fn build_buildup_drums() -> Vec<Note> {
    // Cut every drum event at Bar 24 beat 3.0 so Bar 24 beats 3..4 drop into silence.
    let mut notes = Vec::new();
    let total_ticks = 2 * TICKS_PER_BAR;
    let silence_cutoff = total_ticks - TICKS_PER_BEAT * 2;
    let mut cursor = 0_u64;
    while cursor < silence_cutoff {
        let progress = cursor as f32 / silence_cutoff as f32;
        let step_ticks = if progress < 0.35 {
            240
        } else if progress < 0.72 {
            120
        } else {
            60
        };
        let velocity = (56.0 + 68.0 * progress).round().clamp(1.0, 127.0) as u8;
        notes.push(note(ROLL_SNARE, cursor, step_ticks.min(70), velocity));
        if cursor.is_multiple_of(TICKS_PER_BEAT) && progress < 0.75 {
            notes.push(note(
                KICK,
                cursor,
                160,
                (86.0 + 28.0 * progress).round() as u8,
            ));
        }
        cursor += step_ticks;
    }
    notes.push(note(REVERSE_SWELL, TICKS_PER_BAR, TICKS_PER_BEAT * 2, 102));
    notes
}

fn build_drop_a_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(CRASH, base, 680, 96));
            notes.push(note(HORIZON_IMPACT, base, 680, 104));
        }
        for beat in 0..4_u64 {
            let beat_tick = base + beat * TICKS_PER_BEAT;
            notes.push(note(KICK, beat_tick, 200, 124));
            if beat == 1 || beat == 3 {
                notes.push(note(CLAP_SNARE, beat_tick, 220, 120));
                notes.push(note(WIDE_CLAP, beat_tick, 200, 94));
            }
            notes.push(note(OPEN_HAT, beat_tick + 240, 220, 98));
            notes.push(note(CLOSED_HAT, beat_tick + 120, 60, 62));
            notes.push(note(CLOSED_HAT, beat_tick + 360, 60, 74));
            notes.push(note(SHAKER, beat_tick + 120, 50, 58));
            notes.push(note(SHAKER, beat_tick + 240, 50, 72));
            notes.push(note(SHAKER, beat_tick + 360, 50, 64));
        }
        notes.push(note(TAMBOURINE, base + TICKS_PER_BEAT + 240, 120, 78));
        notes.push(note(TAMBOURINE, base + TICKS_PER_BEAT * 3 + 240, 120, 82));
        if bar == 3 {
            notes.push(note(HIGH_TOM, base + TICKS_PER_BEAT * 3, 120, 96));
            notes.push(note(MID_TOM, base + TICKS_PER_BEAT * 3 + 120, 120, 102));
            notes.push(note(LOW_TOM, base + TICKS_PER_BEAT * 3 + 240, 120, 108));
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 3 + 360, 60, 114));
        }
    }
    notes
}

fn build_drop_b_drums() -> Vec<Note> {
    let mut notes = build_drop_a_drums();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        // Layer shimmering off-beat and quarter rides for the final climax peak.
        for beat in 0..4_u64 {
            let beat_tick = base + beat * TICKS_PER_BEAT;
            notes.push(note(RIDE, beat_tick, 220, 76));
            notes.push(note(RIDE, beat_tick + 240, 220, 62));
        }
        if bar == 2 {
            notes.push(note(WOOD_PERC, base + TICKS_PER_BEAT + 120, 80, 78));
            notes.push(note(WOOD_PERC, base + TICKS_PER_BEAT * 2 + 360, 80, 82));
        }
        if bar == 3 {
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 3 + 120, 60, 96));
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 3 + 240, 60, 104));
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 3 + 360, 60, 114));
        }
    }
    notes
}

fn build_outro_drums() -> Vec<Note> {
    let mut notes = vec![note(HORIZON_IMPACT, 0, 720, 92), note(CRASH, 0, 720, 82)];
    for bar in 0..2_u64 {
        let base = bar * TICKS_PER_BAR;
        for beat in 0..4_u64 {
            notes.push(note(
                KICK,
                base + beat * TICKS_PER_BEAT,
                180,
                if bar == 0 { 96 } else { 78 },
            ));
            notes.push(note(
                CLOSED_HAT,
                base + beat * TICKS_PER_BEAT + 240,
                80,
                if bar == 0 { 58 } else { 42 },
            ));
        }
    }
    notes
}

fn build_rolling_bass_pattern(
    roots: &[(u8, u8); 4],
    pickups: &[u8; 4],
    cutoff_bar_4_beat_3: bool,
) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar_index, &(first_root, second_root)) in roots.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for beat in 0..4_u64 {
            if cutoff_bar_4_beat_3 && bar_index == 3 && beat >= 2 {
                continue;
            }
            let root = if beat < 2 { first_root } else { second_root };
            let octave_up = if root <= BASS_GS { root + 12 } else { root };
            let beat_tick = base + beat * TICKS_PER_BEAT;
            // Classic trance gallop leaves step 0 open so the kick punches cleanly through.
            for step in 1..4_u64 {
                let (pitch, velocity) = match step {
                    1 => (root, 96),
                    2 if beat == 1 || beat == 3 => (octave_up, 114),
                    2 => (root, 118),
                    _ if beat == 3 => (pickups[bar_index], 104),
                    _ => (root, 104),
                };
                notes.push(note(pitch, beat_tick + step * 120, 92, velocity));
            }
        }
    }
    notes
}

fn build_intro_bass_pattern(roots: &[(u8, u8); 4]) -> Vec<Note> {
    // Filtered off-beat eighth-note pulse introduces the groove gently before the full roll.
    let mut notes = Vec::new();
    for (bar_index, &(first_root, second_root)) in roots.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for beat in 0..4_u64 {
            let root = if beat < 2 { first_root } else { second_root };
            notes.push(note(root, base + beat * TICKS_PER_BEAT + 240, 190, 84));
        }
    }
    notes
}

fn build_outro_bass_pattern() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..2_u64 {
        let base = bar * TICKS_PER_BAR;
        for beat in 0..4_u64 {
            notes.push(note(BASS_A, base + beat * TICKS_PER_BEAT + 240, 190, 78));
        }
    }
    notes
}

fn build_sub_bass_pattern(roots: &[(u8, u8); 4], velocity: u8) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar_index, &(first_root, second_root)) in roots.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for beat in 0..4_u64 {
            let root = if beat < 2 { first_root } else { second_root };
            // Tight off-beat sub pulse clears the kick transient and locks with rolling 16ths.
            let start = base + beat * TICKS_PER_BEAT + 120;
            notes.push(note(root, start, 310, velocity));
        }
    }
    notes
}

fn build_sustained_sub_pattern(roots: &[u8], velocity: u8, trim_end_ticks: u64) -> Vec<Note> {
    let mut notes = Vec::new();
    let last_index = roots.len().saturating_sub(1);
    for (bar_index, &root) in roots.iter().enumerate() {
        let start = bar_index as u64 * TICKS_PER_BAR;
        let duration = if bar_index == last_index {
            TICKS_PER_BAR - trim_end_ticks
        } else {
            TICKS_PER_BAR - 40
        };
        notes.push(note(root, start, duration, velocity));
    }
    notes
}

fn build_outro_sub_pattern() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..2_u64 {
        let base = bar * TICKS_PER_BAR;
        for beat in 0..4_u64 {
            notes.push(note(BASS_A, base + beat * TICKS_PER_BEAT + 240, 190, 78));
        }
    }
    notes
}

fn build_anthem_lead_a() -> Vec<Note> {
    // Soaring A-minor -> F -> C -> G uplifting melody (doubled lightly in octaves on accents).
    let mut notes = Vec::new();
    let bar = TICKS_PER_BAR;
    // Bar 1 (Am)
    notes.extend([
        note(76, 0, 720, 112),
        note(64, 0, 720, 88),
        note(79, 720, 240, 116),
        note(81, 960, 480, 122),
        note(69, 960, 480, 92),
        note(79, 1_440, 460, 112),
    ]);
    // Bar 2 (F)
    notes.extend([
        note(76, bar, 480, 114),
        note(72, bar + 480, 480, 110),
        note(74, bar + 960, 480, 116),
        note(76, bar + 1_440, 460, 118),
    ]);
    // Bar 3 (C)
    notes.extend([
        note(79, bar * 2, 720, 120),
        note(67, bar * 2, 720, 92),
        note(76, bar * 2 + 720, 240, 110),
        note(72, bar * 2 + 960, 480, 112),
        note(74, bar * 2 + 1_440, 460, 116),
    ]);
    // Bar 4 (G)
    notes.extend([
        note(79, bar * 3, 480, 118),
        note(74, bar * 3 + 480, 480, 112),
        note(71, bar * 3 + 960, 480, 114),
        note(74, bar * 3 + 1_440, 460, 116),
    ]);
    notes
}

fn build_anthem_lead_b() -> Vec<Note> {
    // Climax F -> G -> Em -> E7(G#) turnaround anthem lift.
    let mut notes = Vec::new();
    let bar = TICKS_PER_BAR;
    // Bar 1 (F)
    notes.extend([
        note(81, 0, 720, 122),
        note(69, 0, 720, 96),
        note(84, 720, 240, 124),
        note(81, 960, 480, 118),
        note(77, 1_440, 460, 114),
    ]);
    // Bar 2 (G)
    notes.extend([
        note(83, bar, 480, 122),
        note(71, bar, 480, 96),
        note(79, bar + 480, 480, 116),
        note(81, bar + 960, 480, 118),
        note(83, bar + 1_440, 460, 122),
    ]);
    // Bar 3 (Em)
    notes.extend([
        note(84, bar * 2, 720, 124),
        note(72, bar * 2, 720, 96),
        note(83, bar * 2 + 720, 240, 118),
        note(79, bar * 2 + 960, 480, 116),
        note(76, bar * 2 + 1_440, 460, 114),
    ]);
    // Bar 4 (E7 leading G# lift back to A minor)
    notes.extend([
        note(80, bar * 3, 480, 120),
        note(68, bar * 3, 480, 94),
        note(83, bar * 3 + 480, 480, 122),
        note(80, bar * 3 + 960, 480, 118),
        note(76, bar * 3 + 1_440, 460, 116),
    ]);
    notes
}

fn build_anthem_tease_pattern() -> Vec<Note> {
    // Airy breakdown tease cutting off cleanly before Bar 24 beat 3.0 pre-drop breath.
    let bar = TICKS_PER_BAR;
    vec![
        note(76, bar, 480, 74),
        note(79, bar + 480, 480, 80),
        note(81, bar + 960, 720, 86),
        note(83, bar * 2, 480, 90),
        note(81, bar * 2 + 480, 480, 92),
        note(80, bar * 3, 480, 96),
        note(83, bar * 3 + 480, 440, 102),
    ]
}

fn build_pluck_arp_pattern(chords: &[&[u8]; 4], velocity: u8) -> Vec<Note> {
    let mut notes = Vec::new();
    let pattern_order = [0_usize, 1, 2, 3, 2, 1, 3, 2, 0, 2, 3, 1, 2, 3, 1, 2];
    for (bar_index, chord) in chords.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &chord_index) in pattern_order.iter().enumerate() {
            let pitch = chord[chord_index];
            let accent = if step % 4 == 0 { 12 } else { 0 };
            notes.push(note(
                pitch,
                base + step as u64 * 120,
                100,
                velocity.saturating_add(accent),
            ));
        }
    }
    notes
}

fn build_gate_pad_pattern(chords: &[&[u8]], velocity: u8) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar_index, chord) in chords.iter().enumerate() {
        let start = bar_index as u64 * TICKS_PER_BAR;
        let duration = TICKS_PER_BAR - 40;
        for &pitch in *chord {
            notes.push(note(pitch, start, duration, velocity));
        }
    }
    notes
}

fn build_acid_303_pattern() -> Vec<Note> {
    let mut notes = Vec::new();
    let bar_lines: [&[(u8, u64, bool)]; 4] = [
        &[
            (BASS_A, 0, true),
            (BASS_A, 240, false),
            (BASS_C, 360, false),
            (BASS_A_HIGH, 480, true),
            (BASS_G, 720, false),
            (BASS_E_HIGH, 960, true),
            (BASS_C, 1_200, false),
            (BASS_B, 1_440, false),
            (BASS_A, 1_680, true),
        ],
        &[
            (BASS_F, 0, true),
            (BASS_F, 240, false),
            (BASS_A, 480, true),
            (BASS_C, 720, false),
            (BASS_F + 12, 960, true),
            (BASS_E_HIGH, 1_200, false),
            (BASS_C, 1_440, false),
            (BASS_A, 1_680, false),
        ],
        &[
            (BASS_C, 0, true),
            (BASS_C, 240, false),
            (BASS_E_HIGH, 480, true),
            (BASS_G + 12, 720, false),
            (BASS_D, 960, false),
            (BASS_E_HIGH, 1_200, true),
            (BASS_C, 1_440, false),
            (BASS_G, 1_680, false),
        ],
        &[
            (BASS_E, 0, true),
            (BASS_GS, 240, true),
            (BASS_B, 480, false),
            (BASS_E_HIGH, 720, true),
            (BASS_GS + 12, 960, true),
            (BASS_E_HIGH, 1_200, false),
            (BASS_D, 1_440, false),
            (BASS_B, 1_680, true),
        ],
    ];
    for (bar_index, steps) in bar_lines.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for &(pitch, offset, accented) in *steps {
            notes.push(note(
                pitch,
                base + offset,
                if accented { 145 } else { 110 },
                if accented { 127 } else { 88 },
            ));
        }
    }
    notes
}

fn build_bell_arp_pattern(velocity: u8) -> Vec<Note> {
    let bars: [&[u8]; 4] = [
        &[81, 84, 88, 91, 88, 84, 81, 76],
        &[77, 81, 84, 88, 84, 81, 77, 72],
        &[79, 83, 86, 91, 86, 83, 79, 74],
        &[76, 80, 83, 88, 83, 80, 76, 71],
    ];
    let mut notes = Vec::new();
    for (bar_index, pitches) in bars.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &pitch) in pitches.iter().enumerate() {
            let accent = if step % 4 == 0 { 10 } else { 0 };
            notes.push(note(
                pitch,
                base + step as u64 * 240,
                160,
                velocity.saturating_add(accent),
            ));
        }
    }
    notes
}

fn ramp_controller(
    events: &mut Vec<ControllerEvent>,
    controller: u8,
    start_tick: u64,
    end_tick: u64,
    start_value: u8,
    end_value: u8,
    steps: u64,
) {
    for step in 0..=steps {
        let tick = start_tick + (end_tick - start_tick) * step / steps;
        let progress = step as f32 / steps as f32;
        let value = (start_value as f32 + (end_value as f32 - start_value as f32) * progress)
            .round()
            .clamp(0.0, 127.0) as u8;
        events.push(ControllerEvent {
            tick,
            controller,
            value,
        });
    }
}

fn add_sidechain_pump(
    events: &mut Vec<ControllerEvent>,
    start_bar_one_based: u64,
    bars: u64,
    low_value: u8,
    high_value: u8,
) {
    for bar_offset in 0..bars {
        for beat in 0..4_u64 {
            let tick = bar_tick(start_bar_one_based + bar_offset) + beat * TICKS_PER_BEAT;
            ramp_controller(events, 11, tick, tick + 150, low_value, high_value, 3);
        }
    }
}

fn build_trance_project() -> Result<Project, Box<dyn Error>> {
    let mut project = Project::new("Euphoric Horizon");
    project.tempo_bpm = TEMPO_BPM;
    project.beats_per_bar = 4;
    project.beat_unit = 4;
    project.ticks_per_quarter = TICKS_PER_BEAT as u16;
    project.sample_rate = SAMPLE_RATE;
    project.master_gain = 0.36;
    project.send_buses = [
        SendBus {
            gain: 0.18,
            effect: Some(InsertEffect::Reverb(Reverb {
                room_size: 0.80,
                damping: 0.46,
                mix: 1.0,
            })),
        },
        SendBus {
            gain: 0.14,
            effect: Some(InsertEffect::Delay(Delay {
                time_seconds: 0.326,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.34,
                mix: 1.0,
                mode: DelayMode::PingPong,
                tail_seconds: 3.5,
                ..Delay::default()
            })),
        },
    ];

    // Instruments
    let mut drums_instrument = Instrument::drum_kit("Uplifting Drums", "trance");
    drums_instrument.gain = 0.86;
    drums_instrument.send_gains = [0.05, 0.0];
    drums_instrument.inserts = vec![
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 2.5,
            mid_gain_db: -1.0,
            high_gain_db: 2.0,
            mix: 1.0,
        }),
        InsertEffect::Compressor(Compressor {
            threshold_db: -15.0,
            ratio: 3.4,
            attack_seconds: 0.006,
            release_seconds: 0.09,
            makeup_gain_db: 2.0,
            mix: 0.78,
        }),
    ];

    let mut rolling_bass_instrument =
        Instrument::synth("Rolling Trance Bass", "rolling-trance-bass");
    rolling_bass_instrument.gain = 0.76;
    rolling_bass_instrument.send_gains = [0.0, 0.0];
    rolling_bass_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.2,
            attack_seconds: 0.004,
            release_seconds: 0.075,
            makeup_gain_db: 1.5,
            mix: 0.80,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -4.0,
            mid_gain_db: -0.5,
            high_gain_db: 3.5,
            mix: 1.0,
        }),
    ];

    let mut sub_instrument = Instrument::synth("Sub Foundation", "seismic-sub");
    sub_instrument.gain = 0.46;
    sub_instrument.send_gains = [0.0, 0.0];
    sub_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -15.0,
            ratio: 3.0,
            attack_seconds: 0.006,
            release_seconds: 0.08,
            makeup_gain_db: 1.0,
            mix: 0.80,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 2.5,
            mid_gain_db: -6.0,
            high_gain_db: -14.0,
            mix: 1.0,
        }),
    ];

    let mut anthem_instrument = Instrument::synth("Supersaw Anthem", "supersaw-anthem");
    anthem_instrument.gain = 0.88;
    anthem_instrument.pan = 0.0;
    anthem_instrument.pitch_bend_range_semitones = 2.0;
    anthem_instrument.send_gains = [0.24, 0.08];
    anthem_instrument.inserts = vec![
        InsertEffect::Waveshaper(Waveshaper {
            drive: 2.4,
            contour: 0.08,
            level: 0.34,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -9.0,
            mid_gain_db: 2.0,
            high_gain_db: 2.0,
            mix: 1.0,
        }),
    ];

    let mut pluck_instrument = Instrument::synth("Euphoria Pluck", "euphoria-pluck");
    pluck_instrument.gain = 0.52;
    pluck_instrument.pan = -0.18;
    pluck_instrument.send_gains = [0.20, 0.08];
    pluck_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -8.0,
        mid_gain_db: 1.5,
        high_gain_db: -2.0,
        mix: 1.0,
    })];

    let mut pad_instrument = Instrument::synth("Trance Gate Pad", "trance-gate-pad");
    pad_instrument.gain = 0.19;
    pad_instrument.pan = 0.0;
    pad_instrument.send_gains = [0.26, 0.08];
    pad_instrument.inserts = vec![
        InsertEffect::Chorus(Chorus {
            rate_hz: 0.65,
            depth_seconds: 0.005,
            delay_seconds: 0.019,
            feedback: 0.16,
            mix: 0.32,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -8.0,
            mid_gain_db: -1.0,
            high_gain_db: 1.5,
            mix: 1.0,
        }),
    ];

    let mut acid_instrument = Instrument::synth("Acid 303", "snarl-303");
    acid_instrument.gain = 0.21;
    acid_instrument.pan = 0.20;
    acid_instrument.send_gains = [0.12, 0.16];
    acid_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -8.0,
        mid_gain_db: 2.5,
        high_gain_db: 1.5,
        mix: 1.0,
    })];

    let mut bell_instrument = Instrument::synth("Crystal Bell Arp", "starlight-arp");
    bell_instrument.gain = 0.45;
    bell_instrument.pan = 0.24;
    bell_instrument.send_gains = [0.22, 0.12];
    bell_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -10.0,
        mid_gain_db: 0.5,
        high_gain_db: 2.5,
        mix: 1.0,
    })];

    let mut riser_instrument = Instrument::synth("Horizon Riser", "droid-riser");
    riser_instrument.gain = 0.19;
    riser_instrument.pitch_bend_range_semitones = 12.0;
    riser_instrument.send_gains = [0.24, 0.18];

    let instrument_indices = [
        project.add_instrument(drums_instrument)?,
        project.add_instrument(rolling_bass_instrument)?,
        project.add_instrument(sub_instrument)?,
        project.add_instrument(anthem_instrument)?,
        project.add_instrument(pluck_instrument)?,
        project.add_instrument(pad_instrument)?,
        project.add_instrument(acid_instrument)?,
        project.add_instrument(bell_instrument)?,
        project.add_instrument(riser_instrument)?,
    ];

    let track_names = [
        "Uplifting Drums",
        "Rolling Trance Bass",
        "Sub Foundation",
        "Supersaw Anthem",
        "Euphoria Pluck",
        "Trance Gate Pad",
        "Acid 303",
        "Crystal Bell Arp",
        "Horizon Riser",
    ];
    for (index, name) in track_names.iter().enumerate() {
        project.add_track(Track {
            name: (*name).to_owned(),
            instrument: instrument_indices[index],
            ..Track::default()
        })?;
    }

    // Named reusable patterns
    let intro_drums = add_pattern(&mut project, "Intro Drums", 4, build_intro_drums())?;
    let groove_drums = add_pattern(&mut project, "Groove Drums", 4, build_groove_drums())?;
    let breakdown_drums = add_pattern(&mut project, "Breakdown Drums", 4, build_breakdown_drums())?;
    let buildup_drums = add_pattern(&mut project, "Buildup Drums 2B", 2, build_buildup_drums())?;
    let drop_a_drums = add_pattern(&mut project, "Drop A Drums", 4, build_drop_a_drums())?;
    let drop_b_drums = add_pattern(&mut project, "Drop B Drums", 4, build_drop_b_drums())?;
    let outro_drums = add_pattern(&mut project, "Outro Drums 4B", 4, build_outro_drums())?;

    let main_roots = [
        (BASS_A, BASS_A),
        (BASS_F, BASS_F),
        (BASS_C, BASS_C),
        (BASS_G, BASS_G),
    ];
    let main_pickups = [BASS_G, BASS_G, BASS_A, BASS_E];
    let climax_roots = [
        (BASS_F, BASS_F),
        (BASS_G, BASS_G),
        (BASS_E, BASS_E),
        (BASS_E, BASS_GS),
    ];
    let climax_pickups = [BASS_G, BASS_FS, BASS_G, BASS_A];
    let bass_intro = add_pattern(
        &mut project,
        "Intro Offbeat Bass",
        4,
        build_intro_bass_pattern(&main_roots),
    )?;
    let bass_main = add_pattern(
        &mut project,
        "Rolling Bass Main",
        4,
        build_rolling_bass_pattern(&main_roots, &main_pickups, false),
    )?;
    let bass_climax = add_pattern(
        &mut project,
        "Rolling Bass Climax",
        4,
        build_rolling_bass_pattern(&climax_roots, &climax_pickups, false),
    )?;
    let bass_outro = add_pattern(
        &mut project,
        "Outro Offbeat Bass",
        2,
        build_outro_bass_pattern(),
    )?;
    let sub_intro = add_pattern(
        &mut project,
        "Sub Intro",
        4,
        build_sub_bass_pattern(&main_roots, 90),
    )?;
    let sub_main = add_pattern(
        &mut project,
        "Sub Main",
        4,
        build_sub_bass_pattern(&main_roots, 114),
    )?;
    let sub_breakdown_4b = add_pattern(
        &mut project,
        "Sub Breakdown 4B",
        4,
        build_sustained_sub_pattern(&[BASS_D, BASS_A, BASS_E, BASS_A], 86, 40),
    )?;
    let sub_breakdown_tail_2b = add_pattern(
        &mut project,
        "Sub Breakdown Tail",
        2,
        build_sustained_sub_pattern(&[BASS_F, BASS_D], 88, 80),
    )?;
    let sub_climax = add_pattern(
        &mut project,
        "Sub Climax",
        4,
        build_sub_bass_pattern(&climax_roots, 114),
    )?;
    let sub_outro = add_pattern(&mut project, "Sub Outro", 2, build_outro_sub_pattern())?;

    let anthem_a = add_pattern(&mut project, "Anthem Hook A", 4, build_anthem_lead_a())?;
    let anthem_b = add_pattern(&mut project, "Anthem Hook B", 4, build_anthem_lead_b())?;
    let anthem_tease = add_pattern(
        &mut project,
        "Anthem Tease",
        4,
        build_anthem_tease_pattern(),
    )?;

    let main_pluck_chords: [&[u8]; 4] = [
        &[57, 60, 64, 69],
        &[53, 57, 60, 65],
        &[60, 64, 67, 72],
        &[55, 59, 62, 67],
    ];
    let climax_pluck_chords: [&[u8]; 4] = [
        &[53, 57, 60, 65],
        &[55, 59, 62, 67],
        &[52, 55, 59, 64],
        &[52, 56, 59, 64],
    ];
    let pluck_soft = add_pattern(
        &mut project,
        "Euphoria Pluck Soft",
        4,
        build_pluck_arp_pattern(&main_pluck_chords, 66),
    )?;
    let pluck_main = add_pattern(
        &mut project,
        "Euphoria Pluck Main",
        4,
        build_pluck_arp_pattern(&main_pluck_chords, 88),
    )?;
    let pluck_climax = add_pattern(
        &mut project,
        "Euphoria Pluck Climax",
        4,
        build_pluck_arp_pattern(&climax_pluck_chords, 92),
    )?;

    let main_pad_chords: [&[u8]; 4] = [
        &[57, 60, 64, 71],
        &[53, 57, 60, 64],
        &[60, 64, 67, 71],
        &[55, 59, 62, 64],
    ];
    let breakdown_pad_chords: [&[u8]; 4] = [
        &[50, 53, 57, 64],
        &[52, 57, 59, 62],
        &[52, 56, 59, 62],
        &[57, 60, 64, 69],
    ];
    let pad_main = add_pattern(
        &mut project,
        "Gate Pad Main",
        4,
        build_gate_pad_pattern(&main_pad_chords, 82),
    )?;
    let pad_break = add_pattern(
        &mut project,
        "Gate Pad Break",
        4,
        build_gate_pad_pattern(&breakdown_pad_chords, 78),
    )?;
    let pad_break_tail_chords: [&[u8]; 2] = [&[53, 57, 60, 64], &[50, 53, 57, 64]];
    let pad_break_tail = add_pattern(
        &mut project,
        "Gate Pad Break Tail",
        2,
        build_gate_pad_pattern(&pad_break_tail_chords, 80),
    )?;
    let pad_buildup_notes = {
        let mut notes = Vec::new();
        // Cut cleanly before Bar 24 beat 3.0 so only decaying effect tail remains in the pre-drop breath.
        for &pitch in &[52_u8, 56, 59, 62] {
            notes.push(note(pitch, 0, TICKS_PER_BAR + TICKS_PER_BEAT * 2 - 160, 84));
        }
        notes
    };
    let pad_buildup = add_pattern(&mut project, "Gate Pad Buildup", 2, pad_buildup_notes)?;
    let pad_outro_notes = [57_u8, 60, 64, 69]
        .iter()
        .map(|&pitch| note(pitch, 0, TICKS_PER_BAR * 3, 66))
        .collect();
    let pad_outro = add_pattern(&mut project, "Gate Pad Outro", 4, pad_outro_notes)?;

    let acid_pattern = add_pattern(&mut project, "Acid 303 Loop", 4, build_acid_303_pattern())?;
    let bell_soft = add_pattern(
        &mut project,
        "Crystal Bell Soft",
        4,
        build_bell_arp_pattern(68),
    )?;
    let bell_bright = add_pattern(
        &mut project,
        "Crystal Bell Bright",
        4,
        build_bell_arp_pattern(84),
    )?;

    // Arrangement: 40 bars total.
    // Track 0: Uplifting Drums
    add_part(&mut project, 0, intro_drums, 1, 4)?;
    add_part(&mut project, 0, intro_drums, 5, 4)?;
    add_part(&mut project, 0, groove_drums, 9, 4)?;
    add_part(&mut project, 0, groove_drums, 13, 4)?;
    add_part(&mut project, 0, breakdown_drums, 17, 4)?;
    add_part(&mut project, 0, buildup_drums, 23, 2)?;
    add_part(&mut project, 0, drop_a_drums, 25, 4)?;
    add_part(&mut project, 0, drop_a_drums, 29, 4)?;
    add_part(&mut project, 0, drop_b_drums, 33, 4)?;
    add_part(&mut project, 0, outro_drums, 37, 4)?;

    // Track 1: Rolling Trance Bass
    add_part(&mut project, 1, bass_intro, 5, 4)?;
    add_part(&mut project, 1, bass_main, 9, 4)?;
    add_part(&mut project, 1, bass_main, 13, 4)?;
    add_part(&mut project, 1, bass_main, 25, 4)?;
    add_part(&mut project, 1, bass_main, 29, 4)?;
    add_part(&mut project, 1, bass_climax, 33, 4)?;
    add_part(&mut project, 1, bass_outro, 37, 2)?;
    add_sidechain_pump(&mut project.tracks[1].controllers, 5, 4, 62, 118);
    add_sidechain_pump(&mut project.tracks[1].controllers, 9, 8, 52, 124);
    add_sidechain_pump(&mut project.tracks[1].controllers, 25, 12, 48, 127);
    project.tracks[1].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(5),
            parameter: MixerParameter::Insert {
                slot: 1,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: -7.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(9),
            parameter: MixerParameter::Insert {
                slot: 1,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: 3.5,
        },
    ]);

    // Track 2: Sub Foundation
    add_part(&mut project, 2, sub_intro, 5, 4)?;
    add_part(&mut project, 2, sub_main, 9, 4)?;
    add_part(&mut project, 2, sub_main, 13, 4)?;
    add_part(&mut project, 2, sub_breakdown_4b, 17, 4)?;
    add_part(&mut project, 2, sub_breakdown_tail_2b, 21, 2)?;
    add_part(&mut project, 2, sub_main, 25, 4)?;
    add_part(&mut project, 2, sub_main, 29, 4)?;
    add_part(&mut project, 2, sub_climax, 33, 4)?;
    add_part(&mut project, 2, sub_outro, 37, 2)?;
    add_sidechain_pump(&mut project.tracks[2].controllers, 5, 4, 62, 118);
    add_sidechain_pump(&mut project.tracks[2].controllers, 9, 8, 46, 122);
    add_sidechain_pump(&mut project.tracks[2].controllers, 25, 12, 42, 126);
    project.tracks[2].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(5),
            parameter: MixerParameter::Gain,
            value: 0.46,
        },
        MixerAutomationEvent {
            tick: bar_tick(17) - 40,
            parameter: MixerParameter::Gain,
            value: 0.46,
        },
        MixerAutomationEvent {
            tick: bar_tick(17),
            parameter: MixerParameter::Gain,
            value: 0.33,
        },
        MixerAutomationEvent {
            tick: bar_tick(23) - 40,
            parameter: MixerParameter::Gain,
            value: 0.33,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Gain,
            value: 0.46,
        },
    ]);

    // Track 3: Supersaw Anthem
    add_part(&mut project, 3, anthem_tease, 19, 4)?;
    add_part(&mut project, 3, anthem_a, 25, 4)?;
    add_part(&mut project, 3, anthem_a, 29, 4)?;
    add_part(&mut project, 3, anthem_b, 33, 4)?;
    add_sidechain_pump(&mut project.tracks[3].controllers, 25, 12, 58, 126);
    project.tracks[3].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(25) + 920,
            value: -1_024,
        },
        PitchBend {
            tick: bar_tick(25) + 980,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(33) + 680,
            value: -1_024,
        },
        PitchBend {
            tick: bar_tick(33) + 740,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(36) + 460,
            value: -1_200,
        },
        PitchBend {
            tick: bar_tick(36) + 540,
            value: 0,
        },
    ]);
    project.tracks[3].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(19) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(19),
            parameter: MixerParameter::Gain,
            value: 0.18,
        },
        MixerAutomationEvent {
            tick: bar_tick(22) + TICKS_PER_BEAT * 3,
            parameter: MixerParameter::Gain,
            value: 0.36,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Gain,
            value: 0.88,
        },
        MixerAutomationEvent {
            tick: bar_tick(33) - 20,
            parameter: MixerParameter::Gain,
            value: 0.88,
        },
        MixerAutomationEvent {
            tick: bar_tick(33),
            parameter: MixerParameter::Gain,
            value: 0.96,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::WaveshaperDrive,
            },
            value: 2.4,
        },
        MixerAutomationEvent {
            tick: bar_tick(33),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::WaveshaperDrive,
            },
            value: 4.2,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Insert {
                slot: 1,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: 1.5,
        },
        MixerAutomationEvent {
            tick: bar_tick(33),
            parameter: MixerParameter::Insert {
                slot: 1,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: 3.5,
        },
    ]);

    // Track 4: Euphoria Pluck with progressive high-shelf opening
    add_part(&mut project, 4, pluck_soft, 5, 4)?;
    add_part(&mut project, 4, pluck_main, 9, 4)?;
    add_part(&mut project, 4, pluck_main, 13, 4)?;
    add_part(&mut project, 4, pluck_soft, 17, 4)?;
    add_part(&mut project, 4, pluck_main, 25, 4)?;
    add_part(&mut project, 4, pluck_main, 29, 4)?;
    add_part(&mut project, 4, pluck_climax, 33, 4)?;
    add_part(&mut project, 4, pluck_soft, 37, 2)?;
    project.tracks[4].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(5),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: -4.5,
        },
        MixerAutomationEvent {
            tick: bar_tick(9),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: 0.5,
        },
        MixerAutomationEvent {
            tick: bar_tick(17),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: 2.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: 3.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(37),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::EqualizerHighGainDb,
            },
            value: -4.0,
        },
    ]);

    // Track 5: Trance Gate Pad (CC 1 smoothly opens rhythmic 16th gating from Breakdown -> Drop)
    add_part(&mut project, 5, pad_main, 1, 4)?;
    add_part(&mut project, 5, pad_main, 5, 4)?;
    add_part(&mut project, 5, pad_break, 17, 4)?;
    add_part(&mut project, 5, pad_break_tail, 21, 2)?;
    add_part(&mut project, 5, pad_buildup, 23, 2)?;
    add_part(&mut project, 5, pad_main, 25, 4)?;
    add_part(&mut project, 5, pad_main, 29, 4)?;
    add_part(&mut project, 5, pad_main, 33, 4)?;
    add_part(&mut project, 5, pad_outro, 37, 4)?;
    ramp_controller(
        &mut project.tracks[5].controllers,
        1,
        bar_tick(1),
        bar_tick(9),
        12,
        64,
        8,
    );
    ramp_controller(
        &mut project.tracks[5].controllers,
        1,
        bar_tick(17),
        bar_tick(22),
        10,
        72,
        10,
    );
    ramp_controller(
        &mut project.tracks[5].controllers,
        1,
        bar_tick(23),
        bar_tick(24) + TICKS_PER_BEAT * 2,
        78,
        127,
        6,
    );
    project.tracks[5].controllers.push(ControllerEvent {
        tick: bar_tick(25),
        controller: 1,
        value: 127,
    });
    project.tracks[5].controllers.push(ControllerEvent {
        tick: bar_tick(37),
        controller: 1,
        value: 16,
    });
    add_sidechain_pump(&mut project.tracks[5].controllers, 25, 12, 54, 124);
    project.tracks[5].mixer_automation.extend([
        MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::Gain,
            value: 0.35,
        },
        MixerAutomationEvent {
            tick: bar_tick(8),
            parameter: MixerParameter::Gain,
            value: 0.72,
        },
        MixerAutomationEvent {
            tick: bar_tick(17),
            parameter: MixerParameter::Gain,
            value: 0.72,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::Gain,
            value: 0.64,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 20,
            parameter: MixerParameter::Gain,
            value: 0.64,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Gain,
            value: 0.82,
        },
        MixerAutomationEvent {
            tick: bar_tick(37),
            parameter: MixerParameter::Gain,
            value: 0.45,
        },
        MixerAutomationEvent {
            tick: bar_tick(41),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.26,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25) - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.26,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 20,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.08,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25) - 20,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.08,
        },
    ]);

    // Track 6: Acid 303
    add_part(&mut project, 6, acid_pattern, 13, 4)?;
    add_part(&mut project, 6, acid_pattern, 33, 4)?;

    // Track 7: Crystal Bell Arp
    add_part(&mut project, 7, bell_soft, 17, 4)?;
    add_part(&mut project, 7, bell_bright, 33, 4)?;
    add_part(&mut project, 7, bell_soft, 37, 2)?;

    // Track 8: Horizon Riser (hard gain & send mute at Bar 24 beat 3.0 for pre-drop breath)
    project.tracks[8].notes.extend([
        note(57, bar_tick(15), TICKS_PER_BAR * 2 - 40, 102),
        note(60, bar_tick(23), TICKS_PER_BAR + TICKS_PER_BEAT * 2, 118),
    ]);
    project.tracks[8].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(15),
            value: -2_048,
        },
        PitchBend {
            tick: bar_tick(17) - 40,
            value: 6_144,
        },
        PitchBend {
            tick: bar_tick(23),
            value: -2_048,
        },
        PitchBend {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            value: 8_191,
        },
    ]);
    project.tracks[8].mixer_automation.extend([
        MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(15) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(15),
            parameter: MixerParameter::Gain,
            value: 0.18,
        },
        MixerAutomationEvent {
            tick: bar_tick(17) - 40,
            parameter: MixerParameter::Gain,
            value: 0.54,
        },
        MixerAutomationEvent {
            tick: bar_tick(17),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(23) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::Gain,
            value: 0.22,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 30,
            parameter: MixerParameter::Gain,
            value: 0.68,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.12,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 30,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.20,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.12,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 30,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.20,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
    ]);

    // Ensure every automation lane is strictly time-ordered before validation.
    for track in &mut project.tracks {
        track
            .controllers
            .sort_by_key(|event| (event.tick, event.controller));
        track.pitch_bends.sort_by_key(|event| event.tick);
        track.mixer_automation.sort_by_key(|event| event.tick);
    }

    project.validate()?;
    Ok(project)
}

fn section_metrics(
    left: &[f32],
    right: &[f32],
    sample_rate: u32,
    start_bar: u64,
    end_bar: u64,
    start_beat_offset: f64,
    end_beat_offset: f64,
) -> serde_json::Value {
    let seconds_per_beat = 60.0 / f64::from(TEMPO_BPM);
    let start_seconds = ((start_bar - 1) as f64 * 4.0 + start_beat_offset) * seconds_per_beat;
    let end_seconds = ((end_bar - 1) as f64 * 4.0 + end_beat_offset) * seconds_per_beat;
    let start_frame = (start_seconds * f64::from(sample_rate)).round() as usize;
    let end_frame = ((end_seconds * f64::from(sample_rate)).round() as usize).min(left.len());
    let window_len = end_frame.saturating_sub(start_frame).max(1);
    let mut energy = 0.0_f64;
    let mut peak = 0.0_f32;
    for frame in start_frame..end_frame {
        let left_sample = left[frame];
        let right_sample = right[frame];
        energy += f64::from(left_sample) * f64::from(left_sample)
            + f64::from(right_sample) * f64::from(right_sample);
        peak = peak.max(left_sample.abs()).max(right_sample.abs());
    }
    let rms = (energy / (window_len * 2) as f64).sqrt();
    let rms_dbfs = if rms > 1e-9 {
        20.0 * rms.log10()
    } else {
        -180.0
    };
    let peak_dbfs = if peak > 1e-9 {
        20.0 * f64::from(peak).log10()
    } else {
        -180.0
    };
    serde_json::json!({
        "start_seconds": start_seconds,
        "end_seconds": end_seconds,
        "rms": rms,
        "rms_dbfs": rms_dbfs,
        "peak": peak,
        "peak_dbfs": peak_dbfs,
    })
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let write_example = arguments.iter().any(|arg| arg == "--write-example");
    let output_directory = arguments
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/trance"));
    let stems_directory = output_directory.join("stems");
    fs::create_dir_all(&stems_directory)?;

    let project = build_trance_project()?;
    let project_path = output_directory.join("euphoric-horizon.evil");
    project.save(&project_path)?;
    if write_example {
        let example_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/songs/euphoric-horizon.evil");
        if let Some(parent) = example_path.parent() {
            fs::create_dir_all(parent)?;
        }
        project.save(&example_path)?;
        println!("wrote {}", example_path.display());
    }

    let midi_path = output_directory.join("euphoric-horizon.mid");
    let midi_report =
        evil_exports::export_native_project_to_path(&project, &output_directory, &midi_path)?;

    let rendered = evil_render::render_project(&project, &output_directory)?;
    let wav_path = output_directory.join("euphoric-horizon.wav");
    rendered.sound.write_wav(&wav_path)?;

    let plan = evil_render::stem_export_plan(&project, None)?;
    let mut stem_reports = Vec::new();
    for spec in plan.exports {
        let stem_output =
            evil_render::render_project_scoped(&project, &output_directory, spec.scope)?;
        let stem_path = stems_directory.join(&spec.file_name);
        stem_output.sound.write_wav(&stem_path)?;
        let rendered_stem_peak = stem_output
            .sound
            .left
            .iter()
            .chain(&stem_output.sound.right)
            .fold(0.0_f32, |maximum, &sample| maximum.max(sample.abs()));
        stem_reports.push(serde_json::json!({
            "file": spec.file_name,
            "note_count": stem_output.note_count,
            "peak": rendered_stem_peak,
            "pre_saturator_peak": stem_output.mix_analysis.pre_saturator_peak,
            "clipped_frames": stem_output.mix_analysis.clipped_frames,
        }));
    }

    let duration_seconds = rendered.sound.left.len() as f64 / f64::from(rendered.sound.sample_rate);
    let sections = serde_json::json!({
        "intro": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 1, 9, 0.0, 0.0),
        "progressive_groove": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 9, 17, 0.0, 0.0),
        "breakdown": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 17, 23, 0.0, 0.0),
        "buildup": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 23, 24, 0.0, 2.0),
        "pre_drop_gap": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 24, 24, 2.35, 2.90),
        "drop_a": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 25, 33, 0.0, 0.0),
        "drop_b": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 33, 37, 0.0, 0.0),
        "outro": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 37, SONG_BARS + 1, 0.0, 0.0),
    });

    let rendered_peak = rendered
        .sound
        .left
        .iter()
        .chain(&rendered.sound.right)
        .fold(0.0_f32, |maximum, &sample| maximum.max(sample.abs()));
    let report = serde_json::json!({
        "title": project.name,
        "tempo_bpm": project.tempo_bpm,
        "bars": SONG_BARS,
        "sample_rate": rendered.sound.sample_rate,
        "duration_seconds": duration_seconds,
        "note_count": rendered.note_count,
        "track_count": rendered.track_count,
        "midi_bytes": midi_report.data.len(),
        "midi_events": midi_report.event_count,
        "peak": rendered_peak,
        "pre_saturator_peak": rendered.mix_analysis.pre_saturator_peak,
        "clipped_frames": rendered.mix_analysis.clipped_frames,
        "skipped_drum_notes": rendered.skipped_drum_notes,
        "unsupported_controller_events": rendered.unsupported_controller_events,
        "unsupported_mixer_automation_events": rendered.unsupported_mixer_automation_events,
        "sections": sections,
        "stems": stem_reports,
    });
    let report_path = output_directory.join("report.json");
    fs::write(&report_path, serde_json::to_vec_pretty(&report)?)?;

    let pre_saturator_max = rendered.mix_analysis.pre_saturator_peak[0]
        .max(rendered.mix_analysis.pre_saturator_peak[1]);
    println!(
        "rendered {} ({:.2}s, {} notes, peak={:.4}, pre_sat_peak={:.4}, clipped={}, skipped_drums={}, unsupported_cc={}, unsupported_mixer={})",
        wav_path.display(),
        duration_seconds,
        rendered.note_count,
        rendered_peak,
        pre_saturator_max,
        rendered.mix_analysis.clipped_frames,
        rendered.skipped_drum_notes,
        rendered.unsupported_controller_events,
        rendered.unsupported_mixer_automation_events
    );
    Ok(())
}
