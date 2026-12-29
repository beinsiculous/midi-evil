//! Deterministic 124 BPM D-minor / Dorian -> D-major 16-bit SNES-inspired adventure
//! composition built purely with native `evil-*` crates, presets, inserts, sends, and automation.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use evil_performance::{ControllerEvent, MixerAutomationEvent, MixerParameter, PitchBend};
use evil_project::{Instrument, Note, Part, Pattern, Project, Track};
use evil_synth::{
    Bitcrush, Chorus, Compressor, Delay, DelayMode, Equalizer, InsertEffect, Reverb, SendBus,
};

const TICKS_PER_BEAT: u64 = 480;
const TICKS_PER_BAR: u64 = TICKS_PER_BEAT * 4;
const TEMPO_BPM: f32 = 124.0;
const SAMPLE_RATE: u32 = 48_000;
const SONG_BARS: u64 = 40;

// Drum pad pitches with base note 36 (C2).
const KICK: u8 = 36;
const SNARE: u8 = 37;
const CLOSED_HAT: u8 = 38;
const OPEN_HAT: u8 = 39;
const TIMPANI_LOW: u8 = 40;
const TIMPANI_HIGH: u8 = 41;
const CONSOLE_TOM: u8 = 42;
const ROLL_SNARE: u8 = 43;
const RIM_CLICK: u8 = 44;
const BELL_CYMBAL: u8 = 45;
const SHAKER: u8 = 46;
const TAMBOURINE: u8 = 47;
const BONGO_LOW: u8 = 48;
const BONGO_SLAP: u8 = 49;
const WOODBLOCK: u8 = 50;
const CRASH: u8 = 51;

// `dkc-slap-bass` detunes one octave down internally, so MIDI 41 (F2) sounds F1 (43.65 Hz)
// and MIDI 50 (D3) sounds D2 (73.4 Hz).
const BASS_D_DEEP: u8 = 38;
const BASS_E: u8 = 40;
const BASS_F: u8 = 41;
const BASS_G: u8 = 43;
const BASS_A: u8 = 45;
const BASS_BB: u8 = 46;
const BASS_B: u8 = 47;
const BASS_C: u8 = 48;
const BASS_CS: u8 = 49;
const BASS_D: u8 = 50;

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

fn build_prelude_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(SHAKER, base + TICKS_PER_BEAT, 80, 48));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 3, 80, 54));
        if bar >= 1 {
            notes.push(note(BONGO_LOW, base, 140, 68));
            notes.push(note(BONGO_SLAP, base + TICKS_PER_BEAT + 240, 110, 62));
            notes.push(note(WOODBLOCK, base + TICKS_PER_BEAT * 2 + 240, 80, 64));
        }
        if bar == 3 {
            notes.push(note(TIMPANI_LOW, base + TICKS_PER_BEAT * 2, 240, 86));
            notes.push(note(TIMPANI_HIGH, base + TICKS_PER_BEAT * 3, 240, 94));
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 3 + 240, 80, 82));
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 3 + 360, 80, 94));
        }
    }
    notes
}

fn build_theme_a_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(CRASH, base, 600, 76));
        }
        // Syncopated 16-bit platformer/RPG groove fusing kick/snare with jungle bongos.
        notes.push(note(KICK, base, 180, 120));
        notes.push(note(SNARE, base + TICKS_PER_BEAT, 200, 114));
        notes.push(note(KICK, base + TICKS_PER_BEAT + 240, 160, 108));
        notes.push(note(KICK, base + TICKS_PER_BEAT * 2, 170, 118));
        notes.push(note(SNARE, base + TICKS_PER_BEAT * 3, 200, 118));
        if bar % 2 == 1 {
            notes.push(note(KICK, base + TICKS_PER_BEAT * 3 + 240, 150, 96));
        }

        for eighth in 0..8_u64 {
            let tick = base + eighth * 240;
            if eighth == 6 && bar % 2 == 0 {
                notes.push(note(OPEN_HAT, tick, 200, 82));
            } else {
                notes.push(note(
                    CLOSED_HAT,
                    tick,
                    70,
                    if eighth % 2 == 0 { 76 } else { 58 },
                ));
            }
        }
        notes.push(note(BONGO_LOW, base + 240, 120, 74));
        notes.push(note(BONGO_SLAP, base + TICKS_PER_BEAT + 360, 100, 78));
        notes.push(note(WOODBLOCK, base + TICKS_PER_BEAT * 2 + 240, 80, 72));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 2 + 360, 60, 60));
        notes.push(note(RIM_CLICK, base + TICKS_PER_BEAT * 3 + 240, 70, 72));
        if bar == 3 {
            notes.push(note(CONSOLE_TOM, base + TICKS_PER_BEAT * 3, 140, 96));
            notes.push(note(
                TIMPANI_HIGH,
                base + TICKS_PER_BEAT * 3 + 160,
                160,
                102,
            ));
            notes.push(note(TIMPANI_LOW, base + TICKS_PER_BEAT * 3 + 320, 180, 108));
        }
    }
    notes
}

fn build_interlude_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(BONGO_LOW, base, 140, 56));
        notes.push(note(BONGO_SLAP, base + TICKS_PER_BEAT * 2 + 240, 120, 54));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT + 240, 70, 42));
        notes.push(note(WOODBLOCK, base + TICKS_PER_BEAT * 3 + 240, 70, 50));
    }
    notes
}

