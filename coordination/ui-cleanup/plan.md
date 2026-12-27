# MIDI Evil UI cleanup

Part: MIDI Evil. Milestone "MIDI Evil UI Cleanup": #116 to #123, then #114.
Branch `ui-cleanup`, cut from `jesse` at `f6b9c12`. Builder: Claude Opus. Code review: Codex for a
batch with a screen in it, and Kimi or DeepSeek for every batch.
Reviewed twice by Codex and by Kimi (DeepSeek has no credit). The answers are in `review-answers.md`.
Status: **approved by Jesse on 2026-12-26, with yes to all five decisions in section 9.** Building.

**The aim.** MIDI Evil feels calm and roomy on a desktop, a tablet and a phone, and what a person
came to play or edit is the biggest thing on every screen.

**Kept.** The arcade look, Dr. Maxwell, the purple, ivory and red. Every keyboard path, spoken name
and focus rule, except the names this plan lists. No browser shortcut is taken over. Song files,
sound and exports do not change. One codebase and no separate mobile build.

**Not in scope.** New musical features (#13, #14, #15) and the phone app (#124).

## Today, and what it becomes

Today's pictures are the site's bundle v11 in Chromium with the Bach invention open. The new ones
are the finished application in the bundle's own page, with the same song. They took the place of the
mockups this plan was approved on, which `mockups/mockups.mjs` still draws.

| Size | Today | New |
| --- | --- | --- |
| 1440x900 | ![today](pictures/today-1440x900.webp) | ![new](pictures/new-1440x900.webp) |
| 1280x720 | ![today](pictures/today-1280x720.webp) | ![new](pictures/new-1280x720.webp) |
| 820x1180 | ![today](pictures/today-820x1180.webp) | ![new](pictures/new-820x1180.webp) |
| 390x664 | ![today](pictures/today-390x664.webp) | ![new](pictures/new-390x664.webp) |
| 664x390 | ![today](pictures/today-664x390.webp) | ![new](pictures/new-664x390.webp) |
| 1920x1080 | ![today](pictures/today-1920x1080.webp) | ![new](pictures/new-1920x1080.webp) |
| 900x600 | ![today](pictures/today-900x600.webp) | ![new](pictures/new-900x600.webp) |
| 1180x820 | not photographed | ![new](pictures/new-1180x820.webp) |
| 320x568 | not photographed | ![new](pictures/new-320x568.webp) |
| 568x320 | not photographed | ![new](pictures/new-568x320.webp) |

| Measure | Today | New |
| --- | --- | --- |
| Bars above a view, wide | 236 points | 96 (102 with touch); the limit is 112 |
| Semitones in the roll, 1280x720 | 4 | 13; the limit is 12 |
| Piano in Keyboard, 1280x720 | none | whole keys, 172 points high |
| Fader, meter and Mute, 1280x720 | out of sight | on every strip |
| Anything of the view at 390x664 | none | yes, in all six views |

## 1. One place decides the layout (#116)

A new module, `layout.rs`:

```rust
pub enum Form { Wide, Compact, Phone }
pub struct Layout { pub form: Form, pub touch: bool, pub sideways: bool }
/// `space` is what is left after the safe-area insets.
pub fn pick(space: Vec2, touch: bool) -> Layout
```

| Form | When |
| --- | --- |
| Phone | narrower than 600 points, or shorter than 432 |
| Wide | at least 1120 wide, and not a Phone |
| Compact | everything else |

`sideways` is a Phone shorter than 432. The numbers are the space the editor is given, not the
window's. 432 puts every phone on its side in Phone, also in a later app with no page around it, and
leaves the desktop's smallest window (438 inside the site's page, 600 alone) in Compact.

**The page and the editor cannot disagree back and forth.** The page's own phone form ends at 599
wide or 480 high, and gives the editor 70 points more. On either side of 480 high the editor has 388
or 319 points, so it is a sideways Phone on both. It becomes Compact only from a window 594 high.
Tests step a window through every height from 300 to 700, up and down, and allow one change.

