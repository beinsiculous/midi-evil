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

## Batch 4, code review

Codex and Kimi, each in a folder of its own. Codex, first round.
- F1 ACCEPT. An Escape that closed a panel does nothing more while it is held, in any view, and the
  focus stays on the panel's button.
- F2 ACCEPT. A view asked for by its tab, by a double click in the rack or by Start composing takes
  the place of a panel that covers it. A panel beside the view stays.
- F3 ACCEPT. The MIDI input's name is cut short in the bars and the panel, and said whole.
- F4 ACCEPT. For a finger the readout and the song's name stand side by side, each as high as the
  box, and the test no longer excuses the two.

Kimi, first round.
- F1 ACCEPT. A panel that comes over a view or leaves it ends the press there is, as a window that
  changes size does, so a mouse held all the while strikes nothing again.
- F2 ACCEPT. The native gate's rows use the new homes, and it is run for this batch.
- F3 ACCEPT. The Escape that ends a field's edit ends its frame, so the next is the panel's.
- F4 ACCEPT. A rename is said when its field is left or is no longer drawn.

Codex, second round.
- F1 ACCEPT. An Escape that ended a field's edit does nothing more while it is held, as one that
  closed the panel does. Tested from both panels, over the Keyboard and the Pads.
- F2 ACCEPT. When a panel comes over the view or leaves it, a focus whose control went goes to the
  button that closes the panel. The panel's own controls keep theirs, being the same in both places.
- F3 ACCEPT. Beside an open panel each Escape ends its frame, so a second one is the instrument's.
- F4 ACCEPT. The whole height of the readout's box takes a finger. The clock and SAVED were text to
  select, which took the press as well. Tested by presses near both edges.
- F5 ACCEPT. The wide bar for a finger says how many events the take holds.

Kimi, second round.
- F1 ACCEPT. A panel that comes beside the view, leaves, or changes for the other ends the press
  there is, as one over the view does. The test failed with key 51 struck under a still mouse.
- F2 REBUT. A mouse that held the wheel does not have it again: egui lets go of a control that is
  not drawn, and the wheel's bend stays centered. A test holds this, for the mouse kept down,
  moved, and let go after a device has bent.
- F3 ACCEPT. Only the repeats of the held Escape are taken, and its release ends that.
- F4 ACCEPT. The same as Codex's F5.

Codex, third round.
- F1 REBUT. The new files were left out of the diff that was sent, not out of the batch. The round
  was run again with them in it.
- F2 ACCEPT. A press let go in the very frame a panel comes or goes is ended too. The test failed
  with the pad at 0 where the finger had left it at 60.

Codex, fourth round, with every file.
- F1 REBUT. The rail heeds the ended press already, in the drag and in its release. A test now holds
  it, and passed before anything was changed.
- F2 ACCEPT. A press and release within the frame a panel comes strikes no pad and chooses none.
- F3 ACCEPT. A held Escape gives the focus back to where it was moved since, not to the button.

## Batch 5, code review

Codex and Kimi, each in a folder of its own. Codex, first round.
- F1 ACCEPT. The desktop's own touches choose too, and a mouse still moves a slot at once. Tested
  with egui's touches alone, and with a mouse after them.
- F2 ACCEPT. The sliders stand beside a pad only where that leaves the pad 110 points; elsewhere
  they are under it and the deck scrolls. Tested from 600 to 900 wide.
- F3 ACCEPT. The press is followed event by event, so a flick that is over within one frame, or
  comes down and lifts within one, moves or scrolls as a slow one does.
- F4 ACCEPT. The strips are brought into sight up and down as well as sideways.
- F5 ACCEPT. For a finger the piano draws as many whole octaves as leave a white key 44 points
  wide, and the octave buttons reach the rest, as the plan says. It is 124 points high at least, so
  that 44 of a white key are clear of the black ones. A test reads the played keys from 320 to 940.

Kimi, first round.
- F1 ACCEPT. The same as Codex's F2.
- F2 REBUT. The Velocity rail stands in a row that does not scroll, and a drag across a bar that
  stays put scrolls nothing in any view. The value is safe, which is what the choice is for.
- F3 ACCEPT. The same as Codex's F5.
- F4 ACCEPT. A track chosen again in the rack brings its strip back.

