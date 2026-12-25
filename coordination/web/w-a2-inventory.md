# W-A2 inventory — every control of W-A1's list, re-read for the browser

Every line of `w-a1-inventory.md`, as the browser build draws it. W-A1's list is of the surfaces
the web build shows; this one says, for each of its lines, what the browser build does with it and
which row of `coordination/web/probes/web-app-gate.sh` shows that. W6's inventory gate starts from
this list (D12).

**How it was taken.** Each line of `w-a1-inventory.md` against the browser's list of what it
leaves out (`crates/midi-evil/src/platform.rs`, `LEFT_OUT_OF_THE_BROWSER`), the crate's tests of
that list (`app/shown_tests.rs`), and the web gate's rows, run on the bundle each names. Rows are
named by their key in `web-app-rows.mjs`, `web-app-matrix-rows.mjs`, `web-app-page-rows.mjs` and
`web-app-playing-rows.mjs`;
every one runs in headless Chromium, judged by its real tree over CDP, and headless Firefox,
judged by Playwright's computation.

**How a line ends.** Each line ends one of five ways:

- **B** — announced in the browser, with its row.
- **U** — unavailable until a named batch: a Tab stop, described as unavailable with its reason,
  that says the reason again when activated; with the row that hears the reason.
- **X** — absent from the browser: not drawn, so neither a Tab stop nor in the frame's tree, with
  its absence row and the batch that brings it back by removing its line from the platform's
  list. Its absence rows are *absence-walk* (no stop of the Song, Notes, Mixer, Pads and Synth views, a
  menu or a window is a removed thing; its negative control, the gate's bundle with `?shows=desktop`,
  must reach the side panel's edge and fail), *synth-no-microphone*, *absence-no-way-in* and *no-window-moves*, and the crate's
  `the_browser_draws_nothing_its_list_leaves_out_and_the_desktop_draws_it_all`.
- **S** — a named standard control; activating it changes nothing a listener must be told beyond
  the control's own name, role, state and value, which the bridge writes (*states*,
  *text-fields*, *r12-every-stop-named*).
- **F** — failing: none of the four. Every one is listed again at the end.

The batches that bring an **X** back: **W3** gave the MIDI input announced states and brought it
back; **W5b** gives
the browser its file dialogs, saves and downloads; **W4** renders and recovers in a worker. The
Automation panel came back with A-2 and the gate's lanes group, the Mixer with the gate's
mixer group, but for its live level meters, which the page's audio does not measure yet, and the
Keyboard with the gate's keyboard group and a live sound of its own, an audio worklet, and the
Pads with the gate's pads group, the same worklet and files of their own, and the Synth view with
the gate's synth group, all but its microphone, which a page may not record here yet. The stops only a pointer can drag are not brought
back to the browser: a window there does not move and the side panel does not resize.

## Toolbar, first row

| control | W-A1 | browser | evidence |
|---|---|---|---|
| About MIDI Evil | A | B | "The About window is open; Tab reaches it." — *click-from-outside*, *windows-and-the-project-menu* |
| Project | S | S | "Project, button, menu open" — *states* |
| Save project | A | B | the same command as Control+S: "Not saved." — *nine-steps* |
| PLAY / STOP / CANCEL | S | B (W3) | "PLAY, button", not unavailable — *unavailable*, *r22-unavailable-controls*; Space and a click play and stop, and are heard — *play-by-space*, *play-by-a-click*, *keys-alone*, *click-alone*; a song over the browser's limit says "Too much to play in the browser build yet." — *too-much* |
| Record / Stop take | A | B (W3) | "Record, toggle button, not pressed", not unavailable — *unavailable*, *r22-unavailable-controls*; Enter starts a take, "Recording the unique timeline with the independent recording clock.", and the section is heard; Stop take says what the take holds — *record-plays-the-section*, *a-take*; a take that has no preview goes on and says why, "Recording with the independent clock; audio preview unavailable: …" — *record-over-the-limit*, *record-with-a-context-that-never-starts*, *record-with-a-constructor-that-throws*; Undo during a take — *r20-undo-during-a-take* |
| Transport, … (the readout) | A | B | Enter reads it — *r21-tempo-and-a-new-project*; I reads it — *nine-steps*, *song-by-keyboard* |
| Project name | S | S | *name-field-editing*; every fixture row reads it first |
| Tempo in beats per minute | S | S | typed, stepped, committed and heard once — *text-fields*, *held-up-on-tempo*, *r21-tempo-and-a-new-project* |
| Meter, beats per bar over 4 | S | S | *text-fields*, *field-ended* |

