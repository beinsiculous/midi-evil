# MIDI Evil

A Rust music workstation for original synthesis, drum performance, editable `.evil` projects, and reference-guided sound recreation. The focus is building the instruments and composition features needed for new songs and assisted recovery of older audio exports—not backporting a compatibility engine.

## Run

Build and run the native desktop app:

```bash
cargo run -p midi-evil
```

Install the desktop executable on Cargo's `PATH` (normally `$HOME/.cargo/bin`):

```bash
cargo install --path crates/midi-evil
```

For the Insiculous external-tool preset, either use this installed `midi-evil` or paste the absolute path to `target/release/midi-evil` into the preset's **Program** field.

The root workspace contains only native `evil-*` crates and builds without any Oracle source. Run the native verification suite with:

```bash
cargo test --workspace
```

## Native development chat

From a trusted source checkout with Python 3 and a signed-in Codex or Claude CLI on PATH,
run `cargo run -p midi-evil --features harness`. Choose **Start composing** or
open a project, then press **F8**. Type a question and press Enter or Send.
**Reset chat** asks before clearing the live conversation. Escape or F8 returns to the
workstation. A pending reply can finish while the panel is closed.

Choose **Cancel request** or press **Ctrl+.** (**Command+.** on macOS) to
stop local work and keep the draft and any open summary for retry. This cannot
recall data already sent. Claude shows incremental text. Codex shows completed
assistant messages, sometimes only at the end. Cancelled and failed replies
disappear. Only successful final answers enter the conversation.

Use **Copy reply** beside any completed answer in idle chat, or choose
**Read replies** to focus on one at a time. **Ctrl+Page Up** opens the newest
answer and steps back through earlier ones. **Ctrl+Page Down** moves forward
and restores the transcript after the newest. On macOS use Command.
**Page Up** and **Page Down** scroll. In the reader, **F2** copies the
displayed answer. Copying preserves the original code fences and indentation
and leaves the draft alone. Close any song preview first.

Remove attachments before searching chat history or reading individual replies.
Use **Ctrl+F** to search the active assistant’s four most recent completed
exchanges. Type up to 64 characters. Each matching exchange appears once,
newest first. **F1–F4** open the corresponding answer. In the reader **F1**
cycles through nonempty fenced code blocks and back to the whole answer.
**F2** copies the current view. A code copy keeps the original whitespace
including any final newline and omits the fences. Use Command on macOS.

Completed answers style headings, standalone bold titles, bullets, quotes and
fenced code. Copying a reply preserves its original Markdown. For local files
like `src/main.rs:12` or `[startup](src/main.rs#L12)`, click **Open** below
the answer. Compiler columns and line ranges open at the first line.
**Ctrl+L** (Command+L on macOS) browses references in the current
reply or the full transcript, newest answer first. Select with Left and Right,
press Enter to open, then use Up and Down for 32-line sections and Page Up or
Page Down to scroll. Escape returns to the conversation.

**Ctrl+I** (Command+I on macOS) shows the next request. Check the assistant,
project access, draft size, history count and staged items. Source and
diagnostics each allow 4096 UTF-8 bytes. Application summaries allow 1024
ASCII bytes. **F1** cycles previews. **F2 in the context list** removes
the marked item. Escape returns to chat. Close discards unsent previews.

For an ordinary question you can combine one source selection, one diagnostic
selection and one frozen application snapshot. Run tests first. With items
staged, **Ctrl+T** goes straight to retained output and cannot start a run.
Use **Ctrl+P** or **Ctrl+L** to select more context. **F2 in a source or
diagnostic view** stages those lines. Remove a duplicate before replacing
it. An edit request requires an empty list.

Read every preview from the top with Page Down. If you skipped a section,
page back up and review it. Invisible Unicode formatting characters are
shown as escapes in the preview. The original selection goes to the assistant.

For multiple items, read each preview through the end, then press **F2 in
chat** to mark it reviewed. Check the send label for the full list. Changes
to the list or preview layout require fresh review. **Ctrl+Enter** sends
the question with reviewed items once. Plain Enter keeps them local. A
failed or cancelled turn keeps the draft and open previews for deliberate
retry. History contains completed questions and answers. An answer can
quote attached data.

Use **Preview song summary** or **F10** to stage a snapshot. **F7** removes the visible item. You can also use the labelled review and send buttons.

**Ctrl+P** (Command+P on macOS) opens Project files from idle chat. Check
the source root and operation first. **F6** steps through long roots and
confirms the listing on the last page. Use only trusted local projects.
In Git this runs the displayed read-only `git ls-files` command, including
tracked files and untracked files allowed by standard ignores. Git failure
stops browsing. Outside Git, a local scan skips nested worktrees and trees
with ignore files. An ancestor ignore file blocks scanning. In a plain
project **F3** on the last preview page accepts an exact relative path
instead of listing. Hidden, generated, linked and common sensitive paths
are filtered. File names alone cannot detect every secret.

Type a case-sensitive path substring. **F2** switches to literal content
search within that filter. Press Enter to search, then use arrows or page
keys and Enter to open a result. Click a row to open, click a source line
to select and Shift-click to extend. Escape returns to results, then chat.
**F5** prepares a new listing for approval. Refresh after changes to files
or ignore rules. **F1** requests cancellation. A blocked filesystem call
can delay cancellation. Queries and results stay in memory in this view.
Review selected lines before sending.

Queries allow 256 UTF-8 bytes. Listings stop at 20,000 entries or 2 MiB
of names. Plain scans descend at most 32 directories. Searches stop at
64 MiB or 200 matching lines. Each operation has a 15-second deadline.

The viewer reads relative source and documentation paths under the launch directory (independent of the song path).
Use trusted projects on Linux, macOS or Windows. The viewer skips fenced examples, hidden paths, parent traversal,
URLs, symlinks and unsupported extensions. Each answer contributes up to 16
distinct references. Files must be UTF-8 text up to 512 KiB. Long lines show
512 characters and an ellipsis. Clipped lines cannot be sent. Opening a file
stays local. Paging through the file preserves your selection.

Use Ctrl+Up/Down to move one line and Shift+Up/Down to extend the selection.
**F2** stages a question about those lines. **F3** stages an edit request.
Check the preview and write your prompt. **Ctrl+Enter** (Command+Enter on
macOS) sends the relative path, range and selected lines once, up to 4096
UTF-8 bytes. Choose Remove source to discard it. Replies can quote source
and travel with history. Closing chat keeps a pending edit request available
for review when you return. A malformed proposal keeps the source and prompt
for retry.