fn build_buildup_drums() -> Vec<Note> {
    // Cut every drum event at Bar 24 beat 3.0 so Bar 24 beats 3..4 breathe before the climax.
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
        let velocity = (58.0 + 66.0 * progress).round().clamp(1.0, 127.0) as u8;
        notes.push(note(ROLL_SNARE, cursor, step_ticks.min(70), velocity));
        if cursor.is_multiple_of(TICKS_PER_BEAT) {
            let timpani = if progress < 0.5 {
                TIMPANI_LOW
            } else {
                TIMPANI_HIGH
            };
            notes.push(note(
                timpani,
                cursor,
                220,
                (84.0 + 36.0 * progress).round() as u8,
            ));
        }
        cursor += step_ticks;
    }
    notes
}

fn build_climax_a_drums() -> Vec<Note> {
    let mut notes = build_theme_a_drums();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(TIMPANI_LOW, base, 420, 98));
        }
        // Add adventurous tambourine backbeat and pulsing bell cymbal on downbeats.
        notes.push(note(TAMBOURINE, base + TICKS_PER_BEAT, 120, 74));
        notes.push(note(TAMBOURINE, base + TICKS_PER_BEAT * 3, 120, 78));
        notes.push(note(BELL_CYMBAL, base, 240, 70));
        notes.push(note(BELL_CYMBAL, base + TICKS_PER_BEAT * 2, 240, 64));
    }
    notes
}

fn build_finale_b_drums() -> Vec<Note> {
    let mut notes = build_climax_a_drums();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(TIMPANI_LOW, base, 360, 98));
        notes.push(note(TIMPANI_HIGH, base + TICKS_PER_BEAT * 2, 300, 96));
        if bar == 3 {
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 2 + 240, 60, 96));
            notes.push(note(ROLL_SNARE, base + TICKS_PER_BEAT * 2 + 360, 60, 106));
            notes.push(note(CONSOLE_TOM, base + TICKS_PER_BEAT * 3, 120, 106));
            notes.push(note(
                TIMPANI_HIGH,
                base + TICKS_PER_BEAT * 3 + 160,
                140,
                112,
            ));
            notes.push(note(TIMPANI_LOW, base + TICKS_PER_BEAT * 3 + 320, 160, 120));
        }
    }
    notes
}

fn build_coda_drums() -> Vec<Note> {
    vec![
        note(CRASH, 0, 720, 88),
        note(TIMPANI_LOW, 0, 720, 106),
        note(BONGO_LOW, TICKS_PER_BAR, 160, 62),
        note(WOODBLOCK, TICKS_PER_BAR + TICKS_PER_BEAT * 2, 90, 52),
    ]
}

fn build_prelude_bass_pattern() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_D, 0, TICKS_PER_BEAT * 2 - 40, 80),
        note(BASS_D_DEEP, TICKS_PER_BEAT * 2, TICKS_PER_BEAT * 2 - 60, 74),
        note(BASS_A, bar, TICKS_PER_BAR - 60, 78),
        note(BASS_BB, bar * 2, TICKS_PER_BAR - 60, 80),
        note(BASS_C, bar * 3, TICKS_PER_BEAT * 2 - 40, 82),
        note(
            BASS_A,
            bar * 3 + TICKS_PER_BEAT * 2,
            TICKS_PER_BEAT * 2 - 60,
            78,
        ),
    ]
}

fn build_theme_a_bass_pattern() -> Vec<Note> {
    // Voice-led D-minor -> Bb -> C -> A7 adventure groove with true low fifths and walkups.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Dm)
        note(BASS_D, 0, 220, 116),
        note(BASS_D, 360, 95, 90),
        note(BASS_A, 720, 200, 108),
        note(BASS_D, 960, 220, 114),
        note(BASS_C, 1_440, 190, 104),
        note(BASS_A, 1_680, 200, 108),
        // Bar 2 (Bb)
        note(BASS_BB, bar, 220, 116),
        note(BASS_BB, bar + 360, 95, 90),
        note(BASS_F + 12, bar + 720, 200, 104),
        note(BASS_BB, bar + 960, 220, 114),
        note(BASS_BB, bar + 1_440, 190, 106),
        note(BASS_B, bar + 1_680, 200, 110),
        // Bar 3 (C)
        note(BASS_C, bar * 2, 220, 116),
        note(BASS_C, bar * 2 + 360, 95, 90),
        note(BASS_G, bar * 2 + 720, 200, 110),
        note(BASS_C, bar * 2 + 960, 220, 114),
        note(BASS_BB, bar * 2 + 1_560, 220, 106),
        // Bar 4 (A7 -> leading-tone walkup into Dm)
        note(BASS_A, bar * 3, 420, 118),
        note(BASS_E, bar * 3 + 480, 420, 112),
        note(BASS_G, bar * 3 + 960, 420, 110),
        note(BASS_A, bar * 3 + 1_440, 190, 112),
        note(BASS_CS, bar * 3 + 1_680, 200, 114),
    ]
}

fn build_interlude_bass_pattern() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_D, 0, TICKS_PER_BEAT * 2 - 40, 78),
        note(BASS_D_DEEP, TICKS_PER_BEAT * 2, TICKS_PER_BEAT * 2 - 60, 74),
        note(BASS_A, bar, TICKS_PER_BEAT * 2 - 40, 76),
        note(
            BASS_A,
            bar + TICKS_PER_BEAT * 2,
            TICKS_PER_BEAT * 2 - 60,
            74,
        ),
        note(BASS_BB, bar * 2, TICKS_PER_BEAT * 2 - 40, 80),
        note(
            BASS_BB,
            bar * 2 + TICKS_PER_BEAT * 2,
            TICKS_PER_BEAT * 2 - 60,
            76,
        ),
        note(BASS_C, bar * 3, TICKS_PER_BEAT * 2 - 40, 82),
        note(
            BASS_C,
            bar * 3 + TICKS_PER_BEAT * 2,
            TICKS_PER_BEAT * 2 - 60,
            78,
        ),
    ]
}

