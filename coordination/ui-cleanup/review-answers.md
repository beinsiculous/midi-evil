# What the reviewers said of the plan, and the answers

Two rounds, 2026-12-26. Reviewers: Codex and Kimi.

## Round 1, Codex
- F1 ACCEPT. The number of octaves now comes from the piano's width. The 820 mockup drew two octaves
  under a label for three; the label was wrong and is mended.
- F2 ACCEPT. 568x320 is worked out and drawn: a 44-point bar, no padding, gaps of 2, rows of 44.5.
- F3 PARTLY. The stuck note does not happen on rotation: both instruments let go of fingers when
  drawn elsewhere (`keyboard.rs` `touched.drawn_at`, `beats.rs` `drawn_at.replace`), and lost focus
  does the same. The plan's claim was too wide and now says what waits and what does not. A gate row
  turns the screen under a chord.
- F4 ACCEPT. The first touch size change waits until nothing is held.
- F5 ACCEPT. On a phone Note ▾ holds all six commands; the buttons beside it are named copies.
- F6 ACCEPT. A panel takes the view's place unless 600 points are left.
- F7 ACCEPT. TIMELINE or the pattern and SHARED is in sight at every size.
- F8 ACCEPT. Notes in the roll are a named exception with a rule for which note a finger takes.
- F9 ACCEPT. Thresholds are now one-way as a window grows, and a stepped test holds that.
- F10 ACCEPT. One order for where focus goes, with tests from each open panel and menu.
- F11 ACCEPT. The budget is in two halves; unused looks pass over.
- F12 MOSTLY REBUT. The page names its bundle by version, old bundles stay on the site, and both
  change in one commit, so a cached page keeps its own bundle. The plan now says so.
- F13 ACCEPT. A table says which batch each rule starts in.
- F14 ACCEPT. Long, alike and non-Latin names have a rule and fixtures.
- F15 ACCEPT. Each scroll area's last control is reached by Tab and by a finger, and pressed.

## Round 1, Kimi
- F1 ACCEPT. An instrument that stops being drawn lets go, whatever the reason; tested in a take.
- F2 ACCEPT, as Codex F4.
- F3 ACCEPT, as Codex F8.
- F4 ACCEPT. The catalogue is written by hand with the state each command needs.
- F5 ACCEPT. The limit is 432 points of editor height, and the mockups agree with it.
- F6 ACCEPT, as Codex F11.
- F7 ACCEPT. The gate build publishes where keys and pads were placed; no new Tab stops.
- F8 ACCEPT. The source guard covers text only.

## Round 2, Codex
- F1 ACCEPT. The room the pads need is stated; under it they shrink together. Rows with page insets.
- F2 ACCEPT. Touch strips are 160 wide, touch bars 54 and 48; overlapping touch areas fail the test.
- F3 ACCEPT. TIMELINE or SHARED is never cut; Zoom gives up its place under 380.
- F4 ACCEPT. Every drag ends, keeping its value, when the window changes size.
- F5 ACCEPT. What lets go is named by source; held letter keys no longer hold back a new form.
- F6 PARTLY. 44-point pads are promised where the main pointer is coarse. With a fine pointer the
  page keeps its lines and the pads shrink, all sixteen in sight.
- F7 ACCEPT. A touch piano is at least 110 high, tested through the real `key_at`.
- F8 ACCEPT. One rule for scroll or edit, by the control's own line.
- F9 ACCEPT. The Mixer's scrolling and what is where on a sideways phone are written down.
- F10 ACCEPT. Moved commands are pressed with two tracks of one name.
- F11 ACCEPT. The gate judges one frozen commit and bundle.
- F12 ACCEPT. Batch 9 lists what the page loads and tries both cached cases.
- F13 ACCEPT. The lane says when it did not draw everything.
- F14 ACCEPT. A form change waits for typing to end.
- F15 ACCEPT. Notes, the cursor's note and focus rings are computed at 3 to 1.

## Round 2, Kimi
- F1 ACCEPT. A copy goes only in the batch that builds its home.
- F2 ACCEPT. Page rows grow and wrap; checked at 100%, 125% and 200%.
- F3 ACCEPT, as Codex F13.
- F4 ACCEPT. Going back keeps v12's folder; batch 9 checks the rest.
- F5 ACCEPT. Synth joins batch 5 and every view joins batch 8.

## Batch 1, code review

Codex and Kimi, first round. Kimi's file says what Codex's says, which was already in the folder,
so it is not counted as a second reading.
- F1 ACCEPT. The selected part looks at its notes before the track's own do.
- F2 ACCEPT. Parts past the 500 drawn in detail count as notes not drawn.

Kimi alone, on the mended code.
- F1 ACCEPT. The new warning asks only whether a pattern holds notes, never reads through them.
- F2 ACCEPT. A part of an empty pattern takes no room from the track's own notes.
- F3 REBUT. In a lane that has used all its looks, a part too short to reach any of its notes can
  bring up the line. Being sure would take the looks the lane has run out of; the code says so.

## Batch 2, code review

Codex and Kimi, each in a folder of its own.
- Codex F1 ACCEPT. The pads' focus ring has a dark line inside the light one.
- Codex F2 ACCEPT. Parts have opaque faces, painted before anything seen on them.
- Kimi: no findings.

## Batch 3, code review

Codex and Kimi, each in a folder of its own. Codex, first round.
- F1 ACCEPT. A press that the window changed size under moves nothing until it is over: faders,
  knobs, rails, XY pads, notes, the marquee, lanes, parts, the ruler and Zoom. Before the mend a
  turned screen took a fader from 40 to 84.
- F2 ACCEPT. A touch egui is told of itself counts as a finger.
- F3 ACCEPT. The catalogue has inserts, a full patch, a take, a control lane and the library, in a
  wide window and in the narrowest.
- F4 ACCEPT. The first frame of a finger's sizes is drawn in them.

Codex, second round, over the mends.
- F1 ACCEPT. A new press right after the one that was cut is a press of its own. A second button
  beside a held one is not.
- F2 ACCEPT. A drag that begins on the frame of the resize takes hold of nothing, in the roll, the
  lane and the song.
- F3 ACCEPT. A native tap that begins and ends in one frame counts as a finger.
- F4 ACCEPT. A double click that was cut resets no XY pad and opens no drum pad's page.
- F5 ACCEPT. The catalogue has the fields, sliders and lists too: Zoom, a lane's chosen point, a
  part's start and name, inserts, the full patch, the pads and the buses.

Kimi, first round.
- F1 REBUT the overlap, ACCEPT the number. The row grows with what is in it: measured with touch,
  Center ends 17 points or more above the piano's row, before the mend as well as after. The room
  the deck counted on was too small all the same, so the XY pads took more than their share; it is
  now counted from the touch sizes, and the piano comes 30 points higher at 1440x1100. A test
  holds the two apart.
- F2 REBUT. The test passes. `add_sized` gives the least size, and a button grows to the touch
  height; the test reads the bounds that were drawn, not the sizes asked for.
- F3 ACCEPT. The gate's header says 374 controls, 187 in each browser.