Use **Ctrl+P** or **Ctrl+L** again and **F3** for up to four disjoint
ranges. The order in **Ctrl+I** binds each replacement to a local selection.
Review each preview with **F2** before sending. Multiple targets require a
JSON array of replacement strings in order. One surrounding untagged or
json code fence is allowed. Each string can use up to 4096
decoded bytes. The whole reply including JSON escaping must fit 32768 bytes.
An empty string deletes that selection. Unchanged targets are skipped.

In a multi-target proposal **F3 Next** advances pages. On the last page,
even for a single-page change, **F3 Omit** excludes that change. Use
**F2 Include** to keep it. Review each composed file separately.
**F4** goes back. **F1** returns the question and unwritten targets for
revision. **F2** on a file review skips that file. Previous writes remain
on disk after a failure or cancellation. Use **F3** after saving to
continue to the next file. Reply history includes rejected proposals.

Only an edit request can open a proposed replacement. For one target, a single complete
untagged fenced block supplies the new lines. Adjacent fence lines propose
deletion. Review the quoted, escaped
old and new lines with **F3**, then check the destination and press **F6**
to write. **Esc** discards an unconfirmed proposal. No commands run on
approval. Use one writer at a time. The app compares file identity and
contents again before atomic replacement, but cannot lock out a racing
writer. It preserves ordinary permissions and consistent LF or CRLF endings.
Read-only and multiply linked files cannot be edited. On Unix, a change of
owner or group blocks replacement. Avoid files that depend on extended
attributes, ACLs or Windows ownership and special file attributes. A new file
may lose those settings. Wait for the save result. F6 can retry a transient
failure with the same replacement.

**Ctrl+U** (Command+U on macOS) opens the newest source undo record.
This assistant keeps the latest edit for each of up to four files in memory.
A fifth file evicts the oldest record. **F2 Next file** cycles between records.
Review the reverse diff with **F3** and confirm with **F6**. Undo restores
the previous contents only if the saved file is unchanged. A successful
restore removes that record. Reset clears them all. Records stay out of
snapshots, handoffs and provider messages.

## Finding tools in F8

Choose **Open tools** or press **Ctrl+K** (**Command+K** on macOS)
from idle chat. Check the assistant and source root. Use Up and Down
or Home and End to select a row, then Enter to open it. With the mouse,
select the row and choose Open. Read the explanation for an unavailable
action. Escape returns to chat without changing the draft.

The directory opens existing views. Choose Build, check and test for
the command preview, then F2 for the list. Git inspection and working
in a Git-backed project each require confirmation. Source undo has
its own review. App previews stay local until explicitly shared.
Open Sessions to switch, preview a transfer or recover a parked draft.
Review attachments before sending. Ordinary questions use Enter.

## Local Git review

Use **Ctrl+G** (Command+G on macOS) with no attachment or pending work.
Check the repository and source root. **F6** authorizes local inspection.
Use trusted repositories and one writer. Git reads local configuration.
The assistant receives no Git status, diff or commit message.

Use Up and Down to select a changed file. The two status columns describe
the index and working tree. **Enter** opens its staged and unstaged changes,
including full untracked text. **F3** advances pages, **F4** goes back,
**Enter** opens the current source. **F1** returns from source to the diff or from the diff to the list.
Esc returns to chat. **F5** refreshes status. Only supported source files
inside the project appear. Private names, hidden paths and build outputs
are excluded. An incomplete diff cannot be approved.

At the end of review choose **F2 Stage**, then **F6** to stage the entire
file. **F5** refreshes the list. **F3 Unstage** on the last diff page and
**F6** return an unchanged F8 entry to its prior index state, leaving the
working file alone even after another edit. Review both versions first.
Use **F4 Release all** from the list then **F6** to forget ownership without changing Git. Independent staging is protected. An index, branch or
repository change can release F8 ownership. Reset and application exit
also forget ownership. These actions leave Git staging intact.

The file list offers **F2 Commit** for up to eight files staged by this
assistant’s F8 session. Unstage unwanted entries before proceeding.
Enter a single-line subject, press Enter, review every page with **F3**,
then **F6** creates the local commit. Other staged changes stay staged.
Wait for the result. After an interruption, inspect the branch and index
before retrying. Never remove a lock without checking for its owner.

Writes require an ordinary Unix worktree with an existing local branch
and regular, unfiltered text files. Unsupported conversions, mode changes,
renames, deletions, conflicts and in-progress operations may block writes.
Use the repository workflow for active hooks, signing, independent review
and working-set wiki gates. F8 declines commits it cannot validate.
There is no push or remote operation.

## Local verification

For one Rust file in MIDI Evil, open its source with no attachments
and choose **F5 Format file**. Check the path and arguments. **F6**
runs the installed rustfmt on standard input with Rust 2024 defaults
in a temporary directory. It skips child modules and project style
settings. Esc cancels. No source has changed yet.

Review the escaped changes with **F3**. Use **F6** on the final page
to replace the reviewed file, or Esc to discard. **Ctrl+U** reviews
undo. The usual source identity and conflict checks apply. Keep files
within 512 KiB and changed spans within 16 KiB and 200 lines combined.
The original BOM, newline convention and final newline choice survive.

**Ctrl+T** (Command+T on macOS) previews workspace tests. **F2** opens
Development commands. Use Up and Down to choose, then Enter to preview.

| Operation | Scope | Timeout |
| --- | --- | --- |
| Workspace tests | All workspace tests with default features | 10 min |
| Filtered tests | One test-name substring across the workspace | 10 min |
| Check | Type-check the workspace | 30 min |
| Build | Debug workspace build | 30 min |
| Clippy | All targets, warnings treated as errors | 30 min |
| Formatting check | Check workspace formatting without rewriting source | 3 min |

Filtered tests accept 1–96 ASCII bytes of letters, digits, underscores
and paired Rust path separators such as `module::test_name`. A successful
exit without a passing libtest count shows “No matching test verified”.
The unverified result is retained. If capture stops before a passing count
is available, “Test count unknown” preserves the previous result instead.
Esc in the list returns to the previous preview.

Review the arguments and working directory. **F6** advances long previews.
Only the final **F6** runs the operation. The runner looks for Cargo.toml
in the source root and then its immediate parent. It checks the workspace
with `cargo locate-project --workspace --locked --offline` before running.
A different root blocks the operation. Open the Cargo workspace root to retry.

Use trusted projects only. Cargo dependency fetching is offline. Build
scripts and tests can read files, write files and access the network with
your permissions. **F1** cancels. Closing the command view also requests
cancellation. Wait for the previous run to stop before starting another.
Page Up and Page Down scroll the last 16 KiB of combined output.
Edits and assistant replies never launch commands.

A build leaves the running application and its unsaved work open. It cannot
replace the running code or reconstruct live state. Save work before manually
relaunching. On Windows the Build action uses `target/f8-build` to avoid
overwriting a running executable.

