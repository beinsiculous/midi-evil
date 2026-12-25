# Reviewer comparison — MIDI Evil Web

One row per review. *Real* is a finding verified against the tree and accepted (in part counts as
real); *false* is one the tree refuted; *policy* is a rebuttal on house rules rather than facts. Wall
time is the review file's mtime minus the dispatch timestamp recorded in `review/web/dispatch-N.txt`
(deepseek's from its own later dispatch, after kimi failed); the review files themselves are
transient, so the notable catch is quoted here.

Kimi, the default quality reviewer, produced no review in either round: it has no credential on
bob-ross ("The provided authorization grant is invalid", then "provider managed:kimi-code has no
credential configured"). Deepseek stood in, as the `roles` skill allows.

| round | subject | reviewer | findings | real | false | policy | notable catch (quoted) | wall |
|---|---|---|---|---|---|---|---|---|
| 1 | plan v1 | codex | 5 | 5 | 0 | 0 | "The current `RenderJob` invokes one synchronous closure; `evil-render` then invokes synchronous synthesis and mixing loops over complete audio buffers. Running that closure inline, or scheduling it for a later browser turn, still blocks until it returns." — overturned the record's W4; became D10, the Web Worker | 1:46 |
| 1 | plan v1 | deepseek | 15 | 15 | 0 | 0 | "`transport.rs:1-35` is only section start/end/repeat; tempo is `app/chrome.rs:191-204` … The gate that decides whether the whole effort happens fails on file-scope and window-width plumbing rather than on accessibility, and the failure is written up as an accessibility verdict." — and the polite-live-region finding that became D11 | 4:40 |
| 2 | plan v3 | codex | 4 | 4 | 0 | 0 | "The cursor selects C at index 0. The user activates \"Clean overlaps\"; `evil_project::clean_overlaps` sorts the vector into time order. Existing `RollState` stores selection as an index, so index 0 now identifies D." — became D6's identity rule | 1:25 |
| 2 | plan v3 | deepseek | 17 | 17 (1 in part) | 0 | 1 | "Playwright dispatches keys through CDP into the page, not through the browser UI. Browser-owned shortcuts … never reach a real renderer, but the synthetic dispatch goes to the page, so the table records \"the application receives Ctrl+N\"." — and the Delete that fires in two editors at once; the WebKit gate was rebutted on policy, its declaration accepted | 3:35 |
| 3 | probe v1 (diff) | deepseek | 8 | 8 (1 in part) | 0 | 0 | "The recipe can attach to (and then unlink the socket of) a live instance, and its cleanup runs unconditionally" — its modifier finding was right to demand proof and wrong on the mechanism: winit reads modifiers from the event's own state | 7:43 |
| 3 | probe v1 (diff) | gemini | 6 | 4 (1 in part) | 1 | 1 | "`chord.split(\"+\")` splits on every plus character" — its Critical, that a background window never takes focus, was refuted by six runs; the window-title loosening was rebutted on policy | 6:13 |
| 4 | probe v2 (diff) | deepseek | 7 | 6 | 1 | 0 | "give the private session its own runtime directory … the app can never be a secondary, and the `pgrep`/socket refusal and both `rm`s in `cleanup` stop being load-bearing" — one change that closed three findings; the pointer-payload guess was refuted by a run | 8:58 |
| 4 | probe v2 (diff) | gemini | 8 | 7 | 0 | 1 | "The patterns `Activat`, `systemd1`, and `GetItems` are unanchored substrings … the error line matches `Activat` … and is silently dropped" — forcing window activation rebutted again | 8:32 |
| 5 | spike prototype (diff) | codex | 3 | 3 | 0 | 0 | "In egui 0.35, `set_focus_lock_filter` ignores the initial call because the widget did not have focus last frame … ArrowLeft changes the selected note, then egui moves focus to a control to the left. … The added test masks this by inserting two empty frames before sending arrows." | 2:29 |
| 5 | spike prototype (diff) | deepseek | 9 | 9 | 0 | 0 | found codex's three and six more, among them "`last_outcome` survives external changes, so the roll's spoken name can report an outcome the user did not just trigger" | 12:08 |
| 6 | probe v3 (diff) | gemini | 6 | 4 | 2 | 0 | "`before_step()` samples focused name before `sender.wait_for_focus()`" — two refuted by the transcript: announcements are listened for, and `--press` does pump events | 8:21 |
| 6 | probe v3 (diff) | deepseek | 7 | 6 | 0 | 1 | "The final \"Clean overlaps\" gate edge passes even when Clean overlaps does nothing … every expectation passes and the script prints \"every sequence passed.\"" — the gate's one vacuous step; the complaint that step order changed was rebutted, the gate being its only caller | 9:56 |
| 7 | web harness (diff) | codex | 2 | 1 | 1 | 0 | "Tab from the transport through the Zoom slider to its numeric value … eframe then transfers DOM focus to its text-agent input. `quiet_text_agent` has marked that input `aria-hidden`" — the web mechanism's real hole; its other finding, a missing lockfile, was the planner's own omission from the review diff | 1:41 |
| 7 | web harness (diff) | deepseek | 7 | 6 | 1 | 0 | the same hole, with the transcript line that showed it (`focus=input egui=other`), and "`other_description` retains the previous control's text" | 13:46 |
| 8 | web probe (diff) | gemini | 8 | 5 | 3 | 0 | "the script continues to execute all probe sequences against an inactive port" — three refuted against the file or by the run: the `playwright/test` import works, the nvm glob is not quoted, the server is Python 3.12 | 6:07 |
| 8 | web probe (diff) | deepseek | 7 | 7 | 0 | 0 | "The web gate exits 0 while page focus is on the hidden, unnamed input, because `--expect` skips the canvas description check whenever the canvas is not the active element" — a false pass demonstrated from the gate's own transcript | 12:00 |
| 9 | web harness, fixed (diff) | codex | 3 | 2 | 1 | 0 | "type `2`, then press Up … `typed_text` remains `Some(\"2\")` … Current still reports \"editing 2\"" | 1:53 |
| 9 | web harness, fixed (diff) | deepseek | 4 | 1 | 1 | 2 | "`Focused::Readout` publishes `transport_readout::describe(transport)` afresh each pass … announced continuously while focused during playback" — two rebutted as a throwaway branch's own business (native clippy on the spike, a rename fallback) | 11:31 |
| 10 | web probe, fixed (diff) | gemini | 6 | 3 | 1 | 2 | "`DeadlineExceeded` exits with status 1, masking hung browsers as passed negative controls" | 10:28 |
| 10 | web probe, fixed (diff) | deepseek | 6 | 5 | 0 | 1 | "`--expect` asserts only that the focused element has *a* name, so a wrong (or constant) accessible name on the adopted text entry is certified" | 10:19 |
| 11 | W0 result (document) | codex | 3 | 3 | 0 | 0 | "A user focuses the transport while stopped, starts playback with Space, waits, and requests the focused element's description again … The user therefore hears \"stopped\" and the old position while playback is running." | 1:12 |
| 11 | W0 result (document) | deepseek | 15 | 15 | 0 | 0 | "A transient outcome is baked into the persistent name/description, and the gate asserts the stale string" — and the unload guard: Alt+Left is bound by the application and is the browser's Back | 8:23 |
| 11 | W0 result (document) | gemini | 7 | 5 | 1 | 1 | "If an operation produces an announcement with no subsequent event or animation running, frame 2 never executes, leaving the accessible name stale" — its claim that committing a value drops focus to the body was refuted by the gate; its verdict, that W0 passed on synthetic tests, rebutted: a person sat it | 2:42 |
| 12 | W-A1 section v1 | codex | 6 | 6 | 0 | 0 | "The notes are `[A, A]`, with the cursor on index 1. Undo removes that second note … the selected value now exists unchanged at exactly one other index, so the cursor follows it to index 0. Delete then removes the surviving note—the opposite of R-9's required result." | 2:01 |
| 12 | W-A1 section v1 | deepseek | 17 | 17 | 0 | 0 | the same contradiction, and "a 12-minute stereo f32 render is ~127 MB of PCM that crosses the worker boundary" among nine findings on later batches, recorded against them | 4:57 |
| 13 | W-A1 section v2 | codex | 3 | 3 | 0 | 0 | "Duplicate A, producing `[A, A-copy, B]`, select the note in A-copy, then undo the duplication. `selected_track` remains index 1, which now names B." — ended the attempt to recover identity by comparing lists | 2:24 |
| 13 | W-A1 section v2 | deepseek | 10 | 10 | 0 | 0 | "the toolbar's existing convention is `selected: Option<usize>` where `None` means every note … the second click either moves every note or does nothing" | 5:07 |
| 14 | W-A1 section v3 | codex | 3 | 3 | 0 | 0 | "Delete followed by Ctrl+Z arrives before the next frame … `StudioApp::ui` currently runs global shortcuts before drawing the roll, so Undo restores the earlier project and cursor first, then the roll processes Delete" | 3:03 |
| 14 | W-A1 section v3 | deepseek | 17 | 15 | 1 | 1 | "History is recorded at frame end by `finish_project_frame` … at a point where the only selection in reach is the twin" — one misread of a gate row's fixture, one rebutted on the plan's own order (W1 splits the crate) | 5:20 |
| 15 | W-A1a code v1 (diff) | codex | 4 | 4 | 0 | 0 | "`dispatch_keys` sets `text_editing` from `egui_wants_keyboard_input()`, which in egui 0.35 returns true whenever **any widget** has focus" — Space and the Alt arrows dead once the roll took focus | 3:25 |
| 15 | W-A1a code v1 (diff) | deepseek | 5 | 3 | 1 | 1 | "The new `dispatch_keys` loop acts on every `egui::Event::Key { pressed: true }`, including `repeat: true` events … Hold Enter: `RollCommand::Add` appends a one-beat note … on every repeat, while `Announcer::observe_key` deliberately … suppresses the \"Added.\" announcement" | 12:57 |
| 15 | W-A1a probe v1 (diff) | gemini | 5 | 2 | 2 | 1 | hold counts never reset; two claims that the gate cannot run, refuted by it running | 7:38 |
| 15 | W-A1a probe v1 (diff) | deepseek | 8 | 6 | 2 | 0 | "The new refusal row only ever exercises the first isolation clause" | 6:55 |
| 16 | W-A1a code v2 (diff) | codex | 3 | 3 | 0 | 0 | "`holding_an_edit` … postpones that function while the key remains down. Press Ctrl+N before releasing it: `new_project()` checks `self.dirty` before any pending edit is recorded and replaces the project without prompting." | 3:06 |
| 16 | W-A1a code v2 (diff) | deepseek | 5 | 5 | 0 | 0 | "the lane is focused and is not the roll, so `command_key` returns false for `Space`" | 16:50 |
| 16 | W-A1a probe v2 (diff) | gemini | 5 | 2 | 3 | 0 | three "cannot run" claims refuted by the gate; `None` nodes and an empty burst accepted | 12:50 |
| 16 | W-A1a probe v2 (diff) | deepseek | 9 | 4 | 5 | 0 | its three headline failures and two speculative ones all refuted by the passing gate; its half-point — "the row never actually shows the buttons are disabled" — led to the finding that AccessKit never reports a disabled button | 20:13 |
| 17 | W-A1a undo and dispatch (excerpt) | codex | 3 | 2 | 0 | 0 | "`undo()` records A and restores it, but leaves `edit_batch.after_keys` containing B" — the fourth defect of one mechanism, which was then removed; its third finding was the planner's excerpt not building | — |
| 18 | W-A1a code v4 (diff) | codex | 3 | 3 | 0 | 0 | "`restore_snapshot` restores Song view, but `dispatch_keys` retains the roll eligibility and focus cached before the loop. Enter therefore adds a note even though Notes is no longer active." | 3:09 |
| 18 | W-A1a code v4 (diff) | deepseek | 5 | 3 | 1 | 1 | the view restore, objected to for the third time and this time accepted; the replayed-pass theory refuted from egui's source | 11:06 |
| 19 | W-A1a code v5 (diff) | codex | 2 | 2 | 0 | 0 | "`ui.scroll_to_rect(note_rect, None)` considers the full scroll viewport visible, but drawing excludes the top 26 pixels for the ruler and the left 62 pixels for the keyboard" — "Mergeable after addressing F1 and F2" | 4:18 |
| 20 | W-A1b code v1 (diff) | codex | 2 | 2 | 0 | 0 | "Each call reaches `recording_tick_at_elapsed()`, whose `Project::to_performance()` validates the project, expands every pattern repetition, clones events, and sorts them" — every frame, twice at wide widths | 2:09 |
| 20 | W-A1b code v1 (diff) | deepseek | 4 | 3 | 1 | 0 | the same two, and "`recording, … bar 5 beat 1, position 0 minutes, 0 seconds`" — two clocks in one sentence | 14:09 |
| 20 | W-A1b probe v1 (diff) | gemini | 4 | 2 | 1 | 1 | "`key_until` … breaks on timeout … and returns normally without asserting that `text` was ever present" | 7:55 |
| 20 | W-A1b probe v1 (diff) | deepseek | 8 | 5 | 3 | 0 | "`--key space --expect \"Transport, playing\" --expect-quiet 5` is enough: the `--expect` poll pumps events while waiting … `expect_quiet` then fails although the five-second window itself was silent" — its two Criticals were the missing application half it had not been shown | 10:15 |
| 21 | W-A1b code v2 (diff) | codex | 1 | 1 | 0 | 0 | "It now calls `Project::timing()`, which accepts the unordered changes. `Performance::seconds_at(1440)` subsequently subtracts `960` from `480` in unsigned arithmetic." — in the planner's own fix | 2:27 |
| 22 | W-A1c code v1 (diff) | codex | 3 | 3 | 0 | 0 | "`run_song_command` selects track B without synchronizing sound drafts" — and the same missing call let Up and Down change the track during a take | 3:21 |
| 22 | W-A1c code v1 (diff) | deepseek | 4 | 4 | 0 | 0 | "`lost_focus()` now fires carrying the stale `(0, \"Track 1\")` … the screen reader says 'Renamed Track 1 to Bass.' while the rename the user actually just made on Track 2 is never announced" | 14:58 |
| 22 | W-A1c probe v1 (diff) | gemini | 6 | 4 | 1 | 1 | "`open_in_running` only pumps events for a fixed `2 * EVENT_WINDOW_SECONDS` … before `recorder.print_and_clear()`" | 7:42 |
| 22 | W-A1c probe v1 (diff) | deepseek | 6 | 3 | 2 | 1 | "If `native-gate-arranger-and-files.sh` is renamed, unreadable, or has a syntax error, `source` returns non-zero, the script continues, `failed` stays 0" — a false green; its two "the gate cannot pass" findings came from being shown the probe's diff alone, the planner's error a second time | 9:42 |
| 23 | W-A1c code v2 (diff) | codex | 1 | 1 | 0 | 0 | "Delete removes A and shifts B to index 0, but `SongState.part_drag` still identifies index 0 … queues `MoveTo(1920)` against B" | 3:46 |
| 24 | W1 section v1 (plan) | gemini | 6 | 6 | 0 | 0 | "`main.rs` cannot access `instance::SingleInstance` because `instance.rs` is declared inside `lib.rs` and not exported" — one part of F3, that a dialog is opened from a worker thread, was wrong | 5:10 |
| 24 | W1 section v1 (plan) | deepseek | 10 | 9 | 0 | 1 | "`file_dialog()` calls `self.stop_keyboard()` and `self.beats.stop()` before building the `rfd` dialog; its eleven callers rely on that" — and that a test beside a `wasm32` stub is never compiled by any gate | 7:20 |
| 25 | W1 code (diff) | codex | 0 | 0 | 0 | 0 | "No concrete regressions or correctness defects found" — a static read, as it said | 1:02 |
| 25 | W1 code (diff) | deepseek | 4 | 3 | 1 | 0 | "there are two accesskit nodes labelled `\"PLAY\"` … whichever of the two egui emits first" — two new tests passed on an ordering nothing pinned; its guess that an empty enum fails the `wasm32` lint was refuted by the lint | 14:00 |
| 26 | W2 section v1 (plan) | gemini | 7 | 5 | 1 | 1 | "an unstyled `<canvas>` has an intrinsic size of 300×150 before WebAssembly even instantiates … the screenshot contains black text on a white page and is *never* one flat color" — the smoke passed a dead page; that clippy has no `--no-deps` was wrong | 5:39 |
| 26 | W2 section v1 (plan) | deepseek | 10 | 9 | 0 | 1 | "Cargo's default for a custom profile is `inherits = \"dev\"`" and "`wasm-bindgen`, `web-sys` … are declared for every target" — the native graph would have changed under a batch that promised it would not | 8:10 |
| 27 | W2 code and scripts (diff) | codex | 2 | 2 | 0 | 0 | "`WebLogger` emits error-level records as `console.warn(\"ERROR: …\")`. The console handler in `web-smoke.mjs` ignores these" | 2:30 |
| 27 | W2 code and scripts (diff) | gemini | 4 | 2 | 1 | 1 | "`watchCanvas` loops for the entire `DRAW_DEADLINE_MILLISECONDS` … with no awareness of the `errors` array"; that `actions/checkout@v5` does not exist was wrong | 15:00 |
| 27 | W2 code and scripts (diff) | deepseek | 8 | 6 | 1 | 1 | "`MidiInput::default()` … On wasm this is midir's Web MIDI path" — the page asked for MIDI on load, which the executor also found; that the runner is dropped after one frame was wrong | 13:00 |
| 28 | W2 code and scripts v2 (diff) | codex | 1 | 1 | 0 | 0 | "B executes `mv -- \"$staging\" \"$dist\"` against that now-existing directory, so `mv` succeeds by placing B's staging directory **inside** A's bundle" — two builds at once; run by the planner, the second exited 1 | 3:10 |
| 29 | W-A2 section v1 (plan) | codex | 5 | 5 | 0 | 0 | "eframe 0.35's `should_prevent_default_for_key` still prevents Ctrl+O and all arrow keys, including Alt+Left/Right … The application does nothing, but neither does the browser" | 1:37 |
| 29 | W-A2 section v1 (plan) | gemini | 7 | 4 | 2 | 1 | "`Ctrl+Alt+Period` and `Ctrl+Alt+Comma` collide with AltGr input on international keyboards"; that egui cannot read a node during a frame was wrong | 2:48 |
| 29 | W-A2 section v1 (plan) | deepseek | 17 | 17 | 0 | 0 | "the kept Space chord (and B, PLAY, Record) runs a render path that does not exist on wasm" — the draft kept a key whose command panics in a browser | 7:50 |
| 30 | W-A2 section v2 (plan) | codex | 4 | 4 | 0 | 0 | "egui excludes disabled widgets from keyboard traversal … these controls' names and reasons never reach the current element" | 3:00 |
| 30 | W-A2 section v2 (plan) | deepseek | 12 | 10 | 0 | 2 | "press Enter to add a note and immediately press Alt+Left before the next animation frame … `beforeunload` reads the previous frame's `dirty=false`" | 9:00 |
| 31 | W-A2 section v3 (plan) | codex | 2 | 2 | 0 | 0 | "Ctrl+A is absent from the web table, so item 3 stops it before eframe … Typing therefore produces 'LeadBass'" | 3:20 |
| 32 | W-A2a code and gate (diff) | codex | 4 | 4 | 0 | 0 | "`tab_ends` sorts window layers by hashed ID; on the wasm target, that places Keyboard notes before About" | 4:00 |
| 32 | W-A2a code and gate (diff) | gemini | 5 | 4 | 0 | 1 | "the `match &focused` block matches `Some(control) if name_changed` first, bypassing the `states_changed` and `value_changed` arms" | 7:50 |
| 32 | W-A2a code and gate (diff) | deepseek | 7 | 6 | 0 | 1 | "The old `AppCommand::from_key` matched on `modifiers.command` and invoked Save … regardless of an extra Shift" — a desktop change the plan's own wording had asked for and its first rule forbade | 18:00 |
| 33 | W-A2a code and gate v2 (diff) | codex | 2 | 2 | 0 | 0 | "the track is added, but `Bridge::publish` detects `returned` and discards the announcement" — a click from outside the editor acted and said nothing | 4:30 |
| 34 | W-A2b section v1 (plan) | codex | 4 | 4 | 0 | 0 | "+ Track → Drum track … `app/tracks.rs` then unconditionally selects `View::Pads`. Hiding the Pads tab and +KIT therefore still permits entry into Pads" | 2:40 |
| 34 | W-A2b section v1 (plan) | gemini | 7 | 4 | 2 | 1 | "If this check executes immediately after navigation … the accessibility tree is completely empty" — an absence row passing on an empty page; the keyboard trap and the project wipe were W-A2a's, already closed | 6:30 |
| 34 | W-A2b section v1 (plan) | deepseek | 13 | 13 | 0 | 0 | "`Project::load(path)` … uses `std::fs::read_to_string` — present but unsupported on wasm32" and "The page exposes exactly one accessibility node for the editor … there is no AX node named 'MIXER', so the clause passes" | 8:00 |
| 35 | W-A2b section v2 (plan) | codex | 2 | 2 | 0 | 0 | "`native-gate.sh`'s R-21 changes `tempo.evil` from 90 to 100 BPM and saves it … The first run modifies the tracked inputs" | 3:00 |
| 35 | W-A2b section v2 (plan) | deepseek | 12 | 12 | 0 | 0 | "The built visitor bundle … already contains the literal strings `tempo` (many occurrences), `long` (8), and `bass` (1)" — the proof that fixtures are absent would have failed on today's bundle | 10:00 |
| 36 | W-A2b code, page and gate (diff) | codex | 2 | 2 | 0 | 0 | "`walkEveryStop` reaches 300 forward steps without leaving the editor … skips the reverse loop … and returns successfully" | 4:00 |
| 36 | W-A2b code, page and gate (diff) | gemini | 5 | 3 | 1 | 1 | "`min-height: 15rem` … evaluates to 480px at 200% font size" — found by all three; that a bash prefix assignment outlives a function call was wrong | 10:40 |
| 36 | W-A2b code, page and gate (diff) | deepseek | 6 | 6 | 0 | 0 | "Edit `twins.evil` … and run both gates without rebuilding the gate bundle: the native gate copies the new file … while `web-app-gate.sh` starts (marker present)" | 23:00 |
| 37 | W-A2b code, page and gate v2 (diff) | codex | 3 | 3 | 0 | 0 | "The old gate bundle still passes `web-app-gate.sh`'s marker, fixture-digest and HTML checks because none identifies the application source" | 5:00 |
| 38 | merge of the render lifecycle into W-A2b, the resolution (diff) | deepseek | 2 | 1 | 1 | 0 | "`stop_preview()` now exists only inside `adopt_project`, which is reached only in the `Ok` arm" — true, and the other parent's own change | 7:00 |
| 39 | W3 section v1 (plan) | codex | 6 | 6 | 0 | 0 | "`AudioDestinationNode` has zero outputs, so connecting it to the analyser fails; an unconnected analyser reads silence even while playback works" | 2:00 |
| 39 | W3 section v1 (plan) | gemini | 7 | 5 | 2 | 0 | "Dropping `rodio::OutputStream` does not synchronously release the underlying OS hardware context" — a context per Play; that a `Closure` breaks the `Send` bound was not so | 4:00 |
| 39 | W3 section v1 (plan) | deepseek | 13 | 12 | 1 | 0 | "`poll_render` runs before `dispatch_keys` … sees the finished result and calls `play_render`; then `dispatch_keys` processes Space" — a Stop that lands after the sound | 9:00 |
| 40 | W3 section v2 (plan) | codex | 5 | 3 | 0 | 0 | "Those callbacks pull samples and advance rodio's position even though nothing is audible" — two of the five sent to a spike rather than argued | 3:00 |
| 40 | W3 section v2 (plan) | gemini | 8 | 4 | 1 | 1 | "the application remains stuck showing 'Waiting for the browser's permission for MIDI' … until the user manually triggers a canvas event"; that midir has no port id was wrong; two to the spike | 5:00 |
| 40 | W3 section v2 (plan) | deepseek | 14 | 9 | 1 | 0 | "On the desktop, `preview_project` only spawns the worker … so the recorder's clock starts at the *start* of the render" — the rebuttal had it wrong; four to the spike | 13:00 |
| 41 | W3 section v3 (plan) | codex | 5 | 5 | 0 | 0 | "`start_render` refuses the preview, but `toggle_recording` creates a recorder; an existing test explicitly requires independent recording in this case" — the planner was about to break it | 2:00 |
| 41 | W3 section v3 (plan) | gemini | 7 | 3 | 1 | 2 | "A standard 6-to-8 track song with chords … requires 5x–10x more voice calculations per sample"; that Play from a bar plays from the start, and that the old preview sounds through the next render, were both wrong | 6:00 |
| 41 | W3 section v3 (plan) | deepseek | 13 | 13 | 0 | 0 | "The plan computes 180 s as 6100 × 3/5 = 3660 ms, ignoring the 101 s point" — and the listener that outlives its node | 7:00 |
| 42 | W3 section v4 (plan) | codex | 0 | 0 | 0 | 0 | "No blocking findings" | 1:00 |
| 42 | W3 section v4 (plan) | deepseek | 7 | 7 | 0 | 0 | "'Recording with the independent clock; audio preview unavailable: …' is only emitted by `poll_render`'s render-error branch … not by either path" | 13:00 |
| 43 | W3a (code) | codex | 3 | 2 | 0 | 1 | "`truncate_timeline()` removes later note starts without shortening retained notes. The synthesizer renders all 50 seconds per track" — fixed in the bound, since shortening a note changes five sounds from their first frames | 2:00 |
| 43 | W3a (code) | gemini | 4 | 0 | 3 | 1 | none real: a context is not closed by a device change, the page has no Play element to click, and a rendered sound's channels are one length | 10:00 |
| 43 | W3a (code) | deepseek | 6 | 1 | 2 | 3 | "`web-app-gate.sh` passes `--group-seconds` … to **every** probe invocation. `parseArguments` validates **all** rows"; `catch_unwind` catches nothing on this target | 18:00 |
| 44 | W3a fixed (code) | codex | 2 | 1 | 0 | 1 | "its Bach fixture begins at tick 192, approximately 469 ms of silence … so starting and immediately stopping that buffer still passes the silence assertion" | 4:00 |
| 45 | W3b (code) | codex | 5 | 4 | 0 | 1 | "Subsequent `MidiInput::refresh()` calls invoke the desktop's no-op `ask()`, then skip `read_ports()` because the standing is not `Granted`. Enumeration never runs again" — a desktop regression; and Space that could not stop a take with no preview | 3:00 |
| 45 | W3b (code) | gemini | 5 | 2 | 2 | 1 | "`read_ports()` then returns `true`, causing `wake()` to immediately call `self.say(…)` in the very same turn" — the gone sentence overwritten by the count; that egui makes a label's id from its text was wrong | 16:00 |
| 45 | W3b (code) | deepseek | 8 | 5 | 2 | 1 | "`transport_block`'s `active` is `render_job.is_some() \|\| preview.is_some()`, so the main control still reads and draws **PLAY**" — and that the wasm crate does not compile, on a tree whose gate had run | 17:00 |
| 46 | W3b fixed (code) | codex | 2 | 1 | 0 | 1 | "`/proc/asound/seq/clients` does not exist, so `sequencerTable()` … throws `ToolingFailure`" — a machine with no sequencer stopped the gate the fix was meant to keep running | 3:00 |
| 47 | W5a draft 1 (plan) | gemini | 7 | 5 | 1 | 1 | "`write_wav` calls `to_wav_bytes()`, which materializes each entire uncompressed track in a heap-allocated `Vec<u8>` before writing to disk" — a wrapper round the byte form would have ended streaming on the desktop; refuted: that a trait object does not implement its own trait | 5:00 |
| 47 | W5a draft 1 (plan) | deepseek | 13 | 12 | 0 | 1 | "`to_path_buf` is a `Path` method, unavailable on a generic `impl InstrumentSources`" — the widened render function could not have built the snapshot it needs; and the sentences no test held | 8:00 |
| 48 | W5a draft 2 (plan) | gemini | 7 | 4 | 2 | 1 | "running `cargo test --workspace` on an x86_64 host compiles and executes `evil-wasm-tests` natively" — refuted: the same trait-object claim, compiled and run as a model; and that the CLI's install lacks the test runner | 5:00 |
| 48 | W5a draft 2 (plan) | deepseek | 12 | 12 | 0 | 0 | "`DrumPad::read` and `SampleOscillator::read_wav` today … reject from the header … the wrapper must `std::fs::read` the file first" — the fix for round 1 had moved the same regression one layer up | 7:00 |
| 49 | W5a draft 3 (plan) | deepseek | 9 | 9 | 0 | 0 | "`Sound::from_source` … for every non-built-in reference returns `Sound::file(&base.join(reference))`" — the browser would have asked the set for a path the project never named; the planner's parenthesis said no such sound could exist | 13:00 |
| 50 | W5a (code) | gemini | 4 | 1 | 2 | 1 | "`Path::new("projects").join("projects/lead.json")`" — refuted: a desktop sound's reference is made absolute before it is kept, and assignment already writes the portable form; taken: a bank held twice while it loads | 13:00 |
| 50 | W5a (code) | deepseek | 6 | 3 | 2 | 1 | "CI's compiler will essentially never equal that recorded string" — the only cross-target check was a hash under one compiler, so it checked nothing where it ran; both targets now hold a committed WAV within one bit. Refuted: two findings about files the planner had left out of the artifact | 16:00 |
| 51 | W4 draft 1 (plan) | gemini | 7 | 4 | 0 | 2 | "the main thread's Wasm module must allocate ~300+ MB on its linear heap and memcpy data out of the transferred JS `ArrayBuffer`s" — the draft rebuilt the whole render in memory that can never shrink; one more taken in part | 5:00 |
| 51 | W4 draft 1 (plan) | deepseek | 13 | 11 | 0 | 0 | "A 4.5-minute pad plus ten 3-second percussion tracks … → refused" — the estimate charged every track the longest one's length; and a pre-check that refused projects whose missing file nothing plays; two more taken in part | 9:00 |
| 52 | W4 draft 2 (plan) | gemini | 6 | 6 | 0 | 0 | "the browser fetches and evaluates the glue module *before* line 1 of `worker.js` runs" — a refused import would have left no script to say so; run on gemini-4-hydrogen-high after the default model stopped launching | 6:00 |
| 52 | W4 draft 2 (plan) | deepseek | 10 | 10 | 0 | 0 | "`track_minutes` already returns `timing.seconds × project.sample_rate / 48000`" — the estimate scaled by the rate twice, wrong by up to six; and the take's clock starting seconds before the song | 14:00 |
| 53 | W4 draft 3 (plan) | gemini | 11 | 9 | 1 | 0 | "dropping an executing `Closure` triggers an active borrow/drop panic" — refuted: that the audio context loses its gesture, which W3's spike measured; one taken another way | 7:00 |
| 53 | W4 draft 3 (plan) | deepseek | 10 | 10 | 0 | 0 | "`Worker::terminate()` posts nothing, `try_finish` returns `None` forever" — after a Stop the page would have read cancelling until reloaded; and a take whose render fails taking nothing | 12:00 |
| 54 | W4 (code) | gemini | 8 | 6 | 2 | 0 | "`job.end()` clears `job.worker`, listeners, and deadline, leaving `job.outcome == None`" — a page restored from the back/forward cache would have read rendering until Stop; refuted: that a stop while a take waits leaves the render running, with tests added to hold it. Read in three parts: the whole diff (388 KB) was cut off at about 185 KB | 6:00 |
| 54 | W4 (code) | deepseek | 4 | 1 | 1 | 2 | "the user pays the whole render before being told no" — Resample in the browser rendered and then refused; now refused before anything is gathered. Refuted by the run: that Chromium's own 404 lines fail the worker group | 20:00 |
| 55 | W5b draft 1 (plan) | codex | 6 | 6 | 0 | 0 | "The existing `crates/evil-web/src/keyboard.rs` explicitly covers this interval with `input_since_frame`; the plan does not preserve that condition" — the draft added a leave-page listener beside one that already existed and was better | 2:00 |
| 55 | W5b draft 1 (plan) | gemini | 9 | 9 | 0 | 0 | "None of those can cross the `Files` traits settled in W5b-1 without either copying huge media through wasm `Vec<u8>`" — the seam was shaped around bytes the later batches may never hold; reshaped around files the page holds. One part rebutted on house grounds: a saved baseline the desktop does not keep | 3:00 |
| 55 | W5b draft 1 (plan) | deepseek | 12 | 12 | 0 | 0 | "The default-focus choice makes the unsafe answer the easy one" — the kept-question opened on Yes; and that nothing in the seam woke the application, so a quiet page would never have asked for its file | 6:00 |
| 56 | W5b draft 2 (plan) | codex | 4 | 4 | 0 | 0 | "`Project::validate` calls `validate_part` for every part, and each call scans every note in the referenced pattern" — a size limit bounds nothing; filed as #31 and made the batch's first commit a round later | 2:00 |
| 56 | W5b draft 2 (plan) | gemini | 10 | 10 | 0 | 0 | "`wants_body()` returns only `bool` and `Failed(cause)` carries no `name`" — every sentence about a Save As would have named the old file; and that the body's source was unstated | 3:00 |
| 56 | W5b draft 2 (plan) | deepseek | 11 | 11 | 0 | 0 | "If `dirty` is assigned at `Downloaded`, the document is already clean. The person answers No" — the planner's own state machine cleared the unsaved mark before the question it was asking | 10:00 |
| 57 | W5b draft 3 (plan) | gemini | 11 | 11 | 0 | 0 | "`showSaveFilePicker("Untitled.evil")` fails with `SecurityError` instead of opening a picker" — the retry the planner added a round earlier had no gesture left; two sub-points refuted by the spike's own measurements | 3:00 |
| 57 | W5b draft 3 (plan) | codex | 2 | 2 | 0 | 0 | "Those notes enter `Recorder`, not `Project`; the project still equals the authorization snapshot" — notes played while a file was read would have vanished; two findings, both real | 4:00 |
| 57 | W5b draft 3 (plan) | deepseek | 17 | 17 | 0 | 0 | "The desktop's own `save_project_as` deliberately clears `source_midi` for exactly this reason" — a copy saved in the browser would later have written over the original's `.mid` from the desktop | 12:00 |
| 58 | W5b draft 4 (plan) | codex | 5 | 5 | 0 | 0 | "Clearing the live link when preparing the bytes violates the explicit guarantee that No changes nothing" — two of the planner's round-3 rules contradicted each other | 3:00 |
| 58 | W5b draft 4 (plan) | gemini | 8 | 7 | 1 | 0 | "survives the initial trim (ends in `x`), misses the device-name check, is cut … and is trimmed to `"CON"`" — refuted: that a part can start partway into its pattern | 4:00 |
| 58 | W5b draft 4 (plan) | deepseek | 15 | 15 | 0 | 0 | "The modal question is installed after the frame's input has already been handled" — a click on New in the frame a question opened would have run behind it | 11:00 |
| 59 | validation repair and single parse (code) | gemini | 0 | 0 | 0 | 0 | No findings; verified the validation's equivalence from the diff alone, and said plainly that it could not read outside it | 2:00 |
| 59 | validation repair and single parse (code) | deepseek | 3 | 2 | 0 | 1 | "`IgnoredAny` skips values `serde_json::Value` validated" — a second behaviour difference the planner had not stated; rebutted: that one `Option` per pattern and a sort of already-ordered notes is a cost | 5:00 |
| 60 | W5b-1 round 1 (code, three parts) | deepseek | 27 | 25 | 0 | 2 | the six controls against the plan's eight, twice; recorded and waived | — |
| 60 | W5b-1 round 1 (code, three parts) | gemini | 17 | 15 | 1 | 1 | refuted by the gate: `binds-not-bound` fails as it must in Firefox | — |
| 60 | W5b-1 round 1 (code, part 1) | codex | 2 | 2 | 0 | 0 | — | — |
| 61 | W5b-1 round 2 (code, two parts) | deepseek | 12 | 11 | 0 | 1 | every wait has a deadline; an abandoned write is still never let go | — |
| 61 | W5b-1 round 2 (code, two parts) | gemini | 8 | 8 | 0 | 0 | — | — |
| 62 | arranger marks round 1 (code) | codex | 2 | 2 | 0 | 0 | overlapping parts still cost notes × parts | — |
| 63 | arranger marks round 2 (code) | codex | 4 | 4 | 0 | 0 | a long pattern cut to a bar is charged whole in every part | — |
| 63 | arranger marks round 2 (code) | deepseek | 4 | 4 | 0 | 0 | the chords fixture put under the frame bound with no measurement — five runs then gave 63 ms once | — |
| 64 | arranger marks round 3 (code) | codex | 3 | 2 | 0 | 1 | a pattern name of a million characters is formatted for each part | — |
| 64 | arranger marks round 3 (code) | deepseek | 7 | 2 | 0 | 5 | the selected part can be the one that goes unmarked | — |
| 65 | W5b-1 round 3 (product code, what loses work) | codex | 1 | 1 | 0 | 0 | "A kept-place timeout bypasses protection against abandoned writes" — the one path that lost work | — |
| 65 | W5b-1 round 3 (product code, what loses work) | deepseek | 5 | 3 | 0 | 2 | the same path, and Save during a take, which is older than the batch and filed | — |
| 66 | W5b-2 draft 1 (plan) | codex | 4 | 4 | 0 | 0 | "The unchanged save seam cannot support relinking or destination comparison" | — |
| 66 | W5b-2 draft 1 (plan) | gemini | 9 | 9 | 0 | 0 | Relink left out of the one-at-a-time operations | — |
| 66 | W5b-2 draft 1 (plan) | deepseek | 10 | 9 | 0 | 1 | a save reads its places from a document that New can replace under it | — |
| 67 | W5b-2 draft 2 (plan) | codex | 3 | 3 | 0 | 0 | "Export limits are enforced after unbounded work on the application thread" | — |
| 67 | W5b-2 draft 2 (plan) | gemini | 8 | 8 | 0 | 0 | the never-written shortcut skipped the abandoned-write comparison too | — |
| 67 | W5b-2 draft 2 (plan) | deepseek | 14 | 14 | 0 | 0 | `worker.js` transfers every buffer, and a `Blob` has none | — |
| 68 | W5b-2 draft 3 (plan) | codex | 4 | 4 | 0 | 0 | "Browser-created links can overwrite an unrelated MIDI file on desktop" | — |
| 68 | W5b-2 draft 3 (plan) | gemini | 8 | 7 | 1 | 0 | refuted: New cannot run while a question is open | — |
| 68 | W5b-2 draft 3 (plan) | deepseek | 0 | 0 | 0 | 0 | the run wrote an empty file | — |
| 69 | W5b-2 draft 4 (plan) | codex | 4 | 4 | 0 | 0 | the count refuses exports that succeed today (native-only automation) | — |
| 69 | W5b-2 draft 4 (plan) | gemini | 9 | 8 | 1 | 0 | a CANCEL button that refuses to cancel | — |
| 69 | W5b-2 draft 4 (plan) | deepseek | 12 | 12 | 0 | 0 | the first linked Save writes over the file that was imported | — |
| 70 | W5b-2 draft 5 (plan) | codex | 4 | 4 | 0 | 0 | leaving the page while a file is made is not warned | — |
| 70 | W5b-2 draft 5 (plan) | gemini | 7 | 7 | 0 | 0 | an answer stored and never read leaves its `Blob` | — |
| 70 | W5b-2 draft 5 (plan) | deepseek | 16 | 16 | 0 | 0 | `pattern.length_ticks as usize` is a step of nothing on wasm32 | — |
| 71 | W5b-2 draft 6 (plan) | codex | 2 | 2 | 0 | 0 | "Worker isolation does not protect unsaved work from memory exhaustion" | — |
| 71 | W5b-2 draft 6 (plan) | gemini | 8 | 7 | 1 | 0 | refuted by the tree: a stopped render's worker is terminated | — |
| 71 | W5b-2 draft 6 (plan) | deepseek | 12 | 12 | 0 | 0 | the render's gathering leaves out a muted track's patch, which the export loads | — |
| 72 | W5b-2 draft 7 (plan) | codex | 3 | 2 | 0 | 1 | a place absent when chosen is never compared again | — |
| 73 | W5b-2 (code) | codex | 5 | 3 | 2 | 0 | "Desktop import can redirect a later Save to the wrong MIDI file" | refuted: files left out of the diff it was shown |
| 73 | W5b-2 (code) | deepseek | 7 | 4 | 3 | 0 | a write abandoned during its comparison never settles | refuted: the gate half and untracked files it was not shown |
| 73 | W5b-2, the gate (code) | gemini | 4 | 4 | 0 | 0 | the rows switch skips negative controls on comma-separated input | — |
| 74 | W5b-2 round 2 (code) | codex | 3 | 1 | 2 | 0 | "Export can overwrite the saved project while leaving it marked saved" | the same two refuted again |
| 75 | W5b-3a draft 1 (plan) | codex | 2 | 2 | 0 | 0 | the analyzer drafts a rhythm from silence (filed; the desktop's too) | — |
| 75 | W5b-3a draft 1 (plan) | gemini | 9 | 7 | 2 | 0 | choosing again during a draft shows one file and drafts another | refuted by the tree: a worker a render; `another-release` |
| 75 | W5b-3a draft 1 (plan) | deepseek | 12 | 12 | 0 | 0 | the window given a seam could overwrite a Save in flight | — |
| 76 | W5b-3a draft 2 (plan) | codex | 3 | 3 | 0 | 0 | a read's deadline at the write's rate fails a slow disk | — |
| 76 | W5b-3a draft 2 (plan) | gemini | 8 | 6 | 2 | 0 | Open and Import against the one operation | refuted by the tree: W4's start deadline; the wire is bytes |
| 76 | W5b-3a draft 2 (plan) | deepseek | 12 | 11 | 0 | 1 | adopting during a take leaves the recorder on the replaced project | — |
| 77 | W5b-3a draft 3 (plan) | codex | 2 | 2 | 0 | 0 | a slice of the picked size cannot see a file that grew | — |
| 78 | W5b-3a (code) | codex | 1 | 1 | 0 | 0 | a recording picked during an Open is let go with the replaced document | — |
| 78 | W5b-3a (code) | deepseek | 3 | 2 | 0 | 1 | the gate's other draft roads lose the recording's name | refuted by the dependency and a test: hound refuses no channels before a reader exists |
| 78 | W5b-3a gate (code) | gemini | 2 | 2 | 0 | 0 | the clicks at the limit were written under a mono header | could read only the diff in its prompt |
| 79 | W5b-3a whole (code) | codex | 1 | 1 | 0 | 0 | No to the draft's question sends focus to the roll | — |
| 80 | W5b-3b draft 1 (plan) | codex | 5 | 5 | 0 | 0 | the whole mix's estimate leaves out a muted track a stem unmutes | — |
| 80 | W5b-3b draft 1 (plan) | deepseek | 11 | 11 | 0 | 0 | a refusal has no road to its own sentence | — |
| 80 | W5b-3b draft 1 (plan) | gemini | 6 | 4 | 2 | 0 | `usize` wraps at 4 GiB where this runs and not where it is tested | two of its parts refuted by the tree, one given a row |
| 81 | W5b-3b draft 2 (plan) | codex | 2 | 2 | 0 | 0 | a part is rendered from the song's start and cropped | — |
| 81 | W5b-3b draft 2 (plan) | deepseek | 10 | 9 | 0 | 1 | the planned note scans run on the page's thread in the picker's frame | one moot |
| 81 | W5b-3b draft 2 (plan) | gemini | 7 | 7 | 0 | 0 | extracted files' permissions from made-by and attributes | — |
| 82 | W5b-3b draft 3 (plan) | codex | 2 | 2 | 0 | 0 | a track's sound end is itself a pattern scan for every part | — |
| 82 | W5b-3b draft 3 (plan) | deepseek | 10 | 9 | 0 | 1 | a gibibyte refuses an ordinary song | one deferred to W5b-3c |
| 83 | W5b-3b draft 4 (plan) | codex | 3 | 3 | 0 | 0 | an unsettled write counted by the estimate and not by the worker | — |
| 84 | W5b-3b amendment, the zip on disk (plan) | codex | 4 | 4 | 0 | 0 | a scope's expanded notes exhaust the worker in a short song | — |
| 84 | W5b-3b amendment, the zip on disk (plan) | deepseek | 11 | 8 | 3 | 0 | an abandoned write's private file removed under it, or never | a bound across tabs, eviction and a live project past the open limit rebutted |
| 84 | W5b-3b amendment, the zip on disk (plan) | gemini | 8 | 7 | 0 | 1 | dropping the handle in Rust does not close it | the part's bound was already a sum |
| 85 | W5b-3b amendment, answered (plan) | codex | 3 | 3 | 0 | 0 | a part's repeats of a one-tick pattern uncounted | — |
| 85 | W5b-3b amendment, answered (plan) | deepseek | 7 | 6 | 0 | 1 | the events' bound by track refuses parts no render lays out | the entries' overcount accepted, its sentence made true |
| 86 | W5b-3b amendment, the third run's numbers (plan) | codex | 3 | 3 | 0 | 0 | every event's time walks the tempo map, outside the bound on its work | the kept voices deferred with the events' bound, filed |
| 87 | W5b-3b product diff (code) | codex | 2 | 2 | 0 | 0 | a download's file kept past a reload is never reclaimed in the new session | — |
| 87 | W5b-3b product diff (code) | deepseek | 3 | 3 | 0 | 0 | every store error said as "no store", and one at start latched for the session | the long names shared with codex |
| 88 | W5b-3b product diff, answered (code) | codex | 2 | 2 | 0 | 0 | a mark that could not be read taken for no mark, the download removed inside its hour | — |
| 89 | W5b-3b product diff, third look (code) | codex | 0 | 0 | 0 | 0 | — | nothing found |
| 89 | W5b-3b gate diff (code) | gemini | 6 | 6 | 0 | 0 | a blind wait for the start's sweep, under which a control could pass | its reading tools were refused; it read the diff alone |
| 90 | W5b-3c draft 1 (plan) | codex | 5 | 5 | 0 | 0 | a file parsed once for every instrument naming it, charged once | — |
| 90 | W5b-3c draft 1 (plan) | deepseek | 9 | 9 | 0 | 0 | Export MIDI… posts every file under no bound | two references of one name taken as far as the ruling allows |
| 90 | W5b-3c draft 1 (plan) | gemini | 9 | 8 | 0 | 1 | one held file posted once for each reference | the bound on a MIDI export accepted as it is |
| 91 | W5b-3c draft 2 (plan) | codex | 2 | 2 | 0 | 0 | files of muted and unused instruments posted and uncharged | — |
| 91 | W5b-3c draft 2 (plan) | deepseek | 13 | 13 | 0 | 0 | the chooser as part of the operation never ends where no cancel is said | the bare name losing a project's folder changed what a ruling writes |
| 92 | W5b-3c draft 3, the last look (plan) | codex | 2 | 1 | 0 | 1 | a kept reference and its loaded file as two choices trap Next | the kept voices deferred again, filed |
| 93 | W5b-3c (code, the product) | codex | 2 | 1 | 0 | 1 | two references to one loaded file trap Next | the gate's file was held out of the diff and read as unmigrated |
| 93 | W5b-3c (code, the product) | deepseek | 5 | 3 | 0 | 2 | a queued render loses a file forgotten before it starts | the same two findings of a gate it was not given |
| 94 | W5b-3c (code, the product again) | codex | 2 | 2 | 0 | 0 | loaded kits refuse a MIDI export that never reads a kit | — |
| 94 | W5b-3c (code, the gate) | gemini | 4 | 4 | 0 | 0 | a turn ended on a name hides a duplicate across the wrap | the memory check loosened after a failure went unremarked |
| 95 | W5b-3c (code, the last look) | codex | 1 | 1 | 0 | 0 | a loaded file a section never plays stops the section | — |
| 96 | Tails, kept voices and laid-out work, draft 1 (plan) | deepseek | 9 | 9 | 0 | 0 | the events judgement placed after the estimate's own parts × notes walk | Export MIDI… left unbounded, and a take's end gathered unjudged |
| 96 | Tails, kept voices and laid-out work, draft 1 (plan) | codex | 3 | 3 | 0 | 0 | track audio kept with its release tails across many tracks, which a cache budget never touches | empty repeats cost work and emit nothing |
| 97 | Tails, kept voices and laid-out work, draft 2, the last look (plan) | codex | 5 | 5 | 0 | 0 | a route raises the rendered release past the stored one; delays and inserts extend it further | the exporter's own limits make a dense success row unattainable |
| 98 | Tails, kept voices and laid-out work (code) | codex | 2 | 2 | 0 | 0 | the tempo limit removed on a measurement that had its notes before the changes | a kit synthesized on the page to learn its tail |
| 98 | Tails, kept voices and laid-out work (code) | deepseek | 4 | 2 | 0 | 2 | a part naming a missing pattern divides by zero | a control with no row deferred and filed; a row said unhearable had been heard |
| 99 | W6 draft 1 (plan) | codex | 5 | 5 | 0 | 0 | the loader's await never sees the start's failure, which a spawned task logs | a version made immutable before the sitting that may change it |
| 99 | W6 draft 1 (plan) | deepseek | 13 | 12 | 1 | 0 | the gate's rows re-aimed at the site read a 404 as no marker found | a stale shell: the second copy was removed rather than checked |
| 99 | W6 draft 1 (plan) | gemini | 9 | 9 | 0 | 0 | the fragment's contract contradicted itself: an attribute inside a cut that had to stay byte for byte | shipped claims committed before the sitting |
| 100 | W6 draft 2, the last look (plan) | codex | 3 | 3 | 0 | 0 | a start that finishes after the loader's deadline runs behind the failure screen | the site's bundle not bound to the tree the gate froze |
| 101 | W6 code, two repositories | codex | 4 | 4 | 0 | 0 | a tab opened in the background draws no frame, so the loader's deadline declared a healthy start failed | a reservation manifest that cannot be read counted as not reserved |
| 101 | W6 code, two repositories | deepseek | 5 | 4 | 0 | 1 | the page group now plays and was not preflighted for the tap | rebutted: Firefox's own console line for a refused import, which the run in Firefox did not show |
| 101 | W6 code, two repositories | gemini | 3 | 3 | 0 | 0 | the loader returned silently when the page named no bundle | the shell test tripping on a staging directory |
| 102 | the five owed gate rows (code) | deepseek | 4 | 2 | 0 | 2 | a row's title gave its control's margin as a hundredth where it is a fiftieth | rebutted: a control predicted to trap the worker, and a wait predicted too short, both against a run that had measured them |
| 102 | the five owed gate rows (code) | gemini | 0 | 0 | 0 | 0 | none; its tools were blocked and it read only the diff | — |
| 103 | the Automation panel, draft 1 (plan) | codex | 5 | 5 | 0 | 0 | a value edit that removes and re-adds an event reorders the events sharing its tick, which breaks an RPN's sequence on export | a selection with no control equivalent to the pointer's |
| 103 | the Automation panel, draft 1 (plan) | deepseek | 16 | 16 | 0 | 0 | undo taken before a lane key in one frame leaves the cursor on an event that is gone | the lane's cursor lost across undo, which draft 1 had refused |
| 104 | the Automation panel, draft 2 (plan) | codex | 2 | 2 | 0 | 0 | a position in tick order is not the nth stored event when the stored list is unsorted | a button's command silent with the canvas unfocused |
| 104 | the Automation panel, draft 2 (plan) | deepseek | 7 | 7 | 0 | 0 | adding a tick step overflows at the top of the range | its file arrived without its first four findings: print mode kept only the final message, so it was asked again |
| 105 | the Automation panel, draft 3 (plan) | deepseek | 8 | 8 | 0 | 0 | the undo snapshot stored a cursor that had not been reconciled | Add could write a point at or after a pattern's length |
| 106 | the Automation panel, A-1 (code) | codex | 2 | 1 | 1 | 0 | the status named the mixer parameter remembered, not the lane resolved | refuted: "does not compile", of a diff the planner sent in two halves |
| 106 | the Automation panel, A-1 (code) | deepseek | 8 | 6 | 2 | 0 | a hidden panel's lane takes a key for one frame | refuted twice the same way; the planner's lesson again is to send the whole diff |
| 107 | the Automation panel, A-1, the whole diff (code) | codex | 1 | 1 | 0 | 0 | a held key's undo entry survives focus moving to another editor | — |
| 108 | the Automation panel, A-2, two repositories (code) | codex | 0 | 0 | 0 | 0 | none; a static read from the base checkout, its sandbox would not start in a worktree outside the working set | — |
| 108 | the Automation panel, A-2, two repositories (code) | deepseek | 3 | 3 | 0 | 0 | Start composing still named three regions after the fourth arrived, and a gate row pinned the wrong sentence | a frame row that judged frames after the key's release and passed Firefox by 3 ms |
| 109 | the Automation panel, A-2, the final whole diff (code) | codex | 0 | 0 | 0 | 0 | none | — |
| 110 | the Mixer, draft 1 (plan) | codex | 5 | 5 | 0 | 0 | remapping automation for a moved insert has no one owner in a shared pattern | the control focus returns to is removed by the fourth addition |
| 110 | the Mixer, draft 1 (plan) | deepseek | 12 | 12 | 0 | 0 | the last render's levels do reach the browser, which the planner had denied | one taken in part, against a ruling: the fold stays, as a button |
| 111 | the Mixer, draft 3 (plan) | codex | 5 | 5 | 0 | 0 | a parameter's key runs after the frame's later commands | a last render's levels read for another channel after a track edit |
| 112 | the Mixer, M-1 (code) | codex | 4 | 4 | 0 | 0 | Up, Undo, Up in one frame runs out of order | a click on the fader's rail does nothing |
| 112 | the Mixer, M-1 (code) | deepseek | 5 | 5 | 0 | 0 | a render begun before a track edit clears the mark that its levels are stale | two key tables disagree on modifiers |
| 113 | the Mixer, M-1, the whole diff (code) | codex | 4 | 4 | 0 | 0 | twin tracks reordered keep each other's readings | undo sends focus to a disabled list |
| 114 | the Mixer, the port's amendment (plan) | codex | 3 | 3 | 0 | 0 | all three were of the plan's text and already answered in the code it could not see | its Up, Save, Up had no test |
| 116 | the Mixer, the port and the browser half, the whole diff (code) | codex | 3 | 3 | 0 | 0 | six steps of a hundredth do not store 0.56, so the native gate's own row would have failed | a drag's last move lost when it arrives with the release |
| 116 | the Mixer, the port and the browser half, the whole diff (code) | deepseek | 6 | 6 | 0 | 0 | a pointer moving beside a held key carries input over without end | the gate's count of controls was one short before this batch |
| 118 | the Mixer, the final whole diff (code) | codex | 2 | 2 | 0 | 0 | a levels button is named by its place under the meters, so the render it waits for takes the focus away | two keys in one frame pass the range's end between them |
| 115 | the Keyboard, draft 1 (plan) | deepseek | 10 | 10 | 0 | 0 | notes held from MIDI were not in the set of held notes | asked that every render be equal across builds; equal within one build is what holds |
| 117 | the Keyboard, draft 2 (plan) | codex | 4 | 4 | 0 | 0 | a note's start copies the whole patch, samples and all | one pitch held by two sources is let go by the first |
| 119 | the Keyboard, draft 3 (plan) | kimi | 8 | 8 | 0 | 0 | the draft would have dropped the mask Escape leaves, which the code has today | taken in part: silence already clears the view's sustain |
| 120 | the Pads, draft 1 (plan) | codex | 7 | 7 | 0 | 0 | a save that ends late marks another track's bank saved | a late repeat falls into the next take |
| 121 | the Keyboard, draft 5 (plan) | codex | 6 | 6 | 0 | 0 | a registration that lands after its limit has no owner | a track refused its sound would play the last track's |
| 122 | the Pads, draft 2 (plan) | kimi | 10 | 10 | 0 | 0 | the leave to discard is blind to bank edits, since no draft can exist in a browser today | in a page every yes-or-no dialog answers no |
| 123 | the Synth, draft 1 (plan) | codex | 5 | 5 | 0 | 0 | a file read for a zone lands by index after the zones have moved | a picture's name alone is never read in the browser |
| 124 | live meters, draft 1 (plan) | kimi | 7 | 7 | 0 | 0 | a track moved while the song plays wears another track's bars, on the desktop too | the held sound is dropped as playing starts, and the meters with it |
| 125 | the Synth, draft 2 (plan) | kimi | 9 | 9 | 0 | 0 | a resampled patch is written as text, again for each zone, past what the browser can open | a clean draft left while its file is read is replaced by a twin that takes the answer |
| 126 | live meters, draft 2 (plan) | codex | 2 | 2 | 0 | 0 | a loop shorter than a frame's gap turns unseen | the last part block's peak is never read |
| 127 | the Mixer on eframe 0.38, the whole diff (code) | codex | 2 | 2 | 0 | 0 | a key that is not a dial's pulls a saved value into the dial's range | input carried to the next frame is not guarded when the page is left |
| 128 | the Mixer on the landed upgrade, the whole diff (code) | codex | 2 | 2 | 0 | 0 | after Shift+Tab the focus is asked for a frame before egui moves it, so a save runs ahead of an Up | a fader's rail waited for the release |
| 129 | the Mixer, the final whole diff (code) | codex | 2 | 2 | 0 | 0 | text typed in the frame of a Shift+Tab lands beside the field's old value and not over it | the unit left a dial's name, and a desktop screen reader is given its value as a bare number |
| 130 | the Mixer, the whole diff again (code) | codex | 2 | 2 | 0 | 0 | a hidden window is given its input again, and what was carried went in front of it | a press and a release three points on were two undo entries |
| 131 | the Mixer, the final whole diff (code) | codex | 1 | 1 | 0 | 0 | a new field broke the build with the harness feature, which no default check compiles; the crate upgrade had broken it too | — |
| 132 | the Mixer, the final whole diff (code) | codex | 0 | 0 | 0 | 0 | none; a static read | — |
| 133 | the Mixer, the whole diff with the gate's new time limits (code) | codex | 0 | 0 | 0 | 0 | none; a static read | — |

Totals so far (through W-A1a; W-A1b's nineteen findings and W-A1c's twenty are in the rows above): codex 47 findings, 44 real, two refuted (a lockfile left out of a diff) and one
the planner's own excerpt; deepseek 178 findings, 158 real, thirteen refuted, the rest rebutted on
policy; gemini 51 findings, 32 real, thirteen refuted. On production code the pattern sharpened:
codex found, in three or four minutes a round, every defect that could lose a person's work — the
dead shortcuts, the guard that waited on a key, the corrupted undo stack, the hidden roll; deepseek
found the held-key repeats and the lanes, and was right three times about the view before it was
listened to; on the probe, where a passing gate is the answer to "this cannot run", half of
deepseek's and gemini's findings did not survive it. One lesson is the planner's: "a hold is one
undo entry" was asked for without saying where the entry lives, and four review rounds went to a
mechanism that should never have been built.
