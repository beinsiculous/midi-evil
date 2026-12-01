# W5b's spike — what a browser does with MIDI Evil's files (2026-12-01)

A throwaway on `spike/w5b-files`, cut from `jesse` at `a624a51`, never merged and not pushed;
built and measured by Claude Opus 5.5 from `review/web-w5b/spike-handoff.md`. Its scripts are in
that worktree under `coordination/web/probes/spike-w5b/` (`run.sh 1 2 3 3w 4 5 6 7 8 9 10`), its
transcripts under `target/spike-w5b/results/`. Headless Chromium 151 and Firefox 153 through
Playwright 1.62.1 on bob-ross, `wasm-release` builds, served on 127.0.0.1 with no COOP or COEP.
Timings are three runs, Chromium / Firefox. Not answered, because no headed browser was opened:
a real chooser's Escape and where focus returns; Chromium's "multiple downloads" prompt; whether
a picked handle asks again on a later save or after a reload; the back/forward cache, which
Playwright disables in both browsers.

W5b's section of the plan is written from these.

1. **A chooser opens from the frame the application acts in, and for about five seconds
   after the key.** An `<input type="file">` clicked in the handler, the next frame, or sixty
   frames later opens in both browsers; at 4 s the activation still holds, at 6 s it does not.
   A chooser refused for want of a gesture throws nothing and sends nothing: one console line.
2. **A cancelled chooser is not reliably told to the page.** Chromium sends the input's
   `cancel`; headless Firefox, with nothing intercepting, sends nothing, ever. Playwright
   drives `filechooser` with one file or several and has no cancel of its own (`setFiles([])`
   is a `change` with no files). A pick that never answers must therefore be an ordinary state.
3. **Every Playwright evaluation is a gesture**, in both browsers, and Playwright's Firefox
   skips the activation check for choosers. A row that evaluates cannot prove a gesture rule.
4. **`rfd` on the web is not something to build on.** Its overlay has no dialog role, no name
   and no focus trap, and sits last in the Tab order; its `write` answers `Ok` whether the file
   was downloaded, declined or cancelled; in Firefox its pick never resolves on a cancel. It
   costs 38 KB of wasm.
5. **Reading a picked file on the page costs a frame from about 40 MiB.** `arrayBuffer()` and
   the copy into wasm memory: 1 MiB, 4–7 / 5–7 ms; 40 MiB, 29–43 / 66–72 ms with a longest
   frame of 17–30 / 18–21 ms; 200 MiB, 127–130 / 276–309 ms with frames of 56–75 / 67–85 ms.
   The application's memory grows by the file and never shrinks.
6. **A picked `File` posted to a worker costs the page nothing.** The post is under 1 ms at
   every size, and the worker has 40 MiB in 20–35 / 37–65 ms by `FileReaderSync` or
   `arrayBuffer()`. Against the real render worker, with one line added to its script, the
   `large-kit` request sent as a `Blob` held the page 0–1 ms where today's copy holds it 20–26,
   and the render's answer was the same. **The cheapest way to keep a picked kit is to keep
   the `File` and post it with each Play.**
7. **The File System Access pickers are Chromium's alone, and no driver reaches them.**
   Firefox has no `showSaveFilePicker` or `showOpenFilePicker`, over http or https. In headless
   Chromium both reject with `AbortError`, as a cancel does; without a gesture, `SecurityError`.
8. **The origin private file system takes the same write in both browsers**, so it can stand
   in for a picked handle in a gate: `createWritable`, `write`, `close`. A reader sees the old
   content until `close` resolves and the new after; `abort` keeps the old; two writers both
   succeed and the last close wins. 40 MiB writes in 68–73 / 36–44 ms. Firefox refuses it in a
   private window (`SecurityError`).
9. **A download tells the page nothing, and needs no gesture.** `<a download>` on a `Blob`
   URL was delivered in every case tried, activation expired included; completed, cancelled
   or blocked, the page sees no event. The URL may be revoked at once after the click.
   Playwright's `download` gives the name and the bytes.
10. **Two downloads from one gesture both arrive**, headless, in both browsers; Chromium
    delivers ten a gesture and drops the rest silently. What a headed Chromium asks is not
    measured.
11. **A browser renames what it downloads**: `/` and `:` become `_`, a name with no
    extension gains one from its type, a leading dot is dropped. `song.evil` stayed
    `song.evil` under every type tried.
12. **A stored zip made as a `Blob` of `Blob` parts costs the page nothing.** Eight entries
    of 50 MiB: built in 1 ms with no memory added when each WAV is a `Blob` the worker made;
    120–149 / 105–115 ms and 400 MiB more when the parts are `ArrayBuffer`s, which the
    constructor copies. `unzip -t` and Python's `zipfile` accept it. The `zip` crate, for the
    same job on the page: 1.6 GiB of wasm memory and a frame of 0.7–1.4 s.
13. **A CRC-32 is cheapest in the render worker's wasm**, over the WAV before it leaves:
    about 28 / 110 ms for 50 MiB, against 77–184 / 339–362 in JavaScript.
14. **A WAV is 11 MiB a minute, and a plain zip holds 4 GiB.** A stem admitted by W4's
    estimate is at most about 150 MiB, or 511 MiB if padded with silence to the range's end;
    Zip64 is needed past about 372 stem-minutes in one archive.
15. **Making the WAV in the worker costs time and no memory.** The worker's wasm memory is
    the same whether it hands back planar `f32` or WAV bytes (122 MiB for `bach`, 912 for
    `one-track-at-the-limit`); the wall time rises 17–22 % on `bach` and 50–65 % on the long
    track (3.5 / 13 s); the page's longest frame stays ordinary. The bytes are the desktop's
    within one least significant bit, as W5a found, never by hash.
16. **Firefox copies a `Blob` to download it** (300 MiB more for a 300 MiB WAV, released
    afterwards); Chromium does not.
17. **`beforeunload` asks only after a gesture**, in both browsers, on reload, navigation and
    close; Playwright sees it as a `dialog` of type `beforeunload`.
18. **eframe's storage is `localStorage`, 5.2 million characters, and its save on close never
    runs**: it listens for an event named `onbeforeunload`, which no browser sends, so the
    sound library is written only by the 30 s auto-save.
19. **Bytes can be kept between visits**: a 40 MiB kit as a `Blob` in IndexedDB writes in
    15–16 / 66–100 ms and reads after a reload in 12–23 / 47–54; `localStorage` refuses it.
20. **A picked `File` is a snapshot in Chromium and live in Firefox.** When the file changes
    on disk, Chromium's later reads fail (`NotReadableError`) and Firefox's give the new
    content under the old size. Neither tab is told.
