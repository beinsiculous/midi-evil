//! Deterministic 140 BPM F-minor dubstep composition built purely with native
//! `evil-*` crates, presets, channel inserts, send buses, and automation.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use evil_performance::{
    ControllerEvent, EffectParameter, MixerAutomationEvent, MixerParameter, PitchBend,
};
use evil_project::{Instrument, Note, Part, Pattern, Project, Track};
use evil_synth::{
    Bitcrush, Chorus, Compressor, Delay, DelayMode, Equalizer, InsertEffect, Reverb, SendBus,
    Waveshaper,
};

const TICKS_PER_BEAT: u64 = 480;
const TICKS_PER_BAR: u64 = TICKS_PER_BEAT * 4;
const TEMPO_BPM: f32 = 140.0;
const SAMPLE_RATE: u32 = 48_000;
const SONG_BARS: u64 = 36;

// Drum pad pitches with base note 36 (C2).
const KICK: u8 = 36;
const SNARE: u8 = 37;
const CLOSED_HAT: u8 = 38;
const OPEN_HAT: u8 = 39;
const LOW_TOM: u8 = 40;
const MID_TOM: u8 = 41;
const HIGH_TOM: u8 = 42;
const BUILD_SNARE: u8 = 43;
const RIM: u8 = 44;
const RIDE: u8 = 45;
const SHAKER: u8 = 46;
const CLAP: u8 = 47;
const SUB_IMPACT: u8 = 48;
const LASER_DOWNER: u8 = 49;
const REVERSE_SUCTION: u8 = 50;
const DROP_CRASH: u8 = 51;

// Bass presets detune one octave down internally, so MIDI 41 (F2) sounds F1 (43.65 Hz).
const BASS_E: u8 = 40;
const BASS_F: u8 = 41;
const BASS_G: u8 = 43;
const BASS_AB: u8 = 44;
const BASS_BB: u8 = 46;
const BASS_C: u8 = 48;
const BASS_DB: u8 = 49;
const BASS_F_HIGH: u8 = 53;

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
        notes.push(note(RIM, base + TICKS_PER_BEAT * 2, 120, 78));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT, 90, 52));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 3, 90, 58));
        if bar == 0 {
            notes.push(note(SUB_IMPACT, base, 600, 96));
        }
        if bar == 2 {
            notes.push(note(SHAKER, base + TICKS_PER_BEAT * 3 + 240, 80, 48));
        }
        if bar == 3 {
            notes.push(note(REVERSE_SUCTION, base + TICKS_PER_BEAT * 3, 480, 86));
        }
    }
    notes
}

fn build_buildup_drums(bars: u64) -> Vec<Note> {
    let mut notes = Vec::new();
    let total_ticks = bars * TICKS_PER_BAR;
    let silence_cutoff = if bars == 4 {
        total_ticks - TICKS_PER_BEAT * 2
    } else {
        total_ticks - TICKS_PER_BEAT
    };
    let mut cursor = 0_u64;
    while cursor < silence_cutoff {
        let progress = cursor as f32 / silence_cutoff as f32;
        let step_ticks = if bars == 4 {
            if progress < 0.25 {
                480
            } else if progress < 0.55 {
                240
            } else if progress < 0.82 {
                120
            } else {
                60
            }
        } else if progress < 0.48 {
            240
        } else if progress < 0.78 {
            120
        } else {
            60
        };
        let velocity = (58.0 + 66.0 * progress).round().clamp(1.0, 127.0) as u8;
        notes.push(note(BUILD_SNARE, cursor, step_ticks.min(90), velocity));
        if cursor.is_multiple_of(TICKS_PER_BEAT) && progress < 0.75 {
            notes.push(note(
                KICK,
                cursor,
                160,
                (82.0 + 28.0 * progress).round() as u8,
            ));
        }
        cursor += step_ticks;
    }
    notes.push(note(
        REVERSE_SUCTION,
        total_ticks - TICKS_PER_BEAT,
        TICKS_PER_BEAT,
        104,
    ));
    notes
}

fn build_drop_a_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        if bar == 0 {
            notes.push(note(DROP_CRASH, base, 600, 96));
            notes.push(note(SUB_IMPACT, base, 600, 108));
        }
        // Core half-time anchor: kick on beat 1, wide stereo snare on beat 3.
        notes.push(note(KICK, base, 180, 124));
        notes.push(note(SNARE, base + TICKS_PER_BEAT * 2, 240, 122));

        // Syncopated pickup kicks for bounce without crowding the snare backbeat.
        if bar % 2 == 0 {
            notes.push(note(KICK, base + TICKS_PER_BEAT * 3 + 240, 160, 108));
        } else {
            notes.push(note(KICK, base + TICKS_PER_BEAT + 360, 140, 96));
            notes.push(note(KICK, base + TICKS_PER_BEAT * 3 + 120, 150, 102));
        }

        // Crisp eighth-note hat pocket with open-hat accents on off-beats.
        for eighth in 0..8_u64 {
            let tick = base + eighth * 240;
            if eighth == 6 {
                notes.push(note(OPEN_HAT, tick, 220, 88));
            } else {
                let velocity = if eighth % 2 == 0 { 78 } else { 62 };
                notes.push(note(CLOSED_HAT, tick, 80, velocity));
            }
        }

        if bar == 1 {
            notes.push(note(LASER_DOWNER, base + TICKS_PER_BEAT * 3, 220, 84));
        }
        if bar == 2 {
            notes.push(note(REVERSE_SUCTION, base + TICKS_PER_BEAT, 480, 82));
        }
        if bar == 3 {
            notes.push(note(HIGH_TOM, base + TICKS_PER_BEAT * 3, 120, 98));
            notes.push(note(MID_TOM, base + TICKS_PER_BEAT * 3 + 160, 120, 104));
            notes.push(note(LOW_TOM, base + TICKS_PER_BEAT * 3 + 320, 160, 112));
            notes.push(note(REVERSE_SUCTION, base + TICKS_PER_BEAT * 3, 480, 88));
        }
    }
    notes
}