Every view asks for this value. The eight width checks go in batch 3, and the height check in
`patch_toolbar.rs` in batch 5, which gives Synth its one row: until then it chooses between two
arrangements that hold the focus differently. A view may still divide the room it was given, such as
the piano's height; it may not choose a different arrangement from a number of its own.

- **It never asks for the platform.** `platform.rs` goes on saying what a build can do. A test reads
  `layout.rs` and fails if it names `platform`.
- **Insets** come from egui's own `RawInput::safe_area_insets`, which `content_rect` already takes
  off. No platform supplies them today, so they are zero. The root panels are laid inside
  `content_rect`, and a test feeds insets in and checks that nothing is drawn under them.
- **Touch** is true from the first finger egui reports, and from the start where the front end says
  the main pointer is coarse (the browser's `pointer: coarse`). It stays true for the session.
- **Nothing the application decides moves under a hand.** A new form *and* the first change to touch
  sizes both wait until no finger or pointer
  button is down and no text field is being typed in. So a half-typed name is safe, and a phone's
  on-screen keyboard cannot change the form. A held letter key or MIDI note does not hold it back. So the first tap on a
  laptop's touch screen lands on the control it aimed at.
- **A window that is resized or turned is not ours to delay.** The piano and the pads already let go
  of every finger when they are drawn somewhere else, and a finger must lift before it plays again
  (`touched.drawn_at`, `drawn_at.replace`). That is kept, and gets a gate row: hold a chord, turn the
  screen, and check every note on has one note off.
- **An instrument that stops being drawn lets go.** Today that is tied to changing the view. It
  becomes one rule for the piano and one for the pads: drawn last frame and not this one, for any
  reason, lets go of what fingers and the mouse hold. XY & bend changes the keys' rectangle, which
  lets go too. Letter keys, MIDI notes and Sustain are not on the screen and go on as they do today. It covers Track, More, XY & bend and
  Bank and controls. Rows hold a note with one finger, open each with another, and check the sound
  ends and a take keeps the right length.
- **A drag in progress ends when the window changes size**, and keeps the value it had. That is one
  call at the start of the frame, for faders, knobs, rails, XY pads, notes and marquees alike, so a
  still finger never changes a value because the screen turned.
- **Scroll or edit.** The first 8 points of a finger's drag decide. A rail or fader takes a drag
  along its own line, and a drag across it scrolls. A knob and an XY pad take every drag. Names,
  captions, meters and gaps always scroll. A value never moves before the choice is made.
- **Focus across a change.** Menus and panels close first. Then the first of these that is drawn
  takes the focus: the same control by its id, the button that opened its panel or menu, the
  current view's tab or list. Its name is announced. Tests change the form with each panel and menu
  open and check the name heard and the next Tab stop.
- **Touch sizes.** With touch, `theme.rs` sets the interaction size to 44 points, and custom
  controls (rocker, knob, rail, fader handle) take their hit area from the same value. A test walks
  each view's widgets in each form with touch on, and fails on a clickable rectangle under 44 by 44,
  or on two that overlap.
  Two things are painted content and not controls, and are the named exceptions:
  - *Black piano keys*, about 28 to 34 wide between 44-point white keys, as on every phone piano.
    Below the black keys each white key keeps 44 by 44 to itself, so a touch piano is at least 110
    high or is not drawn. The test asks the real `key_at`.
  - *Notes in the roll.* A row is 18 points, or 12 semitones would not fit. A finger takes the note
    under it, else the nearest note within 22 points. It resizes only a note that is already the
    cursor's, by the nearer end, and an end never reaches past the note's middle. The note bar's
    44-point buttons do every one of these edits too. Tests cover tight neighbours, very short notes
    and chords at the smallest zoom. The mouse keeps its 4 points.
- **Hover.** The 60 hover texts stay as extras. Each is checked against a list: whatever it says
  must also be a visible label, a spoken description or a line in the Keyboard notes.

## 2. The bars (#117)

**Wide: two rows, 54 and 42 points** (54 and 48 with touch).

1. Dr. Maxwell and MIDI EVIL, Project, Save, Play, Record, the readout (state, position, clock,
   song name, saved or not), Tempo, Meter, Loop, Start bar, Loop end.
2. The six view tabs, then Snap, MIDI input and its refresh, Undo, Redo.

The section sentence ("BARS 1–2", "PLAY THROUGH TAIL") and take events join the readout's first
line. DR. MAXWELL'S STUDIO moves to About. As built, a field's caption is inside it at the top, so
the bars hold them all at 1120; and the sample rate, which nothing in the bars changes, is told in
the Mixer beside the control that sets it.

**Compact: three rows.** Project, Save, Play, Record, readout, Undo, Redo; the six tabs; then the
track button, the sound's three buttons, Tempo and **More**. They are 52 points each with touch and
36 without.

**Phone, upright: three rows of 48.** Play, Record, position, Undo, More; Keyboard, Pads and
**Workstation ▾**, which lists the other four views and shows the one chosen; then track and sound.
**Phone, sideways: one row**, with all six views in one list. Below 620 wide the sound buttons are
in the track panel only.

**Two panels open from the bars:** *Track* (the rack) and *More* (what the form leaves off the bars:
song's name, meter, loop, section, snap, MIDI input, and on a phone tempo, Redo and the Project
commands). A
panel pushes the view aside where at least 600 points are left for it, and otherwise takes the
view's place, so an open panel never squeezes a view. One is open at a time.
It is a panel, not a window, so nothing is modal: F6 reaches it, Escape or its button closes it,
and focus returns to the button that opened it. Closing one never stops a playing song.

## 3. One home for each command (#118)

| Command | Home | What goes |
| --- | --- | --- |
| Add a track | rack, **+ Add track ▾** (synth or kit) | `+`, `+KIT`, `+ Track` |
| Choose the track | rack | the sound bar's list |
| Sound library | the sound's name button | Browse sounds… |
| Previous and next sound | beside the name | nothing |
| Load files… | rack, under the sound | the sound bar's copy |
| Exports | Project menu, with the Export row's fuller set | Export toggle and its row |
| Save | Project menu | nothing, see below |
| Gain, pan, mute | rack; in Mixer, the strip only | the rack's three while Mixer is shown |
| Synth's pages, Mixer, Automation | the tabs; Automation's own toggle in the roll | the rack's shortcut buttons |
| Edit and save the Keyboard's sound | the SYNTH tab | the Keyboard's Edit / save synth patch |
| Song from the roll | the SONG tab | the roll's Arranger button |
| Delete note | the note bar | the inspector's second Delete |

The sound's three buttons are in the rack in Wide and in the bar otherwise, drawn by one function.

**Copies that stay, and why**

- **Save's disk button.** It is the one command whose loss costs work, and it shows unsaved changes.
- **A Mixer strip's name chooses its track.** The inserts below belong to the chosen strip, and
  walking to the rack for each would break the desk.
- **Dr. Maxwell opens About**, as does the Project menu. The mascot costs no extra room, and a
  menu line is what a screen reader user will find.
- **Song's Edit timeline** also opens the roll, for the lane under the cursor. It is the button
  twin of a double-click.

**A test holds the list.** The catalogue of commands is written by hand, from the code as it is
before anything moves and not from what a screen happens to show. Each entry has its name, view,
platform and the state it needs: something copied, a selection, a synth or a kit track, a
recording, an unsaved song. For each form the test sets that state, opens every menu and panel, and
checks that the command is found once, or is on the list above. Repeated controls, such as a strip's
Mute, are counted by track number and not by name, since two tracks may share one.

**A moved command must still act on the right thing.** Each one that edits or exports is pressed in
its new place with two tracks of the same name, the second chosen, and the test checks that the
second changed and the first did not.

## 4. The views (#119, #120, #121)

No view has a title row: the tab above it says its name. The view's spoken region keeps the name.

- **Song.** A track's own notes are marked in its lane by the rule the parts use, before the parts
  and under them. The lane's one limit of 50,000 notes looked at stays, in two
  halves: 25,000 for the track's own notes and 25,000 for its parts, the selected one first. What
  one half leaves the other may use, so neither spends the other's. A note out of sight costs its
  look, since a list may be out of order. A lane that reaches its limit says so under its name, "Not
  all notes drawn", so a gap is never mistaken for silence. Tests sit on both limits, with and without a selected part.
- **Piano roll.** One row: Zoom, Add, Select all, Add to selection, then Quantize, Transpose ▾,
  Clean overlaps, Copy, Paste, then the name of what is being edited, and Automation. That name says
  TIMELINE or the pattern and that it is shared.
  A **note bar** under the grid holds Mark, Earlier, Later, Shorter, Longer and Delete, then the
  cursor note's Pitch, Velocity, Start and Length. **In Wide and Compact these buttons never
  disappear.** With nothing selected they are refused with their reason, as today, so focus is never dropped. The
  hint line takes the fields' place while there is no note, and otherwise its count joins the bar.
  In Compact and Phone the middle group is an **Edit ▾** menu.
  **Note ▾** holds the four fields, and on a phone all six commands too. Beside it a phone shows
  Delete and as many of Earlier, Later, Shorter and Longer as fit; Mark is in Note ▾ only. Those are
  copies that stay: a finger placing a note presses them again and again.
  On a phone held sideways there is no note bar: Note ▾ and Delete join the toolbar, which gives the
  notes that row. Song's part controls fold the same way.
  What is edited is in sight at every size: TIMELINE or SHARED is never cut, and a pattern's name
  beside it is cut first. Under 380 wide Zoom moves into Edit ▾ to make the room.
- **Mixer.** Each strip is 140 wide, 160 with touch so that three 44-point knobs stand apart: name, fader with its meters, value and level, Mute, Levels,
  then Pan and the two sends as one row of knobs. The fader takes what height is left and never
  less than 64. Inserts and sends sit below, with their headings in sight at 1280x720, and scroll
  into view. The title and its sentence go.
  The strips scroll sideways and the view scrolls down. Choosing a track in the rack brings its
  strip into view. On a phone held sideways the strip shows name, fader, meters, value and Mute, and
  Levels, Pan and the sends are under them. Tests visit the first, a middle, the last and the
  Output strip of an eleven-track song.
- **Synth.** One row: Patch ▾, Compare, Save & assign…, then the five pages. The small piano's
  controls always stay. Its keys are drawn when the view is at least 440 points high, so the
  sound's own controls keep the larger share.
- **Keyboard.** One row of controls, the performance deck, then the piano. The piano is given its
  height first: at least 170 points in Wide. In a short view each XY pad's sliders sit beside it.
- **Pads.** PLAY, EDIT PAD, OUTPUT and Silence all in one row, controls at the left, pads in all the
  rest. A pad's number is at its top and its name at its foot, on two lines if it must be.
- **Rack.** It scrolls as a whole when short, and the track list keeps at least two rows. At
  1440x900 and 1280x720 with two tracks everything down to PERFORMANCE is in sight.

## 5. The phone (#114)

**The whole workstation is offered, and the phone opens on Keyboard.** There is no separate playing
mode to enter or leave: Keyboard and Pads have their own buttons and Workstation ▾ is the way to
the other four views.

- **Keyboard.** With touch, as many whole octaves as fit with white keys at least 44 wide,
  up to three: one at 320 and 390 upright and at 568 sideways, two at 664 and on an upright tablet.
  The octave buttons reach the rest and the range is written beside them. The letter keys play the
  notes they play today, drawn or not. Octave,
  Sustain, velocity and All notes off are above the keys. **XY & bend** swaps the keys' upper half
  for the performance deck.
- **Pads.** All sixteen, four by four, at least 44 by 44. The tightest is 568x320: 228 points for
  the editor, less a 44-point bar, leaves 184, which is four rows of 44.5 and gaps of 2. There the
  bar drops its padding and the pads theirs. Phones with a home bar are at least 375 high on their
  side and keep 218 after it. With less room than 226 for the editor, or enlarged page text, the pads
  shrink together and all sixteen stay in sight. **Bank and controls** swaps the pads for
  their controls.
- **Several fingers** already work (#115) and are kept: each new arrangement is driven with chords
  in the browser gate's finger rows.
- **Windows.** The welcome window, Keyboard notes, library, questions and dialogs are held to the
  content area less 8 points and scroll inside. Their buttons wrap.

**The page around the editor** has a phone form too, chosen in CSS at 599 wide or 480 high: a
44-point header that carries the Accessibility link, no footer, no side padding, and one 44-point
row under the canvas with Leave the editor, Full description and Notes. It takes 92 points instead
of 162. At larger text sizes its rows grow and wrap and the canvas gives up the room, down to
today's least height, after which the page scrolls as it does now. Checked at 100%, 125% and 200%,
upright and sideways, with page insets of 0 and of 21 and 47 points. The page uses `viewport-fit=cover` with `env(safe-area-inset-*)` as its own padding, so the
canvas is never under a notch and the editor's insets stay zero there.

**The current element's two or four lines** are hidden from sight in that form only when the main
pointer is coarse. The text remains the canvas's description and Full description still opens it.
A person zoomed in on a desktop has a fine pointer and keeps the lines.

`index.html` in this repository and `play.astro` on the site change together, and
`keyboard-check.mjs` there gets the new sizes.

**Page and bundle go out together.** `play.astro` names its bundle by version, and the new CSS and
the change to v12 are one commit on the site. Older bundles keep their folders, so a page still in
a cache goes on using v11. Going back is reverting the page and leaving v12's
folder in place, for pages cached from the new site. Batch 9 lists everything the page loads and
checks that each address is versioned or hashed, and tries an old page on the new site and the new
page after going back.

**As built, where it differs from the above.**

- On its side the narrowest phone (568 by 320) shows a strip's name, fader and number, and Mute needs
  a scroll. From 664 by 390 it is in sight.
- In a view lower than 320 points, as at 320 by 568, velocity is on the deck with XY & bend, and its
  row is the keys'. At that size the deck takes the keys' place whole instead of half of it.
- The keys reach 6 points into the view's side margins, which is what gives 320 wide its seven keys
  of 44.
- On its side the bar has the sound's buttons from 720 wide, and below that they are in the Track
  panel. The Synth's keyboard controls are behind one button, Keys, at the end of its toolbar.
- A pad on its side is 44 high with gaps of 1, not 2.
- With Full description open the editor keeps 230 pixels upright, where its bars are 144, and 150 on
  its side.
- What a picture showed only then: a bar's height counts the lines around it, so every bar was 3
  points too low for its own buttons, in Wide with a finger too.
- Two rules the browser rows asked for, everywhere and not only on a phone: Escape out of a menu
  leaves the focus on the menu's button, and Escape closes a panel that is over the view wherever the
  focus is.

**#114 stays open** until Jesse has tried a real phone. If touch screen readers turn out not to
work, that is recorded there, not claimed.

## 6. Colour, type, switches and words (#122, #123)

**Colour.** Computed from `theme.rs`:

| Colour | background | panel | raised |
| --- | --- | --- | --- |
| RED today | 4.48 | 4.08 | 3.57 |
| RED_TEXT (238, 112, 126), new | 6.47 | 5.89 | 5.16 |
| MUTED | 6.93 | 6.31 | 5.52 |
| PURPLE | 5.90 | 5.38 | 4.71 |
| BORDER today | 1.73 | 1.58 | 1.38 |
| CONTROL_OUTLINE (124, 110, 138), new | 3.97 | 3.62 | 3.17 |

- RED stays for shapes, notes and outlines. RED_TEXT is for words, and `text_color` gives a
  palette colour as words are written in it. INK is for words on a note, a lit pad or a held key.
- On hovered, pressed and selected surfaces only TEXT and IVORY are used for words, since MUTED
  falls to 4.46 there.
- **The decision #122 asks for:** a button is known by its words, so its border may stay faint.
  Text fields, switches, knobs, sliders and XY pads are known only by their outline, so those take
  CONTROL_OUTLINE.
- A unit test lists every text colour with each surface it is used on, and every outline, and
  computes 4.5 and 3. A second test reads the sources and fails where RED, BORDER or
  `track_color` is given to text. Painted keys, notes and lanes are outside that
  second one; the first computes 3 to 1 for notes, the cursor's note and focus rings on each lane and
  roll row.

**Type.** Four sizes in `theme.rs`: CAPTION 11, BODY 13, TITLE 16, DISPLAY 21. Nothing is under 11.
A test reads the sources and fails on a size written as a number elsewhere.

**Switches.** Off is a hollow, dim handle at the left and the word OFF. On is a filled ivory handle
at the right, an ivory frame and the word ON. Place, fill and word each say it without colour.

**Names.** One each, on the tab, in the region's name, in speech and in the Keyboard notes: SONG,
PIANO ROLL, MIXER, SYNTH, KEYBOARD, PADS. "Arranger", "Mixing desk", "EVIL KEYS" and "EVIL BEATS"
go from headings and speech. Dr. Maxwell's EVIL KEYS and EVIL BEATS badges stay as pictures where
there is room. Internal names and saved files do not change.

**Capitals.** Tabs, captions and section titles are in capitals. Buttons, menus and sentences have
one capital at the start, so PLAY becomes Play. Speech is never in capitals.

**Long names.** A name too long for its place is cut with "…" and never pushes a control. The
track's number always stays, so two names that begin alike differ. The whole name is spoken, and is
in the rack's name field. Fixtures add a 60-letter name, a Japanese one and two that share their
first 20 letters.

**Counts.** One function gives "1 part", "2 parts", "1 track".

## 7. Batches

Each batch is one commit on this branch, reviewed first, with a script for Jesse to run.

| # | Issue | What | Browser gate groups |
| --- | --- | --- | --- |
| 1 | #119 | Own notes in Song | those that open Song |
| 2 | #122 | Text and outline contrast, with its test | none beyond the unit tests |
| 3 | #116 | `layout.rs`, touch sizes, insets, the list of today's commands; views ask it, arrangements kept, tablet toolbar mended | page, fingers |
| 4 | #117, #118 | The bars, the two panels, one home for each command | every group that walks the bars |
| 5 | #121 | Keyboard, Mixer, Synth, Pads, rack | keyboard, mixer, pads, and those that open Synth |
| 6 | #120 | Roll toolbar and note bar | the roll's |
| 7 | #123 | Type, switches, names, capitals, counts | all that read a changed name |
| 8 | #114 | Phone form of the six views, the windows and the page | page, fingers and every view's own |
| 9 | all | Whole browser gate, bundle v12 on a site branch, after pictures, wiki | whole gate |

#116 stays open until batch 5, which mends what still overlaps in a view: at 820 by 1180 the
caption of XY 2 runs under the knob, at 900 by 600 rows of Synth meet, and in a low window a pad's
number meets its name.

**What batch 4 leaves to batch 8.** A phone still gets Compact's three bars, which run off the edge
below 600 wide and leave a view held sideways almost no height. So the browser gate's row
`full-description` fails from batch 4 until batch 8, at 640 by 360, 568 by 320 and 320 by 568 with
larger text: the song's name is in the More panel there, with no room to be seen. The row is not
loosened; batch 8 has to pass it.

Batch 3 comes before 4 so that one place exists before anything asks it. A copy is removed in the batch that
builds the home it leaves for: batch 4 builds the rack's and the Project menu's, and the inspector's
Delete stays until batch 6 builds the note bar. Batch 7 is late because it
touches every view's words; doing it once saves changing the spoken rows twice.

**Where the rules of §1 land.** Batch 3 has the layout function, the end of a drag at a resize, focus
across a form, the touch sizes and the catalogue. An instrument that stops being drawn lets go from
batch 4, whose Track and More panels are the first thing that can cover one. Scroll or edit comes
in batch 5 with the views that hold the rails and faders, and the hover list in batch 7 with the
words.

**Each rule is tested from the batch that makes it true**, and from then on for good:

| Batch | Rule that starts there |
| --- | --- |
| 3 | one layout function, first-touch and focus rules, the command catalogue (today's homes) |
| 4 | bar heights, one home per command, 44 points in the bars and panels, no overlap in Wide and Compact bars |
| 5, 6 | 44 points, no overlap and reach in each view as it is rebuilt, Wide and Compact |
| 8 | all of it in Phone |

Until batch 8 a phone gets the Compact arrangement, which is no worse than today. The branch is not
offered for merging before batch 9.

**For every batch:** `cargo fmt`, `cargo test --workspace`, clippy with warnings denied, the
`harness` and `gate` feature tests and their clippy, the wasm check and `scripts/test_wasm.sh`. The
native gate runs on a private display for a batch that changes the desktop's bars or views. The
groups named above run in Chromium and Firefox with their controls. A row that counts Tab stops is
changed only with the new order written beside it; no check becomes a range or an "at least".

**The candidate is frozen.** The whole gate runs on one commit and its bundle's checksums, after the
last update from `jesse`. If either changes, the gate is run again. The site gets those same files.

**For the end:** pictures of six views at 1440x900, 1280x720, 820x1180, 390x664, 1920x1080 and
900x600, with 1180x820, 664x390, 568x320 and 320x568 too, before and after, each looked at. A
test beside them walks every widget's rectangle in every view at those sizes. It fails if two
controls overlap or one leaves the screen outside a scroll area. **A scroll area is not an excuse:**
for each one, the last control is brought into view by Tab and by a finger's drag that begins on a
control, then pressed, and its effect checked.

`npm run verify` on the site is expected to stop at the Food Pyramid touch check
(insiculous_web#148). The steps after it are then run one by one and reported so.

## 8. What could go wrong

- **Tab order and focus.** Moving a control moves its Tab stop, and egui counts some ids from what is
  above. Every moved control gets an id of its own before it moves, and the one-action tests run at
  each step.
- **Pointer steps in the gates.** Rows that click at a fixed point will miss. They are changed to
  find a control by its name. Piano keys and pads are painted and have no names of their own, and get
  none. The gate build publishes where the layout put each key and pad, and the finger rows read it.
- **Frame time.** Drawing a track's notes costs time in dense songs. The lane's budget is shared,
  not doubled, and the dense-song measurement of #41 is run again.
- **Two sessions in this repository.** Another session has unfinished sound work in the main
  checkout. This work stays in its own worktree and is brought up to `jesse` before each batch.

## 9. Decisions for Jesse

1. **The phone gets all six views and opens on Keyboard**, instead of only Pads and Keyboard with a
   button to the full workstation.
2. **The names.** "EVIL KEYS" and "EVIL BEATS" live on as badges only; the views are KEYBOARD and
   PADS everywhere else.
3. **The exports leave the bar.** They are in the Project menu only, one click further than today.
4. **On a phone, the lines under the canvas that repeat the focused control are hidden** until Full
   description is pressed.
5. **Two exceptions to 44 points:** black piano keys, and notes in the roll. Both are explained in
   section 1.
