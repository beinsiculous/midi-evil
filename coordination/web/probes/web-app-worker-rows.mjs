// The worker group: the render in its worker, each row from a fixture of the gate's bundle and the
// settings of the gate's query it names, judged by what the audio tap hears, what the page writes
// and what the gate's bundle publishes beside its other markers on the canvas — the transport's
// phase, the application's own wasm memory, the workers running, the sounds held and the last
// worker's memory. Every frame a row bounds is measured by its callback clock as well as its
// timestamp. web-app-probe.mjs runs them, after the playing group's preflight of the tap.
//
// The gate's server answers `/__gate/refuse?name=FILE` by refusing that file of the gate's bundle
// until `/__gate/refuse` clears it, and `/__gate/release?which=script|both` by serving a worker
// script, or a script and a module, stamped with another release than the page's, until
// `/__gate/release` clears it.

import { readFileSync, readdirSync } from "node:fs";

import { expectFixture } from "./web-app-matrix-rows.mjs";
import {
  KEYS,
  chooseAndHearIt,
  notesInTheRoll,
  record,
  refreshAndHear,
  secondsOf,
  sendNote,
  sentence,
  start,
  stopTake,
} from "./web-app-midi-rows.mjs";
import {
  FRAME_BOUND_MILLISECONDS,
  expectSilence,
  firstSoundSince,
  logFramesOver,
  longestFrame,
  readTransport,
  setTransportBox,
} from "./web-app-playing-rows.mjs";
import { plain } from "./web-app-rows.mjs";

const HEARD = 0.01;
const RENDER_STOPPED = "Render stopped.";
const COULD_NOT_RENDER = "Could not render audio: ";
const WITHOUT_PREVIEW = "Recording with the independent clock; audio preview unavailable: ";
const PANIC = "the gate asked for a panic";
// The longest a render in either browser takes here: the gate's Firefox, slower than a visitor's,
// renders the longest fixture in about a minute.
const RENDER_DEADLINE_MILLISECONDS = 120000;
// How far the browser's whole memory may stay above where it was once a worker that ran out of
// memory has ended.
const MEMORY_MARGIN_MEBIBYTES = 256;
// How far the application's own wasm memory may grow over twenty renders.
const APPLICATION_MEMORY_MARGIN_MEBIBYTES = 8;

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

function pageNow(probe) {
  return probe.page.evaluate(() => performance.now());
}

// What the gate's bundle publishes on the canvas, by the name of its data attribute.
function published(probe) {
  return probe.page.evaluate(() => ({ ...document.getElementById("midi-evil-canvas").dataset }));
}

async function phase(probe) {
  return (await published(probe)).transportPhase;
}

// Frames and reads until the transport's phase is `wanted`; every write meanwhile is kept.
async function untilPhase(probe, wanted, milliseconds = RENDER_DEADLINE_MILLISECONDS, said = []) {
  const until = Date.now() + milliseconds;
  let now = await phase(probe);
  while (now !== wanted && Date.now() < until) {
    await wait(20);
    said.push(...(await probe.read()).writes.map(plain));
    now = await phase(probe);
  }
  probe.check(now === wanted, `the transport's phase never read ${wanted} within ${milliseconds / 1000} s; it reads ${now}`);
  return now === wanted;
}

// Reads until a write holding `text` arrives, within `milliseconds`; every write is returned.
async function untilWritten(probe, text, milliseconds = RENDER_DEADLINE_MILLISECONDS, said = []) {
  const until = Date.now() + milliseconds;
  while (!said.some((write) => write.includes(text)) && Date.now() < until) {
    await wait(20);
    said.push(...(await probe.read()).writes.map(plain));
  }
  probe.check(said.some((write) => write.includes(text)), `nothing holding ${JSON.stringify(text)} was written within ${milliseconds / 1000} s: ${JSON.stringify(said)}`);
  return said;
}

// Polls the tap until it hears something from `since`; when it first did, on the page's clock.
async function untilHeard(probe, since, label, milliseconds = RENDER_DEADLINE_MILLISECONDS) {
  const until = Date.now() + milliseconds;
  let heardAt = Infinity;
  while (heardAt === Infinity && Date.now() < until) {
    await wait(50);
    heardAt = await firstSoundSince(probe, since);
  }
  probe.check(heardAt !== Infinity, `${label}: the tap heard nothing within ${milliseconds / 1000} s`);
  return heardAt;
}

// The page again, from the gate's bundle with `query` and any negative control's setting.
async function reopen(probe, query) {
  const settings = probe.settings;
  const parts = [query, settings.gateQuery].filter(Boolean);
  await probe.open(`${settings.gateUrl}?${parts.join("&")}`);
}

