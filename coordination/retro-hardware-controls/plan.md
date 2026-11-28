# MIDI Evil arcade hardware controls

Part: MIDI Evil. Requested by Jesse on 2026-11-27. Author and UI eye: Codex.
Machine: Iroh; branch: jesse. Status: complete. Implementation: `974286e`.
All required verification passed; every accepted finding was resolved.
Kimi F1–F9 accepted; Gemini F2/F3/F5/F7 accepted and F1/F4/F6 rebutted.
Jesse selected “Approve these decisions and build.”
For code review, Jesse selected “Approve decisions and fix (Recommended)”:
Kimi F1 and Gemini F1/F2/F3/F4/F6 accepted; Gemini F5 rebutted because patch
validation rejects sample rates outside 8000–192000 before editor entry.
Final adjudication: Jesse selected “Approve fixes and finalize (Recommended)”.
Correction-round Gemini F3 accepted, F1/F2/F4 rebutted; preservation-round Kimi
F1 and Gemini F3 accepted, Gemini F1/F2 rebutted. The two final fixes compare
numeric input with its canonical full-precision edit text before integer
conversion, and show an idle -0 label as 0. Regression evidence covers the
reviewers' examples and compact Patch-menu Reset. Jesse approved settling
without another review round after these fixes and the required checks.
The complete rationale and reviewer verdicts are in reviewer-comparison.md.

## User direction

Replace wordy, form-like options with tactile retro controls. Jesse chose
“Arcade console: bright buttons, pixel accents, short labels.” Preserve the
Maxwell purple/ivory/red identity and its current artwork. Draw controls in
egui; no new raster artwork, dependency, synthesis change, or project format.

## Ground rules for every batch

- One implementation batch; a delegated builder stages its exact scope and
  writes review/retro-hardware-controls/report-controls.md, without committing.
- Keep existing values, bounds, defaults, optional-effect enable/disable
  behavior, mutation notifications, undo behavior, and platform visibility.
- Keep short visible names, exact editable values, units, and expanded
  accessible names. Explanatory prose can move to tooltips, but not critical
  state or the only way to understand a control.
- Changes to controls never silently clamp loaded values merely by drawing
  them. Preserve the existing model until an intentional edit.
- The controls serve native and browser code from one implementation.
- Names spell out concepts. Comments explain contracts or pitfalls. No
  source annotations about this effort or its reviewers.

## Design and target shapes

Add private `controls` module from lib.rs, with small focused files under
src/controls/ if needed. Provide a reusable switch widget/helper and a rotary
numeric widget/helper; style the existing mixer fader without replacing its
proven Slider input behavior. Keep drawing separate from numeric mapping and
input if the module grows. Implementation may choose a simple builder API.

### Switches

A compact rectangular rocker with a recessed track, raised ivory handle,
pixel indicator and visible short caption (LOOP, SNAP 1/16, MUTE, SUSTAIN,
FILTER, etc.). The handle position and ON/OFF marking communicate state
without color. Label and switch share a hit target at least 28 points high.
Tab/Shift+Tab focus, visible focus outline, Space/Enter activation, pointer
activation and AccessKit click must work. Expose the existing checkbox semantic
role, descriptive accessible name, enabled state and toggled state. The
returned Response.changed() must reflect only a real value change. Do not
register switches as custom editors: Space must not start transport.

### Knobs

Compact fluted or faceted rotary faces, squared sockets, tick marks and a
high-contrast pointer. Use red/ivory accent marks in the existing palette.
Each occupies about 80–90 points wide, with a caption and editable numeric
readout including the unit. Rows wrap on narrow panels. A circular gesture is
not required: drag up/right to increase, down/left to decrease; Shift makes
fine adjustments. Support arrow keys, Home/End, and AccessKit
increment/decrement/set-value; use the corresponding egui mechanisms for
focus locking so arrow keys change the parameter instead of moving focus.
Ignore wheel scrolling so scrolling a panel does not alter sound.

The readout provides a non-drag pointer alternative through direct entry and
keyboard edits. Give both the knob and readout useful accessible names.
Expose numeric value and min/max/step on the knob's slider node. Respect
disabled state in all input paths. One control edit returns changed once and
continues through the existing owner mutation/history paths. Here an edit
means each actual value change, including each changed frame of a drag; it
does not mean withholding changed() until release. Input mapping
must stay finite and within range, including zero and signed ranges. Use a
logarithmic mapping only for strictly positive frequency/time ranges where
it improves control; never take log of zero. Keep at least millisecond
precision for envelope times. A render must not quantize a saved parameter.

