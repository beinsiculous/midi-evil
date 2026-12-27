# Probes

Mechanical evidence for the screen-reader gates (plan D4): transcripts an agent can produce and
re-run. They are half of each gate; the other half is a person listening with Orca.

## `atspi-probe.py` and `run-probe.sh` — the native application over AT-SPI

`run-probe.sh` starts MIDI Evil, runs `atspi-probe.py` against it with the script's own
arguments, stops everything it started, and exits with the probe's status. `probe_support.py`
beside them holds what the probe stands on: its isolation check, its event pump, and the sender
that delivers keys to the application's own X window; `probe_tree.py` reads the tree (one line
per node, the walk, where focus is); `probe_expectations.py` holds the checks. The probe finds the
application on the AT-SPI bus, then runs its steps in the order given: it performs actions on
named nodes, delivers keys, checks what each step left, and prints the focused node and the
application's accessibility events in the half second after each key. Run from the repository
root, with a debug build in `target/debug/`:

```sh
coordination/web/probes/run-probe.sh --dump
coordination/web/probes/run-probe.sh --press "Piano roll" --key F6 --key F6 --key F6 \
    --expect "Piano roll" --key Right --key ctrl+Right --key shift+Left
coordination/web/probes/run-probe.sh --press "Piano roll" --focus "Zoom" --key Right --listen 0.5
```

The application opens the tracked fixture
`examples/public-domain/bach-invention-02/bach-invention-02.mid`; `MIDI_EVIL_FILE` and
`MIDI_EVIL_BINARY` choose another file or build.

## `fixtures/` — the gates' projects

One set of tracked `.evil` projects that both gates start from. The native gate opens each by
launch argument; the browser gate's own bundle compiles them in and opens one by `?fixture=`. The
native gate saves into `saved.evil`, so neither gate opens the set in place: `native-gate.sh`
copies it into a private temporary directory at every run, and a run leaves the tracked files
unchanged. `bach.evil` is the tracked Bach invention imported from MIDI, kept as a project because
a browser cannot import a file; `the_tracked_bach_project_is_the_midi_file_imported_note_for_note`
holds it to the import, and W0's main sequence goes on importing the MIDI file itself. The rest:

- `twins` — one track, two identical notes; `bass` — four bass notes; `two-tracks` — one note
  each; `three-notes` — three, the second overlapping the first; `same-pitch-overlap` — two
  overlapping notes at one pitch; `long` — sixty-four one-beat notes, half a minute at 120 beats
  a minute; `tempo` — one note at 90 beats a minute; `lane-point` — two notes and one pitch-bend
  point; `lanes` — two notes, three pitch-bend points (0 at beat 1, 1024 at beat 2, −1024 at
  beat 3), and a Bitcrush insert whose bits and the channel's gain each have one point, for the
  lane rows of the native gate and of the web gate's lanes group; `clean` and `saved` — one note each, nothing unsaved; `arrangement` — two tracks, the
  first playing one shared pattern in bars 1 and 3, the second a unique timeline of one note;
  `bach-at-the-limit` — the Bach invention played again and again from its start and cut at 217
  bars, thirteen and a half minutes, the most of it the browser's render worker is estimated to
  hold (`the_bach_invention_at_the_limit_is_the_tracked_project_played_again_and_cut_there` holds
  it to `bach.evil`); `chords-at-the-limit` — four tracks of four-note chords, one a beat, 246
  bars at 96 beats a minute, at the same estimate; `chords-over-the-limit` — the same a bar
  longer, which the browser refuses to play; `one-track-at-the-limit` — one track of a note a
  beat at 120 beats a minute for sixteen and a half minutes, at the estimate, which the
  track-minute rule before it refused; `pad-and-ten-parts` — a pad of a whole note a bar for
  twelve minutes and ten tracks each playing one bar's part, admitted only because each track is
  charged for its own minutes; `missing-patch` — three notes on a patch file nobody gives;
  `missing-patch-muted` — `long` beside a muted track on such a file; `large-kit` — a drum track
  on `large.evilkit`, which only the gate's `?give=large-kit` gives; `take-over-a-long-render` —
  an empty track a take records into, and eight minutes of a note a beat beside it;
  `quiet-for-a-section` — `three-notes` at 48 kHz, whose section to bar 851, all but its first
  bar silent, is the longest section a WAV admits; `native-only-automation` — `three-notes` with
  three send-gain automation events a MIDI file cannot carry, beside one of gain; `mixer` — two
  tracks named Lead and one named Master, the first Lead's instrument holding two Delays and a
  Bitcrush whose slot its track automates, for the Mixer's rows; `keyboard` — a Lead, a Low an
  octave under it and a drum track, for the Keyboard's; `pads` — one drum track on the built-in
  kit, for the Pads' of both gates; `pads-kits` — that and two more, both on a `drums.evilkit`
  that is not loaded; `synth` — `keyboard` with one note of two seconds on its Lead, for the
  Synth's.

Steps, run in command-line order:

- `--press NAME` performs the first action (click) of the node with that name — this is how the
  probe switches views and presses toolbar buttons without a pointer.
- `--press-in "REGION|NAME"` presses the node named NAME inside the node named REGION — a region
  such as `Side panel` — for names two controls share. `--press` itself refuses a name that
  several pressable nodes carry, so it can never silently press the other one.