To revisit workspace tests, open **Ctrl+T** and press **F3**. To revisit
the most recent other operation, preview any other command and press **F3**.
Each assistant keeps both results and their line selections in memory for
the current project and workspace. Check the operation name and directory.
Source may have changed since the run. A cancelled, timed-out or blocked
attempt leaves the last completed result available.

**F4** in the command preview clears the displayed previous result. While
diagnostics are staged, **F4** clears their retained result and keeps the
staged lines and draft. Resetting chat clears that assistant’s results.
Results stay out of saved snapshots. Closing the application forgets them.

After the run, **Up/Down** moves one line and **Shift+Up/Down** extends
the selection. The cursor uses `>` and other selected lines use `+`.
Page Up and Page Down scroll without moving the selection.
**F2** stages just those lines (up to 4096 UTF-8 bytes).
Check for secrets in the preview. Plain Enter in the message field keeps
the attachment local. **Ctrl+Enter** (Command+Enter on macOS) sends it
with your question once. Choose **Remove diagnostics** to discard the preview. An answer may quote diagnostics in later history.
A diagnostic question cannot request a replacement.

**F4** cycles through relative compiler and panic locations such as
`--> src/my file.rs:12:4`. **Enter** opens the current location inside the
source project, even when Cargo ran from its parent. **Esc** returns
to your selection. To fix a line, check the current source, use **F3**
to stage an edit request and review the proposed diff as above. After
saving, reopen **Ctrl+T** and confirm with **F6** to test again.

**Ctrl+J** opens local history in idle chat without attachments.
Choose **F1 Save**, **F2 Restore** or **F3 Delete**, then **F6** to confirm.
**Esc** returns to chat. Saving replaces one plaintext snapshot per assistant
and absolute song path. Different symlink paths have separate slots.
All unsaved songs share one slot per assistant.
Live conversations span song changes. Check the chat before saving. Nothing saves or loads automatically. The file includes the
project path and up to four completed question and answer pairs. Drafts,
searches and attachments stay out, but answers may quote sensitive context.
Restore needs an empty conversation and preserves the unsent draft.
The next send includes the restored turns. Reset clears the live chat and
draft. Delete removes the saved file and leaves the live chat alone.

Files live under `insiculous-f8` in `$XDG_STATE_HOME` (default
`~/.local/state`) or Windows `%LOCALAPPDATA%`. Use trusted local storage.

Each window starts fresh. The last four completed turns travel with the
next question. A failed turn keeps the draft for manual retry.

Open **F5** in idle chat. The chooser identifies the project, active
assistant and number of completed turns. **F1** switches without copying
anything. Remove attachments first. Wait for any pending work.

Read an older answer with Ctrl+Page Up before opening F5 to choose its
exchange. Otherwise the latest completed exchange is selected. **F3**
from the chooser reuses the exact question in an empty draft. Finish
recall first. No attachment or permission comes with the question.

**F2** previews the selected question and answer for the other assistant.
Check for secrets, including attachments quoted in a reply. **F3** in
this preview copies the displayed text into the other assistant’s draft.
Nothing is sent until you send the draft yourself. Escape cancels.
The destination needs an empty draft and history. The preview converts
CRLF to LF and tabs to four spaces. For text beyond printable ASCII
and line breaks, over 8192 bytes or too long to display in full, use
F1 and write a summary.

**F9** lists what the current assistant will lose. **F6** confirms,
Escape cancels. Reset leaves manual checkpoints and actual Git staging
alone. On project change the new chat starts without the old history.
**F5** then **F4** restores the oldest parked draft for that assistant.
With two parked drafts, recover one before continuing. Review private
details and shorten oversized messages before sending. Replacing a
document cancels a pending reply, even with chat closed. The question
may already have reached the provider.

**Ask Codex** and **Ask Claude** switch between separate conversations
for the same song. Shift+Enter inserts a new line. Changing documents starts new conversations.
When the message field is empty, choose **Edit last question** to bring back
that assistant’s latest answered question. Use **Older question** and
**Newer question** to browse the last four questions.
From the newest one, **Blank message** returns to an empty field.
Editing ends browsing. Recall restores text only and leaves any current
summary preview in place. **Reset chat** asks before clearing that assistant’s live history.

Choose **Preview song summary** to review a snapshot of the starting tempo,
tempo change count, meter, ticks per quarter, track and pattern counts, and
piano-roll track, mute state, sequence type and note counts. Playback,
recording, transport phase, loop setting, active range repeat state,
playhead tick and grid ticks reflect the instant of capture.
Playback can advance without changing the preview. The summary omits names,
paths, note contents and audio. Use **Send with summary** to confirm. Enter
in the message field alone won't send it. **Remove summary** or closing chat discards an unsent preview. A failed send keeps it
for retry while chat stays open. A reply can quote the summary in later turns.

Codex runs in its read-only shell sandbox from the launch directory. It can read
project files and send context to its service. Claude receives chat text and any
confirmed summary, diagnostic lines or source selection. It runs in an empty temporary directory without tools. It uses your
Claude CLI login, or `ANTHROPIC_API_KEY` if that is set, so its chats count toward
your plan or are billed to the key. It may see your account email.

No song, audio or screen capture is automatically attached. The last four successful turns
are kept in memory and sent with the next question.
This is a separate conversation from a terminal session. The feature is off by
default and excluded from standard release and browser builds.

### Let a terminal session see, edit and play the open song

On Linux, the same development build also listens on a local socket,
`$XDG_RUNTIME_DIR/midi-evil-harness.sock`, which only your own user can open. A
Claude Code or Codex session in a terminal reaches it through a small tool server.
Register that once per machine, with the path of your checkout:

```bash
claude mcp add --scope user midi-evil -- python3 /path/to/midi-evil/tools/harness_mcp.py
codex mcp add midi-evil -- python3 /path/to/midi-evil/tools/harness_mcp.py
```

The session then has six tools:

| Tool | What it does |
| --- | --- |
| `song` | Describes the open song: tempo, meter, tracks and their sounds, patterns, the selection, the view and the transport. |
| `notes` | Lists the notes of one track or one pattern, 500 at a time. |
| `play` | Starts playback, of the window's own range or once through a range it names, which leaves the window's alone, and says whether it began, was already playing, or was refused and why. |
| `stop` | Stops playback. |
| `edit_notes` | Removes, changes and adds notes on one track or in one pattern, all of it or none of it. |
| `add_track` | Adds a synth track with the Lead sound or a drum track with the Maxwell kit. |

Nothing here writes a file, and an edit is not approved one at a time: each is one
undo step, said on the status line and to a screen reader, and **Ctrl+Z** takes it
back. An edit names the revision of the song it was planned on, so one planned
before you changed something is refused and the assistant reads again. An edit that
is invalid in any part changes nothing. That includes one that places a note more
than 16,384 quarter notes from the start, about two hours at 120 beats a minute, and
one that would repeat more notes across a pattern's parts than the song can play.