## Toolbar, second row

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Start bar | S | S | *r12-every-stop-named* |
| Loop end bar | S | S | the same |
| Repeat section | S | S | "Repeat section, check box, checked", written once — *states* |
| Quantize recording to 1/16 | S | S | *r12-every-stop-named* |
| MIDI input port | S | B (W3) | reached by Tab, opened with Enter, an input chosen by Tab and Enter, focus back on the list; "Recording MIDI from …" once the port is open and not before, "Could not open the MIDI input: …" — *granted-with-two-inputs*, *a-port-that-will-not-open*, *an-opening-that-resolves-pending*; the chosen port kept as the list changes around it, and its going said once — *the-list-changing-around-the-chosen-port*, *the-chosen-port-removed-with-a-note-held*; a real port — *through-the-machines-midi-through-port* |
| Refresh MIDI inputs | **F** | B (W3) | described "Press Refresh MIDI inputs to look for a MIDI input." until asked, and nothing is asked before it — *nothing-asked-before-refresh*; says it waits, the answer when it comes, a refusal, or that the browser has none — *asking*, *refused*, *unsupported*; during a take asks nothing — *refresh-during-a-take* |

## Toolbar, third row

| control | W-A1 | browser | evidence |
|---|---|---|---|
| SONG | S | S | its selected state — *r12-every-stop-named* |
| PIANO ROLL | S | S | the same |
| MIXER | H | S | every row of *web-app-mixer-rows.mjs* opens the view with it |
| SYNTH | H | S | every row of *web-app-synth-rows.mjs* opens the view with it |
| KEYBOARD | H | S | every row of *web-app-keyboard-rows.mjs* opens the view with it |
| PADS | H | S | every row of *web-app-pads-rows.mjs* opens the view with it |
| Export | S | X (W4, W5b) | *absence-walk* |
| Redo | A | B | "Redid the edit." when available; "Redo, button, unavailable. Nothing to redo.", and Enter says it — *r22-unavailable-controls* |
| Undo | A | B | "Undid the last edit." — *r22-unavailable-controls*, *delete-and-undo*; unavailable with "Nothing to undo." — *unavailable* |

## The export row

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Standard MIDI… | A | X (W5b) | *absence-walk*: the row is never shown, its toggle being absent |
| Stereo WAV… | A | X (W4, W5b) | the same |
| Section WAV… | A | X (W4, W5b) | the same |
| Track stems… | A | X (W4, W5b) | the same |
| Arrangement parts… | A | X (W4, W5b) | the same |

## The sound bar

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Track whose sound is shown | S | S | *r12-every-stop-named* |
| + Track | S | S | its menu, named "+ Track menu" — *absence-walk* walks it |
| + Track menu › Synth track | A | B | the same command as the side panel's +: "Added Track 2, a synth track with the Lead sound." — *nine-steps* |
| + Track menu › Drum track | A | B | "Added Drums 3, a drum track with the Maxwell kit sound.", and the view stays where it was — *track-list*, *absence-no-way-in* |
| Previous sound | A | B | "Lead, 7 of 12 synth sounds" — *instrument-list*, *nine-steps* |
| Sound: …; opens the sound library | A | B | "The Sound library window is open; Tab reaches it." — *track-panel* |
| Next sound | A | B | " 8 of 12 synth sounds" — *instrument-list*, *nine-steps* |
| Load files… | A | X (W5b) | *absence-walk* |

## The Project menu