fn build_drop_b_drums() -> Vec<Note> {
    let mut notes = build_drop_a_drums();
    for bar in 0..4_u64 {
        let base = bar * TICKS_PER_BAR;
        // Layer whip clap on every beat-3 snare and add driving dark ride quarters.
        notes.push(note(CLAP, base + TICKS_PER_BEAT * 2, 180, 98));
        for beat in 0..4_u64 {
            notes.push(note(
                RIDE,
                base + beat * TICKS_PER_BEAT,
                220,
                if beat % 2 == 0 { 76 } else { 60 },
            ));
        }
        if bar == 2 {
            notes.push(note(KICK, base + TICKS_PER_BEAT + 240, 150, 110));
            notes.push(note(SHAKER, base + TICKS_PER_BEAT * 2 + 240, 80, 74));
        }
        if bar == 3 {
            notes.push(note(LASER_DOWNER, base + TICKS_PER_BEAT * 2 + 240, 200, 96));
            notes.push(note(BUILD_SNARE, base + TICKS_PER_BEAT * 3 + 120, 60, 92));
            notes.push(note(BUILD_SNARE, base + TICKS_PER_BEAT * 3 + 240, 60, 102));
            notes.push(note(BUILD_SNARE, base + TICKS_PER_BEAT * 3 + 360, 60, 114));
        }
    }
    notes
}

fn build_breakdown_drums() -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..2_u64 {
        let base = bar * TICKS_PER_BAR;
        notes.push(note(RIM, base + TICKS_PER_BEAT * 2, 140, 82));
        notes.push(note(SHAKER, base + 240, 80, 56));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT + 240, 80, 58));
        notes.push(note(SHAKER, base + TICKS_PER_BEAT * 3 + 240, 80, 62));
        if bar == 0 {
            notes.push(note(SUB_IMPACT, base, 640, 84));
        }
    }
    notes
}

fn build_outro_drums() -> Vec<Note> {
    vec![
        note(SUB_IMPACT, 0, 720, 96),
        note(DROP_CRASH, 0, 720, 82),
        note(RIM, TICKS_PER_BEAT * 2, 120, 72),
        note(RIM, TICKS_PER_BAR + TICKS_PER_BEAT * 2, 120, 60),
        note(RIM, TICKS_PER_BAR * 2 + TICKS_PER_BEAT * 2, 120, 48),
    ]
}

fn build_sub_bass_pattern(climax: bool) -> Vec<Note> {
    let mut notes = Vec::new();
    let bar2 = TICKS_PER_BAR;
    let bar3 = TICKS_PER_BAR * 2;
    let bar4 = TICKS_PER_BAR * 3;
    let triplet_step = TICKS_PER_BEAT / 3;

    // Lock sub pulses to the call-and-response bass phrases while leaving beat 3.0
    // clear so the half-time snare cracks through without sub collision.
    // Bar 1 (F -> Ab)
    notes.push(note(BASS_F, 35, 425, 116));
    notes.push(note(BASS_F, 480, 440, 120));
    for (index, &pitch) in [BASS_F, BASS_F, BASS_AB].iter().enumerate() {
        notes.push(note(
            pitch,
            1_120 + index as u64 * triplet_step,
            145,
            114 + (index as u8) * 2,
        ));
    }
    notes.push(note(BASS_AB, 1_600, 280, 114));

    // Bar 2 (Db -> C -> Ab)
    notes.push(note(BASS_DB, bar2 + 35, 425, 118));
    notes.push(note(BASS_C, bar2 + 480, 440, 120));
    notes.push(note(BASS_C, bar2 + 1_000, 420, 118));
    notes.push(note(BASS_AB, bar2 + 1_480, 400, 116));

    // Bar 3 (F -> C -> Ab -> F)
    notes.push(note(BASS_F, bar3 + 35, 425, 118));
    notes.push(note(BASS_C, bar3 + 480, 220, 114));
    notes.push(note(BASS_AB, bar3 + 720, 210, 116));
    notes.push(note(BASS_AB, bar3 + 1_080, 340, 118));
    notes.push(note(BASS_F, bar3 + 1_440, 430, 120));

    // Bar 4 (Bb -> G -> turnaround)
    notes.push(note(BASS_BB, bar4 + 35, 425, 116));
    notes.push(note(BASS_G, bar4 + 480, 440, 120));
    notes.push(note(BASS_G, bar4 + 1_000, 410, 116));
    let turnaround = if climax { BASS_E } else { BASS_C };
    notes.push(note(turnaround, bar4 + 1_440, 400, 118));
    notes
}