A request waits while you hold a mouse button or a key gesture, and an edit also
waits while you type a track's name. Edits, `play` and `stop` are refused while MIDI
Evil is asking you a question or recording a take, and `play` and `stop` while it is
exporting a WAV or resampling. A song already playing keeps the sound it was rendered
with until it is played again. The socket is not used without
`XDG_RUNTIME_DIR`, and only the first running copy listens. Song and track names
reach the assistant as text, so open songs you trust. The F8 chat cannot use these
tools: Codex's sandbox refuses the connection, and the Claude chat has no tools.

## Publish native crates

The `oracle` and `evil-porting` packages are marked `publish = false`. The desktop and its native libraries can be published without uploading the compatibility tooling. Publish the native crates in dependency order, allowing each published crate to become available before packaging the next:

```bash
cargo publish -p evil-performance
cargo publish -p evil-synth
cargo publish -p evil-beats
cargo publish -p evil-project
cargo publish -p evil-imports
cargo publish -p evil-render
cargo publish -p evil-exports
cargo publish -p midi-evil
```

Inspect every native package without uploading anything:

```bash
tools/audit-public-packages.sh
```

The audit uses `cargo package --list` in the order above, checks for packaged README/license notices, and rejects private compatibility paths/dependencies, local absolute paths, proprietary fixtures, and generated WAVs. Package allowlists contain only crate sources, explicitly selected desktop artwork, manifests, READMEs, and licenses. Reports are written under `target/public-package-audit/`. Use `--allow-dirty` only for a working-tree audit.

Full Cargo archive/registry verification requires the preceding native crates to have been published; it does not require any Oracle package. `cargo package -p evil-performance` can be verified independently because it has no native path dependencies. No publish step is part of the audit.

## Native `.evil` projects

A `.evil` file is a versioned, human-readable JSON document containing the song name, tempo, meter, reusable instruments and patterns, direct unique timeline performances, arrangement parts, gain, pan, mute state, and master audio settings. Its format identifier is `midi-evil-project` and the current schema version is 2; it contains no proprietary NanoStudio records or binary data. Version-1 `.evil`, legacy `.rmp`, and `rusty-music-project` JSON remain readable and migrate to the current format when saved.

Create and render a song from scratch:

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- project new "My Song" song.evil --tempo 120
cargo run --manifest-path compat/Cargo.toml -p oracle -- project add-track song.evil Lead --patch lead --gain 0.8 --pan -0.4
cargo run --manifest-path compat/Cargo.toml -p oracle -- project add-track song.evil Bass --patch bass --gain 0.9 --pan 0.2
cargo run --manifest-path compat/Cargo.toml -p oracle -- project add-note song.evil 0 69 0 128 --velocity 110
cargo run --manifest-path compat/Cargo.toml -p oracle -- project add-note song.evil 1 45 0 256 --velocity 120
cargo run --manifest-path compat/Cargo.toml -p oracle -- project show song.evil
cargo run --manifest-path compat/Cargo.toml -p oracle -- project render song.evil song.wav
cargo run --manifest-path compat/Cargo.toml -p oracle -- project render song.evil section.wav --start-tick 480 --end-tick 960
cargo run --manifest-path compat/Cargo.toml -p oracle -- project render-stems song.evil exports/stems
cargo run --manifest-path compat/Cargo.toml -p oracle -- project render-parts song.evil exports/parts
cargo run --manifest-path compat/Cargo.toml -p oracle -- project export-midi song.evil song.mid
```

Track indices are returned by `add-track` and shown by `show`. Note arguments are track, MIDI pitch, start tick, and duration. Native projects default to 480 ticks per quarter note; existing files keep their stored timing. Instruments own patch/kit references, gain, pan, program, and bend-range settings; tracks sharing an instrument also share its MIDI channel while retaining separate exact-named MIDI tracks. Synth patch references can be built-in preset names or `.json` paths relative to the `.evil` file. `project render` uses the embedded assignments to produce a stereo PCM16 WAV, optionally cropped to an exact tick range with pre-roll. `render-stems` and `render-parts` solo and temporarily unmute each selected track or timeline part, retain its routing/master processing and full tail, and use collision-safe one-based filenames. Their CLI selectors remain zero-based. Noteless batch items are skipped; explicit empty selections fail. Batches are non-transactional, and separately saturated stems need not sum to the full mix. `project export-midi` preserves exact track names, meter, tempo changes, gain/pan CCs, program mappings, and atomic output. Muted tracks remain as empty named tracks so engine track indices stay stable. An imported song's `source_midi` is stored in the project so Save can update the original MIDI file even after reopening it. If the MIDI file moves, **Relink MIDI** selects its new location without breaking future save-back.

Add a drum track with the built-in Maxwell kit, the original measured Chiptune recreation (`--kit chiptune`), or a relative `.evilkit` bank. The default MIDI mapping assigns notes 36–51 to the 16 pads; change it with `--base-note`. Notes outside the mapping or targeting empty pads are reported as skipped during rendering. The Chiptune kit is deterministic original synthesis informed by per-pad measurements, not embedded factory audio; see `docs/chiptune.md`.

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- project add-drum-track song.evil Drums --kit maxwell
cargo run --manifest-path compat/Cargo.toml -p oracle -- project add-note song.evil 2 36 0 480 --velocity 110
```

Edit notes and tracks, or convert MIDI into a native project:

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- project notes song.evil 0
cargo run --manifest-path compat/Cargo.toml -p oracle -- project move-note song.evil 0 0 --pitch 72 --start-tick 64 --duration-ticks 128
cargo run --manifest-path compat/Cargo.toml -p oracle -- project remove-note song.evil 0 0
cargo run --manifest-path compat/Cargo.toml -p oracle -- project mute song.evil 1
cargo run --manifest-path compat/Cargo.toml -p oracle -- project unmute song.evil 1
cargo run --manifest-path compat/Cargo.toml -p oracle -- project import-midi input.mid imported.evil --name "Imported Song"
```

Invalid edits leave the document unchanged. MIDI source tracks are remapped to contiguous native track indices and default to the `lead` patch for customization. Optional tempo changes after the initial tempo are preserved in the native JSON. Signed pitch-bend events, RPN 0 bend ranges, channel/polyphonic aftertouch, CC 1 modulation depth, and CC 11 expression are preserved through import, `.evil`, synthesis, and export. Other controller events are preserved and exported but explicitly counted as not rendered.

## Automation and AI agents

The non-interactive `oracle` CLI provides JSON inspection and render reports for scripting and AI agents. See `docs/cli-ai.md` for supported commands, error behavior, and a full-bar A17 test workflow.

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- project show song.evil --json
cargo run --manifest-path compat/Cargo.toml -p oracle -- midi inspect input.mid --json
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth list --json
cargo run --manifest-path compat/Cargo.toml -p oracle -- project render song.evil song.wav --json
```

