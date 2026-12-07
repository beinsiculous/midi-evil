//! How far past its notes a render allocates, for a front end that judges a render before it
//! makes one: what a project adds past a sound's own tail. A sound's own tail is its crate's —
//! `Patch::tail_seconds` and `DrumKit::tail_seconds` — and a built-in sound's is asked here.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use evil_project::{Instrument, Project};

use crate::sources::{SourceKind, built_in_kit, is_built_in};

/// Each built-in sound's tail found so far, by its kind and name; `None` for a name that is no
/// built-in sound.
type FoundTails = HashMap<(SourceKind, String), Option<f64>>;

/// The tail of a built-in sound named `reference` of `kind`, in seconds; `None` when the
/// reference names a file, or a built-in sound that does not exist, which its render refuses.
/// Each built-in's tail is found the first time it is asked and kept: finding a kit's builds its
/// every pad, far too much to do again each time a front end judges a render.
pub fn built_in_tail_seconds(kind: SourceKind, reference: &str) -> Option<f64> {
    if !is_built_in(kind, reference) {
        return None;
    }
    static FOUND: OnceLock<Mutex<FoundTails>> = OnceLock::new();
    let found = FOUND.get_or_init(Mutex::default);
    let key = (kind, reference.to_owned());
    if let Some(tail) = found.lock().ok()?.get(&key) {
        return *tail;
    }
    let tail = built_in_tail_found(kind, reference);
    found.lock().ok()?.insert(key, tail);
    tail
}