fn build_intro_sub_pattern() -> Vec<Note> {
    // Follows the second half of Choir Intro 8B (Bars 5-6 Bbm, Bars 7-8 C7).
    vec![
        note(BASS_BB, 0, TICKS_PER_BAR - 60, 78),
        note(BASS_BB, TICKS_PER_BAR, TICKS_PER_BAR - 60, 82),
        note(BASS_C, TICKS_PER_BAR * 2, TICKS_PER_BAR - 60, 82),
        note(BASS_G, TICKS_PER_BAR * 3, TICKS_PER_BAR - 120, 84),
    ]
}

fn build_breakdown_sub_pattern() -> Vec<Note> {
    // Follows Choir Break 2B (Bar 21 Fm, Bar 22 Db) and clears before Bar 23 buildup.
    vec![
        note(BASS_F, 0, TICKS_PER_BAR - 60, 82),
        note(BASS_DB, TICKS_PER_BAR, TICKS_PER_BAR - 120, 82),
    ]
}

fn build_wobble_pattern(climax: bool) -> Vec<Note> {
    // Reactor Wobble detunes two octaves internally, so shift up one octave here to
    // keep its upper formant in the mid-bass band instead of colliding below 40 Hz.
    let mut notes = Vec::new();
    // Bar 1: call motif on beat 1.5..2.5 and pickup
    notes.push(note(BASS_F + 12, 120, 340, 118));
    notes.push(note(BASS_F + 12, 480, 460, 122));
    notes.push(note(BASS_AB + 12, TICKS_PER_BEAT * 3 + 120, 260, 112));
    // Bar 2: space for Triplet Wub answer, leaving beat 1 punch wide open
    let bar2 = TICKS_PER_BAR;
    notes.push(note(BASS_DB + 12, bar2 + TICKS_PER_BEAT + 240, 220, 110));
    // Bar 3: heavy syncopated bounce
    let bar3 = TICKS_PER_BAR * 2;
    notes.push(note(BASS_F + 12, bar3 + 120, 360, 120));
    notes.push(note(BASS_C + 12, bar3 + TICKS_PER_BEAT, 220, 114));
    notes.push(note(BASS_AB + 12, bar3 + TICKS_PER_BEAT + 240, 220, 116));
    notes.push(note(BASS_F + 12, bar3 + TICKS_PER_BEAT * 3, 240, 118));
    if climax {
        notes.push(note(
            BASS_F_HIGH + 12,
            bar3 + TICKS_PER_BEAT * 3 + 240,
            200,
            118,
        ));
    }
    // Bar 4: rising tension into turnaround fill
    let bar4 = TICKS_PER_BAR * 3;
    notes.push(note(BASS_BB + 12, bar4 + 120, 340, 116));
    notes.push(note(BASS_G + 12, bar4 + TICKS_PER_BEAT, 460, 120));
    notes.push(note(BASS_E + 12, bar4 + TICKS_PER_BEAT * 2 + 240, 220, 114));
    notes
}

fn build_growl_pattern(climax: bool) -> Vec<Note> {
    let mut notes = Vec::new();
    // Answers Reactor Wobble with aggressive triplet vowel snarls.
    let triplet_step = TICKS_PER_BEAT / 3;
    // Bar 1 beat 3..4
    for index in 0..3_u64 {
        let pitch = if index == 2 { BASS_AB } else { BASS_F };
        notes.push(note(
            pitch,
            TICKS_PER_BEAT * 2 + 160 + index * triplet_step,
            triplet_step - 15,
            116 + (index as u8) * 3,
        ));
    }
    // Bar 2 beat 1..2
    let bar2 = TICKS_PER_BAR;
    notes.push(note(BASS_DB, bar2 + 120, 320, 120));
    notes.push(note(BASS_C, bar2 + 480, 440, 122));
    // Bar 3 beat 2.5..3
    let bar3 = TICKS_PER_BAR * 2;
    notes.push(note(BASS_AB, bar3 + TICKS_PER_BEAT * 2 + 120, 340, 122));
    // Bar 4 beat 3..4 dirty triplet fill
    let bar4 = TICKS_PER_BAR * 3;
    for index in 0..3_u64 {
        let pitch = [BASS_BB, BASS_C, if climax { BASS_E } else { BASS_DB }][index as usize];
        notes.push(note(
            pitch,
            bar4 + TICKS_PER_BEAT * 2 + index * triplet_step,
            triplet_step - 12,
            114 + (index as u8) * 4,
        ));
    }
    notes
}

fn build_triplet_wub_drop_pattern() -> Vec<Note> {
    let mut notes = Vec::new();
    let bar2 = TICKS_PER_BAR;
    notes.push(note(BASS_C, bar2 + TICKS_PER_BEAT * 2 + 40, 440, 120));
    notes.push(note(BASS_AB, bar2 + TICKS_PER_BEAT * 3 + 40, 400, 116));
    let bar4 = TICKS_PER_BAR * 3;
    notes.push(note(BASS_G, bar4 + TICKS_PER_BEAT * 2 + 40, 420, 118));
    notes.push(note(BASS_F, bar4 + TICKS_PER_BEAT * 3 + 80, 360, 122));
    notes
}

fn build_triplet_wub_breakdown_pattern() -> Vec<Note> {
    vec![
        note(BASS_F, 0, TICKS_PER_BAR - 80, 62),
        note(BASS_DB, TICKS_PER_BAR, TICKS_PER_BAR - 80, 66),
    ]
}

