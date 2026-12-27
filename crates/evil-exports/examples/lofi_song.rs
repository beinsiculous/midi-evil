//! Deterministic 82 BPM C-minor / Eb-major neo-soul lo-fi chillhop composition
//! built purely with native `evil-*` crates, presets, inserts, sends, and automation.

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
const TEMPO_BPM: f32 = 82.0;
const SAMPLE_RATE: u32 = 48_000;
const SONG_BARS: u64 = 36;
const SWING_OFFSET_TICKS: u64 = 28;
const LAID_BACK_SNARE_TICKS: u64 = 10;

// Drum pad pitches with base note 36 (C2).
const KICK: u8 = 36;
const SNARE: u8 = 37;
const CLOSED_HAT: u8 = 38;
const OPEN_HAT: u8 = 39;
const LOW_TOM: u8 = 40;
const MID_TOM: u8 = 41;
const HIGH_TOM: u8 = 42;
const GHOST_BRUSH: u8 = 43;
const CROSS_STICK: u8 = 44;
const RIDE: u8 = 45;
const SHAKER: u8 = 46;
const FINGER_SNAP: u8 = 47;
const VINYL_CRACKLE: u8 = 48;
const JAZZ_CHORD: u8 = 49;
const REVERSE_SWELL: u8 = 50;
const CRASH: u8 = 51;

// `mellow-fretless-bass` detunes one octave down internally, so MIDI 48 (C3) sounds C2 (65.4 Hz)
// and MIDI 41 (F2) sounds F1 (43.65 Hz).
const BASS_E: u8 = 40;
const BASS_F: u8 = 41;
const BASS_G: u8 = 43;
const BASS_AB: u8 = 44;
const BASS_A: u8 = 45;
const BASS_BB: u8 = 46;
const BASS_B: u8 = 47;
const BASS_C: u8 = 48;
const BASS_D: u8 = 50;
const BASS_EB: u8 = 51;
const BASS_F_HIGH: u8 = 53;
const BASS_G_HIGH: u8 = 55;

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

fn swung_step_tick(sixteenth_step: u64) -> u64 {
    let base = sixteenth_step * 120;
    if sixteenth_step % 2 == 1 {
        base + SWING_OFFSET_TICKS
    } else {
        base
    }
}

fn push_rolled_chord(
    notes: &mut Vec<Note>,
    pitches: &[u8],
    start_tick: u64,
    duration_ticks: u64,
    velocity: u8,
) {
    for (index, &pitch) in pitches.iter().enumerate() {
        let roll_offset = index as u64 * 14;
        let note_velocity = velocity.saturating_add(if index == pitches.len() - 1 { 4 } else { 0 });
        notes.push(note(
            pitch,
            start_tick + roll_offset,
            duration_ticks.saturating_sub(roll_offset),
            note_velocity,
        ));
    }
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

fn push_vinyl_bed(notes: &mut Vec<Note>, bars: u64, base_velocity: u8) {
    for bar in 0..bars {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(VINYL_CRACKLE, base, 960, base_velocity));
        notes.push(note(
            VINYL_CRACKLE,
            base + TICKS_PER_BEAT * 2,
            960,
            base_velocity.saturating_sub(4),
        ));
    }
}

fn build_intro_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    push_vinyl_bed(&mut notes, 4, 62);
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 3 {
            notes.push(note(
                REVERSE_SWELL,
                base + TICKS_PER_BEAT * 2,
                TICKS_PER_BEAT * 2,
                76,
            ));
        }
    }
    notes
}

fn build_intro_late_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    push_vinyl_bed(&mut notes, 4, 60);
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(
            CROSS_STICK,
            base + TICKS_PER_BEAT + LAID_BACK_SNARE_TICKS,
            90,
            78,
        ));
        notes.push(note(
            CROSS_STICK,
            base + TICKS_PER_BEAT * 3 + LAID_BACK_SNARE_TICKS,
            90,
            82,
        ));
        for beat in 0..4_u64 {
            notes.push(note(
                SHAKER,
                base + beat * TICKS_PER_BEAT + 240,
                90,
                if beat % 2 == 0 { 54 } else { 46 },
            ));
        }
        if bar == 3 {
            notes.push(note(
                REVERSE_SWELL,
                base + TICKS_PER_BEAT * 2,
                TICKS_PER_BEAT * 2,
                84,
            ));
            notes.push(note(GHOST_BRUSH, base + swung_step_tick(13), 70, 62));
            notes.push(note(SNARE, base + swung_step_tick(15), 110, 74));
        }
    }
    notes
}

