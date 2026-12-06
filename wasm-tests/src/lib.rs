//! Nothing but the tests: the shared crates' byte forms, the render worker's entry, the name a
//! project is offered under and how the page's files hand over what they settle with, run in wasm
//! under Node by scripts/test_wasm.sh.

// The gate's build holds the one test of a panic alone: the trap it ends in leaves the module
// where it stopped, and the hook it sets replaces the runner's own, so nothing may run after it.
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod byte_forms;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod file_names;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod recorded_render;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod settle;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod worker_entry;
#[cfg(all(test, target_arch = "wasm32", feature = "gate"))]
mod worker_panic;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod zip_entries;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod zip_handle_closing;
#[cfg(all(test, target_arch = "wasm32", not(feature = "gate")))]
mod zip_refused_on_the_way;