fn build_interlude_tail_bass() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_G, 0, TICKS_PER_BAR - 60, 80),
        note(BASS_A, bar, TICKS_PER_BAR - 60, 82),
    ]
}

fn build_buildup_bass_pattern() -> Vec<Note> {
    // End cleanly before Bar 24 beat 3.0 so only concert-hall decay occupies the pre-climax breath.
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_BB, 0, 200, 96),
        note(BASS_BB, 240, 200, 98),
        note(BASS_BB, 480, 200, 102),
        note(BASS_BB, 720, 200, 104),
        note(BASS_C, 960, 200, 106),
        note(BASS_C, 1_200, 200, 108),
        note(BASS_CS, 1_440, 200, 110),
        note(BASS_CS, 1_680, 200, 114),
        note(BASS_A, bar, 200, 116),
        note(BASS_A, bar + 240, 200, 118),
        note(BASS_A, bar + 480, 200, 120),
        note(BASS_A, bar + 720, 200, 122),
    ]
}

fn build_climax_bass_pattern() -> Vec<Note> {
    // Deep F1 -> G1 -> Bb1 -> A1 progression with true octave pops (root + 12).
    let roots = [BASS_F, BASS_G, BASS_BB, BASS_A];
    let mut notes = Vec::new();
    for (bar_index, &root) in roots.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        let fifth = root + 7;
        let octave = root + 12;
        notes.push(note(root, base, 210, 120));
        notes.push(note(root, base + 360, 95, 92));
        notes.push(note(fifth, base + 720, 190, 110));
        notes.push(note(root, base + 960, 210, 118));
        if bar_index == 3 {
            // Heroic turnaround climb A1 -> B1 -> C#2 -> E2 into the next phrase.
            notes.push(note(BASS_B, base + 1_200, 190, 110));
            notes.push(note(BASS_CS, base + 1_440, 190, 114));
            notes.push(note(BASS_E + 12, base + 1_680, 200, 118));
        } else {
            notes.push(note(octave, base + 1_200, 160, 108));
            notes.push(note(fifth, base + 1_440, 190, 108));
            notes.push(note(root, base + 1_680, 180, 114));
        }
    }
    notes
}

fn build_coda_bass_pattern() -> Vec<Note> {
    vec![
        note(BASS_D, 0, TICKS_PER_BEAT * 3, 88),
        note(BASS_D_DEEP, TICKS_PER_BAR, TICKS_PER_BAR * 2, 78),
    ]
}

fn add_bass_kick_ducking(
    events: &mut Vec<ControllerEvent>,
    start_bar_one_based: u64,
    bars: u64,
    low_value: u8,
    high_value: u8,
) {
    for bar_offset in 0..bars {
        for beat in [0_u64, 2] {
            let tick = bar_tick(start_bar_one_based + bar_offset) + beat * TICKS_PER_BEAT;
            ramp_controller(events, 11, tick, tick + 100, low_value, high_value, 2);
        }
    }
}

fn build_hero_oboe_theme_a() -> Vec<Note> {
    // Noble D-minor -> Bb -> C -> A7 adventure theme with singing legato phrasing.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Dm)
        note(69, 0, 460, 108),
        note(74, 480, 700, 118),
        note(72, 1_200, 220, 106),
        note(69, 1_440, 440, 110),
        // Bar 2 (Bb)
        note(70, bar, 460, 112),
        note(74, bar + 480, 460, 114),
        note(77, bar + 960, 700, 120),
        note(74, bar + 1_680, 220, 106),
        // Bar 3 (C)
        note(72, bar * 2, 460, 112),
        note(76, bar * 2 + 480, 460, 116),
        note(79, bar * 2 + 960, 460, 122),
        note(76, bar * 2 + 1_440, 440, 112),
        // Bar 4 (A7)
        note(73, bar * 3, 700, 114),
        note(74, bar * 3 + 720, 220, 112),
        note(76, bar * 3 + 960, 460, 118),
        note(69, bar * 3 + 1_440, 440, 108),
    ]
}

fn build_hero_oboe_climax() -> Vec<Note> {
    // Soaring octave-lifted airship melody over Fmaj7 -> G(Dorian) -> Bbmaj7 -> A7.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Fmaj7)
        note(81, 0, 700, 122),
        note(79, 720, 220, 112),
        note(77, 960, 460, 116),
        note(72, 1_440, 440, 112),
        // Bar 2 (G)
        note(79, bar, 460, 118),
        note(81, bar + 480, 220, 116),
        note(83, bar + 720, 220, 120),
        note(84, bar + 960, 700, 124),
        note(83, bar + 1_680, 220, 114),
        // Bar 3 (Bbmaj7)
        note(81, bar * 2, 460, 120),
        note(77, bar * 2 + 480, 460, 114),
        note(74, bar * 2 + 960, 460, 112),
        note(77, bar * 2 + 1_440, 440, 116),
        // Bar 4 (A7 lift back to D minor / D major coda)
        note(76, bar * 3, 460, 118),
        note(79, bar * 3 + 480, 460, 120),
        note(81, bar * 3 + 960, 460, 124),
        note(73, bar * 3 + 1_440, 440, 116),
    ]
}