fn build_verse_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    push_vinyl_bed(&mut notes, 4, 58);
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(CRASH, base, 600, 72));
        }
        // Swung boom-bap pocket: felt kick, laid-back snare, and gentle ghost brushes.
        notes.push(note(KICK, base, 200, 118));
        notes.push(note(KICK, base + swung_step_tick(7), 160, 92));
        notes.push(note(KICK, base + swung_step_tick(10), 190, 112));
        if bar % 2 == 1 {
            notes.push(note(KICK, base + swung_step_tick(14), 150, 88));
        }

        notes.push(note(
            SNARE,
            base + TICKS_PER_BEAT + LAID_BACK_SNARE_TICKS,
            210,
            110,
        ));
        notes.push(note(
            FINGER_SNAP,
            base + TICKS_PER_BEAT + LAID_BACK_SNARE_TICKS + 4,
            120,
            74,
        ));
        notes.push(note(
            SNARE,
            base + TICKS_PER_BEAT * 3 + LAID_BACK_SNARE_TICKS,
            210,
            114,
        ));
        notes.push(note(
            FINGER_SNAP,
            base + TICKS_PER_BEAT * 3 + LAID_BACK_SNARE_TICKS + 4,
            120,
            78,
        ));

        notes.push(note(GHOST_BRUSH, base + swung_step_tick(6), 70, 56));
        notes.push(note(GHOST_BRUSH, base + swung_step_tick(15), 70, 64));

        for eighth in 0..8_u64 {
            let tick = base + swung_step_tick(eighth * 2);
            if eighth == 7 && bar % 2 == 0 {
                notes.push(note(OPEN_HAT, tick, 200, 82));
            } else {
                let velocity = if eighth % 2 == 0 { 76 } else { 56 };
                notes.push(note(CLOSED_HAT, tick, 70, velocity));
            }
        }
        notes.push(note(SHAKER, base + swung_step_tick(3), 70, 48));
        notes.push(note(SHAKER, base + swung_step_tick(11), 70, 54));

        if bar == 3 {
            notes.push(note(HIGH_TOM, base + swung_step_tick(13), 120, 82));
            notes.push(note(MID_TOM, base + swung_step_tick(14), 120, 88));
            notes.push(note(LOW_TOM, base + swung_step_tick(15), 140, 94));
        }
    }
    notes
}

fn build_interlude_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    push_vinyl_bed(&mut notes, 4, 62);
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(
            CROSS_STICK,
            base + TICKS_PER_BEAT * 2 + LAID_BACK_SNARE_TICKS,
            90,
            72,
        ));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT + 240, 80, 46));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 3 + 240, 80, 50));
    }
    notes
}

fn build_pickup_drums() -> Vec<Note> {
    // End every Bar 22 drum event strictly before beat 3.0 so the breath stays hushed,
    // then sneak in one crisp pickup snare right before Chorus B downbeat.
    let mut notes = Vec::new();
    push_vinyl_bed(&mut notes, 1, 58);
    notes.push(note(VINYL_CRACKLE, TICKS_PER_BAR, 900, 54));
    notes.push(note(KICK, 0, 200, 108));
    notes.push(note(
        CROSS_STICK,
        TICKS_PER_BEAT + LAID_BACK_SNARE_TICKS,
        90,
        84,
    ));
    notes.push(note(KICK, swung_step_tick(10), 180, 106));
    notes.push(note(
        SNARE,
        TICKS_PER_BEAT * 3 + LAID_BACK_SNARE_TICKS,
        190,
        104,
    ));
    let bar2 = TICKS_PER_BAR;
    notes.push(note(KICK, bar2, 180, 112));
    notes.push(note(
        SNARE,
        bar2 + TICKS_PER_BEAT + LAID_BACK_SNARE_TICKS,
        180,
        108,
    ));
    notes.push(note(GHOST_BRUSH, bar2 + swung_step_tick(6), 70, 66));
    notes.push(note(REVERSE_SWELL, bar2 + 320, 580, 84));
    // Crisp swung snare pickup leading into Bar 23 beat 1.
    notes.push(note(SNARE, bar2 + 1_860, 70, 92));
    notes
}

fn build_chorus_drums(with_ride_and_chops: bool) -> Vec<Note> {
    let mut notes = build_verse_drums();
    if with_ride_and_chops {
        for bar in 0..4_u64 {
            let base = bar * TICKS_PER_BAR;
            for beat in 0..4_u64 {
                notes.push(note(
                    RIDE,
                    base + beat * TICKS_PER_BEAT,
                    220,
                    if beat % 2 == 0 { 68 } else { 54 },
                ));
            }
            if bar % 2 == 0 {
                notes.push(note(JAZZ_CHORD, base + swung_step_tick(6), 340, 74));
            } else {
                notes.push(note(JAZZ_CHORD, base + swung_step_tick(10), 340, 70));
            }
        }
    }
    notes
}

fn build_outro_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    push_vinyl_bed(&mut notes, 6, 60);
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(
            CROSS_STICK,
            base + TICKS_PER_BEAT + LAID_BACK_SNARE_TICKS,
            90,
            68 - (bar as u8) * 6,
        ));
        notes.push(note(
            CROSS_STICK,
            base + TICKS_PER_BEAT * 3 + LAID_BACK_SNARE_TICKS,
            90,
            72 - (bar as u8) * 6,
        ));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 2 + 240, 80, 44));
    }
    notes
}

fn build_intro_bass() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_C, 0, TICKS_PER_BAR - 60, 84),
        note(BASS_F, bar, TICKS_PER_BAR - 60, 86),
        note(BASS_BB, bar * 2, TICKS_PER_BAR - 60, 84),
        note(BASS_EB, bar * 3, TICKS_PER_BEAT * 2 - 40, 86),
        note(
            BASS_G,
            bar * 3 + TICKS_PER_BEAT * 2,
            TICKS_PER_BEAT * 2 - 60,
            82,
        ),
    ]
}