## MIDI Evil desktop

Launch the native visual workspace:

```bash
cargo run -p midi-evil
```

MIDI Evil creates, opens, edits, saves, previews, and renders `.evil` projects. Its native dependency chain contains only `evil-*` crates; Standard MIDI loading lives in `evil-imports`, MIDI writing lives in `evil-exports`, and the optional `evil-porting` compatibility tooling remains separate. It includes a track panel with add/delete/duplicate/reorder and instrument/gain/pan/mute controls, `+` for synth tracks and `+KIT` for Maxwell drum tracks, a full-MIDI piano roll, a note inspector, and editable automation lanes for pitch bend, channel/polyphonic aftertouch, and arbitrary CC/RPN events. Add or drag automation points, edit exact ticks and values, and delete points with the same undo/redo history as notes. In a controller lane, choose a 1/4–1/64 ramp grid and use **Ramp to next** to replace the selected segment with linearly interpolated MIDI CC events for both native rendering and export. CC 1 modulation and CC 11 expression are rendered; unsupported CC/RPN events remain preserved for MIDI export and are explicitly identified as not rendered in the lane, preview, and WAV-export status.

The Dr. Maxwell workspace uses charcoal/plum panels, ivory displays, red accents,
and original Aseprite control icons. It has six workspaces:

- **Song** is a shared-pattern arranger. Add and drag parts, crop or rename them, duplicate linked parts or the selected loop, detach a part with **Make unique**, merge it into the track timeline, or double-click it to edit its pattern.
- **Piano Roll** edits either the selected shared pattern or the track's unique timeline, with a fixed keyboard and bar ruler, note labels, quantize/transpose/copy/paste/cleanup operations, and an **Automation** toggle. Controller lanes edit the same pattern/timeline context, and bar lengths follow the imported time signature.
- **Mixer** provides track gain faders, pan, mute, master gain, and output sample rate.
- **Synth** opens Evil Synth with grouped voice/filter and modulation/effects panels and an amplitude-envelope display.
- **Keyboard** opens the selected track's instrument in Maxwell's performance lab: three octaves of playable keys, a spring-return pitch wheel, and tone/delay XY pads.
- **Pads** opens Evil Beats: a 4×4 performance grid with an original Maxwell drumkit, WAV loading, pad editing, stereo output controls, and held-pad repeat at the song tempo.

The **Project** menu contains file/import/save commands; **Export** offers MIDI, full-song and transport-section WAV, soloed track-stem directories, and arrangement-part directories.
**Play / Stop** controls the rendered preview and shows elapsed playback time. **REC** starts a repeating take into the selected track or arrangement part; **Stop / TAKE** commits the accumulated notes and controllers as one undoable edit. An independent recording clock captures the first note in an empty song or silent loop even when no audio preview can be rendered. Structural track/arranger edits are locked until the take is committed so its destination cannot change. Recording can use the on-screen keyboard, pads, or a desktop MIDI input selected beside the transport. Held-pad audio repeats are captured as individual hits at their sample-clocked onset times. **Quantize recording to 1/16** is optional. Loop recording overdubs the selected shared pattern and therefore every part linked to it; use **Make unique** first for an independent variation. **Start bar** chooses where playback begins; without repeat, playback continues through the song and release/effect tail. **Loop end** and **Repeat section** repeat an exact bar range for composing. Click a bar in the Song ruler to select it, and use the numeric controls for multi-bar ranges. A green playhead follows the audio clock, wraps at the repeat boundary, and remains correct through tempo changes. Changing the range stops the previous preview. The track rack and inspectors scroll independently in smaller windows.

On **Keyboard**, play with the mouse (including glissando) or use **A W S E D F T G Y H U J K O L P ; '** for computer-keyboard chords. **Z / X** shifts octaves; velocity and sustain controls shape the performance. **Escape / All notes off** silences held notes and delay tails. The tone pad controls filter cutoff/resonance, and the space pad controls delay time/wet mix. XY changes share the current synth draft; use **Save & assign…** in the **Synth** view to keep them. Live playing auditions the instrument immediately; arm **Record** to capture the performance into the selected timeline or pattern.

In the browser, **Keyboard** plays through an audio worklet that runs the same synth. The apostrophe is left to the browser there, so the letters play seventeen notes. The pads and the knob edit the track's draft, as on the desktop. A synth patch given through **Load files…** plays too, up to 32 MiB of file and 96 MiB of samples; a sound over either says so and still plays in the song. A sound whose voices cost too much to play sixteen at once live plays fewer, and the view says how many.

In the browser, **Pads** plays through the same worklet, and its files are the page's: **Open bank** and **Load WAV/AIFF** pick a file, **Save bank** and **Save WAV** write one or download it. A bank opened there may be a file of 48 MiB and hold 2,880,000 samples in all, both channels counted, which is one stereo pad of 30 seconds at 48,000 Hz; a file over either is refused with the figure, and a sound is refused when the bank has no room for it. A larger kit still plays in a song. The project names its kit and does not hold it, so a saved bank is given again through **Load files…** at the next visit; until it is, the track shows no bank and says which file to load.

Ctrl/Cmd+N/O/S handles new/open/save, Ctrl/Cmd+Z/Y handles undo/redo, Space toggles preview, and New/Open/Import confirms before discarding unsaved work. Click empty space to add a note, drag notes to move them, drag the right edge to resize, and press Delete to remove the selected notes. Dragging a note that is selected with others moves or resizes all of them by the same amount. On a touch screen a tap takes the nearest note, dragging empty space scrolls, and the selected note is resized by its end. The bar under the roll moves, resizes, marks and deletes the selected notes and sets the pitch, velocity, start and length of the one at the cursor. In the roll, **M** marks the selected notes so the arrow keys can move on and select others with them, and pressed again when every selected note is marked takes the mark off the cursor's note. **Render WAV** uses the same shared `evil-render` engine as the CLI and produces a stereo mix with the project's embedded patches and mix settings; **Section WAV** uses the current transport range with exact pre-roll/cropping. **Track stems** and **Arrangement parts** queue soloed PCM16 WAVs in a chosen directory, writing each completed file before starting the next. Preview and WAV rendering run on worker threads; New/Open/Import cancels stale jobs. **Export MIDI** writes an engine-compatible `.mid`, while **Save** also updates the original MIDI file for imported songs.