fn build_brass_fanfare_buildup() -> Vec<Note> {
    // Cuts cleanly at Bar 24 beat 3.0 so the concert-hall breath stays open.
    let bar = TICKS_PER_BAR;
    vec![
        note(58, 0, 440, 96),
        note(62, 0, 440, 88),
        note(60, 480, 440, 102),
        note(64, 480, 440, 94),
        note(62, 960, 440, 108),
        note(65, 960, 440, 98),
        note(64, 1_440, 440, 112),
        note(67, 1_440, 440, 102),
        note(61, bar, 900, 118),
        note(69, bar, 900, 122),
    ]
}

fn build_brass_countermelody() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(57, 0, 700, 108),
        note(62, 0, 700, 100),
        note(57, 960, 440, 102),
        note(58, bar, 700, 110),
        note(62, bar, 700, 104),
        note(60, bar * 2, 700, 112),
        note(64, bar * 2, 700, 106),
        note(57, bar * 3, 440, 108),
        note(61, bar * 3 + 480, 440, 114),
        note(64, bar * 3 + 960, 680, 118),
    ]
}

fn build_crystal_prelude_arp(chords: &[&[u8]; 4], velocity: u8) -> Vec<Note> {
    // Classic cascading 16th-note Final Fantasy prelude arpeggio sweep up and down.
    let pattern = [0_usize, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, 1, 2, 3, 4, 5];
    let mut notes = Vec::new();
    for (bar_index, chord) in chords.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &chord_index) in pattern.iter().enumerate() {
            let pitch = chord[chord_index];
            let accent = if step % 4 == 0 { 10 } else { 0 };
            notes.push(note(
                pitch,
                base + step as u64 * 120,
                160,
                velocity.saturating_add(accent),
            ));
        }
    }
    notes
}

fn build_coda_harp_run() -> Vec<Note> {
    // Picardy D-major ascending crystal prelude arpeggio ringing into stereo echo.
    let pitches = [
        50_u8, 54, 57, 61, 64, 62, 66, 69, 73, 76, 74, 78, 81, 85, 86,
    ];
    let mut notes = Vec::new();
    for (index, &pitch) in pitches.iter().enumerate() {
        notes.push(note(
            pitch,
            index as u64 * 160,
            TICKS_PER_BAR * 3 - index as u64 * 160,
            (84 + (index as u8) * 2).min(118),
        ));
    }
    notes
}

fn build_string_pad(chords: &[&[u8]], velocity: u8) -> Vec<Note> {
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

fn build_rhodes_chords(chords: &[&[u8]; 4], velocity: u8) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar_index, chord) in chords.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for &pitch in *chord {
            notes.push(note(pitch, base, TICKS_PER_BEAT * 2 + 120, velocity));
            notes.push(note(
                pitch,
                base + TICKS_PER_BEAT * 3,
                TICKS_PER_BEAT - 60,
                velocity.saturating_sub(10),
            ));
        }
    }
    notes
}

fn build_flute_duet() -> Vec<Note> {
    // Wistful DKC Aquatic Ambience-inspired flute answers.
    let bar = TICKS_PER_BAR;
    vec![
        note(74, 240, 680, 92),
        note(72, 960, 440, 88),
        note(69, 1_440, 420, 84),
        note(70, bar, 900, 90),
        note(74, bar + 960, 440, 96),
        note(72, bar * 2, 700, 92),
        note(69, bar * 2 + 720, 220, 86),
        note(67, bar * 2 + 960, 900, 88),
        note(69, bar * 3 + 240, 680, 92),
        note(72, bar * 3 + 960, 440, 94),
        note(74, bar * 3 + 1_440, 420, 96),
    ]
}