fn build_verse_bass() -> Vec<Note> {
    // Neo-soul Cm9 -> Fm9 -> Bb13 -> Ebmaj9/G7b13 pocket with fifths and chromatic walkups.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Cm9)
        note(BASS_C, 0, 420, 114),
        note(BASS_C, swung_step_tick(7), 150, 88),
        note(BASS_G, swung_step_tick(10), 260, 108),
        note(BASS_BB, swung_step_tick(13), 150, 96),
        note(BASS_E, swung_step_tick(15), 140, 94),
        // Bar 2 (Fm9)
        note(BASS_F, bar, 420, 114),
        note(BASS_F, bar + swung_step_tick(7), 150, 88),
        note(BASS_C, bar + swung_step_tick(10), 260, 108),
        note(BASS_EB, bar + swung_step_tick(13), 150, 96),
        note(BASS_A, bar + swung_step_tick(15), 140, 94),
        // Bar 3 (Bb13)
        note(BASS_BB, bar * 2, 420, 114),
        note(BASS_BB, bar * 2 + swung_step_tick(7), 150, 88),
        note(BASS_F_HIGH, bar * 2 + swung_step_tick(10), 250, 102),
        note(BASS_D, bar * 2 + swung_step_tick(13), 150, 96),
        note(BASS_D, bar * 2 + swung_step_tick(15), 140, 92),
        // Bar 4 (Ebmaj9 -> G7b13 -> B1 walkup to C2)
        note(BASS_EB, bar * 3, 420, 116),
        note(BASS_D, bar * 3 + swung_step_tick(6), 240, 102),
        note(BASS_G, bar * 3 + swung_step_tick(10), 320, 112),
        note(BASS_B, bar * 3 + swung_step_tick(14), 190, 104),
    ]
}

fn build_interlude_bass() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_C, 0, TICKS_PER_BAR - 60, 80),
        note(BASS_F, bar, TICKS_PER_BAR - 60, 82),
        note(BASS_BB, bar * 2, TICKS_PER_BAR - 60, 80),
        note(BASS_EB, bar * 3, TICKS_PER_BEAT * 2 - 40, 82),
        note(
            BASS_G,
            bar * 3 + TICKS_PER_BEAT * 2,
            TICKS_PER_BEAT * 2 - 60,
            78,
        ),
    ]
}

fn build_pickup_bass() -> Vec<Note> {
    // End cleanly before Bar 22 beat 3.0 breath pause.
    let bar2 = TICKS_PER_BAR;
    vec![
        note(BASS_AB, 0, 420, 104),
        note(BASS_EB, swung_step_tick(7), 220, 94),
        note(BASS_AB, swung_step_tick(10), 300, 106),
        note(BASS_G, bar2, 420, 110),
        note(BASS_G, bar2 + 480, 400, 112),
    ]
}

fn build_chorus_bass() -> Vec<Note> {
    // Lush Abmaj9 -> G7b13 -> Cm9/Bbm9 -> Eb9/G7#9 groove.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Abmaj9)
        note(BASS_AB, 0, 420, 118),
        note(BASS_AB, swung_step_tick(7), 150, 92),
        note(BASS_EB, swung_step_tick(10), 260, 110),
        note(BASS_G_HIGH, swung_step_tick(13), 150, 98),
        note(BASS_AB, swung_step_tick(15), 140, 96),
        // Bar 2 (G7b13)
        note(BASS_G, bar, 420, 118),
        note(BASS_G, bar + swung_step_tick(7), 150, 92),
        note(BASS_D, bar + swung_step_tick(10), 260, 110),
        note(BASS_F_HIGH, bar + swung_step_tick(13), 150, 98),
        note(BASS_B, bar + swung_step_tick(15), 140, 98),
        // Bar 3 (Cm9 -> Bbm9)
        note(BASS_C, bar * 2, 420, 118),
        note(BASS_G, bar * 2 + swung_step_tick(6), 240, 104),
        note(BASS_BB, bar * 2 + swung_step_tick(10), 300, 114),
        note(BASS_F_HIGH, bar * 2 + swung_step_tick(14), 190, 102),
        // Bar 4 (Eb9 -> G7#9 -> turnaround)
        note(BASS_EB, bar * 3, 420, 118),
        note(BASS_BB, bar * 3 + swung_step_tick(6), 240, 102),
        note(BASS_G, bar * 3 + swung_step_tick(10), 320, 114),
        note(BASS_G_HIGH, bar * 3 + swung_step_tick(14), 190, 106),
    ]
}

fn build_outro_bass() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(BASS_C, 0, TICKS_PER_BAR - 60, 82),
        note(BASS_F, bar, TICKS_PER_BAR - 60, 78),
        note(BASS_BB, bar * 2, TICKS_PER_BAR - 60, 76),
        note(BASS_EB, bar * 3, TICKS_PER_BAR - 60, 74),
        note(BASS_C, bar * 4, TICKS_PER_BAR * 2, 68),
    ]
}

fn build_rhodes_pattern(chords: &[&[u8]; 4], velocity: u8) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar_index, chord) in chords.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        push_rolled_chord(&mut notes, chord, base, TICKS_PER_BEAT * 2 + 160, velocity);
        push_rolled_chord(
            &mut notes,
            chord,
            base + swung_step_tick(10),
            TICKS_PER_BEAT + 180,
            velocity.saturating_sub(10),
        );
    }
    notes
}

fn build_pickup_rhodes() -> Vec<Note> {
    let mut notes = Vec::new();
    push_rolled_chord(&mut notes, &[56, 60, 63, 67, 70], 0, 1_760, 78);
    push_rolled_chord(&mut notes, &[55, 59, 63, 65, 70], TICKS_PER_BAR, 880, 82);
    notes
}

fn build_outro_rhodes() -> Vec<Note> {
    let mut notes = Vec::new();
    let bar = TICKS_PER_BAR;
    push_rolled_chord(&mut notes, &[60, 63, 67, 70, 74], 0, 1_840, 72);
    push_rolled_chord(&mut notes, &[53, 56, 60, 63, 67], bar, 1_840, 68);
    push_rolled_chord(&mut notes, &[58, 62, 65, 68, 72], bar * 2, 1_840, 64);
    push_rolled_chord(&mut notes, &[55, 58, 62, 65, 70], bar * 3, 1_840, 62);
    push_rolled_chord(&mut notes, &[60, 63, 67, 70, 74], bar * 4, 3_600, 58);
    notes
}