| item | W-A1 | browser | evidence |
|---|---|---|---|
| New | A | B | "New project, 1 track." — *nine-steps*; with work unsaved it refuses and says why, until W5b's prompt — *r21-tempo-and-a-new-project* |
| Open… | A | B | "Nothing opened.", until W5b's dialog — *windows-and-the-project-menu* |
| Import MIDI… | A | X (W5b) | *absence-walk* |
| Recover rhythm from WAV… | A | X (W4, W5b) | *absence-walk* |
| Save | A | B | "Not saved.", never "Saved", until W5b — *nine-steps* |
| Save as… | A | B | "Not saved." — *windows-and-the-project-menu* |
| Relink MIDI… | A | X (W5b) | *absence-walk*; the crate's test draws it with a linked file and finds it absent |
| Export MIDI… | A | X (W5b) | *absence-walk* |
| Render WAV… | A | X (W4, W5b) | *absence-walk* |
| Render section WAV… | A | X (W4, W5b) | *absence-walk* |
| Track stems… | A | X (W4, W5b) | *absence-walk* |
| Arrangement parts… | A | X (W4, W5b) | *absence-walk* |
| Keyboard notes… | A | B | "The Keyboard notes window is open; Tab reaches it." — *focus-boundary*, *windows-and-the-project-menu* |
| About MIDI Evil | A | B | as the toolbar's About — *windows-and-the-project-menu* |

## The side panel

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Add a synth track (+) | A | B | *nine-steps* |
| Add a Maxwell drum-kit track (+KIT) | A | B | the same command as + Track › Drum track, after which the Pads view is shown — *absence-walk* reaches it |
| 01   Lead, … (the track rack) | S | S | selects the track; *regions* reaches it |
| Track rack, vertical scroll bar | S | S | |
| Track actions | S | S | its menu, named "Track actions menu" — *absence-walk* walks it |
| Track actions › Duplicate track | A | B | *track-list*, *r15-duplicate-a-track-and-undo* |
| Track actions › Move up / Move down | A | B | *track-list* |
| Track actions › Delete track | A | B | *track-list*, *r8-delete-the-last-track* |
| Track name | A | B | "Track name, Cleanx" committed once — *track-panel*, *text-fields*; markup reaches the page as text — *markup-as-text* |
| Browse sounds… | A | B | the same command as the sound bar's Sound button — *track-panel* |
| Open Evil Synth | H | S | *absence-walk* reaches it |
| Open Pads | H | S | the PADS button's command, on a drum track |
| Samples, Modulation | H | S | the pages they open — *synth-walk* |
| Mixer & FX | H | S | *absence-walk* reaches it; `the_browser_draws_nothing_its_list_leaves_out_and_the_desktop_draws_it_all` |
| Automation | H | B | "The Automation panel is shown, below the piano roll.", the focus staying on the button — every row of *web-app-lane-rows.mjs* and *r4-roll-beside-a-lane* press it |
| Gain, Pan | S | S | *r12-every-stop-named* |
| Mute track | A | B | "Clean muted." and "unmuted." — *track-panel* |
| Performance | S | S | |
| Bend range in semitones | S | S | |
| Selected track settings, vertical scroll bar | S | S | |
| Side panel width, dragged with a pointer | **F** | X (not in the browser) | the panel does not resize, so the handle is no stop — *no-window-moves*, `in_the_browser_no_window_moves_and_the_side_panel_does_not_resize` |

## The Mixer view

Not in W-A1's list, which left the view out. A track that shares its name with another, or is named
as the view names something of its own, has its channel's number in every name below.

| control | browser | evidence |
|---|---|---|
| Lead, channel 1, show inserts | B | "Lead, channel 1 of 3. 3 inserts."; F6's and the region chord's stop in the view — *mixer-fader-keys*, *mixer-mute-and-channels* |
| Lead pan, Lead send A, Lead send B, and each one's typed value | S | the shared dial — *mixer-walk*, *mixer-fader-keys* |
| Lead gain, and its typed value | S | "62 percent", each key's value written once, a held key once at rest — *mixer-fader-keys*, *mixer-held-fader-is-one-edit*, *mixer-typed-percent* |
| Lead mute | B | "Lead muted." — *mixer-mute-and-channels* |
| Lead levels, Output levels | B | "Nothing played yet.", then the last render's peak and clipping, read again by Enter — *mixer-levels* |
| Sample rate | B | "Sample rate 96000 hertz." — *mixer-lists* |
| Master gain, and its typed value | S | *mixer-walk* |
| Insert 1, Delay, shown | S | its name says whether it is shown or hidden — *mixer-walk* |
| Move insert 1, Delay, earlier / later | B | "Delay is now insert 3 of 3."; at an end unavailable, "Already the first insert.", still a stop — *mixer-inserts* |
| Remove insert 1, Delay | B | "Removed insert 1, Delay. No inserts left." — *mixer-inserts* |
| Insert 1, Delay, wet mix and an effect's other controls | S | each named by its insert or its send — *mixer-walk*, *mixer-lists* |
| Add insert | B | "Added Reverb as insert 4 of 4."; with four, unavailable, "All four insert slots are in use." — *mixer-inserts* |
| Send A, no effect, shown | S | as an insert's — *mixer-walk* |
| Send A effect | B | "Send A effect: Reverb." — *mixer-lists* |
| Send A return, and its typed value | S | *mixer-walk* |
| Mixer and Mixer channels, scroll bars | S | *mixer-walk* |

