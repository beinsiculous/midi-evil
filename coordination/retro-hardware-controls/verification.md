# Arcade control verification

Checked on Iroh, 2026-11-27 America/Phoenix, on branch jesse. Implementation
`974286e` uses the existing Maxwell artwork and purple/ivory/red palette with egui-drawn
rockers, faceted knobs and supported rectangular native faders. No dependency,
synthesis algorithm or project format changed in this batch.

## Automated checks

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo test --workspace` | Passed |
| `cargo test --manifest-path compat/Cargo.toml --workspace` | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed |
| `cargo clippy --manifest-path compat/Cargo.toml --workspace --all-targets -- -D warnings` | Passed |
| `cargo build --workspace` | Passed |
| `scripts/check_wasm.sh` | Passed: check, strict Clippy and build for visitor and gate configurations |

The application test suite reports 337 passed, zero failed, one existing ignored
test. The batch adds 20 tests using actual egui event frames. Coverage includes
pointer, keyboard and AccessKit switch actions; disabled controls; relative and
fine dragging; bounds and precision; transactional numeric editing; semantic
owner identity; caller side effects; browser multipass actions/announcements;
one-step drag undo; and fixed Synth navigation at both required viewport sizes.

Three code-review failures were reproduced before correction: a stale mixer
draft overwrote a newer gain, Shift split a held dial's undo group, and native
numeric dragging produced multiple undo entries. Each regression now passes.
Both mixer gain fields use the shared draft-safe readout, including checks for
SetValue while typing and replacement of the document. Modifier-only keys are
handled consistently by the widget and application history dispatch.
An additional preservation check caught unchanged out-of-range text being
clamped on focus loss. Numeric parsing now recognizes the unchanged full-precision
edit text while allowing intentional decimals to reach integer clamp/round.
Regressions cover focus loss/Enter, nonintegral f32 values, integer boundaries
and an idle negative-zero label without changing its underlying value. The
compact navigation test also opens the Patch menu and invokes Reset.
All seven gate commands were rerun after the final approved corrections. Native
tests need local IPC access: the sandbox run stalled in existing render-job
tests and was interrupted; the full native and compatibility suites were rerun
outside the sandbox, as in the earlier verification passes.

## Native exercise

The rebuilt app was launched with isolated preferences and runtime state and a
six-track fixture. At 1440x900 and 900x600, the review covered Song/rack, Mixer,
Synth Voice/Filter and effects. Horizontal/vertical mixer scrolling reaches the
master, lower channel mute/inserts and send returns. Master exact entry followed
by Undo restores its prior value. Dial dragging, exact entry and dirty feedback
were exercised without saving the fixture.

The final compact Synth layout fits a complete knob/value row below pinned
Patch, Compare, Save & assign and page tabs. Its Patch menu contains New, Load,
Duplicate and Reset. Wide layouts retain the full action row. Effects sync
disables the time dial. Sustain, pad repeat, pad mute and bus mute respond to
pointer and Space activation without starting transport; pad loop dirties the
bank and retains its existing gate behavior.

Final local screenshots are preserved under `target/retro-hardware-controls-final/`.
These screenshots and event-frame checks do not claim physical MIDI, microphone
or assistive-technology device coverage. Existing browser feature visibility is
unchanged; this batch does not clear the separate Mixer/Synth browser gates.

Independent review outcomes and user decisions are recorded in
`reviewer-comparison.md` and `plan.md`. No accepted finding is being deferred.