fn build_nylon_guitar_pattern(chords: &[&[u8]; 4], velocity: u8) -> Vec<Note> {
    let order = [0_usize, 2, 1, 3, 2, 0, 3, 1];
    let mut notes = Vec::new();
    for (bar_index, chord) in chords.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &chord_index) in order.iter().enumerate() {
            let tick = base + swung_step_tick(step as u64 * 2);
            let accent = if step % 4 == 0 { 10 } else { 0 };
            notes.push(note(
                chord[chord_index],
                tick,
                210,
                velocity.saturating_add(accent),
            ));
        }
    }
    notes
}

fn build_jazz_horn_verse() -> Vec<Note> {
    // Intimate late-night C-minor Dorian/blues horn theme leaving warm pocket space.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Cm9)
        note(67, 240, 440, 96),
        note(70, 720, 220, 102),
        note(72, 960, 640, 108),
        note(70, 1_620, 240, 96),
        // Bar 2 (Fm9)
        note(68, bar + 120, 460, 98),
        note(67, bar + 600, 320, 94),
        note(65, bar + 960, 680, 104),
        // Bar 3 (Bb13)
        note(62, bar * 2 + 240, 420, 94),
        note(65, bar * 2 + 720, 220, 98),
        note(67, bar * 2 + 960, 440, 106),
        note(70, bar * 2 + 1_440, 400, 108),
        // Bar 4 (Ebmaj9 -> G7b13 sigh)
        note(67, bar * 3, 660, 104),
        note(63, bar * 3 + 720, 220, 96),
        note(62, bar * 3 + 960, 720, 100),
    ]
}

fn build_jazz_horn_chorus() -> Vec<Note> {
    // Golden-hour soaring Chorus B hook over Abmaj9 -> G7b13 -> Cm9/Bbm9 -> Eb9/G7#9.
    let bar = TICKS_PER_BAR;
    vec![
        // Bar 1 (Abmaj9)
        note(72, 0, 680, 114),
        note(75, 720, 220, 118),
        note(74, 960, 440, 112),
        note(70, 1_440, 400, 106),
        // Bar 2 (G7b13)
        note(71, bar, 660, 114),
        note(74, bar + 720, 220, 116),
        note(75, bar + 960, 420, 120),
        note(72, bar + 1_440, 380, 108),
        // Bar 3 (Cm9 -> Bbm9)
        note(75, bar * 2, 460, 116),
        note(74, bar * 2 + 480, 440, 110),
        note(73, bar * 2 + 960, 440, 114),
        note(70, bar * 2 + 1_440, 400, 106),
        // Bar 4 (Eb9 -> G7#9 resolve)
        note(72, bar * 3, 460, 112),
        note(70, bar * 3 + 480, 440, 108),
        note(67, bar * 3 + 960, 460, 106),
        note(70, bar * 3 + 1_440, 400, 110),
    ]
}

fn build_pad_pattern(chords: &[&[u8]], velocity: u8) -> Vec<Note> {
    let mut notes = Vec::new();
    for (bar_index, chord) in chords.iter().enumerate() {
        let start = bar_index as u64 * TICKS_PER_BAR;
        let duration = TICKS_PER_BAR - 60;
        for &pitch in *chord {
            notes.push(note(pitch, start, duration, velocity));
        }
    }
    notes
}

fn build_breath_flute_duet() -> Vec<Note> {
    let bar = TICKS_PER_BAR;
    vec![
        note(75, 480, 660, 88),
        note(74, 1_200, 360, 84),
        note(72, bar + 240, 680, 86),
        note(70, bar + 960, 460, 82),
        note(74, bar * 2 + 480, 660, 88),
        note(72, bar * 2 + 1_200, 400, 84),
        note(70, bar * 3 + 240, 660, 86),
        note(67, bar * 3 + 960, 640, 82),
    ]
}