## The Keyboard view

Not in W-A1's list, which left the view out. The letters, Z, X and Escape act wherever the focus is
but in a text field, and are heard rather than said — *keyboard-letters-are-heard*,
*keyboard-octave*, *keyboard-silence*. The apostrophe, a note on the desktop, is left to the
browser — *keyboard-apostrophe-is-the-browsers*.

| control | browser | evidence |
|---|---|---|
| Letter keys play notes | S | off, no letter plays — *keyboard-switch-off* |
| Octave down / Octave up | B | "C4 to B6.", as Z and X say it; at an end still a stop, "Already the lowest octave." — *keyboard-octave* |
| Velocity | S | *keyboard-walk* |
| Sustain | S | in force once the sound is up when switched on before it, and off after the page was left — *keyboard-sustain-while-loading*, *keyboard-left-between-two-frames* |
| All notes off | B | "All notes off." — *keyboard-silence* |
| Pitch bend / Center pitch bend | B | "Pitch bend centered."; the pitch is heard to move and return — *keyboard-bend* |
| Performance knob / Center performance knob | B | "Performance knob centered." — *keyboard-pads-and-knob* |
| XY 1 and XY 2, an axis each, and their Center | B | the axis named by what it moves, "62 percent, plus 0.72 octaves" — *keyboard-pads-and-knob*, *keyboard-walk* |
| Piano: … (the keys) | B | "Piano: C3 to B5. Holding C3, E3, G3. Sustain off.", read by Enter — *keyboard-letters-are-heard* |
| Retry instrument | B | drawn when the sound did not start or a loaded file could not be read: "Keyboard sound is loading.", "Keyboard sound is ready." — *keyboard-worklet-refused*, *keyboard-script-refused*, *keyboard-no-answer* |

## The Synth view

Not in W-A1's list, which left the view out. The Keyboard's letters, buttons and piano stand at its
end and are heard as the Keyboard's are. What each control says as it moves is the crate's
`app/synth_tests.rs` and `controls/patch_tests.rs`, the same on both platforms; the rows here are
what the browser adds.

| control | browser | evidence |
|---|---|---|
| Voice and filter, Samples, Modulation, Insert effects and Performance page | S | *synth-walk* walks each, every stop named and no two of a page alike |
| New, Load patch… | B | "New patch. Save & assign gives it to Lead."; over unsaved changes a question first; the file picked is read by the page — *synth-open-and-save* |
| Reset, Undo reset | B | "… to how it was opened. Undo reset takes that back.", "Undid the reset. Your edits are back." — *synth-reset-undo* |
| Compare | B | "Comparing with the opened patch. Your edits are kept aside."; the controls stay stops and say how to edit — *synth-compare* |
| Save & assign… | B | "Saved Lead.json and assigned it to Lead. The project names the sound and does not hold it: load it again with the project next time." — *synth-open-and-save* |
| Load a sample into Osc A, Osc B or a zone; Replace the sample of… | B | "Loaded tone into oscillator A. Save & assign to keep it."; past what a draft may hold refused with the figures — *synth-samples* |
| Resample section into Osc A | B | "Resampled 2.12 seconds into oscillator A. Save & assign to keep it." — *synth-resample*; a section too long refused before anything is rendered — *synth-resample-too-long*; a question where oscillator A changed meanwhile — *synth-resample-edited-meanwhile* |
| Record microphone into Osc A | X (no batch yet) | *synth-no-microphone*, whose control reaches it with `?shows=desktop`; named in the page's desktop-only list |
| Add and Remove, for oscillators, zones, LFOs and routes | B | "Added LFO 1. 1 LFO.", "Removed LFO 1. No LFOs left." with the focus on what is left — *synth-add-and-remove* |
| Every slider, value, list and check box of the five pages | S | *synth-walk*; an edit is heard at the next note and sends none of the patch's samples — *synth-edit-is-heard* |