Use caller-supplied semantic IDs, scoped by document and actual parameter
owner (track/instrument, oscillator, envelope, effect slot or bus), not by
caption or row position. Separate amplitude/filter/auxiliary envelope IDs.
Conditional siblings must not change identity. Owner switches must abandon
the previous owner's uncommitted readout draft rather than applying it to
the new owner. Never use a memory address for identity.

Use egui DragValue for exact entry with update_while_editing(false) and
clamp_existing_to_range(false), plus a finite-value parser. Enter or focus
loss commits a valid number; Escape cancels; empty/invalid/nonfinite input
leaves the model unchanged. Display raw gain (0–1) rather than an editable
percent, seconds for times, Hz for frequencies and explicit units elsewhere;
the fader may keep its separate noneditable percent readout. Knob/readout
responses report actual model changes, not uncommitted text changes. An
external model update must invalidate a stale draft before it can commit.
Faders and knobs share this implementation, including document-scoped identity.
Trim redundant trailing zeroes in idle values; preserve nonzero fractions and
full Numeric precision when entering text. Display all digits of finite decimal
steps such as 0.125 beats.
Focusing and leaving an unchanged field, or pressing Enter without changing its
value, must preserve imported out-of-range data as well as idle rendering.
Compare against the number represented by the original full-precision edit
text, before integer conversion, so intentional decimals can still clamp and
round normally. Display a rounded negative zero as 0 without changing the model.

Dragging starts from the current parameter value and current pointer, with
incremental deltas accumulated at full precision. Clicking the dial alone
only focuses it. Shift changes sensitivity for subsequent movement without
resetting the baseline. Use per-parameter keyboard/AccessKit steps: integer
1, normalized gain/pan 0.01, envelope time 0.001 seconds, frequency 1 Hz;
allow smaller steps for effect times with sub-millisecond minima. Fine drag
must make millisecond envelope adjustment practical. Do not infer all steps
from the full range. Paint out-of-range values at the nearest endpoint
without changing their stored value.
EQ/compressor decibels and drive/ratio use 0.1 steps; filter envelope amount
uses 1/12 octave; synced delay uses 0.125 beat. Fine dragging uses one tenth
of the parameter's step per point.
These steps are relative increments, not quantization grids; keep the existing
synced-delay minimum of 0.001 beat and support arbitrary exact timing values.

### Faders and panel composition

Retain the mixer's vertical native Slider with keyboard/accessibility
behavior; use its supported rectangular handle shape, ivory face, square
corners and contrasting rail. Do not approximate private handle geometry
or overpaint a second cap. Keep the calibrated rail, live meters, channel widths and
master position usable. Add explicit channel/master accessible names.
Mixer PAN uses one compact dial; SEND A/B share one row using two smaller
dials, each with a caption and exact readout, within the 112-point channel.
Remove the inner 560-point maximum-height cap so the outer vertical scroll
area can reach the channel bottom. Keep the inner horizontal scroll for
many channels. Verify both scroll directions and access to mute, inserts,
master and send editors at 900x600. Compact dials still have at least
28-point hit targets.

Sections use compact control clusters and restrained pixel accents. The
screen should read as an arcade music console while captions remain legible.
Avoid adding ornamental machinery that crowds out the arrangement or keys.
Keep Synth page tabs, Compare and Save & assign fixed above its parameter
scroll. At short viewport heights, put New/Load/Duplicate/Reset in a Patch
menu and show draft/comparison state concisely. Wide layouts retain the full
action row. The compact performance keyboard remains below the editor.

## Batch controls