- `--focus NAME` gives that node focus through AT-SPI (AccessKit's Focus action). A gate does not
  use it to reach the roll: the roll is reached with F6, as a person would.
- `--key CHORD` delivers a key: an X keysym name (`Tab`, `Left`, `Delete`, `Home`, `F6`, `a`) or
  one of `Enter`, `Space`, `+`, with any of `shift+`, `ctrl+`/`control+`, `alt+` in front
  (`shift+Tab`, `ctrl+Left`, `shift+F6`, `shift++`). Every chord is checked before the first is
  sent; a bad one stops the probe with one line on stderr. A keysym that sits on a key's shifted
  level (`+`, `A`) is sent with Shift added.
- `--burst "CHORD CHORD …"` delivers several chords back to back with nothing pumped between.
  Nothing outside the application can show they were read in one frame, so a burst row shows the
  net result only; the one-frame ordering is proven by the crate's tests, which feed one frame by
  construction: `two_keys_in_one_frame_act_in_the_order_they_arrived` and
  `an_arrow_in_the_frame_after_f6_moves_the_cursor_and_focus_stays` (`app/keyboard_model_tests.rs`),
  and `keys_after_a_tab_in_the_same_frame_never_edit_the_note_being_left`
  (`app/key_dispatch_tests.rs`).
- `--hold CHORD:REPEATS` presses a chord, sends REPEATS further presses of its key 40 ms apart
  with no release between — winit reports each as a repeat — waits, then releases it. It records
  the focused node's name changes while the key repeated and after the release, apart.
- `--set-value NAME:VALUE` sets the value box named NAME (`Velocity`, `Tempo in beats per
  minute`) through AT-SPI's Value interface, which AccessKit turns into the widget's SetValue
  action, as a screen reader's value change would be. Focus does not move.
- `--open-in-running FILE` launches the application a second time with FILE, as opening a project
  from a file manager or a terminal does; the second launch hands the file to the running
  instance through the single-instance socket in the private runtime directory and exits. A
  project opened at launch says so before any listener is on the bus, so this is how a row hears
  a project load; the step waits, up to three seconds, until that load is heard. The probe
  refuses unless that socket is there, and the second launch runs with no display at all — no
  `DISPLAY`, no `WAYLAND_DISPLAY` — and the empty ALSA configuration, so should the hand-over fail
  it can open no window and no device.
- `--pause SECONDS` waits, printing the application's events; `--key-until "CHORD|TEXT"` sends
  CHORD every half second until the focused name contains TEXT (bounded by `--wait`) — Enter on
  the transport readout until a render has finished and it says playing.
- `--screen-reader-after-launch` (not a step: it applies to the whole run) has `run-probe.sh`
  leave `ScreenReaderEnabled` off; the probe shows the application absent from the accessibility
  bus for three seconds, turns the flag on — on the private bus it has just verified — and only
  then looks for the application, as a screen reader started after the application would.
- The expectations check what the last `--press`, `--focus` or `--key` left; several may follow
  one step. `--expect TEXT` fails the run unless the focused node's name contains TEXT;
  `--expect-not TEXT` fails if it does, **or if nothing is focused** — it exists to show focus went
  somewhere else. `--expect-same-name` fails unless a node is focused and its name is what it was
  before that step. `--expect-node TEXT` fails unless some node, focused or not, has a name
  containing TEXT. `--expect-announcement TEXT` fails unless an `object:announcement` raised
  during that step contains TEXT, and `--expect-announcement-count TEXT:COUNT` unless exactly
  COUNT of them do. `--expect-region NAME` fails unless the focused node is inside a node named
  NAME (the regions are named groups: Toolbar, Side panel, Editor); `--expect-description TEXT`
  unless its description contains TEXT; `--expect-value NUMBER` unless the focused node's value,
  the number AT-SPI gives of a dial or a fader, is NUMBER — its unit's words reach the browser
  alone. `--expect-enabled NAME` and `--expect-disabled NAME` read
  the enabled and sensitive states of the one node named NAME. AccessKit's AT-SPI adapter reports
  a disabled state only for roles that can be read-only — text inputs, checkboxes, sliders, combo
  boxes and the like — so a disabled *button* always reads enabled, and these steps cannot show it. After a `--hold`, `--expect-hold-name-changes COUNT` and
  `--expect-release-name-changes COUNT` count the focused name's changes while the key repeated
  and after its release; a step that was not a `--hold` leaves no counts, so these fail after
  one. A failed expectation is one line on stderr and exit status 1. The new steps' arguments
  (`--hold Up:5x`, a count that is not a number) are checked with the chords, before anything
  runs, and a call the accessibility bus refuses is one line on stderr, not a traceback.
- `--expect-quiet SECONDS` waits and fails on any announcement, or on any change to the focused
  node's name, description or value, raised while it waited — the readout's five silent seconds.
  `--expect-changed-name` fails unless the focused name differs from before the step;
  `--expect-unfocused-name-change PREFIX` unless, during the step, a node without focus changed
  its name to one beginning PREFIX. `--expect-all-named` fails if any focusable node or any
  scroll bar has no name, and lists them. `--expect-node-description "NAME|TEXT"` fails unless
  the one node named NAME has a description containing TEXT, or, with TEXT empty, has none —
  which is how a disabled button's reason is checked, since its disabled state is not exposed.
  `"NAME|!TEXT"` fails while the description contains TEXT, which is how the reason is checked
  once the button is enabled: it then has its tooltip for a description, not none.
  Like `--expect`, it waits up to three seconds for what it expects to arrive.
  `--expect-event TYPE` fails unless an event of exactly TYPE arrived during the last step or
  since. `--pause` and `--expect-quiet` set aside, printed apart, whatever arrived before they
  opened, so each counts only its own window; `--key-until` that runs out of time fails.
  `probe_self_check.py` checks without an application that what `--expect-quiet` counts is what
  the probe listens for (`object:property-change` covers the description's and the value's
  changes), and that a description change on the focused node fails a quiet window.
- `--heading TEXT` prints a line into the transcript; `--dump` prints each node as role, name,
  description, value, text, focus states, actions and extents in window coordinates.

**Names that carry state.** The piano roll's name is "Piano roll, " followed by the cursor's note,
so it changes with every key. `--press` and `--focus` therefore take a usable node with exactly
that name first and, when there is none, the usable nodes whose name *begins* with it
(`--focus "Piano roll"`); `--expect` matches by *contains*. `--focus` uses the first of several;
`--press` refuses a prefix that several pressable nodes share — the status line repeats the roll's
name and is itself pressable, so a guess would press the wrong one and say it had not.

- `--application` is the AT-SPI application name, which AccessKit takes from the executable's
  file name (`midi-evil`; a renamed copy of the binary is listed under its new name).
- `--wait` bounds every wait: for the application, its window, and its keyboard focus.
- `--listen` keeps printing events for that many seconds after the last step.

## `native-gate.sh` — the native gate's mechanical half

Runs the native gate of W-A1 (plan § W-A1a, § W-A1b and § W-A1c) and prints the
transcript: first the
refusal rows — the inner entry with the desktop's own environment; one row per clause of its
check, each with every other clause satisfied so only that clause can refuse; a control with all
of them satisfied, which must get past the check; and the probe's own check called without the
launcher — each requiring the desktop's screen-reader flag and settings files to be unchanged;
then W0's sequence, the transport's step included, and its five edges; then the rows found in
W0's review, R-1 to R-22, the automation lanes' L-1 to L-6, and the instrument list's; then, from
`native-gate-arranger-and-files.sh`, which it sources, the record's nine steps, the Song, track
panel and file sequences, and a row for each announced command that needs no dialog — each in a
fresh application. The ninth step, save, is two rows of its own: an edit saved with Control+S to
the file the project was opened from, and a relaunch on that file that finds the edit, both in
the gate's private fixture directory, removed on exit. Open from the menu and Save As on a new
project open the desktop's own dialog, which keys sent to the application's window cannot drive;
those two are the sitting's alone, under Jesse's written waiver. Every step a row names carries an
expectation, so exit status 0 means each key did what the row says. Every row opens a project of
`fixtures/` — the Bach project unless it names another, two identical notes, a bass part, two
tracks — from a copy of the set in a private temporary directory, removed on exit. What keys cannot show from outside (which of two
identical notes a Delete took, a lane point clicked with a pointer) is proven by the crate's
tests, and those rows say so in their titles. Each row is headed with the configuration it ran in;
the other half of the gate is a person performing the same keys with Orca, Wayland-native.

```sh
MIDI_EVIL_BINARY=/path/to/target/debug/midi-evil coordination/web/probes/native-gate.sh
```

Needs only `python3` and `gi` (`Atspi` 2.0), `libX11`, and `dbus-run-session`, which every
desktop has.

### What the session needs, and why the script does what it does

**The application runs under XWayland.** Keys are sent with `XSendEvent` to the application's own
X window, so they can reach that window or nothing. winit ignores keys while its window is not the
X input focus, so the window must keep focus while the probe runs; before every key the probe
waits up to `--wait` for it and stops, without sending, if focus does not come back.

**The window is found by its title and its process.** GNOME's window manager, since GNOME 46, draws
an X application's frame in a window of its own process, `mutter-x11-frames`, gives that frame the
application's title and puts the application's window inside it. A search by title alone finds the
frame first: every key goes to the window manager and nothing moves, and the focus check passes all
the same, because the focused window is inside the frame. So `run-probe.sh` names the process it
started in `MIDI_EVIL_APPLICATION_PID`, and the probe sends keys only to a window with the title whose
`_NET_WM_PID` is that process. A MIDI Evil the person has open has the title and is passed over too.

**Modifier chords arrive modified.** For `shift+Tab` the probe sends Shift's own press, then Tab
with Shift in the event's state, then the releases — all to the application's window. winit 0.30
takes its modifiers from each key event's state field. Proven for Shift and Control: from a
focused button, `Tab` then `shift+Tab` returns to that button; in the roll, `ctrl+Right` moves the
note a snap later where a bare Right would move the cursor to the next note, and `shift+Right` /
`shift+Left` lengthen and shorten it (`native-gate.sh`'s main sequence). Alt uses the same path
and is not yet proven.

**No focus-wide injector, ever.** AT-SPI's own key synthesis (`Atspi.generate_keyboard_event`) is
not offered: it reached nothing in a Wayland-native window, and under XWayland it is XTest, which
on this desktop (Xwayland started with `-enable-ei-portal`) was seen to leave the application and
reach another client. `ydotool`, `wtype` and uinput are never used.

**The accessibility bus must say a screen reader is on.** AccessKit builds no tree until
`org.a11y.Status.ScreenReaderEnabled` is true on the session bus — `IsEnabled` is not enough. The
desktop's own setting is never flipped (the desktop may react by starting a screen reader).
Instead the script runs the application and the probe inside a private session bus:

- `GSETTINGS_BACKEND=memory` is set *outside* `dbus-run-session`. Setting ScreenReaderEnabled
  makes the private bus launcher store it in `org.gnome.desktop.a11y.applications`, and the
  launcher inherits the private bus daemon's environment, not an inner shell's; with the real
  backend the desktop would read `screen-reader-enabled=true` at the next login. Check with
  `gsettings get org.gnome.desktop.a11y.applications screen-reader-enabled`.
- The registry daemon is started by hand: the private bus cannot activate it (the launcher asks
  systemd, which a private session bus does not have).
- The whole run has its own `XDG_RUNTIME_DIR`, a short directory under `/tmp`: the private
  accessibility bus's socket, the application's single-instance socket, its log and its saved
  window state all live there and are removed with it. The path is short on purpose — a long
  runtime directory overflows the socket address and the application refuses to start.
- The private bus runs with `DISPLAY=:99`, a display that does not exist: given the real one, its
  launcher would write its bus address onto the desktop's X root window. The application and the
  probe use the desktop's real `DISPLAY`.

**It refuses to run outside that isolation, twice.** `run-probe.sh` has set the screen-reader
flag, started a registry and launched the application before Python runs, so a check only in the
probe would refuse after the damage. The launcher's inner entry therefore checks, before its first
bus call or child process, and exits 2 with one line on stderr when any fails:

- the settings backend is the in-memory one (`GSETTINGS_BACKEND=memory`);
- its parent process is `dbus-run-session`;
- its session bus is set, is not the desktop's (the address the outer half recorded), and is not
  a per-user bus under `/run/user/`;
- its runtime directory is a `/tmp/midi-evil-probe.*` directory, the one the outer half made,
  owned by the person running it, holding the random token the outer half wrote.

The probe checks again, before it sends anything: the settings backend; the runtime directory's
name, that it is the outer half's, and its token; the session bus, as above; and — a clause only
the probe has — that the accessibility bus is set and not under `/run/user/`. It does not repeat
the launcher's parent check (its own parent is the inner shell) or the ownership check.

**It makes no sound.** The application runs with `ALSA_CONFIG_PATH` naming an empty file in the
private runtime directory: ALSA then defines no device, so a row that starts playback or a take
cannot sound on the desktop, and no MIDI port of the person's is opened. With no device the song
could not play at all, and the transport could not be read playing; `MIDI_EVIL_SILENT_PLAYBACK`,
which `run-probe.sh` sets, has a **debug** build play on a silent clock instead — the same player,
fed to a thread that takes its samples at the rate a device would and drops them — so its
position advances in real time. A release build never reads the variable
(`preview.rs`, `silent_playback_requested`). ALSA's own `null` device was tried first and does not
pace: it took two seconds of audio in three milliseconds.

**It cannot touch a live MIDI Evil.** A second instance hands its file to the first and exits —
but only through the socket in its runtime directory, and this run's is private, so it can neither
join an instance the person has open nor be joined by one they start. On exit it stops the
application and the registry it started and removes the directory. When the probe fails, or the
application dies during the run, the application's log and the session's are printed before they
are removed — a panic is the first thing a gate needs to see.

## `web-probe.mjs` and `web-gate.sh` — the web harness in Chromium and Firefox

The web half of W0 (plan § W0-web) runs the spike's piano roll in a browser: a scratch crate,
`spike/roll-web/` on the `spike/w0-accessibility` branch, that includes the spike's
`piano_roll.rs`, `theme.rs`, `description.rs` and `transport_readout.rs` by `#[path]` and runs them
on `eframe::WebRunner`. Its page carries:

- the canvas: `role="application"`, named "MIDI Evil editor", described by the next element;
- `#midi-evil-current`: the description of whatever egui has focused, in the strings the native
  accessibility nodes carry;
- `#midi-evil-live`: a polite, atomic live region that receives each change;
- `#midi-evil-text-agent`: eframe's own hidden text entry, adopted. While egui edits text — a value
  box reached by Tab is enough — eframe puts the page's focus there, not on the canvas, so the
  entry is named for the control being edited and described by `#midi-evil-current`, as the canvas
  is. It is in the accessibility tree only while egui is editing text and out of the Tab order
  always, and it refuses any focus that arrives while it is hidden (eframe's load-time autofocus
  among them).

Build it in the spike worktree:

```sh
spike/roll-web/build.sh      # release wasm + this repository's pinned wasm-bindgen, into dist/
```

`build.sh` uses the CLI under the main checkout's `target/tools/bin/` (found through
`git worktree list`) and refuses one whose version is not the lock's, or a lock with no
wasm-bindgen entry; never the `wasm-bindgen` on `PATH`, which is the engine's pin. It builds with
an explicit `--target-dir`, binds into a staging directory, and swaps that with `dist/` in one
`renameat2(RENAME_EXCHANGE)` only when everything succeeded, so each *request* a person serving `dist/` makes
gets the old bundle or the new one; a page load is several requests, so reload after a rebuild.
`web-gate.sh` serves its own copy, taken when it starts. The old bundle is kept as
`dist.previous/`.

The page takes these in its query string: `?fixture=empty` (a one-bar pattern with no notes, used
by one part), `?fixture=full` (the same bar with a note on each beat, used by two), `?edge=value`
(a value box as egui's first stop, so leaving the canvas backwards from the text entry can be
tested), `?agent=eframe` (eframe's text entry left as eframe made it — unnamed, a Tab stop at the
end of the page, and autofocused at load — to show what the adoption fixes). A failed start is
written into `#midi-evil-current`.

`web-gate.sh` builds nothing: it serves the spike worktree's `spike/roll-web/dist/`
(`MIDI_EVIL_WEB_BUNDLE` names another) on `127.0.0.1`, runs every sequence of the web gate through
`web-probe.mjs` in headless Chromium and then headless Firefox, each in a fresh browser, then two
negative controls per browser, then the browser-key table, stops the server however it exits, and
exits 0 only if every sequence held and every negative control failed. Run from the repository
root:

```sh
coordination/web/probes/web-gate.sh > review/web/w0/web-gate-transcript.txt
node coordination/web/probes/web-probe.mjs --url http://127.0.0.1:PORT/ --browser firefox \
    --key Tab --key Tab --expect "Piano roll" --key ArrowRight --expect "C 5"
```

Playwright is the site's: the probe resolves it from the working set's
`insiculous_web/node_modules` (`PLAYWRIGHT_FROM` names another `package.json`), with Playwright's
own Chromium and Firefox under `~/.cache/ms-playwright`. It needs Node 24; `web-gate.sh` finds one
under `~/.nvm` when the `node` on `PATH` is not (`NODE` overrides). Both browsers run headless,
always; Chromium's WebGL comes from SwiftShader (`--use-angle=swiftshader
--enable-unsafe-swiftshader`), Firefox's from its software path (`webgl.force-enabled`).

After every step the probe prints where the page's focus is (with that element's `aria-label`,
and whether it is inside `aria-hidden`), egui's focus (the canvas's `data-egui-focus`), the
cursor's place in walk order, the current description, every write the live region received during
the step, Playwright's `ariaSnapshot` of `#editor-neighbourhood` — the link before the canvas, the
canvas, the text entry while it is exposed, the current element, the live region, the link after —
and, in Chromium, the canvas's node and the focused node as the browser computes them
(`Accessibility.getFullAXTree`: role, name, description, focus). Firefox has no such protocol;
there, as in Chromium, the expectations use Playwright's own computation. The steps and
expectations are listed at the top of `web-probe.mjs`.

**What the probe holds, and why.**

- **`--expect` cannot pass where nothing can be read.** It checks the current element's text and
  then the element that has the page's focus: that element must have an accessible name and its
  accessible description must contain the text. The element must be the canvas unless the same
  step names it with `--expect-focus` (an id, or `role:NAME`). The gate's first transcript passed
  with the page's focus on eframe's hidden, unnamed text entry because the old `--expect` only
  checked the canvas when the canvas happened to be focused; two negative controls per browser now
  show the probe failing on that case — `--expect` at the value box with no `--expect-focus`, and
  `?agent=eframe`'s unnamed entry named by its role. A control passes only when the probe
  exits 1 *and* prints the message it exists to show; a step that outlives its deadline exits 3,
  so a hang never stands in for a failed expectation. `--expect-name` asserts the focused
  element's accessible name itself — `--expect` only requires that there be one.
- **Semantics first.** Every page load checks the canvas's role (application) and name, its
  `aria-describedby`, and the live region's `aria-live="polite"` and `aria-atomic="true"`; in
  Chromium also that the browser's tree has a node that is live polite and atomic.
- **Announcements are mutation records.** A `MutationObserver` on the live region records every
  record it is handed, not one read of the text per callback, so a write replaced within one task
  is still counted and a write per key in a burst is counted per key. No-break spaces (the bridge's
  mark on a repeated announcement) are normalised before matching and shown as "repeat-marked".
- **Keys are Playwright's, delivered to the page.** They pass the browser's own shortcut handling,
  so a chord the browser keeps (Ctrl+N, T, W, Alt+Left, F6 among them) is received here and may
  not be in a real browser; those rows of the key table say *needs a person*. The key table puts
  focus on the roll before each chord and says so in the row if it could not.
- **A held key, and its cadence.** `--hold` runs in the page: one `requestAnimationFrame` loop that
  dispatches one `keydown` per frame on the canvas — the first plain, the rest `repeat: true` —
  and, at the start of each next frame, records the cursor's place, the current description and
  the live-region writes since the last frame. The run then requires the cursor to have moved one
  note per frame and the last write of each frame to be the cursor's note. At the 60 Hz the
  headless browsers run, that is one keydown every 16.7 ms — faster than a typical desktop key
  repeat of 25 to 33 a second — and eframe answers each by the next frame. `--burst` dispatches the keydowns in one
  task, so they land in one egui frame. Both are untrusted DOM events, which eframe's listener does
  not distinguish.
- **Deadlines.** Every call into the browser has one (fifteen seconds; thirty for a load), and the
  run has one (`WEB_PROBE_DEADLINE_SECONDS`, default 240): a page that stops answering is a failed
  step, the browser is closed and the exit status is not 0. `web-gate.sh` runs each probe under
  `timeout` (`WEB_PROBE_TIMEOUT_SECONDS`, default 300; SIGTERM, which Playwright answers by closing
  its browser, then SIGKILL fifteen seconds later).
- **The server.** `python3`'s `http.server`, bound by the server itself on a free port of
  `127.0.0.1` (no port is chosen and released first), with `.wasm` served as `application/wasm`
  whatever the machine's MIME table says. The gate starts nothing until the server is alive and
  answers with this bundle — the page's `midi-evil-harness` sentinel and the wasm's content type —
  and stops at once if it does not.
- **The page opens with nothing focused, and Tab leaves the canvas at egui's ends.** eframe
  prevents the default of every Tab; the harness stops a Tab at the window, before eframe sees it,
  when egui's focus is on its last stop (Shift+Tab: its first), so the browser moves focus on —
  from the text entry it first puts focus on the canvas, so the browser leaves from the canvas's
  place in either direction. egui keeps its own focus while the page's is elsewhere, and the first
  stop the canvas gives is the roll. egui drops focus on Escape and on Enter in a text edit; the
  harness gives it back to the same control in the next pass, which is what announces a committed
  value.

## `web-app-probe.mjs`, its rows and `web-app-gate.sh` — the application's own bundles

W0's harness above stays as that half's evidence; this is the gate for the real application, on
its two bundles: the visitor's, built by `scripts/build_wasm.sh` into `target/web/dist/`, and the
gate's, built by `scripts/build_wasm.sh --gate` into `target/web/dist-gate/`, which compiles
`fixtures/` in and reads `?fixture=` and `?shows=desktop`. A visitor never gets the gate's bundle;
the gate refuses to start without one whose wasm carries the marker only that build compiles in
(read from `crates/evil-web/src/gate.rs`), carries the digest of the fixture set it was compiled
from — the gate computes the same over `fixtures/`, so the two gates can never open different
projects under one row — and whose page is the source tree's. Both bundles also carry the identity
of the tree they were built from (`scripts/build_identity.sh`, over everything under `crates/`, the
workspace's manifest and lock file and the fixtures), and the gate refuses to start unless the
visitor's, the gate's and the tree's are one, so neither bundle can be left from an older tree.

`web-app-gate.sh` serves copies of both on `127.0.0.1` and runs every row through
`web-app-probe.mjs` in headless Chromium and then headless Firefox — each row in a fresh page — in
eighteen groups, each under a deadline of its own in each browser (`WEB_APP_GROUP_TIMEOUT_SECONDS`,
default 300; `WEB_APP_MATRIX_TIMEOUT_SECONDS`, default 420, for the matrix group;
`WEB_APP_LANES_TIMEOUT_SECONDS`, default 600, for the lanes group;
`WEB_APP_MIXER_TIMEOUT_SECONDS`, default 600, for the mixer group;
`WEB_APP_KEYBOARD_TIMEOUT_SECONDS`, default 1200, for the keyboard group;
`WEB_APP_PADS_TIMEOUT_SECONDS`, default 1800, for the pads group;
`WEB_APP_SYNTH_TIMEOUT_SECONDS`, default 1800, for the synth group;
`WEB_APP_ABSENCE_TIMEOUT_SECONDS`, default 1200, for the absence group;
`WEB_APP_PLAYING_TIMEOUT_SECONDS`, default 900, for the playing group;
`WEB_APP_MIDI_TIMEOUT_SECONDS`, default 1200, for the midi group;
`WEB_APP_WORKER_TIMEOUT_SECONDS`, default 2400, for the worker group; and
`WEB_APP_FILES_TIMEOUT_SECONDS`, default 1700, for the files group; and
`WEB_APP_RECOVER_TIMEOUT_SECONDS`, default 1500, for the recover group; the probe refuses to start a
row whose own deadline is more than half the deadline it runs under): **keys-and-bridge**
(`web-app-rows.mjs`, and the owed click row in `web-app-page-rows.mjs`: the keys, the bridge, the
focus boundary and the text entry, from the default project, on the visitor's bundle), **matrix**
(`web-app-matrix-rows.mjs`: the native gate's W0 and R rows, each from the fixture its native row
opens and first asserting it by name and track count, on the gate's bundle), **lanes**
(`web-app-lane-rows.mjs`: the automation lanes — the native gate's lane rows, the buttons under
the lane pressed with no chord, the mixer lane chosen by keys, each list the lane's controls open
closed by Escape and by a choice with the focus back on its combo box, undo, and keys held on a
lane of twenty thousand points that the gate's bundle makes from `?generate=lane-points-20000`,
its frames from the press to the release printed and judged twice: the frame the slowest twentieth
starts at against the playing rows' frame bound, and the longest against twice it — the longest
alone is not held to the bound, since one late frame in a headless Firefox that draws at thirty
a second is its scheduler's, not the lane's — on the gate's bundle), **mixer**
(`web-app-mixer-rows.mjs`: the native gate's Mixer rows on their fixture, every stop of the view
walked both ways with none unnamed and no two alike, each kind of list closed by Escape and by a
choice, the last render's levels read after the song is heard, and the bars that move while it
plays, held against what the tap hears, on the gate's bundle),
**keyboard** (`web-app-keyboard-rows.mjs`: the Keyboard view, played live through the page's audio
worklet and heard by the tap: letters, octaves, the bend, the pads and the knob, sustain and silence;
the worklet refused, late, unanswering or of another release, and Retry; the track or the visit
changed meanwhile; MIDI and a take; a patch given through Load files…; every stop walked both ways;
on the gate's bundle),
**pads** (`web-app-pads-rows.mjs`: the Pads view, played through the same worklet: the cursor, the
letters, a roll in a take, in the next one and in a project saved meanwhile, each command and its
undo, a pad retuned while it sounds; a sound loaded, a bank opened, refused for its size, answered
late or over an edit, saved and linked, saved under a name other tracks use, and a kit not loaded;
every stop of the three pages walked both ways; on the gate's bundle),
**synth** (`web-app-synth-rows.mjs`: the Synth view, heard through the same worklet: an edit, which
sends none of the patch's samples, adding and removing, Compare, Reset and its undo; sounds loaded
into an oscillator and a key zone and refused past what a draft may hold; a patch saved, given to its
track and opened again; a section resampled, refused for its length and answered over an edit; no
microphone; every stop of the five pages walked both ways; on the gate's bundle),
**surfaces** (the
same file's sequences for the instrument list, the Song view, the roll's toolbar, the track panel
and the windows, the same way, and the sound bar's track list closed by Escape and by a choice),
**absence** and **page** (`web-app-page-rows.mjs`, on the visitor's bundle), **playing**
(`web-app-playing-rows.mjs`, Play heard, on the gate's bundle;
below), **midi** (`web-app-midi-rows.mjs`, the MIDI input and a take, on the gate's bundle;
below), **worker** (`web-app-worker-rows.mjs`, the render in its worker; below) and **files**
(`web-app-files-rows.mjs`: New, Open, Save and Save As through the gate's files stand-ins, each
question by keyboard, and leaving the page; a row only one browser has the means for says "NOT
RUN" in the other) and **recover** (`web-app-recover-rows.mjs`: Recover rhythm from WAV, its
recordings given through the chooser or, made by the row's script as a `Blob`, through
`midiEvilGateGiveFile`, drafted in a worker that reads the file itself, and drafted at the
limit), **zip** (`web-app-zip-rows.mjs`, under `WEB_APP_ZIP_TIMEOUT_SECONDS`, default 7200: Track
stems… and Arrangement parts…, each a zip of WAVs written to one place, and what is refused before a
place is asked for) and **sounds** (`web-app-sounds-rows.mjs`, under `WEB_APP_SOUNDS_TIMEOUT_SECONDS`, default
3600: Load files… and the sound library, patches and kits given several at once through the
chooser, each inspected in a worker of its own and held by the page for the visit) and **site**
(`web-app-site-rows.mjs`, under `WEB_APP_SITE_TIMEOUT_SECONDS`, default 1200: the site's own page,
`/midi-evil/play/`, from the site's built `dist/` — `MIDI_EVIL_SITE` names the checkout, by default
`insiculous_web` beside the main checkout — served at the root of an origin of its own; each row
enters by focusing the page's heading, reads the bundle's address from the page's
`midi-evil-bundle` meta and the ids from the `shell.json` the page carries; the group refuses to
start on a site whose bundle is not of this tree or not what the site recorded). Then one hundred and
eighty-eight negative controls in each browser, each run on the row that
shows it and each of which must fail for its own reason; the script's header names every one and
why it fails. Three are copies of the visitor's bundle with one line put into its page
(`live-never-written`, `current-stale`, `binds-not-bound`), `play-never-pressed`, the lanes'
seven, the Mixer's six, all but two of the Keyboard's thirteen of the Pads' and five of the Synth's copies of the gate's bundle with one line put into the page, `worker-swallows-its-trap` a copy of the gate's
bundle with one line taken out of its worker script, `midi-sends-nothing` the gate's bundle with
the stand-in told to send nothing, and the rest the gate's bundle with a setting of its query (the
files' each by `files-control=` and its name, and the drafts' by `draft-control=`), and the
site's three the site's page with a change `web-app-site-rows.mjs` makes before its scripts run
(`--site-control`). Each control runs under the deadline of the group its row is in. A control filed under a group
the gate does not have is the tooling's failure, and so is a whole run that ran any number of
controls but one hundred and eighty-eight in each browser. How the page saves — by writing where the browser has a save picker,
by downloading where it has none — is never guessed from the browser's name: the gate's bundle
publishes it (`data-saves-by`), the probe asks it once before the rows that run by it
(`--how-the-page-saves` alone prints it), and the gate asks it before the controls, for what
`binds-not-bound`'s Save writes. It exits 0 only if every row held in both browsers and all one hundred and eighty-eight controls
in each failed as they must; it stops the server however it ends.

While a row is being worked on, a part of the gate can be run alone: `WEB_APP_ONLY_GROUPS` names
the groups (`WEB_APP_ONLY_GROUPS="files worker"`) and `WEB_APP_ONLY_BROWSERS` the browsers, and
each control then runs only with the group its row is in. With exactly one group named,
`WEB_APP_ONLY_ROWS` narrows it to the rows it names, by spaces or commas, and a control then runs
only when its row is among them; rows named with no group or with several are refused, exit 2. A part that holds ends "PART ONLY, and
so not the gate" with the number of controls it ran, never with the gate's own last line: every
row leans on what the other groups hold, so only the whole run judges a change.

`WEB_APP_QUICK=yes` runs the groups named, or all of them, without the rows marked `heavy` in their
definitions, which render at the browser's limits, and without the negative controls. It names each
row it left out and ends "QUICK, and so not the gate"; it is refused, exit 2, with
`WEB_APP_ONLY_ROWS`, whose rows run with their controls. A control's row, in every kind of run, ends
as soon as it has said each reason the control exists to show (`--stop-once-said`). Which run a
change needs is in the repository's `CLAUDE.md`, "How much of the browser gate to run".

Parts may run at once in one checkout, each serving its copy of the bundle from a directory of its
own under `target/web-files/`. The **files**, **recover**, **sounds** and **zip** groups are the
exception: their rows write to places they share, so run those in one part, and never one group in
two, not even one browser in each: a browser refuses a picked file another run has rewritten. The **playing** group measures frames, so
run it on a machine with little else to do.

```sh
coordination/web/probes/web-app-gate.sh > web-app-gate-transcript.txt
node coordination/web/probes/web-app-probe.mjs --url http://127.0.0.1:PORT/bundle/index.html \
    --gate-url http://127.0.0.1:PORT/gate/index.html --browser firefox --group matrix
```

Run directly, the probe reads the library's count of synth sounds from the list with
`synth-sound-count.sh`, as the gate does and passes it as `--synth-sounds`, so the matrix's rows that
say a sound's place read the same either way.

**The bundle's address.** The page names it once, in `<meta name="midi-evil-bundle"
content="/midi-evil/v1/">`: the site's loader imports `evil_web.js` from there and the workstation
starts its workers from there. A page with no such meta, or an empty one — the application's own
page — has its bundle beside it; one not ending in `/` fails the start, in words.
`bundle-base-from-the-meta` holds each case. The page's markup between the two shell markers is
cut into the bundle as `shell.html` by `scripts/sync_web_bundle.sh`, which the site places on its
page.

**The page's order.** The heading; the notes' button, a stop a visitor meets before the editor,
whose notes — the keyboard notes, what is desktop-only and the browsers it was tested in — are
static text in `crates/evil-web/index.html`, closed when the page loads; the notes when open, a
named region that scrolls within itself; the sentinel; the canvas; the current element; the live
region; the sentinel; "Leave the editor". Every row that enters from the page passes the notes'
button first.

**What a row holds.** Every check of where the page's focus is reads the element that has it: the
canvas, or eframe's text entry while a field is edited, which must be named and described by what
the row expects. In Chromium that is the browser's real tree over CDP
(`Accessibility.getPartialAXTree` on `document.activeElement`), asserted for role, name and
description; in Firefox it is Playwright's `ariaSnapshot` for the role and name, with the
description read from `aria-describedby`, and every Firefox row says so — its real tree is the
sitting's. The live region's writes are mutation records, counted per step; a no-break space at
the end of one is the page's repeat mark and is ignored when matching. For every key the probe
records whether it reached the canvas or the text entry, where eframe listens, and whether its
default was cancelled once the whole dispatch had run.

**What a row cannot show.** Keys are Playwright's, delivered to the page past the browser's own
shortcut handling, so what a browser does with a chord it keeps — its file dialog for Control+O,
going back for Alt+Left, printing for Control+P — never happens here. The rows that hand a chord
to the browser show that eframe never received it, that it was not cancelled, and that the
application did nothing and wrote nothing; the rest is the sitting's, and the row says so. The
page's answer to `beforeunload` is read by dispatching the event and reading whether it was
cancelled, in the same task as an edit where the row says so.

**Fresh pages, and a Mac's system.** A row that needs a clean document opens a fresh page in a
context of its own rather than navigating one with unsaved work: the page's own leave-page prompt
would otherwise decide the step (with no dialog listener Playwright accepts Chromium's prompt for
the script; headless Firefox raises none for a navigation no person started). A row may run as a
Mac by its user agent, from which eframe tells egui the system; `mac-text-editing` does, so the
text-entry chords egui takes on a Mac — Command+A, Command+Z, Option+Left, Option+Backspace — are
shown reaching the field. A row stopped by its deadline is a failed row, and the probe sets its
exit status rather than exiting, so no line a control looks for is lost.

## `web-app-audio-tap.mjs` and `web-app-playing-rows.mjs` — what the gate hears

`installAudioTap` is installed before the page's own scripts in every row of `web-app-probe.mjs`,
whatever its group, since a row that plays anything must not be heard: headless Firefox plays
through the machine's real audio server. It wraps `AudioContext` to count constructions, sends
everything connected **into** a context's destination to a collector instead, and passes that on
at gain zero; an `AudioWorklet` beside the collector records every sample against the context's
own clock, and the page keeps the last forty seconds. The probe steers it through
`window.midiEvilAudio`: `constructorThrows` makes the constructor throw, as a browser with no audio
does; `holdSuspended()` suspends every context and keeps it suspended, answering the page's
`resume()` and ignoring it, until `release()`; `block(milliseconds)` holds the page's thread, as a
long render does; and its readers give the loudest sample heard between two moments, how long the
worklet listened, the samples themselves, and the longest wait between two animation frames —
how long the page answered nothing. The onset detector, `onsets`, is in the same file, in
JavaScript beside the rows rather than Python called from the gate: the peak of every 2.5 ms held
over 12.5 ms, and an onset wherever that rises above 1.15 times the median of the 200 ms before it
and above 0.02, at least 250 ms after the last. It is good to about 12 ms.

The **playing** group runs on the gate's bundle, each row from a fixture, and reads the transport
in the arranger, where Space plays and stops and I writes the transport. Before any row, the
probe shows on a bare page of the same origin that the tap hears an oscillator it connects and
nothing without one, and that the browser's context starts at all: headless Firefox needs the
machine's audio server, and without one its context never starts, which **refuses** the group —
the tooling's failure, exit status 2 — rather than failing it. A row marked `untouched`
(`keys-alone`, `click-alone`) reads the page through its console alone until its own key or click
is past, because `page.evaluate` is itself a gesture to both browsers: the tap and the bridge's
two elements report there. A real click is the browser's own pointer, moved to Play's stated place
at the gate's 1440 by 900 window and pressed; the row passes on what the tap then hears, so a click
that misses fails. `frame-that-handles-play` prints `MEASURED:` lines — the longest the page
answered nothing between Play and the first sound, for `bach`, `bach-at-the-limit`,
`one-track-at-the-limit` and `chords-at-the-limit`, each rendered in its worker — and fails when
any frame is over 50 ms. Every
frame a row bounds is measured by the clock its callback ran at as well as its timestamp, the
larger gap counting: Chromium stamps a frame that ran late with the time it was due.

## `web-app-worker-rows.mjs` — the render in its worker

The **worker** group runs on the gate's bundle, each row from a fixture and, where it names them,
the gate's settings of its query (`crates/evil-web/src/gate.rs` lists them). It reads what the
gate's bundle publishes on the canvas each frame — the transport's phase (`data-transport-phase`:
stopped, rendering, cancelling, handing-over, playing, recording), the application's own wasm
memory, the workers running, the sounds held and the last worker's memory — so a row that must act
during the hand-over waits to see it, and every memory it prints or bounds has a named source; the
browser's own memory figures need an isolation the page does not have, so the out-of-memory row
reads the browser's processes' resident memory from `/proc`. The rows: the longest single track
admitted, every frame from Play to its first sound within 50 ms and the transport never reading
playing before it is heard; the pad and ten parts, heard; the Bach invention rendered in a worker
and in place and found equal sample for sample; a cancel during the render, and during a slowed
hand-over by the Stop button, by Space, and Space twice; a hand-over longer than the device
watch's patience with the context held suspended through it, heard, its worker kept until the sound
has settled and ended then; the page left during a hand-over, its worker ended at once and the sound
still heard; Stop twenty times as the
answer arrives — half as the worker's message reaches the page, half as the application takes it;
a take over eight minutes of song, its note written at the heard song's beat and a note sent
before the sound not taken; a take over a render that panics; the forced abort; a missing source,
and one nothing plays; a 32 MiB kit and 150,000 notes, heard, their frames and the worker's memory
printed; a worker whose script, glue or module the gate's server refuses, each said within a
second; a worker of another release, its script alone and its script and module both; a worker
that never starts, said at a shortened deadline; memory exhausted; the recovery draft of
`pulse.wav` equal to the desktop's and of ten minutes of clicks; and twenty renders that leave no
worker running, no sound held and the application's memory where it was. The take rows run in the
**midi** group, since they play the MIDI stand-in.

## `web-app-midi-stand-in.mjs` and `web-app-midi-rows.mjs` — the MIDI input and a take

`installMidiStandIn` is installed before the page's own scripts in every row of the **midi**
group but one. It replaces `navigator.requestMIDIAccess` with one that counts every request and
the options it was asked with, and answers it as the row says — granted, refused, or left
unanswered until the probe answers — with an access object whose inputs the probe adds (first in
the list or last), removes (out of the list, or kept in it reading disconnected, as a browser may
keep an unplugged port), opens, leaves pending (the opening resolves with the device gone and the
port reading disconnected, or with the port still reading connected; the probe later brings it
back), refuses to open, or holds the opening of until it answers; and
it records every listener set on an input and taken off. Every change a browser would announce is
announced a task later, as a browser's is. So every state of access, of the list and of an opening
has a row in both browsers, whatever either offers of its own. The probe steers it through
`window.midiEvilMidi`; `--midi-sends-nothing` makes its inputs send nothing, which is the take
row's negative control. A row about a page nobody asked from reads the stand-in's count, which is
no request: `page.evaluate` is a gesture to the audio, not to MIDI, and the application never asks
on a gesture.

The rows: nothing asked before Refresh on a page that has been played and edited, and the control
described by the not-asked sentence until then; unsupported, refused, and asking; two inputs
granted and one chosen by keys — the list opened with Enter and closed by Escape, focus back on
it, then the input reached by Tab and chosen with Enter, focus back on the list; a port that will
not open, one whose opening resolves still pending (reading disconnected, and reading
connected), and one answered after Off; Off, then a message; the same port again while it opens, its
two answers in both orders; Refresh during a take; a take, unquantized, whose first note is sent as
the transport crosses into a beat — a position known to within one read of the transport, which
the probe makes as fast as the page answers I — and is found in the roll within a tenth of a second
of it, with the second a second later and the whole take one undo entry; Record over the browser's
limit — the transport button then reading Stop and Space ending the take — with a context that
never starts and with a constructor that throws, each going on by the independent clock and saying
why; R-20; the list changing around the chosen port; and the chosen port removed with a note held,
taken out of the list and kept in it reading disconnected.

**A real port.** One row, `through-the-machines-midi-through-port`, installs no stand-in: the
page asks the browser's own MIDI and is answered — Chromium with the `midi` and `midi-sysex`
permissions granted to the page's origin, since it answers a request without system-exclusive only
when both are; Firefox with `midi.prompt.testing` and `media.navigator.permission.disabled`, which
have it answer as if the person allowed it, with no prompt and no add-on (without them its request
waits on a prompt Playwright cannot see or answer). The page chooses the kernel's MIDI Through
port; the probe opens the same port's output with an access of its own and sends one note, which
the kernel loops back to the input and to nothing else, and the take must hold it. Before the
group, and again inside the row seconds before the page asks for access, the probe reads
`/proc/asound/seq/clients`. On a machine with no MIDI Through port (`snd-seq-dummy`) the row is
**not run**, and the transcript says so in a `NOT RUN` line of its own; with anything of the
machine's subscribed to it — so a note sent into it could reach a synthesizer — it is **refused**,
the tooling's failure, exit status 2, and nothing is sent. The midi group listens through the tap
(Record plays), so the tap's own check runs before it as before the playing group, and a browser
with nowhere to play to refuses the group.

## Playwright's Firefox is no measure of speed

The Firefox Playwright brings never turns on its optimizing WebAssembly compiler
([playwright#42199](https://github.com/microsoft/playwright/issues/42199)): every module stays in
the quick tier, whatever the preferences. On Iroh the worker rendered 92 tracks of fifty seconds'
release in 162 s there, in 21 s in Chromium, and in 19 s in the installed Firefox 161, the same
bytes each time. So a row's time in Firefox bounds that browser alone: read a slow render or a frame
near its bound there as the gate's until a Firefox a person installed says the same.