Codex, second round, on the mends.
- F1 REBUT at first, and wrongly: see the third round.
- F2 ACCEPT. A press that scrolled is no click, however egui counts it. The test failed with the gain
  at 0.5 where it had been 0.8.
- F3 ACCEPT. A press whose slot was not drawn in the frame before is forgotten, since its lift may
  have gone unheard. The test failed with the gain at 0.44.

Codex, third round.
- F1 ACCEPT. egui keeps the drag of a finger the system took away until the button comes up, and that
  moved the fader. A cancelled touch now ends the press there is for the whole window, as a window
  that changes size does. The test failed with the gain at 0.26 where it had been 0.8.
- F2 ACCEPT. A press that scrolled is no click, whatever comes down after it in the same frame.

## Batch 6, code review

Codex and Kimi, each in a folder of its own. Kimi's first three findings came after Codex's and are
nearly word for word the same, so they count as one reviewer's. Codex, first round.
- F1 ACCEPT. A note taken from above or below keeps that distance, so a level drag keeps its pitch.
  The test failed with the note a semitone up.
- F2 ACCEPT. An end taken from beside it moves as far as the finger does.
- F3 ACCEPT. A finger takes only a note that is in sight. The test failed with a note under the
  ruler moved.
- F4 ACCEPT. The test moves the grid under the drag again, and says so.

Kimi, first round.
- F1 to F3 ACCEPT, as Codex's. A note taken from before its start keeps that distance too.
- F4 ACCEPT. The focus goes with a control that folds into a menu, and to the same control when it
  comes out, though the form is the same. The test failed with nothing focused.
- F5 REBUT at first, and wrongly: see the second round.
- F6 ACCEPT. An edit from the note bar says in the status what it changed, as one in the roll does.
- F7 ACCEPT. The same as Codex's F4.

Codex and Kimi, second round, on the mends. Kimi's three were three of Codex's four.
- F1 ACCEPT. The focus is moved only if it is still on the control that folded. Going to another view
  and back at another width took it from Play. The test failed so.
- F2 ACCEPT. A resize counts from where the note ends, not from where a very short one is drawn to.
  The test failed with 480 ticks where the finger had gone 360.
- F3 ACCEPT. A note that only touches the edge of what is in sight is hidden.
- F4 ACCEPT. A key or a screen reader's press on Copy is no click outside, and left the Transpose
  menu open. It closes now.
- Found while mending: a control that folded away comes back with the focus, and not the first of its
  row.

Codex, third round.
- F1 ACCEPT. A row reaches one point further than the note drawn in it, and there a hidden note was
  hit directly. It has to be in sight as well. The test failed half a point under the ruler.

## Batch 7, code review

Codex and Kimi, each in a folder of its own. Codex, first round.
- F1 ACCEPT. egui makes a hover text the control's description, so the switches kept their own name
  as one, and a rail sets its own on both halves. A description that only repeats the name now gives
  way to the help, and a rail is given its help itself. The test covers Sustain, and both halves of
  the patch's bend range, on the desktop and in the browser.
- F2 ACCEPT. A device's choice is called "Pads, MIDI input". The fixture is called Pads again, and a
  test chooses it with the Pads tab in sight.
- F3 ACCEPT. The button says what a press does: cancel what is being made, end the take, stop the
  song, or render and play it.
- F4 ACCEPT. The rack's mark for a muted track is before the name, which is cut short after it.
- F5 ACCEPT. The letters on the sample's picture are explained in words under it.

Kimi, first round.
- F1 ACCEPT. The gate's patterns for a sentence with counts waited for "1 tracks". Those of the
  exports, the takes and the recovered drafts take one or more. This would have failed only in the
  browser gate.
- F2 ACCEPT. The walk of every control asks for the tabs by the names they have now.
- F3 ACCEPT, as Codex's F1.
- F4 REBUT. The heading and the label it quotes are gone since batch 6: the roll's toolbar cuts the
  name short in `piano_roll/toolbar.rs`. The review read another checkout of this repository.
- F5 REBUT for the button, which went in batch 6 for the same reason. ACCEPT for what it led to: the
  Keyboard notes still called the view "Song (the arranger)", and its description the arranger.
- F6 ACCEPT. The rack counts bends, pressure events and controller events by the one rule.

Codex, second round, on the mends.
- F1 ACCEPT. Six more places in the MIDI rows chose the device by its old name. The name now has one
  home there.