fn build_vibraphone_raindrops(velocity: u8) -> Vec<Note> {
    let bars: [&[u8]; 4] = [
        &[74, 79, 82, 86],
        &[72, 77, 80, 84],
        &[70, 74, 79, 82],
        &[70, 75, 79, 82],
    ];
    let mut notes = Vec::new();
    for (bar_index, pitches) in bars.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &pitch) in pitches.iter().enumerate() {
            notes.push(note(
                pitch,
                base + swung_step_tick(step as u64 * 4 + 2),
                320,
                velocity.saturating_add(if step == 0 { 8 } else { 0 }),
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

fn add_bass_kick_ducking(
    events: &mut Vec<ControllerEvent>,
    start_bar_one_based: u64,
    bars: u64,
    low_value: u8,
    high_value: u8,
) {
    for bar_offset in 0..bars {
        let base = bar_tick(start_bar_one_based + bar_offset);
        ramp_controller(events, 11, base, base + 100, low_value, high_value, 2);
        let pickup_tick = base + swung_step_tick(10);
        ramp_controller(
            events,
            11,
            pickup_tick,
            pickup_tick + 90,
            low_value + 8,
            high_value,
            2,
        );
    }
}

/// Mute gain and sends cleanly over Bar 22 beat 3.0..beat 4.95 using absolute channel gain
/// values so no track gets overridden to unity on restoration.
fn apply_breath_pause_mute(
    project: &mut Project,
    track_index: usize,
    hold_gain: f32,
    restore_gain: f32,
    restore_sends: [f32; 2],
) {
    let cut_tick = bar_tick(22) + TICKS_PER_BEAT * 2;
    let drop_tick = bar_tick(23);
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

fn build_lofi_project() -> Result<Project, Box<dyn Error>> {
    let mut project = Project::new("Midnight Rain on Cassette");
    project.tempo_bpm = TEMPO_BPM;
    project.beats_per_bar = 4;
    project.beat_unit = 4;
    project.ticks_per_quarter = TICKS_PER_BEAT as u16;
    project.sample_rate = SAMPLE_RATE;
    project.master_gain = 0.44;
    project.send_buses = [
        SendBus {
            gain: 0.17,
            effect: Some(InsertEffect::Reverb(Reverb {
                room_size: 0.62,
                damping: 0.56,
                mix: 1.0,
            })),
        },
        SendBus {
            gain: 0.13,
            effect: Some(InsertEffect::Delay(Delay {
                time_seconds: 0.366,
                beats_per_cycle: Some(0.5),
                maximum_time_seconds: Some(0.75),
                feedback: 0.28,
                mix: 1.0,
                mode: DelayMode::PingPong,
                tail_seconds: 3.0,
                ..Delay::default()
            })),
        },
    ];

    // Instruments
    let mut drums_instrument = Instrument::drum_kit("Chillhop Tape Drums", "lofi-chillhop");
    drums_instrument.gain = 0.96;
    drums_instrument.send_gains = [0.06, 0.0];
    drums_instrument.inserts = vec![
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 3.0,
            mid_gain_db: -0.5,
            high_gain_db: 2.0,
            mix: 1.0,
        }),
        InsertEffect::Compressor(Compressor {
            threshold_db: -18.0,
            ratio: 3.8,
            attack_seconds: 0.006,
            release_seconds: 0.095,
            makeup_gain_db: 4.5,
            mix: 0.85,
        }),
    ];

    let mut bass_instrument = Instrument::synth("Mellow Fretless Bass", "mellow-fretless-bass");
    bass_instrument.gain = 0.42;
    bass_instrument.pan = 0.0;
    bass_instrument.pitch_bend_range_semitones = 2.0;
    bass_instrument.send_gains = [0.0, 0.0];
    bass_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.4,
            attack_seconds: 0.008,
            release_seconds: 0.09,
            makeup_gain_db: 1.5,
            mix: 0.82,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 2.0,
            mid_gain_db: -3.0,
            high_gain_db: -3.5,
            mix: 1.0,
        }),
    ];

    let mut rhodes_instrument = Instrument::synth("Tape Warble Rhodes", "tape-warble-ep");
    rhodes_instrument.gain = 0.34;
    rhodes_instrument.pan = -0.14;
    rhodes_instrument.send_gains = [0.16, 0.06];
    rhodes_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -8.5,
        mid_gain_db: 1.0,
        high_gain_db: 1.0,
        mix: 1.0,
    })];

    let mut horn_instrument = Instrument::synth("Muted Jazz Horn", "muted-jazz-horn");
    horn_instrument.gain = 0.39;
    horn_instrument.pan = 0.08;
    horn_instrument.pitch_bend_range_semitones = 2.0;
    horn_instrument.send_gains = [0.18, 0.08];
    horn_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -15.0,
            ratio: 2.5,
            attack_seconds: 0.012,
            release_seconds: 0.12,
            makeup_gain_db: 1.5,
            mix: 0.72,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -8.0,
            mid_gain_db: 2.5,
            high_gain_db: 0.0,
            mix: 1.0,
        }),
    ];

    let mut guitar_instrument = Instrument::synth("Rainy Nylon Guitar", "rainy-nylon-guitar");
    guitar_instrument.gain = 0.88;
    guitar_instrument.pan = 0.24;
    guitar_instrument.send_gains = [0.18, 0.08];
    guitar_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -9.0,
        mid_gain_db: 1.5,
        high_gain_db: 2.0,
        mix: 1.0,
    })];

    let mut pad_instrument = Instrument::synth("Vinyl Haze Pad", "vinyl-haze-pad");
    pad_instrument.gain = 0.38;
    pad_instrument.pan = 0.0;
    pad_instrument.send_gains = [0.22, 0.06];
    pad_instrument.inserts = vec![
        InsertEffect::Chorus(Chorus {
            rate_hz: 0.48,
            depth_seconds: 0.004,
            delay_seconds: 0.018,
            feedback: 0.12,
            mix: 0.26,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -10.0,
            mid_gain_db: -2.0,
            high_gain_db: 0.5,
            mix: 1.0,
        }),
    ];

    let mut flute_instrument = Instrument::synth("Breath Flute", "ether-whistle");
    flute_instrument.gain = 0.56;
    flute_instrument.pan = -0.22;
    flute_instrument.send_gains = [0.20, 0.10];
    flute_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -10.0,
        mid_gain_db: 1.5,
        high_gain_db: 1.5,
        mix: 1.0,
    })];

    let mut vibes_instrument = Instrument::synth("Music Box Vibraphone", "clockwork-celesta");
    vibes_instrument.gain = 0.48;
    vibes_instrument.pan = -0.26;
    vibes_instrument.send_gains = [0.20, 0.10];
    vibes_instrument.inserts = vec![
        InsertEffect::Bitcrush(Bitcrush {
            bits: 12,
            downsample: 2,
            mix: 0.14,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -12.0,
            mid_gain_db: 0.5,
            high_gain_db: 2.0,
            mix: 1.0,
        }),
    ];

    let mut swell_instrument = Instrument::synth("Cassette Swell", "eclipse-sweep");
    swell_instrument.gain = 0.42;
    swell_instrument.pan = 0.0;
    swell_instrument.send_gains = [0.20, 0.10];

    let instrument_indices = [
        project.add_instrument(drums_instrument)?,
        project.add_instrument(bass_instrument)?,
        project.add_instrument(rhodes_instrument)?,
        project.add_instrument(horn_instrument)?,
        project.add_instrument(guitar_instrument)?,
        project.add_instrument(pad_instrument)?,
        project.add_instrument(flute_instrument)?,
        project.add_instrument(vibes_instrument)?,
        project.add_instrument(swell_instrument)?,
    ];

    let track_names = [
        "Chillhop Tape Drums",
        "Mellow Fretless Bass",
        "Tape Warble Rhodes",
        "Muted Jazz Horn",
        "Rainy Nylon Guitar",
        "Vinyl Haze Pad",
        "Breath Flute",
        "Music Box Vibraphone",
        "Cassette Swell",
    ];
    for (index, name) in track_names.iter().enumerate() {
        project.add_track(Track {
            name: (*name).to_owned(),
            instrument: instrument_indices[index],
            ..Track::default()
        })?;
    }

    // Named reusable patterns
    let intro_drums = add_pattern(&mut project, "Vinyl Intro 4B", 4, build_intro_drums())?;
    let intro_late_drums = add_pattern(
        &mut project,
        "Intro Cross-Stick",
        4,
        build_intro_late_drums(),
    )?;
    let verse_drums = add_pattern(&mut project, "Boom-Bap Verse 4B", 4, build_verse_drums())?;
    let interlude_drums = add_pattern(
        &mut project,
        "Interlude Drums 4B",
        4,
        build_interlude_drums(),
    )?;
    let pickup_drums = add_pattern(&mut project, "Tape Pickup 2B", 2, build_pickup_drums())?;
    let chorus_a_drums = add_pattern(
        &mut project,
        "Chorus A Drums 4B",
        4,
        build_chorus_drums(false),
    )?;
    let chorus_b_drums = add_pattern(
        &mut project,
        "Chorus B Drums 4B",
        4,
        build_chorus_drums(true),
    )?;
    let outro_drums = add_pattern(&mut project, "Cassette Outro 6B", 6, build_outro_drums())?;

    let bass_intro = add_pattern(&mut project, "Fretless Intro 4B", 4, build_intro_bass())?;
    let bass_verse = add_pattern(&mut project, "Fretless Verse 4B", 4, build_verse_bass())?;
    let bass_interlude = add_pattern(
        &mut project,
        "Fretless Interlude",
        4,
        build_interlude_bass(),
    )?;
    let bass_pickup = add_pattern(&mut project, "Fretless Pickup 2B", 2, build_pickup_bass())?;
    let bass_chorus = add_pattern(&mut project, "Fretless Chorus 4B", 4, build_chorus_bass())?;
    let bass_outro = add_pattern(&mut project, "Fretless Outro 6B", 6, build_outro_bass())?;

    let main_chords: [&[u8]; 4] = [
        &[60, 63, 67, 70, 74],
        &[53, 56, 60, 63, 67],
        &[58, 62, 65, 68, 72],
        &[55, 58, 62, 65, 70],
    ];
    let chorus_chords: [&[u8]; 4] = [
        &[56, 60, 63, 67, 70],
        &[55, 59, 63, 65, 70],
        &[60, 63, 67, 70, 74],
        &[55, 58, 63, 67, 70],
    ];
    let rhodes_soft = add_pattern(
        &mut project,
        "Rhodes Soft 4B",
        4,
        build_rhodes_pattern(&main_chords, 68),
    )?;
    let rhodes_verse = add_pattern(
        &mut project,
        "Rhodes Verse 4B",
        4,
        build_rhodes_pattern(&main_chords, 80),
    )?;
    let rhodes_pickup = add_pattern(&mut project, "Rhodes Pickup 2B", 2, build_pickup_rhodes())?;
    let rhodes_chorus = add_pattern(
        &mut project,
        "Rhodes Chorus 4B",
        4,
        build_rhodes_pattern(&chorus_chords, 84),
    )?;
    let rhodes_outro = add_pattern(&mut project, "Rhodes Outro 6B", 6, build_outro_rhodes())?;

    let guitar_main_chords: [&[u8]; 4] = [
        &[55, 60, 63, 67],
        &[53, 56, 60, 65],
        &[53, 58, 62, 65],
        &[55, 58, 62, 67],
    ];
    let guitar_chorus_chords: [&[u8]; 4] = [
        &[56, 60, 63, 67],
        &[55, 59, 63, 65],
        &[55, 60, 63, 67],
        &[55, 58, 62, 67],
    ];
    let guitar_intro = add_pattern(
        &mut project,
        "Nylon Intro 4B",
        4,
        build_nylon_guitar_pattern(&guitar_main_chords, 68),
    )?;
    let guitar_interlude = add_pattern(
        &mut project,
        "Nylon Interlude 4B",
        4,
        build_nylon_guitar_pattern(&guitar_main_chords, 74),
    )?;
    let guitar_chorus = add_pattern(
        &mut project,
        "Nylon Chorus 4B",
        4,
        build_nylon_guitar_pattern(&guitar_chorus_chords, 78),
    )?;
    let guitar_outro = add_pattern(
        &mut project,
        "Nylon Outro 2B",
        2,
        vec![
            note(60, 0, 1_800, 68),
            note(63, 60, 1_740, 66),
            note(67, 120, 1_680, 68),
            note(70, 180, 1_620, 70),
            note(74, 240, 3_200, 72),
        ],
    )?;

    let horn_verse = add_pattern(
        &mut project,
        "Jazz Horn Verse 4B",
        4,
        build_jazz_horn_verse(),
    )?;
    let horn_chorus = add_pattern(
        &mut project,
        "Jazz Horn Chorus",
        4,
        build_jazz_horn_chorus(),
    )?;

    let pad_main = add_pattern(
        &mut project,
        "Vinyl Pad Main 4B",
        4,
        build_pad_pattern(&main_chords, 70),
    )?;
    let pad_chorus = add_pattern(
        &mut project,
        "Vinyl Pad Chorus",
        4,
        build_pad_pattern(&chorus_chords, 76),
    )?;
    let pad_pickup = add_pattern(
        &mut project,
        "Vinyl Pad Pickup",
        2,
        vec![
            note(56, 0, 1_820, 68),
            note(60, 0, 1_820, 68),
            note(63, 0, 1_820, 68),
            note(67, 0, 1_820, 68),
            note(55, TICKS_PER_BAR, 880, 72),
            note(59, TICKS_PER_BAR, 880, 72),
            note(63, TICKS_PER_BAR, 880, 72),
            note(65, TICKS_PER_BAR, 880, 72),
        ],
    )?;
    let pad_outro = add_pattern(
        &mut project,
        "Vinyl Pad Outro",
        4,
        [60_u8, 63, 67, 70, 74]
            .iter()
            .map(|&pitch| note(pitch, 0, TICKS_PER_BAR * 3, 60))
            .collect(),
    )?;

    let flute_duet = add_pattern(
        &mut project,
        "Breath Flute Duet",
        4,
        build_breath_flute_duet(),
    )?;
    let vibes_soft = add_pattern(
        &mut project,
        "Vibraphone Soft",
        4,
        build_vibraphone_raindrops(62),
    )?;
    let vibes_bright = add_pattern(
        &mut project,
        "Vibraphone Bright",
        4,
        build_vibraphone_raindrops(76),
    )?;

    // Arrangement: 36 bars total.
    // Track 0: Chillhop Tape Drums
    add_part(&mut project, 0, intro_drums, 1, 4)?;
    add_part(&mut project, 0, intro_late_drums, 5, 4)?;
    add_part(&mut project, 0, verse_drums, 9, 4)?;
    add_part(&mut project, 0, verse_drums, 13, 4)?;
    add_part(&mut project, 0, interlude_drums, 17, 4)?;
    add_part(&mut project, 0, pickup_drums, 21, 2)?;
    add_part(&mut project, 0, chorus_a_drums, 23, 4)?;
    add_part(&mut project, 0, chorus_b_drums, 27, 4)?;
    add_part(&mut project, 0, outro_drums, 31, 6)?;
    project.tracks[0].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(22) + TICKS_PER_BEAT * 2 - 20,
            parameter: MixerParameter::Gain,
            value: 0.96,
        },
        MixerAutomationEvent {
            tick: bar_tick(22) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(22) + 1_820,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(22) + 1_840,
            parameter: MixerParameter::Gain,
            value: 0.96,
        },
    ]);

    // Track 1: Mellow Fretless Bass
    add_part(&mut project, 1, bass_intro, 5, 4)?;
    add_part(&mut project, 1, bass_verse, 9, 4)?;
    add_part(&mut project, 1, bass_verse, 13, 4)?;
    add_part(&mut project, 1, bass_interlude, 17, 4)?;
    add_part(&mut project, 1, bass_pickup, 21, 2)?;
    add_part(&mut project, 1, bass_chorus, 23, 4)?;
    add_part(&mut project, 1, bass_chorus, 27, 4)?;
    add_part(&mut project, 1, bass_outro, 31, 6)?;
    project.tracks[1].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(12) + swung_step_tick(14),
            value: -1_024,
        },
        PitchBend {
            tick: bar_tick(12) + swung_step_tick(15) + 120,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(26) + swung_step_tick(14),
            value: -1_536,
        },
        PitchBend {
            tick: bar_tick(26) + swung_step_tick(15) + 120,
            value: 0,
        },
    ]);
    add_bass_kick_ducking(&mut project.tracks[1].controllers, 9, 8, 74, 125);
    add_bass_kick_ducking(&mut project.tracks[1].controllers, 23, 8, 72, 125);
    apply_breath_pause_mute(&mut project, 1, 0.42, 0.42, [0.0, 0.0]);

    // Track 2: Tape Warble Rhodes
    add_part(&mut project, 2, rhodes_soft, 1, 4)?;
    add_part(&mut project, 2, rhodes_soft, 5, 4)?;
    add_part(&mut project, 2, rhodes_verse, 9, 4)?;
    add_part(&mut project, 2, rhodes_verse, 13, 4)?;
    add_part(&mut project, 2, rhodes_pickup, 21, 2)?;
    add_part(&mut project, 2, rhodes_chorus, 23, 4)?;
    add_part(&mut project, 2, rhodes_chorus, 27, 4)?;
    add_part(&mut project, 2, rhodes_outro, 31, 6)?;
    apply_breath_pause_mute(&mut project, 2, 0.34, 0.34, [0.16, 0.06]);

    // Track 3: Muted Jazz Horn
    add_part(&mut project, 3, horn_verse, 11, 4)?;
    add_part(&mut project, 3, horn_chorus, 23, 4)?;
    add_part(&mut project, 3, horn_chorus, 27, 4)?;
    ramp_controller(
        &mut project.tracks[3].controllers,
        1,
        bar_tick(11),
        bar_tick(15),
        40,
        104,
        8,
    );
    ramp_controller(
        &mut project.tracks[3].controllers,
        1,
        bar_tick(23),
        bar_tick(31),
        68,
        122,
        8,
    );
    ramp_controller(
        &mut project.tracks[3].controllers,
        11,
        bar_tick(11),
        bar_tick(15),
        96,
        120,
        8,
    );
    ramp_controller(
        &mut project.tracks[3].controllers,
        11,
        bar_tick(23),
        bar_tick(31),
        108,
        126,
        8,
    );
    project.tracks[3].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(11) + 940,
            value: -1_024,
        },
        PitchBend {
            tick: bar_tick(11) + 1_020,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(23) + 700,
            value: 1_024,
        },
        PitchBend {
            tick: bar_tick(23) + 760,
            value: 0,
        },
    ]);

    // Track 4: Rainy Nylon Guitar
    add_part(&mut project, 4, guitar_intro, 1, 4)?;
    add_part(&mut project, 4, guitar_intro, 5, 4)?;
    add_part(&mut project, 4, guitar_interlude, 17, 4)?;
    add_part(&mut project, 4, guitar_chorus, 23, 4)?;
    add_part(&mut project, 4, guitar_chorus, 27, 4)?;
    add_part(&mut project, 4, guitar_outro, 35, 2)?;

    // Track 5: Vinyl Haze Pad (absolute gain automation stays within 0.0..=0.42)
    add_part(&mut project, 5, pad_main, 5, 4)?;
    add_part(&mut project, 5, pad_main, 13, 4)?;
    add_part(&mut project, 5, pad_main, 17, 4)?;
    add_part(&mut project, 5, pad_pickup, 21, 2)?;
    add_part(&mut project, 5, pad_chorus, 23, 4)?;
    add_part(&mut project, 5, pad_chorus, 27, 4)?;
    add_part(&mut project, 5, pad_outro, 33, 4)?;
    project.tracks[5].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(5),
            parameter: MixerParameter::Gain,
            value: 0.30,
        },
        MixerAutomationEvent {
            tick: bar_tick(9),
            parameter: MixerParameter::Gain,
            value: 0.38,
        },
        MixerAutomationEvent {
            tick: bar_tick(17),
            parameter: MixerParameter::Gain,
            value: 0.34,
        },
        MixerAutomationEvent {
            tick: bar_tick(27),
            parameter: MixerParameter::Gain,
            value: 0.42,
        },
        MixerAutomationEvent {
            tick: bar_tick(33),
            parameter: MixerParameter::Gain,
            value: 0.30,
        },
        MixerAutomationEvent {
            tick: bar_tick(37),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
    ]);
    apply_breath_pause_mute(&mut project, 5, 0.34, 0.42, [0.22, 0.06]);

    // Track 6: Breath Flute
    add_part(&mut project, 6, flute_duet, 13, 4)?;
    add_part(&mut project, 6, flute_duet, 17, 4)?;
    add_part(&mut project, 6, flute_duet, 27, 4)?;

    // Track 7: Music Box Vibraphone
    add_part(&mut project, 7, vibes_soft, 5, 4)?;
    add_part(&mut project, 7, vibes_soft, 17, 4)?;
    add_part(&mut project, 7, vibes_bright, 27, 4)?;

    // Track 8: Cassette Swell (soft reverse-like wash into Verse A and Chorus B)
    project.tracks[8].notes.extend([
        note(60, bar_tick(7), TICKS_PER_BAR * 2 - 60, 88),
        note(
            62,
            bar_tick(21),
            TICKS_PER_BAR + TICKS_PER_BEAT * 2 - 60,
            96,
        ),
    ]);
    project.tracks[8].mixer_automation.extend([
        MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(7) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(7),
            parameter: MixerParameter::Gain,
            value: 0.42,
        },
        MixerAutomationEvent {
            tick: bar_tick(9) - 20,
            parameter: MixerParameter::Gain,
            value: 0.42,
        },
        MixerAutomationEvent {
            tick: bar_tick(9),
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(21) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(21),
            parameter: MixerParameter::Gain,
            value: 0.42,
        },
        MixerAutomationEvent {
            tick: bar_tick(22) + TICKS_PER_BEAT * 2 - 20,
            parameter: MixerParameter::Gain,
            value: 0.42,
        },
        MixerAutomationEvent {
            tick: bar_tick(22) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::Gain,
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
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/lofi"));
    let stems_directory = output_directory.join("stems");
    fs::create_dir_all(&stems_directory)?;

    let project = build_lofi_project()?;
    let project_path = output_directory.join("midnight-rain-on-cassette.evil");
    project.save(&project_path)?;
    if write_example {
        let example_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/songs/midnight-rain-on-cassette.evil");
        if let Some(parent) = example_path.parent() {
            fs::create_dir_all(parent)?;
        }
        project.save(&example_path)?;
        println!("wrote {}", example_path.display());
    }

    let midi_path = output_directory.join("midnight-rain-on-cassette.mid");
    let midi_report =
        evil_exports::export_native_project_to_path(&project, &output_directory, &midi_path)?;

    let rendered = evil_render::render_project(&project, &output_directory)?;
    let wav_path = output_directory.join("midnight-rain-on-cassette.wav");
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
        "vinyl_guitar_intro": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 1, 9, 0.0, 0.0),
        "boombap_verse_a": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 9, 17, 0.0, 0.0),
        "rainy_interlude": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 17, 21, 0.0, 0.0),
        "tape_pickup": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 21, 22, 0.0, 2.0),
        "breath_pause": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 22, 22, 2.25, 2.85),
        "golden_hour_chorus_b": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 23, 31, 0.0, 0.0),
        "cassette_outro": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 31, SONG_BARS + 1, 0.0, 0.0),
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