## The Pads view

Not in W-A1's list, which left the view out. The letters, the digits and Escape act wherever the
focus is but in a text field, and are heard rather than said — *pads-letters*. No strike is said.

| control | browser | evidence |
|---|---|---|
| Letter keys play pads | S | off, no letter plays — *pads-switch-off* |
| Pad 1, Z, … (the pads) | B | one stop: the arrows, Home and End move the cursor and say the pad, striking nothing; at an edge "First pad of the row."; Enter plays it — *pads-cursor* |
| Play page / Edit pad page / Output page | S | *pads-walk* walks each |
| Silence all | B | "All pads silenced." — *pads-walk* reaches it |
| Bank name | S | a letter in it is typed, and strikes nothing — *pads-letters*; focused after a No to a name in use — *pads-name-already-used* |
| Open bank | B | "Opened mine.evilkit, 1 pad with a sound. Save bank links it to track 1."; refused with the figure over either limit — *pads-bank-too-large*; read too late — *pads-late-answer* |
| Save bank, Control+S | B | "Saved mine.evilkit. Load it again with this project next time." — *pads-save-and-link*, *pads-save-then-another-track*; asks before it replaces other tracks' kit — *pads-name-already-used* |
| New bank / Lab kit | B | "New bank, every pad empty.", "Lab kit, 16 pads with a sound."; over unsaved changes a question — *pads-new-bank-unsaved*, *pads-commands* |
| Repeat held pads | S | *pads-roll-in-a-take*, *pads-two-takes*, *pads-save-during-a-roll*, *pads-crop-during-a-roll* |
| Auto beat rate, Velocity, Bank gain | S | *pads-walk* |
| Load WAV/AIFF | B | "Pad 1, tone, loaded, stereo, 5 seconds.", or why not — *pads-load-audio*; asks where the pad was edited meanwhile — *pads-edited-while-loading* |
| Save WAV, Crop to trim, Normalize, Apply effect to sample, Clear pad | B | each says what it did, or why it could not, and keeps the focus — *pads-commands* |
| Undo sample edit | B | "Undid the clearing of pad 1, …", "No sample edit to undo." — *pads-undo* |
| A pad's name, trim, direction, loop, choke group, envelope, filter, gain, pan and sends; a bus's | S | *pads-walk*; heard at the next strike, no sample sent again — *pads-edit-is-heard*, *pads-drag-a-large-pad* |
| Pad 1, mute | B | "Pad 1, …, muted." — *pads-edit-is-heard* |
| Load files for this track / New bank | B | drawn where the visit has not loaded the track's kit: "drums.evilkit is not loaded. Load it to play and edit this track's pads." — *pads-kit-not-loaded* |

## The Song view

| control | W-A1 | browser | evidence |
|---|---|---|---|
| + Pattern part | A | B | *song-buttons*, *w0-edge-empty-pattern* |
| Duplicate loop | A | B | *song-buttons*, *w0-edge-full-shared-pattern* |
| Unique timeline | A | B | "The unique timeline of Lead, in the piano roll." — *song-buttons* |
| Song, … (the arranger) | A | B | *song-by-keyboard*, *song-delete-a-part*, and every fixture row's first step |
| Bar ruler, clicked with a pointer | A | B (W3) | its key path, B, says "Playback starts at bar 3." — *song-by-keyboard*; B then Space plays from that bar — *b-then-space* |
| Arranger, vertical scroll bar | S | S | |
| Pattern name | S | S | *r12-every-stop-named* |
| Part start in ticks / Part length in ticks | S | S | the same |
| Loop part | A | B | *song-buttons* |
| Duplicate shared | A | B | *song-buttons* |
| Make unique | A | B | *song-buttons* |
| Merge to timeline | A | B | *song-buttons* |
| Delete part | A | B | *song-buttons* |