fn build_screech_pattern(climax: bool) -> Vec<Note> {
    let mut notes = vec![
        note(65, TICKS_PER_BEAT + 240, 220, 108),
        note(68, TICKS_PER_BAR + TICKS_PER_BEAT * 2 + 240, 220, 112),
        note(71, TICKS_PER_BAR * 2 + TICKS_PER_BEAT + 240, 200, 110),
        note(72, TICKS_PER_BAR * 3 + TICKS_PER_BEAT * 2 + 240, 220, 114),
    ];
    if climax {
        notes.push(note(
            65,
            TICKS_PER_BAR * 2 + TICKS_PER_BEAT * 3 + 120,
            180,
            108,
        ));
        notes.push(note(68, TICKS_PER_BAR * 3 + TICKS_PER_BEAT + 120, 180, 112));
    }
    notes
}

fn build_pad_progression(bars_per_chord: u64, velocity: u8) -> Vec<Note> {
    // F minor -> Db major 7 -> Bb minor -> C7(b9) dark harmonic tension.
    let chords: [&[u8]; 4] = [
        &[53, 56, 60, 65],
        &[49, 53, 56, 60],
        &[46, 53, 58, 61],
        &[48, 52, 55, 61],
    ];
    let mut notes = Vec::new();
    for (index, chord) in chords.iter().enumerate() {
        let start = index as u64 * bars_per_chord * TICKS_PER_BAR;
        let duration = bars_per_chord * TICKS_PER_BAR - 60;
        for &pitch in *chord {
            notes.push(note(pitch, start, duration, velocity));
        }
    }
    notes
}

fn build_arp_pattern(velocity: u8) -> Vec<Note> {
    // Haunting F-harmonic-minor eighth-note music-box arpeggio (2 bars, repeats cleanly).
    let bar_chords: [&[u8]; 2] = [
        &[65, 68, 72, 76, 77, 72, 68, 64],
        &[61, 65, 68, 72, 73, 68, 65, 60],
    ];
    let mut notes = Vec::new();
    for (bar_index, pitches) in bar_chords.iter().enumerate() {
        let base = bar_index as u64 * TICKS_PER_BAR;
        for (step, &pitch) in pitches.iter().enumerate() {
            let start = base + step as u64 * 240;
            let accent = if step % 4 == 0 { 10 } else { 0 };
            notes.push(note(pitch, start, 150, velocity.saturating_add(accent)));
        }
    }
    notes
}

fn ramp_expression(
    events: &mut Vec<ControllerEvent>,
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
            controller: 11,
            value,
        });
    }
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

