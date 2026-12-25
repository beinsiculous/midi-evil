//! MIDI Evil's live sound in a browser. A page cannot play notes in time from its own thread, so
//! `evil-synth`'s own `LiveSynth` and `evil-beats`' own `DrumMachine` run in an audio worklet, on
//! the browser's audio thread, as a small module of their own. The library, which every target compiles, is what the two say to each
//! other — `wire` — what the page knows of its one worklet — `page` — and the worklet's work —
//! `engine`. Built for wasm32 with its `entry` feature it is also the worklet's module, whose
//! exports are plain and which imports nothing: wasm-bindgen's glue needs classes an audio
//! worklet's scope does not have.

mod cost;
pub mod engine;
#[cfg(feature = "entry")]
pub mod entry;
mod pads;
pub mod page;
pub mod rate;
pub mod samples;
pub mod wire;

/// What the module was built from, as `scripts/build_identity.sh` names it, so a page can tell
/// another release's worklet apart from its own.
pub const BUILD_IDENTITY: &str = match option_env!("MIDI_EVIL_BUILD_IDENTITY") {
    Some(identity) => identity,
    None => "midi-evil-build-unidentified",
};

/// The frames an audio worklet is asked for at a time.
pub const BLOCK_FRAMES: usize = 128;