/// A built-in sound's tail, found by making the sound.
fn built_in_tail_found(kind: SourceKind, reference: &str) -> Option<f64> {
    match kind {
        SourceKind::Patch => evil_synth::preset(reference)
            .ok()
            .map(|patch| patch.tail_seconds()),
        SourceKind::Kit => {
            #[cfg(test)]
            KITS_BUILT.with(|built| built.set(built.get() + 1));
            built_in_kit(reference)
                .and_then(|built_in| built_in().ok())
                .map(|kit| kit.tail_seconds())
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The built-in kits this thread built to find their tails, so a test can hold that each is
    /// built once.
    static KITS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The seconds a render allocates for a track on `instrument` past its last note's end, when
/// its sound's own tail is `sound_tail_seconds`: that tail, then each channel insert's, which run
/// in series, whatever the track's automation does to them.
pub fn channel_tail_seconds(instrument: &Instrument, sound_tail_seconds: f64) -> f64 {
    sound_tail_seconds
        + instrument
            .inserts
            .iter()
            .map(evil_synth::InsertEffect::tail_seconds)
            .sum::<f64>()
}

/// The seconds `project`'s send buses may ring past the longest channel: the longest tail among
/// the buses that sound, which each take every channel's sends.
pub fn send_tail_seconds(project: &Project) -> f64 {
    project
        .send_buses
        .iter()
        .filter(|bus| bus.gain != 0.0)
        .filter_map(|bus| bus.effect.as_ref())
        .map(evil_synth::InsertEffect::tail_seconds)
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use evil_beats::{DrumFilter, DrumKit, DrumPad, KitPad};
    use evil_project::{Note, Track};
    use evil_synth::{
        Bitcrush, Delay, InsertEffect, Patch, PerformanceDestination, PerformancePatchbay,
        PerformanceRoute, PerformanceSource, Reverb,
    };

    use super::*;
    use crate::{MemorySources, RenderScope, render_project_scoped};

    /// A one-beat note at `beat`.
    fn note_at(beat: u64) -> Note {
        Note {
            pitch: 36,
            velocity: 100,
            start_tick: beat * 480,
            duration_ticks: 480,
        }
    }

    fn patch_file(patch: &Patch) -> Vec<u8> {
        patch.to_json_pretty().unwrap().into_bytes()
    }

    /// The lead preset with a release that a route at the knob's stored value raises.
    fn routed_release() -> Patch {
        let mut patch = evil_synth::preset("lead").unwrap();
        patch.envelope.release_seconds = 1.0;
        let mut values = [0.5; evil_synth::PERFORMANCE_SOURCE_COUNT];
        values[PerformanceSource::Knob.index()] = 1.0;
        patch.performance = Some(PerformancePatchbay {
            values,
            routes: vec![PerformanceRoute {
                source: PerformanceSource::Knob,
                destination: PerformanceDestination::AmpRelease,
                depth: 10.0,
            }],
        });
        patch
    }

    /// The lead preset whose delay rings a minute.
    fn minute_delay() -> Patch {
        let mut patch = evil_synth::preset("lead").unwrap();
        patch.delay = Some(Delay {
            time_seconds: 0.5,
            feedback: 0.5,
            mix: 0.3,
            tail_seconds: 60.0,
            ..Delay::default()
        });
        patch
    }

    /// A kit whose one long pad sends into a filtered bus.
    fn filtered_kit() -> DrumKit {
        let mut kit = DrumKit::empty("Filtered");
        let mut pad = KitPad::new(DrumPad::new(vec![0.5; 9_600], 48_000));
        pad.voice.envelope.release_seconds = 0.5;
        pad.bus_sends[0] = 1.0;
        kit.pads[0] = Some(pad);
        kit.buses[0].filter = Some(DrumFilter {
            resonance: 1.0,
            ..DrumFilter::default()
        });
        kit
    }

    /// A project of every kind of tail, its files, and each instrument's sound tail as the page
    /// learns it: of a file from its inspection, of a built-in sound from here.
    fn every_kind_of_tail() -> (Project, MemorySources, Vec<f64>) {
        let mut sources = MemorySources::default();
        sources.insert(
            SourceKind::Patch,
            "routed.json",
            patch_file(&routed_release()),
        );
        sources.insert(SourceKind::Patch, "delay.json", patch_file(&minute_delay()));
        let kit = filtered_kit();
        sources.insert(
            SourceKind::Kit,
            "filtered.evilkit",
            kit.to_json().unwrap().into_bytes(),
        );
        let mut project = Project::new("Tails");
        let mut inserted = Instrument::synth("Inserted", "pad");
        inserted.inserts = vec![
            InsertEffect::Delay(Delay::default()),
            InsertEffect::Reverb(Reverb::default()),
            InsertEffect::Bitcrush(Bitcrush {
                bits: 8,
                downsample: 64,
                mix: 0.5,
            }),
        ];
        inserted.send_gains[1] = 0.5;
        let instruments = [
            Instrument::synth("Routed", "routed.json"),
            Instrument::synth("Delay", "delay.json"),
            inserted,
            Instrument::drum_kit("Filtered", "filtered.evilkit"),
            Instrument::drum_kit("Maxwell", "maxwell"),
            Instrument::synth("Lead", "lead"),
        ];
        let mut sound_tails = Vec::new();
        for instrument in instruments {
            let (kind, reference) = crate::instrument_reference(&instrument.source);
            let tail = built_in_tail_seconds(kind, reference).unwrap_or_else(|| match kind {
                SourceKind::Patch => crate::load_patch(reference, &sources)
                    .unwrap()
                    .tail_seconds(),
                SourceKind::Kit => kit.tail_seconds(),
            });
            sound_tails.push(tail);
            project.add_instrument(instrument).unwrap();
        }
        project.send_buses[1].gain = 0.5;
        project.send_buses[1].effect = Some(InsertEffect::Delay(Delay::default()));
        let base_note = evil_project::DEFAULT_DRUM_BASE_NOTE;
        for (instrument, beat) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 0), (5, 4)] {
            let mut note = note_at(beat);
            if matches!(instrument, 3 | 4) {
                note.pitch = base_note;
            }
            project
                .add_track(Track {
                    instrument,
                    notes: vec![note],
                    ..Track::default()
                })
                .unwrap();
        }
        for many in 0..24 {
            project
                .add_track(Track {
                    instrument: 5,
                    notes: vec![note_at(many % 3)],
                    ..Track::default()
                })
                .unwrap();
        }
        (project, sources, sound_tails)
    }

    #[test]
    fn a_built_in_kit_is_built_once_however_often_its_tail_is_asked() {
        let first = built_in_tail_seconds(SourceKind::Kit, "chiptune");
        let built = KITS_BUILT.with(std::cell::Cell::get);
        for _ in 0..100 {
            assert_eq!(built_in_tail_seconds(SourceKind::Kit, "chiptune"), first);
        }
        assert_eq!(KITS_BUILT.with(std::cell::Cell::get), built);
        assert!(first.is_some_and(|tail| tail > 0.0));
    }

    #[test]
    fn no_track_renders_longer_than_its_estimated_length() {
        let (project, sources, sound_tails) = every_kind_of_tail();
        let timing = project.timing().unwrap();
        let sample_rate = f64::from(project.sample_rate);
        let send_tail = send_tail_seconds(&project);
        assert!(
            sound_tails[0] > 2.0,
            "the route raises the release: {}",
            sound_tails[0]
        );
        assert!(sound_tails[1] > 60.0, "the delay rings a minute");
        for (track_index, track) in project.tracks.iter().enumerate() {
            let last_end = track
                .notes
                .iter()
                .map(|note| note.start_tick + note.duration_ticks)
                .max()
                .unwrap();
            let instrument = &project.instruments[track.instrument];
            let estimated = (timing.seconds_at(last_end)
                + channel_tail_seconds(instrument, sound_tails[track.instrument])
                + send_tail)
                * sample_rate;
            let rendered =
                render_project_scoped(&project, &sources, RenderScope::Track { track_index })
                    .unwrap()
                    .sound
                    .left
                    .len();
            assert!(
                rendered as f64 <= estimated,
                "track {track_index}: {rendered} frames rendered, {estimated} estimated"
            );
        }
    }
}