Desktop WAV export overwrites an existing file in place, following symlinks and preserving hard links and file permissions. A write failure can leave a partial replacement. For a new destination, the app stages the complete WAV in the same directory and publishes it atomically. The destination filesystem must support hard links. On the first new-file export in a directory per session, the app attempts to remove its temporary WAV files left there for more than a day.

Launch it directly with a MIDI file and optional engine hints:

```text
midi-evil [--project <dir>] [--track <name>] <file.mid>
```

A second invocation forwards its file/track/project options to the running instance and focuses it. `--project` supplies dialog and relative-path hints; `--track` selects the exact track name without changing it.

**Import MIDI** converts a Standard MIDI File into an editable native document. **Play** renders the current project and plays it through the default audio device; **Stop** ends playback. Opening, replacing, or previewing another project stops the previous preview. These controls use the same note and tempo-map conversion as the CLI.

A public-domain example is included at `examples/public-domain/bach-invention-02/bach-invention-02.mid`. It is Bach's Invention No. 2 in C minor, BWV 773, downloaded from the Mutopia Project, whose entry marks it “Public Domain / CC: No rights reserved.” See `examples/public-domain/bach-invention-02/SOURCE.md` for the source URL, dedication text, and checksum.

Dr. Maxwell is the app logo and mascot, with a dedicated MIDI Evil icon and full splash selected by the user from the Insiculous branding assets. The icon appears in the toolbar, and the splash appears in the welcome/About window. Editable masters and runtime PNGs are stored together:

- `crates/midi-evil/assets/midi-evil-icon.aseprite`
- `crates/midi-evil/assets/midi-evil-icon.png`
- `crates/midi-evil/assets/midi-evil-splash.aseprite`
- `crates/midi-evil/assets/midi-evil-splash.png`
- `crates/midi-evil/assets/maxwell-controls.aseprite`
- `crates/midi-evil/assets/maxwell-controls.png`
- `crates/midi-evil/assets/SOURCE.md`

Re-export the app images in Aseprite without using any NanoStudio artwork:

```bash
aseprite -b crates/midi-evil/assets/midi-evil-icon.aseprite \
  --save-as crates/midi-evil/assets/midi-evil-icon.png
aseprite -b crates/midi-evil/assets/midi-evil-splash.aseprite \
  --save-as crates/midi-evil/assets/midi-evil-splash.png
```

## Original synth and sound effects

## Standard MIDI import and rendering

Inspect a `.mid` file and render its notes with a preset or custom patch:

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- midi inspect input.mid
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth render-midi input.mid lead lead.wav --track 1
```

The importer supports format 0 and format 1 Standard MIDI Files with metrical timing, multiple tracks, overlapping notes, track names, tempo changes, signed pitch-bend events, RPN 0 bend ranges, channel/polyphonic aftertouch, CC 1 modulation depth, and CC 11 expression. Format 2 and SMPTE timing are rejected explicitly. Other MIDI controller events are preserved for export and counted as not rendered.

`init-mix` and `render-mix` also accept `.mid` input in place of a project:

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth init-mix input.mid midi-mix.json
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth render-mix input.mid midi-mix.json midi-song.wav
```

## Assisted WAV recovery

The native `evil-imports` crate and CLI analyze user-owned WAVs and emit JSON reports and editable `.evil` onset drafts. Reports include duration, active range, peak/RMS, all detected onsets, and three tempo candidates. Drafts quantize onsets into a reviewable guide track; they are not claims that every onset is a drum note or a complete transcription.

```bash
cargo run -p evil-imports -- inspect Dreams.wav
cargo run -p evil-imports -- draft Dreams.wav dreams.evil --bpm 110 --grid 16
```

`--bpm` overrides the top tempo candidate, and `--grid` accepts 1, 2, 4, 8, 16, or 32. The current native projects for **Dreams**, **Foolish Thoughts**, and **The Dagobah Vision** are under `target/recovery/`. Waveform/spectrogram inspection, loop detection, bass/lead pitch tracking, confidence-based editing, patch matching, and A/B rendering remain staged work. Recovered projects are editable approximations, not exact master restores.

## Original synth and sound effects

The `evil-synth` engine generates audio from oscillators, pitch sweeps, ADSR envelopes, filters, modal partials, and seeded noise, with optional user-imported sample oscillators. Native project rendering produces stereo output; the standalone synth also supports mono PCM16 WAV.

### Sound library

The track rack is beside every view, Pads included, in a window at least 1120 points wide. In a narrower one the bars have the sound's buttons, the **Track** button opens the rest of the rack, and **More** opens what else the bars leave off. Choose a track, click the sound name, and search **All sounds**, **Factory**, or **User loaded**. All 12 built-in synth presets and the Maxwell and Chiptune kits are available. **Previous / Next** and **Alt+Left / Alt+Right** wrap through the current search and collection; typing in a text field leaves these shortcuts alone.

**Load files…** accepts multiple JSON synth patches or EVILKIT banks, matching the selected track's type. Valid files are remembered between app launches, and the first is assigned immediately; missing or invalid files leave the assigned sound intact. Saved custom patches and linked banks also enter the library. Files stay in their original locations, so keep them available. Project-relative references remain portable across Save As, including sibling folders. Shared instruments change for every track using them. Finish an active recording take before switching sounds. Unsaved drafts follow their instruments across track navigation, reordering, and note-only undo/redo; replacing a sound or restoring different instruments from history asks before discarding drafts. Unavailable files are skipped when cycling, and remembered entries can be forgotten without deleting their files.

**+ Add track** adds a synth track or a drum track from any view. The Mixer's strips have each track's gain, pan and mute, so the rack leaves them out there. Mixer inserts and sends stack at narrow widths, and native accessibility support is enabled for standard controls.

**Project → Recover rhythm from WAV…** exposes the existing assisted onset recovery: choose a WAV, automatic or manual tempo, and quantization, then create a separate `.evil` file in a background worker. The result reports note count and tempo and can be opened explicitly. This creates editable click-note rhythm approximations, not pitch transcription.

### Evil Synth instrument editor

Use the **Synth** tab to open the instrument editor. Its controls are grouped into **Voice & Filter**, **Samples**, **Modulation**, and **Insert FX**:

- **Voice & Filter:** 36 basic waveforms, frequency sweeps, detune, pulse width, mix/sync/ring modes, poly/mono/legato voices, unison, velocity response/filter tracking, glide/accent, modal partials with pitch-dependent gain and one-shot decay, independent amplitude/filter ADSRs, and LP/BP/HP filters.
- **Samples:** WAV/AIFF import, playback bounds, loops, key zones, and keyboard slicing. The Samples toolbar records the microphone or resamples the transport section into Osc A. A sample shared by several zones is held once, and written once.
- **Modulation:** two auxiliary envelopes with signed routes, plus up to eight LFO lanes with hertz or tempo-synced rates, sine/square/saw/triangle/random-step/random-ramp waveforms, per-note fade-in, selectable modulation targets, and amplitude-transition smoothing. Random lanes use the patch seed and match exactly between offline rendering and live playback; legacy patches default to immediate fade-in.
- **Insert FX:** waveshaper followed by mono, stereo-cross, or ping-pong delay. The piano-roll automation controller menu names their six CC lanes (20–25).

