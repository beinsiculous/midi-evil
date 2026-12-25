//! The worklet module's exports: plain functions over numbers and places in its memory, which
//! `live-worklet.js` calls. An audio worklet has one thread and one instance has one engine. The
//! script writes a message where `live_message_room` says, its samples where `live_sample_room`
//! says, and then has it taken; a room of 0 is one the browser would not give.
//!
//! Each export is `unsafe(no_mangle)` because its name is the script's to call it by: nothing else
//! in this repository, or in what it links, has a name that begins with `live_`.

use std::cell::RefCell;

use crate::BUILD_IDENTITY;
use crate::engine::Engine;

#[derive(Default)]
struct Instance {
    engine: Engine,
    /// Why the last sound was refused, for the script to hand on.
    refusal: String,
}

thread_local! {
    static INSTANCE: RefCell<Instance> = RefCell::default();
}

fn with<Answer>(ask: impl FnOnce(&mut Instance) -> Answer) -> Answer {
    INSTANCE.with(|instance| ask(&mut instance.borrow_mut()))
}

fn place<Value>(room: Option<&mut [Value]>) -> *mut Value {
    room.map_or(std::ptr::null_mut(), <[Value]>::as_mut_ptr)
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_identity() -> *const u8 {
    BUILD_IDENTITY.as_ptr()
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_identity_length() -> usize {
    BUILD_IDENTITY.len()
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_message_room(bytes: usize) -> *mut u8 {
    with(|instance| place(instance.engine.message_room(bytes)))
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_sample_room(samples: usize) -> *mut f32 {
    with(|instance| place(instance.engine.sample_room(samples)))
}

/// Takes the message written in: 0 when it was, and 1 when it was a sound or a kit that is refused, for
/// the reason `live_refusal` holds.
// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_take() -> u32 {
    with(|instance| match instance.engine.take() {
        Ok(()) => 0,
        Err(reason) => {
            instance.refusal = reason;
            1
        }
    })
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_refusal() -> *const u8 {
    with(|instance| instance.refusal.as_ptr())
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_refusal_length() -> usize {
    with(|instance| instance.refusal.len())
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_render() {
    with(|instance| instance.engine.render());
}

/// The pads' repeats in the block just rendered, for the script to post.
// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_repeats() -> *const u8 {
    with(|instance| instance.engine.repeats().as_ptr())
}

/// 0 for a block without any.
// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_repeats_length() -> usize {
    with(|instance| instance.engine.repeats().len())
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_left() -> *const f32 {
    with(|instance| instance.engine.left().as_ptr())
}

// SAFETY: the only function of this name, as above.
#[unsafe(no_mangle)]
pub extern "C" fn live_right() -> *const f32 {
    with(|instance| instance.engine.right().as_ptr())
}

#[cfg(test)]
mod tests;