function mebibytes(bytes) {
  return (Number(bytes) / 1048576).toFixed(1);
}

// Space, then what the transport and the tap make of it: the first sound's time, the wall time
// from Play to it, and the longest frame between.
async function playUntilHeard(probe, label) {
  const playedAt = await pageNow(probe);
  const phases = [];
  await probe.page.keyboard.press("Space");
  const until = Date.now() + RENDER_DEADLINE_MILLISECONDS;
  let heardAt = Infinity;
  while (heardAt === Infinity && Date.now() < until) {
    const now = await phase(probe);
    if (phases.at(-1)?.phase !== now) phases.push({ phase: now, at: await pageNow(probe) });
    heardAt = await firstSoundSince(probe, playedAt);
    await wait(20);
  }
  probe.check(heardAt !== Infinity, `${label}: the tap heard nothing within ${RENDER_DEADLINE_MILLISECONDS / 1000} s`);
  const longest = await longestFrame(probe, playedAt, heardAt);
  probe.log(`    ${label}: heard ${((heardAt - playedAt) / 1000).toFixed(2)} s after Play; the longest frame between ${Math.round(longest)} ms; the phases read ${phases.map((seen) => `${seen.phase} at ${Math.round(seen.at - playedAt)} ms`).join(", ")}`);
  await logFramesOver(probe, playedAt, heardAt);
  return { playedAt, heardAt, longest, phases };
}

// The transport never read playing until the sound was heard, give or take the tap's own delay
// of one chunk and its delivery.
function expectNotPlayingBeforeHeard(probe, { playedAt, heardAt, phases }, label) {
  const playing = phases.find((seen) => seen.phase === "playing");
  const early = playing ? heardAt - playing.at : 0;
  probe.check(early <= 250, `${label}: the transport read playing ${Math.round(early)} ms before the sound was heard`);
  probe.check(phases.some((seen) => seen.phase === "rendering"), `${label}: the transport never read rendering: ${JSON.stringify(phases)}`);
  return playedAt;
}

async function stopAndSilence(probe, label) {
  await probe.page.keyboard.press("Space");
  const stoppedAt = await pageNow(probe);
  await untilPhase(probe, "stopped", 2000);
  await wait(700);
  await expectSilence(probe, stoppedAt + 250, label);
}

// Every process descended from this one, the browser among them, by its resident memory in
// kibibytes as /proc/PID/status reads it: the named source of the browser's memory, which the page
// itself cannot read without an isolation it does not have.
export function browserResidentKibibytes() {
  const parents = new Map();
  for (const entry of readdirSync("/proc")) {
    if (!/^\d+$/.test(entry)) continue;
    try {
      const status = readFileSync(`/proc/${entry}/status`, "utf8");
      const parent = Number(/^PPid:\s+(\d+)/m.exec(status)?.[1]);
      const resident = Number(/^VmRSS:\s+(\d+)/m.exec(status)?.[1] ?? 0);
      parents.set(Number(entry), { parent, resident });
    } catch {
      // A process that ended while the table was read.
    }
  }
  const ours = new Set([process.pid]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const [pid, { parent }] of parents) {
      if (!ours.has(pid) && ours.has(parent)) {
        ours.add(pid);
        grew = true;
      }
    }
  }
  ours.delete(process.pid);
  return [...ours].reduce((sum, pid) => sum + (parents.get(pid)?.resident ?? 0), 0);
}

// The gate's server, told to refuse a file or serve another release's, through its control path.
async function server(probe, path) {
  const response = await fetch(new URL(`/__gate/${path}`, probe.settings.gateUrl));
  if (!response.ok) throw new probe.ToolingFailure(`the gate's server would not ${path}: HTTP ${response.status}`);
}

// Play, and a failure said within `milliseconds` holding `text`; the transport then reads stopped,
// and a Play after is heard.
async function failsThenPlays(probe, label, text, milliseconds = RENDER_DEADLINE_MILLISECONDS, before = async () => {}) {
  const pressedAt = Date.now();
  await probe.page.keyboard.press("Space");
  const said = await untilWritten(probe, text, milliseconds);
  const seconds = (Date.now() - pressedAt) / 1000;
  probe.log(`    ${label}: written ${seconds.toFixed(2)} s after Play: ${JSON.stringify(said)}`);
  const failures = said.filter((write) => write.includes(COULD_NOT_RENDER));
  probe.check(failures.length === 1, `${label}: ${failures.length} failures were said, not one: ${JSON.stringify(said)}`);
  const stopped = await readTransport(probe, `I, after ${label}`);
  probe.check(stopped.playing === "stopped", `after ${label} the transport reads ${stopped.text}`);
  await before();
  const played = await playUntilHeard(probe, `Play after ${label}`);
  await stopAndSilence(probe, `Space, after ${label}`);
  return { seconds, played };
}

