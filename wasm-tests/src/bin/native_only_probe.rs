//! Every form of the shared crates that reads or writes by path, named as a typed function value,
//! one to a line. scripts/test_wasm.sh builds this for the desktop, where every name must exist,
//! and for wasm32, where every one must be reported as not found: a path form left on the
//! browser's target by a missed `cfg` compiles clean and nothing else would call it. The script
//! holds the same list and fails when the two disagree.

use std::path::{Path, PathBuf};

#[rustfmt::skip]
fn main() {
    let _: fn(PathBuf) -> Result<evil_synth::DecodedAudio, evil_synth::Error> = evil_synth::read_wav;
    let _: fn(PathBuf) -> Result<evil_synth::RenderedSound, evil_synth::Error> = evil_synth::read_mono_wav;
    let _: fn(PathBuf) -> Result<evil_synth::DecodedAudio, evil_synth::Error> = evil_synth::read_aiff;
    let _: fn(PathBuf) -> Result<evil_synth::RenderedSound, evil_synth::Error> = evil_synth::read_mono_aiff;
    let _: fn(PathBuf) -> Result<evil_synth::DecodedAudio, evil_synth::Error> = evil_synth::read_audio;
    let _: fn(&evil_synth::RenderedSound, PathBuf) -> Result<(), evil_synth::Error> = evil_synth::RenderedSound::write_wav;
    let _: fn(&evil_synth::RenderedSound, PathBuf, &evil_synth::RenderCancellation) -> Result<(), evil_synth::Error> = evil_synth::RenderedSound::write_wav_with_cancellation;
    let _: fn(&evil_synth::StereoSound, PathBuf) -> Result<(), evil_synth::Error> = evil_synth::StereoSound::write_wav;
    let _: fn(&evil_synth::StereoSound, PathBuf, &evil_synth::RenderCancellation) -> Result<(), evil_synth::Error> = evil_synth::StereoSound::write_wav_with_cancellation;
    let _: fn(PathBuf) -> Result<evil_synth::SampleOscillator, evil_synth::Error> = evil_synth::SampleOscillator::read;
    let _: fn(PathBuf) -> Result<evil_synth::SampleOscillator, evil_synth::Error> = evil_synth::SampleOscillator::read_wav;
    let _: fn(PathBuf) -> Result<evil_synth::SampleOscillator, evil_synth::Error> = evil_synth::SampleOscillator::read_aiff;
    let _: fn(PathBuf) -> Result<evil_beats::DrumKit, evil_beats::Error> = evil_beats::DrumKit::read;
    let _: fn(PathBuf) -> Result<evil_beats::DrumPad, evil_beats::Error> = evil_beats::DrumPad::read;
    let _: fn(PathBuf) -> Result<evil_beats::DrumPad, evil_beats::Error> = evil_beats::DrumPad::read_wav;
    let _: fn(PathBuf) -> Result<evil_beats::DrumPad, evil_beats::Error> = evil_beats::DrumPad::read_aiff;
    let _: fn(PathBuf) -> Result<evil_project::Project, evil_project::Error> = evil_project::Project::load;
    let _: fn(&evil_project::Project, PathBuf) -> Result<(), evil_project::Error> = evil_project::Project::save;
    let _: fn(PathBuf, &[u8]) -> Result<(), evil_project::Error> = evil_project::atomic_write;
    let _: fn(PathBuf) -> Result<evil_imports::Performance, evil_imports::Error> = evil_imports::import_midi_file;
    let _: fn(&mut evil_project::Project, PathBuf) -> Result<evil_project::AppendReport, evil_imports::Error> = evil_imports::append_midi_file;
    let _: fn(PathBuf) -> Result<evil_imports::AudioBuffer, evil_imports::Error> = evil_imports::read_wav;
    let _: fn(PathBuf) -> Result<evil_imports::AudioAnalysis, evil_imports::Error> = evil_imports::analyze_file;
    let _: fn(PathBuf, PathBuf, Option<f64>, u8) -> Result<evil_imports::DraftReport, evil_imports::Error> = evil_imports::create_draft;
    let _: fn(&Path) -> Result<evil_synth::Patch, evil_render::Error> = evil_render::load_patch_file;
    let _: fn(&Path, evil_render::SourceKind, &str, u64) -> Result<evil_render::SourceBytes, evil_render::SourceError> = <Path as evil_render::InstrumentSources>::read;
    let _: fn(&PathBuf, evil_render::SourceKind, &str, u64) -> Result<evil_render::SourceBytes, evil_render::SourceError> = <PathBuf as evil_render::InstrumentSources>::read;
    let _: fn(&evil_project::Project, &Path, &Path) -> Result<evil_exports::NativeMidiReport, evil_exports::Error> = evil_exports::export_native_project_to_path;
}