fn build_celesta_sparkle(velocity: u8) -> Vec<Note> {
    let bars: [&[u8]; 4] = [
        &[81, 86, 89, 86, 81, 77, 81, 84],
        &[79, 83, 86, 83, 79, 74, 79, 83],
        &[77, 82, 86, 82, 77, 74, 77, 81],
        &[76, 81, 85, 81, 76, 73, 76, 81],
    ];
    let mut notes = Vec::new();
    for (bar_index, pitches) in bars.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &pitch) in pitches.iter().enumerate() {
            notes.push(note(
                pitch,
                base + step as u64 * 240,
                190,
                velocity.saturating_add(if step % 4 == 0 { 10 } else { 0 }),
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

fn apply_pre_climax_breath_cut(
    project: &mut Project,
    track_index: usize,
    hold_gain: f32,
    restore_gain: f32,
    restore_sends: [f32; 2],
) {
    let cut_tick = bar_tick(24) + TICKS_PER_BEAT * 2;
    let drop_tick = bar_tick(25);
    project.tracks[track_index].mixer_automation.extend([
        MixerAutomationEvent {
            tick: cut_tick - 20,
            parameter: MixerParameter::Gain,
            value: hold_gain,
        },
        MixerAutomationEvent {
            tick: cut_tick,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: drop_tick - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: drop_tick,
            parameter: MixerParameter::Gain,
            value: restore_gain,
        },
        MixerAutomationEvent {
            tick: cut_tick - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: restore_sends[0],
        },
        MixerAutomationEvent {
            tick: cut_tick,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: drop_tick - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: drop_tick,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: restore_sends[0],
        },
        MixerAutomationEvent {
            tick: cut_tick - 20,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: restore_sends[1],
        },
        MixerAutomationEvent {
            tick: cut_tick,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: drop_tick - 20,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: drop_tick,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: restore_sends[1],
        },
    ]);
}

fn build_snes_project() -> Result<Project, Box<dyn Error>> {
    let mut project = Project::new("Crystal Canopy Airship");
    project.tempo_bpm = TEMPO_BPM;
    project.beats_per_bar = 4;
    project.beat_unit = 4;
    project.ticks_per_quarter = TICKS_PER_BEAT as u16;
    project.sample_rate = SAMPLE_RATE;
    project.master_gain = 0.42;
    project.send_buses = [
        SendBus {
            gain: 0.18,
            effect: Some(InsertEffect::Reverb(Reverb {
                room_size: 0.64,
                damping: 0.50,
                mix: 1.0,
            })),
        },
        SendBus {
            gain: 0.16,
            effect: Some(InsertEffect::Delay(Delay {
                time_seconds: 0.363,
                beats_per_cycle: Some(0.75),
                maximum_time_seconds: Some(0.75),
                feedback: 0.32,
                mix: 1.0,
                mode: DelayMode::PingPong,
                tail_seconds: 3.0,
                ..Delay::default()
            })),
        },
    ];

    // Instruments
    let mut drums_instrument = Instrument::drum_kit("16-Bit Console Drums", "snes-16bit");
    drums_instrument.gain = 0.72;
    drums_instrument.send_gains = [0.06, 0.0];
    drums_instrument.inserts = vec![
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 1.5,
            mid_gain_db: -1.0,
            high_gain_db: 3.0,
            mix: 1.0,
        }),
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.6,
            attack_seconds: 0.005,
            release_seconds: 0.085,
            makeup_gain_db: 2.5,
            mix: 0.80,
        }),
    ];

    let mut bass_instrument = Instrument::synth("16-Bit Slap Bass", "dkc-slap-bass");
    bass_instrument.gain = 0.50;
    bass_instrument.pan = 0.0;
    bass_instrument.pitch_bend_range_semitones = 2.0;
    bass_instrument.send_gains = [0.0, 0.0];
    bass_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.5,
            attack_seconds: 0.010,
            release_seconds: 0.09,
            makeup_gain_db: 1.5,
            mix: 0.80,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 1.5,
            mid_gain_db: -2.0,
            high_gain_db: -1.0,
            mix: 1.0,
        }),
    ];

    let mut oboe_instrument = Instrument::synth("Heroic Woodwind", "snes-hero-oboe");
    oboe_instrument.gain = 0.74;
    oboe_instrument.pan = -0.05;
    oboe_instrument.pitch_bend_range_semitones = 2.0;
    oboe_instrument.send_gains = [0.20, 0.08];
    oboe_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -15.0,
            ratio: 2.4,
            attack_seconds: 0.012,
            release_seconds: 0.12,
            makeup_gain_db: 2.0,
            mix: 0.70,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -6.0,
            mid_gain_db: 2.5,
            high_gain_db: 1.5,
            mix: 1.0,
        }),
    ];

    let mut brass_instrument = Instrument::synth("Airship Brass", "brass-mono");
    brass_instrument.gain = 0.48;
    brass_instrument.pan = 0.22;
    brass_instrument.send_gains = [0.20, 0.06];
    brass_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -7.0,
        mid_gain_db: 1.5,
        high_gain_db: 1.0,
        mix: 1.0,
    })];

    let mut harp_instrument = Instrument::synth("Crystal Prelude Harp", "brr-crystal-harp");
    harp_instrument.gain = 0.58;
    harp_instrument.pan = -0.26;
    harp_instrument.send_gains = [0.22, 0.10];
    harp_instrument.inserts = vec![
        InsertEffect::Bitcrush(Bitcrush {
            bits: 12,
            downsample: 2,
            mix: 0.14,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -9.0,
            mid_gain_db: -0.5,
            high_gain_db: 2.5,
            mix: 1.0,
        }),
    ];

    let mut strings_instrument = Instrument::synth("Velvet 16-Bit Strings", "spc-velvet-strings");
    strings_instrument.gain = 0.34;
    strings_instrument.pan = 0.0;
    strings_instrument.send_gains = [0.24, 0.05];
    strings_instrument.inserts = vec![
        InsertEffect::Chorus(Chorus {
            rate_hz: 0.55,
            depth_seconds: 0.004,
            delay_seconds: 0.017,
            feedback: 0.12,
            mix: 0.24,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -8.0,
            mid_gain_db: -1.5,
            high_gain_db: 0.5,
            mix: 1.0,
        }),
    ];

    let mut rhodes_instrument = Instrument::synth("Amber Rhodes", "amber-tines");
    rhodes_instrument.gain = 0.40;
    rhodes_instrument.pan = 0.24;
    rhodes_instrument.send_gains = [0.18, 0.12];
    rhodes_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -7.0,
        mid_gain_db: 1.0,
        high_gain_db: 1.0,
        mix: 1.0,
    })];

    let mut flute_instrument = Instrument::synth("Ether Flute", "ether-whistle");
    flute_instrument.gain = 0.64;
    flute_instrument.pan = 0.16;
    flute_instrument.send_gains = [0.24, 0.16];
    flute_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -8.0,
        mid_gain_db: 1.5,
        high_gain_db: 1.5,
        mix: 1.0,
    })];

    let mut celesta_instrument = Instrument::synth("Crystal Celesta", "clockwork-celesta");
    celesta_instrument.gain = 0.48;
    celesta_instrument.pan = -0.20;
    celesta_instrument.send_gains = [0.22, 0.16];
    celesta_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -10.0,
        mid_gain_db: 0.5,
        high_gain_db: 2.0,
        mix: 1.0,
    })];

    let instrument_indices = [
        project.add_instrument(drums_instrument)?,
        project.add_instrument(bass_instrument)?,
        project.add_instrument(oboe_instrument)?,
        project.add_instrument(brass_instrument)?,
        project.add_instrument(harp_instrument)?,
        project.add_instrument(strings_instrument)?,
        project.add_instrument(rhodes_instrument)?,
        project.add_instrument(flute_instrument)?,
        project.add_instrument(celesta_instrument)?,
    ];

    let track_names = [
        "16-Bit Console Drums",
        "16-Bit Slap Bass",
        "Heroic Woodwind",
        "Airship Brass",
        "Crystal Prelude Harp",
        "Velvet 16-Bit Strings",
        "Amber Rhodes",
        "Ether Flute",
        "Crystal Celesta",
    ];
    for (index, name) in track_names.iter().enumerate() {
        project.add_track(Track {
            name: (*name).to_owned(),
            instrument: instrument_indices[index],
            ..Track::default()
        })?;
    }

    // Named reusable patterns
    let prelude_drums = add_pattern(&mut project, "Prelude Drums 4B", 4, build_prelude_drums())?;
    let theme_a_drums = add_pattern(&mut project, "Theme A Drums 4B", 4, build_theme_a_drums())?;
    let interlude_drums = add_pattern(
        &mut project,
        "Interlude Drums 4B",
        4,
        build_interlude_drums(),
    )?;
    let buildup_drums = add_pattern(&mut project, "Timpani Buildup 2B", 2, build_buildup_drums())?;
    let climax_a_drums = add_pattern(&mut project, "Climax A Drums 4B", 4, build_climax_a_drums())?;
    let finale_b_drums = add_pattern(&mut project, "Finale B Drums 4B", 4, build_finale_b_drums())?;
    let coda_drums = add_pattern(&mut project, "Coda Drums 4B", 4, build_coda_drums())?;

    let bass_prelude = add_pattern(
        &mut project,
        "Bass Prelude 4B",
        4,
        build_prelude_bass_pattern(),
    )?;
    let bass_theme_a = add_pattern(
        &mut project,
        "Slap Bass Theme A",
        4,
        build_theme_a_bass_pattern(),
    )?;
    let bass_interlude = add_pattern(
        &mut project,
        "Bass Interlude 4B",
        4,
        build_interlude_bass_pattern(),
    )?;
    let bass_interlude_tail = add_pattern(
        &mut project,
        "Bass Interlude Tail",
        2,
        build_interlude_tail_bass(),
    )?;
    let bass_buildup = add_pattern(
        &mut project,
        "Bass Buildup 2B",
        2,
        build_buildup_bass_pattern(),
    )?;
    let bass_climax = add_pattern(
        &mut project,
        "Slap Bass Climax",
        4,
        build_climax_bass_pattern(),
    )?;
    let bass_coda = add_pattern(&mut project, "Bass Coda 4B", 4, build_coda_bass_pattern())?;

    let oboe_theme_a = add_pattern(
        &mut project,
        "Heroic Woodwind A",
        4,
        build_hero_oboe_theme_a(),
    )?;
    let oboe_climax = add_pattern(
        &mut project,
        "Heroic Woodwind Climax",
        4,
        build_hero_oboe_climax(),
    )?;

    let brass_buildup = add_pattern(
        &mut project,
        "Brass Fanfare Build",
        2,
        build_brass_fanfare_buildup(),
    )?;
    let brass_counter = add_pattern(
        &mut project,
        "Brass Counter 4B",
        4,
        build_brass_countermelody(),
    )?;

    let prelude_harp_chords: [&[u8]; 4] = [
        &[50, 53, 57, 64, 69, 74],
        &[45, 52, 55, 60, 64, 69],
        &[46, 53, 57, 62, 65, 69],
        &[48, 52, 55, 60, 64, 67],
    ];
    let finale_harp_chords: [&[u8]; 4] = [
        &[53, 57, 60, 64, 69, 72],
        &[55, 59, 62, 67, 71, 74],
        &[58, 62, 65, 69, 74, 77],
        &[57, 61, 64, 67, 73, 76],
    ];
    let harp_prelude = add_pattern(
        &mut project,
        "Crystal Harp Prelude",
        4,
        build_crystal_prelude_arp(&prelude_harp_chords, 74),
    )?;
    let harp_finale = add_pattern(
        &mut project,
        "Crystal Harp Finale",
        4,
        build_crystal_prelude_arp(&finale_harp_chords, 80),
    )?;
    let harp_coda = add_pattern(&mut project, "Crystal Harp Coda", 4, build_coda_harp_run())?;

    let main_strings: [&[u8]; 4] = [
        &[50, 53, 57, 64],
        &[46, 53, 57, 62],
        &[48, 52, 55, 60],
        &[45, 49, 52, 55],
    ];
    let climax_strings: [&[u8]; 4] = [
        &[53, 57, 60, 64],
        &[55, 59, 62, 67],
        &[46, 53, 57, 62],
        &[45, 49, 52, 57],
    ];
    let strings_main = add_pattern(
        &mut project,
        "Velvet Strings Main",
        4,
        build_string_pad(&main_strings, 74),
    )?;
    let strings_climax = add_pattern(
        &mut project,
        "Velvet Strings Climax",
        4,
        build_string_pad(&climax_strings, 84),
    )?;
    let strings_buildup_notes = {
        let mut notes = Vec::new();
        // End strictly by Bar 24 beat 3.0 so the pre-climax breath stays clean.
        for &pitch in &[45_u8, 49, 52, 55] {
            notes.push(note(pitch, 0, TICKS_PER_BAR + TICKS_PER_BEAT * 2 - 40, 82));
        }
        notes
    };
    let strings_buildup = add_pattern(
        &mut project,
        "Velvet Strings Build",
        2,
        strings_buildup_notes,
    )?;
    let strings_picardy = add_pattern(
        &mut project,
        "Velvet Strings D Maj",
        4,
        [50_u8, 54, 57, 61, 64]
            .iter()
            .map(|&pitch| note(pitch, 0, TICKS_PER_BAR * 3, 68))
            .collect(),
    )?;

    let rhodes_main_chords: [&[u8]; 4] = [
        &[50, 53, 57, 64],
        &[45, 48, 52, 55],
        &[46, 50, 53, 57],
        &[48, 52, 55, 57],
    ];
    let rhodes_main = add_pattern(
        &mut project,
        "Amber Rhodes Main",
        4,
        build_rhodes_chords(&rhodes_main_chords, 74),
    )?;
    let rhodes_soft = add_pattern(
        &mut project,
        "Amber Rhodes Soft",
        4,
        build_rhodes_chords(&rhodes_main_chords, 62),
    )?;

    let flute_duet = add_pattern(&mut project, "Ether Flute Duet", 4, build_flute_duet())?;
    let celesta_soft = add_pattern(
        &mut project,
        "Crystal Celesta Soft",
        4,
        build_celesta_sparkle(68),
    )?;
    let celesta_bright = add_pattern(
        &mut project,
        "Crystal Celesta Bright",
        4,
        build_celesta_sparkle(84),
    )?;
    let celesta_picardy = add_pattern(
        &mut project,
        "Crystal Celesta Coda",
        4,
        vec![
            note(74, 0, 1_440, 82),
            note(78, 480, 1_440, 84),
            note(81, 960, 1_920, 88),
            note(86, 1_920, 2_880, 92),
        ],
    )?;

    // Arrangement: 40 bars total.
    // Track 0: 16-Bit Console Drums
    add_part(&mut project, 0, prelude_drums, 1, 4)?;
    add_part(&mut project, 0, prelude_drums, 5, 4)?;
    add_part(&mut project, 0, theme_a_drums, 9, 4)?;
    add_part(&mut project, 0, theme_a_drums, 13, 4)?;
    add_part(&mut project, 0, interlude_drums, 17, 4)?;
    add_part(&mut project, 0, buildup_drums, 23, 2)?;
    add_part(&mut project, 0, climax_a_drums, 25, 4)?;
    add_part(&mut project, 0, climax_a_drums, 29, 4)?;
    add_part(&mut project, 0, finale_b_drums, 33, 4)?;
    add_part(&mut project, 0, coda_drums, 37, 4)?;
    apply_pre_climax_breath_cut(&mut project, 0, 0.72, 0.78, [0.06, 0.0]);

    // Track 1: 16-Bit Slap Bass
    add_part(&mut project, 1, bass_prelude, 5, 4)?;
    add_part(&mut project, 1, bass_theme_a, 9, 4)?;
    add_part(&mut project, 1, bass_theme_a, 13, 4)?;
    add_part(&mut project, 1, bass_interlude, 17, 4)?;
    add_part(&mut project, 1, bass_interlude_tail, 21, 2)?;
    add_part(&mut project, 1, bass_buildup, 23, 2)?;
    add_part(&mut project, 1, bass_climax, 25, 4)?;
    add_part(&mut project, 1, bass_climax, 29, 4)?;
    add_part(&mut project, 1, bass_climax, 33, 4)?;
    add_part(&mut project, 1, bass_coda, 37, 4)?;
    project.tracks[1].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(12) + TICKS_PER_BEAT * 3,
            value: -1_024,
        },
        PitchBend {
            tick: bar_tick(12) + TICKS_PER_BEAT * 3 + 220,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(28) + TICKS_PER_BEAT * 3,
            value: -1_536,
        },
        PitchBend {
            tick: bar_tick(28) + TICKS_PER_BEAT * 3 + 240,
            value: 0,
        },
    ]);
    add_bass_kick_ducking(&mut project.tracks[1].controllers, 9, 8, 82, 125);
    add_bass_kick_ducking(&mut project.tracks[1].controllers, 25, 12, 82, 125);
    apply_pre_climax_breath_cut(&mut project, 1, 0.50, 0.56, [0.0, 0.0]);

    // Track 2: Heroic Woodwind
    add_part(&mut project, 2, oboe_theme_a, 9, 4)?;
    add_part(&mut project, 2, oboe_theme_a, 13, 4)?;
    add_part(&mut project, 2, oboe_climax, 25, 4)?;
    add_part(&mut project, 2, oboe_climax, 29, 4)?;
    add_part(&mut project, 2, oboe_climax, 33, 4)?;
    ramp_controller(
        &mut project.tracks[2].controllers,
        1,
        bar_tick(9),
        bar_tick(17),
        48,
        108,
        8,
    );
    ramp_controller(
        &mut project.tracks[2].controllers,
        1,
        bar_tick(25),
        bar_tick(37),
        84,
        127,
        8,
    );
    ramp_controller(
        &mut project.tracks[2].controllers,
        11,
        bar_tick(9),
        bar_tick(17),
        96,
        118,
        8,
    );
    ramp_controller(
        &mut project.tracks[2].controllers,
        11,
        bar_tick(25),
        bar_tick(37),
        110,
        126,
        8,
    );
    project.tracks[2].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(9) + 460,
            value: -1_024,
        },
        PitchBend {
            tick: bar_tick(9) + 520,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(25) + 700,
            value: 1_024,
        },
        PitchBend {
            tick: bar_tick(25) + 760,
            value: 0,
        },
    ]);

    // Track 3: Airship Brass
    add_part(&mut project, 3, brass_buildup, 23, 2)?;
    add_part(&mut project, 3, brass_counter, 25, 4)?;
    add_part(&mut project, 3, brass_counter, 29, 4)?;
    add_part(&mut project, 3, brass_counter, 33, 4)?;
    apply_pre_climax_breath_cut(&mut project, 3, 0.48, 0.54, [0.20, 0.06]);

    // Track 4: Crystal Prelude Harp
    add_part(&mut project, 4, harp_prelude, 1, 4)?;
    add_part(&mut project, 4, harp_prelude, 5, 4)?;
    add_part(&mut project, 4, harp_prelude, 9, 4)?;
    add_part(&mut project, 4, harp_prelude, 17, 4)?;
    add_part(&mut project, 4, harp_finale, 25, 4)?;
    add_part(&mut project, 4, harp_finale, 33, 4)?;
    add_part(&mut project, 4, harp_coda, 37, 4)?;

    // Track 5: Velvet 16-Bit Strings
    add_part(&mut project, 5, strings_main, 1, 4)?;
    add_part(&mut project, 5, strings_main, 5, 4)?;
    add_part(&mut project, 5, strings_main, 13, 4)?;
    add_part(&mut project, 5, strings_main, 17, 4)?;
    add_part(&mut project, 5, strings_buildup, 23, 2)?;
    add_part(&mut project, 5, strings_climax, 25, 4)?;
    add_part(&mut project, 5, strings_climax, 29, 4)?;
    add_part(&mut project, 5, strings_climax, 33, 4)?;
    add_part(&mut project, 5, strings_picardy, 37, 4)?;
    project.tracks[5].mixer_automation.extend([
        MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::Gain,
            value: 0.26,
        },
        MixerAutomationEvent {
            tick: bar_tick(8),
            parameter: MixerParameter::Gain,
            value: 0.38,
        },
        MixerAutomationEvent {
            tick: bar_tick(17),
            parameter: MixerParameter::Gain,
            value: 0.30,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::Gain,
            value: 0.40,
        },
        MixerAutomationEvent {
            tick: bar_tick(37),
            parameter: MixerParameter::Gain,
            value: 0.28,
        },
        MixerAutomationEvent {
            tick: bar_tick(41),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
    ]);
    apply_pre_climax_breath_cut(&mut project, 5, 0.40, 0.44, [0.24, 0.05]);

    // Track 6: Amber Rhodes
    add_part(&mut project, 6, rhodes_soft, 1, 4)?;
    add_part(&mut project, 6, rhodes_main, 5, 4)?;
    add_part(&mut project, 6, rhodes_soft, 17, 4)?;
    add_part(&mut project, 6, rhodes_main, 25, 4)?;
    add_part(&mut project, 6, rhodes_main, 33, 4)?;

    // Track 7: Ether Flute
    add_part(&mut project, 7, flute_duet, 5, 4)?;
    add_part(&mut project, 7, flute_duet, 17, 4)?;

    // Track 8: Crystal Celesta
    add_part(&mut project, 8, celesta_soft, 17, 4)?;
    add_part(&mut project, 8, celesta_bright, 33, 4)?;
    add_part(&mut project, 8, celesta_picardy, 37, 4)?;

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
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/snes"));
    let stems_directory = output_directory.join("stems");
    fs::create_dir_all(&stems_directory)?;

    let project = build_snes_project()?;
    let project_path = output_directory.join("crystal-canopy-airship.evil");
    project.save(&project_path)?;
    if write_example {
        let example_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/songs/crystal-canopy-airship.evil");
        if let Some(parent) = example_path.parent() {
            fs::create_dir_all(parent)?;
        }
        project.save(&example_path)?;
        println!("wrote {}", example_path.display());
    }

    let midi_path = output_directory.join("crystal-canopy-airship.mid");
    let midi_report =
        evil_exports::export_native_project_to_path(&project, &output_directory, &midi_path)?;

    let rendered = evil_render::render_project(&project, &output_directory)?;
    let wav_path = output_directory.join("crystal-canopy-airship.wav");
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
        "crystal_prelude": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 1, 9, 0.0, 0.0),
        "adventure_theme_a": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 9, 17, 0.0, 0.0),
        "aquatic_interlude": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 17, 23, 0.0, 0.0),
        "timpani_fanfare_buildup": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 23, 24, 0.0, 2.0),
        "pre_climax_breath": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 24, 24, 2.35, 2.90),
        "airship_climax_a": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 25, 33, 0.0, 0.0),
        "grand_finale_b": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 33, 37, 0.0, 0.0),
        "prelude_coda": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 37, SONG_BARS + 1, 0.0, 0.0),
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