fn build_dubstep_project() -> Result<Project, Box<dyn Error>> {
    let mut project = Project::new("Maxwell's Voltage Drop");
    project.tempo_bpm = TEMPO_BPM;
    project.beats_per_bar = 4;
    project.beat_unit = 4;
    project.ticks_per_quarter = TICKS_PER_BEAT as u16;
    project.sample_rate = SAMPLE_RATE;
    project.master_gain = 0.255;
    project.send_buses = [
        SendBus {
            gain: 0.17,
            effect: Some(InsertEffect::Reverb(Reverb {
                room_size: 0.76,
                damping: 0.52,
                mix: 1.0,
            })),
        },
        SendBus {
            gain: 0.14,
            effect: Some(InsertEffect::Delay(Delay {
                time_seconds: 0.32,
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
    let mut drums_instrument = Instrument::drum_kit("Half-Time Drums", "dubstep");
    drums_instrument.gain = 0.94;
    drums_instrument.send_gains = [0.05, 0.0];
    drums_instrument.inserts = vec![
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 2.5,
            mid_gain_db: -1.0,
            high_gain_db: 2.5,
            mix: 1.0,
        }),
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.8,
            attack_seconds: 0.006,
            release_seconds: 0.09,
            makeup_gain_db: 2.5,
            mix: 0.80,
        }),
    ];

    let mut sub_instrument = Instrument::synth("Seismic Sub", "seismic-sub");
    sub_instrument.gain = 0.54;
    sub_instrument.pitch_bend_range_semitones = 12.0;
    sub_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -15.0,
            ratio: 3.2,
            attack_seconds: 0.008,
            release_seconds: 0.09,
            makeup_gain_db: 1.0,
            mix: 0.85,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: 2.5,
            mid_gain_db: -5.0,
            high_gain_db: -14.0,
            mix: 1.0,
        }),
    ];

    let mut wobble_instrument = Instrument::synth("Reactor Wobble", "reactor-wobble");
    wobble_instrument.gain = 0.33;
    wobble_instrument.pan = -0.10;
    wobble_instrument.pitch_bend_range_semitones = 12.0;
    wobble_instrument.send_gains = [0.04, 0.04];
    wobble_instrument.inserts = vec![
        InsertEffect::Waveshaper(Waveshaper {
            drive: 4.0,
            contour: 0.12,
            level: 0.28,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -12.5,
            mid_gain_db: 2.5,
            high_gain_db: 2.0,
            mix: 1.0,
        }),
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.0,
            attack_seconds: 0.006,
            release_seconds: 0.09,
            makeup_gain_db: 1.5,
            mix: 0.75,
        }),
    ];

    let mut growl_instrument = Instrument::synth("Talking Growl", "talking-growl");
    growl_instrument.gain = 0.31;
    growl_instrument.pan = 0.12;
    growl_instrument.pitch_bend_range_semitones = 12.0;
    growl_instrument.send_gains = [0.05, 0.05];
    growl_instrument.inserts = vec![
        InsertEffect::Bitcrush(Bitcrush {
            bits: 8,
            downsample: 2,
            mix: 0.0,
        }),
        InsertEffect::Compressor(Compressor {
            threshold_db: -20.0,
            ratio: 5.0,
            attack_seconds: 0.002,
            release_seconds: 0.075,
            makeup_gain_db: 1.0,
            mix: 0.85,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -9.5,
            mid_gain_db: 3.5,
            high_gain_db: 2.0,
            mix: 1.0,
        }),
    ];

    let mut triplet_instrument = Instrument::synth("Triplet Wub", "triplet-wub");
    triplet_instrument.gain = 0.30;
    triplet_instrument.pan = -0.06;
    triplet_instrument.pitch_bend_range_semitones = 12.0;
    triplet_instrument.send_gains = [0.04, 0.04];
    triplet_instrument.inserts = vec![
        InsertEffect::Compressor(Compressor {
            threshold_db: -16.0,
            ratio: 3.0,
            attack_seconds: 0.006,
            release_seconds: 0.09,
            makeup_gain_db: 2.0,
            mix: 0.80,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -10.5,
            mid_gain_db: 3.0,
            high_gain_db: 1.5,
            mix: 1.0,
        }),
    ];

    let mut screech_instrument = Instrument::synth("Tearout Screech", "tearout-screech");
    screech_instrument.gain = 0.20;
    screech_instrument.pan = 0.22;
    screech_instrument.pitch_bend_range_semitones = 12.0;
    screech_instrument.send_gains = [0.16, 0.08];
    screech_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -12.0,
        mid_gain_db: 1.5,
        high_gain_db: 2.0,
        mix: 1.0,
    })];

    let mut pad_instrument = Instrument::synth("Dark Choir Pad", "obsidian-fifth");
    pad_instrument.gain = 0.14;
    pad_instrument.pan = 0.0;
    pad_instrument.send_gains = [0.28, 0.08];
    pad_instrument.inserts = vec![
        InsertEffect::Chorus(Chorus {
            rate_hz: 0.55,
            depth_seconds: 0.005,
            delay_seconds: 0.018,
            feedback: 0.15,
            mix: 0.35,
        }),
        InsertEffect::Equalizer(Equalizer {
            low_gain_db: -10.0,
            mid_gain_db: -1.5,
            high_gain_db: 1.5,
            mix: 1.0,
        }),
    ];

    let mut arp_instrument = Instrument::synth("Tesla Arp", "prism-pluck");
    arp_instrument.gain = 0.22;
    arp_instrument.pan = -0.22;
    arp_instrument.send_gains = [0.18, 0.18];
    arp_instrument.inserts = vec![InsertEffect::Equalizer(Equalizer {
        low_gain_db: -9.0,
        mid_gain_db: 1.5,
        high_gain_db: 2.5,
        mix: 1.0,
    })];

    let mut riser_instrument = Instrument::synth("Tension Riser", "droid-riser");
    riser_instrument.gain = 0.20;
    riser_instrument.pitch_bend_range_semitones = 12.0;
    riser_instrument.send_gains = [0.24, 0.18];

    let instrument_indices = [
        project.add_instrument(drums_instrument)?,
        project.add_instrument(sub_instrument)?,
        project.add_instrument(wobble_instrument)?,
        project.add_instrument(growl_instrument)?,
        project.add_instrument(triplet_instrument)?,
        project.add_instrument(screech_instrument)?,
        project.add_instrument(pad_instrument)?,
        project.add_instrument(arp_instrument)?,
        project.add_instrument(riser_instrument)?,
    ];

    let track_names = [
        "Half-Time Drums",
        "Seismic Sub",
        "Reactor Wobble",
        "Talking Growl",
        "Triplet Wub",
        "Tearout Screech",
        "Dark Choir Pad",
        "Tesla Arp",
        "Tension Riser",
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
    let build_drums_4 = add_pattern(&mut project, "Build Drums 4B", 4, build_buildup_drums(4))?;
    let drop_a_drums = add_pattern(&mut project, "Drop A Drums", 4, build_drop_a_drums())?;
    let breakdown_drums = add_pattern(&mut project, "Breakdown Drums", 2, build_breakdown_drums())?;
    let build_drums_2 = add_pattern(&mut project, "Build Drums 2B", 2, build_buildup_drums(2))?;
    let drop_b_drums = add_pattern(&mut project, "Drop B Drums", 4, build_drop_b_drums())?;
    let outro_drums = add_pattern(&mut project, "Outro Drums", 4, build_outro_drums())?;

    let sub_intro = add_pattern(&mut project, "Sub Intro 4B", 4, build_intro_sub_pattern())?;
    let sub_break = add_pattern(
        &mut project,
        "Sub Break 2B",
        2,
        build_breakdown_sub_pattern(),
    )?;
    let sub_a = add_pattern(&mut project, "Sub Drop A", 4, build_sub_bass_pattern(false))?;
    let sub_b = add_pattern(&mut project, "Sub Drop B", 4, build_sub_bass_pattern(true))?;
    let wobble_a = add_pattern(
        &mut project,
        "Wobble Call A",
        4,
        build_wobble_pattern(false),
    )?;
    let wobble_b = add_pattern(&mut project, "Wobble Call B", 4, build_wobble_pattern(true))?;
    let growl_a = add_pattern(
        &mut project,
        "Growl Answer A",
        4,
        build_growl_pattern(false),
    )?;
    let growl_b = add_pattern(&mut project, "Growl Answer B", 4, build_growl_pattern(true))?;
    let triplet_drop = add_pattern(
        &mut project,
        "Triplet Wub Drop",
        4,
        build_triplet_wub_drop_pattern(),
    )?;
    let triplet_break = add_pattern(
        &mut project,
        "Triplet Wub Break",
        2,
        build_triplet_wub_breakdown_pattern(),
    )?;
    let screech_a = add_pattern(&mut project, "Screech A", 4, build_screech_pattern(false))?;
    let screech_b = add_pattern(&mut project, "Screech B", 4, build_screech_pattern(true))?;
    let pad_intro = add_pattern(
        &mut project,
        "Choir Intro 8B",
        8,
        build_pad_progression(2, 76),
    )?;
    let pad_break = add_pattern(
        &mut project,
        "Choir Break 2B",
        2,
        build_pad_progression(1, 78)[..8].to_vec(),
    )?;
    let pad_climax = add_pattern(
        &mut project,
        "Choir Climax 4B",
        4,
        build_pad_progression(1, 82),
    )?;
    let arp_main = add_pattern(&mut project, "Tesla Arp 2B", 2, build_arp_pattern(78))?;
    let arp_buildup_tail_notes: Vec<Note> = build_arp_pattern(78)
        .into_iter()
        .filter(|arp_note| arp_note.start_tick < TICKS_PER_BAR + TICKS_PER_BEAT * 2)
        .collect();
    let arp_buildup_tail = add_pattern(
        &mut project,
        "Tesla Arp Build Tail",
        2,
        arp_buildup_tail_notes,
    )?;
    let arp_quiet = add_pattern(&mut project, "Tesla Arp Soft", 2, build_arp_pattern(62))?;

    // Arrangement: 36 bars total.
    // Track 0: Drums
    add_part(&mut project, 0, intro_drums, 1, 4)?;
    add_part(&mut project, 0, intro_drums, 5, 4)?;
    add_part(&mut project, 0, build_drums_4, 9, 4)?;
    add_part(&mut project, 0, drop_a_drums, 13, 4)?;
    add_part(&mut project, 0, drop_a_drums, 17, 4)?;
    add_part(&mut project, 0, breakdown_drums, 21, 2)?;
    add_part(&mut project, 0, build_drums_2, 23, 2)?;
    add_part(&mut project, 0, drop_b_drums, 25, 4)?;
    add_part(&mut project, 0, drop_b_drums, 29, 4)?;
    add_part(&mut project, 0, outro_drums, 33, 4)?;

    // Track 1: Seismic Sub (locked to drops with kick, snare, and pickup ducking)
    add_part(&mut project, 1, sub_intro, 5, 4)?;
    add_part(&mut project, 1, sub_a, 13, 4)?;
    add_part(&mut project, 1, sub_a, 17, 4)?;
    add_part(&mut project, 1, sub_break, 21, 2)?;
    add_part(&mut project, 1, sub_b, 25, 4)?;
    add_part(&mut project, 1, sub_b, 29, 4)?;
    for &drop_bar in &[13_u64, 17, 25, 29] {
        for offset in 0..4_u64 {
            let tick = bar_tick(drop_bar + offset);
            ramp_expression(
                &mut project.tracks[1].controllers,
                tick,
                tick + 130,
                38,
                125,
                3,
            );
            if offset % 2 == 1 {
                ramp_expression(
                    &mut project.tracks[1].controllers,
                    tick + 840,
                    tick + 930,
                    60,
                    124,
                    2,
                );
            }
            ramp_expression(
                &mut project.tracks[1].controllers,
                tick + 960,
                tick + 1_090,
                44,
                125,
                3,
            );
            if offset % 2 == 0 {
                ramp_expression(
                    &mut project.tracks[1].controllers,
                    tick + 1_680,
                    tick + 1_780,
                    58,
                    124,
                    2,
                );
            } else {
                ramp_expression(
                    &mut project.tracks[1].controllers,
                    tick + 1_560,
                    tick + 1_660,
                    60,
                    124,
                    2,
                );
            }
        }
    }
    for &dive_bar in &[16_u64, 28] {
        project.tracks[1].pitch_bends.extend([
            PitchBend {
                tick: bar_tick(dive_bar) + TICKS_PER_BEAT * 3 + 120,
                value: 0,
            },
            PitchBend {
                tick: bar_tick(dive_bar + 1) - 30,
                value: -2_048,
            },
            PitchBend {
                tick: bar_tick(dive_bar + 1),
                value: 0,
            },
        ]);
    }
    // Subtle beat-1 and beat-3 transient ducking clears mid-bass space for kick and snare crack.
    for track_index in [2_usize, 3, 4] {
        for &drop_bar in &[13_u64, 17, 25, 29] {
            for offset in 0..4_u64 {
                let tick = bar_tick(drop_bar + offset);
                ramp_expression(
                    &mut project.tracks[track_index].controllers,
                    tick,
                    tick + 100,
                    68,
                    125,
                    2,
                );
                ramp_expression(
                    &mut project.tracks[track_index].controllers,
                    tick + 960,
                    tick + 1_060,
                    68,
                    125,
                    2,
                );
            }
        }
    }

    // Track 2: Reactor Wobble + Waveshaper drive automation
    add_part(&mut project, 2, wobble_a, 13, 4)?;
    add_part(&mut project, 2, wobble_a, 17, 4)?;
    add_part(&mut project, 2, wobble_b, 25, 4)?;
    add_part(&mut project, 2, wobble_b, 29, 4)?;
    project.tracks[2].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(13) + 600,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(13) + 900,
            value: 2_048,
        },
        PitchBend {
            tick: bar_tick(13) + 960,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(25) + 600,
            value: 0,
        },
        PitchBend {
            tick: bar_tick(25) + 900,
            value: 2_730,
        },
        PitchBend {
            tick: bar_tick(25) + 960,
            value: 0,
        },
    ]);
    project.tracks[2].mixer_automation.extend([
        MixerAutomationEvent {
            tick: bar_tick(13),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::WaveshaperDrive,
            },
            value: 3.5,
        },
        MixerAutomationEvent {
            tick: bar_tick(20),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::WaveshaperDrive,
            },
            value: 7.5,
        },
        MixerAutomationEvent {
            tick: bar_tick(25),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::WaveshaperDrive,
            },
            value: 5.5,
        },
        MixerAutomationEvent {
            tick: bar_tick(32),
            parameter: MixerParameter::Insert {
                slot: 0,
                parameter: EffectParameter::WaveshaperDrive,
            },
            value: 9.5,
        },
    ]);

    // Track 3: Talking Growl + Bitcrush fill automation
    add_part(&mut project, 3, growl_a, 13, 4)?;
    add_part(&mut project, 3, growl_a, 17, 4)?;
    add_part(&mut project, 3, growl_b, 25, 4)?;
    add_part(&mut project, 3, growl_b, 29, 4)?;
    for &fill_bar in &[16_u64, 28, 32] {
        project.tracks[3].mixer_automation.extend([
            MixerAutomationEvent {
                tick: bar_tick(fill_bar),
                parameter: MixerParameter::Insert {
                    slot: 0,
                    parameter: EffectParameter::BitcrushMix,
                },
                value: 0.0,
            },
            MixerAutomationEvent {
                tick: bar_tick(fill_bar) + TICKS_PER_BEAT * 2,
                parameter: MixerParameter::Insert {
                    slot: 0,
                    parameter: EffectParameter::BitcrushMix,
                },
                value: 0.55,
            },
            MixerAutomationEvent {
                tick: bar_tick(fill_bar + 1),
                parameter: MixerParameter::Insert {
                    slot: 0,
                    parameter: EffectParameter::BitcrushMix,
                },
                value: 0.0,
            },
        ]);
    }

    // Track 4: Triplet Wub (Drop fills + Breakdown swell)
    add_part(&mut project, 4, triplet_drop, 13, 4)?;
    add_part(&mut project, 4, triplet_drop, 17, 4)?;
    add_part(&mut project, 4, triplet_break, 21, 2)?;
    add_part(&mut project, 4, triplet_drop, 25, 4)?;
    add_part(&mut project, 4, triplet_drop, 29, 4)?;
    ramp_controller(
        &mut project.tracks[4].controllers,
        1,
        bar_tick(21),
        bar_tick(23),
        24,
        122,
        8,
    );
    project.tracks[4].controllers.push(ControllerEvent {
        tick: bar_tick(25),
        controller: 1,
        value: 127,
    });

    // Track 5: Tearout Screech with pitch-dive bombs
    add_part(&mut project, 5, screech_a, 13, 4)?;
    add_part(&mut project, 5, screech_a, 17, 4)?;
    add_part(&mut project, 5, screech_b, 25, 4)?;
    add_part(&mut project, 5, screech_b, 29, 4)?;
    for &dive_bar in &[13_u64, 17, 25, 29] {
        project.tracks[5].pitch_bends.extend([
            PitchBend {
                tick: bar_tick(dive_bar) + TICKS_PER_BEAT + 240,
                value: 0,
            },
            PitchBend {
                tick: bar_tick(dive_bar) + TICKS_PER_BEAT * 2 - 20,
                value: -6_144,
            },
            PitchBend {
                tick: bar_tick(dive_bar) + TICKS_PER_BEAT * 2,
                value: 0,
            },
        ]);
    }

    // Track 6: Dark Choir Pad with gain fades
    add_part(&mut project, 6, pad_intro, 1, 8)?;
    add_part(&mut project, 6, pad_break, 21, 2)?;
    add_part(&mut project, 6, pad_climax, 25, 4)?;
    add_part(&mut project, 6, pad_climax, 29, 4)?;
    add_part(&mut project, 6, pad_climax, 33, 4)?;
    project.tracks[6].mixer_automation.extend([
        MixerAutomationEvent {
            tick: 0,
            parameter: MixerParameter::Gain,
            value: 0.20,
        },
        MixerAutomationEvent {
            tick: bar_tick(8),
            parameter: MixerParameter::Gain,
            value: 0.68,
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
            value: 0.40,
        },
        MixerAutomationEvent {
            tick: bar_tick(23) - 20,
            parameter: MixerParameter::Gain,
            value: 0.40,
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
            value: 0.58,
        },
        MixerAutomationEvent {
            tick: bar_tick(33),
            parameter: MixerParameter::Gain,
            value: 0.55,
        },
        MixerAutomationEvent {
            tick: bar_tick(37),
            parameter: MixerParameter::Gain,
            value: 0.05,
        },
    ]);

    // Track 7: Tesla Arp
    add_part(&mut project, 7, arp_quiet, 1, 2)?;
    add_part(&mut project, 7, arp_quiet, 3, 2)?;
    add_part(&mut project, 7, arp_main, 5, 2)?;
    add_part(&mut project, 7, arp_main, 7, 2)?;
    add_part(&mut project, 7, arp_main, 9, 2)?;
    add_part(&mut project, 7, arp_buildup_tail, 11, 2)?;
    add_part(&mut project, 7, arp_quiet, 21, 2)?;
    add_part(&mut project, 7, arp_main, 25, 2)?;
    add_part(&mut project, 7, arp_main, 27, 2)?;
    add_part(&mut project, 7, arp_main, 29, 2)?;
    add_part(&mut project, 7, arp_main, 31, 2)?;
    add_part(&mut project, 7, arp_quiet, 33, 2)?;
    add_part(&mut project, 7, arp_quiet, 35, 2)?;
    let drop_a_cut_tick = bar_tick(12) + TICKS_PER_BEAT * 2;
    project.tracks[7].mixer_automation.extend([
        MixerAutomationEvent {
            tick: drop_a_cut_tick - 20,
            parameter: MixerParameter::Gain,
            value: 0.22,
        },
        MixerAutomationEvent {
            tick: drop_a_cut_tick,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(13) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(13),
            parameter: MixerParameter::Gain,
            value: 0.22,
        },
        MixerAutomationEvent {
            tick: drop_a_cut_tick - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.18,
        },
        MixerAutomationEvent {
            tick: drop_a_cut_tick,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(13) - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(13),
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.18,
        },
        MixerAutomationEvent {
            tick: drop_a_cut_tick - 20,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.18,
        },
        MixerAutomationEvent {
            tick: drop_a_cut_tick,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(13) - 20,
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(13),
            parameter: MixerParameter::SendGain { bus: 1 },
            value: 0.18,
        },
    ]);

    // Track 8: Tension Riser (hard cut before Drop A and Drop B so only decaying effect tail remains in the pre-drop breath)
    project.tracks[8].notes.extend([
        note(60, bar_tick(9), TICKS_PER_BAR * 3 + TICKS_PER_BEAT, 114),
        note(62, bar_tick(23), TICKS_PER_BAR + TICKS_PER_BEAT * 2, 118),
    ]);
    project.tracks[8].pitch_bends.extend([
        PitchBend {
            tick: bar_tick(9),
            value: -2_048,
        },
        PitchBend {
            tick: bar_tick(12) + TICKS_PER_BEAT,
            value: 8_191,
        },
        PitchBend {
            tick: bar_tick(13),
            value: 0,
        },
        PitchBend {
            tick: bar_tick(23),
            value: -1_024,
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
            tick: bar_tick(9) - 20,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(9),
            parameter: MixerParameter::Gain,
            value: 0.18,
        },
        MixerAutomationEvent {
            tick: bar_tick(12) + TICKS_PER_BEAT,
            parameter: MixerParameter::Gain,
            value: 0.58,
        },
        MixerAutomationEvent {
            tick: bar_tick(12) + TICKS_PER_BEAT + 40,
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
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 40,
            parameter: MixerParameter::Gain,
            value: 0.62,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::Gain,
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(9),
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.12,
        },
        MixerAutomationEvent {
            tick: bar_tick(12) + TICKS_PER_BEAT,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.40,
        },
        MixerAutomationEvent {
            tick: bar_tick(12) + TICKS_PER_BEAT + 40,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(23) - 20,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.0,
        },
        MixerAutomationEvent {
            tick: bar_tick(23),
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.12,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2 - 40,
            parameter: MixerParameter::SendGain { bus: 0 },
            value: 0.40,
        },
        MixerAutomationEvent {
            tick: bar_tick(24) + TICKS_PER_BEAT * 2,
            parameter: MixerParameter::SendGain { bus: 0 },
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
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/dubstep"));
    let stems_directory = output_directory.join("stems");
    fs::create_dir_all(&stems_directory)?;

    let project = build_dubstep_project()?;
    let project_path = output_directory.join("maxwells-voltage-drop.evil");
    project.save(&project_path)?;
    if write_example {
        let example_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/songs/maxwells-voltage-drop.evil");
        if let Some(parent) = example_path.parent() {
            fs::create_dir_all(parent)?;
        }
        project.save(&example_path)?;
        println!("wrote {}", example_path.display());
    }

    let midi_path = output_directory.join("maxwells-voltage-drop.mid");
    let midi_report =
        evil_exports::export_native_project_to_path(&project, &output_directory, &midi_path)?;

    let rendered = evil_render::render_project(&project, &output_directory)?;
    let wav_path = output_directory.join("maxwells-voltage-drop.wav");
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
        "buildup_1": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 9, 12, 0.0, 2.0),
        "pre_drop_gap": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 12, 12, 2.5, 3.0),
        "drop_a": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 13, 21, 0.0, 0.0),
        "breakdown": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 21, 23, 0.0, 0.0),
        "buildup_2": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 23, 24, 0.0, 3.0),
        "drop_b": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 25, 33, 0.0, 0.0),
        "outro": section_metrics(&rendered.sound.left, &rendered.sound.right, rendered.sound.sample_rate, 33, SONG_BARS + 1, 0.0, 0.0),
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