Paths: crates/midi-evil/src/lib.rs, controls.rs and/or controls/*, theme.rs if
needed, app/chrome.rs, app/track_rack.rs, keyboard.rs, mixer.rs, effect_ui.rs,
patch_lab.rs, beats.rs and beats/bank.rs only for relevant parameter controls;
app.rs, app/undo.rs and history.rs only for parameter drag grouping and
owner identity; targeted test files under app/ or controls/; README.md for a
short user-facing interaction note. Existing files may exceed 600 lines:
do not restructure unrelated code simply to reduce their pre-existing size.

1. Build the two shared controls and meaningful interaction/accessibility
   tests before replacing callers. Tests include out-of-range imported
   values and a frequency maximum that shrinks after sample-rate changes,
   stable IDs across conditional controls/owners, click-without-drag and
   one-point relative drags from arbitrary dial positions, Shift changes
   during a drag, integer and millisecond steps, invalid/empty/cancelled
   exact entry, and one committed edit after multiple typed characters.
   Use emath::Numeric for integer and floating parameter values; integer
   input rounds deliberately and marks changed only when the stored integer
   changes. Keep two explicitly distinguished accessibility nodes per knob:
   the named slider for adjustment and its named value field for text entry,
   as ordinary egui sliders already do. Test that both change the same value
   and announcements track the focused control, with no duplicate action.
   Feed changes continuously to the existing owners. For project parameters,
   integrate a knob drag with EditorHistory's existing Gesture mechanism so
   a multi-frame dial or numeric-readout drag records the pre-drag project once and one Undo/Redo
   restores its endpoints. End the gesture on release, focus/owner loss,
   document replacement or unrelated edit; do not coalesce unrelated edits.
   Modifier-only key events preserve a held pointer gesture, including in the
   app's keyboard-history dispatch; command keys still interrupt it.
   Patch drafts keep their existing save/reset semantics and live audition
   path. Verify project drag undo and draft live values with actual frames.
2. Toolbar: Repeat section -> LOOP switch, quantize recording -> SNAP 1/16
   switch; retain full existing accessible names. Rack: gain and pan knobs,
   MUTE switch; keep `track_mute_toggled` and existing gain/pan change paths.
   Keyboard: SUSTAIN switch. Keep file commands, track names, navigation and
   time/bar fields as conventional controls.
3. Mixer: PAN, SEND A, SEND B knobs; MUTE switch; lever styling for channel
   and master faders; return gain knobs. Keep pan/send bounds and actual
   gain units. Keep master level exact-entry access as well as the fader.
4. Synth Voice/Filter: oscillator amplitude, start/end frequency, detune,
   pulse width, unison detune, filter cutoff/resonance/envelope amount/key
   tracking ratio and all ADSR controls become wrapping knob clusters.
   Convert boolean options in Patch Lab to shared switches, with concise
   visible names and full accessible names. Move repeated polyphony
   explanation to hover text. Keep waveforms/modes, file selectors, sample
   region bounds, mapping tables and infrequently used numeric metadata
   conventional. Other existing modulation sliders can remain conventional
   where converting them would obscure matrix relationships.
5. Effects: all continuous effect sliders use knob rows (including integer
   bit depth/downsample if the shared helper supports Numeric); explicit
   seconds/Hz/dB labels. Beat sync becomes a switch. Preserve disabled delay
   time when synced, effect selection, ranges and all effect algorithms.
6. Pads: convert performance repeat and pad/bus mute/loop on/off options
   where present to the shared switch, preserving edit/undo callbacks.
   Keep the playable pads and sample editor geometry intact. Add focused
   caller regressions for pad loop installing its gate, pad/bus mute dirty
   and update signals, sample loop resetting direction, delay beat-sync
   creating/removing its timing option, and filter/unison option creation.
7. Document drag/fine adjustment and exact-entry behavior in README.md.

## Gates and evidence

All files are under midi-evil; engine/game checks do not apply. Since shared
native UI changes, run cargo fmt --all -- --check, cargo test --workspace,
cargo test --manifest-path compat/Cargo.toml --workspace, cargo clippy
--workspace --all-targets -- -D warnings, cargo clippy --manifest-path
compat/Cargo.toml --workspace --all-targets -- -D warnings, cargo build -p
midi-evil, and scripts/check_wasm.sh. Capture logs under this review subject.

New tests must drive actual egui event frames, not duplicate mapping math:
switch pointer/keyboard/AccessKit toggles; disabled controls; knob drag and
fine drag; arrows, Home/End, exact entry and accessibility value actions;
range endpoints including integer and zero/signed ranges; stable identity;
no changes from idle rendering. Add an app-level regression that Space on
the new toolbar switch toggles it without starting playback, and ensure
existing front-end accessibility/name tests stay green.
Use the existing Platform::Browser Harness and spoken-frame helpers for
whole-app Click and knob increment/decrement/set-value regressions. Assert
one mutation, correct final value, supported role/state wording and no
duplicate announcement through discarded/completed passes. Retain the
announcer's existing pass handling; do not invent a parallel input loop.

Planner visually inspects and exercises the real rebuilt application at
1440x900 and 900x600, with at least Song/rack, Mixer, Synth Voice/Filter and
Effects captured. Check wrapping, readable values, tab/focus behavior,
dragging, direct numeric entry, saved/dirty feedback and undo of channel
edits. Exercise Pads repeat/loop/mute and Keyboard sustain as well. Reach
and operate the bottom mixer/master controls at both sizes. Do not claim
physical MIDI or microphone coverage from UI checks.

Independent plan/code review: Kimi and Gemini for Codex-authored artifacts;
the planner is the visual review eye. Present findings with verified
accept/rebut recommendations to Jesse per the review skill. Do not assert
adjudication or commit before the required user decision. Any unresolved
work becomes a Studio Board issue via file-issue before reporting done.
