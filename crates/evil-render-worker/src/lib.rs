//! MIDI Evil's render worker. The library, which every target compiles, is the wire a page and
//! its worker speak — `wire` — the work a worker does with a request — `work` — and the zip it
//! writes a batch of entries into — `zip`. Built for
//! wasm32 with its `entry` feature it is also the worker's own module: a second, small artifact
//! of the render crates alone, which the page's worker script loads and calls. It names no
//! eframe and no application; the page's side of the seam is `evil-web`'s.

mod crc;
#[cfg(all(target_arch = "wasm32", feature = "entry"))]
pub mod entry;
#[cfg(feature = "gate")]
mod gate;
pub mod wire;
pub mod work;
pub mod zip;

/// What both bundles were built from, as `scripts/build_identity.sh` names it;
/// `scripts/build_wasm.sh` sets it for every artifact it builds, so a page, its worker script
/// and the worker's module can each tell another release's apart.
pub const BUILD_IDENTITY: &str = match option_env!("MIDI_EVIL_BUILD_IDENTITY") {
    Some(identity) => identity,
    None => "midi-evil-build-unidentified",
};