## The Notes view

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Automation (beside the track's name) | H | S | "Automation, toggle button, pressed", the focus staying on it as the panel shows and hides — *absence-walk* presses it and walks the panel; R-4 both ways, Delete in the roll leaving the lane's point and Delete in the lane leaving the roll's note — *r4-roll-beside-a-lane* |
| Arranger | A | B | "The arranger is shown; Alt+Page Down reaches it." — *roll-toolbar* |
| Zoom | S | S | |
| Quantize | A | B | *roll-toolbar*, *r19-escape-clears-then-leaves* |
| −12, −1, +1, +12 | A | B | *roll-toolbar* |
| Clean overlaps | A | B | *r17-clean-overlaps-re-sorts*, *r17-clean-overlaps-shortens* |
| Copy | A | B | *roll-toolbar* |
| Paste | A | B | *roll-toolbar* |
| Earlier, Later, Shorter, Longer, Add, Delete | A | B | each as its chord — *r14-one-note-buttons*; with no note, unavailable with "Select a note first.", said when activated — *r14-one-note-buttons*, *r22-unavailable-controls* |
| Piano roll, … | A | B | *nine-steps*, *delete-and-undo*, *held-key*, and the matrix's W0 and R rows |
| Piano roll, scroll bars | S | S | |
| Pitch, Velocity, Start in ticks, Length in ticks | S | S | the roll's name follows them — *r1-identical-twins* |
| Delete note | A | B | "Removed." — *r14-one-note-buttons* |
| + Add a track to begin composing | A | B | reached by the region chord and activated — *r8-delete-the-last-track* |

## The About window

| control | W-A1 | browser | evidence |
|---|---|---|---|
| (no title bar) | — | — | anchored, and in the browser no window moves |
| Close window | S | S | *focus-boundary* passes it |
| Start composing | A | B | "The piano roll is open. Alt+Page Down moves between the toolbar, the side panel and the editor." — *windows-and-the-project-menu* |
| Open project… | A | B | "Nothing opened." — *windows-and-the-project-menu* |
| Import MIDI… | A | X (W5b) | *absence-walk* walks the window |

## The sound library

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Sound library, title bar | **F** | X (not in the browser) | the window does not move, so the bar is no stop — *no-window-moves* |
| Close window | S | S | |
| Search sounds or file paths | S | S | |
| All sounds, Factory, User loaded | S | S | their selected state |
| Load files… | A | X (W5b) | *absence-walk* |
| one button per sound | A | B | "Bass assigned to Cleanx; Bass, 11 of 12 synth sounds." — *track-panel* |
| Forget library entry | A | X (W5b) | drawn only for a sound loaded from a file, which only Load files… gives |
| Sound list, vertical scroll bar | S | S | |

## The Keyboard notes window

| control | W-A1 | browser | evidence |
|---|---|---|---|
| Keyboard notes, title bar | **F** | X (not in the browser) | *no-window-moves* |
| Close window | S | S | |
| Keyboard notes, one chord a line | S | S | written by the function that writes the page's notes, so the two say the same of Space and B — `the_notes_say_why_a_refused_chord_does_nothing_and_name_no_chord_a_browser_keeps`; *focus-boundary* |
| Keyboard notes, vertical scroll bar | S | S | |

## The Recover rhythm from WAV window

The window opens only from Project › Recover rhythm from WAV…, which the browser leaves out, so
every line of it is absent with it (W4, W5b): its title bar, Close window, Choose WAV…, Detect
tempo automatically, Draft tempo in beats per minute, Quantize grid, Create .evil draft… and Open
recovered draft — eight lines, **X**.

## Pointer gestures

Each of W-A1's key paths holds in the browser, through the browser's own chords: the roll's and
the arranger's gestures by their chords (the matrix), the readout by Tab and the region chord
(*regions*), a track's double-click by its button and Enter in the arranger. The ruler's click is
the B of the Song view, which says where playback starts (**B**, W3). The two gestures W-A1 left
without a key path, dragging the side panel's edge and a window's title bar, are not offered in
the browser at all (*no-window-moves*).

## Totals

The lines of the control tables above, counted as `w-a1-inventory.md` counts them, the Recover
rhythm window's eight among them, and the Mixer's, the Keyboard's, the Synth's and the Pads', which W-A1
did not count, not.

| ending | lines |
|---|---|
| B — announced in the browser, with its row | 50 |
| U — unavailable until a named batch | 0 |
| X — absent from the browser | 35 |
| S — a named standard control | 37 |
| F — failing | 0 |

122 lines, as W-A1's 68, 9, 40 and 5 are; the About window's line for its absent title bar is
not a control and is counted in neither list.

## Every failing line

None. W-A1's five failing lines end: *Refresh MIDI inputs* announced since W3; *Side panel width* and
the three windows' title bars absent from the browser, where nothing drags.
