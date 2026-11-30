//! Nothing but the tests: the shared crates' byte forms, run in wasm under Node by
//! scripts/test_wasm.sh.

#[cfg(all(test, target_arch = "wasm32"))]
mod byte_forms;
#[cfg(all(test, target_arch = "wasm32"))]
mod recorded_render;