A three-octave keyboard stays at the bottom while the controls scroll. Play by mouse, computer keys, or connected MIDI; adjust octave, velocity, and sustain, or use **All notes off / Escape**. Voice edits apply to the next note, and filter/effect edits update live. The separate **Keyboard** page shares the same draft and adds XY pads and a pitch wheel.

The **Patch** menu has **New**, **Load patch…**, **Duplicate**, **Reset** and **Undo reset**; **Compare** and **Save & assign…** stand beside it. Loading inside the synth editor opens an unassigned draft for audition; loading with the rack's **Load files…** assigns the sound to the song immediately. Expand **Preset / Output** for the patch name, gain, pitch tracking, noise seed, and MIDI defaults. **Save & assign…** assigns the custom JSON patch to its track and preserves the relative path and optional General MIDI program in the project. It saves the edits while **Compare** is on, too.

In the browser the editor has everything but the microphone, and its files are the page's: **Load patch…** and each **Load a sample** pick a file, and **Save & assign…** writes one or downloads it. A patch opened or saved there may be a file of 32 MiB (8 MiB where an older patch has its samples written as numbers), a sound file 48 MiB, and a draft holds 96 MiB of samples in all, each distinct one counted once with those Reset would give back; whatever is over one of these is refused with the figure. The project names the patch and does not hold it, so it is given again through **Load files…** at the next visit. A section is resampled in the render worker, and must fit both a sample's 30 seconds and what **Play** may render.

The built-in **Max Nasty** (`nasty`) preset recreates the character of NanoStudio's A17.Nasty using original synthesis: reference-matched 1.25 oscillator sync and middle-C tuning, independent vibrato, saw-up/saw-down sync-ratio LFO lanes with tempo-map-aware `beats_per_cycle` timing, phase-continuous square-wave LFO4-to-LFO3 rate modulation, calibrated saw-down amplitude articulation, pitch-dependent gain for the original's stronger low notes, a near-open 24 dB low-pass filter with half-rate key tracking, and 50% wet ping-pong delay with measured 0.75-beat timing, a 375 ms cap, and calibrated feedback/tail length. Filter key tracking has a configurable ratio in shared offline/live rendering and Patch Lab; legacy patches retain the default 1.0 ratio. The preset uses no copied samples or original NanoStudio audio. The source preset's Hard waveshaper is bypassed and is therefore not needed in the recreation. Mono-only CLI renders fold the delay down to a mono feedback delay; desktop preview and stereo project/mix renders preserve the stereo routing. Matched two-bar melody comparison brings every note gate within +0.26/-2.01 dB of its reference and reaches 0.9260 complete-envelope correlation, but older held-note RMS matches are not preserved and dry-envelope, spectral, and stereo-width differences remain; see `docs/a17-nasty.md` for measurements and limitations.

The built-in **Evil-303** (`nano-303`) preset adds original 303-style saw synthesis, resonant filter-envelope modulation, previous-note pitch glide, and velocity accents with filter/gain boosts. Patch JSON exposes `glide_seconds`, `accent_velocity_threshold`, `accent_filter_octaves`, and `accent_gain` for calibration and custom patches.

The built-in `glocken` preset introduces modal synthesis for GlockenBlocks: independently tuned inharmonic partials with separate exponential decay times and pitch tracking. Patch JSON supports up to 16 `modal_partials` with `ratio`, `amplitude`, and `decay_seconds`.

```bash
# List the original SFX and instrument presets
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth list

# Render a preset directly
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth render laser laser.wav

# Save an editable patch, customize it, then render the result
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth init laser my-laser.json
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth render my-laser.json my-laser.wav
```

Patch JSON includes the sample rate, duration, gain, optional General MIDI `midi_program`, pitch-tracking mode, optional `pitch_gain_per_octave` scaling around middle C, random seed, oscillator settings, optional oscillator sync and unison, envelope, and optional filter, primary LFO with Off/Key/Beat phase sync and optional `beats_per_cycle` timing, additional modulation lanes, and delay settings. Off follows absolute song time, Key preserves note-on reset, and Beat follows the sequencer's tempo-mapped phase; legacy patches default to Key. Imported program changes, CC 7 volume, and CC 10 pan are preserved on export; tracks may override the patch's program with their own `midi_program`. Sampled audio stands at the end of the file, in a list named `audio`: each distinct channel once, as base64 of its little-endian 32-bit floats, and `samples` and `right_samples` say which channel by its place in the list. Patches written before that have the samples themselves there, as numbers, and are read for good. Missing fields use documented defaults in the `evil-synth` data model. Rendering the same patch and seed produces identical audio. Repeated tonal notes also reuse a bounded voice cache to avoid redundant oscillator work; noisy patches retain per-note variation.