- F2 ACCEPT. The test looks for the heading as a whole line, and for how the description ends.

Kimi, second round, on the mends.
- F1 and F3 ACCEPT, as Codex's.
- F2 REBUT. The sample's picture is painted and has no node of its own, so it never had a description
  to lose. The words under it are a node, and "About this sample" reads all the picture shows.

## Batch 8, code review

Codex and Kimi, each in a folder of its own. Codex, first round, with pictures.
- F1 ACCEPT. Every menu is held to the screen and scrolls. The test opens five on the lowest phone
  and brings the last item of each into sight.
- F2 ACCEPT. A phone's form always has the roll's operations in the Edit menu, however wide it is.
  The list of commands is walked at 1200 by 400 as well.
- F3 ACCEPT. Each view's tab has an id of its own, the same in every form, and gives the focus to the
  list it goes into. Turning a phone now counts as a change of form for the focus too: the test
  failed with nothing focused.
- F4 ACCEPT. A phone's Automation panel scrolls.
- F5 ACCEPT. The octaves are counted from the width the piano has. A test reads the keys at every
  fourth width from 520 to 1096.

Kimi, first round.
- F1 ACCEPT. The desktop's recovery window scrolls on a small screen, as the browser's does.
- F2 ACCEPT. Escape closes a panel over the view from a control of the bars too.
- F3 ACCEPT. A part that goes by a command of its own menu leaves the focus on the song.
- F4 REBUT. The height given is the most the window may have. egui makes a window that cannot be
  resized as high as what it holds. A test now holds it under 620 points at 1440 by 900.

Codex, second round, on the mends.
- F1 ACCEPT. A press on the bar that scrolls a menu closed the menu. A menu of commands is closed by
  its commands, by a press outside it and by Escape. The test failed with the menu gone.
- F2 ACCEPT, with Kimi's.
- F3 ACCEPT. The test goes to the real last item of each menu, by a press on its bar, and reads it
  against the menu's own edges.

Kimi, second round, on the mends.
- F1 ACCEPT. Deleting or merging a part from its menu closes the menu and gives the focus to the song,
  whether or not another part is chosen after it, and no other command does. The test deletes two.

Codex, third round.
- F1 ACCEPT. With a real press the song let go of the focus it had just been given. It is given after
  the song is drawn. The test presses with a pointer, and failed with nothing focused.
- F2 ACCEPT. The test merges a part from the menu as well.

Found while putting the bundle on the site, after the reviews: at 1280 by 720 Full description left the
editor there under 432 pixels, so a desktop took a phone's form. The description gives up lines before
that now, on both pages, and the browser row measures it at that size.

Found by the whole browser gate, all of them in the probes: the rows that click the Project menu and Play
aimed where those buttons used to be, and the control that swallows a track's choice looked for the
track's name with two spaces where it has three, so it stopped nothing.

Last round, on what changed after the third.
- Codex F1 and Kimi F1 ACCEPT. Full description still changed the form at 900 by 600, and at 1280 by
  720 with the Keyboard notes open. The floor guessed from the window's height is gone: the notes and
  the description give up their room before the editor does. The browser row has both sizes, and one of
  a phone on its side, where the editor kept 64 pixels and now keeps 150.
- Codex F2 ACCEPT. The test deletes the last part too, by the pointer and by the keyboard.

The site's page (insiculous_web), Codex and Kimi.
- Codex F1 REBUT. The lines under the editor are hidden on a phone by Jesse's own decision on the
  plan. They stay the editor's description, and Full description shows them to whoever has a keyboard.
- Codex F2 and Kimi F1 ACCEPT. With large text the header's link takes a row of its own.
- Codex F3 ACCEPT, with the last round's.
- Codex F4 and Kimi F2 ACCEPT. Both pages keep clear of the notch and the home bar at every size.
- Codex F5 and Kimi F3 ACCEPT. The site's check presses at the middle of each button, looks for any
  that meet, opens Full description, and has a phone and a tablet with insets and three larger text
  sizes. With the old faults put back it fails.

Found by the site's browser rows after those mends: at 320 by 568 with twice the text, Leave the editor
was a third out of the window in Firefox, which does not scroll to a button that is in sight in part. The
editor and the buttons are a little lower there now. The page group has a time limit of its own, for the
three sizes its row gained.
