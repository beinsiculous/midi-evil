# MIDI Evil Web — the effort's plan

MIDI Evil in the browser at `/midi-evil/play/`. `docs/web-port.md` is the feasibility record and the
ordered steps; this file is the plan that executes them: the decisions, the batches, each batch's
files and gates, and what each leaves out. Where the two disagree about *what a step is*, the record
wins and this file is corrected; where they disagree about *order, roles, evidence or a step's
gate*, this file wins, because the record says those are this plan's to settle — and the record is
corrected in the same commit that settles this plan (see *The record's corrections*).

Milestone **MIDI Evil Web** in `beinsiculous/midi-evil`: W0 `#2`, W1 `#3`, W2 `#4`, W3 `#5`,
W4 `#6`, W5 `#7`, W-A `#8`, W6 `#9`. Branch `jesse` throughout.

**Status: SETTLED by Jesse, 2026-11-24 (v4, committed `b1d2a8f`). W0 PASSED the same day —
`coordination/web/w0-result.md`. Next: W-A1's section is re-detailed from that result and reviewed
before it is handed off; W1 to W6 and W-A2 likewise, each before it starts.** Rounds 1 and
2 (`codex`, and `deepseek` standing in for `kimi`, which has no credential on bob-ross) are answered
in `review/web/rebuttal-1.md` and `rebuttal-2.md`.

**What this plan settles and what it does not.** W0 and W-A1 are planned here in full. W1–W6 and
W-A2 are planned here as *constraints* — what each must do beyond the record, found in review — and
each gets its own full section, with files and gates, in a revision of this file that goes back
through review after W0's result. Settling this plan authorises W0 and nothing after it.

## Decisions

- **D1 — Roles.** Claude Fable plans; **Claude Opus 5.5 builds each batch from a handoff** (Jesse,
  2026-11-24), and the planner takes the result back as `handoff-loop` § 3 says; a vendor never reviews
  its own vendor's work, so every plan revision and every diff goes to `kimi` (`deepseek` when kimi
  is out); `codex` (Astra) joins wherever a screen is in it — this plan, W0's result, W-A1, W-A2,
  W6; `gemini` joins where a harness, fixture or public seam changes — W0's result and probes, W1,
  W2, W-A2, W4, W5. Jesse adjudicates every finding and is the ears of every screen-reader gate (D4).

- **D2 — Order: W0, W-A1, W1, W2, W-A2, W3, W5a, W4, W5b, W6.** *(Ruled by Jesse, 2026-11-24.)* The record lists
  W-A after W5; this plan splits it and moves the native half forward. **W-A1** is the production
  keyboard model and its announcements, natively — it needs nothing from W1–W5, it is worth shipping
  on the desktop whether or not the port ever does, and it is the part most likely to change shape
  under review, so it should not be found out last. **W-A2** is the web bridge on W0's mechanism and
  needs the web crate, so it follows W2. Both close under `#8`. W5 is split because W4's gate needs
  bytes in and bytes out (D10). One batch is out at a time.

- **D3 — W0 is throwaway, on a branch that is never merged; its probes are not.** The spike's
  application code lives on `spike/w0-accessibility`, pushed, never merged into `jesse`, and kept
  until W6 ships. What lands on `jesse` is `coordination/web/w0-result.md` and
  `coordination/web/probes/` — the two probe scripts and a README saying how to run them — because
  D4's mechanical evidence is only evidence if it can be regenerated against W-A1 and W-A2.

- **D4 — A screen-reader gate has two kinds of evidence, and needs both.** *(Ruled by Jesse, 2026-11-24.)*
  *Mechanical:* a transcript an agent can produce and re-run — natively, the AT-SPI tree and its
  events read through `gi.repository.Atspi` while keys are delivered; in the browser, Playwright's
  accessibility snapshot and the bridge's text after each key. *Human:* Jesse performs the same
  sequence with Orca and says what he heard. The transcript makes the gate repeatable; it does not
  replace the ears. A gate with only one of the two is not passed — if no agent-driven way to deliver keys can be
  found, the half is *blocked* until Jesse waives the transcript in writing. A batch's timebox clock
  stops while it waits on a sitting.

- **D5 — One source of strings, with a stated context.** What a note, a part, an instrument or the
  transport *says* is produced by one function per thing in the `midi-evil` library, and every
  mechanism — the native accessibility node, the web bridge, the visible status line — reads it.
  A note's description takes the meter and **the origin it is described from**: in the roll over a
  unique timeline, the song's bar and beat; in the roll over a shared pattern, the position *within
  the pattern*, and the string says so ("pattern bar 1 beat 3"), because the same pattern sounds at
  several song positions and naming one of them would be wrong for the others. The arranger
  describes a part's placement in song time. An edit to a shared pattern says how far it reaches
  ("deleted; shared by 3 parts"), because a sighted person sees the repeated blocks and a listener
  does not. The string tests carry a shared-pattern case.

- **D6 — The piano roll is one focusable widget with a note cursor, not a node per note.** The roll
  paints only what the viewport shows, so per-note nodes would make off-screen notes unreachable.
  The roll takes focus as a whole, keeps a cursor over the notes in time order, scrolls the cursor
  into view, and exposes the cursor's note so that it can be **read again on demand** — on both
  surfaces (D11). Natively that is the roll's *description*, not its value: AccessKit's AT-SPI
  adapter exposes only numeric values, and a string value on a custom node reaches nothing (W0
  step 1, 2026-11-24). **The cursor names a note, not an index.** The notes are stored in insertion
  order and the selection today is an index into them (`RollState::selected_note`), while Clean
  overlaps re-sorts the vector (`evil-project/src/sequence.rs:121-132`) and undo replaces it. So the
  cursor walks the notes ordered by start, then pitch, then index; and after any change it did not
  make itself — a toolbar operation, undo or redo, a replaced document — it finds its note again by
  value, or, failing that, resets to none and says so. It never silently points at a different
  note. W0 may overturn the single-widget shape; the result says whether it held.

- **D7 — Upstream web AccessKit is not waited for.** eframe 0.37.0, the newest published, still
  discards the update on the web (`src/web/app_runner.rs:403`, checked 2026-11-24).

- **D8 — The eframe version does not move during this effort** unless a batch's gate cannot be met
  on 0.35; a bump is its own batch, and its gate is the native suite, the native gate **and the web
  gate in both browsers** — W0-web's until W-A2's production gate exists, that one after, since the
  spike's harness goes when W6 ships — the web mechanism leans on eframe's private internals (its hidden text
  entry, its Tab handling, when it takes the frame's output), and a bump that breaks them must not
  be found out at W-A2.

- **D9 — Every batch re-verifies its own section against the tree before it starts**, as its own
  commit. Line numbers below are as of 2026-11-24, `jesse` at `252990b`.

- **D10 — Rendering in the browser runs in a Web Worker.** *(Ruled by Jesse, 2026-11-24.)* The record's W4 says
  "inline or chunked, with a worker later if needed". Neither inline nor chunked can meet its own
  gate: `RenderJob::spawn` (`render_job.rs:57-66`) runs one synchronous closure, and under it
  `evil-render` synthesises and mixes whole buffers in synchronous loops, so the page freezes for
  the length of the render — input and the accessibility bridge with it — and chunking between
  tracks does not bound one long track. Making synthesis resumable would mean threading yield
  points through `evil-synth`'s deterministic core for the browser's sake. A dedicated worker
  running the same wasm module — project and resolved sources in as bytes, PCM out as bytes — needs
  no atomics and no COOP/COEP, leaves the DSP crates untouched, and takes the recovery analysis the
  same way. That is why W5 splits: **W5a** is the byte interfaces (the resolver in place of
  `patch_base: &Path`, the byte twins, `create_draft` on bytes), **W4** is the worker on top of
  them with a wasm-side gate, **W5b** is the browser's dialogs, saves and downloads.
  *(Corrected with W4's section, 2026-11-30: the worker runs not "the same wasm module" but a
  second, small module built from the same render crates — the spike's finding 1.)*

- **D11 — The two surfaces are held to the same bar: queryable state, not only passing speech.**
  Natively the roll's value can be read at any time. On the web a live region alone cannot: a
  visitor who returns to the canvas has nothing to re-read, and a held arrow key overwrites a polite
  region faster than it is spoken. So whatever mechanism W0-web picks must offer both an
  announcement on change and a way to read the current thing on demand, and its gate tests both.

- **D12 — The page exposes only what passed.** *(Ruled by Jesse, 2026-11-24.)* The record's bar is that *every
  exposed editing workflow* is keyboard-operable and announced; its nine-step sequence is the
  minimum regression, not the bar. So W6's gate is an **inventory**: every workspace and editing
  surface the web build shows is listed, and each either has passed its own keyboard-and-announced
  gate or is not shown in the web build, with the page saying which parts of MIDI Evil are
  desktop-only for now. Classified by the application's own views (`workspace.rs:7-15`): the
  first release shows **Song** (the arranger and the track panel) and **Notes** (the piano roll),
  with the instrument list, the transport and the project file commands; it holds back **Mixer**,
  **Synth** (the patch lab), **Keyboard**, **Pads**, and the Notes view's **Automation** panel, until
  each has its own batch and its own gate. Every shown surface has a named sequence in a batch's
  gate (W-A1's, below) — the inventory is checked against those, and a surface with no sequence is
  not shown. Filing an issue is not a way to ship a pointer-only surface. **Browsers:** Chromium and
  Firefox are gated; WebKit is not — these machines have no Safari and no VoiceOver, and a Linux
  WebKit build would prove little about either — so the page says which browsers it was tested in.

- **D13 — A save is a statement about one revision of one document.** In the browser a save
  completes later than it starts, and the native `save_to` (`app.rs:797-845`) both replaces
  `self.project` with the saved copy and clears the dirty state. W5b therefore gives every save a
  document identity and a revision: a completion clears dirty only if the document is the same one
  and unchanged since the snapshot was taken, never replaces the live project with the snapshot,
  and is ignored if New or Open happened in between. **What counts as
  completion is named per path:** where the File System Access API exists, the write's `close`
  resolving; for a download, nothing the browser reports — so a download never clears dirty by
  itself, and the application asks, in a keyboard-operable and announced prompt, whether the file
  was kept. **One save per document is in flight at a time**; a second is refused with a message
  until the first ends, so an older write can never land on top of a newer one. W5b's gate: edits, a
  MIDI take and a replaced document while a completion is pending; a second save refused; a
  cancelled and a blocked download (the `.evil` and its `.mid` are two files); and the reopened
  destination inspected, not only the dirty flag.

- **D14 — The browser owns some keys, and the web build says so.** Ctrl/Cmd+N cannot be taken from
  Chromium; Ctrl/Cmd+O and S, Alt+Left/Right (history) and Ctrl+Left/Right vary by browser. The
  keyboard model is therefore designed so that **every command is reachable without a
  browser-owned chord** — through the menus and through chords the browser leaves alone — and the
  help text is generated per surface, so the web page never advertises a chord that opens a
  browser window. **A chord a browser keeps is not bound at all in
  the web build** — compiled out, with a row asserting it does nothing — and the path that
  replaces it is named: Alt+Left/Right cycles a track's sound natively and is the browser's Back.
  Which chords a browser keeps cannot be learned from Playwright, whose synthetic keys go
  to the page past the browser's own handling: those rows of the table are Jesse's observation in a
  real browser, each row marked with how it was obtained. W-A2 owns the web binding set.

- **D15 — Private tools stay private to this repository.** The engine pins wasm-bindgen 0.2.126 and
  its `build_wasm.sh` hard-fails on any other CLI; this repository's lock resolves 0.2.129.
  Installing 0.2.129 over the machine's CLI would break every game's web build. MIDI Evil's CLI is
  installed under this repository's ignored `target/tools/`
  (`cargo install wasm-bindgen-cli --version <lock's> --locked --root target/tools`) and its scripts
  call that path, never the one on `PATH`. The install is W0-web's first step, not W2's.

## The tree today (2026-11-24, `252990b`)

What the record's evidence table and its 2026-11-12 addendum need corrected before any batch acts on
them. Each was grepped today.

- **Baseline.** `cargo test --workspace` on bob-ross: 317 passed, 0 failed. `cargo check --target
  wasm32-unknown-unknown` passes today for all seven library crates — `evil-project`, `evil-synth`,
  `evil-beats`, `evil-render`, `evil-performance`, `evil-exports`, `evil-imports` — so the port's
  compile work is entirely in `crates/midi-evil`. `compat/` is absent on bob-ross; it lives on Iroh.
- **Modules.** `main.rs:1-26` declares 26 modules (the record says 24).
- **Dialogs.** Eight direct `rfd::FileDialog` uses: `beats/bank.rs:26,49,65,153`,
  `recovery.rs:61,76`, `patch_lab.rs:501,633`. `file_dialog()` is defined at `app.rs:1315` and
  called twelve times: `app.rs:552,741,785,879,893,919,1328,1340,1356,1366` and
  `app/sounds.rs:73,116`; the two at `app.rs:1356,1366` are `pick_folder`. Four confirms compare
  `MessageDialog` with `Yes`: `app.rs:380`, `beats/bank.rs:11`, `app/sounds.rs:29`,
  `app/drafts.rs:92`.
- **Clocks.** Four `Instant::now` calls — `beats.rs:241`, `beats_player.rs:61`,
  `app/recording.rs:35,81` — and the types that hold them (`beats.rs:88`, `beats_player.rs:29,37`,
  `app.rs:71`). The record's `app.rs:931` site no longer exists.
- **Threads.** `render_job.rs:61` and `recovery.rs:85`.
- **Audio out.** Three places open the device, each on a different gesture: `preview.rs:96` (Play),
  `beats_player.rs:56` (a pad), `live_player.rs:34` (a piano key).
- **Microphone.** `sample_recorder.rs` records through `cpal` directly; `patch_lab.rs:106` is its
  one caller. The record lists microphone capture under *Out* but names no seam for it.
- **The transport is not in `transport.rs`.** That file is the section range (start, end, repeat).
  The transport a person reads is drawn in `app/chrome.rs`: the playing state at `:150-174`, the
  tempo `DragValue` at `:191-204` with its "TEMPO" caption as a separate unassociated label, and the
  position at `:218-231`, drawn only when the window is at least 1160 points wide and changing
  every frame while playing.
- **Keys already taken natively:** Ctrl/Cmd+N, O, S, Z, Y and Shift+Z (`app.rs:390-415`);
  Alt+Left/Right cycles the sound (`app.rs:418-427`); Space toggles the transport (`app.rs:429`);
  the computer-keyboard piano takes A W S E D F T G Y H U J K O L P ; ' and Z, X, Escape
  (`keyboard.rs:13-30,166-184`); the pads take Z X C V A S D F Q W E R 1–4 and Escape
  (`beats.rs:19-34,245`); Delete acts in the roll, the automation lane and the mixer lane when
  *hovered* (`piano_roll.rs:373-375`, `automation.rs:396`, `mixer_automation.rs:286`).
- **The accessibility tree, as it is** (W0 step 1, `review/web/w0/baseline-tree.txt`): ninety
  nodes, all direct children of one unnamed frame, sixty-one focusable, fifteen anonymous — Save,
  the tempo, the meter, START BAR and LOOP END, the project and track names, the MIDI and SOUND
  combo boxes among them. The playing state and the position are labels focus never reaches.
  AccessKit builds no tree at all until the session's `ScreenReaderEnabled` is true.
- **Toolchain on bob-ross.** `wasm32-unknown-unknown` is installed; the CLI on `PATH` is 0.2.126,
  the engine's pin (D15). Orca is at `/usr/bin/orca`; the session is Wayland; `Atspi` 2.0 imports.

## W0 — the accessibility spike (`#2`)

Decides whether the port runs at all, and on which mechanism. Throwaway (D3). Two halves on the
real `piano_roll.rs`; the native half runs first because the web half reuses its keyboard prototype
and its strings.

**Timebox.** Two working sessions per *mechanism tried*, not per half, the clock stopped while
waiting on Jesse (D4). Proving the instruments — the build, the CLI, key delivery, the probe — is
outside the clock: an overrun there extends the half and is never a verdict. The browser-key table
is separable and may follow the web half's verdict. A half that cannot reach its gate in that time is written up as
what was tried, what blocked, and what a third attempt would need. **"Not reachable" is a verdict
about accessibility, and only Jesse gives it**: a half blocked by tooling, by a file boundary, by
key delivery or by a focus detail with a known remedy is written up as *blocked*, not as *not
reachable*.

### W0-native

1. **Prove the instrument before the experiment.** Build the application as it is. Dump the AT-SPI
   tree with the roll open and record which controls have a role, a name and a value, and which are
   anonymous — the baseline the result quotes. Then prove key delivery: the session is Wayland, and
   AT-SPI's key synthesis is built on XTest, which may not reach a Wayland-native window. Deliver
   one Tab and see the focused node change. If it does not, pick the first of these that works and
   name it in the result: run the application under XWayland (`WAYLAND_DISPLAY` unset) for the
   probe; `ydotool` over uinput; or — blocked under D4 unless Jesse waives it — a person types while the script only reads. Then
   prove speech: Orca announces focus changes, and it is not established that it announces a value
   changing on a focused custom node, or that egui 0.35 exposes a live region at all (its sources
   set none). With a ten-line change, try in order and record which produced speech: a value change
   on the focused node; a status node marked live through `accesskit_node_builder`; re-describing
   the focused node. If none speaks, that is a finding for the result now, not a surprise at the
   gate. No prototype work starts until a key is seen to arrive and one announcement is heard.
2. **Prototype** on the spike branch, in `piano_roll.rs`, a new description module, and a new
   transport-readout module — a function of a small plain state struct (playing state, tempo,
   position) that `app/chrome.rs` fills from the real application and calls. The readout is
   extracted so that the web half can include the *same file*; the spike never invents a transport:
   - the roll's painted area becomes focusable and shows a visible focus indicator; Tab and
     Shift+Tab are never consumed by it;
   - the note cursor (D6): Left/Right to the previous/next note in time order, Home/End to the
     first/last; at either end the cursor stays and says so; moving it selects the note and scrolls
     it into view;
   - on the selected note: Up/Down change pitch by a semitone and Shift+Up/Down by an octave,
     **clamped to 0–127** (`Note.pitch` is a `u8`; a note at 127 stays at 127 and says so);
     Ctrl+Left/Right move it by one snap, **saturating at tick 0 and at the pattern's last snap**;
     Shift+Left/Right change its length by one snap, **never below one snap**;
   - Enter adds a note one beat long: after the cursor's note at its pitch, or, **with no cursor or
     an empty roll, at tick 0 on middle C**; in a shared pattern, **if that start is at or past the
     pattern's end the note is not added and the roll says there is no room** — a note starting
     there fails `Pattern::validate` (`evil-project/src/pattern.rs:54`) and the project could no
     longer be saved;
   - an arrow held down moves once per repeat: the roll counts presses (`num_presses`), it does not
     ask only whether the key was pressed this frame; Delete removes the selected note when the roll *has
     focus*, not when it is hovered, and moves the cursor to the next note, else the previous, else
     to none — and an empty roll says it is empty;
   - the roll gets a role and a name that begins "Piano roll" — it is an anonymous `unknown` node
     today — and **takes focus when clicked**, which egui does only for text fields: without it a
     pointer selection is something no key can act on;
   - it takes both arrow axes with egui's focus-lock filter, without which an arrow key
     moves focus off it; Tab stays unfiltered;
   - **F6 and Shift+F6 move focus between the regions** — the toolbar, the side panel, the editor —
     because the roll is about sixty Tab stops into a flat tree of ninety ungrouped nodes, and a
     gate that reaches it only by sixty Tabs, or only through the probe's own focus call, has not
     shown it is reachable (WCAG 2.4.1);
   - D5's description for a note and for the transport, and their exposure by the two means step 1
     found on the bus: the roll's *description* carries the cursor's note (readable at any time,
     and its change is an event), each edit also goes to a separate polite live node (which emits
     `object:announcement`). **Heard by Jesse, 2026-11-24, Orca 49.4:** a change to the focused
     roll's *name* is spoken on every key ("Piano roll, step 1", "Piano roll, step 2"); the
     description's change and the live node's announcement, raised by the same key, were not heard.
     So the cursor's note goes in the roll's name, after "Piano roll", and that is the mechanism;
     whether the live node speaks when the name does *not* change in the same frame — the "no room"
     and "already the last note" messages need exactly that — is the prototype's first check. The
     transport is read
     **on demand** — one focusable, named readout giving state, tempo and position — never
     announced on repaint, and present at every window width. The tempo control gets its name.
   These chords avoid every native key under *The tree today*; D14's browser pass is W0-web's.
3. `coordination/web/probes/atspi-probe.py`, extended from step 1's: finds the roll and the
   transport readout, reaches the roll with F6 rather than its own focus call, delivers the gate's
   keys — modifier chords included, which step 1 left untested — and prints the name, role,
   description and announcement after each. It runs the application under XWayland on a private
   accessibility bus, because that is the only way found to deliver a key to this application and
   nothing else (`XSendEvent` to its own window); Jesse's sitting runs it as the desktop does, and
   the result names both setups.
4. Jesse performs the gate with Orca.

**Gate (native):** keyboard-only, and then with Orca — focus the roll; select an existing note and
get its pitch and timing; change its pitch and its start; delete it; read the transport's state,
tempo and position. Then the edges: Up on a note at pitch 127; Ctrl+Left on a note at tick 0; Enter then Delete in an
empty pattern; Enter after the last note of a full shared pattern; and select a note, press Clean
overlaps, return to the roll and delete — the note deleted is the one that was selected. No panic
in a debug build, and each says what happened.
Both kinds of evidence (D4).

### W0-web

A scratch crate on the spike branch at `spike/roll-web/`: listed in the root manifest's `exclude`
and carrying its own empty `[workspace]` table, so cargo builds it standalone and the release audit
never sees it; its `Cargo.lock` copied from the root's so wasm-bindgen resolves to the same version
as D15's CLI. A `cdylib` on `eframe::WebRunner` that includes by `#[path]` the spike's
`piano_roll.rs`, `theme.rs`, the description module and the transport-readout module, fed by a
harness-side state struct — any new `crate::`
path the spike's roll gains is added to that list in the same change — over the Bach invention
imported with `evil_imports::import_midi`. Built with D15's CLI at `target/tools/bin/wasm-bindgen`, installed as this half's first step.
Served from a local directory; nothing is synced to the site.

Mechanisms, tried in this order, stopping at the first that passes the gate:

1. **The application's own keyboard model, a live region, and a readable element.** The page gives
   the canvas a name and `role="application"`. The application writes D5's strings through
   `web-sys` to two elements beside the canvas: an `aria-live` region for changes, and a named,
   focus-synchronised element holding the *current* description, which is what a returning visitor
   or a "where am I" key reads (D11). egui already describes every focus change of a standard
   control (`PlatformOutput::events`, `OutputEvent::FocusGained` with a `WidgetInfo`,
   `egui-0.35.0/src/data/output.rs:134`); whether those can be read from inside `update` on the web
   before the runner drops them is the first thing this half finds out.
2. **A DOM twin.** Hidden, focus-synchronised DOM elements mirroring the focused control with a real
   role and value. Tried only if (1) fails the gate — it is a second representation to keep true.
3. **A full tree from egui's AccessKit update**, bridged into the DOM. Recorded as considered;
   attempted only if (2) fails and Jesse says to spend the time.

**The focus boundary is its own item, under every mechanism.** egui handles Tab for its own
traversal, and whether Tab from its last widget reaches the page depends on whether eframe's web
input prevents the default. If it traps, the remedies are tried in order and the one used is named:
release Tab to the browser at egui's first and last widget; a visible, focusable "leave the editor"
control and a documented chord. A trap with an untried remedy is *blocked*, never *not reachable*.

**The browser-key pass (D14).** For each chord in the model and each native global shortcut, in
Chromium and Firefox: does the application receive it, and does the browser also act on it. Chords
the browser may own are pressed by Jesse in a real browser during the sitting; the probe covers only
the rest. Each row says how it was obtained. The table goes in the result.

**Gate (web):** in Chromium and in Firefox, keyboard-only and then with Orca — the native gate's
sequence and its edges; **focus enters the canvas and leaves it by keyboard alone**, in both
directions (WCAG 2.1.2); **a held Right arrow across twenty notes** ends with the last note's
description readable, and nothing spoken is wrong for the note the cursor is on; **leaving the
canvas and returning** lets the visitor read the current note without moving the cursor. Both kinds
of evidence (D4): the transcript comes from `coordination/web/probes/web-probe.mjs`, run with the
site's Playwright, which presses the keys and prints the accessibility snapshot and both elements after each. The held
key is driven two ways: one repeat-flagged keydown per animation frame, which is how a real held
key arrives, asserting the description after each; and twenty in a single frame, which must also
move twenty notes.

### W0's result

`coordination/web/w0-result.md`, tracked, reviewed with the probes by `kimi`, `codex` and `gemini`
before it commits:

- the verdict — the mechanism W-A1 and W-A2 build on; or *blocked*, with what would unblock it; or,
  from Jesse, "not reachable";
- per half: what was built, the gate's transcript quoted, what Jesse heard, what failed first;
- how keys were delivered natively; the focus-boundary remedy used; the browser-key table;
- whether D5, D6 and D11 held, and the keyboard model as it stood at the end, chord by chord, edges
  included;
- which standard egui controls came through unnamed, by module;
- anything the later batches must change because of it.

A "not reachable" verdict parks W1–W6 and W-A2: the milestone's issues are labelled parked and the
site's `/midi-evil/` sentence is corrected. W-A1 is then Jesse's separate call.

**Leaves out:** the arranger, the instrument list, creating a project and saving; any change to
`jesse`'s application code; any site change.

## W-A1 — the keyboard model, natively (`#8`, first half)

**Status: SETTLED by Jesse, 2026-11-24, re-detailed from `coordination/web/w0-result.md`.** Line
numbers are `jesse` at `fc2713a`. The result's two sections of requirements — what the spike's
review found, and what the result's own review added — are this section's inputs; where one becomes
a gate row it is named **R-n** below so nothing is carried as prose only.

Native only: nothing here compiles for `wasm32` or touches the site. Three batches, one out at a
time, each built by Opus from a handoff, reviewed (`deepseek` for `kimi` while kimi has no
credential on bob-ross, `codex` for the screen, `gemini` for the probe), and committed before the
next is handed off. Each batch's gate is the mechanical transcript **and** a sitting (D4): the
probe's rows run under XWayland on a private bus and say so; Jesse's sitting is Wayland-native and
is the only evidence from the configuration people run.

### The design, which all three batches share

- **One module says things.** `speech.rs` (new): `describe_note`, `describe_part`, `describe_track`,
  `describe_transport` — pure functions of the model and a stated origin (D5) — and nothing else.
  Unit-tested as strings, the shared-pattern and 6/8 cases included.
- **One module speaks them.** `announcer.rs` (new) owns the two channels W0 proved and the rule
  between them, so no widget hand-rolls it:
  - a focused widget's **name** is state: what the cursor is on *now*, and nothing else. **An
    outcome never goes in a name** (R-5);
  - an **outcome** — "Removed.", "Nothing after this one.", "Added." — goes to the polite live node.
    When an outcome and a name change come from one key, the outcome goes out in that frame and the
    name's change in the next, **with a repaint requested**, since in egui's reactive mode the next
    frame otherwise may not come (R-7);
  - **a held key says where it came to rest, once.** A name that changes on every repeat is twenty
    interrupted utterances, or a queue that is still reading an earlier note when the person
    presses Delete on a later one. While a key is repeating, the focused name is not republished;
    when the hold ends, the resting item's name is published once. The visible status line keeps
    up throughout. An outcome identical to the one just announced within the same hold is not
    repeated. (W0's sitting did not judge a held key; W-A1a's does, and may overturn this for a
    bounded rate instead.) A hold ends on the key's release, **on the widget losing focus, or on any key event
    that is not a repeat** — a release that happens in another window never arrives (R-7).
- **One shape for a custom editor.** A custom-painted editor is one focusable widget with a role, a
  name that begins with what it is, a cursor, a focus-lock filter on both arrow axes with handled
  keys **consumed** (R-2), focus on click, and Tab never taken. The roll and the arranger are both
  this; the edits are pure functions of `(model, cursor, key)` returning the new cursor and an
  outcome, and the pointer path calls the same edits.
- **A cursor is an identity, not an index — and identity is kept by whoever changes the list, not
  guessed afterwards.** Notes and parts have no ids in the model, and two rounds of review showed
  that no comparison of the list before and after can tell a note from its twin, an edit in place
  from a different track arriving at the same index, or a moved note undone. So every way the
  edited sequence can change is one of five kinds, and each says what happened to the cursor:
  1. **The editor's own edits** — a key, a toolbar button, a pointer gesture, the inspector's
     fields — are functions that return the new cursor. No reconciliation.
  2. **Undo and redo restore the cursor with the project.** `EditorHistory` (`history.rs`) keeps
     whole `Project` snapshots; each gains the editor's selection as it was — view, track, part,
     cursor — and restoring a snapshot restores that selection (less the view: see W-A1a's
     outcome). The selection stored with a
     snapshot is the one captured **at the start of the frame, beside `previous_project`**
     (`finish_project_frame`, `app.rs:854-875`) — the selection that belonged to that project, not
     the one the edit left behind; the state being left is stored with *its* selection, so redo
     returns to it. Undo during a take goes the same way: the take's `recording_snapshot`
     (`app.rs:259-278`) carries the selection captured when the take began. Undoing a move puts the cursor
     back on the note where it was; undoing the insertion of a twin puts it where it was before
     the twin existed (R-6, R-9); undoing a duplicated track cannot leave the cursor on whichever
     track now has that index (R-15).
  3. **A change of what is being edited** — another track, part or pattern selected, a document
     opened or replaced, an arranger command that changes which sequence the roll shows — resets
     the cursor to none. The cursor carries its context (document generation, track, part,
     pattern) and is never compared across a different one.
  4. **A whole-sequence operation the editor starts** — Quantize, the transposes and Clean overlaps
     with no selection, Paste — keeps the count or grows it, and may re-sort. The cursor follows
     its note only when the note is unique by value before and occurs once after; failing that,
     and only when the count is unchanged, when it is unique by start and pitch on both sides
     (Clean overlaps shortens the notes it re-sorts); otherwise it is cleared.
  5. **Anything else** — a take adding notes under the editor — is treated as kind 4.
  Whenever the cursor is cleared by anything but the person's own selection, the roll says "The
  selection was reset." It never silently points at a different note.
  **The toolbar's buttons that edit one note** — Earlier, Later, Shorter, Longer, Delete — act on
  the cursor and are disabled without one; they do **not** inherit the older buttons' convention
  that no selection means every note, which would turn a second press into an edit of the whole
  track.
- **Keys are dispatched once, in the order they arrived.** Today `StudioApp::ui` runs the global
  `shortcuts()` before any editor is drawn, so Delete then Ctrl+Z arriving in one frame is undone
  first and deleted second: the wrong result, from fast hands or one slow frame. Key events are
  walked once per frame in order, each going to the focused editor if it takes that chord and to
  the global commands if not, each consumed by whoever handles it. Counting presses per key cannot
  do this; W0 already found it cannot tell Right from Ctrl+Right.
- **Escape clears the cursor, and says what that means.** The older toolbar commands — Quantize,
  the transposes, Copy — act on the selected note, or on every note when none is selected, and a
  keyboard that can only ever select makes the second meaning unreachable. With a cursor, Escape
  clears it and the roll says "No note selected; Quantize, transpose and Copy apply to all notes";
  without one, Escape is egui's own.
- **Commands refuse what recording forbids.** The arranger's pointer controls already stop
  structural edits during a take (`allow_structural_edits`, `app.rs:1495`, `arranger.rs:22`),
  because the recorder holds its target by index. That check moves to the shared command boundary,
  so a key or a button cannot do what a click may not; a refused command is announced.
- **Regions.** Toolbar, side panel, editor: each a named group in the accessibility tree, so the
  ninety flat nodes become three sets, and **F6 / Shift+F6** move between them. A widget's region
  is known from the panel it was built in, never from its rectangle (R-3), and a region's stop
  that no longer exists falls back to that region's first focusable widget (R-8).
- **Delete has one owner: the focused editor.** `piano_roll.rs:373`, `automation.rs:394` and
  `mixer_automation.rs:284` all gate Delete on *hover* today; all three move to focus, so one
  keypress can never delete in two places (R-4). Moving the predicate alone would break the lanes:
  they are `click_and_drag` painters that never take focus, so a pointer user who clicks a point
  and presses Delete would delete nothing — or a note, if the roll still held focus. Both lanes
  therefore **take focus when a point is clicked or dragged** and consume the Delete they handle.
  That much of the custom-editor shape, and no more: their keyboard *editing* stays held back.
- **Every edit has a command that is not a chord.** D14 says every command must be reachable
  without a chord a browser may keep, and Ctrl+Left/Right is such a chord. The roll's toolbar
  already has Quantize, the transposes, Clean overlaps, Copy and Paste; it gains Earlier, Later,
  Shorter, Longer, Add and Delete, each calling the same edit as its chord.

### W-A1a — the roll, the announcer, the regions — DONE 2026-11-24

Built by Claude Opus 5.5 over five passes; 419 tests, the native gate green three runs running, and
Jesse's sitting passed: "yep it passes, speaking at rest is fine". What differed from the section
below, and what it leaves the next two batches:

- **Undo and redo do not restore the view.** The design's kind 2 said they would; that is
  withdrawn. The workspace is where the person is, not what was selected — and restoring it let a
  key later in the same frame edit a roll no longer shown. They restore track, part and cursor.
- **One undo entry per hold is a rule of the history, not of the frame.** The first attempt
  postponed the end-of-frame bookkeeping while a nudge was held, and four defects came out of it —
  the unsaved-changes guard waiting on a key, batches spanning different keys, the toolbar's Undo
  corrupting the stack, Save As recording an unrebased snapshot. `EditorHistory::record` now takes
  the gesture an edit belongs to and does not push when the entry on top is the same gesture's; a
  roll key's edit is recorded in the dispatch, at that key; every frame ends as it always did.
  Left as it is: a hold that crosses a Save As is two entries.
- **A repeat is not a new command.** Only the cursor's moves and the nudges act on a key's repeats.
- **The dispatch asks whether a text field is being edited**, not whether anything has focus, and a
  focused text field keeps its own undo; nothing is claimed behind an open menu or window; keys
  after a Tab in the same frame do not reach the editor being left.
- **R-17's first fixture was wrong** — moving C 5 onto B 4's start re-sorts nothing; the gate moves
  B 4 before C 5 instead. **R-7's first press publishes its name**; the hold begins at the first
  repeat.
- **The transport chord is plain `I`.** The lanes are named ("Automation lane, Pitch bend,
  1 point") and take focus on click.
- **egui does not replay a frame's keys on a second pass** (`RawInput::take` moves them out,
  `data/input/raw_input.rs:117-137`), so no pass guard was needed.
- **For W-A1b: a disabled button is never reported disabled.** AccessKit's AT-SPI adapter reports
  that state only for roles that can be read-only (`accesskit_atspi_common-0.18.1/src/node.rs:350`);
  every greyed-out button in the application reaches Orca as available. W-A1b gives each disabled
  button a description saying why. **Ruled by Jesse, 2026-11-24: "go with the descriptions".**
- **For W-A1c:** the arranger's own `allow_structural_edits` checks move to the command boundary
  with the arranger's keys; `describe_part` and `describe_track` are written when something calls
  them.
- **The probe** waits for a node it is about to press and for a name it expects, after one gate
  run in four lost two rows to a half-second window on a loaded desktop.

**Files:** `speech.rs`, `announcer.rs`, `regions.rs` (new); `piano_roll.rs` (687 lines — the cursor
and the edits go to a new `piano_roll/cursor.rs` and `piano_roll/edits.rs`, so no file passes 600);
`app.rs` (1,754 lines: only the F6 handling, the region wiring and the `mod` lines; anything more
is moved out, not added); `app/chrome.rs` for the panels' groups; `automation.rs`,
`mixer_automation.rs` for the Delete line; `coordination/web/probes/atspi-probe.py`,
`native-gate.sh`, `README.md`.

**Builds:** the roll as W0 left its keyboard model (the table in the result), on the design above;
the key help as the roll's description, complete — Home, End and the octave chords included, and
"Command" where the platform's command key is not Control (R-10); an edit in a shared pattern says
its reach; a way to hear the transport's position **from inside the roll** without leaving it (the
chord is the batch's to propose, checked against *The tree today*'s taken keys, and reported).

**The probe refuses to be dangerous, and so does its launcher.** `run-probe.sh` has already set
the screen-reader flag, started a registry and launched the application before Python runs, so a
check only in the probe would refuse after the damage. The launcher's inner entry verifies, before
its first bus call or child process, that its session bus is the one `dbus-run-session` gave it,
that its runtime directory is the private one, and that the settings backend is the in-memory one;
the probe checks the same again before it sends a key. The two incidents of W0 were a launcher
whose environment had slipped. A gate row invokes the inner entry with the desktop's environment
and asserts the refusal — and that the desktop's flag and its settings file were not touched.

**Gate rows** (each in `native-gate.sh`, each also a unit or integration test where it can be):

| row | what it shows |
|---|---|
| W0's sequence and its five edges, less the transport | carried over, with the outcomes now in announcements and absent from names; the transport's step joins in W-A1b, which re-runs the whole sequence |
| R-1 | two identical notes; select one; change its velocity in the inspector over several frames — the selection never moves to the twin |
| R-2 | F6 to the roll and an arrow **in the very next frame**: the cursor moves and focus stays on the roll |
| R-3 | a bass part (notes around pitch 36): F6 from the roll reaches the toolbar, Shift+F6 returns |
| R-4 | roll focused, pointer over the automation lane with a point selected, Delete: the note goes and the point stays. And the reverse, for each lane: click a point, Delete: that point goes and no note does |
| R-5 | Delete, Tab, Shift+Tab: the roll's name is the cursor's note with no "deleted" in it |
| R-6 | select the last note, undo the edit that added it: "The selection was reset." is announced |
| R-7 | Right held across twenty notes: **one** name change, for the resting note, after the release, and none during the hold; Up held at pitch 127 announces "Cannot go higher." once per hold, and again after a release; a held name change is never left unrepainted. The probe sends repeats and then an explicit release |
| R-8 | delete the last track from the Notes view: F6's editor stop is the "+ Add a track" button |
| R-9 | two identical notes; select the first; add a twin after it (the cursor moves to the twin); undo: the cursor is back on the first, and Delete removes that one |
| R-15 | two tracks with one different note each; duplicate the first, select the copy's note, undo the duplication: the cursor is not on the second track's note, and Delete removes nothing of it |
| R-16 | cursor on the first of three notes; Ctrl+Right past the second; Ctrl+Z: the cursor is on the moved-back note and its name says so |
| R-17 | the Clean overlaps edge, fixture stated: the person moves C 5 onto B 4's start with Ctrl+Right — the editor's own edit — and then presses Clean overlaps, which re-sorts the two and changes neither: C 5 is unique by value before and after, and the cursor follows it. And a same-pitch overlap that Clean shortens, its start unchanged: the cursor follows by start and pitch |
| R-18 | Delete then Ctrl+Z delivered in one frame leaves the note present; Ctrl+Z then Delete in one frame deletes; Right then Delete in one frame deletes the note moved to |
| R-19 | navigate to a note, Escape: the cursor is cleared and the announcement says operations apply to all notes; Quantize then changes every note; Escape again leaves focus as egui does |
| R-20 | start a take with the cursor on a note, Ctrl+Z during it: the cursor is where it was when the take began, or the roll says the selection was reset |
| R-10 | the roll's description names every chord in the model |
| R-14 | with the roll focused, every edit made from its toolbar button alone — Earlier, Later, Shorter, Longer, Add, Delete — each announced as its chord is; Later pressed twice across a neighbouring note moves the same note twice; with no cursor the one-note buttons are disabled |

**Sitting:** the roll's sequence; a held Right and a held Up at the top; R-5 by ear.

**Leaves out:** the arranger, the transport's own readout, names for controls outside the roll.

### W-A1b — the transport, and a name for everything on a shown surface — DONE 2026-11-24

Built by Claude Opus 5.5 in two passes; 446 tests and the native gate at 320 expectations. What
differed from the section below, and what it leaves W-A1c:

- **The readout** is as the proof decided, the rule in `Announcer::on_demand_name`. One addition:
  Enter on a reading that has not changed is announced, since an unchanged name says nothing.
- **Everything could be named**, scroll bars included; no waiver was needed. Two named Tab stops do
  nothing from the keyboard: the side panel's resize handle and the arranger's bar ruler. The ruler
  gets its key path in W-A1c; the handle is Jesse's call.
- **A screen reader started after the application works**: AccessKit watches the flag, and R-13
  shows the tree appearing.
- **The transport plays in the gate through a clock seam**, not a device: with
  `MIDI_EVIL_SILENT_PLAYBACK` set, and only in a debug build, the real player feeds an output that
  is pulled at the sample rate and thrown away. ALSA's null device does not keep time.
- **`Project::timing()`** is new in `evil-project`: the tempo map with no tracks. The readout asks
  for the playhead every frame, and a whole performance expands every pattern in the song.
  `compat/` is still to be verified on Iroh.
- **For W-A1c:** `describe_part` and `describe_track` now exist and the arranger's lanes and parts
  are named buttons; its cursor, its keys and its recording guard are still W-A1c's.
- **The gate on a desktop in use:** when the compositor will not give a new XWayland window
  keyboard focus — which happens while a person is typing elsewhere — the probe refuses to send
  keys and the gate fails. That is the probe working. A gate run is retried, not waived.

**Files:** `transport_readout.rs` (new); `app/chrome.rs` (744 lines — the toolbar's transport block
moves into the new module, which brings it under 600); `app/sounds.rs`; `midi_input.rs`;
`instruments.rs`; the probe and gate.

**Builds:**

- **The transport readout**: one focusable, named status in the toolbar, present at every window
  width, giving state, tempo, meter and position, the position in bars and beats as well as time.
  It must be true whenever it is read and silent between reads (R-11).
  **The proof, heard by Jesse 2026-11-24 (Orca 49.4):** a focused status node whose *name* changes
  on a timer is spoken at every change; one whose name is fixed and whose *description and numeric
  value* change is spoken even more. Nothing about a focused node may change on a timer. Orca's
  own rules say the rest (`orca/ax_utilities_event.py`): a name change is presented only when its
  source **is** the focused object; a description change when its source is the focused object
  **or an ancestor of it**. So:
  - **while the readout is not focused, its name is kept current** — silently, since it is not the
    focus — so that the moment focus arrives, what is spoken is true;
  - **while it is focused, nothing about it changes by itself.** Enter reads again: the name is
    brought up to date once, and that change is the announcement. Its description is fixed help —
    "Enter reads the transport again" — which is also what a screen reader's own read-current-object
    gives, with the name as of the last read;
  - **from the roll, `I`** announces it through the announcer, as W-A1a built;
  - **no region's description ever changes**: a region is an ancestor of whatever is focused in it.
  The visible position label beside it keeps counting; it is never the focus.
- **A name for every control on the Song and Notes views, the toolbar and the side panel** — the
  fifteen anonymous nodes of W0's baseline and any since. By module — `app/chrome.rs`: About, Save,
  the project name, tempo, meter, START BAR, LOOP END, the track name, the note inspector's four
  values; `app/sounds.rs`: SOUND; `midi_input.rs`: the MIDI port. Each `DragValue` and `TextEdit`
  gets its label **as its accessible label**, not as a neighbouring text node, because on the web
  that label is what names eframe's text entry (W0-web). egui's own scroll bars and the panel's
  resize handle are named, or taken out of the Tab order and the tree (R-12). If egui 0.35 allows
  neither, the batch stops there and reports it: a silent Tab stop on a shown surface is Jesse's
  ruling, as a written waiver naming each stop, not the batch's to accept. The window's title is
  exposed.
- **A disabled button says why.** AccessKit's AT-SPI adapter never reports a button as disabled, so
  Orca hears every greyed-out button as available (W-A1a). Every button on a shown surface that can
  be disabled carries a description while it is — "Select a note first", "Nothing to undo",
  "Not while recording" — which is also its hover text, so a sighted person reads the same reason.
  The reasons live in `speech.rs`. Gate row R-22: each such button, in its disabled state, has a
  non-empty description, and loses it when enabled.
- **The instrument list** readable and operable: which sound a track has, how many there are,
  Alt+Left/Right's cycling announced by the announcer rather than by a status label nobody hears.
- **A screen reader started after the application** (R-13): the batch finds out whether the tree
  appears when `ScreenReaderEnabled` turns true after launch — the probe can flip it on its private
  bus. If it does, a gate row shows it. If it does not, and the remedy is inside eframe, which D8
  freezes, the application says what to do where a person who cannot see it will still find it —
  the README and the site's page, since a silent window cannot speak — and the row asserts the
  tree stays absent, so a later eframe that fixes it is noticed.

**Gate rows:** W0's whole sequence, the transport's step now included. R-21 — with the readout
focused: change the tempo, read; Ctrl+N, read: each reading is the new project's, with no move of
focus between. R-11 — read the transport
stopped (Enter), press Space, wait, read again with Enter without moving focus: it says playing and
a later position, and the song is still playing; Space; read again: stopped; and **between the reads, with focus resting on it while it plays, no
announcement and no change to its name, description or value** for five seconds — the probe counts
the events, and the count is zero. With focus elsewhere while it plays, its name does change. (The probe's private
session has no audio device to open; the row uses the application's existing null-device path or a
clock stub the batch names — playback's *sound* is not what the row is about.) R-12 — a tree dump
of each shown view with **no focusable node unnamed**, asserted by the probe, not read by eye.
R-13 — the application started with the flag off, the flag turned on, the tree present.

**Sitting:** the transport read stopped and playing; Tab through the toolbar and the side panel
hearing a name at every stop; a tempo typed and committed.

**Leaves out:** the Mixer, Synth, Keyboard and Pads views and the Automation panel, beyond the
Delete line — held back from the web build under D12, each its own issue in the milestone, filed
by the planner before W-A1 reports done.

### W-A1c — the arranger, the files, and the nine steps — DONE 2026-11-25

Built by Claude Opus 5.5 in two passes; 502 tests and the native gate at 455
expectations. What differed from the section below:

- **The arranger is one widget**, "Song, …", whose cursor is the roll's own selection: a track
  and one of its parts, or its unique timeline. The lanes and parts W-A1b named as buttons are
  gone; the pointer hit-tests the one widget and sends the same commands as the keys. Home is the
  timeline, End the last part; B is the ruler's click; I reads the transport.
- **The ruler's click was never "place the playhead"**: it sets the start bar and loops the bar
  after it. B does the same from the cursor's part.
- **One boundary**, `run_song_command`, takes every arranger command from a key, a button, the
  inspector or the pointer; a take refuses the ones that change parts, and a change of track,
  with "Not while recording." A track is selected in one place, `select_sound_track`.
- **One way to report**: `report` writes the status line and the announcer together. An outcome
  that follows a focus move waits until the newly focused widget has published its name.
- **The gate cannot hear a project opened by launch argument** — it announces before any
  listener is on the bus. The probe's `--open-in-running` hands a file to the running instance
  through its socket instead, as a second launch from a file manager does. The saved file lives
  in the gate's own fixture directory, since a relaunch must outlive one run. A new project's
  Save is Save As, so the nine steps' save row runs on an opened project; Save As on a new one
  is the sitting's, under the waiver.
- **The inventory** is `coordination/web/w-a1-inventory.md`, not a section of the result file:
  65 announced, 9 opening a held-back surface, 40 standard, and six failing items — Refresh MIDI
  inputs (W3's), three commands with no test past their dialog, the side panel's width handle,
  and moving a window by its title bar. The five that are not W3's are one issue in the
  milestone.
- **The keyboard notes** come from `key_help.rs`, one table per surface, shown by Project ›
  Keyboard notes…; the key dispatch reads the same tables.


**Files:** `arranger.rs` (536 lines — the cursor and edits to `arranger/cursor.rs`); `app.rs` and
`app/chrome.rs` for the file commands' announcements and the help; the probe and gate.

**Builds:**

- **The arranger as a custom editor** on the shared shape: one focusable widget named "Song", a
  cursor over (track, part) — Up/Down between tracks, Left/Right between a track's parts in time
  order, Home/End — whose name says the track, its sound, the part's pattern, its placement in song
  bars and how many parts share the pattern; Ctrl+Left/Right move the part by a bar; Enter opens it
  in the roll and moves focus there; Delete removes the part. A track with a unique timeline says
  so. The ruler's click-to-place-the-playhead (`arranger.rs:114-135`) gets a key path.
- **The track panel** by keyboard: add a synth or a drum track, rename, mute, choose its sound —
  each with an announced outcome.
- **The file commands**: New, Open, Save and Save As reachable from the menu by keyboard, each
  announcing what happened ("Saved song.evil", "Opened …, 4 tracks", "Discarded" or not). The
  native dialogs are the desktop's own.
- **An inventory, not a sample.** A surface passing one sequence does not pass its other controls:
  the arranger alone has Unique timeline, Loop part, Make unique and Merge to timeline, whose
  outcomes go to a status line nobody hears. The batch lists **every control, menu item, window
  and toggle reachable on the shown surfaces** — the Song and Notes views, the toolbar, the side
  panel, the Project menu, the About window, the sound library — from a tree dump of each, not
  from `workspace::View`, which cannot see a window, a menu or the Automation toggle. Each line
  ends one of three ways: it has an announced outcome and a gate row; it opens a held-back surface
  and is hidden in the web build, with its absence asserted in W6; or it is a named, standard
  control whose activation changes nothing to announce. A tree dump cannot see what has no node:
  the roll's drag-to-resize, the arranger's drag-to-move, the ruler's click. So the list is
  reconciled against every `Sense::click`, `Sense::drag` and `ui.interact` site in the shown
  views' modules, and each pointer gesture found there has a key path named beside it or is a
  line of its own that fails. The list lands in `w-a1-result.md` and is
  what W6's inventory gate is checked against (D12).
- **The keyboard notes** in the application's help, generated from one table per surface, so W-A2
  can produce the web's from the same table with the browser's chords left out (D14).

**Gate:** the record's nine-step sequence end to end — new project, add an instrument, discover the
instruments, add a note, select it and hear pitch and timing, change it, delete it, read the
transport, save — and D12's per-surface sequences: *Song* — move between tracks and parts, hear a
placement, move a part, open it in the roll; *the track panel* — rename, mute, re-assign a sound;
*files* — open an existing project and hear that it loaded. The probe cannot drive the desktop's file dialog — it is another window, and the
probe's keys go to the application's own. So the mechanical file steps avoid it: the application
already opens a project named on its command line, and Save on a project that has a path writes
there without a dialog. The gate's rows are therefore *open by launch argument and hear that it
loaded*; *edit, Ctrl+S, hear "Saved …"*; *relaunch on the saved file and find the edit* — in the
probe's private runtime directory. What stays outside any transcript is the dialog itself: Open
from the menu, and Save As on a new project. **Those two steps are the sitting's alone under Jesse's
written waiver (D4), granted 2026-11-24** and recorded under *What is asked of Jesse*. A surface whose sequence does not pass is moved to D12's held-back
list before the batch reports done.

**Sitting:** the nine steps, start to finish, Wayland-native, with Orca.

**Then, for all three:** the native suite, clippy and fmt; `compat/` verified on Iroh; the nine
steps' transcript and what Jesse heard added to a `coordination/web/w-a1-result.md`.

## W1 — compile-safe seams, native behaviour unchanged (`#3`) — BUILT 2026-11-25

Built by Claude Opus 5.5 in one pass; 510 tests and the native gate at 455 expectations. What
differed from the section below:

- **The `wasm32` lint is scoped to the application.** As written, `cargo clippy -p midi-evil
  --target wasm32-unknown-unknown` also lints the path dependencies, and `evil-project`'s atomic
  save trips `drop_non_drop` there, where a file has nothing to drop. W1 may not touch a shared
  crate, so its gate is the same command with `--no-deps`. The shared crates' own `wasm32` lint
  is W5a's, which changes them anyway.
- **The `wasm32` dialogs are `impl Dialogs for ()`**, not a named type: nothing constructs a
  `StudioApp` there yet, and a private named type would be dead code.
- **Each site still reads as a builder.** A crate-private `FileDialog` mirrors the calls the
  sites made, and asks through the trait; the trait's methods take plain types, so no request
  type is public. No site asks with a title.
- **All twenty-three uses are reached by the harness** and their requests asserted; the eleven
  that stop the keyboard and the beats are tested holding a note, the pedal, a bend and a pad.
- **The inventory** now has 68 announced lines and three failing items: Refresh MIDI inputs
  (W3's), the side panel's width handle, and moving a window by its title bar.


The record's step, re-surveyed on `a15dc49` after W-A1 moved most of what it names.

### The tree, for this batch

- **What fails today.** `cargo check -p midi-evil --target wasm32-unknown-unknown` ends in nineteen
  errors, in three places: the synchronous `rfd` dialogs, which do not exist on `wasm32` (sixteen,
  with the type inferences that hang off them); `std::os::unix` in `instance.rs` (one); and
  `eframe::NativeOptions` and `run_native` in `main.rs` (two). `rodio`, `cpal` and `midir` compile
  for the target as they are. So the port's compile work is these three seams and nothing else;
  what compiles and then cannot run — a clock, a thread, a device — is named below and is not
  W1's to make work.
- **Dialogs: twenty-three uses in seven files.** `file_dialog()` is defined at `app/files.rs:354`
  and called eleven times; direct `rfd::FileDialog` at `beats/bank.rs:26,49,65,155`,
  `recovery.rs:76,93`, `patch_lab.rs:572,704`; a yes-or-no `rfd::MessageDialog` at
  `app/files.rs:54`, `app/sounds.rs:31`, `app/drafts.rs:92`, `beats/bank.rs:11`.
- **Clocks: five calls.** `Instant::now` at `preview.rs:110`, `beats.rs:244`,
  `beats_player.rs:61`, `app/recording.rs:35,81`, and the fields that hold them. They compile
  on `wasm32` and panic when reached.
- **Threads:** `render_job.rs`, `preview.rs`, `recovery.rs`. They compile and panic when spawned;
  W4's.
- **Microphone:** `sample_recorder.rs`, one caller at `patch_lab.rs:134`. It compiles; the patch
  lab is held back from the first page (D12).
- **Modules:** `main.rs` declares 32 and holds `main` and `run`, 74 lines.

### What it builds

1. **The library, with a stated surface.** `src/lib.rs` declares the 32 modules. `run` moves
   into it as `run_native`, compiled off `wasm32`, and `main.rs` becomes a `main` that calls it
   — so the launch options, the single instance and the desktop's dialogs are wired inside the
   library and none of them has to be public for `main`'s sake. The public surface is exactly:
   `run_native`; `StudioApp` and its constructor; and the types that constructor names —
   `LaunchOptions`, `SingleInstance`, the `Dialogs` trait. Nothing else is public. `speech`,
   `announcer`, `regions` and `key_help` are *in* the library, which is what lets `evil-web`
   read D5's strings and never copy them; **which of their items become public is W-A2's to
   say, when it knows what it reads** — exporting them now would drag the roll's and the
   arranger's command types out with them. On `wasm32` `main.rs` is an empty `main`, so the
   whole package checks, not only `--lib`.
2. **One seam for every dialog.** A `dialogs` module with a `Dialogs` trait: pick a file, pick
   files, pick a folder, choose where to save — each taking a request (title, filters, starting
   directory, suggested name) and returning paths — and ask yes or no, taking a title **and a
   description** and answering true only for Yes; a closed or cancelled prompt is no. There are
   **twenty-three uses**: eleven calls of `file_dialog()`, eight direct `rfd::FileDialog`, four
   `rfd::MessageDialog`. `StudioApp` owns the one `Box<dyn Dialogs>`, given to its constructor;
   the modules that open a dialog and are not `StudioApp` — `BeatsPage` in `beats/bank.rs`,
   `RecoveryWindow` in `recovery.rs`, the sample and zone loaders in `patch_lab.rs` — are
   handed `&mut dyn Dialogs` by their caller for the call, and every signature that gains the
   parameter is listed in the report. No second owner, no global. Every dialog is opened on
   the interface thread, as today. `file_dialog()` stopped the keyboard and the beats before it
   built a dialog; a `StudioApp` method keeps doing exactly that in front of the trait, the
   eleven sites use it, and the twelve that did not stop still do not. The `rfd`
   implementation is `dialogs/native.rs`, compiled off `wasm32`, and `rfd` moves to
   `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`; on `wasm32` the implementation
   answers "nothing chosen" and "no". **The synchronous, path-returning shape is the
   desktop's.** A browser's picker is asynchronous and hands back bytes; W5b decides that shape
   with D13 and is expected to change this trait and its call sites. What W1 gives it is every
   dialog passing through one place, which it needs whatever the shape.
3. **The tests reach past the dialogs, and see what was asked.** The test harness gets a
   scripted `Dialogs`: the test queues the next answers, and it records each request — kind,
   title, description, filters, suggested name. With it:
   - Relink MIDI…, Choose WAV… and Create .evil draft… each get the test the inventory says
     they lack, on the repository's fixtures and a temporary directory, waiting for the
     recovery's worker before asserting. Their inventory lines become announced-with-a-test.
   - Every one of the twenty-three uses the harness can reach has its request asserted — a save
     asks to save, under the name and filters it does today; a confirm carries today's title
     and description — and the four confirms are tested answering yes and no. A use the
     harness cannot reach is named in the report with the reason.
   - One test shows a held note and a running beat are stopped before the eleven sites' dialog
     answers.
4. **The single instance.** `instance.rs` is `#[cfg(unix)]`; elsewhere `SingleInstance::start`
   always answers "primary" and polls nothing. That makes the crate *compile* off Unix. It is
   not a claim that Windows is supported: two copies there would both be primary.
5. **The clocks.** `web_time::Instant` at the five calls and the fields that hold them. It is
   `std::time::Instant` re-exported off `wasm32`, so native behaviour is the same type. One new
   dependency, `web-time`; on `wasm32` it brings `wasm-bindgen` and `js-sys` with it, which is
   expected and is not the batch binding anything itself.
6. **The microphone seam.** `sample_recorder.rs` is compiled off `wasm32`; on `wasm32` a stub of
   the same two functions whose `start` returns "Recording from a microphone is not available
   in the browser." `#10` closes here.

### Rules particular to this batch

- **Native behaviour does not change.** No string, no key, no focus order, no file written
  differently. Every existing test passes untouched; the tests added are item 3's.
- **The stubs are not tested, and the plan does not pretend they are.** The `wasm32` halves of
  `dialogs` and `sample_recorder` and the off-Unix half of `instance` are compiled by no native
  test run and executed by no gate here. Their evidence is that they compile and lint clean for
  the target, and each is a few lines that return a constant. W2 is the first batch that runs
  them.
- **Three files are already over 600 lines**: `patch_lab.rs` 1,777, `app.rs` 1,138, `beats.rs`
  711. None is split here. Each may grow only by the seam's wiring — a parameter, a field, an
  import — by no more than fifteen lines, counted in the report. Every other touched file stays
  at or under 600.
- **`cfg(target_arch = "wasm32")` appears in five places and no others**: `dialogs`,
  `sample_recorder`, `lib.rs` where it declares them and `run_native`, `main.rs`, and the
  manifest. `cfg(unix)` appears in `instance`. A `cfg` anywhere else means a seam is missing,
  and the executor stops and says which.
- **Nothing is made to work in a browser.** The batch writes no `wasm-bindgen` binding, no web
  crate, no worker, no audio: W2, W3 and W4.

### Gate

- The native suite, clippy and fmt; the native gate, every sequence, since the split moves every
  module the gate drives.
- `cargo check -p midi-evil --target wasm32-unknown-unknown` compiles — library and binary —
  and `cargo clippy -p midi-evil --no-deps --target wasm32-unknown-unknown -- -D warnings` is clean. A
  public function naming a private type, or a stub leaving an argument unused, fails here.
- `cargo tree -p midi-evil --target wasm32-unknown-unknown` shows no `rfd`.
- `git grep -n 'rfd::' crates/midi-evil/src` finds only `dialogs/native.rs`.
- `compat/` verified on Iroh is **not** a gate of this batch: W1 touches no shared crate.

**Sitting:** none. Nothing a person hears or presses changes; the native gate is the evidence.

**Leaves out:** the three device-open sites (W3); the threads (W4); the path-based interfaces of
the shared crates (W5a); the browser's own dialogs (W5b).

## W2 — the web crate and its gates (`#4`) — BUILT 2026-11-25

Built by Claude Opus 5.5 in two passes; 510 tests, the native gate at 455 expectations, and the
application drawing in Chromium and in Firefox. What differed from the section below:

- **The application started on its first run**, in both browsers, with no error and no panic.
  The one seam is not for a failure: constructing the application asked the browser for MIDI
  access, with sysex, on page load, and said nothing. `midi_ports` is now a pair like
  `sample_recorder`'s — on `wasm32`, no ports and no request — and the toolbar reads as it does
  natively with nothing plugged in. Web MIDI is still W3's.
- **The wasm is 5.92 MiB raw, 2.40 MiB gzipped; the budget in `build_wasm.sh` is 7 MiB.** The
  size is checked before the swap, so a build over budget leaves the last good bundle.
- **The entry installs its own logger.** eframe's writes an error as a console warning, which no
  smoke could tell from a warning; `evil-web`'s keeps an error an error.
- **The smoke has ten negative controls**, five in each browser: an empty wasm, a wrong canvas
  id, an error logged while the canvas draws, a page that asks for MIDI, and a page that never
  finishes loading. A run takes under two minutes.
- **Playwright is found beside the repository's main checkout**, through `git worktree list`,
  because a worktree does not sit beside the site.
- **CI** is `.github/workflows/wasm-check.yml`, running `scripts/check_wasm.sh` and nothing else.
  Its first run, on `d9f02d6`, was red: GitHub's stable (1.100) is newer than bob-ross's
  (1.94) and its clippy adds two lints. Fixed in `7c7c316`, whose run is green. The workflow is
  still unpinned; this is what that costs, and it is revisited if it happens again.


The record's step, on `0b1c213`, after W1 made the application a library that compiles for
`wasm32`.

### The tree, for this batch

- **The workspace** has eight members and excludes `crates/oracle` and `crates/evil-porting`.
  `tools/audit-public-packages.sh` lists the same eight in dependency order, asserts the
  workspace's membership is exactly that list, and asserts every one is publishable.
- **No script and no workflow builds for the browser.** `scripts/` holds the review tooling
  only; the repository has no `.github/workflows/`. The models are the engine's, read and not
  copied blind: `insiculous_2d/scripts/check_wasm.sh` (24 lines), `scripts/build_wasm.sh`,
  `.github/workflows/wasm-check.yml`, and its `[profile.wasm-release]` (`opt-level = "s"`,
  `lto = true`, `strip = "debuginfo"`).
- **The CLI** is at `target/tools/bin/wasm-bindgen`, 0.2.129, the lock's version (D15).
  `target/` is ignored, so a fresh checkout and CI have none.
- **What a browser entry can construct.** `StudioApp::new(context, options, instance, dialogs)`:
  `LaunchOptions` derives `Default`; the instance is `None`; `()` implements `Dialogs` on
  `wasm32`. Nothing else is public, and nothing else is needed to construct it.
- **What has never been run.** The application has been *checked* for `wasm32`, not started.
  Its constructor and its first frame may reach a thread, a file, a device or a MIDI port.
  The spike's harness (`spike/roll-web`, never merged) ran the roll alone, 6.7 MB of wasm.

### What it builds

1. **`crates/evil-web`**: a workspace member, `publish = false`, `crate-type = ["cdylib"]`. Its
   whole source is one entry, compiled only for `wasm32`, that finds the canvas by id and starts
   `eframe::WebRunner` on `midi_evil::StudioApp::new` with default launch options, no instance
   and the `()` dialogs. On any other target the crate is empty **and has no dependencies**:
   `midi-evil`, `eframe`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys` and `log` — and
   nothing else — are all under `[target.'cfg(target_arch = "wasm32")'.dependencies]`, and
   `eframe` is asked for with exactly the features that `midi-evil` asks for on that target, so
   the native build's dependency graph and features are what they were. The versions are the
   lock's, and `wasm-bindgen` is pinned exactly so the CLI check below means something.
   **No accessibility bridge, no live region, no focus boundary** — W-A2's. Two things are in,
   because without them a failure in a browser says nothing: a panic hook that writes the panic
   to the console, and the runner's own failure to start — no canvas, no WebGL — written there
   as an error too, never dropped.
2. **A page to load it, and only that.** `crates/evil-web/index.html`: a canvas, the module
   script, an empty inline icon so no browser asks the server for one, and a visible line
   saying this is a build check and not the page that ships. The
   page that ships — its name, its role, its regions, its help — is W-A2's and W6's.
3. **`[profile.wasm-release]`** in the root manifest, the engine's whole block: `inherits =
   "release"`, `opt-level = "s"`, `lto = true`, `strip = "debuginfo"`. Without the first line a
   custom profile inherits `dev`, and the size budget and the first run would be measured on a
   build with debug assertions.
4. **`scripts/check_wasm.sh`**: for `-p midi-evil -p evil-web` on `wasm32-unknown-unknown`,
   all `--locked`: `cargo check`; `cargo clippy --no-deps -- -D warnings` (the flag is
   clippy's, and keeps the shared crates out of the lint until W5a); and `cargo build -p
   evil-web`, so the linker runs and not only the type checker. One script, which the workflow
   below runs, so the local command and CI cannot drift.
5. **`scripts/build_wasm.sh`**: reads the `wasm-bindgen` version from `Cargo.lock`; installs
   that version of the CLI under `target/tools/` when it is absent **or is any other version**
   (`cargo install wasm-bindgen-cli --version <the lock's> --locked --force --root target/tools`
   — `--force`, or cargo refuses to replace the binary that is there), and never touches or
   calls the one on `PATH` (D15); builds `evil-web` with the `wasm-release` profile, `--locked`
   and an explicit `--target-dir` under the repository, so a `CARGO_TARGET_DIR` in the
   environment cannot send the wasm where the script does not look; binds it with `--target
   web`; stages the bundle and the page in a directory of its own and swaps it for
   `target/web/dist/` only after the build, the binding and the copy have all succeeded;
   prints the wasm's size, raw and gzipped; and fails over a size budget. **The budget is a
   number in the script**, set by this batch from its first good build — the raw size rounded
   up to the next mebibyte, plus one — and written into this section's outcome. It is a
   ceiling a later batch may raise, by changing the number and saying why in its own section;
   it is never a warning. **The script has no `--sync`.** The bundle reaches the site's tracked
   tree in W6 and not before.
6. **`.github/workflows/wasm-check.yml`**: on push and pull request, the stable toolchain with
   the `wasm32-unknown-unknown` target, running `scripts/check_wasm.sh`. It does not build the
   bundle and installs no CLI.
7. **The release audit knows the newcomer.** `tools/audit-public-packages.sh` keeps asserting
   over its eight publishable crates, and asserts separately that the workspace's only other
   member is `evil-web` and that it is *not* publishable. A ninth publishable crate, or a
   second unpublished one, still fails it.
8. **The first run.** `coordination/web/probes/web-smoke.sh` and its driver
   `web-smoke.mjs`, in the shape of `web-gate.sh` and `web-probe.mjs` and with their sources:
   the site's Playwright and Node 24, the same browser launch settings that drew W0's canvas
   in both browsers, a port the system picks, and a trap that stops the server however the
   script ends. A missing Playwright or Node is reported as the tooling's failure, not the
   application's. The driver opens the page in Chromium and in Firefox and passes only if,
   within a stated deadline, **a screenshot of the canvas element itself** — not the page,
   whose visible line would make any screenshot pass — holds more than one colour, and the
   console holds no error and no panic at all. There is no list of tolerated errors: the page
   asks for nothing but its own files. It clicks nothing and presses nothing. The screenshots
   are kept beside the report. It is shown to fail on a bundle whose wasm is replaced by an
   empty file, and on a page whose canvas id is wrong.

### What the first run may find

The application has never started in a browser, and W1's bar was compiling. If constructing it
or drawing its first frames panics or raises an error, that is this batch's to fix **only where
the fix is a seam of W1's kind**: a `cfg` in one of W1's named places, or a new module pair
like `sample_recorder`'s — one for each start-up site the first run proves needs it — each a
few lines that return "not available in the browser". The MIDI port list at start-up is the
likely first; its seam is "no ports, and no request made", and Web MIDI itself stays W3's. What is **not** this batch's: anything reached by a
gesture — Play, a pad, a key, a render, a file — which are W3's, W4's and W5's and are not
touched by a smoke that clicks nothing. A failure whose fix is neither is reported, with its
site, and the smoke row is reported INCOMPLETE rather than patched around. **An incomplete
smoke leaves W2 open**: the rest of the batch may land, W-A2 does not start, and the planner
brings the site to Jesse with what fixing it would take. Every seam added is listed in the
report, and native behaviour still does not change.

### Rules particular to this batch

- **Native behaviour does not change**, and the native suite, lints and gate say so.
- `cfg(target_arch = "wasm32")` appears in `crates/evil-web`, and in `crates/midi-evil` only
  where W1 put it or where *What the first run may find* allows a seam.
- No new dependency in any crate but `evil-web`, and none of `evil-web`'s on a native target:
  `cargo tree -p midi-evil` for the host is the same before and after.
- Nothing is installed on `PATH` or in `~/.cargo/bin`, and nothing is written to the site.
  Cargo's own registry cache under `~/.cargo` is cargo's business, and the CLI's first install
  needs the network.
- The scripts are plain `bash` with `set -euo pipefail`, each with a header saying what it is
  for and what it deliberately does not do.

### Gate

- The native suite, clippy and fmt; `tools/audit-public-packages.sh --allow-dirty` passes; the
  native gate, every sequence.
- `scripts/check_wasm.sh` is clean locally. **In CI it cannot be shown green by this batch**:
  the workflow runs only once it is pushed. The batch's evidence is the script's local run and
  the workflow file calling that script and nothing else; the first run on GitHub is checked by
  the planner after the push, and W-A2 does not start on a red one. The workflow uses the
  stable toolchain, as the engine's does and as every local gate does; a lint a new stable
  adds is fixed when it appears.
- `scripts/build_wasm.sh` produces `target/web/dist/` from a tree with no `target/tools/`
  (moved aside for the run and restored), and again with it present; and refuses, having
  changed nothing, when the CLI there reports another version than the lock's and the install
  is made to fail.
- `coordination/web/probes/web-smoke.sh` passes in Chromium and Firefox, and fails on its two
  negative controls.
- `git status --porcelain` in `../insiculous_web` is unchanged by everything above.

**Sitting:** none. Nothing here is operable yet; the first thing a person can hear is W-A2's.

**Leaves out:** the accessibility bridge and the shipped page (W-A2); audio and MIDI (W3); the
worker (W4); files (W5); syncing the bundle to the site (W6).

## W-A2 — the keyboard model in the browser (`#8`, second half) — DONE 2026-11-27

W0-web proved a mechanism on a scratch harness that held the roll alone. W-A2 builds it in
`crates/evil-web`, on the application W2 started, and holds it to W-A1's rows. Two batches:
**W-A2a**, the bridge and the browser's keys; **W-A2b**, the matrix, the surfaces the first page
does not show, and the help.

### What Jesse ruled, and what he was not asked twice

- **"Reads the notes once"** (2026-11-25, Orca, on W0's harness). The live region and the
  canvas's description do not double. W0's rule stands: one string a frame, notice first.
- **"Let's try and not have any hot keys overlap with browser defaults if we can (unless it
  makes sense like Ctrl+S to save the project we can override that one)"** (2026-11-25). This
  replaces the chord-by-chord observation D14 asked for: the web build does not find out which
  chords a browser happens to keep, it **stays off every chord a browser gives a meaning to**,
  and takes one only where the application's meaning is the browser's own.
- **Not answered, and so not assumed:** whether a repeated notice speaks again; whether a held
  key leaves speech queued; whether the value box is named on arrival and its value spoken once.
  Each is a line of W-A2a's sitting.

### The browser's keys (D14, by the ruling above)

| chord | natively | in the browser | why |
|---|---|---|---|
| Ctrl+S | Save | **Save** | the ruling's own example; the browser's meaning is "save this" |
| Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z | Undo, Redo | **Undo, Redo** | the browser's meaning is undo and redo; here they undo the document |
| Space | Play and stop | **Play and stop** | the browser scrolls the page; a canvas with `role="application"` has nothing to scroll, and Space is play in every player |
| Ctrl+N | New | **not bound**: Project › New | a browser never gives it up |
| Ctrl+O | Open | **not bound**: Project › Open… | the browser's own "open a file" |
| Alt+Left, Alt+Right | previous and next sound | **not bound**: the Previous and Next buttons beside the sound | Back and Forward |
| F6, Shift+F6 | next and previous region | **not bound**: Alt+Page Down and Alt+Page Up | F6 is the browser's own walk between its panes |
| arrows, Shift+arrows, Ctrl+Left and Right, Home, End, Enter, Delete, Escape, I | the roll's and the arranger's | **the same** | a browser gives none of them a meaning outside a text field, and the canvas is not one |
| B | start playback at the part | **says why not**, until W3 and W4 | nothing plays in a browser yet (W-A2a, item 5) |
| every other chord with Ctrl, Alt or the logo key, and every function key | nothing | **the browser's** | the canvas takes the chords in this table and no others |
| Tab, Shift+Tab | next and previous control | **the same, released at the first and last stop** | W0's focus boundary |

The three kept chords and the new one are **proposals until Jesse has pressed them** in a real
Firefox and a real Chromium at W-A2a's sitting: a synthetic key shows nothing about what a
browser does first. Alt+Page Down and Up fit the one-modifier chords the tables already hold;
the sitting tries Ctrl+Alt+Period and Comma beside them — the pair a well-known web editor uses,
which a keyboard with AltGr may turn into a character — and the table changes in one place. Space
is in the table as the transport's key, but nothing plays in a browser before W3 and W4: until
then it says so (W-A2a, item 5). A chord marked *not bound* is compiled out of the web build's tables —
not ignored at run time — and a row asserts that pressing it changes nothing and announces
nothing. The command it reached natively is reached by the path named, by keyboard.

**This table is for a keyboard whose command key is Control**, in Chromium and Firefox on Linux,
which is what D12 gates. On a Mac the same commands would move to Command, and Command+Left,
Command+Right and Command+Y are the browser's there. The web build therefore uses Control on
every system and says, where it says which browsers it was tested in, that a Mac's own
shortcuts are not designed yet; that is an issue in the milestone, filed with this section.

### W-A2a — the bridge, and the browser's keys — DONE 2026-11-25

**Sitting, 2026-11-25:** Jesse, with Orca, on the gate's bundle: "k looks good keep at it".
Unitemised: recorded as the batch passing as a whole. No row of the key table, neither region
chord and no line about editing a name in its middle was answered one by one, so each stays as
built and none is recorded as heard a particular way: Alt+Page Down and Up remain the region
chord, and review of a field's text by character was not asked for and is not designed.

Built by Claude Opus 5.5 in two passes; 537 tests, the native gate at 455 expectations, and the
web-app gate holding 19 rows in Chromium and 19 in Firefox. What differed from the section below:

- **The frame's own tree is readable.** With `enable_accesskit()` and no adapter, the focused
  widget's node is there at the end of the application's frame with its label, description,
  value, role and states. The bridge has one source, the node a desktop screen reader is given;
  no fallback was built.
- **The public value is `StudioApp::spoken_frame`**, a `SpokenFrame`: the focused control, the
  current text, what happened, the announcement, the ends of Tab's walk, whether anything is
  unsaved, and the page's key table. `evil-web` holds no string a person hears.
- **Exact modifiers are the browser's rule only.** The section's sentence would have changed the
  desktop — Ctrl+Shift+S no longer saving — and "native behaviour does not change" outranks it.
  The desktop's dispatch is what it was, key for key.
- **The build is decided in one place**, `Platform::of_this_build`; everything else reads the
  value. A control that is unavailable goes through `Refusable`: on the desktop it is the
  disabled control it was, in the browser it keeps its stop, says why, and refuses.
- **After Enter or Escape in a field, nothing holds egui's focus**; the field stays what is
  current, and Tab moves on from it by the library's own order. Handing egui the focus back
  reopened the edit.
- **B does not reach the renderer** — it only sets the range — but says the reason as Space
  does, since what it promises is playback.
- **Inside a text field the visitor's own editing chords pass**, a Mac's among them, by egui's
  account of the system. Outside one the table is a Control keyboard's (`#24`).
- **Left for a later batch, each named where it is owed:** the "Track actions" menu, unavailable
  only during a take, is not routed through `Refusable` and must be when recording reaches the
  browser (W3, W4); the SYNTH and KEYBOARD tabs and the WAV recovery window's controls are
  W-A2b's to take off the page.
- **The wasm is 5.99 MiB raw, 2.43 MiB gzipped**, under the 7 MiB budget.


**What it finds out first, before anything is built on it.** Three things, each a throwaway
check in both browsers whose result is written into the report:

- **Is the frame's own tree readable?** W-A1 put every name where AccessKit reads it. eframe's
  web runner throws the finished tree away, but `Context::accesskit_node_builder`
  (`egui-0.35.0/src/context.rs:3582`) reaches a node while the frame is being built. With
  `enable_accesskit()` called and no adapter attached, does the focused widget's node exist at
  the end of the application's frame, with its label, description, value, role and states? If
  yes, the bridge has one source, the node a desktop screen reader is given. **If no, the
  batch stops and reports**: the fallback — W0's `OutputEvent::FocusGained` paired with the
  focused id, plus the library's own names — is a second representation to keep true, and
  whether to build it is the planner's and Jesse's call.
- **What eframe does to each key before the application sees it.** For every chord in the key
  table and for Home, End, Enter, Delete, Ctrl+P and the function keys: whether eframe prevents
  the browser's default. W0 found it prevents the arrows, Ctrl+O, Ctrl+S, Space and every
  letter and does not prevent Home, End, Enter, Delete, F6, Ctrl+N, W, T, Z, Y.
- **What the dispatch does with an extra modifier.** Whether Ctrl+Shift+S, Ctrl+Alt+O and their
  like reach a command today.

**Builds:**

1. **What the library says, as one value, made for a surface that speaks by writing text.**
   `StudioApp` gains one public method, called by a front end after each frame. It returns the
   focused control — name, description, value, **its role and its states in words** (a check
   box that is checked, a menu that is open, a button that is unavailable and why), and
   whether it is a text entry — and what happened this frame: an outcome, a change of focus, a
   change of the focused control's name or state, a committed text entry. The desktop needs
   none of the words for role and state, because a screen reader composes them; they are
   written once, in `speech`, so the browser's wording has one home. **It is not read after the
   fact from the tree and the `Announcer`**: natively an outcome goes out in one frame and the
   name it changed is held to the next, and `end_frame` has consumed the outcome by then. The
   `Announcer` produces this value itself at the end of the frame, pairing an outcome with the
   name *as it now is*, so that one action is one value: Delete on a note followed by another
   yields "Removed." and the next note together, once, and nothing the frame after. This is
   the only item made public; `speech`, `announcer`, `regions` and `key_help` stay private, and
   `evil-web` contains no string a person hears. The value also says what a page must know and
   cannot ask egui: whether focus is on the first or the last stop of this frame, and whether
   the document has unsaved changes. `evil-web` gets it through a thin `eframe::App` of its
   own that runs the application's frame and then asks.
2. **The bridge**, in `crates/evil-web`, as W0-web's result describes it: the canvas
   `role="application"`, named, `aria-describedby` a visible *current* element that always
   holds the focused control in full; a polite, atomic, visually hidden live region written at
   most once a frame, while the page's focus is on the canvas **or on the adopted text
   entry**. What is written, and when, is stated and each line is a row: **focus moves to
   another control** — its name, role and state, once; **an outcome** — the outcome, then the
   name if it changed, as one string; **the focused control's value or state changes** with no
   outcome — the new value or state, once; **focus returns to the canvas from the page** —
   nothing, the screen reader reads the description itself. A string identical to the last one
   written is made to differ by a trailing no-break space that **alternates**, so a third and
   a fourth identical notice still speak. **While a key is held, nothing is written** — for
   the editors, because the library's names already rest, and for a standard control such as
   the tempo box under a held Up, because the value's changes rest by the same rule — and one
   write follows at release; the current element stays true throughout. A value that changes
   on a timer is never a change to announce: the transport's reading is the cached,
   read-on-demand name the desktop rests on, and the row that proves it under playback is
   entered in W-A2b's matrix as W3's and W4's. The bridge adds no timer of its own.
   Text reaches the page only as `textContent` and attribute values.
3. **The browser gets back what is not bound.** Dropping a chord from the application's tables
   does not return it to the browser: eframe cancels it when it sees it. A capture-phase
   listener — the one that releases Tab at the boundary — **stops a chord that is not in the
   web table from reaching eframe at all**, without cancelling it, so the browser does what it
   does: Ctrl+O its own dialog, Alt+Left back, Ctrl+P print. The rule is the table's last row,
   not a list: a chord with Ctrl, Alt or the logo key, or a function key, that the table does
   not hold is the browser's. Plain keys and Shift are untouched, so typing is. **While a
   text entry is being edited the table is a different one**: egui does its own select-all,
   copy, cut, paste, undo, word movement, word deletion and selection, and the input eframe
   keeps does not hold the field's text for a browser to do them on — so those chords go to
   egui, and only the browser's own navigation still goes to the browser. And because
   Alt+Left now leaves the page, **the page asks before it is left with unsaved work**: the
   `beforeunload` answer is "unsaved" when the library's value says so **or when any input
   has reached the canvas or the text entry since the last finished frame** — a key, a paste,
   a composed character — so an edit and Alt+Left pressed together cannot slip through the
   frame between them. The announced, keyboard-operable prompt for
   New and Open stays W5b's. The same listener cancels the browser's
   default for the kept chords eframe lets through — Home, End, Enter, Delete, the region
   chord — and the page does not scroll: a row reads the scroll position after each.
4. **The binding set has one home and takes a platform.** The table above becomes data in
   `key_help`: the region chord and every chord named in an announcement, a description or the
   start-up notice, **a menu item's label, a button's hover text and the Keyboard notes
   window** come from it — F6, Ctrl+N, Ctrl+O and Alt+Left are written in all of those today —
   and the dispatch matches a chord's modifiers exactly. The desktop's tables and strings do
   not change. Rows: nothing the web build can speak or show, the opened Project menu and the
   Keyboard notes window among it, contains "F6", "Alt+Left", "Alt+Right", "Ctrl+N", "Ctrl+O"
   or their spelled-out forms; a chord with an extra modifier does nothing.
5. **What does not work yet says so, and is not a chord.** Nothing can play in a browser until
   W3 and W4: Play, Record and the arranger's start-here reach a renderer that spawns a
   thread. In the web build until then each is unavailable with its reason ("Playback is not
   in the browser build yet."), Space and B announce that reason and start nothing, and no row
   plays. **And an unavailable control can be found.** egui takes a disabled widget out of the
   Tab order, and a desktop screen reader finds it anyway by reviewing the window; a canvas
   offers no review. So in the web build a control that is unavailable — Undo with nothing to
   undo, Play — keeps its place in the Tab order, is described as unavailable with its reason,
   looks as a disabled one does, and when activated does nothing but say the reason again.
   The desktop is unchanged. W3's and W4's sections remove the reason; the
   transport's playing rows are theirs. Save, with no file behind it, says "Not saved." and
   never "Saved"; Open says "Nothing opened."; New makes a new project when nothing is
   unsaved and refuses, saying why, when something is — until W5b gives the browser a prompt.
6. **Text entry.** eframe's hidden input is adopted as W0 adopted it: in the tree only while
   egui is editing text, labelled with the control's name, described by the current element,
   placed after the canvas, refusing focus otherwise; when an edit ends, focus is back on the
   canvas and the next key reaches the application. The current element holds the field's
   whole text as it is edited, and a committed value is announced once. **What it does not
   give**, and the section says so rather than hiding it: eframe's input holds only the
   characters being composed, so a screen reader's own review of the text — by character, by
   word, the caret, a selection — is not available. Whether hearing the whole value at rest is
   enough to edit a name in its middle is a line of the sitting, and if it is not, the remedy
   is W-A2b's first item.
7. **The focus boundary**, W0's mechanism with what its harness did not have: the set of
   stops changes when a menu, a window or the side panel opens, so the first and last stop are
   read from the frame, not remembered; a standing, named "leave the editor" control stays as
   the backstop; and focus arriving from the page enters at the first or the last stop by the
   direction it came from, through a sentinel before and after the canvas.
8. **The page.** `crates/evil-web/index.html` becomes the application's page for the gate — a
   heading, one sentence, a sentinel, the canvas, the current element, the live region, a
   sentinel, and after them the standing control, a button named "Leave the editor" that moves
   focus to the heading —
   laid out so the document never scrolls. Its shipped wording, the keyboard notes and the
   list of what is desktop-only are W-A2b's and W6's.

**Gate.** W0's `web-gate.sh` and `web-probe.mjs` are written against the scratch harness —
its element ids, its fixtures, its query string — and stay as that half's evidence. This batch
adds `coordination/web/probes/web-app-gate.sh` and its driver for the real bundle, starting
from the application's own default project, in headless Chromium and Firefox. A row passes
only when the element that has the page's focus is named and described by what the row
expects; **in Chromium the browser's real tree is read over CDP and asserted** — role, name,
description — not printed; in Firefox the check is Playwright's own computation and the row
says so, the real tree being the sitting's. Negative controls, each failing for its stated
reason, in each browser: a bundle whose live region is never written; one whose current
element is stale; one that binds a *not bound* chord.

- the nine steps as far as the browser build goes: a new project from the menu on a clean
  start, add an instrument, discover the instruments with the buttons, add a note, select it,
  change it, delete it, read the transport stopped; Save says "Not saved.";
- every line of item 2, Delete and Undo among them across every frame they take: one write,
  the final selection in it;
- three identical notices, three writes;
- focus into the canvas and out again in both directions, through every stop, with a menu
  open, a window open and the side panel's fields, and the "leave the editor" control;
- a held key: one write at rest, matching where the cursor is;
- leaving and returning: nothing written, the current thing readable;
- the tempo box and a name field: named where focus is, typed into, the current element true
  after each key and after an arrow, committed, heard once, the next key reaching the canvas;
- a check box, a menu and a disabled button: role and state in the current element, and a
  change of state written once;
- item 3's, 4's and 5's rows, as far as a synthetic key can show them: that a chord outside
  the table never reaches eframe and is not cancelled, that the application did nothing and
  wrote nothing, that the `beforeunload` answer is "unsaved" after an edit and in the same
  task as an edit. **What the browser then does with the chord is the sitting's**, and each
  such row says so;
- in a name field: select all and type replaces the name; a word is deleted; a selection is
  extended; typed text and a paste each make the page answer "unsaved" in the same task;
- a held Up on the tempo box: nothing written while it is held, one write at release;
- Undo on a clean start and Play: reached by Tab, described as unavailable with the reason,
  activated, the reason written, nothing changed;
- the region chord reaches the toolbar, the side panel and the editor, and back;
- a track named with `<`, `&` and a direction override, typed into its field, reaches the page
  as text. A newline cannot be typed into that field; its row is W5b's, when a crafted
  project can be opened.

And the native suite, clippy, fmt, the native gate — item 1 and item 4 touch the `Announcer`
and the dispatch — `check_wasm.sh`, `build_wasm.sh` within its budget, `web-smoke.sh`.

**Sitting** (Orca; Firefox, then Chromium; on the gate's own bundle), written down row by row,
a row not mentioned recorded as not answered:

- the nine steps as far as they go;
- a repeated notice, three times; a held key; moving between controls with Tab;
- the tempo box; a track's name edited **in its middle**;
- **every row of the key table pressed for real**: the kept chords do the application's thing
  and not the browser's; each *not bound* chord does the browser's thing; the page asks before
  Alt+Left leaves unsaved work;
- **the region chord**, both candidates: Alt+Page Down and Page Up, which the batch builds,
  and Ctrl+Alt+Period and Comma. The table takes whichever Jesse finds a browser and the
  desktop leave alone.

**Leaves out:** playing and recording (W3, W4); files (W5b); the MIDI input and its refresh
button, which are on a shown surface and silent — W-A2b takes them off the browser's toolbar
until W3 gives them states.

### W-A2b — the matrix, what is not shown, and the help — DONE 2026-11-27

**Sitting, 2026-11-27:** Jesse, with Orca, on the visitor's bundle built from `87fa107`: "sitting
passes". Unitemised: recorded as the batch passing as a whole, and W-A2 closed with it. Neither
question of the sitting's third part was answered by itself, so a change of state goes on being
said as the state alone — "…unavailable", "…pressed" — without the control's name.

Landed as `9c075c1`, then merged with the render lifecycle (`8e7caa5`) as `87fa107`: two files
conflicted, the resolution was reviewed, and the merged tree passed every gate below with 616
tests.

Built by Claude Opus 5.5 in three passes; 548 tests, the native gate at 455 expectations, and the
web-app gate holding 57 rows in five groups in each browser, with eight negative controls. What
differed from the section below:

- **What the browser leaves out is fifteen lines** of `platform.rs`: the four views, the
  Automation panel, the MIDI input, the six kinds of command that need a file or a renderer,
  the export row, and moving a window and resizing the side panel. The executor's own search of
  every way into a hidden view or a removed command found none the list did not name. The view
  is private to `app/view_selection.rs` and chosen through `select_view`.
- **One action is one write — W-A2a's rule, finished here.** The matrix found actions that
  wrote twice, a frame apart, when the control just used changed or went away. In the browser a
  frame that produces an outcome is now run again at once, so the outcome goes out with what
  the action left: "Merged into the unique timeline. Nothing in the editor has focus; …". The
  desktop still runs one pass. Two keys in one frame each act once through it — R-2's and
  R-18's browser tests.
- **The page's order** is the heading, the notes' button, the notes, a sentinel, the canvas,
  the current element, the live region, a sentinel, "Leave the editor". The canvas's floor is
  240 pixels or two fifths of the window's height, whichever is less, so a short window keeps
  its controls.
- **Three things the gate's bundle must carry or the gate refuses to start**: the marker only
  the feature compiles in, a digest of the twelve tracked fixtures, and a build identity made
  from the sources — which the visitor's bundle carries too, so the two are the same
  application.
- **The matrix is two groups**, the rows and the surfaces, to keep each inside five minutes a
  browser; the whole gate takes about twenty-six. Firefox's matrix group runs at four and a
  half of its five minutes.
- **The inventory** is `w-a2-inventory.md`: 45 announced in the browser, 3 unavailable until W3
  and W4, 41 absent, 33 standard, none failing.
- **The wasm is 5.99 MiB raw, 2.43 MiB gzipped**; the gate's is 6.05.
- **Heard and not changed:** after an Undo that empties the history the write ends
  "…unavailable", and after a sound is chosen "…pressed" — the state alone, without the
  control's name. It is the existing rule for a change of state, and a line of the sitting.


W-A2a made the browser build speak. W-A2b makes the page show only what has passed (D12), holds
it to W-A1's rows, and puts the keyboard notes where a visitor can read them before entering a
canvas that takes every key.

**Builds:**

1. **What the browser build shows is decided in one place, and enforced where a view changes.**
   `platform.rs` gains the list of what a platform shows. Two things read it and nothing else
   knows: each control, to decide whether it is drawn; and **the one place a view is selected**,
   which answers a request for a view the platform does not show by staying where it is — so
   a route nobody listed cannot arrive at a hidden view, and a project that asks for one opens
   on Song. That place does not exist yet: the view is assigned directly in more than a dozen
   sites. The batch makes the field private to one module with one `select_view`, sends every
   assignment through it, and a test asks for each view by every command that can ask. In the browser, absent — not drawn, not in the Tab order, not in the frame's tree:
   - the **Mixer, Synth, Keyboard and Pads** views, and every way in: their four tabs, +KIT,
     the button that reads Open Evil Synth or Open Pads, Samples, Modulation, Mixer & FX;
   - the Notes view's **Automation** panel, its toggle, and the side panel's Automation button;
   - the **MIDI input** and its refresh button, silent until W3 gives them states;
   - **what needs a file or a renderer**, wherever it is drawn: Import MIDI in the Project menu
     *and in the About window*, Recover rhythm from WAV, Relink MIDI, Export MIDI, the WAV
     renders, stems and parts, the Export toggle, and both Load files… buttons.
   **A drum track stays.** + Track › Drum track adds one and, in the browser, does not go to
   Pads: its notes are edited in the roll like any track's and its kit is chosen from the sound
   list. New, Open, Save, Save as, Keyboard notes and About stay, saying what W-A2a made them
   say until W5b. The executor does not trust this list: it greps every site that sets the view
   and every call of a removed command, and reports any way in the list does not name. Each
   thing comes back in the batch that makes it pass, by a line removed from the list. The
   desktop shows what it showed.
2. **Nothing on the page is pointer-only.** The inventory's two failing kinds that are not
   W3's — moving a window by its title bar, and dragging the side panel's width — are not
   offered in the browser: its windows do not move and its side panel does not resize, and
   neither the title bar nor the handle is a stop there at all — a stop that only ever dragged
   is removed, not left named. On the desktop both stay, and stay `#23`'s.
3. **The page says what it is, in its own HTML.** The keyboard notes, what is desktop-only
   for now, and the browsers it was tested in are **static text in `index.html`**, there the
   moment the page loads and there if the wasm never starts — not written by the application
   after a six-mebibyte download. They would otherwise be a second copy of the library's
   tables, so **a test holds the pair**: it generates the notes and the desktop-only list from
   the browser's tables and item 1's list and fails when `index.html` differs, and the page's
   header says so. A command the browser build refuses is in the notes with its reason —
   "Space: play and stop — not in the browser build yet" — never as if it worked, **and the
   Keyboard notes window inside the application is written by the same function**, so the two
   say the same of Space. The tested-
   browsers sentence, with the line that a Mac's shortcuts are not designed (`#24`), is the
   page's own; "`evil-web` writes no string" means no string at run time. **The notes do not
   cost the editor its room**: they sit in a disclosure above the canvas, closed when the page
   loads, whose opened body is a named, focusable region that scrolls within itself by the
   keyboard; the document still never scrolls. The page's order is stated and the entry rows
   are rewritten to it: the heading, the disclosure's button, its body when open, the
   sentinel, the canvas, the current element, the live region, the sentinel, "Leave the
   editor". The disclosure's button is a stop a visitor meets before the editor, and the rows
   say so.
4. **Fixtures for the gate, in a bundle a visitor never gets.** W-A1's rows start from projects
   the native gate writes into a temporary directory from its own script and opens by launch
   argument. A browser cannot open a file before W5b, and the application cannot be handed a
   project except by path. So:
   - the fixtures become **tracked files**, `coordination/web/probes/fixtures/*.evil` — one
     set, both gates. They are never opened in place: the native gate saves into some of them,
     so it copies the set into its temporary directory at each run, as it writes it there
     today. The set gains what it lacks: the native gate's default start is the Bach
     invention imported from MIDI, which a browser cannot import, so its project is tracked
     as a `.evil` with the same notes in the same order, the rows that only need its notes
     start from that on both gates, and one native row goes on importing the MIDI itself;
   - `midi-evil` and `evil-web` gain a cargo feature, off by default. Under it the library has
     a constructor that takes a project as text, and the entry reads `?fixture=<name>` and
     starts from one of those files, compiled in; and, for the absence rows' negative control
     only, `?shows=desktop` makes the page show what the desktop shows;
   - `build_wasm.sh` builds the visitor's bundle without the feature, exactly as now; with
     `--gate` it builds the other into `target/web/dist-gate/`, **with its own cargo target
     directory**, so a gate build can never leave its wasm where a visitor's build picks it up,
     under the same lock and swap. `check_wasm.sh` checks both feature sets;
   - `web-app-gate.sh` is given both bundles and each row says which it runs on: the fixture
     rows on the gate's; the absence, page-text and first-run rows on the visitor's. A row
     shows the visitor's bundle ignores `?fixture=` and `?shows=`, and that a marker string
     the feature alone compiles in is in the gate's wasm and not in the visitor's — the
     fixtures' own names are ordinary words and prove nothing; W6 asserts both again on what
     is shipped. The gate refuses to start without a gate bundle that carries the marker, so a
     stale or missing one is a refusal and not a row's failure; `check_wasm.sh`'s check of the
     feature has a target directory of its own too.
5. **The matrix below, as rows of `web-app-gate.sh`**, each starting from the fixture its
   native row starts from — taken from the native gate's own table, not chosen again — and
   each first asserting the project it loaded by name and track count, so a row cannot pass
   on the default project. The rows run in named groups — W-A2a's, the matrix, absence, the
   page — each with a deadline of five minutes a browser, where the whole gate takes about
   four minutes today for nineteen rows in both; a group that runs out says its name. R-2 and R-18 are the crate's tests: the batch adds their browser forms — the
   region chord for R-2, the browser's dispatch for R-18 — and names them.
6. **The inventory, re-read for the browser**: `coordination/web/w-a2-inventory.md`, every line
   of `w-a1-inventory.md` ending one of five ways — announced in the browser, with its row;
   **unavailable until a named batch**, with the row that hears its reason; absent from the
   browser, with its absence row and the batch that brings it back; a named standard control;
   or failing, listed. **W-A2 does not close with a failing line** that is not W3's.

**The matrix.** *CDP* is Chromium's real tree, asserted; *computed* is Playwright's own
computation in Firefox, whose real tree is the sitting's. A row whose native form turns on F6
is restated on the browser's region chord.

| row | natively | in the browser | where |
|---|---|---|---|
| W0 edges: top pitch, tick 0, empty pattern, full shared pattern | native gate | the same keys, the same words | CDP, computed |
| R-1 the cursor never moves to an identical twin | native gate | the same, from the fixture | CDP, computed |
| R-2 a region move and an arrow in the next frame | crate's tests | the crate's tests, on the browser's tables | tests |
| R-3 regions from the roll and back | native gate | Alt+Page Down and Up | CDP, computed (W-A2a's `regions`) |
| R-4 Delete beside an automation lane | native gate | **not applicable**: the Automation panel is absent; its absence is the row | CDP, computed |
| R-6 add in an empty pattern, undo: selection reset | native gate | the same | CDP, computed |
| R-7 a held Right, a held Up at the top | native gate | one write at rest (W-A2a's `held-key`), and Up held at the top | CDP, computed |
| R-8 delete the last track; the editor stop is add-a-track | native gate | the same, on the region chord | CDP, computed |
| R-9 add after the first of two twins, undo | native gate | the same | CDP, computed |
| R-10 the roll's description names every chord | native gate | every chord of the **browser's** table and none the browser keeps | CDP, computed |
| R-11 the transport read while playing | native gate | **W3's and W4's**: nothing plays yet; read stopped is W-A2a's | — |
| R-12 nothing focusable is unnamed | native gate | every stop Tab reaches on the Song and Notes views, a menu and each window: named, with a role | CDP, computed |
| R-13 a screen reader started after the application | native gate | **not applicable**: the page is always in the tree; a row reads it with no input since load | CDP, computed |
| R-14 every one-note edit from its button | native gate | the same | CDP, computed |
| R-15 duplicate a track, undo | native gate | the same | CDP, computed |
| R-16 a nudge past a neighbour, undo | native gate | the same | CDP, computed |
| R-17 Clean overlaps re-sorts; the cursor follows | native gate | the same | CDP, computed |
| R-18 two keys in one frame, three orders | crate's tests | the crate's tests | tests |
| R-19 Escape clears, then leaves | native gate | the same | CDP, computed |
| R-20 undo during a take | native gate | **W3's and W4's**: nothing records yet | — |
| R-21 the readout after a tempo change and a new project | native gate | change the tempo and read; on a fresh page, New and read. New with unsaved work refuses and says why — its own row, until W5b | CDP, computed |
| R-22 an unavailable control says why | native gate | W-A2a's `unavailable`, and each control item 1 leaves on the page that can be unavailable | CDP, computed |
| the instrument list | native gate | the Previous and Next buttons | CDP, computed |
| the Song sequences, the track panel, the roll's toolbar, the windows | native gate | the same, without what item 1 removes | CDP, computed |

**Gate** — in this order: the native suite, clippy, fmt and the native gate, since item 1
touches every surface's drawing and item 4 its fixtures; `check_wasm.sh`; `build_wasm.sh`
within its budget, then `build_wasm.sh --gate`; `web-smoke.sh`; and `web-app-gate.sh`, whose
rows are W-A2a's and:

- first, the row W-A2a owes: a click on a control from outside the editor, press and release
  with no frame between, is announced;
- the matrix;
- **absence**, stated as what can be observed: the page has one node for the whole editor, so
  there is no tree to search for a control's name. After a row has first found the controls
  that must be there, a walk by Tab through every stop of the Song and Notes views, each menu
  and each window never puts a removed thing in the current element; no menu path, chord or
  button changes the view to a hidden one; adding a drum track leaves the view where it was.
  The negative control is the gate's bundle with `?shows=desktop`, on which the walk must find
  the Mixer tab and fail;
- no window moves and the side panel does not resize: no stop named for either;
- the page's text: the notes hold every chord of the browser's table, none the browser keeps,
  and the reason beside each command that is refused; the desktop-only list names each thing
  item 1 removes; both are in the page before the wasm has started — a row delays the wasm
  and reads them — and come before the canvas in its order;
- the layout: at 1366 by 768, and at twice the text size, with the notes closed and with them
  open, the canvas keeps a stated least height and "Leave the editor" is reached;
- the visitor's bundle ignores `?fixture=` and `?shows=`.

**Sitting** (Orca; Firefox, then Chromium; on the visitor's bundle): read the page from its top
— the notes, what is desktop-only — then into the editor, across the toolbar and the side
panel, hearing nothing that leads somewhere that is not there. This sitting closes W-A2.

**Leaves out:** review of a field's text by character — W-A2a's sitting did not ask for it, and
it is `#25`, not a batch; everything a row above gives to W3, W4 or W5b; a
probe of Firefox's own accessibility tree, which stays the sitting's.

## W3 — audio and MIDI in the browser (`#5`) — DONE 2026-11-30

W-A2 left the browser build silent: Play, B and Record keep their stops and say "not in the
browser build yet". W3 makes Play heard and a take recordable from a MIDI input. Two batches, one
out at a time: **W3a**, Play; **W3b**, the MIDI input and Record. A spike measured what the
section stands on before it was settled: `coordination/web/w3-spike-result.md`, cited below by
its numbered findings.

### What this section decides

- **The library goes on naming no browser API.** The browser's sound and the browser's MIDI
  are each a seam the application is handed where it is made, as it is handed its `Dialogs`,
  and `evil-web` implements both. The desktop's side of each seam is today's code, moved and
  not changed.
- **In the browser a preview is one buffer on the page's own audio context — not rodio.** The
  record said to turn on rodio's `wasm-bindgen` feature. The spike did, and it plays in time
  (finding 3), but cpal feeds its stream from the page's own thread and the sound drops out
  whenever the page stops for longer than about 85 ms (finding 5); a sink kept between Plays
  plays the song at double speed after any such stop (finding 4); and nothing above rodio can
  see whether the context ever started (finding 2). A preview is already a whole rendered
  stereo buffer, which is the thing a browser plays best: handed to the context once, it is
  played on the browser's audio thread, in time whatever the page is doing (finding 6), and
  its position is the context's own clock. So rodio's feature stays off, and the played key and
  the pad — live sources, which a buffer is not — choose their own way in the batch that
  shows them. **Jesse's to overturn:** the other choice is the record's, a smaller batch by one
  seam and one module, with the dropouts.
- **Until W4, a render in the browser runs in place, and only a short one.** `RenderJob` does
  its work on a thread (`render_job.rs`, the one `std::thread::spawn` in `spawn`), and a page
  has none; the worker that replaces it is W4, which stands on W5a's byte interfaces, and D2's
  order is not reopened. So where there is no thread the same closure runs before `spawn`
  returns, its result waits in the same channel, and the application takes it on the next frame
  as it does today. The page does not answer while it runs: 0.6 s in Chromium and 3.3 s in
  Firefox for the Bach invention (finding 7). **What is rendered is bounded, by work and not
  by length alone.** *(Ruled by Jesse, 2026-11-27: a limit of five minutes, lowered until the
  page stops for no more than five seconds in either browser.)* A render's cost grows with how
  much sound is made, so the limit is on **track-minutes**: the tracks that sound, times the
  time from the song's start to the end of what is played — the renderer works from the start
  and hands back the range — at 48,000 samples a second, more in proportion at a higher rate.
  The Bach invention is 3.4 track-minutes and stops Firefox for 3.3 s; repeated to five
  minutes it is 10 and stops it for 6.1 s. The limit is **five track-minutes**. In the
  browser a preview over it is refused aloud — "Too much to play in the browser build yet." —
  and nothing is rendered. **It is a bound on a placeholder, not a promise**: notes sounding
  together cost more than notes in a line, and no count of them is taken. The batch adds a
  fixture of four tracks of chords at the limit and reports how long each browser stops for
  it; over five seconds, the limit comes down until it is not, and this section is corrected.
  W4 removes the limit with the freeze; D10 stands, and W6's inventory asserts the render
  runs in the worker.
- **One device site is gated now: Play.** *(Ruled by Jesse, 2026-11-27.)* Of the three places
  a device is opened (`app.rs` for the preview, `keyboard_page.rs` for a played key, `beats.rs`
  for a pad) only the first is on a surface the browser shows. D12 holds the Keyboard and Pads
  views back from the first release and D2's order has no batch that shows them, so the
  record's "press a pad, press a piano key" leaves W3's gate; whichever batch one day shows
  either view owns its device site.
- **The record said midir; the browser's MIDI is written on `web-sys` instead.** midir's web
  backend (`midir-0.11.1/src/backend/webmidi`) asks for access with system-exclusive rights, which
  is the wider permission, and reports nothing a page can turn into "unsupported", "refused" or
  "granted". midir stays the desktop's.
- **Asking is its own act.** Access to MIDI is asked for by the refresh button and by nothing
  else — not by making the application, not by reading the list.

### W3a — Play is heard — DONE 2026-11-27

**Sitting, 2026-11-27:** Jesse, with Orca, on the visitor's bundle built from `5154dc7`: "sitting
passes". Unitemised: recorded as the batch passing as a whole. The sitting's question — whether
what Orca says on Play should come before the sound — was not answered by itself, so the order
stays as built.

*As built, where it differs from what follows.* The limit stayed at five track-minutes: the
frame that handles Play took 0.6 s in Chromium and 3.5 s in Firefox for `bach`, 0.8 s and 4.1 s
for the Bach invention at the limit, and 0.6 s and 3.1 s for the four tracks of chords at the
limit — in this measure the chords cost less than the line. **A track is counted to where its
sound ends, not to the end of what is played**: a note that starts before that end is made
whole however far past it runs, and cutting it short was tried and changes five of the twelve
built-in sounds from their first frames, since they sweep their pitch over the note's length.
A track counts when it has a note of its own or a part before the end. The limit's function
takes about a microsecond. Space twice with the render between is heard by the tap as nothing,
on a fixture that sounds from its first frame, so the frame's order is as it was. The onset
detector is JavaScript beside the rows. Reviewed in code mode over two rounds: fifteen findings,
`review/web-w3/rebuttal-5.md`.

**Builds:**

1. **The seam.** The application is handed what plays a preview: given what a render
   returned — the sound and its channel meters — and whether it repeats, it returns the
   thing being played, which can be stopped and says whether it has finished, where it is,
   what its meters read, and whether its device is running; or the reason it could not
   start. `PreviewPlayer` is the desktop's side, unchanged, meters and all; its device is
   always running. The browser's side reads no meters: the Mixer is not shown there. The
   sound handed over is the range that was asked for, so where it starts and where it
   repeats are the application's as they are now.
2. **The browser's side, in `evil-web`.** One `AudioContext` for the page's life, made in the
   first `keydown` or `pointerdown` that reaches the listeners `keyboard.rs` already installs
   — tried again at each until one is made — and `resume()` called in every one after, its
   refusal caught and not logged: inside the event's own handler, where no browser's rule can
   call it late. With nothing pressed the page has made no context. A preview is one
   `AudioBuffer` at the sound's own sample rate through one `AudioBufferSourceNode`, with
   `loop` for a repeat; its position is the context's clock less the clock when it started,
   folded by the length when it repeats; **it has finished when that clock passes its
   length** — no listener is set on the node, so none can outlive it. Stop stops the node. A
   sound at a rate the browser will not make a buffer for is a device that could not start. Firefox makes a context suspended and starts it a moment later (finding 1),
   so the state read when the context is made decides nothing.
3. **The render, in place** — the decision above, as one function in `render_job.rs` that
   either spawns the worker or runs it. The in-place form is compiled where there is no
   thread and for tests, and a test holds it to the threaded form's result for one snapshot.
   `detach_if_stalled`, which spawns, is not reachable when nothing can stall; the batch shows
   that by a test or removes the path for the target.
4. **Play, Stop and B stop being refused.** `Platform::playback_refused` goes, and
   `Unavailable::NoPlaybackInBrowser` with it. Record keeps its stop and a reason of its own —
   "Recording is not in the browser build yet." — until W3b. The limit above is one function
   beside the platform's other answers, asked before a render is accepted. It reads the end
   of what is played from the project's timing and counts the tracks that are not muted and
   have a part before that end; it does not expand the song into a performance, which is
   most of what a render costs, and the batch reports how long it takes on the largest
   fixture.
5. **A device that does not start says so**, and saying is reporting — what the status line,
   the announcer and the bridge all read; today a failure to open is only shown:
   - the device cannot be opened: "Could not start audio preview: …", reported, on the desktop
     as in the browser. Nothing is played;
   - a preview whose device has not been running for three seconds — at its start or in its
     middle — is stopped, and "The browser is not playing the sound; press Play again." is
     reported. The context is kept: the press that follows resumes it in its handler. The
     desktop's device is always running, so nothing there changes. The application already
     wakes ten times a second, which is what counts the three seconds.
6. **A key pressed while the page was rendering.** It arrives in the frame that takes the
   finished render, after it (finding 8): the preview is started and stopped within the
   frame. The spike heard nothing then, but through rodio and a context made that instant; a
   node started and stopped in one turn on a context already running is not measured. The
   order is left as it is and the row decides: if the tap hears anything, the batch handles
   the frame's keys before a finished render is played, in the browser, and says so.
7. **Sources a page cannot read.** A track whose sound is a patch or a kit named by a path
   cannot be resolved before W5a. The render's existing error for it is reported, and the
   transport returns to stopped. The built-in sounds, all the browser's sound list offers
   until W5b, resolve without a file (`evil-render`'s `load_patch` reads one only for a name
   ending `.json`).
8. **What moves with the refusals** — listed so that no gate is left asserting the opposite:
   the browser-platform tests that hear "Playback is not in the browser build yet."
   (`front_end_browser_tests.rs`); the page-notes test's suffixes (`page_notes_tests.rs`) and
   `index.html` regenerated from it; in `web-app-gate.sh`, the `unavailable` row for Play,
   Space and B (`web-app-rows.mjs`), the page group's `REFUSED` and `BROWSER_CHORDS` lists
   (`web-app-page-rows.mjs`), and the matrix's `r22-unavailable-controls` and
   `song-by-keyboard`, which hear the refusal from Play and from B
   (`web-app-matrix-rows.mjs`); and the inventory's three lines. Each is changed to what is
   now true, and Record's new reason takes the place of the old wherever Record is heard.
   The executor does not trust this list: it searches the tests and the probes for the old
   sentence and for `PLAYBACK`, and reports any place the list does not name.

**Known, and not this batch's:** a sound made in the browser is the rendered sound resampled
by the browser to the device's rate, where the desktop's is resampled by rodio; nothing holds
the two to each other and nothing needs to.

**Gate** — in this order: the native suite, with item 8's browser-platform tests changed and
no other; clippy, fmt, the audit; the native gate, whose transcript must not change by one
expectation; `check_wasm.sh`; `build_wasm.sh` within its budget, and `build_wasm.sh --gate`,
whose size is reported — the budget is the visitor's; `web-smoke.sh`, with one assertion added
to its two passing runs — no `AudioContext` was constructed; and `web-app-gate.sh`, with item
8's rows changed and a new group, `playing`, in both browsers on the gate's bundle.

The probe's tap and its onset detector are the spike's, made the gate's and **committed
with this batch under `coordination/web/probes/`** — until then they are in no commit, and
the handoff carries them: a script
installed before the page's own that counts constructions of `AudioContext`, hears everything
connected **into** a destination, and passes it on at no volume — headless Firefox plays
through the machine's real audio server (finding 9), and a gate is not to be heard. Three
things the gate says before any row: that its tap hears an oscillator the probe connects and
nothing without one; that Firefox has an audio server to play to, without which its context
never starts and the group is refused, not failed; and that **a row about a page nobody has
touched reads the page only through its console until that row's own key or click is past**,
because `page.evaluate` is itself a gesture to both browsers (finding 10). The rows:

- **R-11 in the browser**: read the transport stopped; Space; read it playing; the position
  read twice a second apart has advanced by about a second; the tap heard sound; Space; read
  stopped; the tap falls silent. From the `long` fixture, as natively;
- the same by a click on Play and Stop — **a real click**, the browser's own pointer moved to
  the button and pressed, since an event the page makes for itself is no gesture and the
  gate's existing pointer rows make theirs; where the button is comes from the bridge or
  from a stated place at the gate's window size, and the row passes on what the tap hears;
- **in time**: the `long` fixture's first sixteen onsets are each within 25 ms of half a
  second after the last — the spike's detector is good to 12 — on a first Play, on a second,
  and with the page stopped for 200 ms every second while it plays;
- **keys alone**: on a fresh page that has had no pointer event, Tab to Play and Space — the
  tap hears it. And **a click alone**: on a fresh page, one click on Play;
- **twenty Plays and Stops**: one context was constructed, and the twentieth is heard;
- **Space twice with the render between**: the tap hears nothing and the transport reads
  stopped;
- **the end of the song**: the `arrangement` fixture plays to its end and the transport then
  reads stopped; **a repeat** plays past its end and the position read has gone back;
- **B, then Space** plays from the bar and the position read says so;
- **too much**: the fixture at the limit plays; one a bar longer is refused with its
  sentence, on Play of the whole and on Play of two bars at its end, and nothing is rendered
  — the frame that refuses is as short as any — while Play of its first bars is heard;
- **Record** keeps its stop and says its new reason;
- **a device that will not open**: the probe makes the constructor throw; Play says the
  failure, the transport reads stopped, and with the constructor restored Play is heard;
- **a context that never starts**: the probe keeps it suspended; within four seconds item
  5's sentence is heard and the transport reads stopped; released, the next Play is heard,
  and still one context was constructed. **And one that stops**: suspended by the probe ten
  seconds into a song, the same;
- **Stop, then wait**, and the song's end, then wait: five seconds on, the page answers a
  key and has logged nothing;
- **negative control**: on a page where Play was never pressed the tap hears nothing, and the
  row that expects sound fails on it.

The batch reports, measured: how long the frame that handles Play takes for `bach`, for
the Bach invention at the limit and for the four tracks of chords at the limit, in both
browsers.

**Sitting** (Firefox, then Chromium; with Orca): Play by Space and by the button — is the song
heard, from its start, in time; is what Orca says on Play heard over the music or lost under
it, and which would Jesse rather; move about the roll and open a menu while it plays — does
the sound hold; Stop; play to the end.

**Leaves out:** Record and the MIDI input (W3b); a played key and a pad; any render off the
page's thread (W4); a sound from a file (W5a, W5b).

### W3b — the MIDI input, and a take — BUILT 2026-11-28

*As built, where it differs from what follows.* **What the first run found:** headless Chromium
and headless Firefox both list this machine's MIDI Through port and loop a note back through
it, so the row through it is in the group, in both browsers; it is not run on a machine with no
such port, and says so, and it refuses to run while anything is subscribed to the port.
Playwright cannot answer Firefox's prompt, which is a site-permission add-on's in the browser's
own chrome: the gate grants or refuses through preferences, and the real prompt is the
sitting's. Chromium under Playwright needs the `midi-sysex` permission granted beside `midi`
even for a request without system-exclusive, which the page still never asks for.

**A port that reads disconnected is not listed** (item 4's pending port, changed in review): a
browser may keep an unplugged port in its map, and the chosen port would then never be said to
be gone. So an opening that resolves with its device gone is said as the port going, once, and
nothing stays chosen; it is chosen again when it is back. A port that stays listed as connected
with its connection pending is still waited for, as item 4 says.

**A take with no preview is a running transport**: Space and the transport's button stop it.
Record over the limit stops a preview already playing. A device that stops running during a
take gives up only the sound, and its reason is "the browser is not playing the sound." —
without "press Play again", which would end the take. The port going is said alone and stays
the control's description: the count is not said after it. Refresh reads the ports again after
a reading that failed. Off is not reported: the list reads "MIDI input: off" where focus
returns. **On the desktop**, Refresh now says the count aloud, and a port chosen by the keys
brings focus back to the list.

The take row's "within a tenth of a second" is measured against the beat the note was sent on,
since the transport reads whole beats: 21–29 ms in both browsers. The application's bundle is
6.04 MiB.

**Landed 2026-11-30** as `b6395b1`, merged into `jesse` as `266b6ac` over the arcade hardware
controls; every gate, the native one included (its 455 expectations unchanged), ran on the
merged tree first, where the bundle is 6.10 MiB.

**Sitting, 2026-11-30:** Jesse, on the visitor's bundle built from `266b6ac`: "the W3b sitting
went well". Unitemised: recorded as the batch passing as a whole. Which of the sheet's steps
were run — the browsers' own permission prompts, and a real device unplugged, which the gate
could not do — was not said. The same day: "compat passed", on Iroh, against `jesse` with this
batch in it.

**Builds:**

1. **The seam.** The application is handed its MIDI ports. Three acts and a standing:
   **ask** — the only one that may put a prompt in front of a person; **the ports**, each
   with a name and an identity, read from whatever access there already is and never asking;
   **connect**, by identity, to a callback; and where things stand — unsupported, not asked,
   asking, refused, granted, or failed with a reason. The desktop's side is midir, as now:
   asking does nothing, the standing is granted, or failed with the sentence a failed
   enumeration shows today. `MidiInput` is made without asking — its constructor's refresh
   reads the ports and nothing more, and what it finds is neither reported nor made the
   control's description, so a page nobody touched and the native gate's dump both read as
   they do now. The refresh button asks, then reads.
2. **The browser's side, in `evil-web`**, over `navigator.requestMIDIAccess` without
   system-exclusive. **One access object is kept**: once access is granted, Refresh reads
   that object's inputs again and asks the browser nothing, so a Refresh in the middle of a
   take changes no port and no listener. The browser answers later than it is asked; the
   application already wakes ten times a second and reads where things stand each time, so
   an answer is said within that, with no pointer moved.
3. **The chosen port is kept by its identity, not its place in the list**, on both builds —
   the browser's `MIDIPort.id`, midir's `MidiInputPort::id`. A list that changes around the
   chosen port leaves it chosen and connected; the selection ends only when that port is gone.
   Today a port removed ahead of the chosen one moves the selection to its neighbour or drops
   a port that is still there; that is fixed on the desktop too, with a test, since it is one
   rule.
4. **One listener, and the newest choice wins.** A connection asks the browser to open its
   port and stands at opening, open or failed. It is open when the port itself reads open and
   connected — not when the promise resolves, which it may do with the port still pending
   because the device left meanwhile; "Recording MIDI from …" is said then and not before; a
   failure says "Could not open the MIDI input: …" and leaves nothing chosen. **A port that
   stays pending is read again on each wake**: when it reads open — the device came back —
   its listener is set and its sentence said then, under the same generation. Every choice —
   a port, Off, the same port again — is a new generation: the listener is taken off the
   port the moment a choice ends, before anything of it is dropped, since a message for a
   listener that has gone would end the page; an answer that comes for an older generation
   changes nothing and sets no listener; so a port never has two. **Ports are not closed**:
   a port with no listener sends the page nothing, and the browser lets go of them when the
   page goes — so there is no close to race the next opening.
5. **`Shown::MidiInput` leaves the list of what the browser leaves out**, and every sentence
   is said, not only shown. The port list and the refresh button are drawn, named as they are
   natively. Each change of standing or of connection after the first read is reported once —
   today it is a small label beside the control and nothing reads it — and is the control's
   description until the next. One sentence each, made in `speech.rs`:
   - not asked — "Press Refresh MIDI inputs to look for a MIDI input."; in the browser this
     is the description from the start, said to whoever reaches the control;
   - unsupported — "This browser has no MIDI input.";
   - asking — "Waiting for the browser's permission for MIDI."; a Refresh pressed meanwhile
     says it again and asks nothing;
   - refused — "The browser refused MIDI input; allow it in the browser's settings for this
     page."; a Refresh after it asks the browser again and says what comes back, which may be
     the same refusal with no prompt;
   - granted — "MIDI inputs: " and the count, or "No MIDI input found.";
   - failed — the desktop's existing sentence for a failed enumeration;
   - in the browser, a port that appears or goes after access is granted is said when the
     browser says the list changed. The desktop reads its list when Refresh is pressed, as
     now, and says a change then: its enumeration opens a MIDI client each time and is not
     run on every wake;
   - the chosen port going — the desktop's existing sentence.
6. **Record stops being refused**, and its reason goes. A take records what the chosen port
   sends — notes, pitch bend, pressure and controllers — through the same queue on both
   builds. Each message's input timestamp is mapped onto the take's monotonic clock.
7. **A take keeps the desktop's rule for a preview it cannot have, and says it every time.**
   The recorder has its own clock, made when Record is pressed, and a take goes on without a
   preview: `render_job_queued_file_refuses_preview_but_recording_continues_independently`
   holds that the take continues. What says so today is one branch — a render that fails
   while a take runs reports "Recording with the independent clock; audio preview
   unavailable: …". A preview can now fail a take four more ways: the limit refuses it, the
   device cannot be opened, the device is not running, the sound's rate has no buffer. **One
   function makes that sentence from a reason, and every way a preview is lost while a take
   runs reports through it** — the existing branch included, on both builds — so a person is
   never told only that the preview failed and left to guess whether the take did. None ends
   the take. In the
   browser the recorder is made after the render has run, so its clock starts a frame before
   the sound.
8. **What moves:** `shown_tests.rs`'s two lines for the MIDI input, the absence walk's
   (`web-app-page-rows.mjs`), every row and test that hears Record's reason, the page's
   desktop-only list and its test, and the inventory's lines for Record, the MIDI input and
   "MIDI support could not be initialized".

**What the first run may find:** whether Firefox answers `requestMIDIAccess` through a prompt
Playwright can answer — it has the function: `web-smoke.sh`'s `asks-for-midi` control wraps
the browser's own and fails in Firefox as it must; and whether headless Chromium lists the
machine's ALSA sequencer ports. Where it does, a row through the kernel's MIDI Through port
is **required**, not offered; where it does not, a real port is the sitting's alone and that
is said here before the batch is built (D4).

**Gate** — the native suite with item 3's test and item 8's changes; clippy, fmt,
the audit; the native gate's transcript unchanged; the wasm check and both builds;
`web-smoke.sh`, still proving a page nobody touched asks for no MIDI; and `web-app-gate.sh`'s
new group, `midi`, in both browsers. The probe stands in for the browser's MIDI with a script
installed before the page's own — an access object whose inputs the probe adds, removes,
opens, leaves pending or refuses to open, and sends from, and which records every listener
set and taken off — so every state has a row in both browsers whatever either offers:

- nothing is asked before Refresh — counted by the probe — on a page that has been played and
  edited; the control's description then is the not-asked sentence; and one Refresh asks once;
- unsupported: the function is absent; Refresh says so;
- refused: the sentence; a second Refresh asks again and says the same;
- asking: the request is left unanswered; the sentence; a second Refresh asks nothing; the
  page still answers keys. Answered with no input from the probe after, the list is said
  within a second;
- granted with two inputs: the list holds both by name; choosing one is announced when it
  opens;
- **a port that will not open**: its sentence, and nothing is chosen; **one whose opening
  resolves still pending** is not said to be recording, and when the probe then makes it
  open, is — and a note sent after is in the take; and one whose opening is answered
  after Off was chosen changes nothing and sets no listener;
- **Off, then a message**: after Off, and after another port is chosen, the first port has no
  listener, the probe sends from it, and the page goes on answering keys;
- **the same port again while it opens**: A, Off, A, then both answers in either order — one
  listener, and one note sent is one note in the take;
- **Refresh during a take**: the browser is asked nothing, and the take goes on with one
  listener;
- **a take**: choose the input, Record, the probe sends two notes a second apart, a bend and a
  controller, Stop take; the roll reads two notes about a second apart, the first within a
  tenth of a second of where the transport's position read when it was sent, and the take
  is one undo entry;
- **Record over the limit**, **Record with a context that never starts** and **Record with a
  constructor that throws**: the take goes
  on, the independent clock's sentence is said with the reason, and a note sent is in it;
- **R-20 in the browser**: undo during a take, as natively;
- **the list changing around the chosen port**: the first of two removed while the second is
  chosen; one added ahead of it; two with the same name — the chosen one goes on recording;
- the chosen port removed with a note held: said once, and after Stop take the note has its
  end;
- negative control: with the stand-in sending nothing, the take row fails.

**Sitting** (Chromium, with Orca, and Firefox if it offers a prompt): Jesse's own keyboard or
a virtual port — Refresh, the browser's prompt, choose the input, record four notes while the
song plays, stop, hear them back in time. Then the same with the permission refused. The real
prompt and a real device are judged here.

**Leaves out:** MIDI output; a played key on the Keyboard view and a pad; system-exclusive
messages, which this build never asks the right to read; an event's own timestamp, which
neither build uses — an issue for both, filed when this section settles.

## W5a — the shared crates read and write bytes (`#7`, first half) — DONE 2026-11-30

The batch after W3. The Decisions hold (D10 is the one this batch answers: W5a is the byte
interfaces, W4 the worker that stands on them, W5b the browser's dialogs, saves and
downloads). Written against `jesse` at `266b6ac`; reviewed in plan mode over three rounds by
deepseek and gemini, twenty-one findings of the first two rounds and all nine of the third
taken in.
One batch, one executor, no screen in it. Nothing a person sees or hears changes on the
desktop; in the browser one error sentence changes (Builds, item 5), and the batch has no
sitting.

### What this section decides

A browser has no file system. Today the shared crates reach the disk in four ways: a render
resolves a track's sound by joining a name onto a directory (`evil-render`'s `load_patch` and
`load_drum_kit`, through `RenderSnapshot`'s `reference_base: PathBuf`, and `evil-exports`'
`patch_base: &Path`); audio is decoded from and encoded to a path (`evil-synth`'s `read_wav`,
`read_aiff`, `read_audio`, `write_wav`; `evil-imports`' `read_wav`, `analyze_file`); a document
is loaded from and saved to a path (`Project::load`, `save`, `atomic_write`, `DrumKit::read`,
`import_midi_file`); and the recovery draft does all of it in one function (`create_draft`
reads a recording by path and saves a project by path). All of it compiles for `wasm32` —
`std::fs` exists there — and fails when called. So the browser build type-checks while holding
calls that cannot work, and nothing says which.

After this batch: **every one of those has a form that takes or gives bytes, on every target;
the forms that take a path exist only where there is a file system; and on `wasm32` a call
that would have needed the disk does not compile.** Kits and patches carry their audio inside
their JSON, so a project has exactly two kinds of outside reference — a patch named by a
`.json` path and a kit named by an `.evilkit` path — and the resolver is that small.

### Builds

1. **The resolver, in `evil-render`.** A trait, `InstrumentSources`, with two acts. **Read**:
   given a kind (patch or kit), the reference a project holds for it (the string in
   `InstrumentSource::Synth { patch }` or `DrumKit { kit }`) and the most bytes the caller
   will take, give that source's bytes — **never more than the limit plus one byte, cut
   there** — or say why not. The cut is the whole of the limit's enforcement in the
   resolver: it is the loader that sees one byte too many and says so, in its own order and
   its own words, so both implementations behave alike on the same file. **Shared**: give an owned copy of itself that a render can keep and send to
   another thread (`Arc<dyn InstrumentSources + Send + Sync>`) — `render_project` is handed a
   borrow and builds a `RenderSnapshot` that outlives it. Its error is a type of its own,
   carrying the reference and one of two things: not among the sources given; an I/O
   failure, with the path that was tried and the system's error. The limit
   is a `u64` and "no limit" is `u64::MAX`, so the read's "one byte more" is a saturating
   add: a kit is read under `MAX_BANK_BYTES`, **a patch under no limit, as now**
   (`load_patch_file` reads a patch whole today, and a new refusal would be a new sentence).
   The shape — a trait with these two acts, implemented for `Path` and `PathBuf`, held as
   `Arc<dyn … + Send + Sync>`, passed as `&(impl … + ?Sized)`, a trait object passed back
   through the same functions — was compiled and run as a model before this section was settled. Built-in names (`evil_synth::preset`'s, `"maxwell"`, `"chiptune"`) never reach it,
   as now. Two implementations:
   - **a directory** — `impl InstrumentSources for Path` and `for PathBuf`, compiled only where
     `not(target_arch = "wasm32")`: it reads `self.join(reference)`, stopping at the limit plus
     one byte as `DrumKit::read` does now, so an oversized bank is never read whole; the
     bounded read is one helper over `impl Read`, so a test can hand it a reader
     that counts. Its `shared` is its `PathBuf`. `load_patch` and `load_drum_kit` turn the
     resolver's error into today's, sentence for sentence: `Error::PatchIo` with the joined
     path; the kit's `InvalidKit` with the operating system's message; "bank exceeds 128 MiB";
     and a file that is not UTF-8 says what `read_to_string` says now. **The order of a
     kit's checks stays today's**: the bounded read, then UTF-8, then the length — a bank
     over the limit whose first bytes are not text says it is not text, as now.
   - **a set held in memory** — `MemorySources`, on every target: a map from a kind and a
     reference to bytes, empty by default, filled by `insert`; the map and each entry's
     bytes are behind `Arc`s, so `shared` copies no audio and an `insert` made while a
     render holds a share copies only the map. A share is what the set held when it was
     taken: a render sees every insert made before its snapshot and none after. A read cuts
     at the limit plus one, as the directory's does. **Its key is the kind with the project's
     reference string, byte for byte** — a patch and a kit may share a name and are two
     entries — a `../` or an
     absolute reference is a key like any other, and nothing is normalised: the desktop's
     `join` normalises nothing either, and which picked file answers which reference is
     W5b's to settle with the person. A reference it does not hold is an error that names
     the reference and says it is not among the files given — one sentence, made once, since
     W4 and W5b will show it to a person. **Where each caller says it:** `load_patch` and `load_drum_kit` give it as one new
     variant of `evil_render::Error` that shows the resolver's sentence and nothing more
     (the only new public variant in the batch; `compat/` may match on the enum, which is
     gate 6's to find); `evil-exports` and `Sound::load` therefore show the bare sentence,
     and a render shows it as it shows every failure to resolve today — inside
     `InstrumentResolution`, "could not resolve instrument source …: " and then the
     sentence, once. Each of the three is a test.
   And one function for W4 and W5b to stand on: `required_sources(&Project)`, each kind-and-reference
   a project names that is not built in, once, in instrument order. **It asks the loaders'
   own question** — one predicate of a kind and a reference, used by `load_patch`,
   `load_drum_kit`, it, and the application's two copies of the rule in `instruments.rs`
   (`Sound::from_source` and the rebase), says whether a reference is built in — and the
   rule is each loader's own, which differ: a patch is a file when its name ends `.json` in
   any case; a kit is a file unless it is exactly `maxwell` or `chiptune`, so a kit named
   `drums` is a file. It lists every
   instrument's reference, whether or not a track sounds it: it is what the project names.
   A render still resolves only what it plays, so a missing source nothing plays stops
   nothing; W4 and W5b are owed that distinction in their sections.
   `load_patch`, `load_drum_kit`, the whole render family — `render_project`,
   `render_project_scoped`, `render_project_range`, `render_project_scoped_range` — and
   `evil-exports`' `export_native_project` take `&(impl InstrumentSources + ?Sized)` where
   they take `&Path` today; the family builds its snapshot from `sources.shared()`. **Because the trait is implemented for a path, every existing caller — this
   workspace's, its tests', and `compat/`'s — compiles unchanged on the desktop, with no twin
   names**; that is what the plan's "the old path-based signatures stay as thin wrappers"
   comes to. `RenderSnapshot` holds `Arc<dyn InstrumentSources + Send + Sync>` in place of
   `reference_base`, and its four constructors take
   `impl InstrumentSources + Send + Sync + 'static` where they take `PathBuf`. **The first
   thing built is the test that calls each widened function with a `&Path`, a `&PathBuf`,
   `Path::new(".")` and a `&MemorySources`, and each constructor with a `PathBuf` and a
   `MemorySources`** (`evil-exports`' in `evil-exports`, which is the crate that can see
   both): if that shape does not compile, the executor stops and says so before touching a
   call site. One caller this cannot keep: a constructor handed `Default::default()` no
   longer infers its type. None is in this workspace; gate 6 says whether `compat/` has one.
   `load_patch_file(path)` and `export_native_project_to_path` are files by their nature and
   become native-only.
2. **Audio as bytes, in `evil-synth`.** `decode_wav(&[u8])`, `decode_aiff(&[u8])` and
   `decode_audio(file_name, &[u8])` — the last chooses by the name's extension exactly as
   `read_audio` does — with every bound and message the path forms have now.
   `RenderedSound::to_wav_bytes` and `StereoSound::to_wav_bytes`, each with its
   cancellation-aware form, giving the same bytes `write_wav` puts in a file, held by a test
   that compares them. **Each format's rules are written once, over `Read + Seek` for
   decoding and `Write + Seek` for encoding; the path form hands that a file, the byte form a
   cursor.** So the desktop still refuses a three-hour WAV from its header without reading
   it, still writes a render a frame at a time, still discovers a full disk when it happens,
   and a cancelled write still leaves the partial file `render_job.rs` describes. (AIFF is
   read whole by `read_aiff` today and stays so.) **A cancelled `to_wav_bytes` gives the
   cancellation error and no bytes.** The path forms stay, native-only — `read_mono_wav`
   and `read_mono_aiff` with them; the byte forms need no mono twin, since
   `DecodedAudio::into_mono` is the whole of it. Over a `Vec`, the encoder is handed
   `&mut Cursor`, so the bytes are still there when hound's `finalize` has consumed the
   writer. `SampleOscillator` and `DrumPad`
   gain `from_audio_bytes(file_name, &[u8])` — the name gives the stem that becomes the
   sample's name and the extension that chooses the decoder. **Their `read*` forms are not
   wrappers of it**: they go on calling the path decoders, which refuse an over-long file
   from its header, and both ways in meet at `from_decoded`. They become native-only.
3. **Documents as bytes.** `Project::from_json` and `to_json_pretty`, `DrumKit::from_json` and
   `to_json`, and `evil_imports::import_midi(&[u8])` already are. `DrumKit::from_bytes(&[u8])`
   is added with `read`'s bound and `read`'s sentence, and `read` becomes the bounded read
   and then it; `from_json` takes a string already in memory and stays unbounded, as now.
   `Project::load` and `save`, `atomic_write`, `DrumKit::read`, `import_midi_file` and
   `append_midi_file` become native-only (`append_midi` on bytes exists or is added, whichever
   the executor finds). `DrumKit::read` hands `from_bytes` what its bounded read gave, so
   the order of a kit's checks is `from_bytes`' and is one order for a file, a directory's
   source and a memory set's. That removes `evil-project`'s atomic save from the `wasm32` build, and with it
   the one lint (`drop(file)`) that kept the shared crates out of the `wasm32` clippy run.
4. **The recovery draft, in `evil-imports`.** `decode_wav(&[u8])` and
   `analyze_bytes(&[u8])` beside `read_wav` and `analyze_file`, which become native-only; and `draft_from_bytes(name,
   bytes, bpm, grid)` giving the drafted `Project` and what the report holds apart from where
   it was saved — everything `create_draft` does between reading the recording and saving the
   project. `create_draft(source, output, …)` stays, native-only, and — like `read_wav` and
   `analyze_file` — **goes on opening its recording through hound by path**, so a missing or
   unreadable recording says what it says today; it shares everything after the decode with
   `draft_from_bytes`, then saves and fills the report's `output`; its `DraftReport` reads as it does now, field for
   field. The crate's binary (`src/main.rs`) is the desktop's and is not built for `wasm32`.
   No bound is added to the analysis: the desktop has none and must not change, and the
   browser's ceiling is W4's to state, where the analysis runs in the worker.
5. **The application's own calls** (`crates/midi-evil`), where a path form is used outside a
   test. Three kinds, and the executor lists every site it finds under one of them in its
   report — the planner's list below is from a grep and is not to be trusted over the
   compiler:
   - **the render and the sounds a project names** — `app.rs`'s `RenderSnapshot`
     constructions for a preview and `load_patch` / `load_drum_kit` against `patch_base()`,
     and `instruments.rs`'s `Sound::load`, which takes the sources as an argument in place
     of its `Path::new(".")`. `Sound::from_source` makes a sound for every instrument a
     project names, and on the desktop turns a file's reference into an absolute path; on
     the browser's platform it keeps the reference as the project wrote it, since that is
     the memory set's key and a browser has no directory to join it to. The application
     **owns one `MemorySources`** for the open document — a field, empty in this batch,
     which W5b fills — and one function gives the sources for the open document: on the
     desktop the directory `patch_base()` gives now; in the browser a share of that set. A
     test on the browser's platform (the kind `front_end_browser_tests.rs` already runs
     natively) holds the whole chain: a project naming a patch file and a kit file,
     `required_sources`, the set filled with exactly those keys, `Sound::from_source`,
     `load`, and a preview render that resolves both. So
     W3a's "a track whose sound is named by a path cannot be resolved" becomes the resolver's
     own sentence in the browser, and the playing row that hears today's error moves to it.
   - **a file command the browser already refuses or does not show** — open, save, the linked
     MIDI, MIDI import and export, the WAV, stem and part exports with their snapshots, patch load and save, the bank's kit and pad files, the patch
     lab's sample import and audition export, the recovery draft, and the render job's
     publication to a path. In `render_job.rs` that is a set, gated together:
     `destination_identity`, `validate_destination_parent`, `PublicationLock`,
     `TemporaryOutput`, `publish_wav`, `WavExportQueue`, the `start_*_wav` constructors, and
     the branch of `spawn` that has an output path — **`RenderJob` itself, `WorkerPlace` and
     the render that publishes nothing stay on `wasm32`, since they are how the browser
     plays**; the executor's report gives the set as it found it. Each body that touches a path is compiled only for the
     desktop; the browser's side is what it is today — the command refused through
     `platform.rs` with its reason, or not shown — and **no reason, no show-list entry and no
     refusal changes in this batch**. Where the compiler forces a browser-side body to exist,
     it is the refusal the command already gives, not a new sentence and not a panic. **The
     report says, for each command in this kind, how the browser keeps a person from it
     today** (which refusal, or which show-list entry). One that turns out to be reachable
     in the browser is a finding about the tree as it is: it is reported, given the
     refusal its neighbours have, and named in the commit.
6. **The lint that W1 could not have.** `scripts/check_wasm.sh` checks and lints
   `-p evil-project -p evil-performance -p evil-synth -p evil-beats -p evil-imports
   -p evil-exports -p evil-render`, their libraries (`--lib`), for `wasm32-unknown-unknown`
   with `-D warnings`, beside
   `midi-evil` and `evil-web`, in both feature sets; the `wasm-check` workflow runs the same
   script, so CI holds it.

### What must not change

- **Desktop behaviour, by one byte or one sentence.** A project renders to the same samples; a
  WAV written through the path form is the bytes it is today; every error a person can be
  shown reads as it does now. The existing tests are the hold: none is deleted or loosened,
  and one that must change is named in the report with why. They do not hold the sentences,
  so tests are added that do, written against the tree *before* the change and passing
  after it: a missing patch, a missing kit, a patch and a kit that are not UTF-8, a missing
  WAV through `evil_synth::read_wav`, `DrumPad::read` and `SampleOscillator::read`, and
  through `evil_imports::read_wav`, `analyze_file` and `create_draft`; and a render written
  into a directory that is not there.
- **Public names a caller outside the workspace may use.** `compat/` (not on bob-ross; issue
  `#22`) calls the path forms. None is renamed or removed on the desktop; where a signature
  widens from `&Path` to the trait, a `&Path`, a `&PathBuf` and `Path::new(".")` all still
  pass. The executor proves it with a test in `evil-render` that calls each widened function
  with each of the three.
- **The DSP.** `evil-synth`'s synthesis, `evil-beats`' voices and `evil-render`'s mix are not
  touched; this batch moves where bytes come from, not what is done with them.
- **The browser's page.** No surface is shown or hidden, no command gains or loses a refusal.
  **One sentence changes, and it is the only one:** a track whose sound is named by a path,
  played in the browser, is refused with the memory set's sentence in place of the file
  system's error.
  The application's bundle stays inside its 7 MiB budget (6.10 MiB now); the report gives the
  new size and, if it grew by more than 50 KiB, why.

### Gate

1. `cargo fmt --all -- --check`; `cargo test --workspace`; `cargo clippy --workspace
   --all-targets -- -D warnings`; `tools/audit-public-packages.sh --allow-dirty`.
2. New native tests, one per claim above: bytes in equals path in for WAV (mono, stereo, float,
   each integer width the path tests cover), AIFF and AIFC; `to_wav_bytes` equals the file
   `write_wav` writes, mono and stereo; `decode_audio` chooses as `read_audio` does for each
   extension and for none; a project rendered through a directory and through a
   `MemorySources` holding the same two files (a patch and a kit) gives equal samples; a
   reference the memory set does not hold gives the one sentence, from a render and from the
   MIDI export; the same with a `../` and an absolute reference as the keys; `required_sources`; the
   limit is kept by both implementations (a source one byte over is refused, and the bounded
   read, handed a counting reader, asks for no more than the limit plus one); a three-hour
   WAV's header is refused by the path form having read no more than the header (the same
   counting reader); the same refusal through `DrumPad::read` and `SampleOscillator::read`; a cancelled
   `to_wav_bytes` gives the error; a patch file larger than a kit may be still loads; an
   over-long bank that is not text says it is not text, from `DrumKit::read`, from a
   directory and from a memory set alike; a patch and a kit under one reference both
   resolve; an insert after a share is not in that share and is in the next; a missing reference as a render,
   the MIDI export and `Sound::load` each say it; `required_sources` with a capitalised
   suffix, a capitalised built-in, a repeat, a kit whose name ends `.json` and a kit with
   no extension; `draft_from_bytes` gives
   the project `create_draft` saves, compared after a load; the sentences listed under "What
   must not change"; the three ways of passing a directory.
3. **The `wasm32` side, which is the point of the batch.** `scripts/check_wasm.sh` with item
   6's packages, clean. And a test that runs *in* wasm, not only compiles for it:
   `wasm-bindgen-test` under Node — no browser, no page — in a crate of its own,
   `wasm-tests/`, **not a member of the workspace** (its manifest has its own `[workspace]`
   table, and the root's `exclude` names it), so `cargo test --workspace`, the workspace's
   clippy and fmt, and the package audit's exact membership list never see it; its
   tests are `cfg(target_arch = "wasm32")`, and `scripts/test_wasm.sh` is the only thing
   that builds it — `--locked` — and also runs `cargo fmt --check` and clippy on it for this
   target. Its
   dependencies are the shared crates, `sha2` and `wasm-bindgen-test` and nothing that needs
   an operating system (the shared crates' own test modules pull in `tempfile`, which does
   not build for this target). `wasm-bindgen-test` is pinned to the release that goes with
   the `wasm-bindgen` already locked (`=0.2.129`). Being outside the workspace it has a lock
   of its own, tracked; **the script fails unless every package the two locks share is at one version in
   both**, so the one runner serves both and the bytes under test are made by the code the
   application ships. The runner is `wasm-bindgen-test-runner` from
   `target/tools`, provisioned by the same function `build_wasm.sh` uses to install the
   lock's version when it is absent or another — moved into `scripts/lib` so there is one
   (`cargo install wasm-bindgen-cli` puts the runner beside the CLI: it is in
   `target/tools/bin` now) — and the workflow sets up Node. It holds, with fixtures brought
   in by `include_bytes!`: a project opened from bytes, rendered against a `MemorySources`
   holding a patch file and a kit file, encoded by `to_wav_bytes`, gives bytes whose SHA-256
   is a constant the test asserts — **this target's own constant**, recorded with the
   `rustc` version that made it. GitHub's stable runs ahead of this machine's and the
   target's mathematics is the standard library's own, so under another `rustc` the test
   prints both hashes and both versions in a line the script repeats at its end, and does
   not fail on the hash; under the recorded one a different hash fails. Everything else in
   the crate is asserted under any version; a native test asserts the
   desktop's constant for the same project, and whether the two constants are one is the
   first-run question below, answered in the report and written into the plan; a missing
   reference gives the sentence; a WAV decoded, drafted by `draft_from_bytes` and serialised
   gives the JSON `draft_from_bytes` gives on the desktop, from a fixture whose onsets sit
   well inside their grid steps (the analysis is floating point too, and is part of the
   first-run question below); MIDI in, export out, equal to the
   desktop's bytes. A script, `scripts/test_wasm.sh`, runs it; the `wasm-check`
   workflow gains it as a step. Its negative control: with the fixture's patch left out of
   the set, the render test fails — shown once in the report, not kept as a failing test.
   **And the hold on the batch's own claim**, since a path form left in by a missed `cfg`
   compiles clean and no test calls it: a probe, a small binary in `wasm-tests/` under no `cfg`, built only by the script, that
   takes each path form this batch makes native-only as a typed function value, the list
   written out in the script. The script builds it for the desktop, where it must compile —
   so every name in the list is real — and for `wasm32`, where it must not, and where the compiler's output must name
   each listed function as not found. A form on the list that still exists on `wasm32`
   fails the script by name.
4. `scripts/build_wasm.sh` and `--gate`, inside the budget; `web-smoke.sh`; and
   `web-app-gate.sh` whole in both browsers, with the one playing row moved to the resolver's
   sentence if that row exists (the executor says whether it does).
5. The native gate, by the planner at the desktop: its transcript's expectations unchanged.
6. `compat/`'s tests and clippy, on Iroh, **before the merge** (ruled with this
   section's settling): the batch is committed and pushed as its branch, `w5a`, and merged to
   `jesse` when `cargo test --manifest-path compat/Cargo.toml --workspace` and its clippy
   pass against that branch on Iroh. `compat/` is the one caller outside the workspace, this
   is the batch that changes what it calls, and it is not on bob-ross (`#22`).

### What the first run may find

- Whether `hound` reads and writes through a `Cursor` for every format the path forms accept,
  cancellation included (the writer finalises a header on drop; over a `Vec` that must still
  give a complete file when cancellation ends it early — or the cancelled bytes are simply
  not returned).
- Whether the same render, and the same recovery draft, are equal on `wasm32` and x86-64. `evil-synth` uses `f32` and
  `f64` transcendental functions; Rust's `std` on `wasm32-unknown-unknown` takes them from its
  own `libm` port, the desktop from the platform's. Each target asserts its own constant
  either way. If the two differ, the report says by how much (peak sample difference, and
  the first sample that differs), and the planner writes it into the plan: W4's gate then
  compares within the stated bound, not by hash.
- Whether `wasm-bindgen-test-runner` at the pinned version runs under Node 24 with no browser,
  and with which Node flags, which then live in the script.
  If it cannot, the fallback is a `cdylib` test entry driven by the Node script the web gate
  already has — said in the report before it is built, since it changes the batch's shape.

### Leaves out

The worker and anything off the page's thread (W4). Pickers, saves, downloads, the discard
prompt, the linked-MIDI bundle, the zip of stems, D13's revisions (W5b). What the browser's
sound library remembers between visits (`instruments.rs`'s `eframe::Storage`; W5b decides).
Showing any command the browser refuses today. `compat/` itself. Event timestamps (`#26`).

### Landed

W5a landed on `jesse` at `f8c8aab` on 2026-11-30 (the batch is `5c238f6`; `5f8e7f4` before it
brings both gates' probes up to the sound library's sixty synth sounds and gives the web-app
gate's matrix group a deadline of its own, 420 s, since Firefox takes 301 s over it). Every gate
ran on that tree, the native gate's 455 expectations included, and `compat/`'s tests and clippy
passed on Iroh against the branch before the merge. The code review is
`review/web-w5a/rebuttal-2.md`. There was no sitting: nothing a person can be shown changed.

What the first run found, which later batches stand on:

- **`hound` through a cursor: yes**, for every format the path forms accept, both ways. A
  cancelled `to_wav_bytes` returns the cancellation and no bytes.
- **The render is not equal on the two targets; the draft and the MIDI export are.** The
  fixture's render differs between `wasm32` and x86-64 by one `f32` unit in the last place (peak
  difference 5.96e-8, about half the samples), which reaches the 16-bit WAV as eight samples
  that differ by one least significant bit. **W4's gate therefore compares a render within one
  least significant bit per 16-bit sample, never by hash**; the rule is
  `wasm-tests/src/recorded_render.rs`, which both targets already run against the committed
  `wasm-tests/fixtures/expected/song-render.wav`. Every analysis value of the recovery draft,
  its JSON and the MIDI export are equal byte for byte.
- **The test runner runs under Node 24 with no flags and no browser.** The release of
  `wasm-bindgen-test` that goes with `wasm-bindgen` 0.2.129 is `0.3.79`; this section's
  `=0.2.129` for it was wrong.

Where the built batch differs from this section's words: a read gives its bytes and, from a
directory, the path it joined (`SourceBytes`), since a patch that is not text is reported by
that path on the desktop; and item 5's "three kinds" of application site are two.

Carried to W5b's section, which must answer them:

- **When the application's set in memory is cleared.** Nothing fills it yet. Whether adopting a
  document empties it, or the picker replaces the set and the document together, depends on
  whether the files are given before or after the document is adopted.
- **Open and Save are shown in the browser and do nothing but say so** ("Nothing opened.",
  "Not saved."): the dialogs there choose nothing. That is the tree as W-A2 left it; W5b's
  pickers are what they become.
- A file sound's reference in the browser's sound library is the project's own string
  (`patches/x.json`), no longer `./patches/x.json`.

## W4 — the render leaves the page's thread (`#6`) — DONE 2026-12-01

The batch after W5a. Written against `jesse` at `74cd81f`, from a spike that measured what it
stands on: `coordination/web/w4-spike-result.md`, cited below by its numbered findings. The
Decisions hold, with one corrected (below). Reviewed in plan mode over three rounds by deepseek and gemini: fifty-seven findings,
fifty taken in, four in part or another way, one refuted, two rebutted
(`review/web-w4/rebuttal-1.md`). One batch, one executor. On the desktop nothing
changes, by a byte or a sentence. In the browser Play no longer freezes the page, Stop stops a
render, and more can be played; so this batch has a sitting.

### What this section decides

Today the browser renders in the frame that handles Play (`WorkerPlace::InPlace` in
`crates/midi-evil/src/render_job.rs`): the page, its keys and its accessibility bridge answer
nothing for 0.5 s in Chromium and 3 to 4 s in Firefox on the gate's largest fixture, Stop can
interrupt nothing, and Play is refused over five track-minutes
(`platform.rs`, `BROWSER_TRACK_MINUTES`) so that the freeze stays under about five seconds.

After this batch, in the browser:

- **A render runs in a dedicated worker**, never on the page's thread. The page sends the
  project and the files it names as bytes and gets the sound back as transferred buffers.
- **The worker is a second, small wasm artifact** built from the render crates alone, not
  the application's module (finding 1): a third of a megabyte gzipped, a quarter of the
  memory, and half the start. **This corrects D10's "the same wasm module"** to "a module
  built from the same render crates"; the reasons D10 gives — no atomics, no COOP/COEP, the
  DSP crates untouched — stand. The correction is Jesse's to make by settling this section.
- **A worker lives for one render.** It is made when a render is asked for and terminated
  when its answer arrives, when it is cancelled, when it fails and when it never starts.
  Terminating is the only cancel there is (finding 5) and the only way a worker gives its
  memory back (finding 6), so making every ending the same ending is the simple design: no
  worker is ever reused after a trap, no worker idles holding its largest render, and a
  cancel is not a special path. It costs 10 to 60 ms a Play (findings 1, 5) and about 13% on
  Chromium's render (finding 4).
- **The sound never enters the application's own wasm memory.** The transferred buffers stay
  the browser's, are copied into the audio context's buffer in slices, one a frame, by the
  browser's own call on its own array, and are let go; so the page's longest frame stays an
  ordinary one at any length (findings 2, 3) and the application's memory, which can never
  shrink, does not grow by a render.
- **Between the answer and the sound is a state of its own**, with its own name in the
  application, its own answers to Space, Play and Stop, and its own failure.
- **How much the browser will render is a statement about memory, not track-minutes**
  (finding 7), and a render over it is refused aloud before anything is made, as today.
- **The library goes on naming no browser API.** The worker is a seam the application is
  handed where it is made, as it is handed its sound, its MIDI and its dialogs.

### The numbers this section states

- **Frame time.** From the Play to the first sound, and through a Stop that cancels —
  during the render or during the hand-over — no frame of the page is longer than
  **50 ms**, measured by each frame's callback clock, not its timestamp (finding 10), in
  Chromium and in Firefox, for every fixture including one long single track at the
  maximum. The bound is promised for **a request of at most 8 MiB besides its sound** —
  the project's text and the files sent, together; every gate fixture is far under it.
  A larger request still plays; the frame that sends it is measured and printed by rows
  of its own, and how a large file is held so that sending it costs nothing is W5b's to
  decide, since W5b is where files arrive. (Measured: 17–29 ms; the bound leaves a frame
  and a half for a loaded machine. The browser gate runs alone on the machine, never
  beside the native gate.)
- **The maximum.** The browser renders a preview whose **estimated worker memory is at most
  1024 MiB**. The estimate, in MiB, for a render up to tick *e* — the renderer works from
  the song's start to *e* whatever range it hands back, and pads its output with silence
  to *e* when *e* is past the last sound, so the range's start does not enter and its end
  does. All three lengths are in `platform.rs`'s track-minutes, **which are already
  scaled by the project's sample rate over 48,000 and are scaled nowhere else**: *S*, what
  `track_minutes` counts today (for each unmuted track that sounds before *e*, from the
  song's start to where its sound ends, summed); *L*, the longest of those; *E*, the same
  measure of *e* itself when an end is given, else *L*. And *B*, the request's bytes
  besides its sound, in MiB: **`59.5 × L + 15.5 × S + 22 × (E − L, if positive) + 3 × B`**.
  One track costs 75 MiB a minute (finding 7's upper figure), each further track 15.5 for
  each of *its own* minutes, silence 22 (two channels of `f32`), and a request three
  times its size (its text, its copy and what it parses to — a first figure the first run
  measures). Against finding 7: 1×30 estimates 2250 for a measured 1922, 2×15 1357 for
  1195, 4×15 1822 for 1662, 2×30 2715 for 2388, 1×60 4500 for 3842. That admits about
  thirteen minutes of one track or five and a half of eight equal tracks, where today's
  rule admits five of one and under one of eight; the whole browser then peaks near 2 GB
  (finding 7), which is why the bound is a quarter of what the worker could hold. Over
  it, Play says today's sentence, `TOO_MUCH_TO_PLAY`, unchanged. The estimate is
  `platform.rs`'s, built on `track_minutes`, replacing `BROWSER_TRACK_MINUTES`; the
  desktop still renders anything.
- **On the page, for the largest render admitted**: the transferred buffers (about 300 MiB)
  and the audio context's buffer (the same again) while the hand-over runs, the first let
  go when it ends; the worker is terminated before the hand-over starts. A meter's blocks
  are not decoded in the browser (Builds, item 4). The application's own wasm memory
  after a render is where it was before, within the request it built.
- **The start deadline.** A worker that has not said it is ready within **30 s** of being
  made, or has not said it has started within 30 s of being sent its request, is
  terminated and the render reported as failed (finding 8's silent cases all fall before
  *started*). **Once it has started there is no deadline**: a slow machine is not a
  broken one, the status says a render is running, and Stop is a person's answer to a
  wait.
- **Sizes.** The worker's wasm is held to **1.5 MiB** raw by `scripts/build_wasm.sh`, as
  the application's is held to 7; the spike's, with the recovery draft in it, was 0.99.

### Builds

1. **The wire, in a new crate `crates/evil-render-worker`.** A library every target
   compiles (`rlib`, which `evil-web` links for the wire) and on `wasm32` also the
   worker's entry (`cdylib`, which `wasm-bindgen` binds). It depends on `evil-render`,
   `evil-project`, `evil-synth`, `evil-beats`, `evil-imports` (the draft), `serde_json`
   and `wasm-bindgen` — no `eframe`, no `midi-evil`. It owns both directions of what the
   wasm on each side says:
   - **A request**: what to do (a ranged render: the project as JSON text, start tick, end
     tick or none; or a recovery draft: a file name, the recording's bytes, the tempo or
     none, the grid); and for a render the files sent, each as its kind, its reference
     and its bytes.
   - **An answer**: for a render, left and right as `f32`, the sample rate, and every other
     field of `RenderOutput` — `mix_analysis`, each channel's meter with its blocks, the
     five counts; for a draft, the `RecoveryDraft` as JSON; or a failure the render itself
     returned: the stage (resolution or render, as `RenderStage` has them), the error's
     sentence exactly as `Display` gives it, and whether it was a cancellation.
   - Everything that is not a large buffer is one small versioned form with an encoder and
     a decoder side by side and a round-trip test on the desktop; the large buffers (PCM,
     meter blocks, file bytes, the recording) travel beside it as their own buffers so
     they can be transferred. **A decoder allocates nothing on the word of a length it has
     not checked against the buffers it was actually handed.** `RenderOutput`,
     `MixAnalysis` and `ChannelMeter` gain no serde derive in the shared crates: the wire
     is this crate's, and it destructures `RenderOutput` exhaustively, so a field added
     later fails to compile here rather than being dropped in silence.
   - **The entry** (`wasm32` only): a function that takes a request and gives an answer,
     resolving and rendering exactly as `RenderJob`'s closure does today
     (`RenderSnapshot` over a `MemorySources` built from the request, `resolve`, then
     `render_snapshot_range`). Its panic hook **hands the panic's message to the script
     as it happens**, through a function the script gave it, before the trap. It holds no
     state between calls.
   - **A `gate` feature** adds the requests only the gate uses (panic, allocate until
     refused, never start) and has every answer say how large the worker's memory is.
     The visitor's bundle is built without it, as the application's is. Every kind of
     request and answer has a number of its own written beside it, the gate's from a
     range the others never use, so the two builds never read one number two ways.
2. **The worker's script, its messages and its bundle.** A hand-written `worker.js` beside
   `crates/evil-web/index.html`, small enough to read. **What the script itself says is
   plain messages of its own, never the wire**: the wire needs a working module, and the
   script speaks exactly when there is none.
   - It sets `onmessage` in its first statement, and only then loads its glue by a
     **dynamic** `import()` (a static import is fetched before the first statement runs,
     and one that fails leaves no script at all), then the wasm. A failure of either is a
     *could not load* message with the failure's sentence.
   - When the module is ready it posts **ready**, with the build's identity, which
     `scripts/build_wasm.sh` writes into the script and compiles into the wasm; the
     script says *another release* instead if the two differ. The page posts its request
     only after *ready* (finding 9: nothing is posted to a worker that may not hear it).
   - On the request it posts **started**, then calls the entry **synchronously** inside a
     `try`. A return is posted as the wire's answer with its buffers transferred (finding
     2). A trap is caught and posted as *stopped unexpectedly*, with the panic's message
     if the hook handed one over. **After a trap the script never calls into the module
     again** — its stack and its allocator are where the trap left them.
   - **Every URL the worker is loaded by carries the build's identity** as a query: the
     page makes the worker from `worker.js?<identity>`, and the script loads its glue and
     its wasm the same way, so a cache holding another release's files is never asked
     for these. That, the identity in *ready*, and the script's own comparison are this
     batch's guard against two releases meeting; names hashed by content are W6's.
   - `scripts/build_wasm.sh` builds the worker crate with `wasm-bindgen --target web` —
     without `gate` for the visitor's bundle, with it for the gate's — puts its wasm, its
     glue and the stamped `worker.js` in each bundle beside the application's, under the
     same lock and staging swap, and prints and holds its size. `web-app-gate.sh`
     requires the three new files, that the gate's worker carries the gate's marker and
     the visitor's does not, and that `worker.js` is the tracked script but for its
     stamp. `scripts/check_wasm.sh` checks and lints the new crate on `wasm32` in both
     feature sets.
3. **The seam and the job, in `midi-evil`.**
   - A trait the application is handed at construction beside `PreviewOutput`,
     `MidiPorts` and `Dialogs` — called `RenderElsewhere` here; the executor names it —
     with one act: begin this request, and get back a handle to ask each frame "has it
     answered?" (nothing yet / an answer / a failure), to cancel, and to let a held sound
     go.
   - **One owned request is gathered at Play, and everything reads it.** Where the
     platform renders elsewhere, Play gathers, once: the project's text, and — of the
     files `required_sources` names — those an unmuted track's instrument uses, each read
     once through the `InstrumentSources` trait's own `read` with the loaders' own
     limits. A file that is not held is left out and nothing is said of it; any other
     failure to read one is the render's failure, at the resolution stage, with that
     error's sentence. **The estimate is made from that gathering** (*B* is its size), so
     `renders_too_much` is given it and counts exactly what would be sent; a refusal lets
     it go and nothing has been made. **`AcceptedRender` carries it** beside the
     snapshot, so a queued render sends the project as it was when Play was pressed, as
     the desktop's snapshot does, and nothing is read twice. The desktop gathers
     nothing. `evil-render` does not change.
   - **A file the project names that is not held fails where and as it does today**: in
     the worker's `resolve`, only if a track that sounds in the range needs it, at the
     resolution stage, with today's sentence. A project naming a missing file that nothing
     plays goes on playing, as W5a's section promised. A file over its loader's limit is
     sent cut at the limit and one byte, as the trait cuts it, and the worker's loader
     refuses it in the loader's own words.
   - `RenderJob` gains a third place beside `Thread` and `InPlace`: work that is
     elsewhere. **Such a job has no thread and no channel: it holds the seam's handle.**
     `try_finish` asks the handle; the "render worker disconnected" answer is the
     thread's alone. **`cancel` cancels the handle, and a cancelled handle answers, at
     the next asking, the failure that says it was cancelled** — as a cancelled thread's
     render does — so the application's own path clears the job, says what it says, and
     starts a queued render. `detach_if_stalled` and `shutdown` have nothing to wait for.
     `WorkerPlace::OF_THIS_BUILD` cannot stay a constant that names the place, since it
     now carries the seam; `start_range` is told where by the application, which holds
     the seam. `RenderJob`'s face to the application is otherwise as it is: the owner's
     generations, `is_resolving`, `RenderError` with its stage and its `cancelled`.
     **`RenderSuccess` changes in one way**, next.
   - **A sound the front end holds is a plain token.** An answer's PCM does not become a
     `StereoSound`. `RenderSuccess`'s output carries either samples, as today, or a held
     sound: its frame count, its sample rate and a number the front end gave it — plain
     data, so everything the desktop sends between threads is still `Send` — and
     `PreviewOutput::play` takes either. The front end keeps the arrays under the number;
     at most one is ever held. **It is let go on every path that does not play it**: the
     application tells the seam so when a result is discarded (a render nobody is waiting
     for, a refusal by Resample, a `play` that fails), and the front end lets go of any
     it still holds when the next render begins, when one is cancelled and when the page
     leaves. The desktop's `PreviewOutput` is given samples as it always was, and says so
     if ever handed a token. In the application only the Preview arm of `poll_render`
     plays a result.
   - **The transport's phase is the application's to say**: a read-only question —
     stopped, rendering, handing over, playing, recording — that every build answers and
     the gate's bundle publishes (item 9). It names no browser API.
   - **A gate-only way to give the application its files**: with the `gate` feature the
     application built from a fixture can be handed a `MemorySources`, since nothing
     else fills one before W5b. The visitor's build has no such way, and the gate
     asserts its absence as it asserts the fixtures'.
   - `WorkerPlace::InPlace` stays for tests and for the gate's in-place route. **No
     shipped browser build renders in place after this batch**: if the seam cannot make a
     worker, the render fails with a sentence. (An in-place fallback would bring back,
     unannounced, the freeze D10 rules out.)
4. **`evil-web` implements the seam.** `web-sys`'s `Worker`, `WorkerOptions`,
   `WorkerType`, `MessageEvent` and `ErrorEvent` join its features. For each request: a
   module worker; listeners for `message`, `error` and `messageerror`; the two start
   deadlines; the request posted on *ready* with its bytes **copied** (the application
   keeps its set). A request the browser will not post is the render's failure at once, not
   at a deadline. An `error` event with no message — which is what a script that never
   loaded gives (finding 8) — is *could not load*, said in the application's own words;
   a wasm that was fetched and would not instantiate is said as another release's,
   reload, since that is what makes one that will not fit its glue.
   Any message out of its order (an answer before *started*, a second *ready*) is *what
   it sent could not be read*. An answer's small part is decoded by the worker crate's
   decoder; **its PCM stays in the transferred arrays as the held sound, and a meter's
   blocks stay undecoded and are let go with it** — no surface the browser shows reads
   them, the peaks and counts are decoded as on the desktop, and the batch that first
   shows the Mixer in the browser decides how its blocks arrive. **Every ending
   terminates the worker**: an answer, a failure, an `error` or `messageerror` event, a
   deadline, a cancel, and the page leaving. **Listeners outlive nothing they could call
   into**: each is removed from the worker before the worker is terminated and before
   its closure is dropped, and an event that was already queued finds a flag that says
   the job is over and does nothing. **No callback drops itself**: a listener, a
   deadline's timer or an animation frame that ends the job removes, cancels and
   terminates from inside, and leaves its own closure to be dropped by the handle's next
   asking or by the handle's own drop, after it has returned.
5. **The hand-over: the sound goes to the context in slices, as a state of its own.**
   `PagePreview` (`crates/evil-web/src/audio.rs`) fills its `AudioBuffer` from the held
   arrays 1,048,576 frames at a time (finding 3), **by the browser's `copyToChannel` on
   a view of the held array** — not through a Rust slice, which would pass every slice
   through the application's memory — **on animation frames of its own**: the
   application repaints only every 100 ms when nothing moves, which would make a
   thirteen-minute sound four seconds late instead of 0.6. It starts the source when the
   last slice is in. A sound of under one slice (21.8 s at 48 kHz) starts in the frame
   it arrives, as now.
   - `PlayingPreview` gains one question with three answers: **starting, started, or
     failed with a sentence**. While it is starting, **the transport reads as it does
     while a render runs**, not "playing"; position and the meters read nothing;
     `is_finished` is false; and the application asks for a repaint each frame so the
     change is said when it happens. The watch for a device that is not running
     (`stop_a_preview_nobody_hears`, `PREVIEW_DEVICE_PATIENCE_SECONDS`) does not look
     until the sound has started, however long the hand-over takes.
   - **Space and Stop while it is starting stop it**, as they stop a render: the
     animation frame is cancelled and the arrays and the buffer are let go **in the stop
     itself**, not at the next frame (a hidden tab has no next frame), and no source is
     ever started. **Play while it is starting** does what Play does while a sound is
     playing: stops this one and begins a new render. The draft's "the queued render"
     applies, as on the desktop, only while a render job exists.
   - **A hand-over that fails** — a slice the browser will not copy, a source that will
     not start, a context that closed — answers *failed* with a sentence; every call the
     animation frame makes is one that can return its error, and none is unwrapped. The
     application polls it as it polls the device, says the sentence, and clears the
     preview.
   - A sound of no frames ends as it does today, with no buffer asked for. A project
     whose sample rate the context will not make a buffer at is a hand-over that fails,
     with its sentence; the estimate does not judge rates.
   - In a tab the browser has hidden, animation frames wait and so does the hand-over;
     the sound starts when the tab is shown again. That is said here, not hidden.
   - A sound handed over as samples (a test, the gate's in-place route) is filled the
     same way from the application's memory.
6. **A take begins with the sound.** `toggle_recording` today makes the recorder and
   begins the take's clock on the lines after `preview_project()`, which in the browser
   has already rendered: the take and the song start a frame apart, as W3's section
   promised. With the render elsewhere those lines would run seconds before the sound,
   and `transport_state` reads recording as soon as a recorder exists. So, where a take
   plays the song and the render is elsewhere, **the take is made but not begun**:
   - Until it begins, no clock runs, `recording_tick` does not advance, **no note is
     taken**, and the transport and the playing time read as while rendering, not
     recording.
   - **It begins when the preview answers *started***, its clock set from the preview's
     own position at the frame that sees it, so the take and the song agree to the
     sample the position reports, not to the frame; and recording is announced then.
   - **It begins at once, without the song, on any other ending**: a render that fails,
     a worker that fails, a hand-over that fails. The person is told what W3 already
     says when a take's preview cannot play — the failure and that the take goes on —
     and is never left with a take that silently takes nothing.
   - A Stop before it begins ends it with nothing taken and says so.
   - A take that plays nothing (over the maximum) begins at once, as today.
   The desktop's Record is not touched; whether its thread's render opens the same gap
   is reported, not fixed here.
7. **What a person is told.** Sentences live in `speech.rs` (D5); the executor proposes
   the words and the planner settles them before the sitting. In the browser:
   - While a render is elsewhere, and while its sound is being handed over, the status
     says a render is running, as the desktop's "Rendering in the background…" does, and
     the page goes on answering: focus moves, the roll reads, keys work.
   - **A cancelled render or hand-over says it was stopped** and leaves Play usable at
     once.
   - **Each failure ends in one announced sentence** that begins as today's render
     failures do ("Could not render audio: …") and says in a person's words which it
     was, never `RuntimeError: unreachable`: the worker could not be made or did not
     load; it did not start in time; it belongs to another release of the page, reload;
     it stopped unexpectedly, with a panic's own message where the hook handed one over;
     it stopped unexpectedly with none, which is said as "ran out of memory or stopped
     unexpectedly" (an exhausted memory reaches no hook, so the two cannot honestly be
     told apart — finding 8); what it sent could not be read; the sound could not be
     handed to the browser's audio. After each, Play works again.
   - Over the maximum: `TOO_MUCH_TO_PLAY`, unchanged.
8. **The recovery draft in the worker.** The request and answer for a draft (item 1) and
   the worker's handling of it are built and tested here, through the seam on the
   browser's side, because the batch's settled outline asks for it and the worker's
   budget already holds it. Nothing in the application calls it yet: the recovery window
   is left out of the browser and its picker is W5b's.
9. **The gate's clock and its eyes.** `web-app-audio-tap.mjs` records each frame's
   callback time beside its timestamp, and `longestFrameBetween` answers with the larger
   gap (finding 10). The gate's bundle alone shows, as attributes beside its other
   markers: the transport's phase (item 3's question); the size of the application's own
   wasm memory; the count of live workers and of held sounds; and the last answer's
   worker memory (item 1's `gate` feature). It takes gate-only settings that make the
   hand-over one slice every so many frames and shorten the deadlines. So a row that
   must act *during the hand-over* waits to see it rather than sleeping, and every
   memory a row prints or bounds has a named source; none is read from the browser's
   own memory figures, which need an isolation the page does not have. **Every row that
   reads a frame's length moves to the callback clock**: `in-time`,
   `space-twice-across-the-render`, `too-much` and `frame-that-handles-play`. The rows
   that asserted the page *was* held change meaning, named here so the change is not a
   loosening by stealth: `space-twice-across-the-render` asserted a hold of at least
   300 ms between the two Spaces and now asserts none over the bound and that the second
   Space **cancels** the render; `frame-that-handles-play` asserted at most 5000 ms and
   now asserts the bound; `in-time`'s deliberate 200 ms blocks are the row's own and
   stay.

### What must not change, and the tests that do

- The desktop: no sentence, no byte of a render, and everything it sends between threads
  still `Send` (a test sends a success and a failure through the job's channel).
- In the browser, the PCM a person hears: **a render in the worker is equal, sample for
  sample, to the same render in place in the same browser** (findings 1, 2), held by a
  row.
- `midi-evil` and the shared crates name no browser API; the worker crate's library half
  compiles and is tested on the desktop.
- The missing-source sentence, its stage, and that a missing file nothing plays stops
  nothing; `TOO_MUCH_TO_PLAY`.
- A take and the song it plays over start together in the browser, as today.
- The application's bundle stays under 7 MiB; the page's `index.html` is unchanged (the
  worker is made from Rust).
- **`bach.evil` and every fixture not named in (d) below are not touched**, the matrix's,
  the native gate's and the recorded render's among them.
- **Existing tests that change, and only these kinds**: (a) tests of the limit —
  `platform.rs`'s `track_minutes` tests keep every case they have (muted tracks, ranges,
  parts, the sample rate) and gain the estimate's; the tests that build a project "over
  the limit" (`front_end_browser_tests`' refused preview, `midi_input_tests`' three
  over-the-limit takes, and any other the executor finds) are re-cut to a project over
  the new estimate, which costs nothing to run since a refused render renders nothing —
  **no native test renders at the new maximum; its edge is tested on the estimate
  alone**; (b) call sites of `PreviewOutput::play`, `PlayingPreview`, `RenderSuccess`
  and `RenderJob::start_range` whose signatures change, with no assertion changed; (c)
  browser tests of Record's start, which now begins with the sound; (d) the fixtures
  `bach-at-the-limit`, `chords-at-the-limit` and `chords-over-the-limit` (and any other
  `*-over-the-limit`), re-cut to the new maximum, and the rows that open them or read a
  frame's length — the playing rows `in-time`, `space-twice-across-the-render`,
  `too-much` and `frame-that-handles-play`, and the midi row `record-over-the-limit` —
  each changed only as far as its re-cut fixture or the clock requires. The report lists every one
  with its kind. Anything else that must change is a finding to report before changing
  it.

### Gate

In order, each on the final tree:

1. `cargo fmt --all -- --check`; `cargo test --workspace`; `cargo clippy --workspace
   --all-targets -- -D warnings`; `tools/audit-public-packages.sh --allow-dirty` (the new
   crate is `publish = false` or passes the audit — the executor says which and why).
   New desktop tests: the wire's round trip for a render answer (every field, with
   meters), a draft answer and a returned failure; a decoder given lengths that lie
   refuses without allocating them; the estimate against finding 7's five measured rows
   (each at or over its figure), **at 8, 44.1, 96 and 192 kHz the same wall-clock song
   estimated in proportion to its rate and no more**, a long pad with ten short parts
   admitted, a range whose end is far past the last sound charged for its silence, and
   the request's bytes counted; a file only a muted track uses neither sent nor counted;
   a job whose work is elsewhere, driven through a fake seam: an answer, each failure
   with its stage, each of the script's own messages, a message out of order, a cancel,
   a late answer after a cancel, a queued render that renders the project as it was
   accepted after the project is edited, and a project naming a missing file nothing
   plays; **a queued render that starts after the render before it is cancelled**; a
   request that fails to read a held file; a held sound through Preview, refused by
   Resample, and let go on each path that does not play it; a preview that is starting,
   through a fake `PreviewOutput`: the transport's phase, Space, Stop and Play during
   it, a failure during it, a sound of no frames, the device watch not looking; and
   **a take that is made and not begun**: no note taken and the phase rendering before
   *started*, its clock from the preview's position at *started*, begun at once with
   W3's sentence when the render fails and when the hand-over fails, and ended with
   nothing by a Stop before.
2. `scripts/check_wasm.sh`; `scripts/test_wasm.sh`, which gains: the worker crate's entry
   called under Node with a request built by the encoder — a render whose answer decodes
   to the fixture's render (within `recorded_render.rs`'s bound of the committed WAV), a
   missing source's sentence and stage, a draft equal to `expected/pulse-draft.json`, and
   (with `gate`) a panic whose message reaches the function the hook was given.
3. `scripts/build_wasm.sh` and `--gate`: both budgets printed and held; the visitor's
   worker holds none of the gate's requests.
4. `coordination/web/probes/web-smoke.sh`.
5. `coordination/web/probes/web-app-gate.sh`, both browsers, run alone on the machine,
   with these rows new or changed, every one on the callback clock:
   - **a long single track at the maximum** (a new fixture of one track just under the
     estimate's bound): from Play to first sound no frame over 50 ms; the transport never
     reads playing before sound is heard; the wall time and the worker's memory are
     printed;
   - `bach`, `bach-at-the-limit` and `chords-at-the-limit` held to the same bound;
     `too-much` on a fixture just over the estimate, refused in a frame; a long pad with
     ten short parts that a charge of the longest for every track would refuse,
     **heard**; and a fixture the old rule admitted and the estimate refuses, or the
     reverse, so the rule that runs is shown to be the new one;
   - **equal to in place**: a gate-only route renders one fixture in the worker and in
     place and the page reports the two equal, sample for sample;
   - **cancel during the render**: Stop during the long render — the transport reads
     stopped and the cancel is announced within the bound, no sound follows, and a Play
     straight after is heard;
   - **cancel during the hand-over**: with the hand-over slowed, the row waits to see
     it, presses Stop — the state is gone, silence follows for as long as the row
     listens, and a Play straight after is heard; the same with Space; and Play pressed
     during it is heard once, from its start;
   - **Stop in the frame the answer arrives**, as near as the row can make it, twenty
     times: the page never throws, and every one ends stopped and silent;
   - **a take over a long render**: Record on the long fixture, a note sent through the
     MIDI stand-in on a known beat of the heard song — it is written at that beat; a
     note sent before the sound is not in the take; and the same Record over a render
     that fails (the gate's panic request) — the failure and that the take goes on are
     announced, and a note sent after is in the take;
   - **a forced abort**: the gate's panic request — the announced sentence with the
     panic's message, the transport stopped, Play then heard;
   - **a missing source**: a fixture whose sounding track names a patch file — today's
     sentence; and a fixture whose *muted* track names one — heard;
   - **a large file** and **a large project**: a gate-only route gives the application a
     32 MiB kit a sounding track names, and a fixture the row generates holds 150,000
     notes in one minute — each heard; the frame that sends it and the worker's memory
     are printed against the estimate, and not held to the bound, since each is over
     8 MiB;
   - **a worker that does not load**: the gate's server made to refuse `worker.js`, then
     its glue, then its wasm — each the announced sentence, **within a second, not at
     the deadline**, Play then heard once it is served again;
   - **a worker from another release**: the gate's server made to serve a script whose
     stamp differs from its wasm's, and one whose both differ from the page's — the
     reload sentence each time;
   - **a worker that never starts**: the gate's never-start request, with the deadlines
     shortened by a gate-only setting — the announced sentence at the deadline;
   - **out of memory**: the gate's allocate-until-refused request — the "ran out of
     memory or stopped unexpectedly" sentence, and the browser's memory back within a
     stated margin of where it was once the worker has ended;
   - **the draft**: a gate-only route sends `pulse.wav`'s bytes through the seam and the
     page reports the draft equal to the expected JSON with no frame over the bound;
     and a ten-minute recording the row generates, its frame printed;
   - **twenty renders, twenty workers, none left**: after twenty Plays and Stops the
     count of live workers is zero, no sound is held, and the application's own wasm
     memory is within a stated margin of where it began.
   Negative controls, each of which must fail for the reason it exists: the render forced
   back in place (the long row's frame bound must fail); the hand-over done in one copy
   (the same row must fail, which shows the row sees the hand-over and not only the
   render); the sound decoded into the application's memory (the twenty-renders row's
   memory margin must fail); a `worker.js` rewritten by the gate's server to swallow its
   trap (the abort row must fail its sentence); a hand-over that ignores Stop (its row
   must hear sound); a take whose clock starts at the press (the take row's note must be
   written late); a hand-over held past the device watch's patience with the watch
   left looking (the hand-over row must be stopped before it sounds).
6. `coordination/web/probes/native-gate.sh`, the planner's, with Jesse at the desktop:
   unchanged rows, all passing.
7. `compat/` tests and clippy on Iroh against the batch's branch **before** the merge, as
   W5a did: `RenderJob`, `PreviewOutput` and `evil-render` are shared ground.
8. **A sitting**, Jesse's, in a browser with Orca: Play on the long fixture — "rendering"
   is heard, focus moves and the roll reads while it renders, then the song; Stop during
   a render is heard as stopped and Play works; Record over a render is heard to begin
   when the song does; one failure heard as a sentence.

### What the first run may find

- **What a request costs the page and the worker**: the frame that posts a 32 MiB kit and
  the one that serialises and posts 150,000 notes, and the worker's memory against
  `3 × B`. The plan records them; the coefficient is corrected to what is measured; and
  W5b's section is owed the answer to "how is a large file held so that each Play does
  not copy it" (a file arrives there as the browser's own object, which can be posted
  without a copy). **If the largest gate fixture's own request takes more than 5 ms of
  the frame that handles Play**, the batch stops and reports before building further,
  since the bound's precondition would then be wrong for ordinary projects.
- Whether `web-sys` binds `copyToChannel` on a `Float32Array`; if it binds only a Rust
  slice, the batch binds the browser's method itself in a few lines, and says so.
- Whether Chromium's 1.8× first render (finding 4) makes the long row's wall time
  surprising. It is printed, not bounded; if a person would call it a wait, the status
  sentence carries it and the sitting judges.
- Whether Firefox's estimate holds: finding 7's track figures are Chromium's alone. The
  long row and a many-track fixture just under the bound, run in Firefox with the
  worker's memory printed, settle it; if Firefox needs more, the coefficients rise and
  the plan records them.
- Whether the desktop's Record opens a gap between the take's clock and the sound while
  its thread renders. Reported with a measurement; an issue if so, not this batch's work.
- Whether a `messageerror` can be made to happen for the gate at all; if not, its
  handling is tested on the desktop through the fake seam and the row is said to be
  absent.

### Leaves out

Pickers, saves, downloads, and anything that fills the application's set of files (W5b).
Showing the recovery window, the WAV renders, the Mixer or any other surface the browser
leaves out, and with the Mixer its meters' blocks. A progress figure for a render (the
worker cannot report mid-render without yielding; a later batch may chunk). A phone,
Safari and any headed browser beyond the sitting. Raising the maximum past a quarter of
the worker's memory. Reusing a worker, and with it keeping files in a worker between
renders. Names hashed by content for the bundle's files, which belong with its sync to
the site (W6). An in-place fallback. The desktop's Record. `compat/` itself. Event
timestamps (`#26`).

### Landed

W4 landed on `jesse` at `f170d3f` on 2026-12-01 (the batch is `9985801`; `ee0271a` after it is
one line of the worker's wire that the continuous integration's newer clippy asked for). Every
gate ran on the batch's tree — the web-app gate in Chromium and Firefox with all twenty-six
negative controls failing as they must, and the native gate on the debug build — and `compat/`'s
tests and clippy passed on Iroh against the branch before the merge. `jesse` had moved under the
batch by two commits of review tooling alone; the merged tree differs from the tested one in
those four scripts and nothing else. The code review is `review/web-w4/rebuttal-2.md`: twelve
findings, seven taken, three refuted, two rebutted. **The sitting passed on 2026-12-01** (`review/web-w4/w4-sitting.md`; Jesse: "sitting passes",
unitemised, so no step is recorded singly and the proposed sentences stand as built).

What the first run found, by the gate's own printed lines (Chromium, then Firefox):

- **The estimate holds in both browsers, and the worker's memory is the same in each.** The
  long single track at the limit: 912.4 MiB against an estimate of 1012.5. The Bach invention
  at the limit 877.6, the four tracks of chords at the limit 979.3, the pad and ten parts
  795.4. Firefox needed no coefficient of its own.
- **The wait is a wait.** From Play to the first sound: `bach` 1.4 s and 4.3 s;
  `bach-at-the-limit` 4.2 s and 12.9 s; `one-track-at-the-limit` 3.3 s and 8.8 s;
  `chords-at-the-limit` 5.2 s and 16.0 s. Firefox renders about three times slower than
  Chromium. The status sentence carries it and the sitting judges.
- **The longest frame, Play to first sound**: 17, 17 and 25 ms in Chromium and 28, 35 and 29 ms
  in Firefox for the three fixtures the row bounds at 50. **The row is narrower than this
  section settled**: `chords-at-the-limit` measured 53 ms and 47 ms and is printed, not
  asserted, because one ordinary repaint of that arranger in headless Chromium is 44 ms at the
  median with nothing rendering (`#29`). The fixture returns to the bound when `#29` closes.
- **A large request costs a frame, as foreseen, and more in Firefox.** The 39.9 MiB kit: the
  frame that sent it 28 ms and 36 ms, the worker's memory 97.8 MiB against three times the
  request, 119.7. The 150,000 notes: the frame that sent them 37 ms and **119 ms**, the
  worker's memory 108.1 MiB. Both are over the 8 MiB the bound is promised for, and both
  play. The request's coefficient stays at three: the kit reads under it.
- **`web-sys` binds `copyToChannel` on a `Float32Array`**, with a start in the channel; no
  binding of the batch's own was needed.
- **The desktop's Record does open a gap**, by the render's time: 58 ms on `long`, 386 ms on
  `bach`, 571 ms on an eight-minute song, in a release build. Filed as `#28`; the desktop is
  unchanged by this batch.
- **No browser row makes a `messageerror` happen.** A message that cannot be read, or arrives
  out of its order, is held natively by the conversation's tests in
  `worker_conversation.rs`; the browser's listener for the event is not exercised by the gate.
- Memory after: the application's wasm memory is 7.8 MiB before the first render and after the
  twentieth, in both browsers; after a worker runs out of memory the browser's resident memory
  is within 9 MiB of where it was.

Where the built batch differs from this section's words: Resample is refused in the browser
before anything is gathered ("Resampling a section is not available in the browser yet."),
since a render's sound never enters the application's memory there; resampling in the browser
is `#30`, and unreachable today with the Synth view left out. A page restored from the
back/forward cache has every render it left ended with an outcome, and says so. The hand-over
wakes the application when it starts, fails or ends, and does not repaint it each frame.

Carried to W5b's section, which must answer them:

- **How a large file is held so that each Play does not copy it.** The kit's frame is 28 to 36
  ms for 40 MiB; a file a picker gives arrives as the browser's own object, which can be
  posted without a copy.
- **A large project's own text is the dearer half in Firefox** (119 ms for 150,000 notes), and
  no picker changes that; whether the request is built off the frame that handles Play, or the
  bound's 8 MiB is restated per browser, is to be decided there or filed.
- W5a's two questions stand as written: when the application's set in memory is cleared, and
  what Open and Save become.

## W5b — the browser's files (`#7`, second half) — settled 2026-12-01

The batch after W4. Written against `jesse` at `c0b2839`, from a spike that measured what it
stands on: `coordination/web/w5b-spike-result.md`, cited below by its numbered findings. The
Decisions hold; D13 is completed by a ruling (below). On the desktop nothing changes, by a byte
or a sentence. In the browser a person can open a project and save it; then MIDI and a WAV;
then stems, sound files and recovery. Three batches, one executor each, each with a sitting.
Reviewed in plan mode by codex, gemini and deepseek over four rounds: a hundred and ten findings,
answered in `review/web-w5b/rebuttal-1.md` to `rebuttal-4.md`.

### What Jesse ruled (2026-12-01)

1. **A Yes clears it.** After a download the application asks whether the file was kept
   (D13). Yes marks that revision of that document saved, exactly as a completed write does.
   Anything else leaves it unsaved. A Yes that is not true is the person's statement, and the
   question is worded and focused so that it is not made by accident (below).
2. **Everything the record lists comes in, in three batches.** W5b-1, documents: New, Open,
   Save, Save As and the two questions. W5b-2: Import MIDI, Export MIDI, Relink MIDI with the
   linked `.mid` saved beside the `.evil`, and Render WAV of the mix and of a section. W5b-3:
   the stems and the arrangement parts as one zip, Load files…, and Recover rhythm from WAV.
   *(Amended 2026-12-03: Relink MIDI and the linked `.mid` saved beside the `.evil` are not
   built in the browser; W5b-2's section says why.)*
3. **A loaded sound file lasts for the visit**, and the interface says it must be loaded
   again next time. No bytes are stored between visits.

This section settles the design all three share and W5b-1 in full. W5b-2 and W5b-3 are given
their constraints here and each gets its own reviewed revision before its handoff, as W-A2b
and W3b did.

### What this section decides

- **The page's own `<input type="file">`, not `rfd`.** rfd's web overlay has no dialog role,
  no name and no focus trap, its write answers `Ok` whatever happened, and in Firefox its pick
  can hang for ever (finding 4). `rfd` stays the desktop's dependency alone. The record's
  "`rfd::AsyncFileDialog` for picking" is corrected with this section.
- **One way to open, in both browsers.** Open clicks an input the page made; the chooser is
  the browser's. Chromium's `showOpenFilePicker` is not used: no driver reaches it (finding
  7), and two ways to open would be two things to gate. The cost is stated: a file opened in
  Chromium carries no place to write back to, so its first Save asks where, once.
- **Two ways to save, by what the browser has.** Where `showSaveFilePicker` exists (Chromium),
  Save As asks it for a place, writes, and the write's `close` resolving is the completion;
  the place is kept for the visit, so the next Save writes there. Where it does not
  (Firefox), every save is a download, and the application asks whether it was kept. Which of
  the two a browser gets is asked of
  the browser once, when the front end is made, and is never guessed from its name. A
  picker that is there and refuses to open for a reason that is not the person's — the page
  is framed, or the browser forbids it — turns that save and the rest of the visit to
  downloads, and says so once.
- **A second seam, `Files`, handed to the application where it is made**, beside its sound,
  its MIDI, its dialogs and its renders. The library names no browser API. The desktop is
  handed `()`, which is never asked: the desktop's file commands go on through `Dialogs` and
  paths, unchanged. `Platform::keeps_files_elsewhere()` is the one question that sends a
  command down the browser's road, as `renders_elsewhere()` does for a render.
- **The seam is shaped around files the page holds, not bytes the application holds.** A
  pick answers with a held file — a number, a name and a size — and the application asks for
  its bytes only when it means to use them, and only for a small document. A save takes a
  body that is bytes today and may be a held file tomorrow. So W5b-2's WAV and W5b-3's zip
  and sound files, none of which may enter the application's memory, add a variant each and
  replace nothing.
- **Everything the seam does answers later, the application never waits, and the seam wakes
  it.** A pick, a read, a write and a download are each begun and then asked once a frame for
  an answer, as a render's handle is. The browser's side holds the frame's context and asks
  for a repaint whenever one of them settles, as `PageWorkers` does for a worker's answer; a
  quiet page would otherwise never ask. A pick that never answers is an ordinary state, not
  an error (finding 2): Firefox may never say a chooser was cancelled, so nothing is said,
  nothing is held, and the next Open replaces it.
- **The application's questions are its own window, not the browser's**, and while one is
  open it is the whole application. "Discard unsaved changes?" and "Was the file kept?" are
  one egui window, as the About window is: named, with two buttons, announced through the
  bridge. While it is open the application's key table holds the question's keys alone —
  Tab and Shift+Tab between the two buttons, Enter and Space on the focused one, Escape for
  No — no command runs, and the pointer reaches nothing behind it: a layer over the whole
  view takes every click that is not on the question (egui's own modal, if 0.35's serves,
  else an area of the application's). **The seam is polled at the start of a frame, before
  any key or click of that frame is handled**, so a question that a settlement opens is
  already the whole application for the input that arrived with it. `window.confirm` is not used: it blocks the page and
  its speech is the browser's.
- **One file operation at a time.** An Open is an operation from the moment its file is
  picked until it is adopted or refused; a Save from its command until it ends, its
  question included. While one is under way the other does not start: Save and Save As
  during an Open are refused — "Opening NAME; wait for it to finish." — and a file picked
  while a save is in flight waits for the save to end before anything is asked or read. A
  chooser left open is not an operation (Firefox may never say it closed): a Save begun
  while one is open simply drops it. So no question is ever asked over a question, nothing
  is adopted behind a save picker, and a question about one document is never answered
  while another is on the screen.
- **A save is a statement about one revision of one document (D13), held by equality at the
  moment it completes.** A save takes a snapshot: the document's number and a copy of the
  project. **What is written is the snapshot's text, never the live project's.** A save
  completes when its write closes, or when its kept-question is answered Yes — a download
  handed to the browser is not a completion, and until its question is answered the save is
  still in flight and nothing about the document has changed. When it completes, and the
  document's number is the same: the document's name and its kept place become the save's,
  **whether or not it has changed since** — the place a person chose is theirs from then on
  — and `dirty` becomes whether the project now differs from the snapshot (`Project` is
  `PartialEq`). **The comparison is made at the frame's end, after that frame's edits,
  undos and commands**: the completion puts what was written into `saved_this_frame`, which
  holds a project, not a flag (`app.rs:118`), and the frame's end compares the live project
  with it as it does after the desktop's save (`app/undo.rs:280`); a New or an adopted Open
  in that frame leaves the new document clean. There is no revision
  counter threaded through the edit sites. After that frame `dirty` is the flag it is on the
  desktop: an edit sets it and an undo does not clear it, as today. The live project is
  never replaced by the snapshot. The document's number changes at New, at an Open that is adopted, and at an
  import; a completion for another number changes nothing but what is said.
- **One save in flight**, where a save is one command's whole work — one file in W5b-1, the
  `.evil` and its `.mid` in turn in W5b-2, each through a handle of its own. While it has not
  ended another Save or Save As is refused in a sentence. A write that has not closed within
  **30 s** of its body being given is **abandoned**, which is not the same as dropped: the
  application asks the browser to abort it, lets go of the place, and says it **could not confirm** the save — not that the file is as it was, since
  a close the browser has already begun cannot be recalled and may still land. The document
  stays unsaved and the next Save asks where. **The abandoned write is remembered until it
  settles**: a later save whose chosen file is the same file (the browser's `isSameEntry`)
  is refused — "NAME is still being written by an earlier save; choose another name." — so
  an old write can never land on a newer one; and when it does settle the application says
  which way: "The earlier save of NAME finished after all; it holds the project as it was
  then." or that it did not. A destination that never answers must not hold a person's work
  in the page.
- **Every wait on the machine has that deadline; no wait on a person has one.** The read of
  a picked file: "Could not open NAME: the browser did not give the file." The look at a
  kept place before it is written: treated as a file that cannot be read, so the Replace
  question. Each releases the operation and ignores a late answer. Choosing a file, choosing
  a place and answering a question are a person's, and wait as long as the person does.
- **An adoption is authorised for the work it was asked about, and no other.** A Yes to the
  discard question first ends a take that is recording, as the desktop's question does by
  stopping the keyboard, so that what is discarded is all in the project. Open's "may I" —
  nothing unsaved, or that Yes — is remembered with a copy of the project as it then was.
  When the file has been read, the application looks again: if the project differs from the
  copy, **or a take is recording**, or anything is now unsaved that was not, the discard
  question is asked again before anything is adopted. Editing is not blocked while a file
  is read.
- **A kept place is checked before it is written again.** The browser is asked for the
  file's modification time and size, which the application recorded when its last write
  there closed; if either differs, or the file cannot be read, someone else — another tab,
  another program — has been at it, and the application asks "NAME has changed since it was
  saved here. Replace it?" before writing. If they could not be recorded after a write that
  closed, the write is still a completed save, and the next one to that place asks the
  question, since what the file now holds is not known.
- **A copy does not keep the original's MIDI link.** On the desktop Save As clears a
  project's linked MIDI file, so that saving the copy can never write over the original's
  `.mid`. The browser does the same wherever a save makes a new file — every save that asks
  for a place, and every download — and says so: "… Its MIDI link was not kept in the
  copy." A save to a kept place keeps the link text as it is. **The clearing is the
  save's, and happens when the save does**: what is written is the snapshot with its link
  cleared; the open project's link is cleared only when that save completes, in the same
  step that compares the two; a No, a cancel, a failure or an abandoned write leaves the
  open project's link as it was. This rule is about a link that is a path inherited from the
  desktop, the only kind W5b-1 can meet; what a link is once the browser can make one is
  W5b-2's to define.
  This is the browser's stand-in for the desktop's single instance; a download has no file
  to check.
- **Leaving is already warned, and a save in flight now counts.** W-A2 built the listener
  (`evil-web/src/keyboard.rs`): it asks when the last frame said unsaved **or input has
  arrived since that frame**. It is kept as it is. What changes is what a frame says: the
  frame's `unsaved` is true while a save is in flight or a kept-question is unanswered.

### The numbers this section states

- **The largest project opened is set by measurement, not chosen.** The first run parses the
  gate's 150,000-note project and a project of each of 8, 16, 32 and 64 MiB **written
  compactly**, which packs the most notes into a byte, in both browsers. The limit is the
  largest of those whose adopting frame is at most **500 ms** in Firefox on
  bob-ross **and through whose Open and Save the application's wasm memory stays under
  512 MiB**, and is recorded here. Until measured it is written `OPEN_LIMIT` below. If the
  150,000-note project is over it the batch stops and reports, since a parse off the page's
  thread, or a save written in pieces, would then be this batch's and not a later one's.
  The memory figure is taken over a visit, not one Open: the limit-sized project opened
  five times in turn and then saved, since wasm memory never shrinks. These are bob-ross's
  figures; a smaller machine is not measured, as W4's were not.
  **The bound was 250 ms as settled, and Jesse restated it on 2026-12-01 after the first
  run stopped the batch**: the 150,000-note project's adopting frame was 406–481 ms in
  Firefox (61–68 ms in Chromium), and no size measured met 250 ms there — 8 MiB written
  compactly took 288–311 ms. Nearly all of the frame was `Project::from_json`, which built
  a document tree of the whole file and then the project from it, each about 250 ms. The
  ruling: loading parses the text once, a change to `evil-project` that lands with the
  validation repair ahead of the batch, and the one frame of an Open, which is announced,
  may take up to 500 ms. A parse off the page's thread is not built. The table is measured
  again on the single parse before the limit is written.
- **The limit is held on the bytes read, not on the size reported.** A file whose reported
  size is over the limit is refused before it is read; one within it is read as a slice of
  at most the limit and one byte, and refused if that slice is full **or is not the length
  that was reported** — a picked file is live in Firefox and can change after it was
  measured (finding 20): "Could not open NAME: it changed while it was being opened." A
  rewrite that leaves a whole project in exactly the old length cannot be told from the
  file itself and is not looked for.
- **Bytes must bound the loader's work, so `#31` is this batch's first commit.** Validating
  a project walks a pattern's notes once for each part that uses it
  (`evil-project/src/lib.rs:773-801`), so a small file of one long pattern used many times
  can hold the page for tens of seconds, and no size limit prevents it. The fix is in
  `evil-project`, and accepts and refuses exactly the projects today's does. Today, for a
  part whose last occurrence starts at `last_start`: every note's `last_start + start_tick`
  must not overflow, and for each note with `last_start + start_tick < part_end`, that sum
  plus `duration_ticks` must not overflow. So, per pattern, once: its notes' greatest
  `start_tick`, and its notes ordered by `start_tick` — a sorted copy, since a pattern's
  notes are kept in the order they were entered — with the running greatest
  `start_tick + duration_ticks`, held wide enough not to overflow itself; per part, the
  first checked against the greatest start, and the second against the running greatest
  among the notes with `start_tick < part_end - last_start`, found by a search. A part has
  no offset into its pattern. The old walk is kept as the tests' oracle: hand-picked
  boundaries, and a differential test over randomised unsorted patterns with ticks near
  the greatest value. It is a shared crate: `compat/` on Iroh before the merge, as for the whole batch.
  The first run then measures 20,000 notes × 20,000 parts and 10,000 × 100,000 at open and
  at save and records them on `#31`, which this batch closes.
- **A save is not refused for its size.** A project opened compactly at the limit saves
  larger, since what is written is the desktop's pretty form; the limit's memory figure
  above is measured through exactly that save. A project that saves to more than
  `OPEN_LIMIT` is saved, and the
  sentence says the browser will not open it again: "Saved NAME. It is larger than the
  browser opens (N MiB); open it in the desktop application."
- **A chooser is opened in the frame its command is handled**, never later: activation lasts
  about five seconds (finding 1) and the application acts one frame after the key. The
  project's text is made after the save has begun, not before, so a large project cannot
  spend the gesture. After a question is answered the answering key is the gesture.
- **Frame time.** From Save to its completion, for `bach` and `one-track-at-the-limit`, no
  frame of the page is longer than **50 ms**, W4's bound and measured as W4 measures it. For
  the 150,000-note project the frames that make its text and that adopt it are printed, with
  the application's wasm memory before and after an Open and a Save, and not bounded.
- **Names.** A suggested name is the document's own stem and `.evil`, `Untitled.evil` for a
  new one — a project opened as `song.rmp` is offered as `song.evil`, since what is written
  is the `.evil` form. A name is made safe before it is offered: each of `/ \ : * ? " < > |`
  and each control character becomes `_`; leading and trailing dots and spaces are dropped;
  a stem that is a Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`,
  `LPT1`–`LPT9`, in any case) gains a `_`, **looked for last, after the cut and the second
  trim**; a stem is cut to 100 characters and to 200 bytes, on a character's boundary, and
  trimmed of dots and spaces again after the cut; a stem left empty is `Untitled`. If the browser's picker still refuses the name it cannot be
  asked again, since the refusal spent the gesture: "Could not ask where to save NAME: the
  browser refused the name. Save again." — and that next Save offers `Untitled.evil`. For a write, the name said is the one the browser's handle
  reports. For a download it is the name that was offered, and the question says the browser
  may have changed it. The type is `application/octet-stream`.

### The seam

In `crates/midi-evil/src/files_elsewhere.rs`, with its fake in the test harness:

- `pick(kinds) -> Box<dyn PickHandle>`: begins one pick of one file whose extension is among
  `kinds`. `PickHandle::answer()` gives nothing yet, then once: `Picked(HeldFile)` — a
  number the front end keeps the browser's `File` under, its name and its size in bytes —
  or `Cancelled`. Dropping the handle ends the pick: a file chosen afterwards goes nowhere.
  Each pick makes an input of its own, so the same file chosen twice is two answers; when
  a pick is dropped or answered its listeners are taken off, its input removed, and only
  then its closures freed. When a chooser settles the canvas is given the page's focus
  again.
- `read(&HeldFile, at_most) -> Box<dyn ReadHandle>`: at most `at_most` bytes of it, later:
  `Read(Vec<u8>)` or `Failed(cause)`. The cause is the browser's words alone; the
  application makes the sentence.
- `let_go(HeldFile)`: the application holds at most one in W5b-1, the file an Open is
  deciding about.
- `save(place, name) -> Box<dyn SaveHandle>`: `place` is `Ask` (Save As, or a first Save) or
  `Kept(SavePlace)`, a number the front end gave with an earlier answer. The handle then
  asks: `wants()` gives nothing yet, then `Body { name }` once the place is known — `name`
  is the file's as the browser reports it, so everything said from then on names the file
  that was chosen — or `Changed { name }` when a kept place's file is not as the last write
  left it. The application answers with `give(Bytes(Vec<u8>))`, or for `Changed` with
  `replace()` or by dropping the handle. `answer()` gives nothing yet, then once: `Written {
  place, name }` — the write closed; `Downloaded { name }` — handed to the browser, which
  says no more; `Cancelled`; or `Failed(cause)`. So the picker opens in the command's own
  frame and the text is made only after it. A handle ends one of three ways. It answers.
  It is **dropped** before its body was given — the application changed its mind — and the
  browser's side lets everything go. Or it is **abandoned** after: `abandon()` asks the
  browser to abort and gives back an `AbandonedWrite`, which the application keeps and asks
  once a frame, `settled()`: nothing yet, then whether the file was written after all. While
  any is kept, a save whose file is the same file answers `SameAsAbandoned { name }` in
  place of wanting a body.
- `forget(place)`: drops the front end's entry and nothing else — it never aborts or closes a
  write that is open on it. Asked twice, or of a number it never gave, it does nothing;
  numbers are not reused. A write to a kept place answers with that same place, and the
  application forgets an older place only when the new one is another.
- `saves_by()` -> `Writing` or `Downloading`: asked once, for the words of the help.

The held files are a table of `evil-web`'s own, in a module beside `held.rs` and not
private to `files.rs`. Sharing it with the page's workers is W5b-2's, which is the first
batch with a test for it.

`evil-web`'s `files.rs` is the browser's side. Its rules:

- Every promise it starts carries the number of the pick, read or save it belongs to and
  reaches the front end's table through it, so an `arrayBuffer()` or a `close()` that
  resolves after its handle was dropped finds no entry and does nothing.
- A write is `createWritable`, `write`, `close`; a failure at any of them is followed by
  `abort()`, so no half-written swap file is left holding the name. An `abort()` that
  itself rejects — the stream is already closing — is caught and ignored.
- A download is an `<a download>` on a `Blob` URL, revoked after its click, and needs no
  gesture (finding 9, measured in both browsers).
- Each settlement asks the context for a repaint.

### W5b-1 — documents — DONE 2026-12-03

**Builds**

1. `files_elsewhere.rs`: the traits above, `()` for the desktop, and the application's
   pending states in `app/files_elsewhere.rs` — one file operation (an open: waiting for a save to end, asking, reading; or a save), at
   most one pick besides, and one question — polled from the frame as `poll_render` is.
2. **Open, in the browser.** The command begins a pick for `evil` and `rmp`, replacing any
   open still pending, and says nothing. When a file is picked, and once no save is in flight:
   - over the limit, by its size: "Could not open NAME: it is larger than the browser opens
     (N MiB)." and the file is let go;
   - else, if anything is unsaved, the discard question — asked **before the file is read**,
     so a No costs the application's memory nothing — and on No "Kept the unsaved changes;
     nothing opened.";
   - else, or on Yes, the bounded read. **What was read is judged first, and the person
     asked again only if there is something to adopt**: a full slice is the too-large
     sentence; a slice of another length than was reported, the changed-file sentence;
     then the three refusals below; and only for a project that loaded is the
     authorisation checked against the work as it now is (the decision above) and the
     question asked, or asked again, if it no longer holds. `Failed(cause)`: "Could not open NAME: CAUSE." Bytes that are
     not UTF-8: "Could not open NAME: it is not a MIDI Evil project." Text the loader
     refuses: today's "Could not open NAME: …" in the loader's words
     (`Project::from_json`). Else `adopt_project`, as the desktop and the gate's fixtures
     already use it, with no path and no kept place; the document's name is the file's.
   - `Cancelled`: "Nothing opened.".

   The order is the desktop's: the file is chosen first and the question asked second. A
   project that names patch or kit files opens, and plays as W4 left a project whose files
   nobody gave: the render says which file a sounding track needs. Giving those files is
   W5b-3's Load files….
3. **New, in the browser**: the discard question when anything is unsaved, then today's
   `new_project` body, which also ends an Open wherever it has got to — its pick dropped, its
   read ignored, its held file let go — as a second Open does: the later command wins. The
   body is not copied: `new_project` and `open_project_path` are split into "may I" and "do
   it" so that both builds call the same second half.
4. **Save and Save As, in the browser.** The snapshot is taken and **validated before any
   place is asked for** (cheap, after `#31`): a project that will not validate is today's
   "Could not save NAME: …" and no picker opens, so no empty file is made for it. Then a
   save is begun with the kept place (Save, when there is one) or `Ask`. When the handle wants its body the text is
   made **from the snapshot** (`to_json_pretty`, as `Project::save` makes it), its link
   cleared where the save makes a new file; if that still fails the handle is dropped,
   "Could not save NAME: …", and where a picker had just made the file the sentence adds
   that NAME may have been left empty. `SameAsAbandoned`: the refusal above.
   When the handle says the kept file has changed, the question above; No is "Not saved."
   and the place is kept. The deadline runs from `give` or `replace`. While a write is pending the status says "Saving NAME…", NAME
   being the handle's.
   - `Written`, the same document: its name becomes NAME and its place the save's, an older
     place forgotten. Unchanged since the snapshot: "Saved NAME." and it is saved. Changed:
     "Saved NAME as it was when Save was pressed; later changes are unsaved."
   - `Written`, another document by now: "Saved NAME; it is no longer the open project." and
     the place is forgotten.
   - `Downloaded`: the save stays in flight and nothing about the document changes. The
     kept-question — "NAME was handed to the browser to download. Once it has finished, is
     it in your downloads? Say Yes only if you can see it there, whole; the browser may
     have changed its name." Yes is treated exactly as `Written` is, without a place. No
     ends the save and changes nothing: "NAME was not marked as saved."
   - `Cancelled`: "Not saved."; and a kept place it was sent to is forgotten, so the next
     Save asks. `Failed`: "Could not save NAME: CAUSE." and the same.
   - The 30 s deadline: "Could not confirm that NAME was saved: the write did not finish.
     Save it again, under another name.", the place forgotten and the write abandoned and
     kept until it settles.
   - A Save or Save As while one is in flight: "Still saving NAME; wait for it to finish."
   - A project with a linked MIDI file: a save that makes a new file clears the link, in
     the document and in what is written, as the desktop's Save As does, and says so (the
     decision above). A save to a kept place keeps it, and the sentence adds "Its linked
     MIDI file is not written in the browser yet." until W5b-2.
5. **The question window**, `app/question.rs`. One at a time. A title, a sentence, Yes and No.
   **Focus opens on No for every question**: No keeps the work and keeps it unsaved, and is
   never the answer that loses anything. Escape is No. If neither button has focus while it
   is open — a click on its sentence or its background — focus is put back on No. While it is open `command_key` and
   the pointer's routes behind it answer nothing (the decision above), and the bridge is
   written the title and the sentence. When it closes focus returns to what had it, or to
   the view's main surface — the roll or the arranger — when that was a menu since closed.
   The desktop never opens it: its questions are `Dialogs::confirm`. The three other
   `confirm` sites (`app/sounds.rs`, `app/drafts.rs`, `beats/bank.rs`) are on surfaces the
   browser leaves out or are answered no as today; the executor says which under D9 and
   changes none.
6. **What a frame says of unsaved work**: the frame the front end is given (`unsaved`, which
   the page's listener and `data-unsaved` read) is true also while a save is in flight or a
   kept-question is open. `evil-web`'s listener is not touched.
7. **The help and the page's notes** say, per browser, what Save does: "Save writes the file
   you chose" or "Save downloads the file, and asks whether you kept it"; and, in both, that
   the same file open in two tabs is not noticed and the last save wins.
8. **The gate's stand-ins**, in the gate's bundle only: `?save-to=private` makes the front
   end save by writing whatever the browser has — `saves_by()` answers `Writing` — and makes
   `Ask` answer with a file of the origin private file system instead of the picker, so the
   same write-then-close code runs under a driver in both browsers (finding 8);
   each `Ask` names a new file there (`private-1.evil`, `private-2.evil`, …), so a Save As
   is told from a Save by where the bytes land, unless the gate has said which existing
   file the next `Ask` is to choose. `?picker=refuses` makes the picker refuse as a framed
   page's does. `?save-to=download` makes it save by
   downloading in Chromium; `?download=slow` holds `Downloaded` and `?read=slow` a read for
   the gate's word; `?write=fails`, `?write=slow` (the close waits for the gate's word) and
   `?write=never`. W6 asserts a
   visitor's bundle reads none of them, as it does the fixtures.

**What must not change, and the tests that do**

- The desktop: every sentence, every byte written, when it asks "Discard unsaved changes?"
  (edit, save, edit, undo, New still asks, as today), the native gate's 455 expectations,
  and `compat/` on Iroh before the merge.
- Native tests through the fake seam, in `app/files_elsewhere_tests.rs`:
  - open, edit, save, reopen gives equal text, for a fixture with no linked MIDI;
  - a save's completion after a further edit: unsaved, its sentence, **and the name and
    place are the new ones** — Save As B, edit, B closes, Save writes B;
  - an edit and its undo before the completion: saved; **an undo in the completion's own
    frame**: saved, and the frame says so;
  - an edit between the save's start and the handle wanting its body: the bytes written are
    the snapshot's;
  - a download answered No: nothing changed — a dirty document still dirty, a clean one
    still clean;
  - a kept file changed since the last write: the question; Yes writes, No does not and
    keeps the place;
  - an edit while an Open's file is read, after a clean check and after a Yes: asked again,
    and No keeps the edit;
  - New, an adopted Open, or a committed MIDI take before the completion: the live project
    untouched, nothing marked saved, the place forgotten for the first two;
  - New during a slow write: the completion's sentence, and the write was not aborted;
  - a second save refused; the deadline: its sentence and the place forgotten;
  - a cancelled pick and a cancelled save change nothing, the dirty state included; a
    cancelled or failed save to a kept place forgets it;
  - each question by Yes, No and Escape; no command runs while one is open (undo, Space,
    New, Open, Save each tried); focus opens on No;
  - **one operation at a time**: Save and Save As during an Open's read and during its
    question are refused; a file picked during a slow write, during a place being chosen,
    and while a kept-question is open is neither read nor asked about until the save has
    ended; a Save begun with a chooser open drops the pick;
  - a take recording when Yes is answered is ended then; MIDI arriving and a take begun
    while the file is read: asked again;
  - a save that makes a new file clears a MIDI link and says so; one to a kept place keeps
    it;
  - the deadline does not run while a place is chosen or the changed-file question is open;
    after it, a save to the same file is refused until the abandoned write settles, to
    another file is not, and each way the abandoned write can settle is said;
  - a write that closed but whose time could not be recorded is saved, and the next save
    there asks;
  - a linked project through a download answered No, a cancel, a failure and an abandoned
    write: the open project's link untouched; through a completion with an edit between:
    cleared, and unsaved only by the edit; unedited: saved;
  - a read that never answers, and a look at a kept place that never answers;
  - a question opened by a settlement, with New clicked and Space pressed in that same
    frame: neither runs;
  - a second Save to a kept place keeps the place; a project that will not validate opens
    no picker; a picker that refuses turns the visit to downloads;
  - New while an Open is picking, and while it is reading: the file is not adopted;
  - an Open over unsaved work answered No reads nothing; a file over the limit is not read;
    one that fills its bounded slice, or is not the length reported, is refused; not UTF-8; not a project; a read that
    fails; a pick replaced by a second Open;
  - a project that saves to more than the limit: saved, with its sentence.
- wasm tests (`wasm-tests`): the text the browser saves for the fixture project equals the
  committed desktop bytes; the name-cleaning table, `. `, `...`, `a?b`, `x.rmp`, `con.evil`,
  a stem of 300 characters, one of 100 three-byte characters, one whose hundredth
  character is a dot, and `CON` followed by ninety-seven spaces and an `x` included.
- `evil-project`: the validation's boundary cases and the randomised differential test, new
  against old.

**Gate** — `web-app-gate.sh` gains a **files** group, in Chromium and Firefox, on the gate's
bundle unless a row says otherwise:

- `open-a-project`: Open from the menu and by its chord where the browser leaves one;
  Playwright's `filechooser` gives `bach.evil`; **the row then sends no input** and waits for
  the sentence, the track count, and then Play is heard.
- `open-cancelled`: Chromium, by the CDP cancel — "Nothing opened."; Firefox, the chooser
  left unanswered — nothing said, the application answers keys, and a second Open works.
- `open-over-unsaved`: an edit, Open, the file given: the question is the focused, named
  thing with focus on No; No keeps the edit; again with Yes adopts.
- `open-then-new`: Open, New before the file is given, then the file: the new project stays.
- `open-the-same-file-twice`: both adopt.
- `open-then-edit`: the gate holds the read (`?read=slow`), an edit is made, the read is
  released: the discard question, and No keeps the edit.
- `open-a-file-that-grew` (Firefox): a small file is picked over unsaved work, rewritten on
  disk past the limit while the question is open, then Yes: refused, the document intact.
- `open-not-a-project`, `open-not-text`, `open-too-large` (a sparse file a byte over the
  limit).
- `save-by-download` (Firefox; Chromium by `?save-to=download`): the download's bytes reopen
  equal; the question, focus on No; Yes clears the unsaved mark. Again answering No: still
  unsaved and `beforeunload` asks. **Again with the download cancelled by the driver and the
  answer No**: still unsaved. (A cancelled download answered Yes is saved, by ruling 1; the
  row records that the page was told nothing.)
- `save-by-writing` (`?save-to=private`): the file's bytes read back equal; "Saved NAME.";
  a second Save writes the same place; with no input after the close, the status and
  `data-unsaved` change. `save-as-then-edit` (`?write=slow`): Save As B, an edit, the close:
  unsaved, and the next Save writes B. `save-then-new` (`?write=slow`): New, the close: the
  new document untouched, B's bytes complete. `save-over-a-changed-file`: the gate rewrites
  the kept file, with a different length, between two Saves: the question; No leaves the
  gate's bytes; Yes replaces them.
- `save-refused-while-saving`; `save-fails` (`?write=fails`: the sentence, still unsaved,
  the old content intact, the next Save asks). The gate shortens the deadline.
- `save-a-bad-name` (`?save-to=download`): a project opened as `theme?.rmp` downloads as
  `theme_.evil`; and the name the front end was asked to offer, which the gate's bundle
  publishes, is that under `?save-to=private` too.
- `save-a-linked-project`: a fixture with a MIDI link, downloaded: the bytes carry no link,
  and the sentence says so.
- `save-abandoned` (`?write=never`, then the gate lets it close): the deadline's sentence; a
  Save the gate points at the same private file is refused, to another succeeds; the late
  close is said. `open-never-read` (`?read=never`): the sentence, and Save works after it.
- `save-when-the-picker-refuses` (Chromium, `?picker=refuses`): a download, said once.
- `one-at-a-time`: Save during a held read is refused; a file given during a slow write is
  adopted only after "Saved NAME."; a file given while the kept-question is open
  (`?download=slow` not needed) is asked about only after the answer.
- `open-while-recording` (the midi group's stand-in): a take, Open, Yes, notes sent during
  a held read: asked again.
- `leaving`: after a real click and an edit, a reload raises a `beforeunload` dialog; after a
  save completes, it does not; **an edit followed by a reload with no frame between** still
  asks; during a slow write it asks. The row drives with input events alone and evaluates
  nothing between the gesture and the reload (finding 3).
- `question-by-keyboard`: Tab and Shift+Tab stay within the two buttons; Space presses the
  focused one and plays nothing; undo changes nothing; Escape answers No; focus returns to
  the roll, and to the roll when the question came from the menu; a click on the question's
  sentence, then Enter, answers No; **a click on the toolbar's New behind the question does
  nothing**.
- Negative controls, each failing as it must: a completion that marks saved without
  comparing; a snapshot that replaces the live project; a question that does not take focus;
  a question that lets a command through; a seam that never asks for a repaint; a body made
  from the live project; an adoption that does not look again; a read that is not bounded.
- The frame bound on Save for `bach` and `one-track-at-the-limit`; the printed rows above.

What no driver reaches is the sitting's, and Jesse's written waiver is asked for it under D4,
as W-A1c's was for the desktop's dialogs: Chromium's real save picker — its cancel, a Save
after a Save As (is the person asked again, and what does denying it do?), where focus
returns; a real chooser's Escape in
each browser, and whether headed Firefox then says "Nothing opened."; Open pressed again
while a real chooser is still up — does a second one open, or nothing?; what Orca says of the two questions, and whether the kept-question's
sentence is one a person can answer.

**What the first run may find**

- The limit, the reused-pattern figure and the save's memory (above), and with them whether
  a parse, a validation or a save's text must change before this batch can land.
- Whether a kept place's modification time can be read without asking the person anything,
  in Chromium and from the origin private file system in both, and whether the private file
  system keeps one at all; if it does not, the check there is by size and the row says so.
- Whether `isSameEntry` tells two handles to one private file apart from two files, in both.
- Whether egui 0.35 has a modal that blocks the pointer, or the layer is the application's.
- Which errors a picker gives when it may not open at all, against a person's cancel.
- Whether headed Firefox sends `cancel`. If it does, Firefox says "Nothing opened." too and
  the row is tightened; if not, the silence stands and the help says so.
- Whether Chromium asks permission again on a second write to a kept place within a visit,
  and what a denial answers with.
- Whether `showSaveFilePicker` refuses a suggested name the cleaning lets through; the table
  grows by what it finds.
- Whether egui gives a window a focus trap by itself or the question must hold Tab; and
  whether the bridge needs a new kind of line for a question or the About window's suffices.

**Leaves out**

Every file but the project's own: MIDI, WAV, zip, patches, kits (W5b-2, W5b-3). A place kept
between visits. Opening by dropping a file on the page. Being told while it happens that
another tab has the same file (it needs `FileSystemObserver`, which Firefox lacks); the
check before a write is what there is, and a download has none. A baseline kept after a
save, so that undoing back to what was written would read as saved: the desktop has none.
Cancelling a write by a command. A save written in pieces. A machine smaller than
bob-ross. A file rewritten to a whole project of exactly its old length while it is opened. Showing any left-out command. `compat/` itself.

**Landed**

W5b-1 landed on `jesse` at `711f447` on 2026-12-03 (the batch is `aa3cbd8`). **The sitting
passed on 2026-12-03** (`review/web-w5b1/w5b1-sitting.md`; Jesse: "sitting passed with flying
colors", unitemised, so no step is recorded singly, the sentences stand as built, and the "not
found out" lines below stay as they are: nothing a headed browser did was reported as wrong).

The gates. The whole web-app gate ran once on the batch with the arranger's marks merged
(`f168e5c`): every group held in both browsers and all thirty-eight negative controls failed
as they must, but for one Chromium row, `save-by-download`, whose chooser the probe had not
begun to take when it opened. Playwright takes a file chooser only while something listens for
one, and headless Chromium cancels a chooser nobody takes; the probe now listens for the page's
life, and `open-cancelled`, which needs the chooser left alone, stops listening for its step.
After that the files group held three runs in Chromium (32 of 32) and one in Firefox (31 of
31). The whole gate was not run again after the probe's change and the last review's two
library fixes: the files group and the native tests cover what they touch. Natively: 891
tests, clippy, the audit, the wasm check and the wasm tests, and the native gate on the debug
build, every sequence. No shared crate's code changed, so `compat/` was not run. The code
review is `review/web-w5b1/rebuttal.md`: three rounds, seventy-two findings.

What the first run found (bob-ross, headless):

- **The limit is 19 MiB** (19,922,944 bytes): the largest measured size whose adopting frame
  stays under 500 ms in Firefox, the slower browser, with wasm memory under 512 MiB over five
  Opens and a Save. Longest frame per Open: at 19 MiB, 58–74 ms in Chromium and 419–436 ms in
  Firefox; at 32 MiB, 94–119 and 683–700; the 150,000 notes, 40–77 and 317–335. A Save at the
  limit is 111 ms and 362 ms. Memory peaks at 163.8 MiB at the limit. No parse, validation or
  save text had to change beyond the single parse.
- **Reused patterns** load and save in tens of milliseconds (20,000 × 20,000: 11–17 ms and
  52–54 ms to load), measured at load and save only, since adopting one panicked while
  painting (`#32`); the arranger's marks have since bounded that painting, and `#32` is to be
  checked by opening one.
- **The private file system keeps a modification time and a size** in both browsers, readable
  after a close without asking; `save-over-a-changed-file` compares them in both. A real picked
  file in Chromium: not found out — the headless save picker answers as a cancel.
- **`isSameEntry` tells one file from two** in the private file system in both browsers. No
  browser exercised its failure; an unknown answer counts as the same file only when the names
  match, which errs to refusing.
- **`egui::Modal` blocks the pointer** from the frame after it is first drawn; on the opening
  frame the windows behind the question are drawn disabled. It keeps Tab between Yes and No by
  itself; the question's own hold on Tab is kept as a guard. The bridge needed no new kind of
  line: it says the title and the sentence, and the current reads "No, button".
- **A picker that may not open**: Chromium gives `NotAllowedError` without a gesture,
  `SecurityError` in a cross-origin frame, and `AbortError` headless, the same as a cancel.
  `AbortError` is a cancel, `TypeError` a refused name, the other two a refused picker. The
  rows reach the refusal only through a stand-in; a real framed page: not found out.
- **Headless Firefox sends no `cancel`** for an unanswered chooser, so Firefox stays silent.
  Headed Firefox: not found out.
- **A second write to a kept place and permission; a suggested name the picker refuses**: not
  found out, for the same headless reason. A download keeps the cleaned name.
- **A file that grew after it was picked** is refused by each browser itself — Chromium with
  `NotReadableError`, Firefox by reading the picked length of the new contents, which fails to
  parse — so the application's own "changed while it was being opened" is held natively only.
- **How the page saves**: writing in Chromium, downloading in Firefox, which has no
  `showSaveFilePicker`. The gate asks the page (`data-saves-by`) rather than assuming it.

Where the built batch differs from this section's words:

- **Six of the eight files controls exist.** `never-wakes` cannot fail a row, because the
  application repaints every 100 ms while idle; the wake is held by `settle::deliver` and its
  wasm test. `read-unbounded` cannot fail a row, because a file over the limit is refused by
  its picked size and a grown file by the browser; the native test that the read asks for one
  byte over the limit holds it. Both are waived.
- **The seam says when a place has been chosen** (`SaveHandle::chosen()`), and a stage,
  `Comparing`, holds a machine deadline between the choice and the write; no deadline runs
  while a person chooses.
- **A third way of saving**, `DownloadingNewFiles`: after a picker is refused a kept place is
  still written where it is and a new file is downloaded, for the rest of the visit.
- **An abandoned write is never let go after a time**, since letting go is what it guards
  against. A look at a kept place that outlives its deadline while an abandoned write is out
  ends the save and asks nothing, so that a Yes to "Replace it?" cannot be written under the
  earlier write landing late.
- **The offer of Untitled after a refused name lasts until a save is written**, not until the
  next chooser opens.
- **New, or a pick, in the frame a save completes waits for that save's verdict**, so the
  verdict is not said of another document. A save whose document is no longer open asks
  nothing and advises nothing; its sentences end "it is no longer the open project."
- **Two tests hold with their fix reverted**, because nothing in a browser reaches the path
  today: focus on No when Tab is in the frame a question opens, and Escape taking every key of
  its frame. Kept as guards.
- **The gate runs a group at a time** (`WEB_APP_ONLY_GROUPS`, `WEB_APP_ONLY_BROWSERS`), saying
  that a part is not the gate, and asserts the count of controls and that each group exists.

Filed or standing: Save during a take writes a file without the take and says Saved, on the
desktop too (`#34`, Jesse's to rule). One frame between Play and the first sound is
occasionally long in Chromium, from a cause not found (`#33`, `#29`); the three rows that
failed for the arranger's repaint hold since `f168e5c`.

Carried to W5b-2's section: the sitting's answers above, where they change a sentence or a
row; and whether a download's abandoned write should settle by itself (it guards no file).

### W5b-2 — MIDI in and out, and a WAV — DONE 2026-12-04

Everything above it in W5b's section stands, and W5b-1's Landed. Written against `jesse` at
`94083ed`; file and line references are to that tree. Reviewed in plan mode by codex, gemini
and deepseek over seven rounds, about a hundred and sixty findings, answered in
`review/web-w5b2/rebuttal-1.md` to `rebuttal-6.md`, where the six drafts before this are too.

**Narrower than drafts 1 to 4, and simpler than draft 5.** Saving a project together with
its linked MIDI file, and Relink, are not built in the browser, by a ruling at the end.
And a MIDI file is now made where a WAV is, in the render worker: three rounds failed to
bound, by counting, what the export does on the page's thread. In a worker a file that
takes too long is stopped, and one that fails ends its worker and not the page — within a
maximum the worker's memory is now given, since a worker shares its process with the page.

On the desktop nothing changes, by a byte or a sentence. In the browser a person can import a
MIDI file, export one, and render a WAV of the mix or of a section. One executor, one sitting.

**What this section decides**

*Operations*

- **Two more file operations, and still one at a time.** `Operation`
  (`app/files_elsewhere.rs:81`) gains `Import` and `MakeFile` — an Export MIDI, a Render WAV
  or a Render section WAV. While one is under way no other starts, and the refusal names
  what is under way: W5b-1's two sentences, "Importing NAME; wait for it to finish.", and
  for a file being made the sentence of its stage, below. **The file commands** such a
  refusal is for are Save, Save As, Export MIDI and the two renders. Open and Import may
  begin a pick at any time, and New is no file command: it is allowed throughout, as in
  W5b-1, and a document replaced by any means drops a pick that waits (`end_any_open`).
- **Import follows Open's life until it adopts**: an operation from the moment its file is
  picked; ended by New or by another adoption; its allowance looked at again. **Its
  adoption is its own**, not Open's `adopt_project`: the project made from the bytes, the
  document unsaved, the imported tracks marked as the desktop marks them
  (`imported_track_indices`), the link set, the desktop's "Imported …" sentence.
- **A chooser is not an operation**, as in W5b-1: Firefox may never say it closed. There is
  one pending pick, to open or to import; a new Open or Import replaces it, and a Save or a
  file to be made that *begins* drops it — a file chosen in it afterwards goes nowhere, and
  nothing is said of its cancel. Open and Import may be begun while an operation runs; a
  file then picked waits in the one slot W5b-1 has, which keeps whether it was picked to
  open or to import, and a later pick replaces an earlier, which is let go.
- **A file being made keeps its own copy of what it was started with** — the request, its
  place — reads nothing of the document again and changes nothing of it. A document
  replaced meanwhile ends it not at all, and its sentences are the same.
- **One question at a time.** An operation that has something to ask while another question
  is open waits until that one is answered (`poll_files` asks nothing while a question is
  open, `app/files_elsewhere.rs:296`).
- **Leaving is warned while a file is being made**, as while a save is in flight: the
  frame's word to the page's leave-listener is true from the command until the operation
  ends. It does not make the document unsaved.

*Import*

- **Import is Open with another parser, and its own words.** Import MIDI picks one file. A
  cancel, where the browser says so: the desktop's "Nothing imported." A file whose name
  does not end `.mid` or `.midi`, in any case, is refused unread — the browser's filter is
  advice — "Could not import NAME: it is not a .mid or .midi file." A file over
  `IMPORT_LIMIT` is refused by its picked size before it is read: "Could not import NAME:
  it is larger than the browser imports (N MiB)." Then Open's steps in Open's order with
  Open's two looks: the discard question if anything is unsaved — No says the desktop's
  "Kept the unsaved changes; nothing imported." — the read (the limit and one byte), the
  look again, the adoption. A read that is full or not the reported length, that fails, or
  that never answers says Open's sentences with "import" for "open" and the import's limit
  for the open's. What is adopted is what the desktop's `import_midi_path` makes
  (`app/files.rs:374`) from `evil_imports::import_midi(&[u8])`: a project named from the
  file's stem, unsaved, with the desktop's own "Imported …" and "Could not import …"
  sentences. The document's number changes; its kept place is none.
- **The imported project is linked as the desktop's is**, its `source_midi` the picked
  file's name. That link does what W5b-1 says a link does: a Save that makes a
  new file drops it — "… Its MIDI link was not kept in the copy." — and Export MIDI is how a
  MIDI file is written.

*A file made in the worker*

- **A MIDI file and a WAV are made in the render worker and handed to the page as a `Blob`.**
  Neither enters the application's memory, nor the page's as an array. The wire gains two
  requests with a render's fields: `RenderWav`, answered with a render's form without the
  channels and a `Blob` of the WAV's bytes (`to_wav_bytes_with_cancellation`); and
  `ExportMidi`, answered with the export's counts — notes, tracks, and the native-only
  automation events the desktop's sentence reports — and a `Blob` of
  `export_native_project`'s bytes, made over the files the request carries. A failure is
  W4's `Failed`, its message the export's own error. `worker.js` posts the `Blob` in the
  message and transfers only the typed arrays' buffers. A render's request is W4's. **An
  export's carries the files of every instrument** (`evil_render::required_sources`), not
  of the tracks that sound alone, since the export loads a muted track's patch too
  (`evil-exports/src/native.rs:58`). The place is asked for before the request is gathered,
  in the same frame, so a long gathering cannot spend the gesture; the gathering frame is
  bounded as W4 bounds it.
- **Each file is made in a worker of its own, and stopping it ends the worker**, as W4's
  renders are (`evil-web/src/worker.rs:305`): nothing in the export need be asked to stop,
  and a worker that panics or traps is W4's `Stopped`, already a sentence. The next Play
  has a new worker.
- **The worker's memory has a maximum.** A dedicated worker lives in the page's process, so
  a worker that may grow to wasm's four gibibytes can take the page with it. The worker's
  wasm is linked with a maximum of `WORKER_MAXIMUM_MEBIBYTES` — 2048 until measured — over
  which an allocation fails, the worker ends, and W4's sentence is said. This holds for
  Play's renders too, which W4's estimate keeps under half of it. **So nothing about a
  project's size is asked before an export**: a project whose parts expand without end is
  stopped by the person or fails at the maximum.
- **The route into the application is its own.** `RenderElsewhere` gains
  `begin_file(request, FileMade::Midi | FileMade::Wav) -> Box<dyn FileHandle>`, whose
  `answer()` gives, once, `Ok(Made { file: HeldFile, .. })` — the file with its size, and
  the figures its sentence needs — or a `RenderError`; `cancel()` as a render's.
  `PreviewSound` and the held sounds are not touched. **The `Blob` stays with the handle
  until `answer()` gives it**: only then is it entered in the held files' table, and a
  handle cancelled or dropped with an answer unread lets it go; one so waiting is counted
  with the table's for the gate.
- **The held files' table becomes a table of `Blob`s** (a picked `File` is one) in a module
  both `files.rs` and `worker.rs` reach. It is not the table of held sounds, and
  `held::let_go_any` does not touch it. `SaveBody` gains `Held(HeldFile)`: a write is
  `write(blob)`, a download an object URL of the `Blob` itself. No `to_vec` and no
  `arrayBuffer()` on the path. The application lets a made file go through
  `FilesElsewhere::let_go` when its operation ends, however it ends. Two things outlive
  that, each holding its own reference and each counted with the table's for the gate:
  - **a write**, from the moment its body is given until it settles, so that one abandoned
    and still running has what it writes;
  - **the last download**: Firefox copies a `Blob` to download it (finding 16) and says
    nothing when it has, so the page keeps one — the last handed over — and its object URL,
    until the next held body is handed over to download, or the page is left. So a second
    large file is made while the first is still kept, and the row that measures memory
    makes two in turn.
- **An abandoned write of a made file keeps its body until it settles**, and refuses that
  file to a later one, as W5b-1's does; it refuses nothing else. A write that never
  settles keeps its body for the visit: that is not bounded, and it is rare enough to say
  so here and not to build against.
- **A made file's place is never the document's.** Its ending is its own, never
  `complete_the_save`: when its write settles or is abandoned the place is forgotten, and
  the document's name, place and unsaved state are as they were.
- **Three stages, and what each allows.**
  1. *Asked.* Refused while a render, a hand-over or a take is under way: "Rendering; stop
     it first." / "Recording; stop the take first." For a WAV, refused when too much, below.
     Playback of a sound already rendered is stopped, as Stop stops it. Where the page
     writes, the place is asked for in the command's frame — `Untitled.mid`, `Untitled.wav`
     or `Section.wav`, as the desktop offers, with the kind's type — and then the request is
     gathered. The stage lasts until the place has been chosen and looked at, which the
     machine's deadline bounds once it is chosen. Throughout it Play, Record and the file
     commands start nothing: "Choosing where NAME goes; finish that first."
  2. *Made.* "Exporting in the background…" or W4's "Rendering in the background…". Play's
     button reads CANCEL, and it and Space stop the work: "Export stopped." or W4's
     "Render stopped." Record and the file commands start nothing: "Exporting NAME; stop it
     or wait for it to finish." / "Rendering NAME; stop it or wait for it to finish." This
     is the page's one render, whatever document is open by then.
  3. *Written or downloaded*, from the moment the worker's answer is read: the comparison,
     its question if there is one, the write. Play and Record are the document's again; the
     file commands: "Writing NAME; wait for it to finish."
- **The place.** It answers as W5b-1's does — chosen, cancelled ("Nothing exported." /
  "Nothing rendered."), its name refused, the picker refused — and:
  - **A name that ends `.evil` or `.rmp`, in any case, is refused**: "NAME is a project's
    name; choose another." The page that opened a project holds no handle to compare with,
    so the name is what can be known.
  - It is not a file an abandoned write may still land on (W5b-1's look and sentence).
  - A look that fails or never answers: "Could not look at NAME: CAUSE." / "…: the browser
    did not answer."
  - **The page records the file's time and size when it is chosen and compares them when
    the body is given**, however long the making took: if they differ, W5b-1's Replace
    question, naming the file; No: "Nothing exported." / "Nothing rendered." A place whose
    file is not there to be read when it is chosen is recorded as absent, and a file there
    when the body is given is a change like any other.
  - **A refused picker turns the page to downloads only where the page is framed**, which
    the page asks of itself (`window.top` is not `window.self`) and not of the error's
    name: the sources disagree on which name means which. There, W5b-1's sentence, said
    before the stage's own, and the operation goes on as a download. Anywhere else a
    refusal — whatever its name, a picker already open among them — ends the operation and
    no more: "The browser would not ask where NAME goes; try again." This corrects W5b-1,
    which turned the visit on any refusal (`evil-web/src/files.rs:508`); its Save follows
    the same rule from this batch on.
  An operation that ends without writing says "NAME may have been left empty." only where a
  picker gave this place, its name was not refused, it was not an abandoned write's file,
  no write to it was abandoned, and no Replace question was answered No: those files were
  there before, or may yet be written.
- **Sentences.** Written: the desktop's "Exported N notes from T tracks to NAME." and
  "Rendered N notes from T tracks to NAME", each with the desktop's suffixes — the
  native-only automation notice for an export (`automation::midi_export_status`, built for
  the browser too), the render's for a WAV. Downloaded: "Downloading NAME: N notes from T
  tracks", with the same suffixes and no question, as ruled — handed to the browser is all
  the page knows. Failed in the worker: the
  desktop's "Could not export MIDI: CAUSE." / W4's sentence. A write that fails: "Could not
  write NAME: CAUSE." and the may-be-empty sentence. A write that outlives its deadline is
  abandoned as W5b-1's is: "Could not confirm that NAME was written: the write did not
  finish. Export it again, under another name." / "… Render it again, under another name."
  When it settles, W5b-1's two sentences with "write" for "save". `dirty`, the document's
  name, its place and its link are untouched throughout.
- **When a WAV may be rendered.** A function of its own, beside `renders_too_much`, which
  Play goes on asking unchanged: W4's estimate and, added to it, what the encoding holds
  beside the render — `WAV_BYTES_MEBIBYTES_A_MINUTE` × the range's minutes at 48 kHz, scaled
  by the sample rate as W4's terms are. The figure is 11 — sixteen bits, two channels —
  until the first run measures it. Over the worker's limit: "Too much to render in the
  browser build yet." A section is the transport's range as the desktop reads it
  (`transport.rs:17`).
- **A held body's deadline grows with its size**: 30 s, and one second more for each
  `WRITE_MEBIBYTES_A_SECOND` mebibytes of the body, rounded up.

*What is shown*

- `Shown::WavRenders` is split: `WavRenders` — Render WAV and Render section WAV, in the
  Project menu and the export row — and `StemsAndParts`, which stays left out with W5b-3's
  `LoadSoundFiles` and `RecoverRhythmFromWav`. `ImportMidi`, `ExportMidi`, `WavRenders` and
  `ExportRow` leave `LEFT_OUT_OF_THE_BROWSER`; the export row is shown without its two stems
  items. `RelinkMidi` stays left out. The help's "Desktop-only for now", the page's static
  copy (`evil-web/index.html:103`) and the probe's lists follow, held by the tests that hold
  them today.

**The seam**

- `pick` and `save` take a **kind** — project, MIDI, WAV — which gives the extensions a pick
  filters by and the picker's type and extension for a place.
- **For a place its own picker gave, the page records the file's time and size when it is
  chosen and compares them when the body is given**, wanting `Changed { name }` then if they
  differ; `replace()` writes. A kept place is looked at as W5b-1 looks at it.
- `SaveAnswer` tells a refusal on a framed page, which downloads, from any other, which
  ends the operation.
- `SaveBody::Held(HeldFile)`. `RenderElsewhere::begin_file`.

**The numbers this section states**

- **`IMPORT_LIMIT` is measured, as `OPEN_LIMIT` was**, over three shapes: MIDI files of
  256 KiB, 1 MiB, 4 MiB and 16 MiB of dense notes; of as many tracks as the size holds, a
  note each; and of a tempo change at every tick. The limit is the largest size at which all
  three have an adopting frame of at most 500 ms in Firefox on bob-ross, with wasm memory
  under 512 MiB over five imports **and a Save of the fifth**. If none is, the batch stops
  and reports.
  *(First run, 2026-12-03: dense notes and tempo changes pass at 4 MiB — 236 and 140 ms,
  301 MiB — and fail at 16 MiB. The tracks shape fails at every size: 10,922 tracks in
  256 KiB took 2.1 to 4.4 s, 2,730 took 953 ms, 682 took 267 ms. What bounds it is the
  count of tracks, so the import has two limits: `IMPORT_LIMIT` is 4 MiB, and a file whose
  header counts more than `IMPORT_TRACK_LIMIT` tracks — 512, or the largest of 256 and 128
  that is under the bound with margin — is refused before it is imported: "Could not
  import NAME: it has N tracks, more than the browser imports (512)." The desktop's import
  has neither limit. The Save of the fifth 4 MiB file held a frame 639 ms, which is
  printed and not bounded. A made file's Replace question says "chosen", not "saved
  here".)*
- **Frame time.** From Import to its adoption for `bach.mid`; from Export MIDI to its end
  for `bach`, and for the reused-pattern projects below until they fail or are stopped;
  from Render WAV to its end for `bach` and `one-track-at-the-limit`: no frame over 50 ms,
  measured as W4 measures it, but for the one adopting frame of an import, which the limit
  bounds and the row prints, and the frame that gathers a request, which is W4's.
- **The WAV's memory.** Through Render WAV, each to its end — `one-track-at-the-limit` cut
  to what the WAV's term admits; the longest muted section admitted; and the four tracks of
  chords as long as admitted: the application's wasm memory after it is where it was before,
  within the request it built and 1 MiB, and the worker's peak is within the limit, in both
  browsers. If a peak is not, `WAV_BYTES_MEBIBYTES_A_MINUTE` is raised to what was measured
  and a tenth, and the rows run again. **The browser's resident memory**, read as W4's rows
  read it, is printed through each, through the `Blob`'s making and posting, and through a
  second render at the limit begun while the first download is kept; if any of them ends
  the page on bob-ross, the WAV's term or the kept download is what changes, and the batch
  reports before it does.
- **`WORKER_MAXIMUM_MEBIBYTES`**: 2048 unless the first run finds that a worker filling it
  ends the page on bob-ross; then the largest of 1536 and 1280 that does not. What fills it
  is the gate's own request, made to allocate a mebibyte at a time and write every page of
  each until an allocation fails, and to say how far it got — W4's reserves and does not
  write — run with the application at its largest project and a download at the limit kept.
  The 20,000 × 20,000 export is a row about recovering, not this measurement. It is never under W4's limit and a quarter.
- **The bytes.** A WAV's `Blob` equals, byte for byte, the bytes `to_wav_bytes` makes from
  the same project rendered in place in the same browser; a MIDI's equals a file the native
  export made of the same fixture, kept beside it and held to it by a native test. W5a
  holds wasm to the desktop within one least significant bit for sound, and that is not
  measured again.
- **`WRITE_MEBIBYTES_A_SECOND`**: half the slower browser's measured rate of writing and
  closing the largest WAV the estimate allows.
- **The bundles.** `build_wasm.sh`'s budgets for the application's and the worker's wasm
  hold; the first run prints both sizes, and one over its budget is reported before
  anything is raised.

**Builds**

1. `files_elsewhere.rs`, `render_elsewhere.rs`: the seams above, and their fakes.
2. `app/files_elsewhere.rs` and neighbours: the two operations; the pending pick's kind; the
   leave-listener's word. The desktop's `import_midi_path` is split so that what it makes
   from bytes is one function both platforms call, and nothing the desktop says moves.
3. `platform.rs`: the WAV's estimate; what is shown.
4. `speech/files.rs`: every sentence above, each with a test.
5. `evil-render-worker`: `RenderWav`, `ExportMidi` and their answers in the wire, version 2,
   each with the gate's with-memory answer; `evil-exports` among its dependencies; its
   memory's maximum, in `build_wasm.sh`. `render_elsewhere.rs`'s gathering for an export.
6. `evil-web`: `worker.js`; the `Blob` table and the two things that outlive it; `files.rs`
   taking a kind and a held body, comparing when the body is given, and asking whether the
   page is framed; `worker.rs` reading a file's answer; the gate's stand-ins, an unframed
   refusal among them.
7. `chrome.rs`, `key_help.rs`, `speech.rs`, `index.html`: what is shown.

**What must not change**

- The desktop: `cargo test --workspace`, the native gate, and no diff in any sentence it says.
- W5b-1's rows, but for the lists of what is shown and `save-when-the-picker-refuses`, which
  gains the refusal that does not turn the visit.
- `evil-exports`, `evil-imports`, `evil-synth`, `evil-render`, `evil-project`: no code change.
  If one is needed it is reported before it is made, and `compat/` then runs on Iroh.

**Gate**

Native tests for every state, ending and sentence, with the fake seams.

The files group grows by these rows, each in both browsers unless it says otherwise. Where a
real picker cannot be driven the private file system stands in, as in W5b-1; a private file
exists, empty, from the moment it is chosen, as a picked one may, and **a row that says a
file was not written reads it and finds it empty**.

| row | holds |
|---|---|
| `import-a-midi-file` | `bach.mid` imported; the sentence; two tracks; plays; unsaved, and the page asks before it is left |
| `import-over-unsaved`, `import-then-edit`, `import-then-new` | Open's two looks; No's sentence; New ends it |
| `import-too-large`, `import-not-a-midi-name`, `import-not-midi`, `import-a-file-that-grew` | refused unread, twice; the desktop's sentence; the import's own words and limit |
| `import-then-save` | `bach.mid`, and a file at the limit: the first Save writes the project and says its link was not kept; the frame and memory at the limit printed |
| `open-then-import` | a chooser to open left pending, then Import: one pick, the later; then Export begun: a file chosen in the chooser goes nowhere and nothing is said |
| `export-midi` | by writing and by download, `bach`: the bytes equal the native export's; the name offered is `Untitled.mid`; `dirty`, name and place untouched, on a clean and on an unsaved document; a cancel; a project's name refused |
| `export-midi-says-what-stays` | a project with native-only automation: the notice, written and downloaded |
| `export-midi-of-what-cannot-be` | 20,000 notes × 20,000 parts: fails at the worker's maximum in W4's sentence, the page alive and its unsaved edit still there; sixteen melodic tracks: fails in the export's sentence; 20,000 notes in 100,000 parts too short to keep one: Space stops it if it has not ended in five seconds. Apart from a worker's reaping frame, whose cost is printed, the page's frames stay ordinary through each; Play works after each |
| `export-midi-large` | the most notes the export admits: written; its counts; frames and both memories printed |
| `export-midi-with-a-muted-patch` | a muted track whose instrument is a patch file the application holds: exported, equal to the native export's bytes |
| `export-then-save` | after an export and after a WAV, written: Save writes the project to the document's own place, or asks where if it has none; the made file is as it was made |
| `make-a-file-when-the-picker-refuses` | unframed: the sentence, nothing made, the next Save still asks for a place; framed: downloads, the refusal's sentence written before the stage's |
| `a-file-abandoned` | an export's and a WAV's write past the deadline: the sentence; that file refused for a later one and another made meanwhile; released, it lands whole and its body is let go |
| `render-wav` | by writing and by download, `bach`: the bytes equal the in-place bytes; the sentence; the page answers keys while it renders; Play works during the write (`write=slow`); a project's name refused |
| `render-section-wav` | the range's frames only |
| `render-wav-stopped` | Space, and the CANCEL button, during the render, and in the frame its answer arrives: W4's sentence, the file empty, the sentence; no `Blob` held after |
| `render-wav-then-play` | Play and Record while the place is asked for, and Record while it renders, start nothing; a Save during the write is refused in the write's sentence; New during the render and during the write lets it finish, its sentence unchanged |
| `render-wav-over-a-changed-file` | the file changed elsewhere while it rendered: the Replace question; No leaves it as the other left it and says nothing of empty |
| `render-wav-while-rendering`, `-while-playing`, `-during-a-take` | the refusals; playback stopped |
| `render-wav-too-much` | refused before a place is asked for, for a sounding project and for a long muted section; Play of `one-track-at-the-limit` still plays |
| `render-wav-at-the-limit` | the three renders above, to their ends, by download, and one again while the last is kept: the memories; one `Blob` held after each |
| `export-a-new-name` | a place whose file is not there when chosen: written, no question; and one made by another while the file was being made: the Replace question |
| `a-look-fails` | a chosen place whose look fails, and one whose look never answers: the sentence, the may-be-empty sentence, the operation over |
| `leaving-while-a-file-is-made` | a clean document, during a render and during a slow write: the page asks before it is left; after, it does not |
| `one-at-a-time-more` | each new operation against each other and against Open and Save, at each stage |
| `shown` | each newly shown command reached by Tab, named, and absent from the desktop-only list; Relink absent (D12's rows, in the matrix group) |

The bundle publishes the count of `Blob`s held: the table's, an unread answer's, the
writes' and the last download's.

Negative controls, each failing the row named: `export-marks-saved` fails `export-midi`;
`export-on-the-page` (the bytes are made in the command's frame) fails
`export-midi-large`; `wav-through-memory` (the worker answers with channels and
the application makes the WAV) fails `render-wav-at-the-limit`;
`import-adopts-without-looking-again` fails `import-then-edit`; `blob-kept` fails
`render-wav-stopped`; `written-without-comparing` fails `render-wav-over-a-changed-file`;
`leaves-without-asking` fails `leaving-while-a-file-is-made`.

The files group's deadline is raised to twice what its rows measure. The whole gate runs
once before the merge, the group while a row is worked on.

**What the first run may find**

- `IMPORT_LIMIT`; `WRITE_MEBIBYTES_A_SECOND`; `WAV_BYTES_MEBIBYTES_A_MINUTE`;
  `WORKER_MAXIMUM_MEBIBYTES`; the bundles' sizes.
- Whether a `Blob` posted from a worker arrives without a copy in each browser; the page's
  memory when Firefox downloads the largest, and how long that download takes.
- Which error a save picker gives while a chooser left open by Open or Import is still on
  the screen, and that it is one that does not turn the visit.
- For the sitting, since no driver reaches a picker or a headed download, **and before the
  batch lands**:
  - whether a file downloaded after more than five seconds of making arrives (finding 9
    measured a download with its activation expired, headless). If it does not, a made
    file that is to be downloaded is first offered in the question window — "NAME is
    ready. Download it?", focus on Yes — whose key is the gesture, and the batch builds
    that before it lands;
  - whether choosing an existing file in a picker empties it before anything is written;
    if it does, the refusals above come after the harm and the batch reports;
  - whether a picker's handle for a new name can be read before it is written.

**Leaves out**

Saving a project with its MIDI file, and Relink, by the ruling below. Stems and arrangement parts, Load
files…, Recover rhythm (W5b-3). A place kept between visits. A file's progress, beyond W4's
status. Removing the empty file a picker made when what was to fill it failed: the sentence
says it may be there. Knowing that a chosen file is the open project's own, beyond its name.
A bound on the bodies of abandoned writes that never settle.
`compat/` itself.

**What Jesse ruled (2026-12-03)**

1. **The browser does not save a project together with its MIDI file, and has no Relink.**
   This amends ruling 2 of 2026-12-01, which listed both for this batch. Export MIDI writes
   the MIDI file. Two places cannot be known to be in one directory, so a link the browser
   wrote would mean, to the desktop, a file that may be another; and the first such Save
   after an import would write over the file that was imported. `RelinkMidi` stays in
   `LEFT_OUT_OF_THE_BROWSER` with no batch to remove it, and W5b-1's two sentences about a
   link stand as they are.
2. An export or a WAV that is downloaded asks no kept-question, and says "Downloading
   NAME: …": the page cannot know that it arrived.
3. A refused picker turns the visit to downloads only where the page is framed, for Save
   too.
4. The render worker's memory has a maximum, 2 GiB unless measured lower, for Play's renders
   too.

**Landed 2026-12-04** as `59e00c6`, merged into `jesse` as `95e8dc2`. Built by an Opus
executor in a worktree of its own; reviewed in code mode by codex and deepseek (the product)
and gemini (the gate) over two rounds. The whole web gate ran once; the native gate passed on
the tree committed. **The sitting passed** (Jesse, 2026-12-04, unitemised), its three questions that no row
could answer among them: a new name is written with no false question, choosing an existing
file does not empty it before anything is written, and a file downloaded long after the key
that asked for it arrives.

What the building changed in this section:

- **Import has two limits**: 4 MiB, and 512 tracks counted from the file's `MTrk` chunks —
  not from its header, which the importer does not hold a file to, and through a RIFF
  wrapper. The sentence names no count: "Could not import NAME: it has more tracks than the
  browser imports (512)."
- **A refused picker on an unframed page turns the visit to downloads at the second refusal
  in a row**, so a page whose picker always refuses can still save; one chosen or cancelled
  between starts the count again.
- **A made file chosen over the open project's own file is refused** by the browser's
  same-entry question: "NAME is the open project's file; choose another." This was left out
  above and is built.
- **`WAV_BYTES_MEBIBYTES_A_MINUTE` is 31.2**, not 11: a quiet section's WAV peaks 352 MiB
  over Play, and Play's own estimate for silence is about half too low, which is filed and
  not this batch's. A sounding one-track WAV is admitted to about 9.6 minutes.
  `WORKER_MAXIMUM_MEBIBYTES` is 2048, filled to 2046 with the page alive in both browsers;
  `WRITE_MEBIBYTES_A_SECOND` is 300. A `Blob` posted from a worker is not copied; Firefox
  copies it to download it (1.4 GiB resident for 341 MiB).
- A made file's Replace question says "since it was chosen"; its abandoned write that lands
  says "The earlier write of NAME finished after all."
- The frame in which a worker at its maximum is ended is printed and not bounded: Chromium
  frees its memory on the page's thread.
- **The first batch's probe had broken a row.** `takesChoosers`, added after W5b-1's last
  whole run, kept Chromium's cancel from the page, so `windows-and-the-project-menu` failed
  on `jesse` from `aa3cbd8` until this batch; only the files group had been run again. A
  probe changed after a whole run is followed by a whole run.
- The desktop's import keeps the path it was given, which a first draft of this batch had
  rebuilt from its lossy text.

Left with an issue each: Play's silence estimate; the margin of `export-midi-large`'s frame
bound in Chromium on a loaded machine.

**The export-gate follow-up was verified 2026-12-07.** The production row keeps its 50 ms floor
and quarter-over-Play allowance. Its on-page control drops the floor and must cost a quarter more
than Play of the same project in the same run, so a control below 50 ms cannot pass merely by
fitting the production budget. In three Chromium runs the real export took 18 ms and the control
37–40 ms against a 27–29 ms bound; Firefox's control took 177 ms against 93 ms. Both targeted
rows held in all four runs, and the control failed for the frame-time reason in both browsers. The 200-parts
row now bounds every frame except the one that reaps its worker, whose cost it prints, matching
the memory-release exemption above.

### W5b-3a — Recover rhythm from WAV — DONE 2026-12-05

W5b-3 is three batches of their own, each small enough to settle alone: **W5b-3a, this one —
Recover rhythm from WAV; W5b-3b — track stems and arrangement parts as one zip; W5b-3c — Load
files… and the sound library.** The constraints under "W5b-3" below stand for b and c.
Written against `jesse` at `a29c53b`; file and line references are to that tree. Reviewed in
plan mode by codex, gemini and deepseek over two rounds and a last look by codex, answered in
`review/web-w5b3a/rebuttal-1.md` and `rebuttal-2.md`.

**What the desktop does, which does not change**

`recovery.rs`'s window: Choose WAV… (a path), a tempo that is detected or given, a grid, and
Create .evil draft…, which asks where the draft goes, runs `evil_imports::create_draft` on a
thread, and writes the project there. The window then shows the report and "Open recovered
draft", which is `open_project_path` with its discard question. No sentence of it changes.
**No shared crate changes**: `evil-imports` is used as it is, and the worker counts a
recording's frames with `hound`, the reader `evil-imports` itself decodes with and already in
the worker's tree.

**Who owns what**

- **The draft is an operation, and `FilesKeptElsewhere` owns it** — the picked recording, the
  handle of the draft being made, the draft made and parsed — as it owns an Open's and a made
  file's. The window owns only what it shows and edits: whether it is open, the tempo, the
  grid. Each frame the window is handed a view of the operation's state to draw, and returns
  at most one command — Choose, Create, Cancel, Open the draft, Closed — which the application
  carries out against its operations, its renders and its transport, where every refusal
  already lives. The window never touches a seam.
- So nothing of a draft is polled, said or changed while a question is open: it is polled
  where an Open is, in `poll_files`, which returns while a question is open.
- **The pick is the files' one pick**, of a kind of its own (`Reading::Recording`): begun again
  it replaces the one waiting; a Save, a file to be made or a draft that begins drops it; and
  a chooser that answers after the window has closed is let go unread. **A recording picked
  is never a document's**: it is judged before the look at what is unsaved
  (`files_elsewhere.rs`'s `decide_about`), asks no question and replaces nothing.

**What this section decides**

- **The recording never enters the application's memory.** Choose WAV… is a pick of
  `FileKind::Wav`; the operation keeps the `HeldFile` — its name and size — and nothing else.
  The draft is made in a render worker of its own, as every render is, which is handed the
  picked `File` itself (finding 6) and reads it there. The worker is ended when its answer is
  read, when it is cancelled, and when it stops by itself, which is W4's `Stopped` and its
  sentence; a later Play has a new worker.
- **The read is the worker's, bounded as an Open's is.** `worker.js` says `started`, then
  reads `file.slice(0, size + 1)` where `size` is what the page was told when the file was
  picked, and says `read` or `could-not-read`; `worker_conversation.rs` learns both words. A
  read that fails or is not `size` bytes long ends the draft: "Could not create the draft:
  NAME has changed or cannot be read; choose it again." One that has not answered within the
  machine's deadline and the size at `READ_MEBIBYTES_A_SECOND` — 5, a slow disk's, and not
  the write's rate — ends it: "Could not create the draft: NAME was not read in time." The
  wait for `started` is W4's, with W4's deadline and wake. So a file that has gone or become shorter is caught, and the read never takes
  more than the picked size and a byte, whatever the file has become. **Under Firefox, where
  a picked file is live (finding 20) and keeps the size it was picked with, a file grown or
  replaced by one at least as long is read to that size and drafted as whatever those bytes
  are** — a draft of another recording, or the decoder's own error. That is a waiver of
  W5b-3's "gone or changed" for this batch, stated for Jesse below. A `HeldFile` the page no longer holds
  answers the same sentence.
- **The wire** (version 3). `Request::Draft` names the file, the tempo, the grid and the
  limits, and its recording is handed to the worker's wasm beside it by `worker.js`; the
  gate's two draft routes make a `Blob` of their fixtures' bytes and go the same way.
  `Answer::Drafted` carries the project's text and the report's figures apart
  (`bpm`, `grid`, `note_count`, the quantization origin, the tempo candidates), split in the
  worker from the `RecoveryDraft` that `draft_from_bytes` returns, so the page parses a
  project and nothing else. The text travels as bytes, as everything on the wire does, and is
  dropped by the application once the project is parsed.
- **Three limits, each refused before the work it bounds.**
  - `RECOVER_LIMIT_BYTES`, on the picked size, by the application before anything is posted:
    "Could not recover a rhythm from NAME: it is larger than the browser recovers from
    (N MiB)."
  - `RECOVER_LIMIT_FRAMES`, by the worker from what `hound` reads of the header, before a
    sample is decoded — the decoding makes one `f32` a frame whatever the file's width and
    channels (`evil-imports/src/wav.rs:209`), so bytes do not bound it: "Could not create the
    draft: NAME is longer than the browser recovers from (N minutes at its rate)." A header
    `hound` cannot read is the decoder's own "invalid WAV: …".
  - `OPEN_LIMIT_BYTES`, by the worker on the project's text before it is answered: "Could not
    create the draft: it is larger than the browser opens (19 MiB)." The worker's check is
    the guard; the page makes none of its own, since a message is the page's before it can be
    measured.
  The two the worker holds are named in the request, so a row can shrink them.
  A name that does not end `.wav`, whatever its letters' case, is refused unread: "Could not
  recover a rhythm from NAME: it is not a .wav file." **A pick refused by its name or its size
  is let go, and the recording chosen before, its report and its draft stay as they were. A
  recording accepted replaces them, and a draft of it that fails leaves none.**
- **The seam.** `RenderElsewhere` gains
  `begin_draft(&mut self, recording: &HeldFile, beats_per_minute: Option<f64>, grid: u8) ->
  Box<dyn DraftHandle>`, whose `answer()` gives `Option<Result<Drafted, RenderError>>` and which
  has `cancel()`, which takes its listeners off as a render's does. `Drafted` holds the
  project's text and the figures. `()` answers a failure; the fake in the test harness, and
  the gate's renderer in place, make the draft in this process with `draft_from_bytes`.
  Beginning a draft does not let the recording go.
- **The window's second road**, where `Platform::keeps_files_elsewhere()`:
  - Choose WAV… begins the pick: "Chose NAME." when it is given; a cancelled chooser says
    "Nothing chosen." where the browser tells of it. A recording accepted lets go of the one
    before and clears its report and its draft.
  - The button reads **Create draft**, and begins the draft: "Analyzing the audio and creating
    the draft…". Beginning one clears the report and draft before it. **While it is made the
    button reads Cancel, and Choose WAV…, the checkbox, the tempo and the grid are
    disabled**, so what is shown is what is being drafted. Cancel: "Draft cancelled."
    Create draft is refused during a take — "Recording; stop the take first." — and stops a
    sound that is playing and lets go of it, as a file to be made does.
  - Made: the desktop's "Draft created: N notes at B beats per minute; Open recovered draft
    opens it." and its report line. Failed: the desktop's "Could not create the draft: CAUSE"
    with `evil_imports`' own causes, whatever they are for the recording — this section
    promises none of them for silence, where the analyzer's answer is filed as wrong.
  - **Open recovered draft adopts the draft as a document that has never been saved**: the
    discard question first if anything is unsaved (No: "Kept the unsaved changes; nothing
    opened."), then the project under the draft's own name ("NAME recovery"), no kept place,
    **unsaved** — on the desktop the draft is a file and opens saved; here nothing holds it but
    the page, so leaving asks. "Opened NAME recovery, 1 track." The project was parsed in the
    frame that read the answer. Adopting is refused during a take, in the take's sentence. The window stays open with its report; a second press adopts
    it again, through the same question.
  - Closing the window cancels a draft being made and lets go of the recording, the report
    and the draft.
- **One at a time, by W5b-2's rules for a file being made in a worker.** While a draft is made
  (`Operation::Draft`), Record, Save, Save As, Export and the renders start nothing —
  "Creating the draft; cancel it or wait for it to finish." **Play's button reads CANCEL and
  cancels it, and Space cancels it where Space is the transport's** (`keys.rs`'s
  `space_is_free`); with focus on a control in the window, Space is that control's, and the
  window's Cancel is the one to press. A draft is not begun while another operation is under
  way or a render is being made, in that one's sentence. **New is allowed**: the draft
  belongs to no document, and New's question only delays its answer's being read. **Open and
  Import may begin their pick, and a file picked waits for the draft to end or be cancelled**,
  as one picked while a file is made waits in W5b-2. **Adopting is not an operation**: it is refused while one is under way, in that one's
  sentence.
- **Leaving the page** while a draft is made, or with one made and not adopted, asks nothing.
- **The window is a surface like the others in the browser**: not movable where windows are
  not (`Shown::MovingWindows`), disabled behind the question window, its controls named and in
  the frame's tree, each state announced once. Today it is neither (`recovery.rs:39`).
- **What is shown.** `Shown::RecoverRhythmFromWav` leaves `LEFT_OUT_OF_THE_BROWSER`; the help,
  `index.html` and the probe's lists follow.

**The numbers**

- **The two limits are measured together, over the shapes that meet each.**
  `RECOVER_LIMIT_BYTES` is the largest of 64, 128 and 256 MiB and `RECOVER_LIMIT_FRAMES` the
  most of 30, 60 and 120 minutes at 48 kHz such that each of these is drafted with the
  browser's resident memory growing by under 1024 MiB at its peak, in both browsers on
  bob-ross — read as W5b-2's rows read it, so the script's buffer, the copy the worker's wasm
  takes of it (`entry.rs:49`) and the decoded frames are all in it: noise as 8-bit mono at the
  frames' limit or the bytes', whichever it meets first; noise as 16-bit stereo and as 32-bit
  stereo at the bytes' limit. **And** with each one's project text within `OPEN_LIMIT_BYTES`,
  **and** the frame that reads its answer within 500 ms. If 64 MiB and 30 minutes do not, the
  batch stops and reports.
- **Frames.** From Create draft to its answer for `pulse.wav` and for those three shapes: no
  frame over 50 ms beside the one that reads the answer.
- **The application's memory does not grow by the recording**: for clicks as 16-bit stereo at
  the bytes' limit, whose project is small, the application's wasm memory after the draft is
  read is within 1 MiB of what it was before the recording was chosen.
- **How long a draft may take** is not bounded: it is cancelled by the person. The time at the
  limit is printed.

**Builds**

1. `render_elsewhere.rs`: `begin_draft`, `DraftHandle`, `Drafted`; `()`; the fake.
2. `app/files_elsewhere.rs` and a module beside `making.rs`: `Operation::Draft`, the pick's
   kind, the commands, the refusals, the adoption (`Adoption::Drafted`); `speech/files.rs`.
3. `recovery.rs`: the second road's drawing from a view, the command it returns, its
   movability and its disabling; the desktop's road as it is.
4. `evil-render-worker`: the wire's version 3 and its tests; the frames' and the text's
   limits in `work.rs`, with `hound` named among its dependencies; `worker.js`'s read and its
   words; `worker_conversation.rs`: the two words and the read's deadline, with native tests;
   `evil-web/src/worker.rs`: `begin_draft`; `gate.rs`: the two draft routes through a `Blob`,
   `RendersInPlace`'s `begin_draft`, a stand-in that makes the worker's read fail, one that
   makes it short and one that holds it, and the limits a row may shrink.
5. `platform.rs`, `chrome.rs`, the help, `index.html`, the lists.
6. The gate's rows and controls.

**Gate**

Rows, in a group of their own (`recover`), each in both browsers:

| row | what it shows |
|---|---|
| `recover-pulse` | `pulse.wav` chosen, drafted at 120 and 1/16: the project equals the expected draft's; the sentences; Open recovered draft adopts it, unsaved, the page asks before it is left, it plays |
| `recover-detects-tempo` | the same with the tempo detected: the report's figures |
| `recover-asks-before-adopting` | with an unsaved document: the question; No keeps it; Yes adopts; a draft's answer arriving while the question is open is said after it closes |
| `recover-refused-when-picked` | a file over the bytes; `take.mp3`: each its sentence, the recording and draft from before still there and still opened by the button; `TAKE.WAV` accepted; a recording chosen with the document unsaved asks nothing |
| `recover-refused-by-the-worker` | with the limits shrunk: a WAV over the frames, as 8-bit mono and as extensible-format stereo; a draft whose text is over its limit; bytes that are no WAV; a header that claims more than the file holds — each its sentence, no draft to open |
| `recover-cancelled` | the window's Cancel, Play's button, Space with focus on the roll, and closing the window each end the draft and its worker; Play works after; the held count |
| `recover-file-gone` | the worker's read made to fail, to come up short, and to be held past the deadline: the sentence each time; and a pick whose file is larger than the size it was picked with: `read` says how many bytes were read, the picked size and no more |
| `recover-one-at-a-time` | Record, Save and Export during a draft, each refused in the sentence; Choose WAV… and the checkbox disabled; a draft during a Save, a render and a take, refused in theirs; a draft begun while a sound plays stops it; New during a draft lets it finish; a project picked by Open during a draft opens when it ends; adopting during a Save and during a take refused |
| `recover-again` | a second recording chosen after a draft: the first's report and draft are gone; a draft that fails leaves no draft to open |
| `recover-at-the-limit` | the three shapes and the clicks, each made by the row's script as a `Blob` and given through the pick's stand-in, never by the application: frames, the resident peak, the application's memory, the time, the adopting frame |
| `recover-by-keyboard` | the window walked by Tab alone, every control named, the question keeping focus from it |

Negative controls, each with the row it must fail: `draft-through-memory` (the recording read
into the application) — `recover-at-the-limit`; `draft-adopts-saved` — `recover-pulse`;
`draft-adopts-without-asking` — `recover-asks-before-adopting`; `draft-not-cancelled` (Cancel
leaves the worker running) — `recover-cancelled`; `draft-read-unbounded` (the worker reads the
file whole whatever its size) — `recover-file-gone`; `draft-limits-unheld` (the worker ignores
the frames' and the text's limits) — `recover-refused-by-the-worker`.
The page rows' lists change with what is shown. Native tests through the fakes hold every
sentence, refusal and command above.

**What the first run may find**

- The two limits, and how long the recording at the limit takes.
- Whether a posted `File`'s `slice` read in a module worker holds anything of the page's.

**Leaves out**

Stems, parts and the zip (W5b-3b). Load files… and the sound library (W5b-3c). Writing the
draft anywhere: it is a document, saved by Save. Any format but WAV. Telling a recording
grown or replaced by one as long under Firefox. The analyzer's answer for silence, which
is the desktop's too and is filed.

**What Jesse ruled (2026-12-04)**

- The browser's draft opens **unsaved** and is never written by Recover itself; Save writes it.
- While a draft is made, the file commands and Record are refused and Play's button cancels
  it, as while a WAV is rendered.
- In Firefox, a recording that grows or is swapped for one at least as long between choosing
  and drafting is not noticed: the draft is of whatever is there. One that has gone or
  shrunk is refused. Chromium refuses any change.
- A draft made and not yet opened is lost when the page is left, and the page does not ask:
  the recording is still on the disk, and the question's words are about the document.
- W5b-3 becomes three batches: a, b, c as named at the top.

**Landed 2026-12-05** as `2ae2d93`, merged into `jesse` as `0a642e2`. Built by an Opus
executor in a worktree of its own; reviewed in code mode by codex and deepseek (the product)
and gemini (the gate), then by codex over the whole, two rounds. The whole web gate ran once
(66 negative controls) and the native gate passed on the tree committed. **The sitting
passed** (Jesse, 2026-12-05, unitemised; `review/web-w5b3a/w5b3a-sitting.md`).

What the building changed in this section:

- The limits are the lowest step: 64 MiB, and 30 minutes of frames at 48 kHz. 128 MiB of
  8-bit mono grew the browser by 1299 MiB and 60 minutes trapped the worker. No file within
  the bytes' limit reaches the frames' limit (a byte a frame at the least), so the worker's
  refusal by frames is a second guard, met only with the limits shrunk by the gate.
- A recording's pick is judged the frame it answers, never queued behind an Open or a Save:
  queued, it was let go with a replaced document, or kept past a closed window.
- A file that is not a WAV inside is refused in the decoder's own words, not "invalid WAV".
- Space cancels with no control focused: while a window is open the roll hears no keys.
- Focus is given back after a question once every window of the frame is drawn; before, a
  window drawn after the question lost its button to the roll. This is every question's.
- The gate's group is `recover`: eleven rows and six controls. Every WAV a row makes is read
  back from its own header, after the clicks at the limit were found written as mono.

### W5b-3b — Track stems and arrangement parts as one zip — DONE 2026-12-06

The second of W5b-3's three batches. Everything
above in W5b's section stands, and the Landed records of W5b-1, W5b-2 and W5b-3a. Written
against `jesse` at `3b610a2`; file and line references are to that tree. The constraints
written under "W5b-3b and W5b-3c" stand except the three this section amends, each said where
it is amended. Reviewed in plan mode by codex, gemini and deepseek over three rounds and a last look
by codex, answered in `review/web-w5b3b/rebuttal-1.md` to `rebuttal-4.md`; the amendment by
all three and then by codex and deepseek, answered in `rebuttal-5.md` to `rebuttal-7.md`;
what the build's first step then found is in the section's last record of the runs.

**Amended 2026-12-05 after the first run**, which stopped the batch as decision 3 said it
would: a zip held as a `Blob` made from the worker's memory is resident in both browsers, and
the bytes' limit on that road is 256 MiB. A second run measured the zip written by the worker
to a file of the origin's private file system instead, and it passes at 3 GiB in both. Jesse
ruled for that road (ruling 5) and for a refusal where the browser keeps no such files
(ruling 6). What the two runs measured is in "What the first run found"; the section as it
was settled before them is `review/web-w5b3b/settled-1.md`.

**What the desktop does, which does not change**

Project › Track stems… and Arrangement parts… (`app/files.rs:572`, `:598`) plan the batch with
`evil_render::stem_export_plan` / `part_export_plan`, ask for a folder, and render one WAV a
track or a part that has notes into it, one render job after another over one
`RenderSnapshot::with_scopes`. The names are `evil_render::stem_file_name` and
`part_file_name`. No sentence of the desktop's changes, and **no shared crate changes**: the
plan, the names, the scopes and the scoped render are used as they are.

**What the browser does**

The same two commands, shown in the Project menu and the Export row, each making **one zip**
that is written to a chosen place or downloaded, exactly as W5b-2's WAV is.

**Who owns what**

- **The zip is a made file.** `FileToMake` gains `StemsZip` and `PartsZip`; `FileKind` gains
  `Zip` (`.zip`, `application/zip`); the offered names are `Stems.zip` and `Parts.zip`.
  Everything `making.rs` does for a WAV it does for a zip unchanged: the place asked for in the
  command's frame, the three stages and what each allows, the comparison with what the place
  held, the open project's own file refused, the download, **and every ending once a place
  is chosen saying that the place may have been left empty where W5b-2's does**: a stop, a
  refusal by the worker and a failure all end through `making.rs`'s one ending. Nothing of
  the zip enters the application. What the command orders rides in `FileMade::Zip(ZipOrder {
  batch, modified, limit_bytes, limit_entries })`, a small `Copy` value kept by the
  operation from the command's frame and handed to `begin_file` with the request; the
  seam's shape is otherwise W5b-2's.
- **One worker makes the whole zip, and plans it.** The request names the project, its files,
  which of the two batches it is, the time, and the limits. The worker makes the plan with
  `stem_export_plan` or `part_export_plan`, names the entries with `evil-render`'s names,
  resolves one snapshot over the planned scopes as the desktop does, and for each entry in
  order renders the scope, encodes the WAV as W5b-2's worker does, computes its CRC-32, and
  hands the bytes on. **The zip is a file of the origin's private file system, written by
  the worker as it goes** and never held in memory: the first run found a `Blob` made from a
  worker's memory resident in both browsers at every size, so a zip of `Blob`s is bounded by
  memory at 256 MiB, and a file is not. The worker's answer carries the figures and no
  body; the page then takes the file (`getFile()`, a `Blob` the disk backs) and that is the
  made file's body, written to the place or downloaded as a WAV's is. **This amends two
  constraints.** That the page assembles the zip
  from parts each worker made: one worker resolves the project once, the conversation stays
  one request and one answer, and the page's side is W5b-2's with a new kind; the
  constraint's reason — no entry copied twice, the CRC in wasm — is
  kept, and its `Blob` of `Blob`s is given up for what was measured. And that the application plans: `part_export_plan` reads every part's pattern for
  notes, which over twenty thousand parts of a long pattern is seconds on the page's thread,
  in the frame that must ask for the place; in the worker it costs the page nothing. So no
  name crosses the wire, and the worker's names are `evil-render`'s by construction.
- **An entry leaves the worker's memory as it is made.** `work.rs` writes the archive in
  order to a sink it is given, which takes bytes and may refuse them: each entry's local
  header, then its bytes, then at the end the directory. `entry.rs`'s sink is the private
  file's sync access handle (`createSyncAccessHandle`, which a dedicated module worker has
  in both browsers); the native tests' sink concatenates. The worker never holds two
  entries' bytes. **The sink counts what each write returns**: at the store's limit Firefox
  writes short without throwing and Chromium returns a count that is no count at all, so a
  write that returns anything but the bytes it was given is the store full, and the batch
  is refused; so is a `QuotaExceededError` thrown by the handle's making, a write, the
  flush or the close. Any other error there is a failure. The file is cut to nothing before
  the first write, and the handle is closed on every road out of the batch, by a guard:
  dropping it in Rust does not close it. It is flushed and closed before the worker answers.
- **The private file is `evil-web`'s to name, to guard and to remove, and nothing of it
  crosses the seam**: `midi-evil` orders a zip and is answered with a body, as for a WAV.
  When `evil-web` begins the file it makes a name from `crypto.randomUUID()` in one
  directory of the private file system kept for made zips, **takes a lock of that name (the
  Web Locks API) before the file exists and before the request is posted**, and puts the
  name in the wire's request. The lock is held until the file is removed, and the browser
  lets it go if the page goes. **The page takes the file only after the worker has
  answered**, and nothing writes to it afterwards: in Chromium a file written after
  `getFile()` cannot be read through what was taken. A take that is refused, or whose size
  is not the answer's count of the archive's bytes, is a failure in a sentence, ended
  through `making.rs`'s one ending like any other.
- **When the file is removed.** When the batch ends any way but made: at once, and since a
  stopped worker's handle is not free for some two seconds in Chromium, tried again over
  the next five and then at each later made file's beginning. When a write of it to a chosen place
  has settled, well or badly — **an abandoned write's too, only once that write has
  settled**, the abandoned record carrying the private name. **And a download's no sooner
  than an hour after it was handed to the browser**: removing the file takes the bytes
  from under a download still being read, which letting a `Blob` of memory go does not, and
  the browser says nothing when it has finished. An hour is 3 GiB at under a mebibyte a
  second; a download paused, or left at the browser's own question of where to save, for
  longer than that is lost, and that is said under Leaves out. **Before the download is
  handed over, and while the lock is held, the page writes an empty file beside the zip,
  of the zip's name and a mark, and waits for it**: its time of change is the handing
  over's, and a download whose mark cannot be written is not handed over and fails in a
  sentence, the zip removed. A downloaded zip's file therefore outlives
  `held_files.rs`'s letting go, which only forgets the `Blob`; files past their hour
  are removed with their marks, and the removal awaited, before a later made file's request
  is posted. A file on disk costs no memory, so the wait costs room alone, and a zip that
  finds the store full inside that hour is refused in the room's sentence.
- **At start the page sweeps the directory**: a worker ended mid-write, or a page closed,
  leaves its file behind. A file whose lock can be had at once (`ifAvailable`) — another
  tab's, still held, is left — is removed **at once if it has no mark**, being a batch
  never finished or a body never handed over, since a lock is taken before its file
  exists; and **with a mark, once the mark is an hour old**, so a download begun before a
  reload is not cut short. A removal that fails is left for the next sweep and said
  nowhere.
- **The zip's writing is the worker crate's**, a module of its own (`zip.rs`) that knows the
  format and nothing of rendering or of where the bytes go: given names, sizes, CRCs and a
  time, it returns each entry's local header and the central directory with its end record,
  as bytes.
- **The request's files are those of every track, muted or not, and of no instrument no track
  uses**: a gathering of its own beside `gather` (which leaves a muted track's out, though a
  stem unmutes it) and `gather_every_instrument` (which sends an instrument nothing plays).
  The first run confirmed `RenderSnapshot::with_scopes` resolves no more than its scopes'
  tracks, and that a muted track's stem needs its patch. A track with neither a direct
  note nor a part is left out for stems, and a track without a part for parts, as the
  desktop's snapshot never asks for theirs; a track whose parts all lack notes is gathered
  though the plan will skip it, since telling them apart reads the patterns.

**What this section decides**

1. **The format is the plainest zip**: stored; no data descriptor, since each entry's CRC and
   size are known before its header is written; no zip64; names ASCII, so no UTF-8 flag;
   `evil-render`'s names are ASCII by construction (`ascii_slug`), and `zip.rs` refuses a name
   that is not, or longer than 65,535 bytes, and more than 65,535 entries, whatever it is
   asked; version needed 1.0; made by MS-DOS with no external attributes, so an extractor on Unix
   gives its own default permissions. Every entry carries one time, **the command's local
   time, read in the command's frame** through the files' seam (`local_time`, which the
   fakes fix), kept by the operation and carried in the request as the DOS date and time,
   the year held within 1980 to 2107 and the month and day never zero.
2. **Every count of bytes and every offset is a `u64`, added with a check**, in the estimate,
   the worker's count and `zip.rs`: a `usize` is 32 bits where this runs and 64 where its
   native tests do. A native test gives `zip.rs` sizes past `u32::MAX`. An archive of more
   than 4 GiB less one byte is refused by `zip.rs` whatever the limits given it.
3. **Two limits of the browser's own, both below the format's, both measured**:
   - `ZIP_LIMIT_BYTES` is **3 GiB**, the largest candidate tried, at which the whole
     browser's resident memory grew by less than 1024 MiB in both browsers over the worst
     the feature reaches: the worker rendering the costliest entry the worker's bound of
     decision 5 admits, after the entries before it were written; the file then copied to a
     place, and downloaded. On this road the growth is that one render's, about 615 MiB at
     every size, and the copy and the download add under 50. A zip is 11 MiB a track-minute
     at 48 kHz, so 3 GiB is about 279 track-minutes of stems. **The bound holds where the
     private file system is on disk**: a normal window. It is not promised in a Chromium
     incognito window, which keeps those files in memory and cannot be told from a normal
     one (decision 11).
   - `ZIP_LIMIT_ENTRIES` is **5,000**: the largest of 1,000, 5,000 and 20,000 at which a
     batch of that many one-note parts stayed within the same memory bound **and** the
     worker's work that is not rendering — `scoped_project` clones and validates the
     project for every scope — stayed under ten minutes on a project of `OPEN_LIMIT_BYTES`,
     both browsers, in the worse of two shapes (each part a pattern of its own). At 20,000
     Chromium grew by 1,218 MiB and Firefox's work apart from rendering took 643 s.
4. **What the page still holds from before.** A file of the private file system held for a
   download or by an unsettled write costs no resident memory (under 25 MiB measured), so a
   zip held from before costs a later command nothing. A WAV's `Blob` does: the largest WAV
   W5b-2 admits, kept as the last download, cost 225 MiB in Chromium and 433 in Firefox,
   and an unsettled write of that size cost Chromium more, which beside a zip's 615 is over
   the bound. So two things are built, and no more: **the last download is let go when a
   made file's worker begins**, a whole command after it was handed over, as it is now let
   go when the next download is handed over — letting a `Blob` of memory go takes nothing
   from a download the browser has begun, which holds the bytes itself; and **a zip is
   refused while an earlier write of a body held in memory is unsettled**, before the
   place, in a sentence of its own, "Still writing NAME from before." An earlier zip's
   unsettled write refuses nothing: its body is on disk. Each has a row and a control.
5. **The worker's memory is one entry's at a time, and judged before the place by the
   costliest**, by a function of the zip's own in `platform.rs` with the WAV's estimate's
   terms — `estimated_wav_mebibytes` itself is not changed and what a WAV is refused at does
   not move: one track rendered alone, muted or not, from the song's start to a tick. A
   scoped render works from the song's start whatever it returns — a part is rendered at
   its place and cropped. For stems the tick is each track's bound; for parts, each part's
   own. **A bound reads each note once and each part without its pattern**: a part's is the
   sum of its start, its length and its pattern's longest note — a note may begin at the
   part's last tick and ring its whole length past it — the longest found once a pattern,
   never once a part; a track's is the later of its last direct
   note's end and its parts' bounds. **The whole of what the page does before the place is
   linear** in the notes, the parts and the tempo changes, but for a sort: the project's
   timing is prepared once a command, never once a part, and ticks are turned to minutes
   against it in order. Any entry over the worker's
   bound refuses the batch, "Too much to render in the browser build yet.", before the
   place. The request's
   bytes are known only once it is gathered, after the place is asked for, and are judged
   then, as a WAV's are: that refusal may follow the place. The first run showed the worker's
   peak over a batch is the costliest single entry's and within its estimate, for stems and
   for parts and for a short part late in a long song — but for batches of a mebibyte or
   two, which the module's own base exceeds: the zip's function carries a constant term of
   2 MiB. The estimate is generous as a WAV's is (the entry at the WAV's bound peaked at
   552 MiB against 1,023 estimated). **A zip's bound on an entry's estimate is 768 MiB,
   under the WAV's 1,024**: Firefox does not give back its copy of a WAV let go as the
   zip's worker begins, and the largest WAV downloaded and then a zip grew it by 1,057 MiB
   at 1,024, 1,003 at 896 and 952 at 768. So a stem is refused from about seven minutes of
   its track, where the track's WAV alone is made to about nine and a half.
   **The events an entry expands to are bounded too**, which the WAV's estimate does not
   do: resolving a scope lays every part's pattern out, once for each time the part repeats
   it, notes and controllers and bends and aftertouch and automation alike, whether the
   synthesis renders them or not. Ten thousand overlapping parts of a ten-thousand-note
   pattern are a hundred million notes in a short song, and so is one part of a minute
   repeating a pattern of one tick. Before the place, each entry's events are counted
   without laying them out: for a part, the times it repeats its pattern, the last partial
   one counted whole, by the pattern's count of every kind of event `expand_part` lays out,
   found once a pattern; for a stem, its track's direct events and the sum of its parts'.
   The count is **the scope's own**: a parts batch is judged by its costliest part, never
   by a track's sum, which no part's render lays out. A batch with an entry over
   `ZIP_LIMIT_EVENTS` is refused in the worker's-bound sentence. The number is **five
   million**, the largest of one, five and twenty million at which a muted track of that
   many events in a one-minute song kept the worker within its bound, for notes (386 MiB
   of the worker's memory; 1,538 at twenty million) and for controllers (291; 1,026).
   **And the tempo map's cost is bounded**, which is time and not memory: a render turns
   each tempo change to seconds by walking the map from its start, the square of the
   changes, once for every entry — a hundred thousand changes are 25 s a render in
   Firefox, and five thousand entries of them a day and a half — and it turns every note's
   two ends and every other event to seconds by the same walk. The work is counted in
   steps of the walk: the project's tempo changes, times the sum of the entries as the page
   counts them by the changes and of twice the events of every entry, which decision 5's
   count already has. A batch over `ZIP_LIMIT_TEMPO_WORK`, 5 × 10^10 steps — about two
   minutes of Firefox's — is refused before the place in the same sentence: 38 stems of few
   notes over thirty-six thousand changes pass, and five thousand parts over three
   thousand. That the walk is quadratic for Play and a WAV
   and the desktop too is a shared crate's to mend, and filed. That Play and a WAV lack the same bound for a sounding track
   is filed, not built here.
6. **The archive's bytes are judged twice.** Before the place, by an estimate that reads no
   note of a pattern: a stem as the minutes from the song's start to its track's bound of
   decision 5, a part as the minutes of its own length, through the tempo map as `minutes_to` goes, at the
   project's rate, sixteen bits and two channels, with the headers. It counts a track or a
   part without notes, which the worker will skip, so it can refuse a batch that would have
   fit: accepted, since reading the notes is what the page must not do. And by the worker,
   exactly: after each entry is made, the bytes so far and the directory to come are
   counted, and the batch is refused the moment it cannot fit; a tail's length is known only
   once it has rung out. **This amends the constraint** that the decision is made in bytes
   before anything is rendered. The entries are judged the same two ways: the tracks, or the
   parts, counted before the place, and the plan's own entries counted by the worker. The
   page's count takes in what the worker will skip, as its bytes do, and the sentence is
   true of either count: it names the tracks or the parts, never the files.
7. **Nothing to export.** A project in which no track has a direct note or a part — or,
   for parts, no track has a part — says the
   desktop's sentence and asks for no place; no pattern is read to say it. Anything else is
   the worker's plan to find, after the place — a project whose parts all lack notes: the same sentence, and W5b-2's words if the place may have
   been left empty. **A take under way refuses the command, as it refuses a WAV in the
   browser**; the desktop finishes the take once the folder is chosen, and the browser does
   not follow it, since every made file here refuses a take the same way.
8. **What is said.** "Rendering in the background…" as a WAV says. At the end: "Rendered N
   track stems to NAME." / "Rendered N arrangement parts to NAME.", or "Downloading NAME: N
   track stems." in W5b-2's form, each with ", skipped M with no notes" when any were, and
   with what the renders left out — the counts a WAV's sentence carries, summed over the
   entries. N, M and the sums come back in the answer's figures. Stopped: "Render stopped."
   **A refusal is not a failure**: `FileHandle::answer`'s error becomes a type of two cases,
   and `making.rs` says a refusal's own sentence without the failure's prefix; a WAV's and a
   MIDI file's sentences are unchanged. The refusals: "Too much to render in the browser
   build yet."; "The stems would make a zip larger than the browser makes (N MiB)." and the
   same of parts; "More than N tracks; the browser's zip does not hold them." and the same of parts; "Not enough room in the
   browser's storage to make the zip."; "This window keeps no storage to make a zip in; a
   normal window does."; "Still writing NAME from before."; the desktop's
   nothing-to-export sentence. A project that cannot be resolved fails in the render's own
   sentence, which names the source. An entry whose render fails ends the batch in that
   sentence with the entry's name before it, put there by the worker. No progress is said
   between entries: the transport's button reads CANCEL throughout.
9. **The write's deadline is a zip's own, and the write is given the file whole.** The page
   writes the body with `write` given the `Blob` itself, as W5b-2's does, never a stream
   piped: piped, Chromium held a gibibyte of it. Copying a file so, Firefox is the slower
   at about 220 MiB a second on this machine's disk. But the place is the person's to
   choose, and a deadline passed abandons a write that was only slow, after a batch that may
   have taken many minutes: the zip's rate is **5 MiB a second**, a removable drive's, so
   3 GiB has a little over ten minutes beyond the machine's. A write slower than that is
   abandoned as W5b-2's is. A file is one file however many entries it holds: no term for
   entries. A native test settles a zip's write after a WAV's deadline for its size and
   within the zip's, and it is written.
10. **The limits reach the gate by named stand-ins**, as the draft's did: the query's
    `zip-limit-bytes` and `zip-limit-entries` change what the application judges by and what
    it puts in the request; `zip-worker-limit-bytes` and `zip-worker-limit-entries` change
    the request alone, so the worker refuses what the application passed.
    `zip-store-limit-bytes` makes the gate's sink write short after that many bytes, as a
    full store does, `zip-store-throws` makes it throw a `QuotaExceededError` there
    instead, and `zip-no-store` makes the private file system refuse as a Firefox
    private window's does. Only the gate's build reads them.
11. **Where there is no room, or no store.** Whether the private file system can be had is
    asked once at start, with the sweep, and remembered: a Firefox private window refuses
    it outright. A zip command there says so before the place and asks for none; a command
    given before the answer is in goes on, and the worker, refused the file, refuses the
    batch after the place. Room is the worker's to find and never the page's, which cannot
    wait for an answer in the frame that must ask for the place: a write that comes back
    short, or throws for quota, refuses the batch wherever it happens. Nothing is asked of
    the store's estimate first: its quota is not the truth in either browser, and the
    page's estimate of the archive counts what the worker will skip, so a refusal by it
    could be false. A full store may therefore be found late in a long batch: accepted.
    The refusal follows the place, as the request's bytes do. A Chromium incognito window
    is not told apart: its store is memory, of a little under a gibibyte, so a zip there is
    made if it fits and refused for room if it does not, and the memory bound of decision 3
    is not promised.

**The numbers**

- `ZIP_LIMIT_BYTES` 3 GiB; `ZIP_LIMIT_ENTRIES` 5,000; the zip's write rate 5 MiB a second;
  the zip's worker estimate's constant term 2 MiB; a download's file kept an hour;
  `ZIP_LIMIT_EVENTS` five million; `ZIP_LIMIT_TEMPO_WORK` 5 × 10^10; a zip's bound on an
  entry's estimate 768 MiB; a failed removal tried again for five seconds.
- The estimate's bytes a minute of an entry: 48,000 × 4 × 60 at 48 kHz, scaled by the
  project's rate; no allowance for a tail, which the worker's count covers.
- Wire version 4: `Request::RenderZip { project_text, files, batch: Stems | Parts, modified,
  limit_bytes, limit_entries, file_name }`; `Answer::Made` with a kind
  `Zip`, no body, and figures of entries made, entries skipped, the archive's bytes and the
  renders' summed counts; `Answer::ZipRefused(TooLarge { limit_bytes } | TooManyEntries {
  limit } | NothingToExport | NoRoom | NoStore)`.

**Builds**

0. `platform.rs`: the track's bound, the zip's two estimates, the limits. `speech/files.rs`:
   `Making::Zip`'s sentences and the figures they need.
1. `evil-render-worker`: `zip.rs`; a CRC-32 written in the crate (a table of 256), tested
   against known values; the request and answers on the wire; `work.rs` planning and
   rendering against a sink; `entry.rs`'s sink over the sync access handle, counting each
   write.
2. `render_elsewhere.rs`: `FileMade::Zip`; the gathering; the answer's failure-or-refusal;
   whether the store can be had, asked of the seam; the fakes follow, the test harness
   making the zip through the real worker code on a thread with the concatenating sink.
3. `making.rs`: the two commands, the checks before the place, the sentences.
   `files_elsewhere.rs` and `evil-web/src/files.rs`: `FileKind::Zip`, `local_time`.
   `evil-web`: the private file's name, lock, taking and removal beside `held_files.rs`,
   in a module of its own; the sweep and the store's question at start; the last download
   let go when a made file's worker begins.
4. What is shown: `Shown::StemsAndParts` leaves `LEFT_OUT_OF_THE_BROWSER`; the page's note
   about it goes; the help follows.
5. The gate: group `zip`, its rows and controls below.

**Gate**

Rows, each in both browsers. A zip is read back by the row's own reader (stored entries
only); where the row writes it to disk it is also tested and extracted by `unzip`, the
extracted files readable. An entry's WAV is proved as W5b-2's row proves its WAV: against
the same scope rendered by the native test of the same fixture, by a digest both read from
one tracked file.

- `zip-stems`: four tracks, one without notes and one muted whose patch no other track uses,
  beside an instrument nothing plays: three entries under `evil-render`'s names, the muted
  one sounding; "skipped 1"; every CRC true; every entry's date the command's, the row
  moving the clock between the command and the place; the unplayed instrument's file not in
  the request; a controller the synthesis does not render said in the sentence.
- `zip-parts`: the same for arrangement parts, with a part without notes.
- `zip-hostile-names`: tracks and patterns named with separators, `..`, a leading dot,
  control characters, a name of 300 bytes and two of one name: every entry name
  `evil-render`'s, unique.
- `zip-nothing-to-export`: no note anywhere: the sentence and no place asked for; notes but
  no part with one: the sentence after the place, no worker left.
- `zip-over-the-limit-estimated`, `zip-too-many-entries`: each limit shrunk: refused before
  a place is asked for; shrunk for the worker alone: refused by it, the sentence with the
  number, no worker left, nothing written.
- `zip-long-muted-stem`: a short sounding track beside a muted one over the worker's bound
  alone: refused before a place; the same for parts, the long track's part short and late.
- `zip-cancelled`: Space during the batch: "Render stopped.", no worker left, the place as
  W5b-2's cancelled WAV leaves its own and said so, Play works after.
- `zip-direct-notes-only`: a muted track of direct notes and no part, over the worker's
  bound: refused before a place. A project whose every note is in a part: its stems made.
- `zip-events-over-tempo`: a hundred overlapping parts of some millions of bends each over
  twenty thousand tempo changes, within every other bound: refused for the tempo map's
  work before a place.
- `zip-dense-pattern`: thousands of parts sharing a pattern of ten thousand notes, and the
  same over a hundred thousand tempo changes, refused for the tempo map's work before a
  place, and over three thousand, made: **the command's frame within 500 ms** in each, a
  batch made whole **within ten minutes**.
- `zip-long-note-in-a-short-part`: an early one-beat part whose note lasts past the worker's
  bound: refused before a place.
- `zip-at-the-limit`: a rendered batch at the bytes' limit: the resident peak under the
  bound, the worker's wasm memory against the costliest track's estimate, the time, the
  frames over 50 ms, the write and the download; after the write has settled, its file
  gone from the private directory. **In Chromium this row and `zip-twice` run in a persistent context**, whose
  private file system is on disk; the gate's default context is off the record and keeps it
  in memory. The browsers' profiles and downloads are under `target/`, never the machine's
  temporary directory, which here is memory. If rendering 3 GiB takes either browser more
  than twenty minutes, the row runs at 1 GiB by `zip-limit-bytes`, and says so, the 3 GiB
  figures standing on the second run's.
- `zip-store-full`: `zip-store-limit-bytes` mid-batch, and `zip-store-throws`: each the
  room's sentence, the place as a refusal leaves it, no worker left, the private directory
  empty.
- `zip-no-store`: `zip-no-store`: the window's sentence before any place is asked for; and,
  the command given before the store has answered, the same sentence after the place.
- `zip-leftovers-swept`: files put in the private directory, the gate's clock moved: one
  unlocked without a mark: gone after start; one whose lock another page holds: still
  there; one unlocked with a new mark: still there, and after a reload too; with a mark
  over an hour old: gone with its mark. A second page opened while the first makes a zip:
  the zip whole.
- `zip-removed-after`: after a write has settled, the directory is empty; after a download,
  the file is there when the next made file begins inside the hour and gone when one
  begins after, the clock moved; after a batch stopped mid-write, gone within seconds; a
  zip's write abandoned at its deadline and settling later: the place whole, the private
  file gone only then, and a zip command meanwhile not refused.
- `zip-too-many-events`: over `ZIP_LIMIT_EVENTS` in a short song, each refused before a
  place with the command's frame within 500 ms: a muted track of overlapping parts of one
  long pattern; one part of a minute repeating a one-tick pattern of notes; the same of
  controllers and one note. Just under the limit: made, the worker within its bound. And
  parts whose track's sum is over the limit while no part's is: made.
- `zip-many-entries`: the entries' limit of one-note parts on a project near the open limit,
  **one entry among them at the worker's bound**: whole, within the bound, the time; **the
  command's frame within 500 ms**.
- `zip-twice`: decision 4's sequences: the largest WAV downloaded, then a zip at the limit
  — the WAV's download let go as the zip's worker begins, the peak under the bound by the
  margin the first step set; a zip
  downloaded, then another; a WAV's write held unsettled by the gate's stand-in, then
  a zip command: refused before a place in its sentence.
- `zip-entry-fails`: a stand-in of the gate's worker that fails the second entry's render:
  the sentence names that entry, nothing is written, no worker left. And a source missing:
  the render's sentence names the source.
- `zip-worker-stops`: the worker trapping mid-batch: the stop's sentence, no worker left,
  the transport back.
- `zip-own-project-refused` and `zip-downloaded`: W5b-2's rows of the same names, for a zip.

Negative controls, each failing one row for its own reason: a CRC of zeros; an entry's size
wrong in the directory; the bytes' limit unheld by the worker; the entries' limit unheld by
the worker; the estimate skipped; the batch not cancelled; a muted stem's files left out;
the muted track left out of the estimate; the time read when the place is ready; a track's
bound that reads a pattern for every part; a write's count unread; the private file never
removed; the sweep taking a file whose lock is held; the last download kept while a zip is
made; a zip let through beside a WAV's unsettled write; a thrown quota error taken for a
failure; the handle left open at a refusal; a download's file removed at once; the file not
cut to nothing before its first write; the lock taken after the request is posted; the
events' bound skipped; a part's repeats uncounted; the mark never written; the tempo map's
bound skipped; the events left out of the tempo map's work; a download handed over before
its mark is written.

Native: `zip.rs`'s tests, its output read by a reader written in the test; the wire's;
`work.rs`'s over the concatenating sink, each entry equal to `render_project_scoped`'s WAV;
`making.rs`'s through the test harness.

**What the first run found**

Two runs of throwaway probes, headless Chromium and Firefox on bob-ross, resident memory as
W5b-2's rows read it, the browsers' files on disk. Growth in MiB over the start.

- **A zip of `Blob`s** (the road first settled), making / written / downloaded: 256 MiB
  +931 / +818 / +548 in Chromium and +882 / +636 / +540 in Firefox; 512 MiB +1,180 making
  in Chromium and +1,139 in Firefox; 1 GiB +1,693 and +1,649, Firefox's download +2,274.
  The limit on that road is 256 MiB.
- **A zip written to a private file**, making / copied with `write` / downloaded, in
  Chromium's persistent context and Firefox: 1 GiB +615 / +19 / +20 and +615 / 0 / +5;
  2 GiB +615 / +8 / +1 and +605 / 0 / +5; 3 GiB +615 / +9 / +43 and +588 / 0 / +5. Piped
  instead, the copy cost Chromium +1,031 to +1,152. In Chromium's default Playwright
  context, off the record, the private file system is memory: +1,215 making 512 MiB, and
  full at about 930 MiB.
- **At the store's limit**: Firefox's sync handle wrote short without throwing; Chromium's
  returned 4,294,967,288. The estimate's quota was 10 GiB in both, enforced by Firefox and
  not by Chromium's persistent context.
- **Held from before**, at 1 GiB on the file's road: a kept download +11 and +8, an
  unsettled write +22 and +1; a zip made then within 25 of one made alone. A kept WAV
  `Blob` of 221 MB: +225 and +433.
- **Entries**, the worse shape: 5,000 parts +473 and 72 s in Chromium, +219 and 375 s in
  Firefox; 20,000 +1,218 in Chromium, and 643 s apart from rendering in Firefox. Through
  the sync handle Firefox's 10,000 small writes took 5.9 s, which is the worker's time and
  no deadline's.
- **Rates**: the page's `write` of the file 1,398–1,764 MiB a second in Chromium, 217–239
  in Firefox; a download about a second a gibibyte in both.
- **Left behind**: a worker ended mid-write leaves its file, there after a reload and
  removable. A removal while an object URL refers to the file succeeds and the URL then
  fails. A Firefox private window refuses the private file system (`SecurityError`).
- **Scopes and spans**: `with_scopes` resolves its scopes' tracks only; a one-beat part at
  four and a half minutes is a WAV of its own length and tail, rendered from the song's
  start at 494.5 MiB of the worker's memory. The worker's peak over a batch is its
  costliest entry's.

**The build's first step**, a third run, found: `ZIP_LIMIT_EVENTS` and the entry's bound as
decision 5 has them; a lock of the Web Locks API refused to another page and to the sweep
while held, and free within 45 ms of its page's going, in both browsers; a stopped worker's
file free for removal after about 2 s in Chromium and under 100 ms in Firefox; an empty
private file's time of change good to the millisecond and unmoved by a reload; a rendered
3 GiB batch of 38 stems made in 46 s in Chromium and 230 s in Firefox, the browser growing
by 517 and 485 MiB; and the tempo map's cost, which decision 5 now bounds. It also found a
track of controllers all of one number rendered in time linear in them for every sample,
which is the synthesis's and filed: the events' rows use controllers of two numbers.

**Leaves out**

- Compression, zip64, folders inside the zip, a choice of which tracks or parts.
- Progress between entries.
- A folder written into directly where the browser offers one.
- A zip in a Firefox private window, and the memory bound in a Chromium incognito one.
- A WAV made by way of the private file system: its limits are W5b-2's and do not move.
- A bound across tabs: two pages each making a zip are each within the bound, as two each
  making a WAV are, and together are not.
- The tempo map's walk and the controllers' scan mended in the shared crates; the events'
  bound for Play and a WAV; and the synthesis's kept voices, up to 128 of a note's length
  each, which no estimate of a render charges, a WAV's or a zip's entry's: filed with the
  events' bound, as the estimate's terms are W5b-2's and one for all three.
- A download still unread an hour after it was handed over, paused or left at the browser's
  own question: its file may be removed under it.
- A request that the browser keep the origin's storage: a page that is open is not what a
  browser clears first, and a file gone before it is taken fails in a sentence.

**What Jesse ruled (2026-12-05)**

1. One zip, not a file a stem.
2. The offered names are `Stems.zip` and `Parts.zip`.
3. The entries are dated when they were made: one time, the command's.
4. No progress is said between entries; CANCEL on the transport.
5. The zip is written to the browser's private file system, not held in memory, after the
   first run found the memory road's limit to be 256 MiB.
6. Where the browser keeps no such storage — a private window — the command refuses in a
   sentence; no second road is built.

**Landed 2026-12-06** as `946b3e3`, merged into `jesse` as `0918495`. Built by an Opus
executor in a worktree of its own, over three runs: the first two stopped it, as the section
said they would, and are the amendment above. Reviewed in code mode by codex and deepseek (the
product), then codex twice more, and by gemini (the gate), which could read only the diff.
The whole web gate ran once on the tree committed, 130 negative controls: every row held but
`export-midi-of-what-cannot-be` in Firefox, a frame of 54 ms against 50 some time after its
worker had ended, which failed 2 runs of 6 on the build before this one. The native gate
passed on the same tree. **The sitting passed** (Jesse, 2026-12-06, unitemised;
`review/web-w5b3b/w5b3b-sitting.md`). Its sheet put three of the planner's choices to him to
overrule, and none was: a stem's ceiling near seven minutes, a zip refused beside a WAV's
unsettled write, and the last downloaded WAV let go when the next made file begins.

What the building changed in this section:

- At the limit, 39 stems of seven minutes, 3,145,864,414 bytes, whole in both browsers by a
  write and by a download: 62 and 69 s in Chromium, 294 and 278 s in Firefox; the browser
  grew by 506 to 568 MiB and the worker held 469 MiB against an estimate of 757. The
  entries' limit, 5,000 with one at the worker's bound: 43 s and 211 s, growth 581 and
  551 MiB.
- The row of a dense pattern is two. The frame is judged on 1,000 parts each repeating 288
  times a pattern of 10,000 notes, laid outside the opening view: 67 to 160 ms, and 1.5 to
  9 s with every part laid out. The batch made whole is 500 parts of that pattern, its frame
  printed and not judged: headless Chromium draws five hundred stacked parts in frames near
  the bound by themselves. The first shape, 5,000 parts of 280,000 notes, was never the
  command's cost but the drawing's.
- Two controls were not built: the handle left open at a refusal is held by tests of the
  handle's guard on every road instead, and the lock taken after the request is posted has
  no row that could tell it from the lock taken before.
- A download's file kept past a reload is found from the directory before each made file
  begins, not only at start. A mark that cannot be read leaves its zip alone; only a mark
  that is not there is no mark.
- A store's errors are told apart: its quota is the room's refusal, `getDirectory`'s own
  refusal is the window's and the only one kept for the session, anything else is a failure
  in the browser's words.
- The zip's beginning — the store, the lock — is under the start's deadline, and leaving
  the page ends a zip at its beginning, at its worker's answer and at the taking of its
  file, the private file removed.
- A name's length is counted once a track and once a pattern: a long name shared by
  thousands of parts was scanned for each.
- The gate's group is `zip`: thirty-two rows, thirty-two controls, two hours allowed. Its
  rows wait on counts the gate's bundle publishes — sweeps ended, places asked — never on a
  time, and a stored zip is read by the same checks as a downloaded one. Firefox's profiles
  and private files are put on disk, the machine's temporary directory being memory.

### W5b-3c — the sound files — constraints

The zip's two constraints here are W5b-3b's, as its section above amends them.

- **The zip is stored, and is a `Blob` of `Blob`s** made by the page from parts each worker
  made, with each entry's CRC-32 computed in the worker's wasm (findings 12, 13); no `zip`
  crate. **Whether an archive fits is decided in bytes** — each entry's WAV from its frames,
  channels and the project's own sample rate, its headers, and the central directory, against
  4 GiB less one, and the entries against 65,535 — before anything is rendered; one that
  does not fit is refused in a sentence. Finding 14's stem-minutes describe 48 kHz only.
- **A loaded sound file is kept by the page as the `File` it was picked as and posted to
  each render's worker**, never copied per Play (finding 6); the application reads into its
  own memory only what its interface must show. This answers W4's carried question, and
  W5a's: the application's set of files is emptied when a document is adopted, and filled
  only by Load files…. The seam gains a pick of several. A picked file is live in Firefox
  (finding 20): one that has gone or changed is the worker's failure in a sentence that
  says to load it again, with a row.
- **Entry names in the zip are the application's, not the project's**: an index and a
  cleaned stem, never a separator, a `..` or a leading dot, made unique; a project with
  hostile track names is a row.
- The interface says a loaded sound lasts for the visit (ruling 3), **and the sound
  library's own entries follow the rule**: in the browser a user's sounds are neither
  written to nor restored from eframe's storage, so a reload never lists a sound whose file
  the page no longer holds. eframe's storage keeps no file bytes; that its save on close never runs (finding 18) is reported upstream or
  filed, not worked around here.
- Recover rhythm from WAV runs `draft_from_bytes` in the worker, as W4's gate already does,
  from a picked `File` posted as it is.

### W5b-3c — Load files… and the sound library — DONE 2026-12-07

The last of W5b-3's three batches, and of W5b. Everything above it in W5b's section of
`coordination/web/plan.md` stands, with the Landed records of W5b-1, W5b-2, W5b-3a and
W5b-3b. Written against `jesse` at `3342b8d`; file and line references are to that tree. The
constraints written under "W5b-3c — the sound files" stand except the two this section
amends, each said where it is amended. Draft 1 was reviewed in plan mode by codex, deepseek
and gemini (`review-1-*.md`), answered in `rebuttal-1.md`; draft 2 by codex and deepseek, answered in
`rebuttal-2.md`; a last look by codex, answered in `rebuttal-3.md`.

**What this is**

On the desktop, Load files… (the sound bar's button and the Sound library window's,
`app/sounds.rs:307`, `app/sound_library.rs:46`) picks several `.json` synth patches or
`.evilkit` drum kits — the kind of the selected track's sound — parses each, remembers it in
the library, and assigns the first to the selected track by a path relative to the project.
The browser build leaves both buttons out (`Shown::LoadSoundFiles`, `platform.rs:62`), so a
project that names a patch or a kit file opens and cannot sound it: nothing fills
`document_sources` but the gate's stand-in (`app/gate.rs:53`).

This batch shows the buttons in the browser and makes them work: files picked through the
page's own input, kept by the page as the `File`s they were picked as, named and judged by a
worker, listed in the library for the visit, and posted to each render's worker as they are.

**What this section decides**

1. **A loaded file never enters the application's memory.** A kit carries its audio inside
   its JSON, up to `MAX_BANK_BYTES` (128 MiB, `evil-beats/src/kit.rs:11`); a read on the page
   costs a frame from about 40 MiB and the application's memory never shrinks (spike finding
   5). The Synth and Pads views, the only places that show what is inside a patch or a kit,
   are left out of the browser. So the application keeps, of each loaded file, what a worker
   told it and nothing else: its kind, its name, its size, and for a patch the two things
   assignment copies to the instrument (`midi_program`, `send_gains`,
   `evil-project/src/instrument.rs:65`). This amends the constraint's "reads into its own
   memory only what its interface must show" to W5b's own stricter sentence (plan.md:2882):
   none of it.
2. **A worker inspects what was picked, one file at a time.** A new request,
   `Request::Inspect`, is posted with one picked `File` as it is. The worker reads it, up to
   one byte past the size it was picked at, parses it with the loader the render uses
   (`load_patch`, `load_drum_kit`), and answers its name, its metadata and the CRC-32 of its
   bytes, or the loader's own refusal. The page inspects a pick's files in turn, a worker
   each, so no more than one file's bytes and one parsed sound are ever resident, and each
   inspection has the start's deadline and a work deadline from its own size. A file whose
   read fails, or whose worker fails, is that file's refusal and the rest go on. The
   inspections of one pick are one operation of the files' own, as a recovery draft is, and
   it begins when the pick answers, not at the button: a browser may never say a chooser
   was closed, so a chooser open is no operation, and a waiting pick is dropped by the next
   pick as the seam's others are. While the operation runs every command a draft refuses is
   refused in the draft's way, Open, New and a second Load files… among them, so the
   document cannot be replaced under it; the transport's CANCEL and Space end it ("Loading
   cancelled.", what was already inspected kept and said). What the answer may carry is
   bounded before it is posted: a name over 256 bytes is the file's refusal ("its name is
   longer than the browser lists"), and a refusal's words are cut at 1 KiB, on a
   character's boundary. In the gate's bundle the answer also carries the worker's memory,
   as a render's does.
3. **A render is given files, not bytes.** `RenderRequest.files` in the browser carries, for
   each reference the render needs, its kind, the reference, and which posted file serves
   it; each held file is posted once however many references it serves, as a `Blob`, not
   transferred, with the size and the CRC-32 its inspection found. The worker's script
   reads each (sliced to its size and one byte) into the buffer the wire already expects,
   and the worker counts each buffer's CRC-32 before it parses. Nothing is read in the
   command's frame, which is deepseek's deferred point about the gathering answered by
   construction: there is no gathering of bytes left to cap. What remains is the bound. A
   posted file is resident in the worker once, whether or not anything sounds it, and is
   parsed once for every instrument the worker resolves that names it
   (`evil-render/src/lib.rs:160-227` caches by instrument). So each given file carries the
   count of the instruments the request has the worker resolve that name it — the set the
   gathering already chooses references from: the sounding tracks' for Play and a WAV, a
   zip's own, every instrument for Export MIDI… — and the request's bytes for the worker's
   estimate are its text and, for each posted file, its size once and once more for each
   such instrument, one file named by eighty instruments counted eighty-one times; a render over the worker's
   bound is refused before anything is posted in the existing sentence, "Too much to render
   in the browser build yet.". Export MIDI…, which posts every instrument's file and was
   judged by no bound while the browser had no files, is judged by the same term.
4. **The gate's stand-in takes the same road.** `give=` makes `Blob`s the page holds and
   registers them as loaded files; `document_sources: MemorySources` leaves the browser
   build, and the application's native tests of the browser's front end give held files
   through the test harness's `FilesElsewhere`. One road, so the rows that already exist
   (`missing-source`, `large-file-and-large-project`, `export-midi-with-a-muted-patch`,
   `zip-stems`) hold the new one.
5. **A reference is satisfied by a file's name** (ruled). The browser has no directory. A
   loaded file is known by its kind and its file name (`lead.json`), and a project's
   reference (`patches/lead.json`, `..\kits\big.evilkit`, an absolute path of either
   system) is satisfied by the loaded file of that kind whose name is the reference's last
   component, compared byte for byte; the component is what follows the last `/` or `\`,
   whichever system wrote the project, since the browser's own path rules know only `/`. A
   picked file whose name lacks its kind's extension (`FileKind::names`) is refused at the
   pick, unread ("NAME is not a .json file"): a patch's reference without `.json` is a
   built-in's name to the loader. Of two loaded files with one kind and name the later
   replaces the earlier, the earlier let go, and the sentence says so; what an earlier
   assignment copied from the replaced file to an instrument stays, as it does on the
   desktop when a file changes on disk. When a loaded file serves two or more different
   references of the open project, the load's sentence says so ("; NAME serves both A and
   B"), since two files of one name in two folders cannot both be given. Assigning a loaded
   sound to an instrument whose reference the file already satisfies leaves that reference
   as it is, so a project that named `patches/lead.json` still does when it is saved and
   the desktop finds the file where it was; otherwise it writes the bare file name as the
   reference of that track's instrument and of no other (ruled), the browser knowing no
   folder to write, and the desktop then looks beside the project. Of a pick's files with
   one name the first is inspected and the rest refused ("NAME was picked more than
   once"), so what is assigned and what is held are one file. A project's own string stays the identity of its sound in the library (W5a's
   carried note); the library asks `satisfying` to know whether such a sound is loadable,
   and Forget is offered on a user's entry, whose key is the bare name. A project's
   reference and the loaded file that satisfies it are one choice to Previous and Next,
   listed once, so a reference kept at assignment cannot hold the cycle on one sound.
6. **Loaded files last for the visit, across documents** (ruled). This amends the constraint's "the
   application's set of files is emptied when a document is adopted". That sentence was
   written when the set was bytes in the application's memory; a held `File` costs none, and
   ruling 3 says a loaded sound lasts for the visit. Emptying at adoption would have the
   person load the same kit again for each project opened. What it costs: a second project
   naming `kit.evilkit` is given the first's file of that name. That a held `File` costs the
   page nothing is measured in both browsers in the build's first step, sixty-four files at
   the limit held; and every held file that is not kept is let go: one refused at the pick,
   one whose inspection failed or was cancelled, one replaced, one forgotten, and every file
   of a pick that is dropped or never asked for. A document adopted while files are loaded
   is told what they serve: its opening sentence gains "; N of its sounds are files loaded
   earlier this visit", since a file of the same name loaded for another project is given
   to this one.
7. **Nothing is remembered between visits.** In the browser the library's user sounds are
   neither written to nor restored from eframe's storage (`instruments.rs:173-185`), by a
   question the platform answers (`platform::remembers_sounds()`), so a reload never lists a
   sound whose file the page no longer holds. The interface says so: the window's footer in
   the browser reads "JSON synth patches · EVILKIT drum banks · Loaded files last for this
   visit; load them again next time.", and the button's hover text "Load one or more
   instruments for this visit".
8. **A file that changed or went is said so.** A picked file is live in Firefox (finding
   20). A read that is short, long or refused, and a buffer whose CRC-32 is not the
   inspection's — a rewrite of the same length — fail the inspection or the render alike;
   the script's failure and the worker's both carry the file's place in the request, and
   the page, which knows the name at that place, says "NAME could not
   be read, or has changed; load it again with Load files….", and the library's entry
   stays, since the person may put the file back.
9. **The limits are measured, the lowest step that holds.** The first step of the build
   measures, in both browsers, a kit of 128, 64 and 32 MiB and a patch with a sample
   oscillator of the same sizes: inspected, then played in a song at the track-minutes'
   limit, the browser's growth under 1 GiB and the worker within its estimate.
   `LOADED_LIMIT_BYTES` is the largest step that holds for both kinds; a file over it is
   refused at the pick, unread, in "NAME is larger than the browser loads (N MiB).", and the
   pick's other files go on; a pick with none left starts no worker. The
   factor the estimate charges a given file's bytes (`REQUEST_TIMES_OVER`, 3.0,
   `platform.rs:178`) is confirmed or raised by the same measurement. A pick of more than 64
   files is refused whole in "More than 64 files; load them in smaller groups.".

**Builds**

0. **The measurement**, before anything else, as decision 9 has it, on a throwaway page.
   What it finds is reported before the build goes on; a limit under 32 MiB stops the batch
   for a ruling.
1. **The seam** (`files_elsewhere.rs`). `FileKind::{Patch, Kit}` with the extensions
   `SoundKind::extension()` gives. `pick_several(kind) -> PickHandle` whose answer is
   `Picked::Several(Vec<HeldFile>)` or `Cancelled`, every file of it let go when the handle
   is dropped or its answer never taken; the page's input gains `multiple`
   (`evil-web/src/files.rs:319`). `inspect(&HeldFile, kind) -> InspectHandle`, answering
   `Result<Inspected, String>`. `Inspected { name, midi_program, send_gains, crc }`. The seam's doc comment for `pick` keeps
   "one file"; `pick_several` is its own method, not a flag.
2. **The wire** (`evil-render-worker/src/wire.rs`), version 5: `Request::Inspect { kind, size }`
   with its file beside it, a read of any other length refused; `Answer::Inspected`. A
   request's given files carry the size and the CRC-32 expected of each, counted by
   `crc.rs` before the parse, and a failure for a file carries its place.
3. **The worker's script** (`evil-web/worker.js`). `request.files`: an array of `{ file,
   size }` read in order by the function the draft's recording is read by, each to a buffer;
   the draft's single `request.file` becomes the array's one case. A read that fails says
   which place in the array failed, and the page names the file. The buffers of the request's form are kept; the files' are appended in the
   order the form counts them.
4. **The application's loaded files** (`midi-evil/src/app/files_elsewhere/loaded.rs`, new).
   `LoadedFiles`: a map from (kind, name) to `{ held: HeldFile, inspected: Inspected }`;
   `satisfying(kind, reference)` by decision 5; `forget(kind, name)` and a replacement let
   the held file go.
   It replaces `document_sources` under `cfg(target_arch = "wasm32")` and in the browser's
   front-end tests; `instrument_sources()` in the browser gives a source of nothing but what is compiled in,
   which is what its callers there need: a factory sound's load (`sounds.rs:194,265`), and
   the Synth and Pads views' loads (`app.rs:418,1505`), which the browser never reaches.
   The gathering (`making.rs:233`, `app.rs:805`) asks `LoadedFiles`.
5. **Load files… in the browser** (`app/sounds.rs`, beside `load_sound_files`). The pick, by the
   selected track's kind; when it answers, the command notes the selected track, its
   instrument and the document's count of edits (one the document keeps for its undo, or one
   added: raised by every undoable edit, undo and redo); the refusals of decisions 5 and 9; the inspections; then, for each
   file inspected, `sounds.remember` with the inspected name and the file's name as its
   reference, and the first assigned to the selected track as `assign_sound` does, with the
   desktop's sentences: "Loaded N user instrument(s); Previous / Next cycles your library",
   "…into your library; the track's sound is unchanged", "; could not load NAME: ERROR",
   "Nothing loaded" for a cancelled pick, and, for a replaced file, "; NAME replaces the one
   loaded before". The first is assigned, to the track noted and not to whatever is
   selected by then, only if that track's kind was the pick's and the document's count of
   edits is what was noted: a sound chosen meanwhile by Next, a track deleted, an undo, each
   leaves the files remembered and the sentence the unchanged one. Assignment of a loaded
   file in the browser builds no `PatchLab` and loads no kit into the pads: it writes the
   reference, applies the inspected metadata, and makes the same undo entry. A factory
   sound is assigned as it is now, loaded in the application from what is compiled in, its
   metadata applied as the desktop applies it. `cycle_sound` counts a user sound loadable when its file is among the loaded.
   "Forget library entry" in the browser forgets the loaded file too: "Forgot NAME; load it
   again to use it.".
6. **The render's files** (`render_elsewhere.rs`, `evil-web/src/worker.rs`). `SentFile {
   kind, reference, held, size, crc, resolved_by }`; `gather_files` asks `LoadedFiles::satisfying` for each
   reference a sounding track needs and leaves out one not loaded, as now; each held file
   once; `RenderRequest::bytes()` adds a file's size once and once for each instrument
   resolving it, and Export MIDI… is judged by it. `wire_fields` and `begin_beside` post the
   `Blob`s (`held_files::get`); a number no longer held is the read's failure of decision 8.
   Play, Render WAV…, Export MIDI…, and both zips take this road; the zip's worker reads
   its files once, before its first entry.
7. **A missing file's sentence** in the browser gains its remedy: "…NAME is not among the
   files given; Load files… gives it." (`evil-render/src/sources.rs:37` is the shared
   crate's and is not touched: the browser's speech appends the remedy.)
8. **Shown** (`platform.rs:55-65`, `speech.rs:420`, `evil-web/index.html:111`,
   `key_help.rs:388`): `Shown::LoadSoundFiles` leaves `LEFT_OUT_OF_THE_BROWSER`, its line
   leaves the page's list and the help's, and the tests and the gate's `LEFT_OUT` and
   `DESKTOP_ONLY` lists follow. Both buttons are reachable by keyboard and named as on the
   desktop.
9. **Storage** as decision 7; a test that the browser's `save` writes no sound and its
   `restore` lists none even with the desktop's key present in storage.

The desktop is unchanged: every change to `sounds.rs`, `sound_library.rs` and
`instruments.rs` is behind the platform's questions or `cfg`, and the desktop's tests of Load
files… pass untouched.

**What must not change, and the tests that do**

- The desktop's Load files…, its sentences and its storage: `dialog_tests.rs:347`,
  `command_outcome_tests.rs:369-397`, `instruments.rs:508-532`.
- A render's sound from a given patch or kit: the worker's existing fixtures, byte for byte.
- Tests that change: `shown_tests.rs` and `surface_names_tests.rs` (the button is shown);
  `front_end_browser_tests.rs:422,475` and `render_elsewhere_tests.rs:752,810,840` (held
  files in place of `document_sources.insert`); the wire's version tests.

**Gate**

A new group, `sounds`, in `web-app-gate.sh` with a deadline of its own
(`WEB_APP_SOUNDS_TIMEOUT_SECONDS`, set from twice what its rows take in Firefox), both
browsers, files given through
Playwright's chooser (several at once, finding 2) and made by the rows' own script:

- `load-a-patch`: a project naming `patches/lead.json` says the missing sentence with its
  remedy on Play; Load files… with `lead.json`; "Loaded 1 user instrument(s)…" once; Play is
  heard; the library lists it USER; a second track assigned it by Next.
- `load-a-kit`: the same for a kit on a drum track, heard.
- `load-several`: three patches at once, one of them text that is no patch: two listed, the
  first assigned, "; could not load NAME: …" for the third, in the order picked.
- `load-cancelled`: a cancelled chooser: "Nothing loaded", nothing changed, no worker.
- `load-wrong-kind`: a kit's bytes under a `.json` name given to a patch's pick: refused in
  the loader's words; `lead.txt` holding a good patch (the chooser's all-files choice):
  refused by its name, unread; nothing listed, nothing held.
- `load-long-name`: a good patch whose name inside is 30 MiB of text: refused, the frames
  and the page's growth within their bounds.
- `load-many`: sixty-four files in one pick, eight of them at the limit, written under
  `target/` with the room asked for first: every one listed, each inspection's worker
  within one file's estimate by the answer's own figure, the browser's growth within its
  bound, the time printed; then one removed before a second such pick: sixty-three listed
  and one refused. Two files of one name in a pick: the second refused, the first assigned.
- `load-target-moved`: during a slow inspection, another track selected: the track noted
  is assigned. Next on the noted track; the noted track deleted where another shares its
  instrument; an edit and its undo: nothing assigned, the files listed, the sentence the
  unchanged one. Open, New and a second Load files… during the inspection are refused. A
  chooser left open and never answered refuses nothing: Save, Play and a second Load
  files… go on.
- `load-factory`: Next onto a factory patch: the instrument's sends and program are the
  preset's, and it is heard.
- `load-too-large` and `load-too-many`: refused unread, no worker, the sentences of
  decision 9.
- `load-at-the-limit`: a kit at `LOADED_LIMIT_BYTES`, inspected and played in a song at the
  track-minutes' limit: the browser's growth and the worker's memory within their bounds,
  every frame of the pick, the inspection and Play within the frame bound, the times
  printed. Then twenty Plays: the growth does not climb (the file is not copied per Play).
- `load-over-the-worker`: files within the limit each, together over the worker's bound
  for one render: refused before a worker in "Too much to render…", the command's frame
  within its bound; the same for Export MIDI… and for Track stems… where every track
  naming a file is muted or unused; and one patch within the bound named by so many
  instruments that their parses are over it: refused, where the same patch named by one
  plays.
- `cycle-past-a-kept-reference`: a track naming `patches/lead.json`, with `lead.json` and
  `bass.json` loaded: Next and Previous, repeated, reach each sound once a turn, and the
  library lists the lead once.
- `load-same-name`: a second `lead.json` replaces the first, said; Play sounds the second;
  the page holds one file fewer than were picked.
- `load-by-last-component`: references `patches/lead.json`, `../x/lead.json` and
  `lead.json` and `patches\lead.json` on four tracks are all satisfied by one loaded
  `lead.json`, posted once, and the load says which references it serves; `Lead.json` is
  not.
- `loaded-across-documents`: New, then Open of another project naming the same file: still
  loaded, still listed, and the opening says one of its sounds is a file loaded earlier.
- `loaded-file-changed`: in Firefox, the picked file rewritten longer, shorter, to another
  good patch of the same length, and removed, each before Play: the sentence of decision 8, the entry kept, and after the file is put
  back, Play is heard. In Chromium the row says what Chromium does with each and holds it.
- `load-cancelled-while-inspecting` and `load-while-busy`: CANCEL and Space end an
  inspection of a slow file ("Loading cancelled.", nothing listed, the worker gone, the held
  files not yet listed let go); Save, Open, Play, Render WAV… during it are refused or held as during a
  draft; Load files… during a render or a save is refused in the same sentence those use.
- `load-page-left`: leaving during an inspection ends it; nothing listed on return.
- `forget`: Forget library entry lets the file go (the page's held count falls); Play of
  the track that named it says the missing sentence.
- `reload-forgets`: after a load, a reload lists no user sound, and the storage holds none;
  with the desktop's key planted in storage beforehand, none is listed either.
- `saved-reference`: a project naming `patches/lead.json`, saved after `lead.json` is
  loaded and assigned to that track, still names `patches/lead.json`; assigned to a track
  that named nothing of the kind, the bare name; opened again in the same visit it plays.
- `loaded-file-changed-among-several`: two files given to one render, the second rewritten
  to the same length: the sentence names the second.
- `zip-with-a-loaded-kit` and `export-midi-with-a-loaded-patch`: the made files take the
  loaded file; the zip's entry is the kit's sound.
- `absence-walk` and the page's rows: Load files… is there, by keyboard, and its line is
  gone from the page's list.

Negative controls, each failing its row for its own reason: the file's bytes read on the
page (the frame bound and the growth of `load-at-the-limit`); a copy kept per Play (the
twenty Plays); the read not bounded at the picked size (`loaded-file-changed`, longer); the
set emptied at adoption (`loaded-across-documents`); the reference compared whole
(`load-by-last-component`); storage written (`reload-forgets`); the estimate ignoring the
files' sizes, and counting a file once however many instruments name it
(`load-over-the-worker`); a pick's files inspected in one request (`load-many`); a posted file no instrument
resolves left out of the estimate; the reference rewritten where it was already satisfied
(`saved-reference`); the chooser made part of the operation; the CRC not compared (`loaded-file-changed`, same length); the
assignment made to whatever is selected at the answer (`load-target-moved`); a refused or
replaced file kept held; the reference split on `/` alone; the inspection not ended at CANCEL; forgetting that
keeps the held file.

Native: the seam's additions through the test harness; `LoadedFiles` (satisfying, replacing,
forgetting); the browser's assignment without a `PatchLab`; the storage test. Wasm tests:
the wire at version 5 round trip; the inspection of a patch, a kit, a wrong kind and
garbage; the script's read of several files in order with one failing.

The whole web gate once before the merge, the native gate on the debug build, a sitting.

**What the first run may find**

- The limit lower than a kit the desktop loads (128 MiB): the limit is what is measured, and
  the sentence says its number.
- A posted `Blob` read in the worker each Play costing more time than Play may take before
  sound at the limit: the time is printed; if it breaks W4's bound from Play to sound, the
  batch stops for a ruling between a lower limit and a worker kept between renders, which W4
  left out.
- Chromium keeping a snapshot of a picked file where Firefox reads it live: the row records
  each.
- Parsing a kit's JSON in the worker taking several times its bytes: the estimate's factor
  is raised to what is measured.

**Leaves out**

- The Synth and Pads views in the browser, and with them anything shown from inside a patch
  or a kit; a patch draft opened into the library (the desktop's, a no-op in the browser).
- WAV or AIFF samples picked into a pad or an oscillator: those dialogs are in the views
  left out.
- Remembering loaded sounds between visits, by stored bytes or otherwise (ruling 3).
- A worker kept between renders, and files kept in it.
- The synthesis's kept voices, which no estimate charges and which a loaded patch with a
  long release now reaches from a short song: filed with the events' bound, as W5b-3b left
  it, and the first thing after this batch.
- Folders: a pick is of files, and a project's directories are not walked.
- A drop of files onto the page.

**What Jesse ruled (2026-12-06)**

1. Loaded files last for the visit across documents (decision 6), amending the constraint
   that emptied them when a document is adopted.
2. A reference is satisfied by the file's name alone (decision 5).
3. Assigning a loaded sound writes the bare file name into the project.
4. One limit for both kinds, as measured.

**Landed 2026-12-07** as `2eeb254`, merged into `jesse` as `4bf25d1`. Built by an Opus executor
in a worktree of its own, over six runs. Reviewed in code mode by codex and deepseek (the
product) and gemini (the gate), three rounds. **The whole web gate was not run**, by Jesse's
ruling of 2026-12-07 ("only doing the full testing suite after batch 6"): it runs after W6, and
its count of eighty-seven controls in each browser is unconfirmed until then. On the tree
committed: the workspace's tests and checks, the `sounds` group in both browsers, the native
gate. Compat passed on Iroh on the pushed branch (Jesse, 2026-12-07). **The sitting passed**
(Jesse, 2026-12-07, unitemised; `review/web-w5b3c/w5b3c-sitting.md`).

What the building changed in this section:

- The limit is 64 MiB, patch or kit. At it, Play's worker held 773 MiB (a patch) and 584 MiB
  (a kit, at the length the estimate admits) against estimates of 1,015 and 1,022; an
  inspection cost four to six times its file; 64 held files of 128 MiB cost the page 5 MiB.
- The request's bytes are charged four and a half times over, not three: at three a loaded
  patch's worker went over its estimate. The zip's judge shares the constant.
- A sounding kit track is charged 17 MiB a minute and 4.5 MiB besides. Every kit, the factory
  ones too, measured over the estimate as it stood (maxwell at six minutes: 530 MiB against
  450), so songs with drum tracks are admitted shorter than before. Fitted on songs of one
  kit track.
- A render gathers only the files of instruments it resolves for its range, by a rule
  evil-render now publishes (`tracks_a_render_resolves`) and its own `resolve` calls; Play is
  judged without its files before it gathers. Export MIDI… gathers each track's patch and no
  kit: the exporter reads nothing of a kit.
- A request waiting to start keeps the files it names, and a zip takes its files before it
  awaits its store. Every reference one loaded file satisfies is one choice in Previous /
  Next.
- A cancel keeps what was already inspected and says so. A file grown after its pick plays in
  Firefox as it was picked. A kit's JSON under a `.json` name loads as a patch, as on the
  desktop.
- The control of a read not bounded at the picked size was not built: Chromium refuses a
  changed file before it is read, and the draft's control holds the same read.
- The batch was moved, uncommitted, onto eleven commits that landed on `jesse` while it was
  built; their controller-index term and this batch's kit term stand together in both
  estimates. Two factory sounds added there made the probes' "of 60 synth sounds" 62, fixed
  here.
- Left open and filed: the synth term reads 1–2% under a measured peak; Play's gather on a
  silent, very dense project whose track is on a loaded file is a frame of seconds; kept
  voices reachable by a loaded patch of long release (the next work).

### Tails, kept voices and laid-out work — DONE 2026-12-07

Part: MIDI Evil. Issues: midi-evil#38, #46. One batch, one executor, built on `jesse` (the
sound-files batch is merged: Load files…, `Inspected`, the wire at version 5, a kit term and a
controller-index term in the estimate, Play judged without its files before it gathers).

#### The holes

The browser admits a render by an estimate of its worker's memory (`platform.rs`,
`estimated_worker_mebibytes`, bound 1024 MiB; the zip's entry by `ZipEstimate::charge`). Its
lengths are track-minutes to each track's last note end. Outside it:

1. **Tails.** A track's buffer runs to its last note's end *and the sound's tail*: a patch's
   release (validated with its duration under `MAX_DURATION_SECONDS`), a kit's longest pad.
   The estimate stops at the note. 512 tracks of one one-second note under a loaded patch of
   50 s release keep over 4 GiB of track audio against an estimate near 133 MiB; one voice at
   192 kHz and a 60 s release is 92 MiB twice over from a one-second song. Factory sounds
   have short tails; a loaded file has what it says.
2. **Kept voices.** `evil-synth/src/render.rs` keeps up to 128 rendered voices a track, each
   a stereo buffer of the note and its release. The count is bounded; the bytes are not.
3. **Laid-out work.** Resolving lays each part out repeat by repeat. The cost is in the
   repeats as well as the events: a hundred million notes from ten thousand parts of a
   ten-thousand-note pattern; a trillion iterations from one part repeating an empty one-tick
   pattern, which emits nothing. The zip bounds an entry's events (five million) and its
   tempo work; Play, Render WAV… and Export MIDI… bound neither, and no estimate charges the
   memory the laid-out notes take. The same layout runs on the page in Play's gather, and the
   estimate's own walks (`end_tick`, `last_tick_of_a_part`) are parts × pattern notes.

#### Decisions

1. **A track's length in every estimate includes its sound's tail.** `sound_ends` and the
   zip's charge add the instrument's tail in seconds to where the track's notes end; the
   range rendered grows to the longest such end where the renderer's does.
   - The tail is the renderer's whole one, an upper bound on what it allocates past the last
     note's end: the release as rendered — after the patch's performance routes are applied,
     at the most a route can make it — every auxiliary envelope's, the patch's delay tail,
     its instrument inserts'; for a kit its longest pad and its bus filters' tails. Where a
     tail depends on tempo, at the project's slowest. What the project adds past the
     instrument (sends, the master's effects) is added from the project by a function beside
     the renderer's own. Each is computed by one function in the crate that allocates it,
     never restated on the page.
   - A factory sound's tail is asked of that function on the page. A loaded file's comes from
     its inspection: `Inspected` gains `tail_seconds`. The wire is version 6.
   - The holding test, in evil-render: over fixtures of each kind — a release-raising route, a
     60 s delay, inserts, sends, a kit with bus filters, many short tracks — the length the
     estimate takes for a track is never under the length the renderer allocates for it.
   - The zip's archive size is counted from the same lengths: an entry's PCM bytes include
     its tail, so a batch whose entries each fit but whose tails pass the zip's 3 GiB is
     refused before it is made.
   - A reference not yet given has no tail and no render: unchanged.
   - Consequence, stated: a song on a long-release pad is admitted shorter than today, by the
     tail on each of its tracks.
2. **The kept voices get a budget in bytes, in evil-synth**: `KEPT_VOICES_LIMIT_BYTES`. A key
   already kept is always used (a hit adds nothing); only a new buffer is charged, and one
   that would pass the budget is rendered and mixed unkept, by the branch that renders what
   is not cacheable. Audio is the same sample for sample (kept against unkept is pinned by
   `configured_polyphony_cache_distinguishes_original_sweep_durations`; a test at the
   budget's edge joins it). The same on the desktop. Start at 64 MiB; one track renders at a
   time, so the estimate gains the budget once, as a constant for a render with a sounding
   synth track — unless measurement shows the fitted terms already hold it, in which case
   say so and add nothing.
   - Rejected: charging a patch's polyphony and release as kept voices in the estimate — a
     worst case that refuses ordinary songs, and the desktop left unbounded.
3. **One count of laid-out work, never laid out.** For a part: its repeats (the last partial
   one whole) times the larger of its pattern's events and one; plus a track's direct events.
   A pattern's facts (events of every kind, last note end) are found once a pattern, not once
   a part — the zip's cheap rule, moved from `platform/zip.rs` to where every judge reaches
   it; `laid_out_events` stays what it is, the gate's control. The estimate's own walks use
   the same per-pattern facts, so no judge is parts × pattern notes.
4. **The work is bounded and charged.**
   - A ceiling, `LAID_OUT_LIMIT`, on a command's work, counted over every track whose parts
     the command's road expands — for Play and Render WAV… every unmuted track, silent,
     empty and controller-only ones too (`to_performance` expands them before it knows);
     for Export MIDI… every track. Only the audio's charges are filtered to sounding tracks.
     The zip's entry as now — (the zip's five
     million becomes this count; its limit re-measured, since empty repeats now count).
     Judged first, before any walk of the project and before any gather. Over it: the
     command's existing too-much sentence.
   - A term in the estimate: mebibytes a million units, measured, in the render's estimate
     and the zip's — so work admitted beside a near-limit song is inside the bound, not
     beside it.
   - The ceiling is the largest whose layout on the page (the gather's rule) is a frame under
     500 ms in the slower browser *and* whose worker peak, alone and beside a song at the
     minutes' limit with the kept voices full, is inside the estimate with the new term.
5. **Tempo work.** Re-measure the render's walk over tempo changes on today's base (it was
   made one pass). If it is linear, the zip's `ZIP_LIMIT_TEMPO_WORK` goes; if not, Play and
   Render WAV… take the same limit. Either way one rule for all.
6. **A take's end is judged again.** `start_render_within` judges, ends the take into the
   project, then gathers: the project gathered is not the one judged. After
   `finish_recording`, the ceiling and the estimate are judged again on the project as it
   now is; over, the too-much sentence, the take kept.
7. **The desktop** gets the kept voices' budget and nothing else: it has no worker bound.

#### Build

1. Measure first, in the real worker, both browsers, and report before building if a stop
   holds: tails (one track and 512 tracks of a short note under 50 s release; one voice at
   the validated maxima of release and sample rate; the shortest admitted song and the
   longest); the budget (factory songs' peaks unmoved; render time of repeated long notes on
   the desktop within a tenth — else raise; stop under 32 MiB or over 256); the work's
   mebibytes a million and the page's frame (notes; controllers; empty repeats; compressed
   overlapping patterns, alone and beside a near-limit song); tempo. Stop if the ceiling
   would fall under one million, or if tails refuse a factory fixture the gate plays today.
2. evil-synth: the budget; `tail_seconds` for a patch. evil-beats: for a kit. Tests.
3. Worker and wire: `Inspected.tail_seconds`, version 6; the page keeps it with the loaded
   file.
4. platform: the shared count and per-pattern facts; tails in `sound_ends` and the zip's
   charge; the ceiling first in `renders_too_much`, the WAV's judge, the export's and the
   zip's; the work's term; the budget's constant if needed; the judgement after a take.
   Tests hold the measured points, the ceiling's edge, empty repeats, muted tracks uncounted
   for Play and counted for Export MIDI…, and that no judge reads a pattern's events more
   than once a pattern (a counted accessor in tests).

#### Gate

Rows with a control each, both browsers, in `sounds` and `worker`:
- `long-release-many-tracks`: 512 tracks of one short note on a loaded 50 s patch — refused
  as too much, no worker, frame under 500 ms; the most tracks the estimate admits play, peak
  inside the estimate. Control: tails uncharged — admitted, the peak over.
- `kept-voices-long-release`: one track, 128 short notes of distinct pitch and velocity on
  that patch: heard, peak inside the estimate. Control: the budget unbounded.
- `over-the-laid-out-work`: one unit over the ceiling refused at Play, Render WAV… and
  Export MIDI… with no worker and a frame under 500 ms; at the ceiling Play and the WAV are
  made, and Export MIDI… is made of a fixture at the ceiling by repeats with few events
  emitted — the exporter's own limits (262,144 events, 1 MiB) are not this batch's and stay.
  Control: work not counted.
- `long-tails-in-a-zip`: stems that each fit but whose tails pass the zip's size: refused
  before a place is asked for. Control: the archive's size counted without tails.
- `tail-from-a-route-and-a-delay`: many short tracks on a loaded patch whose release a route
  raises and whose delay rings a minute: refused as too much; the most admitted play inside
  the estimate. Control: the tail read from the stored envelope alone.
- `empty-repeats`: one part repeating an empty one-tick pattern past the ceiling, on a loaded
  file: refused, frame under 500 ms. Control: an empty repeat counted as nothing.
- `work-beside-a-long-song`: work at the ceiling beside a song at the minutes' limit: refused
  by the estimate; the most the estimate admits renders inside it. Control: the work's term
  left out.
- `take-ended-over-the-limit`: a take that carries the project over, then Play: refused, the
  take kept. Control: no second judgement. Dropped by Jesse's ruling of 2026-12-08: no row is
  written for it.
- The zip's rows at its events' edge re-fitted to the shared count.

By Jesse's ruling of 2026-12-07 the whole web gate is not run: the groups touched (`sounds`,
`worker`, `files`, `zip`), the workspace's tests and checks, the native gate (evil-synth and
evil-beats are the desktop's), compat on Iroh on the pushed branch.

#### Not in this batch

- The synth term reading 1–2% under a measured peak (#43) — closed here only if step 1's
  measurement re-fits the minutes' terms, and said so.
- A sitting: nothing a person is shown changes but refusals already worded.

**Landed 2026-12-07** as `506a734`, merged into `jesse` as `92c5fde`. Built by an Opus executor
in a worktree of its own; reviewed in code mode by codex and deepseek, one round. **No browser
gate row and no native gate was run**, by Jesse's rulings of 2026-12-07: both run once after
W6, with the rows below that are not yet written. On the tree committed: the workspace's
tests, clippy, the audit and the wasm checks. Compat passed on Iroh on the pushed branch
(Jesse, 2026-12-07). No sitting: nothing a person is shown changed but refusals already worded.

What the building changed in this section:

- Other work landed twice on the same ground while this was built, and the batch was moved
  onto it each time. The count of expanded events and its memory term are that work's, kept
  under its names; the project's own expansion budget is five million on every platform,
  and expansion skips empty patterns, so "a repeat is at least one unit" was dropped. The
  browser's ceiling stays four million beside it: five million is a frame of 607 ms to lay
  out in Firefox, four 461. The term is 387 MiB for five million events.
- The kept voices' budget is 128 MiB, not 64: at 64 repeated long notes rendered two to nine
  times slower on the desktop, at 128 within 3%. A 128-voice song fell from 1,196 MiB to 148.
  Nothing was added to the estimate for it: near the bound the fitted terms hold it (908 MiB
  against 997 at thirteen minutes with the voices full); a short song can pass its own
  estimate (166 against 82) far under the bound. A voice past the budget is rendered again
  from its first note's index, a random LFO's seed depending on it.
- Tails: a one-second note on a 50 s release is 49 MiB a track; 73 such tracks are the most
  admitted (757 MiB against 1,012). A loaded file's tail knows neither project nor tempo and
  takes a delay at its longest. Auxiliary and filter envelopes allocate nothing and are left
  out. The sends' tail is charged on the longest track.
- Tempo work is not linear — each note walks the tempo map from its start (200,000 notes
  against 80,000 changes: 13.4 s natively) — so the zip's limit stays, and Play and Render
  WAV… are judged by the same rule. The first measurement, which read it as linear, had its
  notes before the changes.
- A built-in sound's tail is found once and kept, and asked only for instruments a track
  plays: asking built a kit's sixteen pads for every instrument, 6.6 s for 512 unused ones.
- Rows not written, filed with the deferred gates: `kept-voices-long-release`,
  `over-the-laid-out-work`, `long-tails-in-a-zip`, `tail-from-a-route-and-a-delay`,
  `work-beside-a-long-song`, `take-ended-over-the-limit`. Written: `long-release-many-tracks`
  and its control. The gate's script counts eighty-eight controls in each browser,
  unconfirmed by any whole run.
- **The owed rows, written 2026-12-08.** `over-the-laid-out-work`, `work-beside-a-long-song`,
  `long-tails-in-a-zip`, `tail-from-a-route-and-a-delay` and `kept-voices-long-release`, each
  with its control, in the sounds group; `take-ended-over-the-limit` dropped by Jesse's ruling
  (nothing in the browser ends a take with a preview, so its control cannot fail on the page;
  the native test stands). The absence and sounds groups held in both browsers with their 58
  controls (96 a browser in the gate now); the whole web gate and the native gate were not
  rerun. Measured peaks against estimates, MiB: the work at the ceiling 211 of 362; the work
  beside a song 732 of 1023; the routed and delayed tail 202 of 1020; the 128 kept voices 850
  of 1016, and 1378 with the budget unbounded. Departures: the kept-voices row spreads its
  128 notes twelve beats apart, since the plan's short song cannot pass its own estimate, and
  its control goes over the estimate where the plan expected memory to run out; the work
  beside a song shares one track with it, since a second track's own minutes kept the song
  refused without the work's term. Firefox is heard at 106 to 220 s on these, so the
  kept-voices row waits 450 s. `evil-synth` gained a `gate` feature, off by default, that
  lifts the kept-voices limit for the control; the compatibility workspace was run for it on
  Iroh before the merge. Review: round 102, deepseek and gemini; four findings, two accepted,
  two rebutted by the measured run.

### W6 — the site page `/midi-evil/play/` — DONE 2026-12-08

Part: MIDI Evil and Studio. Issues: midi-evil#9 (W6), #23 (the inventory's failing lines),
#50 (the deferred gates). Two repositories: `midi-evil` (the bundle, its sync, the gates) and
`insiculous_web` (the page, the bundle's record, `npm run verify`). One executor, a worktree
in each, built on each repository's `jesse`.

#### What exists

- The application's own page, `crates/evil-web/index.html`: a heading, a notes toggle and
  section (keyboard notes, what is desktop-only, saving, tested in — the notes and saving
  text generated by two tests of the midi-evil crate, which fail if the page drifts), two
  focus sentinels, the canvas (`role="application"`), the Current paragraph, the live region,
  Leave the editor. The Rust finds these by id (`midi-evil-heading`, `-canvas`, `-current`,
  `-live`, `-enter-first`, `-enter-last`, `-leave`). `html, body` do not scroll: Space, the
  arrows, Home and End are the editor's.
- `scripts/build_wasm.sh` leaves six files in `target/web/dist/`: `index.html`,
  `evil_web.js`, `evil_web_bg.wasm`, `worker.js`, `evil_render_worker.js`,
  `evil_render_worker_bg.wasm`. Names are fixed. The page imports `./evil_web.js`; the Rust
  starts the worker as `./worker.js?<identity>`, which a browser resolves against the
  **document**, not the bundle.
- The site keeps a wasm bundle in a versioned directory never overwritten
  (`public/games/<slug>/vN/`), its fingerprints recorded in `bundle-versions.json` and
  reserved on a shared branch; its tooling (`scripts/lib/bundle-versions.mjs`,
  `postbuild-check.mjs`, `boot-check.mjs`) knows only `games` and `playground`, entry points
  `game.js` and `game_bg.wasm`, and a WebGPU probe. Every gate of `npm run verify` walks every
  built route: one `<h1>`, landmarks, axe at WCAG 2.2 AA, no sideways scroll at 320 px and at
  125% text, no straight apostrophe in prose. Nothing sends a CSP, COOP or COEP.
- `/midi-evil/` says "A browser build is being planned, and it ships only when it is usable
  with a keyboard and a screen reader".
- The inventory after W-A2 (`coordination/web/w-a2-inventory.md`) has no failing line; the
  width handle and the three title bars are absent from the browser and on the page's
  desktop-only list. #23's remaining lines are announced since W1 and W3.

#### Decisions

1. **The page is the site's, the shell is the application's.** `/midi-evil/play/` is an Astro
   page in the site's `AppLayout` (the site's banner, navigation and footer round an
   application shell). Not an iframe: a framed page is refused the save picker.
2. **One source for the shell, and no second copy.** The application's page is cut, at the
   sync, into the bundle directory itself:
   - `shell.html` — everything inside the heading's end to and including Leave the editor
     (the toggle, the notes, the sentinels, the canvas, Current, the live region, Leave) and
     the notes toggle's own script, which today sits after Leave and moves inside the cut;
   - `shell.json` — the bundle's version and build identity, and the ids and text the site
     needs outside the cut: the heading's id and text, the canvas's, Current's, the live
     region's, the started attribute's name, the loading sentence.
   The Astro page imports both from `public/midi-evil/vN/` at build time (`?raw` and JSON);
   there is no fragment under `src/` to drift and no equality check to keep. The page's
   single `<h1>` is rendered by `AppLayout` with the id, tabindex and text `shell.json` gives.
   The site's loader and styles take every id from `shell.json` or from a wrapper the site
   owns; the site's source names no application id by hand, and a site test greps for it.
   Both files are among the bundle's fingerprinted files.
3. **The bundle's base is named once, outside the shell**: `<meta name="midi-evil-bundle"
   content="/midi-evil/vN/">`, written by the page from `shell.json`'s version. The loader
   imports `<base>evil_web.js`; the Rust starts `<base>worker.js?<identity>`. No meta, or an
   empty one, is `./` (the application's own page and every existing row unchanged); a base
   not ending in `/` fails the start in words.
4. **The bundle keeps the site's scheme: a versioned directory, never overwritten once
   reserved.** `public/midi-evil/vN/` holds the five files that are not `index.html`, and the
   two of decision 2. This is how "the bundle's URLs change with its bytes" is met, in place
   of names hashed by content; the worker's identity query stays as the guard within a
   version. A version is a **candidate** until the site's deploy reserves it on the shared
   branch: until then a fix replaces the candidate whole (the sync's `--replace`, which
   refuses a version the reservation branch holds) and its record is rewritten; once
   reserved, a fix is `vN+1`, page and record moved together.
5. **A sync of its own**, in midi-evil: `scripts/sync_web_bundle.sh <vN> <site checkout>
   [--replace]`. It validates `vN` (`^v[0-9]+$`) and every input first; holds the build's
   lock while it takes its snapshot of `target/web/dist/`; refuses a bundle whose files do
   not all carry one build identity, one whose identity is not the tree's (the identity's
   inputs include `index.html`), and one holding the gate's marker; writes into a staging
   directory beside the destination and renames it into place, so an interrupted sync leaves
   nothing a retry trips on; with `--replace`, under a lock of the destination's own, moves
   the old candidate aside, renames the new one in and only then removes the old — and a
   run that finds an aside with no candidate in place puts the aside back before it does
   anything else (its test interrupts after each of the two moves); and prints the `bundles:record` command. It does not build.
6. **The site's bundle tooling learns one more kind**, as data in the table of kinds, not a
   third branch: the path `midi-evil/vN`; its fingerprinted files (the five, `shell.html`,
   `shell.json`); walked with the others. `postbuild-check.mjs`: no `index.html` under
   `public/midi-evil/` (the public tree, not the built routes); the page's meta names a
   recorded bundle whose `shell.json` says the same version.
7. **Starting and failing are said by one owner each.**
   - The Rust, which owns Current and the live region, writes its own start failure there
     ("MIDI Evil did not start: REASON") — today it reaches only the console, from a spawned
     task the loader's `await` never sees — and sets the started attribute on the canvas
     when the editor's first frame is up.
   - The loader owns what happens before the Rust runs: a WebGL2 probe on a throwaway canvas
     ("MIDI Evil needs WebGL2, which this browser did not give."), a failed import, and a
     deadline with neither started nor failed ("MIDI Evil did not start."). Each is written
     to Current and announced once.
   - One state, on the canvas, read and written by both: loading, then started or failed,
     each of the last two final. The loader's deadline sets failed; the Rust reads the state
     before its first frame and, finding failed, does not start and says nothing; a failure
     of the Rust's after failed is not announced again. Rows: a start made slow past the
     deadline that then would have succeeded, and one that then would have failed — one
     announcement, no editor behind the panel.
   - In the failed state the canvas, the sentinels and Leave are `hidden`: nothing inert is
     left in the Tab order; the notes, their toggle and a short panel with the desktop
     install remain.
8. **The notes work without the application.** The toggle's script is in the shell; a row
   opens the notes with the bundle's import blocked.
9. **Leaving with unsaved work asks, by every door.** The application's guard is
   `beforeunload`. If the site swaps pages on the client (a router, view transitions), this
   page opts out, so a click on the site's navigation is a real navigation and the browser
   asks. A row clicks a site link with unsaved work.
10. **It fits.** The document does not scroll while the editor has the keys; when the
    viewport is too short for the banner, the shell and the footer, the workspace scrolls
    within itself rather than clipping. Rows at 320×568, at 125% and at 200% text: the canvas
    has height, Current and Leave are reachable by keyboard and in view when focused, nothing
    scrolls sideways.
11. **The site page has rows of its own, not the application's rows re-aimed.** A probe file
    for the shipped page, beside the others and sharing their helpers through an explicit
    entry anchor (focus the heading, then Tab) and the bundle's base from the meta: the
    nine-step sequence; into and out of the editor past the site's navigation and footer;
    decisions 7 to 10; Play heard with the worker started from the bundle (the page and the
    bundle in different directories, a different release beside the page so a
    document-relative start is seen to be wrong); a visitor's bundle ignores every gate query
    (`fixture`, `shows`, `give`, `files-control`, `picker`, `save-to`, `download`, `read`,
    `write`, `route`) and holds no gate marker — read from the bundle's own URL, a non-200
    answer being a failure. The gate script serves the site's built `dist/` for this group
    with a fresh profile a browser. Controls for the worker's base, the hidden failed state
    and the gate marker.
12. **The site's boot check starts it**: headless Chromium with the flags WebGL2 needs
    there, `/midi-evil/play/`, the started attribute within a deadline and no page error; a
    failed state is a failure in its own words, never a pass. Play is the site rows', not
    the boot check's: CI has no sound to hear.
13. **#50 is this batch's gate**: the rows it names written; then, on a frozen tree whose
    hash is recorded, the whole web gate in both browsers, the site group, and the native
    gate. Any change after that run reruns the groups it touches and records the new hash;
    the controls' count is confirmed; the count of synth sounds is read from the list.
    The site group refuses a served bundle whose build identity is not the frozen
    application tree's or whose files do not match their recorded fingerprints, so a fix
    without a resync cannot pass. The record keeps both repositories' tree hashes and the
    bundle's fingerprints, and the sitting and the promotion are of that artifact.
14. **#23 is closed by the record**: the inventory's totals corrected, Jesse's two rulings of
    2026-12-07 beside the width handle and the title bars, D12's check made against the run.
15. **Two commits a repository, the second after the sitting.** First: the page (linked from
    nowhere), the bundle candidate, the tooling, the gates — on each `jesse`. Then Jesse's
    Orca sitting on the site's preview of that build (`npm run preview`), the nine steps and
    the shown surfaces, Chromium and Firefox. Only after it passes: `/midi-evil/`'s sentence
    and "open it in the browser →", the site README's kind, the Landed record, the
    inventory's and `docs/web-port.md`'s shipped lines; then `dev` (staging, which reserves
    the version) and `main`. If the sitting fails nothing claims it shipped, and a fix
    replaces the candidate.

#### Build

midi-evil:
1. The shell's markers and the toggle's script inside them; the start's failure in words and
   the started attribute; the base from the meta. Native tests of the worker URL's making
   (none, empty, good, no trailing slash); rows for each on the application's own page.
2. `scripts/sync_web_bundle.sh` with a test script: copies; the cut equals the page's;
   refuses a bad version name, a mixed or stale identity, the gate's bundle, a reserved
   version; an interrupted run leaves nothing; `--replace`.
3. The notes' apostrophes: if the site's prose check refuses the straight one, the generator
   writes the curly one and the gate's expected strings change in the same commit.
4. #50's rows; the site group and its probe; the sound count read, not written.
5. After the sitting: the records of decisions 14 and 15.

insiculous_web (read its `CLAUDE.md` and README first; its rules win there):
6. The bundle kind in the tooling, tests first.
7. `AppLayout`'s heading attributes; `src/pages/midi-evil/play.astro`; the loader; styles.
8. The candidate `public/midi-evil/v1/` and its record; the boot check.
9. `npm run verify`, whole.
10. After the sitting: `/midi-evil/` and the README.

#### Gates

- midi-evil: fmt, workspace tests, clippy, the audit, wasm checks; decision 13's run. Compat
  only if a shared crate changes (none is planned).
- insiculous_web: `npm run verify`.
- Jesse's sitting.

#### What the first run may find

- Whether axe and the announce check accept `role="application"`, the sentinels and a hidden
  notes section; whether the site's client-side navigation exists at all; whether Astro
  keeps an inline script arriving through `set:html`; whether headless Chromium on the
  site's CI gives WebGL2 with the flags it has.
Each is reported with what was done; a decision that cannot hold stops the batch.

#### Landed — 2026-12-08

- **Commits.** midi-evil `cafa306` (merged `129d36c`); the site `70888a5` (merged `a460c84`),
  then the site's shipped lines after the sitting. The bundle is `midi-evil/v1`, record
  `157d05fe6e791f852f6dad2d67516c428536c9a6998ee37d6ac6bf38bc233fa5`, build identity
  `midi-evil-build-06bafa1c17f8d9fce6f2e8d688970dd7`; frozen trees `eddb48f6` (midi-evil) and
  `d333b64b` (the site).
- **The whole web gate** ran once, both browsers, thirteen groups, 17,824 s, on the tree before
  review: every row held and all 182 controls (91 a browser, the count confirmed) failed as
  they must, but for `long-release-many-tracks` in Firefox — the 73 admitted tracks are heard
  at 123 s there, the worker at 757 MiB of an estimated 1012. The bound holds; the row's wait
  is 180 s and the slow render is filed. After review's ten fixes the page, matrix, sounds and
  site groups were rerun in both browsers and held with their 52 controls. The whole gate was
  not rerun on the committed tree.
- **The native gate** passed, every sequence, on `jesse` at `6d7d26d`, before this batch's
  changes to the application crate (a start's failure sentence, the worker's address), and
  again, every sequence, on the shipped tree at `d1bb9ff` the same day. Compatibility was not
  run: no shared crate changed.
- **The site**: `npm run verify`, whole, on the first commit and again on the shipped lines.
- **The sitting**: Jesse, 2026-12-08, the site's preview of the committed build, passed
  (unitemised).
- **D12's inventory.** The browser shows Song and Notes; every line of
  `w-a2-inventory.md` that is shown has a row in a group that held in this run, and its
  failing count is 0. Held back and listed on the page as desktop-only: the Mixer, the Synth
  view, the Keyboard view, the Pads view, the Notes view's automation lanes, relinking a MIDI
  file, moving a window by its title bar, resizing the side panel — each filed. The site group
  asserts on the shipped bundle that no gate query changes anything and no gate marker is
  present, and that Play's render runs in a worker started from the bundle.
- **Review.** Plan rounds 99 and 100 (30 findings); code round 101 (codex, deepseek, gemini:
  12 findings, 11 accepted). The fixes after round 101 had no second round; each has a test.
- **Departures.** Versioned directories stand in for names hashed by content. The start's
  deadline was not made settable for a row; a unit test of the timer and a real-time row hold
  it. The page was noindex and unlinked until the sitting.
- **Not done, filed.** Six rows of the deferred gates (four need a control in the platform's
  estimate; `kept-voices-long-release` needs a seam in a shared crate;
  `take-ended-over-the-limit` cannot fail on the page). Safari. Relink MIDI… in the browser.
  The spike branch and its harness, kept until this shipped, can now go.

#### Not in this batch

Safari; a service worker or offline use; names hashed by content; any new editing surface;
the main navigation; a devlog post.

## The Automation panel by keyboard, announced, and shown in the browser (`#21`) — DONE 2026-12-09

Settled on paper 2026-12-08 after rounds 103–105 (`rebuttal-1.md`, `rebuttal-2.md`, `rebuttal-3.md`). Author: Claude (planner). Base: `jesse` at `d1bb9ff`.

### Why this one first

The first web release holds back five surfaces (D12): Mixer, Synth, Keyboard, Pads and the Notes
view's Automation panel. The panel goes first because it sits inside a view the browser already
shows, and because it holds **both** pointer-only lanes: the MIDI lanes (`automation.rs`) and the
"Mixer (native)" lane (`mixer_automation.rs`), which `automation::show` draws in the same panel.
The Mixer view itself (`mixer.rs`) draws no lane. So once this lands, issue #17's "automation lane
is a pointer-only painter" is answered and the Mixer view is left with standard controls only.

### What is there today (read at `d1bb9ff`)

- `automation.rs` `show_lane` and `mixer_automation.rs` `show_lane` are two copies of one editor:
  a `click_and_drag` painter, `selected: Option<usize>` holding an index into the sequence's
  underlying event list (pitch bends, aftertouch, controllers, or mixer automation), click to
  select or add, drag to move, and a Delete consumed in the draw when the painter has focus.
  They differ in the value type (`i32` / `f32`), the value range, the line drawn between points
  (stepped / linear) and the pitch-bend zero line.
- Both register with `custom_editors` and publish a `Canvas` node named by
  `speech::describe_lane` ("Automation lane, Pitch bend, 1 point"). Neither is in
  `app/keys.rs`'s dispatch; neither has a cursor a key can move.
- The selection index is never reconciled: an undo, a take or a whole-sequence command leaves it
  pointing at whatever now sits at that index, or at an event of another lane (then
  `selected_index` drops it silently).
- The panel's other controls are egui's own: the lane, controller, ramp-grid and mixer-parameter
  combo boxes, the Note and CC drag values, the inspector's Tick and Value drag values, "Delete
  point" and "Ramp to next". None of the drag values or combo boxes carries a name
  (`Accessible::named`).
- The browser leaves the panel out: `Shown::Automation` in `platform.rs`
  `LEFT_OUT_OF_THE_BROWSER`; the matrix row `r4-no-automation-lane` and the page rows assert its
  absence; the site page lists "automation lanes" as desktop-only.

### Design

#### 1. One lane editor, two adapters

A new module `crates/midi-evil/src/lane.rs` (with `lane/edits.rs`, `lane/cursor.rs`,
`lane/drawing.rs`) owns everything the two copies share: the painter, the pointer gestures, the
cursor, the commands, the outcomes and the focus ring. Each lane kind supplies a small adapter:

```rust
/// What a lane editor needs from the events it edits. Positions are within the lane's own
/// points, in tick order, never indexes into the sequence's event list.
pub trait LanePoints {
    fn points(&self) -> Vec<LanePoint>;                       // tick + value as f64
    fn insert(&mut self, tick: u64, value: f64) -> usize;     // returns the new position
    fn replace(&mut self, position: usize, tick: u64, value: f64) -> usize;
    fn remove(&mut self, position: usize);
    fn range(&self) -> RangeInclusive<f64>;
    fn step(&self) -> f64;        // one Up or Down
    fn large_step(&self) -> f64;  // one Shift+Up or Shift+Down
    fn is_whole(&self) -> bool;   // values are rounded to whole numbers
    fn resting_value(&self) -> f64; // what a first point is given
    fn joined_by(&self) -> Join;  // Stepped or Linear, for the line drawn
    fn value_words(&self, value: f64) -> String;
}
```

`automation.rs` keeps the lane choice, the controls row, the warnings, the inspector and "Ramp to
next", and implements the adapter for the four MIDI lanes; `mixer_automation.rs` keeps its
parameter combo box and inspector and implements it for the chosen `MixerParameter`.
`automation/points.rs`'s and `mixer_automation.rs`'s add / update / remove functions become the
adapters' bodies, **behind one projection**: the lane's points are the events that pass its
filter, sorted by tick with ties kept in stored order, each carrying the index of its event in
the sequence's shared list. A stored list need not be in tick order — a loaded `.evil` file or
`Project::copy_pattern_events` can leave it otherwise — so a position is never "the nth matching
event": every operation goes position → that point's backing index → the list, and the position
it returns is found again in the projection made after the edit. Inserting does not assume a
sorted list either. Tested on a lane stored as `[tick 960, tick 0]`. Every operation is
tested with another controller's, another note's or another parameter's events lying before the
target in the list, since with one lane alone position and index are equal and a missing
translation passes.

**A value-only edit never reorders.** `replace` with an unchanged tick writes the value in place;
today's `update_ordered` removes and reinserts after every event at that tick, which would carry
a CC 6 past the RPN deselect that follows it. Only a change of tick moves the event, to after
the events already at the new tick, as an insert does. Tested on an interleaved RPN sequence
(CC 101, 100, 6, 101, 100 at one tick) through a value nudge and a MIDI export.

"Ramp to next" is the lane's own command, written once over the adapter's operations and not
over the controller list: it removes the points strictly between the cursor's point and the
next, by position from the last to the first, inserts the interpolated ones, and sets the
keeper to the position of the point it ramped from, found by that point's backing event and not
by tick and value. So it never reads as a change nobody accounted for, and never lands on a
twin. Tested with a twin of the starting point, with another controller's events first, and on
a list stored out of tick order.

An Add or a Later has two bounds, both tested: inside a pattern it never writes a tick at or
past the pattern's length (`Pattern::validate` rejects such an event and every later save would
fail) — the search for a free grid step stops there and the command is refused with the
end-of-pattern words; and ticks are added with `checked_add`, so on a unique timeline a step
past the end of a `u64` is refused the same way, never wrapped to the start.

**A mixer parameter that is no longer there.** A redo, or a change in the Mixer view, can remove
the insert the lane was showing. The draw already falls back to Channel gain; that fallback
moves into the one function that builds the adapter, so a key arriving before the draw gets the
same lane the draw is about to show, with no cursor. No adapter is ever built for a parameter
`mixer_automation::targets` does not list. Tested: an insert removed by redo, then a lane key in
the same frame — no panic, no event written for the vanished parameter.

The adapter is built where it is used — in the draw and in `lane_key` alike — from the project,
the roll's context and `AutomationState`, by one function, so the mixer lane's resting value (the
parameter's current value, from `mixer_automation::targets`) is available to a key as well as to
the pointer. `points()` is read once per frame or per command and passed on as a slice.

Shared, once, in `lane/`: `point_at`, `point_position`, `value_at`, `value_position`, `position_to_tick`,
the grid drawing and the gesture code exist once, in `lane/`. The two
`…takes_delete_only_with_focus…` tests cannot stay as widget tests, since the draw stops
consuming Delete (section 4): they move to the app harness and go through `dispatch_keys`, as
the roll's Delete tests do, and a widget-level test keeps only focus-taking and pointer
selection. The hit radius rises from 9 to 12 px, a 24 px target (WCAG 2.5.8).

Steps: pitch bend 128 and 1,024 (of 16,384); every 0–127 lane 1 and 16; a mixer parameter one
hundredth and one tenth of its range, or 1 and 4 when whole. Values clamp to the range.

#### 2. The cursor is a position kept by whoever changes the list

`lane/cursor.rs` holds a keeper of the same shape as `piano_roll/cursor.rs`, over `LanePoint`
instead of `Note`: a context (document, track, part, pattern, and **which lane** — the MIDI lane
kind with its controller or poly note, or the mixer parameter), the cursor's position, and the
points as last seen. The lane's own edits set it; a change of context clears it silently; a
change nobody accounted for (undo, redo, a take, MIDI import into the track, "Ramp to next") is
followed only when the cursor's point was unique by tick and value before and occurs once after,
and otherwise resets it with the roll's own words, "The selection was reset."

`CursorKeeper` is made generic rather than copied: `CursorKeeper<Item, Context>` with two rules
passed in — how an item is followed, and which change of context is a silent clear and which a
reset that is said. The roll keeps its start-and-pitch fallback and its rule (another pattern
under the same part is a reset); for the lane, another lane kind, controller, poly note or mixer
parameter is the person's own choice and silent. The roll's tests must pass unchanged; the lane's
cover a switch of kind and of controller with a cursor. The lane's context needs the document
count, which `automation::show` is not given today: it is passed in beside the roll's state.

**Undo and redo restore the lane cursor, as they restore the roll's.** `EditorSelection` gains
the lane's context and position, so Up, Ctrl+Z, Up edits the same point three times and nothing
is reset. A restored position that no longer exists in the restored project is a reset, said.
Undo never changes which lane is shown: a snapshot's lane cursor is restored only when its
context is the lane now shown; otherwise the shown lane's own cursor is reconciled like any
change nobody accounted for. Tested: an edit, a switch of lane kind, one Ctrl+Z.

**The keeper is reconciled before the cursor is read, every time** — at the start of `lane_key`,
before an inspector field or button writes, in the draw, and where a snapshot is taken
(`current_selection`, as the roll is reconciled there), so a take that ends and an undo in one
frame never store a stale position for redo to restore (the roll's take-undo-redo test, for a
lane cursor). Dispatch runs before the draw, so
without this a Ctrl+Z and a Delete arriving in one frame would delete whatever sits at the stale
position. Tested in both orders (Delete then Ctrl+Z; Ctrl+Z then Delete; Ctrl+Z then a nudge),
and across a change of context inside the frame.

#### 3. Commands, chords and outcomes

`lane/edits.rs` mirrors `piano_roll/edits.rs`: a `LaneCommand` enum with `ALL`, `chord()`,
`from_key()`, `repeats_when_held()`; pure functions from (points, cursor, command, grid) to the
new cursor and an `Outcome`.

| command | chord | does | at the edge says |
|---|---|---|---|
| Previous / Next | Left / Right | cursor to the point before / after; with no cursor, Right takes the first and Left the last | the roll's words |
| First / Last | Home / End | cursor to the first / last point | — |
| ValueUp / ValueDown | Up / Down | the point's value by one step | the roll's "cannot go higher / lower" words |
| ValueUpFar / ValueDownFar | Shift+Up / Shift+Down | by one large step | the same |
| Earlier / Later | Ctrl+Left / Ctrl+Right | the point's tick to the nearest grid step (a sixteenth, the pointer's snap) in that direction that this lane holds no other point at, kept inside a pattern's length; it passes its neighbours without ever stacking on one, and the cursor stays on it | the roll's "cannot move earlier / later" words |
| Add | Enter | a point at the first grid step after the cursor's point that this lane holds no point at, with the cursor's value; with no cursor, at the first free grid step from tick 0, at the lane's resting value (0 for pitch bend, the parameter's current value for a mixer lane, 0 otherwise). A key never makes two points of one lane at one tick: the later would silently override the earlier when the events are thinned | the roll's "nothing added: the pattern ends here" words |
| Delete | Delete | removes the cursor's point; the cursor goes to the point that followed it, else the one before — its position worked out after the removal, as the roll's `delete_at` does (tested at the first, middle and last of three) | "Select a point first." |
| ClearSelection | Escape | clears the cursor; says "No point selected." Without a cursor Escape is egui's | — |
| ReadTransport | I | the transport, as in the roll | — |

The words are `speech::describe_outcome`'s own wherever the meaning is the same, read from that
one source and never retyped (this table paraphrases; `speech.rs` is the text); where the roll
says "note" or names the roll's commands the lane has a sentence of its own: the lane's outcomes
are described by a `describe_lane_outcome` beside `describe_outcome`, which shares the roll's
text for the edges and has its own for no selection ("Select a point first."), an empty lane
("No points yet.") and a cleared cursor ("No point selected."). A lane never says "note" or
"Quantize"; a test runs every command with no cursor, in an empty lane, and Escape with a
cursor, and reads the words. The gate rows read the same constants the crate's tests do.

The pointer and the Tick field may still put two points at one tick, as they can today; that is
left alone here.

Moves and nudges repeat when held; Add, Delete and Escape act on the first press only.

**Every edit has a command that is not a chord (D14).** The inspector row under each lane
already has Tick, Value and "Delete point"; it is drawn with or without a cursor and gains
"Previous point", "Next point" and "Add point", always available, and "Earlier" and "Later".
The first two are how a pointer selects one of two points that overlap, which the canvas's
nearest-point rule cannot. Every button runs the same command path as its key, announcement
included. **A button says where it left the cursor**: focus stays on the button, the canvas is
not focused, and a move or a nudge has no outcome words of its own, so nothing would be heard.
As `piano_roll/toolbar.rs` does for the roll, a command run from a button announces the
resulting point's description beside any outcome ("Added. Point 2 of 3, bar 1 beat 2, value
64"). Without a cursor, Earlier, Later and Delete point are refused, not disabled: they go
through `Refusable` with a new `Unavailable::NoPointSelected` ("Select a point first."), so they
stay Tab stops in the browser and the every-disabled-button-says-why test holds. A test
activates each button. The Tick and Value drag values are named ("Point tick", "Point value"),
shown only with a cursor, and write through the adapter, so the cursor stays on the point they
edit. A drag of either field is one history gesture (`controls::dragging`, drag start to drag
stop), as a drag on the canvas is; tested with one Ctrl+Z after a field drag.

#### 4. Where the keys are taken

`app/keys.rs` gains the lane as a third editor beside the roll and the arranger.
`AutomationState` records the drawn lane's `widget_id` (one of the two painters is drawn at a
time; both report through `AutomationState`). In `dispatch_keys`:

- `lane` is `Some` when the view is Notes, the panel is shown and drawn, tracks exist and no
  popup or window is up;
- `LaneCommand::from_key(...)` is filtered by the lane holding focus, tried after the roll's and
  the arranger's (only one of the three can be focused);
- `track_gesture`'s last argument also takes the lane command's `repeats_when_held`, **which is
  where "a hold is one undo entry" lives** — no new mechanism;
- a new `lane_key`, the twin of `roll_key`: `record_pending_edit`, snapshot, run the command
  through the adapter for the sequence the roll's context names, set `dirty` and `status`
  (`automation::edit_status`), `record_key_edit`;
- `editor_focused` and the Tab and Escape handling treat the lane as they treat the roll: Tab
  leaves it; Escape with a lane cursor is the lane's, and egui's drop of focus is undone the same
  way it is for the roll. That needs what the roll has and the lane lacks: `AutomationState`
  gains `had_focus`, set where the lane is drawn as `roll.had_focus` is, read by the dispatch's
  Escape restore; and the draw calls the announcer's `focus_lost` when the lane had focus and
  has it no longer, so a held key's resting name is not left unpublished. Tested: Escape with
  and without a cursor; a click on the roll while a lane key is held.

The draw no longer consumes Delete: Delete has one owner, the dispatch. The painter takes focus
on a primary click or a drag start, as now, and is a Tab stop in the editor region after the
panel's controls row (F6 reaches the region; Tab reaches the lane). A focused lane draws the
roll's focus ring.

A pointer click on a point sets the cursor through the keeper; a click on empty lane adds and
sets it; a drag moves through `replace`. A drag is **not** one undo entry today — each snapped
step is recorded by the frame — so the lane registers its drag as a history gesture
(`controls::dragging`) from drag start to drag stop, and a test undoes a three-step drag with
one Ctrl+Z.

**The cursor's point is brought into view** after a command run by a key or a button — a move,
an add, a nudge, a delete (`scroll_to_rect`, as the roll's `scroll_to_cursor`). Never during a
pointer drag, where scrolling would move the canvas under the pointer; a refused command leaves
the view where it was.

Both lane scroll areas go through `name_scroll_bars`. The panel's resize handle is named with
`name_resize_handle`, and in the browser the panel is not resizable: `Shown::ResizingTheSidePanel`
becomes `Shown::ResizingPanels` and covers both, so no pointer-only stop is added to the page.

#### 5. What is heard

The focused lane's name is its state, as the roll's is:

- no cursor: "Automation lane, Pitch bend, 3 points" (unchanged — the native gate's R-4 row and
  the lane tests read it);
- with a cursor: "Automation lane, Pitch bend, point 2 of 3, bar 1 beat 2, bend 1024";
  "Automation lane, CC 1, point 1 of 1, bar 1 beat 1, value 64";
  "Mixer automation lane, Channel pan, point 1 of 2, pattern bar 2 beat 1, value 0.25".

Position words come from `speech::position` with the roll's `Meter` and `Origin`, so a pattern
reads "pattern bar…" exactly as its notes do. `value_words` gives "bend N" for pitch bend, "value
N" for 0–127 lanes, and for a mixer parameter "value" with as many decimals as its ordinary step
needs to be told from the next **and its range's lowest value needs to be read truly** (gain 0.01
reads two; chorus depth's 0.0003 reads four; a delay time whose range starts at 0.001 reads
three), or a whole number when `is_whole`. A test walks every automatable parameter: its minimum
does not read as zero unless it is zero, and one step from any value changes the words. Names and outcomes go through the `Announcer` under its existing rule (an outcome
first, the name the frame after; a held key rests the name and publishes once at release).

The hint line under the controls changes from "Click to add · Drag to move · Delete to remove ·
…" to name the keys as well, and the key help window gains a lane section built from
`LaneCommand::ALL` the way `roll_key_help_on` is built, so the help and the dispatch cannot
disagree. The lane's canvas node carries the same text as its description
(`speech::lane_key_help_on`), as the roll's canvas does. The key help is shared with the
browser's page, whose notes a test holds byte for byte: the lane's section is written only where
the platform shows the panel, so in A-1 the page and its test are unchanged and nothing in the
browser describes a panel it does not show. `Shown::ResizingPanels` keeps the left-out sentence
the side panel's handle has today; A-2 rewords it.

The panel's unnamed controls get names: "Automation lane kind", "Poly aftertouch note",
"Controller", "Controller number", "Ramp grid", "Mixer parameter". `surface_names_tests.rs` is
extended to the panel with each lane kind chosen.

#### 6. Accessibility notes against WCAG 2.2 AA

- 2.1.1 Keyboard: every pointer gesture (select, add, move in time, move in value, delete) has a
  key and a button or field.
- 2.5.7 Dragging: the buttons and fields are the single-pointer alternative.
- 2.5.8 Target size: a point's hit circle becomes 24 px, and Previous point / Next point select
  without the canvas.
- 2.4.7 Focus visible: the roll's ring, on the lane.
- 4.1.2 / 4.1.3: name and outcome as section 5.

#### 7. The browser

After the native batch's sitting passes:

- `Shown::Automation` leaves `LEFT_OUT_OF_THE_BROWSER`; `speech::left_out_name` and
  `shown_tests.rs` follow.
- The page's static keyboard notes (evil-web's page, held by its test) gain the lane's keys; the
  desktop-only list loses "automation lanes".
- Ctrl+Left / Ctrl+Right are already the roll's in the browser under the hotkeys ruling; the lane
  uses the same chords with the same meaning, so no new key is taken from the browser.
- The gate's own lists follow: `lanes` joins `every_group` and gets a deadline in
  `web-app-gate.sh`; `web-app-page-rows.mjs` moves "Automation" from `LEFT_OUT` to `NOW_SHOWN`.
- Gate rows, written in a new group `lanes` (`web-app-lane-rows.mjs`): the buttons' path with no
  chord, focus staying on the button (Next point, Later, Add point and Delete point each heard
  with the resulting point's place, tick and value; a refused Delete point saying why); a held nudge in
  a 20,000-point lane, its frames printed and judged against the roll's bound; reach the lane by Tab;
  add, move in value and time, delete, each with its announcement, in a MIDI lane and in the
  mixer lane; hold Right across many points and hear one name at rest; undo after a lane edit
  says the reset or follows; the matrix's `r4-no-automation-lane` becomes the applicable R-4 row
  (Delete in the roll leaves the lane's point; Delete in the lane leaves the roll's note).
- The site: a v2 bundle (v1 is reserved), and `/midi-evil/play/`'s and `/midi-evil/`'s lists of
  what the browser build leaves out lose the Automation panel. A site commit of its own in
  `insiculous_web`.

### Batches

**A-1 — native.** Sections 1–6: `lane/`, the generic keeper, the dispatch, the names, the help,
the tests, and native-gate rows (a `lanes` sequence: reach, add, value, time, hold, delete, undo;
the mixer lane; R-4 both ways). Touches only the `midi-evil` crate — no shared crate, so no
compat run. Gates: `cargo fmt`, `cargo test --workspace`, `cargo clippy --workspace
--all-targets -- -D warnings`, `scripts/check_wasm.sh` (the panel still compiles for wasm32,
still left out), the native gate (debug build, desktop unlocked). Then code review, then Jesse's
Orca sitting on the desktop build.

**A-2 — browser.** Section 7. Gates: the same cargo gates, `check_wasm.sh`, `test_wasm`, and the
web gate's `lanes`, `matrix`, `page`, `absence`, `keys-and-bridge` and `site` groups in Chromium
and Firefox — every group the batch adds or whose subject it changes (see the question below).
Then code review, Jesse's sitting in the browser, and the site's v2 commit.

Tests the executor must write, by behaviour: each command's edit and every edge outcome as pure
functions; the cursor followed and reset (twin points at one tick; a point removed by undo;
another lane's events changing the underlying list without moving this lane's cursor; every
edit with another lane's events before the target); undo and redo restoring the cursor; a held
nudge is one undo entry; Delete and Ctrl+Z arriving in one frame run in order; Delete with the
roll focused never touches a lane point and the reverse; Escape with and without a cursor; keys
refused behind a popup; the panel's names.

### Out of scope

The Mixer view's faders and inserts (#17, next), the Synth, Keyboard and Pads views (#18–#20),
range selection of several points, copying points, a text review of the lane (#25), Mac bindings
(#24).

### Questions for Jesse — ruled 2026-12-08: yes to all four

1. **Order.** Automation panel (#21) first, then the Mixer view (#17), then Keyboard (#19), Pads
   (#20), Synth (#18)? Recommended: yes — each is smaller for the one before it.
2. **Enter with no cursor adds at the first free grid step from tick 0**, not at the transport's
   position. Recommended: yes, as the roll adds middle C at tick 0; Later or the Tick field moves
   it. It never lands on a point already there.
3. **A-2's browser gate.** The 2026-12-07 ruling deferred all browser rows to the end of W6,
   which has passed. Recommended from here: a batch runs only the groups it adds or changes
   (here `lanes`, `matrix`, `page`, `absence`, `keys-and-bridge`, `site`), in both browsers, and the whole gate is not rerun per batch.
4. **One site release per surface** (v2 for this panel), or hold the bundle until several
   surfaces have passed? Recommended: one per surface; D12 says the page shows what has passed.

### Landed — A-1

A-1 landed on `jesse` at `9a71204` on 2026-12-09 (the batch is `c46a4e6`). The cargo gates ran on
the batch's tree: fmt, the workspace's tests (715 in the application's crate), clippy, the
package audit, the wasm check and the wasm tests. No browser row ran, and no shared crate
changed, so `compat/` was not run. **The native gate ran after the merge, not before it**: the
batch's message says it had run, which became true the same day when Jesse ran it on the merged
tree and it passed with its six lane rows. The planner's error — a runner was handed over whose
message claimed a gate that had not yet run.

The code review is `review/web-automation/code-rebuttal-1.md`: rounds 106 and 107, eleven
findings, eight taken, three refuted as the planner's own artifact (a diff sent in two halves
that could not compile apart). What review changed: a hidden panel's lane no longer takes a key
for one frame; the status names the lane that was resolved, not the mixer parameter remembered;
a cursor that undo restores is scrolled into view; Ramp says the parts it reached; a held key's
undo entry ends when focus moves to another editor.

One thing the plan did not have and the build showed: the lane was some twenty-five Shift+Tabs
from the roll. The Automation panel is therefore a fourth F6 region. **The sitting passed on
2026-12-09** (`review/web-automation/a1-sitting.md`; Jesse: "sitting passed, F6 on the lane is
good"; the point's wording and the reach of every control not itemised).

Known and left: after focus moves between editors in the middle of a hold, the repeats that
continue in the second editor are an undo entry each. Filed from the batch: `#65` (a list item
chosen by an accessibility press leaves its list open) and `#66` (the pointer and the Tick
field can put two points at one tick; the keys cannot).

### Landed — A-2

A-2 landed on `jesse` at `faad9d9` on 2026-12-09 (the batch is `5d97101`), and the site's half on
the site's `jesse` at `af26a45` (the batch is `f394309`): bundle v2, a candidate recorded and not
reserved until the site's own deploy, with `/midi-evil/play/` asking for it and `/midi-evil/`
naming the lanes.

Run on the batch's tree: the cargo gates (723 tests in the application's crate), the package
audit, the wasm check and tests, the probe self-check, and in Chromium and Firefox the `lanes`,
`matrix`, `page`, `absence`, `keys-and-bridge`, `site` and `surfaces` groups, their controls
failing as they must. The site's `npm run verify` ran whole on the site's branch and again on a
trial merge with the site's `jesse`, which had moved under it. **Not run: the whole web gate, and
the native gate** — though two things changed on the desktop: the editor's panel draws under a
stable id, and Start composing names four regions. No shared crate changed.

Three faults the plan did not foresee, found by driving the panel and fixed on both platforms:
the Notes view's Automation toggle lost the focus as it showed the panel, because the bottom
panel shifted every id in the editor; the side panel's Automation button changed the view and
said nothing; the four lists the lane's controls open were unnamed.

The code review is `review/web-automation/code-rebuttal-a2.md`: rounds 108 and 109, three
findings, all taken. Start composing still named three regions, a miss of A-1's, where the
fourth arrived; the regions are now listed in one place. The held nudge on a 20,000-point lane
is timed from press to release and judged twice — the slowest twentieth against the 50 ms frame
bound, the longest frame against twice it. In three Firefox runs back to back the longest frame
was 42, 35 and 51 ms and the slowest twentieth 33 to 34 ms; Chromium draws the same hold at
17 ms. One late frame is the scheduler's; a lane that slowed would move the twentieth.

**The sitting passed on 2026-12-09** (`review/web-automation/a2-sitting.md`; Jesse: "sitting
passed, keep on going", unitemised). Known, filed and left: a pointer drag writes the name on
every frame (`#68`); Escape from an open list leaves nothing focused (`#69`); Tab reaches the
panel's controls before the editor's (`#70`); the line under the canvas wraps and moves the
panel (`#71`); a typed tick says the field, not where the point went (`#72`).

## The Mixer view by keyboard, announced, and shown in the browser (`#17`)

Planned 2026-12-09 (Jesse ruled yes to its four questions that day), built natively the same
day and not committed; recovered and ported to `jesse` on 2026-12-23, when the browser half was
built on it. The two halves are one batch with one sitting and one bundle.

- **One parameter control, two faces.** A dial and a fader share their keys (arrows, Page Up and
  Page Down for ten steps, Home, End), their accessible actions, their value's words and their
  history: a held key or a drag is one undo entry. A gain is a percent wherever it is met.
- **A frame's keys keep their order.** A dial takes its keys as it is drawn, after the key
  dispatch, so a frame ends where its keys meet other input that acts, after a key that moves the
  focus, and around a release; the rest waits for the next frame. The frame after a Shift+Tab takes no
  input, since egui moves the focus back only as it begins.
- **Every control has a name no other has**, and every command says what it did. Focus follows a
  moved insert and goes to a sure place after a removal, an undo or a redo.
- **Automation follows an insert's id** (`#73`), so a move says nothing of it; removing an
  automated insert says its automation stays and drives nothing.
- **Levels are read on demand**, from the last render, for the tracks it was asked for in. Live
  meters are left out of the browser until `#74` (`Shown::LiveLevelMeters`).
- **A control's hover text is not its description.** egui 0.38 makes it so, and every step of a fader
  was then heard with its name again and how to drag it. The description is the unit on the desktop,
  where the value is heard as a bare number, and empty in the browser, where the value says it.
- **The view scrolls to the focus.** egui opens a field for typing only while it is in sight, so
  a value typed into one reached by Tab below the fold was lost. The side panel, already shown,
  had it too. The panels still without it are `#95`.
- **The visitor's wasm budget is 8 MiB.** The pinned compiler took the tree from 6.80 to 7.19
  MiB raw, and the view added 0.03; compressed, it is a little smaller than before.

The gate has a `mixer` group of eight rows with eight controls. Rounds 110 to 114, 116, 118 and 127 to
133.

## The later batches — constraints, not yet sections

Each is the record's step plus what follows. Each gets its files and gates in a reviewed revision of
this file after W0's result, and none starts before that.

- **W1 (`#3`)** — with *The tree today*'s counts; plus the microphone seam (`sample_recorder` behind
  `cfg(not(target_arch = "wasm32"))` with a stub whose `start` returns "not available in the
  browser"); `#10` closes here. The three device-open sites are W3's.
- **W2 (`#4`)** — the CLI under `target/tools/` (D15); the bundle is not synced to the site's
  tracked tree until W6.
- **W-A2 (`#8`, second half)** — W0's web mechanism in `crates/evil-web` and the library, fed by
  D5; the focus boundary; the web binding set and per-surface help (D14). Gate: W0-web's gate in the
  real crate, both browsers, with its own Orca sitting — the scratch harness proved the mechanism,
  not this crate — **and W-A1's rows R-1 to R-17 as a matrix written into W-A2's section**: for each
  row, what drives it natively, in Chromium over CDP, and in Firefox, where the real tree is not
  readable and a row may be the sitting's alone, said in advance and waived in writing where D4
  needs it. The rows that turn on F6 are re-stated on whatever region chord a person finds a
  browser leaves alone. D11's "same bar" means the same rows wherever a driver exists and a named
  human row where none does; W6 re-runs the matrix before its inventory.
- **W3 (`#5`)** — all three device-open sites gesture-gated, and the gate is **one gesture per
  site**: click Play, press a pad, press a piano key, each audible in Chromium and Firefox. (The
  pads are held back from the first page under D12; their site is still gated and tested, so
  showing them later is not an audio batch.)
- **W5a (`#7`, first half)** — the byte interfaces in the shared crates (D10). The old path-based
  signatures stay as thin wrappers over the resolver, so nothing outside this workspace breaks, and
  `compat/` is verified on Iroh as part of the gate.
- **W4 (`#6`)** — the Web Worker (D10). Gate, on wasm, with in-memory inputs and outputs: a long
  *single-track* render keeps the page answering within a stated frame-time bound, measured and
  quoted; a WAV-recovery draft computed from in-memory bytes completes in the worker (picking is
  W5b's). The worker's failures are part of the batch, not an afterthought: a trap, an
  out-of-memory or a missing source ends in a visible, announced error with the export usable
  again; a render can be cancelled; a maximum render length is stated and enforced; and the gate
  includes a forced worker abort and a missing source.
- **W5b (`#7`, second half)** — the browser's dialogs, saves and downloads, with D13's ownership
  rule. Gate: the record's round-trips, plus edits, a MIDI take, a replaced document and
  overlapping saves while a completion is pending; and the end-to-end render and recovery, picked
  file to download.
- **Raised in W-A1's review and owed to these sections when each is written** — none settled
  here: *W1* — the library split moves `speech.rs`, `announcer.rs` and the rest of W-A1's
  modules with every other module, so `evil-web` reads D5's strings from the library and never
  copies them. *W2* — `target/tools` is ignored, so CI and a fresh checkout have no CLI; the build
  script installs the lock's version there when it is absent **or is any other version**. *W3* — the MIDI port sits on a shown surface, and Web MIDI is absent in
  Firefox and permission-gated in Chromium: it gets named, announced states for unsupported, denied
  and granted, each with a row. Gating a pad and a piano key means reaching surfaces D12 hides; either the gate is Play alone and the others are gated when first
  shown, or the test route is itself something W6 asserts absent. *W4* — the worker is very likely a **second wasm artifact**, built from the
  render crates with its own entry and glue, because the application's module binds to a window
  and a document a worker does not have; a smoke test settles it before the section is written,
  and D10's "the same wasm module" is corrected with it. The frame-time bound and
  the maximum render length are numbers its section states, with the copy-or-transfer of the PCM
  and the worker's start-up time inside the gate, and a render over the limit an announced refusal
  rather than an error; cancellation is terminate-and-respawn or a checked generation, with a row
  for cancelling at the last moment.
  *W5a* — its gate lints the shared crates for `wasm32` with `-D warnings`, which W1 could not (`evil-project`'s `drop(file)` in the atomic save is the one known failure); the path-based wrappers do not exist on `wasm32`, so a missed conversion fails to compile
  rather than at Play. *W5b* — `beforeunload` while the document is unsaved or a save is in flight, and a
  keyboard-operable, announced discard prompt for New and Open, both in its scope and gate and
  asserted again in W6; how a probe opens and saves a file in a browser at all, since the file
  pickers are browser UI no driver operates: a test-only open-from-bytes seam that W6 asserts is
  not reachable by a visitor, or sitting rows with their waiver; a failed or partial write always
  ends the in-flight state, with a retry row; the same file open in two tabs; and whether answering "yes, the file was kept" may
  clear the unsaved state at all, or a download is only ever "exported, unverified" — D13's own
  open question, and Jesse's to rule. *W-A2* — text reaches the page only as `textContent` and
  attribute values, with a row for a track named with `<`, `&`, a newline and a direction override.
  *W6* — the bundle's URLs change with its bytes, or a returning visitor's cached glue meets a new
  wasm.
- **W6 (`#9`)** — D12's inventory gate, the nine-step sequence in the browser with both kinds of
  evidence, and `insiculous_web`'s `npm run verify`.

## The record's corrections

Committed to `docs/web-port.md` with this plan when it settles, as a dated section in the record's
own style: the split of W-A and of W5 and the new order (D2); W4 is a worker (D10); the shipping
gate is the inventory, with the nine steps as its minimum (D12); the transport's real location; and
*The tree today*'s counts. The milestone's description is updated to match.

W2, corrected with its section (2026-11-25): `build_wasm.sh` has no `--sync` — the bundle reaches
the site in W6; "green in CI" cannot be shown by the batch that adds the workflow, so the first
run is checked after the push and W-A2 waits on it; and the batch runs the application in both
browsers once, clicking nothing, which the record did not ask for.

W3, corrected with its section (2026-11-27): the browser's preview is not played through rodio
— `rodio/wasm-bindgen` stays off, and a preview is one buffer on a context the web entry owns;
the browser's MIDI is written on `web-sys`, not midir's web backend; "press a pad, press a
piano key" leaves the gate with the views D12 holds back; and until W4 a render in the browser
runs on the page's own thread under a limit, which the record did not foresee because it put
the render before the sound. `coordination/web/w3-spike-result.md` is the measurement.

W5b, corrected with its section (2026-12-01): picking is the page's own file input, not
`rfd::AsyncFileDialog`, whose web overlay is unnamed and untrapped, whose write answers `Ok` to
a cancel and whose pick can hang in Firefox; a download's Yes clears the unsaved state (ruled);
W5b is three batches, and every command the record lists comes in with them (ruled); a loaded
sound lasts for the visit and is not restored (ruled), where the record left W5 to decide; the
stem zip is the effort's own stored archive of `Blob`s, not a crate's; and a save that makes a
new file clears a MIDI link inherited from the desktop, as the desktop's Save As does.
`coordination/web/w5b-spike-result.md` is the measurement.

## What is asked of Jesse

1. Settle this plan. **D2** (the order), **D4** (two kinds of evidence), **D10** (a worker, not
   chunking) and **D12** (the first page holds back the patch lab, pads, mixer and automation) he
   ruled on 2026-11-24, as recommended; round 1's twenty dispositions stand with them.
2. `kimi` logged in again on bob-ross, so the next round has its default reviewer.
3. Orca sittings, each short, each booked when its batch reaches it: W0-native and W0-web (done);
   **four in W-A1** — one per batch, and the transport proof that opens W-A1b; W-A2 (which opens
   with the once-or-twice question and the browser-owned chords); W6. W3's audible checks and
   W5b's dialogs are counted when their sections are written.
5. **A written waiver for W-A1c (D4):** Open from the menu and Save As on a new project pass
   through the desktop's file dialog, which the probe cannot drive; those two steps are judged at
   the sitting alone. **Granted by Jesse, 2026-11-24: "settled, yes on the waiver".**
4. The ruling if a half of W0 ends anything but passed.
6. **A written waiver for W5b-1 (D4), granted by Jesse in settling the section, 2026-12-01:** Chromium's real save picker — its cancel, a Save after
   a Save As, where focus returns — and a real file chooser's Escape in each browser are
   reached by no driver; the gate exercises the same write through the origin private file
   system and the same pick through Playwright's chooser, and the real ones are judged at the
   sitting alone.