Render project notes with a patch, optionally selecting one source track:

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth render-project MySong.prj lead lead.wav --track 1
```

Omit `--track` to render every track with the same patch. Overlapping notes are independent polyphonic voices. With `pitch_tracking` enabled, oscillator frequencies follow MIDI pitch relative to note 69; disable it for fixed-pitch drums and effects. Note velocity controls voice gain.

### Evil Beats

The native `evil-beats` crate provides original sample-pad drum voices with semitone tuning, velocity-sensitive gain, one-shot or timed-gate playback, non-destructive trim ranges, forward/reverse and gated-loop modes, ADSR release behavior, and 32-voice oldest-first allocation with two choke groups. Independent per-voice LP/BP/HP filters and three filtered, panned output buses receive post-pad-gain/pre-pan sends. Offline and live playback share the same cursor, voice allocator, filter processors, and bus graph. It has no Oracle dependencies. It also provides validated 16-pad banks, mono/stereo WAV loading, a deterministic synthesized starter kit, a stereo player with sample-clocked repeat, and deterministic offline stereo kit rendering shared by native projects.

Open **Pads** for Dr. Maxwell's rhythm lab. Pads are numbered from the bottom left; play them with the mouse or **Z X C V / A S D F / Q W E R / 1 2 3 4**, from anywhere in the view but a text field while **Letter keys play pads** is on. The pads are one Tab stop: the arrows, Home and End move its cursor, which chooses the pad to edit without striking it, and Enter plays it. Hold pads with **Repeat held pads** enabled for rates from 1/1 to 1/32 at the current song tempo. **Silence all / Escape**, leaving the page, and losing window focus stop playback/repeat.

Right-click a pad or choose **Edit Pad** to rename it, load a mono/stereo PCM or float WAV (8–192 kHz, up to 30 seconds), adjust tuning/envelopes, trim the playback frame range, crop destructively to that trim, normalize source peaks, choose forward/reverse or gated-loop playback, assign an independent voice or choke group 1/2, or export the processed pad as WAV. **Undo sample edit** takes back the last crop, normalize, effect, **Clear pad** or file loaded over a pad. Stereo imports are downmixed to mono; **Output** gives each pad gain, stereo pan, mute, and three bus sends, plus bank master gain and per-bus filter/gain/pan/mute controls. **New bank** starts empty; **Lab kit** restores the original synthesized sounds.

**Save bank** (or Ctrl/Cmd+S while on Pads) writes a portable `.evilkit` JSON file with embedded audio and pad settings. **Open bank** restores it. Use **+ Add track → Drum track** in the track rack to add the built-in Maxwell kit to the song, or use **Load files…** there to assign a `.evilkit` bank. Opening Pads on a drum track loads that instrument's bank; saving automatically updates the original track's kit reference, relative to the project when possible, so subsequent native CLI/GUI rendering uses the edited bank. Save the project as well to persist the updated reference. Arm **REC** to record direct and held-repeat pad hits into the selected drum track or pattern. Bus filters preserve their tails through offline gaps and after the final hit, with a bounded quiet-tail limit.

### Stereo mixes

Native `.evil` instruments also support four ordered channel inserts and two post-channel sends into project-wide effect buses. Mixer automation follows an insert when it is moved, in tracks and in patterns that other instruments also play. Points left by a removed insert drive nothing until Undo brings it back. The shared offline/live graph currently includes waveshaper, second-based and beat-synced delay, bitcrush, three-band EQ, stereo-linked compression, chorus, flanger, and stereo reverb inserts with deterministic bounded tails; older projects default to no extra inserts and zero sends. Beat-synced delays follow the complete project tempo map, while CC 23 time automation overrides beat sync with second-based timing. Channel settings are validated and preserved in project JSON, and the same routing applies to synth and drum tracks.

Generate a per-track mix configuration, edit the assignments, and render one stereo file:

```bash
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth init-mix MySong.prj mix.json
cargo run --manifest-path compat/Cargo.toml -p oracle -- synth render-mix MySong.prj mix.json song.wav
```

The open JSON mix format has a shared `sample_rate`, `master_gain`, and a `tracks` array:

```json
{
  "sample_rate": 48000,
  "master_gain": 0.8,
  "tracks": [
    { "track": 1, "patch": "lead.json", "gain": 0.8, "pan": -0.4 },
    { "track": 2, "patch": "bass", "gain": 0.9, "pan": 0.0 }
  ]
}
```

Patch names can be built-in presets or `.json` paths relative to the mix file. Gain ranges from 0 to 1; pan ranges from -1 (left) to 1 (right), using equal-power panning. The final stereo mix is soft-limited and written as PCM16 WAV.

## Arcade controls

LOOP, SNAP, MUTE and SUSTAIN use rockers: click, or Tab to one and press Space or Enter.
The ON/OFF marking and handle position show its state. Turn a dial by dragging up or right
to increase, down or left to decrease; hold Shift for fine adjustment. Arrow keys change
one parameter step, and Home/End reach the endpoints. Scrolling a panel leaves dials alone.

Click a dial's numeric readout to type an exact value in the displayed units (gain is the
raw 0–1 value, times are seconds). Enter or leaving the field commits; Escape cancels.
Invalid or empty entries leave the parameter unchanged. Project dial and numeric-readout
drags form one Undo step; synth drafts continue to audition live and retain their
Save & assign / Reset workflow. Short windows put New, Load, Duplicate and Reset in the
Synth's Patch menu, keeping Compare, Save & assign and page tabs visible while scrolling.

## Design

- Keep code DRY, simple, and organized around focused responsibilities.
- Keep NanoStudio compatibility without making proprietary formats the only workflow.
- Prefer standard MIDI for performance data and open audio formats for interchange.
- Build original synthesized instruments and sound effects.
- Create UI artwork as original Aseprite masters with app-ready exports. Do not use original NanoStudio artwork in the rendered UI.

## Verify

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --manifest-path compat/Cargo.toml --workspace
cargo clippy --manifest-path compat/Cargo.toml --workspace --all-targets -- -D warnings
```

Run the tracked, hardware-independent native parity audit from a clean checkout:

```bash
tools/audit-native.sh
```

It checks formatting, all native tests, strict Clippy, the focused `native_parity` end-to-end workflows, and a release desktop build. The focused workflows cover public-file MIDI edit/save/export/reimport, portable 16-pad WAV kits and dense hits, Chiptune project rendering, deterministic full/section/scoped WAV artifacts, desktop save/reload and MIDI export/reimport, queued stem/part WAV workers, and preview-source/meter consumption without an audio device. Keep these native checks distinct from the private compatibility/Oracle suite. Reference-calibration commands and their remaining approximation limits are documented in `docs/a17-nasty.md`, `docs/nano303.md`, `docs/glocken.md`, and `docs/chiptune.md`.

The virtual-microphone test is ignored by default rather than silently passing. On Linux, run it only with the tracked ALSA null input, which captures silence without touching a physical microphone:

```bash
ALSA_CONFIG_PATH="$PWD/tools/alsa-null.conf" \
MIDI_EVIL_VIRTUAL_AUDIO_SMOKE=1 \
cargo test -p midi-evil virtual_microphone_records_and_embeds_in_osc_a -- --ignored --nocapture
```

Interactive and physical-device release gates are separate from headless parity results: exercise direct arranger drag and editing during playback; piano-roll add/move/resize/delete and automation gestures in shared and unique contexts; physical MIDI note/velocity, bend, aftertouch, CC, disconnect/reconnect and loop recording; and real audio-output/microphone listening checks. The detailed packaging status and remaining release gates are tracked in `docs/release-readiness.md`. No physical MIDI device or real microphone is exercised by the automated audit.

## License and redistribution

Native source code is available under the [MIT License](LICENSE), and every publishable crate carries the license and a crate-specific README. Dr. Maxwell/Aseprite provenance is preserved in `crates/midi-evil/assets/SOURCE.md`. The selected source assets are byte-identical to their recorded Insiculous revision; that project's policy permits them in free releases and requires a documented human cleanup pass before paid distribution. The public-domain Bach fixture has its own source and checksum notice beside the MIDI files. Proprietary NanoStudio projects, banks, artwork, fixtures, and generated reference WAVs are not packaged.
