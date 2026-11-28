# Arcade controls review record

Jesse adjudicated the plan and implementation findings. Counts below reflect
those decisions, rather than treating a reviewer verdict as an instruction.
Times are review completion minus dispatch, in seconds.

| Artifact | Reviewer | Findings | Accepted / real | False scenario | Policy rebuttal | Notable catch, quoted | Seconds |
| --- | --- | ---: | ---: | ---: | ---: | --- | ---: |
| Plan | Kimi | 9 | 9 | 0 | 0 | “The channel container is capped at 560 points and has only horizontal scrolling” | 663.6 |
| Plan | Gemini | 7 | 4 | 1 | 2 | “undo history is polluted with dozens of intermediate drag states” | 138.2 |
| Implementation | Kimi | 1 | 1 | 0 | 0 | “pressing Enter then restores `0.9`, overwriting the newer edit” | 848.8 |
| Implementation | Gemini | 6 | 5 | 1 | 0 | “Every single frame of dragging the readout commits a separate project undo step” | 616.2 |
| Corrections | Kimi | 0 | 0 | 0 | 0 | “Mergeable.” | 389.5 |
| Corrections | Gemini | 4 | 1 | 1 | 2 | “negative zero” in compact value labels | 802.1 |
| Unchanged-value preservation | Kimi | 1 | 1 | 0 | 0 | “type `16.6`, and press Enter” leaves the original `17` | 175.8 |
| Unchanged-value preservation | Gemini | 3 | 1 | 1 | 1 | “Integer rounding causes context-dependent parse rejection on valid inputs” | 362.6 |

The plan decisions preserved native checkbox Space behavior and separately
named slider/value fields. Gemini's rack/channel geometry claim was incorrect.
All nine Kimi plan findings were accepted. Gemini's implementation claim that a
zero sample rate could enter Patch Lab was rebutted against the loader's
8000–192000 validation and existing malformed-patch regression.

Gemini correctly identified physical Shift key events in egui 0.35. The author
initially recalled older modifier behavior, checked the installed sources, and
corrected that assessment. A real app-frame test reproduced the split undo.
Readout-drag undo and stale mixer drafts were likewise reproduced before fixing.

## Earlier numbered decisions

Plan Kimi F1–F9 ACCEPT, respectively: preserve imported/range-shrinking values;
prevent duplicate browser actions; define numeric commit/cancel and raw units;
use stable owner IDs; fit/scroll compact mixer controls; retain caller side
effects; accumulate relative drags; specify fine steps; keep Checkbox semantics.

Plan Gemini: F1 REBUT (native focused-checkbox Space behavior); F2 ACCEPT
(continuous updates, one project undo per drag); F3 ACCEPT (supported native
rectangular faders); F4 REBUT (claimed rack/channel geometry was wrong);
F5 ACCEPT (safe transactional text); F6 REBUT (separately named slider and
value editor retain accessible exact entry); F7 ACCEPT (Numeric integer rounding).

Implementation Kimi F1 ACCEPT (stale fader draft overwrote a newer gain).
Implementation Gemini: F1 ACCEPT (physical Shift events split drag undo);
F2 ACCEPT (pin responsive Synth navigation); F3 ACCEPT (musical parameter
steps); F4 ACCEPT (numeric-readout drag undo); F5 REBUT (loader validation
prevents invalid sample rates); F6 ACCEPT (trim redundant display zeroes).

Implementation snapshot SHA-256:
`d256028201d685e0373cc405d81546c4aeaeda71361180eed54f0d4a97aa938b`.
Correction snapshot SHA-256:
`f2b94471015ac8778df04aed076c0b83240836715e64690e515db9231d2c11bd`.

Correction review was dispatched at 2026-11-28 06:28:22 UTC; preservation review
at 06:39:22 UTC. Code review used each vendor's read-only CLI through the
repository's request-review script; the author separately inspected the native
screens and every production hunk. Jesse approved the final decisions and
selected “Approve fixes and finalize (Recommended)”: apply the enumerated small
fixes, rerun verification, and settle without another review round.

## Final reviewer verdicts and adjudication

Correction Kimi: **Mergeable.**

Correction Gemini: **Mergeable after addressing F1 (aligning delay cycle minimum
bounds with the eighth-beat step grid).**

- F1 REBUT: 0.125 beat is a relative increment, not grid snapping. Preserve the
  approved 0.001–64 beat range and arbitrary exact values; raising the minimum
  would remove existing settings.
- F2 REBUT: compact idle 1/12-octave values may display 0.08, but focused entry
  retains full precision. Explicitly typing 0.08 intentionally requests 0.08.
- F3 ACCEPT: normalize an idle label exactly equal to -0 to 0, preserving the
  stored value and full-precision text editing.
- F4 REBUT: compact mode uses remaining editor height, not window height. The
  900x600 regression and screenshot exercise it. An additional actual-frame
  assertion opens Patch and activates Reset; the wide case has no Patch menu.

Preservation Kimi: **Mergeable after addressing F1.**

- F1 ACCEPT: the original integer 17 with range 0–16 rejected typed 16.6 because
  comparison rounded before clamping. The regression reproduced it. Compare
  parsed input with the canonical edit text before integer conversion; the
  changed decimal reaches the setter and becomes 16.

Preservation Gemini: **Do not merge: F1 causes silent precision loss when
focusing float controls and fails to prevent clamping for loaded out-of-range floats.**

- F1 REBUT: the claim assumes the abbreviated idle label seeds editing. The
  focused formatter already uses full Numeric precision. Actual frames for all
  cited values (1234.56, 0.7071, 120.333, 30000.05) preserved both value and
  unchanged state on focus loss and Enter before the final parser correction.
- F2 REBUT: confirming unchanged out-of-range text must preserve it under the
  approved contract. Entering a different value, End, or dragging still edits
  it; merely confirming is not an implicit request to clamp.
- F3 ACCEPT: changed decimals rounding to the old integer should reach normal
  conversion. The same comparison correction resolves this inconsistency.
  The cited in-range example already produced the correct value 4 and no
  visible error; Kimi's boundary example demonstrates the actual lost edit.

The final independently unreviewed production hunks are confined to
controls/readout.rs: canonical text comparison and negative-zero formatting.
Existing tests gained boundary/float/display assertions and compact menu Reset
coverage in controls/tests.rs and app/hardware_tests.rs. Jesse explicitly
approved these corrections and settlement; all required gates were rerun.
