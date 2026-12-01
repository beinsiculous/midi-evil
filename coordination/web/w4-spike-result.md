# W4's spike — what a Web Worker does with MIDI Evil's render (2026-11-30)

A throwaway build on `spike/w4-worker`, cut from `jesse` at `4f3a5cb`, never merged and not
pushed; built and measured by Claude Opus 5.5 from `review/web-w4/spike-handoff.md`. Its scripts
are in that worktree under `coordination/web/probes/spike-w4/`. Headless Chromium 151 and
Firefox 153 through Playwright 1.62.1 on bob-ross (i9-14900HX, 15.8 GB), `wasm-release` builds,
served on 127.0.0.1 with no COOP or COEP. Timings are three runs, Chromium / Firefox. Frame
times are from a log that keeps both a frame's timestamp and the time its callback ran. Not
answered: classic workers, any headed browser, Safari, a phone, and memory against track count
in Firefox.

W4's section of the plan is written from these.

1. **A module worker runs in both browsers, and either artifact renders in it.** The
   application's own module starts in `new Worker(url, { type: "module" })` once its start
   entry returns early where there is no window; so does a second artifact built from the
   render crates alone. Their PCM is equal to each other's and to the page thread's, sample
   for sample. The second artifact is 0.99 MiB raw, 0.30 MiB gzipped, against 6.3 and 2.5;
   answers its first message in 27–30 / 55–62 ms cold against 55–76 / 87–97; and idles at
   7 / 16 MiB of process memory against 29 / 72. A compiled `WebAssembly.Module` posted from
   the page to a worker works with no special headers.
2. **Transfer costs nothing; a copy costs the page a frame or more.** A five-minute stereo
   render is 115 MB of planar `f32`. Copied back it holds the page 36–45 / 41–52 ms;
   transferred, 17 / 18 ms, an ordinary frame. Getting it out of the worker's wasm memory is
   one copy of 31–34 ms on the worker's thread. `RenderOutput`'s other fields derive no serde
   and were carried as hand-written JSON and one flat array of meter blocks.
3. **With the render in a worker the page's longest frame is an ordinary one — until the
   sound is handed to the audio context.** `bach`, `bach-at-the-limit`,
   `chords-at-the-limit`: 17–29 / 18–24 ms, against 468–667 / 2961–3955 ms in place. But
   filling an `AudioBuffer` in one `copyToChannel` holds the page about 6 ms per minute of
   sound: 41–51 ms at five minutes, 166–1331 ms at thirty. **Copied in slices of 1,048,576
   frames, one a frame, the longest frame is 17–24 ms at every length to sixty minutes**, and
   the sound starts one frame later per 21.8 s of audio (0.23 s for five minutes, 1.4 s for
   thirty).
4. **A worker is not slower**, but Chromium's first render in a page is about 1.8 times a
   later one, and a fresh worker's first about 13% over. Firefox shows neither. Sound already
   playing keeps exact time through a render, in a worker or in place.
5. **A cancel cannot reach a running render; terminating it is the only stop.** As served
   `crossOriginIsolated` is false and `SharedArrayBuffer` does not exist. A cancel posted
   100 ms into a render was read after the render's own result. `terminate()` returns at
   once; a new worker answers 10–11 / 37–45 ms later; twenty workers terminated mid-render
   leaked nothing.
6. **A worker keeps the most memory it ever used.** Wasm memory does not shrink: 3.8 GiB
   after a sixty-minute render until the worker is terminated.
7. **The limit is the worker's 4 GiB of wasm memory, and track-minutes do not predict it.**
   One track: 283 MiB at five minutes, 564 at ten, 1127 at twenty, 1922 at thirty, 3842 at
   sixty. Each further track adds about 15.5 MiB a minute (two tracks of thirty minutes,
   2388 MiB); two tracks of forty-five minutes fail. The whole browser peaks near 0.9–1.2 GB
   for a five-minute render and 4.5–4.9 GB for thirty. Neither the `u32` frame count nor
   `createBuffer` binds before that.
8. **What the page hears of a failure depends on how it is thrown.** The wasm build's panic
   strategy is abort: a panic and an exhausted memory both arrive as `RuntimeError:
   unreachable`, told apart only by a panic hook. Thrown synchronously from `onmessage` it
   is an `error` event; after any `await`, the page receives nothing. A worker terminated
   mid-render sends nothing. A script or glue that fails to load gives a bare `error` event
   with no message; a missing wasm gives its sentence. A missing source comes back as its
   ordinary sentence. After every one of these a fresh render on the page and in a new
   worker was correct; so was the trapped worker itself.
9. **A message posted before a module worker's handler exists is lost**, in both browsers,
   unless the worker sets `onmessage` first and queues until its module is ready.
10. **A frame's timestamp hides a short block in Chromium.** A 30 ms block showed as a
    16.7 ms frame by timestamp and 36–45 ms by the callback's own clock. The gate's
    `longestFrameBetween` reads timestamps, so a bound in tens of milliseconds needs the
    callback's clock.
11. **The recovery draft in a worker is the page's draft, byte for byte.** A ten-minute WAV:
    263–349 / 1057–1129 ms in the worker with the page's longest frame 20–33 ms, against the
    page held 279–315 / 1029–1068 ms in place.