export const WORKER_ROWS = {
  "long-at-the-limit": {
    title: "a long single track at the maximum — sixteen and a half minutes, which the track-minute rule refused: from Play to the first sound no frame is over the bound, the transport never reads playing before the sound is heard; the wall time and the worker's memory are printed",
    fixture: "one-track-at-the-limit",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "one-track-at-the-limit", 1);
      const played = await playUntilHeard(probe, "the long track");
      probe.check(played.longest <= FRAME_BOUND_MILLISECONDS, `a frame from Play to the first sound took ${Math.round(played.longest)} ms`);
      expectNotPlayingBeforeHeard(probe, played, "the long track");
      const { workerMemory } = await published(probe);
      probe.log(`    MEASURED: the long track heard ${((played.heardAt - played.playedAt) / 1000).toFixed(2)} s after Play; the worker's memory ${mebibytes(workerMemory)} MiB against an estimate of 1020.8 MiB with its request`);
      const said = (await probe.read()).writes.map(plain);
      probe.check(!said.some((write) => write.includes("Too much to play")), `the long track was refused: ${JSON.stringify(said)}`);
      await stopAndSilence(probe, "Space, to stop the long track");
    },
  },

  "pad-and-ten-parts": {
    title: "a long pad with ten short parts, which a charge of the longest for every track would refuse, is admitted and heard; the worker's memory is printed",
    fixture: "pad-and-ten-parts",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "pad-and-ten-parts", 11);
      const played = await playUntilHeard(probe, "the pad and ten parts");
      probe.check(played.longest <= FRAME_BOUND_MILLISECONDS, `a frame from Play to the first sound took ${Math.round(played.longest)} ms`);
      const { workerMemory } = await published(probe);
      probe.log(`    MEASURED: the pad and ten parts: the worker's memory ${mebibytes(workerMemory)} MiB`);
      await stopAndSilence(probe, "Space, to stop the pad");
    },
  },

  "equal-to-in-place": {
    title: "equal to in place: the Bach invention rendered in a worker and in place on the page, and the two equal sample for sample",
    fixture: "bach",
    query: "route=equal-to-in-place",
    deadlineSeconds: 120,
    async run(probe) {
      const until = Date.now() + 60000;
      let equal;
      while (!equal && Date.now() < until) {
        await wait(100);
        equal = (await published(probe)).gateEqual;
      }
      probe.log(`    the page reports: ${equal}`);
      probe.check(equal?.startsWith("equal: "), `the worker's render and the render in place: ${equal}`);
    },
  },

  "cancel-during-the-render": {
    title: "cancel during the render: Space during the long render — the transport reads stopped and the cancel is said within the bound, the worker is gone, no sound follows, and a Play straight after is heard",
    fixture: "one-track-at-the-limit",
    deadlineSeconds: 300,
    async run(probe) {
      await expectFixture(probe, "one-track-at-the-limit", 1);
      const playedAt = await pageNow(probe);
      await probe.page.keyboard.press("Space");
      await untilPhase(probe, "rendering", 5000);
      await wait(800);
      probe.check((await phase(probe)) === "rendering", "the render had ended before it could be cancelled");
      const stoppedAt = await pageNow(probe);
      await probe.page.keyboard.press("Space");
      const said = [];
      await untilPhase(probe, "stopped", 1000, said);
      const stoppedIn = (await pageNow(probe)) - stoppedAt;
      await untilWritten(probe, RENDER_STOPPED, 1000, said);
      probe.log(`    stopped ${Math.round(stoppedIn)} ms after Space: ${JSON.stringify(said)}`);
      const longest = await longestFrame(probe, playedAt, (await pageNow(probe)));
      probe.check(longest <= FRAME_BOUND_MILLISECONDS, `a frame across the render and its cancel took ${Math.round(longest)} ms`);
      await logFramesOver(probe, playedAt);
      const { liveWorkers } = await published(probe);
      probe.check(liveWorkers === "0", `${liveWorkers} workers are left running`);
      await wait(2000);
      await expectSilence(probe, stoppedAt, "the cancelled render", 1.5);
      await playUntilHeard(probe, "Play straight after the cancel");
      await stopAndSilence(probe, "Space, to stop it");
    },
  },

  "cancel-during-the-hand-over": {
    title: "cancel during the hand-over: with the hand-over slowed, the row waits to see it and presses Stop — the state is gone, silence follows for as long as the row listens, and a Play straight after is heard; the same with Space; and Space twice during it is heard once, from its start",
    fixture: "bach",
    query: "hand-over-every=30",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "bach-invention-02", 2);
      for (const how of ["the STOP button", "Space"]) {
        const playedAt = await pageNow(probe);
        await probe.page.keyboard.press("Space");
        await untilPhase(probe, "handing-over");
        const stoppedAt = await pageNow(probe);
        const said = [];
        if (how === "Space") {
          await probe.page.keyboard.press("Space");
        } else {
          await probe.page.mouse.click(368, 103);
        }
        await untilPhase(probe, "stopped", 1000, said);
        await untilWritten(probe, RENDER_STOPPED, 1000, said);
        // A click leaves nothing of egui's focused; the region chord comes back to the arranger.
        if (how !== "Space") await probe.pressUntil("Alt+PageDown", "Song,");
        const { heldSounds, liveWorkers } = await published(probe);
        probe.check(heldSounds === "0" && liveWorkers === "0", `after ${how}: ${heldSounds} sounds held and ${liveWorkers} workers running`);
        const longest = await longestFrame(probe, playedAt);
        probe.check(longest <= FRAME_BOUND_MILLISECONDS, `${how}: a frame across the hand-over and its stop took ${Math.round(longest)} ms`);
        await wait(4000);
        await expectSilence(probe, stoppedAt, `the hand-over stopped by ${how}`, 3.5);
        await playUntilHeard(probe, `Play straight after ${how}`);
        await stopAndSilence(probe, `Space, after ${how}`);
      }
      // Space twice during the hand-over: the first stops it, the second plays again from the
      // song's start, and only that second sound is ever started.
      await probe.page.keyboard.press("Space");
      await untilPhase(probe, "handing-over");
      const twiceAt = await pageNow(probe);
      await probe.page.keyboard.press("Space");
      await probe.page.keyboard.press("Space");
      await untilPhase(probe, "playing");
      const playing = await readTransport(probe, "I, once playing again");
      probe.check(playing.bar === 1, `played again it reads ${playing.text}, not its start`);
      const said = (await probe.read()).writes.map(plain);
      probe.log(`    Space twice during the hand-over: ${JSON.stringify(said)}`);
      await logFramesOver(probe, twiceAt);
      await stopAndSilence(probe, "Space, to stop it");
    },
  },

  "hand-over-past-the-device-watch": {
    title: "a hand-over longer than the device watch's patience, with the context held suspended through it: the watch does not look until the sound has started, which is then heard",
    fixture: "bach",
    query: "hand-over-every=60",
    deadlineSeconds: 120,
    async run(probe) {
      await expectFixture(probe, "bach-invention-02", 2);
      await probe.page.evaluate(() => window.midiEvilAudio.holdSuspended());
      const playedAt = await pageNow(probe);
      await probe.page.keyboard.press("Space");
      await untilPhase(probe, "handing-over");
      await wait(4000);
      probe.check((await phase(probe)) === "handing-over", `four seconds into the hand-over the phase is ${await phase(probe)}`);
      // The worker that rendered the sound is ended a second after it is handed over: ended
      // sooner, its teardown held the frame that makes the audio's buffer or starts the sound.
      const during = await published(probe);
      probe.check(during.liveWorkers === "1", `during the hand-over ${during.liveWorkers} workers are kept, not the one whose sound it is`);
      await probe.page.evaluate(() => window.midiEvilAudio.release());
      // A key the page hears resumes the context, as any press does.
      await readTransport(probe, "I, to resume the context");
      await untilHeard(probe, playedAt, "the sound handed over past the watch's patience");
      await wait(1500);
      const settled = await published(probe);
      probe.check(settled.liveWorkers === "0", `once the sound has settled ${settled.liveWorkers} workers are left`);
      const said = (await probe.read()).writes.map(plain);
      probe.check(!said.some((write) => write.includes("not playing the sound")), `the watch gave the sound up: ${JSON.stringify(said)}`);
      await stopAndSilence(probe, "Space, to stop it");
    },
  },

  "stop-as-the-answer-arrives": {
    title: "Stop as the answer arrives, twenty times: half as the worker's answer reaches the page, half in the frame the application takes it; the page never throws, and every one ends stopped and silent, with no worker running and no sound held",
    fixture: "long",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "long", 1);
      // Space is dispatched to the canvas from inside the page, as near the moment as it can be:
      // as a worker's answer arrives, or as the transport first reads past rendering.
      await probe.page.evaluate(() => {
        const canvas = document.getElementById("midi-evil-canvas");
        const space = () => {
          canvas.dispatchEvent(new KeyboardEvent("keydown", { key: " ", code: "Space", bubbles: true, cancelable: true }));
          canvas.dispatchEvent(new KeyboardEvent("keyup", { key: " ", code: "Space", bubbles: true, cancelable: true }));
        };
        window.midiEvilGateStop = { on: null, stopped: 0 };
        const nativeAdd = Worker.prototype.addEventListener;
        Worker.prototype.addEventListener = function (name, listener, ...rest) {
          if (name === "message") {
            nativeAdd.call(this, name, (event) => {
              if (window.midiEvilGateStop.on === "answer" && event.data?.kind === "answer") {
                window.midiEvilGateStop.on = null;
                window.midiEvilGateStop.stopped += 1;
                space();
              }
            }, ...rest);
          }
          return nativeAdd.call(this, name, listener, ...rest);
        };
        new MutationObserver(() => {
          const phase = canvas.dataset.transportPhase;
          if (window.midiEvilGateStop.on === "phase" && phase !== "rendering" && phase !== "stopped") {
            window.midiEvilGateStop.on = null;
            window.midiEvilGateStop.stopped += 1;
            space();
          }
        }).observe(canvas, { attributes: true, attributeFilter: ["data-transport-phase"] });
      });
      for (let round = 1; round <= 20; round += 1) {
        const on = round % 2 ? "answer" : "phase";
        await probe.page.evaluate((when) => (window.midiEvilGateStop.on = when), on);
        const startedAt = await pageNow(probe);
        await probe.page.keyboard.press("Space");
        const until = Date.now() + 30000;
        while ((await probe.page.evaluate(() => window.midiEvilGateStop.stopped)) < round && Date.now() < until) await wait(10);
        await untilPhase(probe, "stopped", 2000);
        await wait(300);
        const { liveWorkers, heldSounds } = await published(probe);
        probe.check(liveWorkers === "0" && heldSounds === "0", `round ${round}, on the ${on}: ${liveWorkers} workers running and ${heldSounds} sounds held`);
        await expectSilence(probe, startedAt + 200, `round ${round}, stopped on the ${on}`, 0.1);
      }
      const stops = await probe.page.evaluate(() => window.midiEvilGateStop.stopped);
      probe.check(stops === 20, `${stops} of twenty stops were made at their moment`);
    },
  },

  "the-page-left-during-a-hand-over": {
    title: "the page left while a rendered sound is handed to the audio, and come back to: the worker that rendered it is ended at once, and the sound is still handed over and heard",
    fixture: "bach",
    query: "hand-over-every=60",
    deadlineSeconds: 120,
    async run(probe) {
      await expectFixture(probe, "bach-invention-02", 2);
      const playedAt = await pageNow(probe);
      await probe.page.keyboard.press("Space");
      await untilPhase(probe, "handing-over");
      const before = await published(probe);
      probe.check(before.liveWorkers === "1", `during the hand-over ${before.liveWorkers} workers are kept, not one`);
      await probe.page.evaluate(() => {
        window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }));
        window.dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
      });
      await wait(200);
      probe.check((await phase(probe)) === "handing-over", `the page left, the phase is ${await phase(probe)}, not still handing over`);
      const left = await published(probe);
      probe.check(left.liveWorkers === "0", `the page left, ${left.liveWorkers} workers are left running`);
      await untilHeard(probe, playedAt, "the sound whose page was left as it was handed over");
      await stopAndSilence(probe, "Space, to stop it");
    },
  },

  "the-page-left-and-come-back-to": {
    title: "the page left and come back to, as a back-and-forward cache keeps it: a render it ended while it ran, and one whose sound had arrived but not been taken, each say they stopped, leave no worker and no sound held, and Play is then heard",
    fixture: "long",
    deadlineSeconds: 120,
    async run(probe) {
      await expectFixture(probe, "long", 1);
      // Leaving, as the browser says it when it keeps the page: pagehide, then pageshow again.
      await probe.page.evaluate(() => {
        window.midiEvilGateLeave = () => {
          window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }));
          window.dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
        };
        window.midiEvilGateLeaveOnAnswer = false;
        const nativeAdd = Worker.prototype.addEventListener;
        Worker.prototype.addEventListener = function (name, listener, ...rest) {
          const added = nativeAdd.call(this, name, listener, ...rest);
          // After the page's own listener, so the answer has arrived and not yet been taken.
          if (name === "message") {
            nativeAdd.call(this, name, (event) => {
              if (window.midiEvilGateLeaveOnAnswer && event.data?.kind === "answer") {
                window.midiEvilGateLeaveOnAnswer = false;
                window.midiEvilGateLeave();
              }
            }, ...rest);
          }
          return added;
        };
      });
      const stopped = `${COULD_NOT_RENDER}the render stopped when the page was left; press Play again`;
      for (const when of ["while it renders", "as its sound arrives"]) {
        if (when === "as its sound arrives") await probe.page.evaluate(() => (window.midiEvilGateLeaveOnAnswer = true));
        await probe.page.keyboard.press("Space");
        if (when === "while it renders") {
          await untilPhase(probe, "rendering", 5000);
          await probe.page.evaluate(() => window.midiEvilGateLeave());
        }
        const said = await untilWritten(probe, stopped, 30000);
        probe.log(`    left ${when}: ${JSON.stringify(said)}`);
        await untilPhase(probe, "stopped", 2000);
        const { liveWorkers, heldSounds } = await published(probe);
        probe.check(liveWorkers === "0" && heldSounds === "0", `left ${when}: ${liveWorkers} workers running and ${heldSounds} sounds held`);
        await playUntilHeard(probe, `Play after the page was left ${when}`);
        await stopAndSilence(probe, `Space, after the page was left ${when}`);
      }
    },
  },

  "a-take-over-a-long-render": {
    title: "a take over a long render: Record on eight minutes of song; a note sent while it renders is not in the take, and a note sent two seconds into the heard song is written at bar 2 beat 1",
    fixture: "take-over-a-long-render",
    group: "midi",
    deadlineSeconds: 240,
    async run(probe) {
      await start(probe, { project: "take-over-a-long-render", tracks: 2, inputs: [KEYS] });
      const quantize = await probe.pressUntil("Shift+Tab", "Quantize recording to 1/16");
      if (!plain(quantize.current).includes("not checked")) await probe.press("Space", "Space, quantize off");
      // The take repeats its section: the whole song, so its render is the whole song's.
      await setTransportBox(probe, "Loop end bar", "241");
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      const pressedAt = await pageNow(probe);
      await probe.pressUntil("Tab", "Record, toggle button");
      await probe.press("Enter", "Enter on Record");
      await wait(300);
      const early = await phase(probe);
      probe.check(early === "rendering", `the transport reads ${early} while the song renders`);
      await sendNote(probe, KEYS, 60);
      await wait(150);
      await sendNote(probe, KEYS, 60, false);
      const heardAt = await untilHeard(probe, pressedAt, "the song the take plays over");
      probe.log(`    the song was heard ${((heardAt - pressedAt) / 1000).toFixed(2)} s after Record`);
      // Two seconds into the heard song is bar 2 beat 1 at 120 beats a minute.
      while ((await pageNow(probe)) < heardAt + 2000) await wait(2);
      await sendNote(probe, KEYS, 72);
      await wait(200);
      await sendNote(probe, KEYS, 72, false);
      await wait(200);
      const said = await stopTake(probe);
      probe.check(said.some((write) => write.includes(sentence.recorded(1, 0))), `Stop take said ${JSON.stringify(said)}, not that the take is the one note sent once the song was heard`);
      const notes = await notesInTheRoll(probe);
      const taken = notes.find((note) => note.pitch === "C 5");
      probe.check(!notes.some((note) => note.pitch === "C 4"), `the note sent before the sound is in the take: ${JSON.stringify(notes)}`);
      if (probe.check(Boolean(taken), `the take does not hold the note sent: ${JSON.stringify(notes)}`)) {
        const off = secondsOf(taken) - 2;
        probe.log(`    the note sent two seconds into the song is written ${(off * 1000).toFixed(0)} ms from bar 2 beat 1`);
        probe.check(Math.abs(off) <= 0.15, `the note is written ${(off * 1000).toFixed(0)} ms from bar 2 beat 1`);
      }
    },
  },

  "a-take-over-a-render-that-fails": {
    title: "a take over a render that fails — the gate's panic request: the failure and that the take goes on are said, and a note sent after is in the take",
    fixture: "clean",
    group: "midi",
    query: "first-request=panic",
    async run(probe) {
      await start(probe, { inputs: [KEYS] });
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      const pressed = await record(probe);
      const said = await untilWritten(probe, `${WITHOUT_PREVIEW}the render stopped unexpectedly: ${PANIC}`, 30000, [...pressed.begun]);
      probe.log(`    said: ${JSON.stringify(said)}`);
      await sendNote(probe, KEYS, 72);
      await wait(250);
      await sendNote(probe, KEYS, 72, false);
      await wait(100);
      const ended = await stopTake(probe);
      probe.check(ended.some((write) => write.includes(sentence.recorded(1, 0))), `Stop take said ${JSON.stringify(ended)}`);
    },
  },

  "forced-abort": {
    title: "a forced abort — the gate's panic request: the sentence with the panic's message is said once, the transport reads stopped, and Play is then heard",
    fixture: "long",
    query: "first-request=panic",
    async run(probe) {
      await expectFixture(probe, "long", 1);
      await failsThenPlays(probe, "the panic", `${COULD_NOT_RENDER}the render stopped unexpectedly: ${PANIC}`, 30000);
    },
  },

  "missing-source": {
    title: "a missing source: a sounding track naming a patch file nobody gave says today's sentence, at once; a muted track naming one plays and is heard",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const pressedAt = Date.now();
      await probe.page.keyboard.press("Space");
      const said = await untilWritten(probe, `${COULD_NOT_RENDER}could not resolve instrument source patches/missing.json: patches/missing.json is not among the files given`, 30000);
      probe.log(`    written ${((Date.now() - pressedAt) / 1000).toFixed(2)} s after Play: ${JSON.stringify(said)}`);
      const stopped = await readTransport(probe, "I, after the missing source");
      probe.check(stopped.playing === "stopped", `after the missing source the transport reads ${stopped.text}`);
      await reopen(probe, "fixture=missing-patch-muted");
      await expectFixture(probe, "missing-patch-muted", 2);
      await playUntilHeard(probe, "the muted track's missing file");
      await stopAndSilence(probe, "Space, to stop it");
    },
  },

  "large-file-and-large-project": {
    title: "a large file and a large project: a kit of about 32 MiB a sounding track names, given by the gate, and 150,000 notes in one minute, each heard; the frame that sends each and the worker's memory are printed against the estimate, not held to the bound",
    fixture: "large-kit",
    query: "give=large-kit",
    deadlineSeconds: 300,
    async run(probe) {
      await expectFixture(probe, "large-kit", 1);
      const kit = await playUntilHeard(probe, "the large kit");
      const { workerMemory, gateGivenBytes } = await published(probe);
      probe.log(`    MEASURED: the kit's file ${mebibytes(gateGivenBytes)} MiB; the frame that sent it ${Math.round(kit.longest)} ms; the worker's memory ${mebibytes(workerMemory)} MiB against three times the request, ${(3 * Number(mebibytes(gateGivenBytes))).toFixed(1)} MiB, and its sixteen seconds of sound`);
      await stopAndSilence(probe, "Space, to stop the kit");
      await reopen(probe, "generate=notes-150000");
      await expectFixture(probe, "notes-150000", 1);
      const notes = await playUntilHeard(probe, "150,000 notes");
      const memory = (await published(probe)).workerMemory;
      probe.log(`    MEASURED: 150,000 notes: the frame that sent them ${Math.round(notes.longest)} ms; the worker's memory ${mebibytes(memory)} MiB`);
      await stopAndSilence(probe, "Space, to stop the notes");
    },
  },

  "a-worker-that-does-not-load": {
    title: "a worker that does not load: the gate's server refuses worker.js, then its glue, then its module — each the sentence, within a second, not at the deadline; Play then heard once it is served again",
    fixture: "long",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "long", 1);
      for (const name of ["worker.js", "evil_render_worker.js", "evil_render_worker_bg.wasm"]) {
        await server(probe, `refuse?name=${name}`);
        const { seconds } = await failsThenPlays(probe, `${name} refused`, `${COULD_NOT_RENDER}the render worker did not load`, 5000, () => server(probe, "refuse"));
        probe.check(seconds <= 1, `${name} refused: the sentence took ${seconds.toFixed(2)} s, not a second`);
      }
      // Firefox logs its own error for the refused script, a 404 page served as HTML; that line is
      // the browser's word on what the row did, not the application's.
      const browsers = (error) => /Loading Worker from .*worker\.js.* was blocked because of a disallowed MIME type/.test(error);
      probe.errors = probe.errors.filter((error) => !browsers(error));
    },
  },

  "a-worker-from-another-release": {
    title: "a worker from another release: the gate's server serves a script whose stamp differs from its module's, then a script and a module both of another release than the page's — the reload sentence each time, and Play heard once both are served again",
    fixture: "long",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "long", 1);
      for (const which of ["script", "both"]) {
        await server(probe, `release?which=${which}`);
        await failsThenPlays(probe, `another release's ${which}`, `${COULD_NOT_RENDER}the render worker belongs to another release of this page; reload the page`, 10000, () => server(probe, "release"));
      }
    },
  },

  "a-worker-that-never-starts": {
    title: "a worker that never starts — the gate's request that never says it has started, with the deadline shortened to two seconds: the sentence at the deadline",
    fixture: "long",
    query: "first-request=never-start&deadline-ms=2000",
    async run(probe) {
      await expectFixture(probe, "long", 1);
      const { seconds } = await failsThenPlays(probe, "a request never started", `${COULD_NOT_RENDER}the render worker did not start in time`, 10000);
      probe.check(seconds >= 1.8 && seconds <= 4, `the sentence came ${seconds.toFixed(2)} s after Play, not at the two-second deadline`);
    },
  },

  "out-of-memory": {
    title: "out of memory — the gate's request that allocates until refused: the ran-out-of-memory sentence, and the browser's memory, by /proc, back within 256 MiB of where it was once the worker has ended",
    fixture: "long",
    query: "first-request=exhaust-memory",
    deadlineSeconds: 180,
    async run(probe) {
      await expectFixture(probe, "long", 1);
      await wait(1000);
      const before = browserResidentKibibytes();
      const { seconds } = await failsThenPlays(probe, "memory exhausted", `${COULD_NOT_RENDER}the render ran out of memory or stopped unexpectedly`, 90000, async () => {
        await wait(2000);
        const after = browserResidentKibibytes();
        const grown = (after - before) / 1024;
        probe.log(`    MEASURED: the browser's resident memory, by /proc: ${(before / 1024).toFixed(0)} MiB before, ${(after / 1024).toFixed(0)} MiB once the worker had ended`);
        probe.check(grown <= MEMORY_MARGIN_MEBIBYTES, `the browser's memory stayed ${grown.toFixed(0)} MiB above where it was`);
        const { liveWorkers } = await published(probe);
        probe.check(liveWorkers === "0", `${liveWorkers} workers are left running`);
      });
      probe.log(`    the worker ran out of memory ${seconds.toFixed(1)} s after Play`);
    },
  },

  "the-draft": {
    title: "the draft: pulse.wav's bytes sent through the seam, and the page reports the draft equal to the expected JSON with no frame over the bound; a ten-minute recording drafted, its frames printed",
    fixture: "long",
    query: "route=draft-pulse",
    deadlineSeconds: 180,
    async run(probe) {
      for (const [route, expectation] of [
        ["draft-pulse", "equal in "],
        ["draft-ten-minutes", "drafted "],
      ]) {
        if (route !== "draft-pulse") await reopen(probe, `fixture=long&route=${route}`);
        const until = Date.now() + 120000;
        let found = {};
        while (!found.gateDraft && Date.now() < until) {
          await wait(50);
          found = await published(probe);
        }
        const began = Number(found.gateRouteBegan);
        const longest = await longestFrame(probe, began, began + Number(/in (\d+) ms/.exec(found.gateDraft ?? "")?.[1] ?? 0));
        probe.log(`    ${route}: the page reports ${found.gateDraft}; the longest frame meanwhile ${Math.round(longest)} ms`);
        await logFramesOver(probe, began);
        probe.check(found.gateDraft?.startsWith(expectation), `${route}: the page reports ${found.gateDraft}`);
        if (route === "draft-pulse") {
          probe.check(longest <= FRAME_BOUND_MILLISECONDS, `a frame while pulse.wav was drafted took ${Math.round(longest)} ms`);
        }
      }
    },
  },

  "twenty-renders": {
    heavy: true,
    title: "twenty renders, twenty workers, none left: after twenty Plays heard and Stopped no worker is running, no sound is held, and the application's own wasm memory is within 8 MiB of where it began",
    fixture: "bach",
    deadlineSeconds: 240,
    async run(probe) {
      await expectFixture(probe, "bach-invention-02", 2);
      const first = Number((await published(probe)).wasmMemory);
      for (let round = 1; round <= 20; round += 1) {
        await probe.page.keyboard.press("Space");
        await untilPhase(probe, "playing", 30000);
        await probe.page.keyboard.press("Space");
        await untilPhase(probe, "stopped", 2000);
      }
      // Past the second a handed-over sound's worker is kept for.
      await wait(1500);
      const { liveWorkers, heldSounds, wasmMemory } = await published(probe);
      const grown = (Number(wasmMemory) - first) / 1048576;
      probe.log(`    MEASURED: the application's wasm memory ${mebibytes(first)} MiB before the first render, ${mebibytes(wasmMemory)} MiB after the twentieth`);
      probe.check(liveWorkers === "0", `${liveWorkers} workers are left running`);
      probe.check(heldSounds === "0", `${heldSounds} sounds are left held`);
      probe.check(grown <= APPLICATION_MEMORY_MARGIN_MEBIBYTES, `the application's wasm memory grew ${grown.toFixed(1)} MiB over twenty renders`);
    },
  },
};
