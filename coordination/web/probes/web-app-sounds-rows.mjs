// The sounds group's rows: Load files… and the sound library in the browser, where a picked patch
// or kit is held by the page for the visit, inspected in a render worker of its own, and given to
// every render that names it by its last component, never copied into the application. Each runs
// in a fresh page of the gate's bundle, judged by what the page writes, what the tap hears and
// what the gate's bundle publishes on the canvas — the files held, the files loaded, the workers
// running and the bytes the worker's last read said. Every file is given through Playwright's own
// chooser, several at once, and made by the row's own script under target/web-sounds/.
// web-app-probe.mjs runs them.

import { linkSync, mkdirSync, readFileSync, rmSync, statfsSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  ANSWER_MILLISECONDS, answerYes, edit, inTheEditor, nameTheNextPrivateFile, newProject, openFile, projectMenu, published, saidIn,
  sentence as files, untilWritten, wait, writesFor, writesOf,
} from "./web-app-files-rows.mjs";
import {
  gateWordFor, madeSentence, makeByDownload, makeFromTheMenu, makeToAPrivateFile, openWith, privateBytes, privateSize, sampleResident,
  toTheTransport, untilMatched, untilPhase,
} from "./web-app-made-files-rows.mjs";
import { expectFixture } from "./web-app-matrix-rows.mjs";
import { record, stopTake } from "./web-app-midi-rows.mjs";
import {
  expectSilence, firstSoundSince, FRAME_BOUND_MILLISECONDS, longestFrame, readTransport, setTransportBox,
} from "./web-app-playing-rows.mjs";
import { enterTheEditor, plain } from "./web-app-rows.mjs";
import { soundMebibytes } from "./web-app-estimate.mjs";
import { browserResidentKibibytes } from "./web-app-worker-rows.mjs";
import {
  expectRefusedBeforeAPlace, readZip, untilWaitedFor, wavProblem, zipByDownload, zipCommand, zipSentence,
} from "./web-app-zip-rows.mjs";

const probes = dirname(fileURLToPath(import.meta.url));
const repository = join(probes, "..", "..", "..");
const SOUNDS = join(repository, "target", "web-sounds");
const LEAD = readFileSync(join(repository, "wasm-tests", "fixtures", "lead.json"));
const DRUMS = readFileSync(join(repository, "wasm-tests", "fixtures", "drums.evilkit"));
const MISSING_PATCH = JSON.parse(readFileSync(join(probes, "fixtures", "missing-patch.evil"), "utf8"));
// missing-patch-muted's native export, its patch given as the lead.
const MUTED_PATCH_EXPORT = join(repository, "wasm-tests", "fixtures", "expected", "missing-patch-muted-export.mid");
// The limits, as crates/midi-evil/src/files_elsewhere.rs holds them.
const LOADED_LIMIT_BYTES = 64 * 1048576;
const LOADED_PICK_LIMIT = 64;
const HEARD_MILLISECONDS = 60000;
// The most long-release tracks the estimate admits render for about three minutes in the
// gate's Firefox before a sound, and so may any song the estimate admits near its bound or the laid-out
// work's ceiling: those rows are about the bound, which holds, not the render's speed. The Firefox a
// visitor has takes about twenty seconds, as Chromium does; README.md, "Playwright's Firefox", says why.
const LONG_RELEASE_HEARD_MILLISECONDS = 360000;
// The tracks of a long delay it admits are over three hundred, each rendered and rung by itself.
const LONG_DELAY_HEARD_MILLISECONDS = 450000;

// The sentences crates/midi-evil/src/speech/sounds.rs says, and a render's failure before them.
const COULD_NOT_RENDER = "Could not render audio: ";
const said = {
  missing: (reference) => `${COULD_NOT_RENDER}could not resolve instrument source ${reference}: ${reference} is not among the files given; Load files… gives it.`,
  loaded: (count) => `Loaded ${count} user instrument(s); Previous / Next cycles your library`,
  intoTheLibrary: (count) => `Loaded ${count} user instrument(s) into your library; the track's sound is unchanged`,
  nothingLoaded: "Nothing loaded",
  loading: "Loading sound files…",
  stillLoading: "Loading sound files; cancel it or wait for it to finish.",
  cancelled: "Loading cancelled.",
  couldNotLoad: (name) => `could not load ${name}: `,
  notNamedAs: (name, extension) => `${name} is not a .${extension} file`,
  tooLarge: (name) => `${name} is larger than the browser loads (${LOADED_LIMIT_BYTES / 1048576} MiB)`,
  tooMany: `More than ${LOADED_PICK_LIMIT} files; load them in smaller groups.`,
  pickedTwice: (name) => `${name} was picked more than once`,
  replaces: (name) => `${name} replaces the one loaded before`,
  changed: (name) => `${COULD_NOT_RENDER}${name} could not be read, or has changed; load it again with Load files….`,
  forgot: (name) => `Forgot ${name}; load it again to use it.`,
  loadedEarlier: (count) => `; ${count} of its sounds are files loaded earlier this visit.`,
  tooMuchToPlay: "Too much to play in the browser build yet.",
};

// A file under target/web-sounds/, written fresh.
function made(name, bytes) {
  mkdirSync(SOUNDS, { recursive: true });
  const path = join(SOUNDS, name);
  writeFileSync(path, bytes);
  return path;
}

// `bytes` written over the file at `path` with its times put back, so a browser that refuses a
// picked file whose time changed reads it, and only its bytes tell it from the one inspected.
function rewriteKeepingItsTime(path, bytes) {
  const { atimeMs, mtimeMs } = statSync(path);
  writeFileSync(path, bytes);
  utimesSync(path, atimeMs / 1000, mtimeMs / 1000);
}

// One byte of the name inside `bytes` changed, at the same length.
function sameLengthOtherwise(bytes, name) {
  const changed = Buffer.from(bytes);
  const at = changed.indexOf(name) + 1;
  changed[at] = changed[at] === 0x65 ? 0x45 : 0x65;
  return changed;
}

// The lead patch under another name inside it, so a row can tell which of two files sounds.
function patchNamed(name) {
  return Buffer.from(JSON.stringify({ ...JSON.parse(LEAD.toString("utf8")), name }));
}

// The lead patch named `name` inside, padded with spaces after its last field to `bytes`: a
// file as large as a sampled patch whose parse is a small one's.
function paddedPatch(name, bytes) {
  const text = patchNamed(name).toString("utf8");
  const closing = text.lastIndexOf("}");
  return Buffer.concat([Buffer.from(text.slice(0, closing)), Buffer.alloc(Math.max(bytes - text.length, 0), 0x20), Buffer.from(text.slice(closing))]);
}

// The song's description of the selected track, as Up or Down announces it.
async function trackSaid(probe, key, label) {
  await toTheSong(probe);
  const pressed = await probe.press(key, label);
  return plain(pressed.current);
}

// One file at the limit, a patch named `name`, linked under `count` names in its own directory
// under target/: a pick whose inspections outlast every command a row presses during them, at
// one file's cost on the disk. The row removes `directory` when it ends.
function slowPick(directoryName, name, count) {
  const directory = join(SOUNDS, directoryName);
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  const slowest = join(directory, "slow.json");
  writeFileSync(slowest, paddedPatch(name, LOADED_LIMIT_BYTES - 1024));
  const paths = Array.from({ length: count }, (_, index) => {
    const path = join(directory, `${directoryName}-${index}.json`);
    linkSync(slowest, path);
    return path;
  });
  return { directory, paths };
}

// Each announcement of Next or Previous sound for one turn, counted by the place and total each
// announces ("N of M"): pressed M times, or until a place comes round again, or `most` presses;
// the names in the order reached. A turn must reach every one of the M places exactly once, so an
// entry listed twice is seen even where it wraps across the sound the turn began on.
async function aTurn(probe, button, most) {
  await probe.pressUntil("Shift+Tab", `${button}, button`, 40);
  const names = [];
  const places = [];
  let total = null;
  for (let press = 0; press < (total ?? most) && press < most; press += 1) {
    const pressed = await probe.press("Enter", `Enter on ${button}`);
    const announced = writesOf(pressed).map((write) => /^(.+), (\d+) of (\d+) synth sounds/.exec(write)).find(Boolean);
    if (!announced) {
      probe.check(false, `${button} announced no sound: ${JSON.stringify(pressed.writes)}`);
      return names;
    }
    const [, name, place, of] = announced;
    if (total === null) total = Number(of);
    if (!probe.check(Number(of) === total, `${button} announced ${of} sounds after ${total}`)) return names;
    if (places.includes(Number(place))) break;
    places.push(Number(place));
    names.push(name);
  }
  const everyPlace = places.length === total && places.every((place) => place >= 1 && place <= total);
  probe.check(everyPlace, `${button} reached ${places.length} of the ${total} places a turn: ${JSON.stringify(places)} ${JSON.stringify(names)}`);
  return names;
}

// A project of one track for each of `references`, each instrument a synth patch of that
// reference, playing missing-patch's three notes.
function projectNaming(name, references) {
  const notes = MISSING_PATCH.tracks[0].notes;
  return Buffer.from(JSON.stringify({
    ...MISSING_PATCH,
    name,
    instruments: references.map((reference, index) => ({ name: `Lead ${index + 1}`, source: { type: "synth", patch: reference } })),
    tracks: references.map((_, index) => ({ name: `Lead ${index + 1}`, instrument: index, notes })),
  }));
}

function transportPhase(probe) {
  return published(probe).then((state) => state.transportPhase);
}

function pageNow(probe) {
  return probe.page.evaluate(() => performance.now());
}

// Project › Open… of the project at `path`, through the chooser, the unsaved work a load's
// assignment made discarded when the page asks once the file is chosen; every write until one
// holding `text`.
async function openSaying(probe, path, text, label) {
  const unsaved = (await probe.read()).unsaved;
  await projectMenu(probe, "Open…");
  const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
  const pressed = await probe.press("Enter", "Enter on Open…");
  await (await chooser).setFiles(path);
  let writes = writesOf(pressed);
  if (unsaved) {
    writes = await untilWritten(probe, "Discard unsaved changes?", `${label}, over the load's assignment`, writes);
    writes = [...writes, ...writesOf(await answerYes(probe, `${label}'s discard question`))];
  }
  return untilWritten(probe, text, label, writes);
}

// Shift+Tab from the editor to the sound bar's Load files…, which Enter presses.
async function toLoadFiles(probe) {
  if (!inTheEditor(probe)) await enterTheEditor(probe);
  if (plain(probe.last.current).startsWith("Load files…, button")) return probe.last;
  return probe.pressUntil("Shift+Tab", "Load files…, button", 40);
}

// Load files… pressed and its chooser given `paths` at once: what was written by then. The
// chooser must take several files, of the kind's extension.
async function loadFiles(probe, paths, extension = "json") {
  await toLoadFiles(probe);
  const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
  const pressed = await probe.press("Enter", "Enter on Load files…");
  const given = await chooser;
  probe.check(given.isMultiple(), "Load files…'s chooser does not take several files");
  const accept = await (await given.element()).evaluate((input) => input.accept);
  probe.check(accept === `.${extension}`, `Load files…'s chooser accepts ${JSON.stringify(accept)}, not .${extension}`);
  await given.setFiles(paths);
  return writesOf(pressed);
}

// A load of `paths` and the sentence it ends in, which holds `text`; every write.
async function loadAndSay(probe, paths, text, label, extension = "json", milliseconds = HEARD_MILLISECONDS) {
  const writes = await loadFiles(probe, paths, extension);
  return untilWritten(probe, text, label, writes, milliseconds);
}

// The arranger, where Space is the transport's: on a button it would press the button.
async function toTheSong(probe) {
  if (!inTheEditor(probe)) await enterTheEditor(probe);
  if (!plain(probe.last.current).startsWith("Song,")) await probe.pressUntil("Alt+PageDown", "Song,", 6);
}

// Space, and the tap's first sound after it within the deadline.
async function playUntilHeard(probe, label, milliseconds = HEARD_MILLISECONDS) {
  await toTheSong(probe);
  const playedAt = await pageNow(probe);
  await probe.page.keyboard.press("Space");
  const until = Date.now() + milliseconds;
  let heardAt = Infinity;
  while (heardAt === Infinity && Date.now() < until) {
    await wait(50);
    heardAt = await firstSoundSince(probe, playedAt);
  }
  probe.check(heardAt !== Infinity, `${label}: the tap heard nothing within ${milliseconds / 1000} s`);
  probe.log(`    ${label}: heard ${((heardAt - playedAt) / 1000).toFixed(2)} s after Play`);
  return heardAt;
}

async function stopAndSilence(probe, label) {
  await probe.page.keyboard.press("Space");
  const stoppedAt = await pageNow(probe);
  await wait(900);
  await expectSilence(probe, stoppedAt + 250, label);
}

// Space, and the failure it ends in, which holds `text`; the transport then reads stopped.
async function playFails(probe, text, label) {
  await toTheSong(probe);
  await probe.page.keyboard.press("Space");
  const writes = await untilWritten(probe, text, label, [], HEARD_MILLISECONDS);
  const failures = writes.filter((write) => write.includes(COULD_NOT_RENDER));
  probe.check(failures.length === 1, `${label}: ${failures.length} failures were said, not one: ${JSON.stringify(writes)}`);
  const stopped = await readTransport(probe, `I, after ${label}`);
  probe.check(stopped.playing === "stopped", `after ${label} the transport reads ${stopped.text}`);
  return writes;
}

// How many files the page holds and the application has loaded, by what the gate publishes.
async function counts(probe) {
  const state = await published(probe);
  return { held: Number(state.heldFiles), loaded: Number(state.loadedFiles), workers: Number(state.liveWorkers) };
}

async function expectCounts(probe, held, loaded, label) {
  const now = await counts(probe);
  probe.check(now.held === held && now.loaded === loaded, `${label}: the page holds ${now.held} files and ${now.loaded} are loaded, not ${held} and ${loaded}`);
}

// Until no worker runs, within ten seconds.
async function untilNoWorker(probe, label) {
  const until = Date.now() + 10000;
  while ((await counts(probe)).workers !== 0 && Date.now() < until) await wait(50);
  probe.check((await counts(probe)).workers === 0, `${label}: a worker is still running`);
}

// Whether the machine's disk under target/ has `bytes` free and more, said when it has not.
function roomFor(probe, bytes) {
  mkdirSync(SOUNDS, { recursive: true });
  const stats = statfsSync(SOUNDS);
  const free = stats.bavail * stats.bsize;
  probe.check(free > 2 * bytes, `target/ has ${(free / 1073741824).toFixed(1)} GiB free, under twice the ${(bytes / 1073741824).toFixed(1)} GiB the row writes`);
  return free > 2 * bytes;
}

// A kit whose file is `bytes` long: drums.evilkit's text, its name inside padded with spaces
// after its last field so it parses exactly as drums.evilkit does.
function kitOfSize(bytes) {
  const text = DRUMS.toString("utf8").trimEnd();
  const closing = text.lastIndexOf("}");
  const padding = Math.max(bytes - text.length, 0);
  return Buffer.concat([Buffer.from(text.slice(0, closing)), Buffer.alloc(padding, 0x20), Buffer.from(text.slice(closing))]);
}

const MEBIBYTE = 1048576;
// A command's frame, as the zip group holds its own commands to.
const COMMAND_FRAME_MILLISECONDS = 500;
// The browser's growth over a load or a Play, as the limits' measurement held it.
const GROWTH_BOUND_MEBIBYTES = 1024;
// The worker's bound and the times over a request's bytes are charged, as
// crates/midi-evil/src/platform.rs holds them.
const WORKER_BOUND_MEBIBYTES = 1024;
const REQUEST_TIMES_OVER = 4.5;
// Each laid-out event, as crates/midi-evil/src/platform.rs charges it.
const EXPANDED_EVENT_MEBIBYTES = 387 / 5_000_000;
// drums.evilkit's tail as `DrumKit::tail_seconds` finds it, which the inspection carries to the
// page: its longest pad and two frames' rounding. Should the fixture change, the row at the limit
// fails at "a bar more", the estimate here no longer the page's.
const DRUMS_TAIL_SECONDS = 0.15025;

// From now: the browser's resident memory sampled, the page's frames and the time. `judged`
// prints them and holds the growth to its bound, and the longest frame to the frame bound
// unless `frames` is false, for a stretch whose cost is the headless renderer's drawing.
async function measuring(probe) {
  const startMebibytes = Math.round(browserResidentKibibytes() / 1024);
  const most = sampleResident();
  const since = await pageNow(probe);
  const began = Date.now();
  return {
    since,
    async judged(label, { frames = true } = {}) {
      const seconds = (Date.now() - began) / 1000;
      const peakMebibytes = most();
      const longest = await longestFrame(probe, since);
      const over = await probe.page.evaluate(([from, bound]) => window.midiEvilAudio.framesOver(bound, from), [since, FRAME_BOUND_MILLISECONDS]);
      probe.log(`    ${label}: ${seconds.toFixed(1)} s; the browser ${startMebibytes} MiB at the start, ${peakMebibytes} MiB at its peak; the longest frame ${Math.round(longest)} ms${frames ? "" : " (printed, not judged)"}, ${over.length} over ${FRAME_BOUND_MILLISECONDS} ms${over.length ? `: ${JSON.stringify(over.slice(0, 10))}` : ""}`);
      probe.check(peakMebibytes - startMebibytes <= GROWTH_BOUND_MEBIBYTES, `${label}: the browser grew by ${peakMebibytes - startMebibytes} MiB, over ${GROWTH_BOUND_MEBIBYTES}`);
      if (frames) probe.check(longest <= FRAME_BOUND_MILLISECONDS, `${label}: a frame took ${Math.round(longest)} ms, over ${FRAME_BOUND_MILLISECONDS}`);
      return { seconds, growth: peakMebibytes - startMebibytes, longest };
    },
  };
}

// The worker's memory as its last answer said it, and the page's own, in mebibytes.
async function memories(probe) {
  const state = await published(probe);
  return { worker: Number(state.workerMemory ?? 0) / MEBIBYTE, page: Number(state.wasmMemory ?? 0) / MEBIBYTE };
}

// From now, every worker's memory as each answer says it, gathered on the page as the figure
// changes: what `workerMemoriesHeard` gives, in mebibytes.
function hearWorkerMemories(probe) {
  return probe.page.evaluate(() => {
    const canvas = document.getElementById("midi-evil-canvas");
    window.midiEvilSoundsMemories = [];
    let last = canvas.dataset.workerMemory;
    new MutationObserver(() => {
      const now = canvas.dataset.workerMemory;
      if (now !== last) window.midiEvilSoundsMemories.push(Number(now));
      last = now;
    }).observe(canvas, { attributes: true, attributeFilter: ["data-worker-memory"] });
  });
}

function workerMemoriesHeard(probe) {
  return probe.page.evaluate(() => window.midiEvilSoundsMemories.map((bytes) => bytes / 1048576));
}

// The sound library opened from the sound bar, and closed by its button.
async function openTheLibrary(probe) {
  await probe.pressUntil("Shift+Tab", "Sound: ", 40);
  await probe.press("Enter", "Enter on the sound, opening the library");
}

async function closeTheLibrary(probe) {
  await probe.pressUntil("Tab", "Close window, button", 60);
  await probe.press("Enter", "Enter on Close window");
}

// The library's Forget of the selected entry, said.
async function forgetInTheLibrary(probe, name) {
  await openTheLibrary(probe);
  await probe.pressUntil("Tab", "Forget library entry, button", 60);
  const pressed = await probe.press("Enter", "Enter on Forget library entry");
  await untilWritten(probe, said.forgot(name), `forgetting ${name}`, writesOf(pressed));
  await closeTheLibrary(probe);
}

// What the sound bar says of the selected track's sound.
async function soundShown(probe) {
  const shown = await probe.pressUntil("Shift+Tab", "Sound: ", 40);
  return plain(shown.current);
}

// A drum track of `beats` hits on the kit `kit`, a beat apart at 120 beats a minute, each half
// a beat long: large-kit's own track, as long as asked.
function kitSong(name, kit, beats) {
  const fixture = JSON.parse(readFileSync(join(probes, "fixtures", "large-kit.evil"), "utf8"));
  const hit = fixture.tracks[0].notes[0];
  return Buffer.from(JSON.stringify({
    ...fixture,
    name,
    instruments: [{ ...fixture.instruments[0], source: { ...fixture.instruments[0].source, kit } }],
    tracks: [{ ...fixture.tracks[0], notes: Array.from({ length: beats }, (_, beat) => ({ ...hit, start_tick: beat * 480, duration_ticks: 240 })) }],
  }));
}

// A project of two drum tracks, each on a kit of its own, `first.evilkit` and `second.evilkit`,
// each playing large-kit's first four hits.
function twoKits() {
  const fixture = JSON.parse(readFileSync(join(probes, "fixtures", "large-kit.evil"), "utf8"));
  const [instrument] = fixture.instruments;
  const [track] = fixture.tracks;
  const kits = ["first.evilkit", "second.evilkit"];
  return Buffer.from(JSON.stringify({
    ...fixture,
    name: "two-kits",
    instruments: kits.map((kit, index) => ({ ...instrument, name: `Kit ${index + 1}`, source: { ...instrument.source, kit } })),
    tracks: kits.map((_, index) => ({ ...track, name: `Kit ${index + 1}`, instrument: index, notes: track.notes.slice(0, 4) })),
  }));
}

// A project of a track on the built-in lead, playing missing-patch's three notes in the first
// bar, and a track on `later.json` whose one note is in the ninth bar, after a section of the
// first two.
function aTrackAfterTheSection() {
  const project = JSON.parse(projectNaming("later", ["lead", "later.json"]).toString("utf8"));
  project.tracks[1].notes = [{ ...project.tracks[1].notes[0], start_tick: 8 * 1920 }];
  return Buffer.from(JSON.stringify(project));
}

// What the estimate charges a Play of `kitSong`'s `beats` given its kit of `kitBytes`, in
// mebibytes: the track's minutes to its last hit's end, in a kit's two channels,
// and the request — the project's text, and the kit posted once and parsed once — at its times
// over. The project's text is counted as the file is written, which the page's own differs from
// by a few bytes of every hit at most.
// The lead patch with a release of fifty seconds, and its tail as `Patch::tail_seconds` finds it:
// the release and a frame at the lowest rate.
function longReleasePatch() {
  const lead = JSON.parse(LEAD.toString("utf8"));
  return Buffer.from(JSON.stringify({ ...lead, name: "Long", envelope: { ...lead.envelope, release_seconds: 50 } }));
}
const LONG_RELEASE_TAIL_SECONDS = 50.000125;

// The lead patch with a stored release of a second that its performance knob, at its stored
// value, raises by a route to eleven, and a delay that rings a minute; and its tail as
// `SoundCosts::of_patch` finds it: the raised release a track is held for, and the delay's ring it
// is only mixed through, with a frame at the lowest rate for each. Should the patch's code change, the row fails at a track more than it admits,
// the estimate here no longer the page's.
function routedDelayPatch() {
  const lead = JSON.parse(LEAD.toString("utf8"));
  return Buffer.from(JSON.stringify({
    ...lead,
    name: "Routed",
    envelope: { ...lead.envelope, release_seconds: 1 },
    performance: { values: [0.5, 0.5, 0.5, 0.5, 1], routes: [{ source: "knob", destination: "amp_release", depth: 10 }] },
    delay: { time_seconds: 0.5, feedback: 0.5, mix: 0.3, tail_seconds: 60 },
  }));
}
const ROUTED_TAIL = { heldSeconds: 11.000125, ringSeconds: 60.000125 };

// One track at 48 kHz on `long.json` of 128 one-second notes, each of a pitch and a velocity of
// its own, `beats` beats apart at 120 beats a minute: every note's voice a buffer of the note and
// fifty seconds of release, and none the same as another's.
function keptVoicesSong(name, beats) {
  return Buffer.from(JSON.stringify({
    ...MISSING_PATCH,
    name,
    sample_rate: 48000,
    instruments: [{ name: "Long", source: { type: "synth", patch: "long.json" } }],
    tracks: [{
      name: "Voices",
      instrument: 0,
      notes: Array.from({ length: KEPT_VOICES }, (_, index) => ({ pitch: index, velocity: 1 + (index % 127), start_tick: index * beats * 480, duration_ticks: 960 })),
    }],
  }));
}
// The voices a track's render looks up, as crates/evil-synth/src/render.rs holds it.
const KEPT_VOICES = 128;
// A song of them at the estimate's bound renders for about 221 seconds in Firefox before a sound,
// and 60 in Chromium, every voice its own: the wait is twice Firefox's, since the row is about the
// bound, which holds, not the render's speed.
const KEPT_VOICES_HEARD_MILLISECONDS = 450000;

// The estimate of `keptVoicesSong` of notes `beats` beats apart, given its patch of
// `patchBytes`: one track to its last note's end and the patch's tail, the request and the posted
// patch, and a unit of work a note; and the voices the track keeps, each a note and the tail.
function keptVoicesEstimate(song, beats, patchBytes) {
  const minutes = ((KEPT_VOICES - 1) * beats / 2 + 1 + LONG_RELEASE_TAIL_SECONDS) / 60;
  const keptMinutes = (KEPT_VOICES * (1 + LONG_RELEASE_TAIL_SECONDS)) / 60;
  return soundMebibytes([{ heldMinutes: minutes, keptMinutes }])
    + REQUEST_TIMES_OVER * (song.length + 2 * patchBytes) / MEBIBYTE
    + EXPANDED_EVENT_MEBIBYTES * KEPT_VOICES;
}

// The laid-out work's ceiling, as crates/midi-evil/src/platform/work.rs holds it.
const RENDER_LIMIT_EVENTS = 4_000_000;
// The lead preset's tail as `evil_render::built_in_tail_seconds` finds it. Should the preset
// change, the work rows' most admitted song is refused, the estimate here no longer the page's.
const LEAD_TAIL_SECONDS = 0.120125;
// The notes of the work's pattern, each laid out once for every tick of its part.
const WORK_PATTERN_NOTES = 100;

// A project at 48 kHz of one track on the lead preset: a song of `beats` notes a beat long, one a
// beat at 120 beats a minute; unless `repeats` is none, the work, one part `repeats` ticks long of
// a one-tick pattern of a hundred one-tick notes, laid out once a tick; and `direct` more notes,
// each an event over it. The song and the work share the track, so the work adds no track's
// minutes to the song's, and the estimate tells them apart by its work's term alone.
function workSong(name, { beats = 0, repeats, direct = 0 }) {
  const note = (startTick, durationTicks) => ({ pitch: 60, velocity: 100, start_tick: startTick, duration_ticks: durationTicks });
  return Buffer.from(JSON.stringify({
    ...MISSING_PATCH,
    name,
    sample_rate: 48000,
    instruments: [{ name: "Lead", source: { type: "synth", patch: "lead" } }],
    patterns: [{ name: "Work", length_ticks: 1, notes: Array.from({ length: WORK_PATTERN_NOTES }, () => note(0, 1)) }],
    tracks: [{
      name: "Work",
      instrument: 0,
      notes: [...Array.from({ length: beats }, (_, beat) => note(beat * 480, 480)), ...Array.from({ length: direct }, () => note(0, 1))],
      parts: repeats > 0 ? [{ pattern: 0, start_tick: 0, length_ticks: repeats }] : [],
    }],
  }));
}

// The events `workSong` lays out.
function workEvents({ beats = 0, repeats, direct = 0 }) {
  return beats + WORK_PATTERN_NOTES * repeats + direct;
}

// The estimate of Play of `workSong`, as crates/midi-evil/src/platform.rs makes it: its track to
// its song's or its part's end, whichever is later, and the lead's tail, the request, and a unit
// of work an event; with `wav`, the WAV's bytes to the longest track's end besides. The
// request is counted at the file's length, which is under the text the page sends, so the
// estimate here is never over the page's.
function workEstimate(shape, { wav = false } = {}) {
  const minutes = Math.max(shape.repeats / 480, shape.beats ?? 0) / 120 + LEAD_TAIL_SECONDS / 60;
  // The longest notes' voices: the song's, of half a second, and the work's, of a tick.
  const songVoices = Math.min(shape.beats ?? 0, KEPT_VOICES);
  const keptMinutes = (songVoices * 0.5 + (KEPT_VOICES - songVoices) / 960 + KEPT_VOICES * LEAD_TAIL_SECONDS) / 60;
  return soundMebibytes([{ heldMinutes: minutes, keptMinutes }], { wavMinutes: wav ? minutes : 0 })
    + REQUEST_TIMES_OVER * workSong("estimated", shape).length / MEBIBYTE
    + EXPANDED_EVENT_MEBIBYTES * workEvents(shape);
}

// The most beats of song beside the work's `repeats(beats)` the estimate admits, with a mebibyte
// to spare.
function mostBeatsBeside(repeats) {
  let beats = 1;
  while (workEstimate({ beats: beats + 1, repeats: repeats(beats + 1) }) <= WORKER_BOUND_MEBIBYTES - 1) beats += 1;
  return beats;
}

// Render WAV… or Export MIDI… of the open project to the private file `name`: refused as too
// much, no place made, no worker begun, the command's frame within its bound. False when it was
// admitted, for the row to end there.
async function makingRefused(probe, item, name, label) {
  await nameTheNextPrivateFile(probe, name);
  const endedBefore = (await published(probe)).workerEndedAt;
  const since = await pageNow(probe);
  const pressed = await makeFromTheMenu(probe, item);
  const writes = await untilMatched(probe, madeSentence.tooMuch, label, writesOf(pressed), ANSWER_MILLISECONDS);
  if (!saidIn(writes, madeSentence.tooMuch)) return false;
  probe.check(!saidIn(writes, madeSentence.rendering) && !saidIn(writes, madeSentence.exporting), `${label} began: ${JSON.stringify(writes.slice(-2))}`);
  probe.check((await privateSize(probe, name)) === null, `${label}: a place was made for ${name}`);
  probe.check((await published(probe)).workerEndedAt === endedBefore && (await counts(probe)).workers === 0, `${label} ran a worker`);
  const longest = await longestFrame(probe, since);
  probe.log(`    ${label}: refused, the longest frame ${Math.round(longest)} ms`);
  probe.check(longest <= COMMAND_FRAME_MILLISECONDS, `${label}: a frame took ${Math.round(longest)} ms, over ${COMMAND_FRAME_MILLISECONDS}`);
  return true;
}

// The worker's peak beside the estimate it is held within, printed and judged.
async function peakWithin(probe, estimate, label) {
  const played = await memories(probe);
  probe.log(`    MEASURED: ${label}: the worker's peak ${played.worker.toFixed(1)} MiB against its estimate of ${estimate.toFixed(1)}`);
  probe.check(played.worker <= estimate, `${label}: the worker reached ${played.worker.toFixed(1)} MiB, over its estimate of ${estimate.toFixed(1)}`);
}

// The zip's limit on its archive, and what a stem's sound is counted at, as
// crates/midi-evil/src/platform/zip.rs holds them: a stem is sixteen-bit stereo at 48 kHz, after
// its local header, its record in the directory and its WAV header; its two names, never empty,
// are left uncounted, so the count here is never over the page's.
const ZIP_LIMIT_BYTES = 3 * 1073741824;
const ZIP_STEM_OVERHEAD_BYTES = 30 + 46 + 44;
const STEM_BYTES_A_SECOND = 48000 * 4;

// A song at 48 kHz of `tracks` tracks, each of one one-second note on the patch `patch`.
function longReleaseSong(name, tracks, patch = "long.json") {
  const note = { pitch: 60, velocity: 100, start_tick: 0, duration_ticks: 960 };
  return Buffer.from(JSON.stringify({
    ...MISSING_PATCH,
    name,
    sample_rate: 48000,
    instruments: [{ name: "Long", source: { type: "synth", patch } }],
    tracks: Array.from({ length: tracks }, (_, index) => ({ name: `T${index + 1}`, instrument: 0, notes: [note] })),
  }));
}

// The estimate of a long-release song of `tracks` tracks, as crates/midi-evil/src/platform.rs
// makes it: every track held for its note and `heldSeconds` of the patch's tail, and mixed one at a
// time through `ringSeconds` more, the request and the posted patch, and a unit of work a note.
function longReleaseEstimate(song, tracks, patchBytes, { heldSeconds = LONG_RELEASE_TAIL_SECONDS, ringSeconds = 0 } = {}) {
  const heldMinutes = (1 + heldSeconds) / 60;
  return soundMebibytes([{ count: tracks, heldMinutes, keptMinutes: heldMinutes, mixedMinutes: heldMinutes + ringSeconds / 60 }])
    + REQUEST_TIMES_OVER * (song.length + 2 * patchBytes) / MEBIBYTE
    + EXPANDED_EVENT_MEBIBYTES * tracks;
}

// The most tracks of `longReleaseSong` on a patch of `patchBytes` of the tail `tail` that the
// estimate admits, with a mebibyte to spare.
function mostLongReleaseTracks(patchBytes, tail, patch) {
  let tracks = 1;
  while (longReleaseEstimate(longReleaseSong("most", tracks + 1, patch), tracks + 1, patchBytes, tail) <= WORKER_BOUND_MEBIBYTES - 1) tracks += 1;
  return tracks;
}

// Space on the project `bytes`, opened as `name` with `tracks` tracks: refused as too much, no
// worker started, the frame within its bound. False when it was admitted, for the row to end
// there rather than go on beside a render.
async function playRefused(probe, name, bytes, tracks, label) {
  await openSaying(probe, made(name, bytes), `Opened ${name}, ${tracks} ${tracks === 1 ? "track" : "tracks"}`, `opening ${name}`);
  await toTheSong(probe);
  const since = await pageNow(probe);
  await probe.page.keyboard.press("Space");
  const writes = await untilWritten(probe, said.tooMuchToPlay, label);
  if (!saidIn(writes, said.tooMuchToPlay)) return false;
  probe.check(!saidIn(writes, "Rendering"), `${label} began a render: ${JSON.stringify(writes)}`);
  probe.check((await counts(probe)).workers === 0, `${label} started a worker`);
  const longest = await longestFrame(probe, since);
  probe.log(`    ${label}: refused, the longest frame ${Math.round(longest)} ms`);
  probe.check(longest <= COMMAND_FRAME_MILLISECONDS, `${label}: a frame took ${Math.round(longest)} ms, over ${COMMAND_FRAME_MILLISECONDS}`);
  return true;
}

// Space, and the tap's first sound after it, or the render's failure, whichever is first within
// `milliseconds`: the failure's sentence, or null when it was heard.
async function heardOrFailed(probe, label, milliseconds) {
  await toTheSong(probe);
  const playedAt = await pageNow(probe);
  await probe.page.keyboard.press("Space");
  const until = Date.now() + milliseconds;
  const writes = [];
  while (Date.now() < until) {
    await wait(50);
    writes.push(...(await probe.read()).writes.map(plain));
    const failure = writes.find((write) => write.includes(COULD_NOT_RENDER));
    if (failure) return failure;
    const heardAt = await firstSoundSince(probe, playedAt);
    if (heardAt !== Infinity) {
      probe.log(`    ${label}: heard ${((heardAt - playedAt) / 1000).toFixed(2)} s after Play`);
      return null;
    }
  }
  return `the tap heard nothing within ${milliseconds / 1000} s`;
}

function kitSongEstimate(song, beats, kitBytes) {
  // The track sounds to its last hit's end and on through the kit's tail.
  const minutes = (beats - 0.5) / 120 + DRUMS_TAIL_SECONDS / 60;
  return soundMebibytes([{ channels: 2, heldMinutes: minutes }])
    + REQUEST_TIMES_OVER * (song.length + 2 * kitBytes) / MEBIBYTE
    + EXPANDED_EVENT_MEBIBYTES * beats;
}

const ROWS = {
  "load-a-patch": {
    title: "Load files… with a patch a project names in a folder: the missing sentence with its remedy on Play, the loaded sentence once, Play heard, the reference kept, and the library listing it USER",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await playFails(probe, said.missing("patches/missing.json"), "Play before the patch is loaded");
      const writes = await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      probe.check(writes.filter((write) => write.includes("Loaded ")).length === 1, `the load was said more than once: ${JSON.stringify(writes)}`);
      probe.check(saidIn(writes, said.loading), `the inspection was not said to begin: ${JSON.stringify(writes)}`);
      await expectCounts(probe, 1, 1, "after the load");
      await untilNoWorker(probe, "after the load");
      await playUntilHeard(probe, "the loaded patch");
      await stopAndSilence(probe, "Space, to stop the loaded patch");
    },
  },

  "load-a-kit": {
    title: "Load files… with a kit a drum track names: the chooser takes .evilkit, the kit is loaded and heard",
    fixture: "large-kit",
    async run(probe) {
      await expectFixture(probe, "large-kit", 1);
      await playFails(probe, said.missing("large.evilkit"), "Play before the kit is loaded");
      await loadAndSay(probe, [made("large.evilkit", DRUMS)], said.loaded(1), "loading large.evilkit", "evilkit");
      await expectCounts(probe, 1, 1, "after the load");
      await playUntilHeard(probe, "the loaded kit");
      await stopAndSilence(probe, "Space, to stop the loaded kit");
    },
  },

  "load-several": {
    title: "Three files at once, one of them text that is no patch: two listed, the first assigned, the third refused in the loader's words, in the order picked",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const paths = [made("missing.json", LEAD), made("second.json", patchNamed("Second")), made("text.json", Buffer.from("not a patch"))];
      const writes = await loadAndSay(probe, paths, said.loaded(2), "loading three files");
      const sentence = writes.find((write) => write.includes(said.loaded(2))) ?? "";
      probe.check(sentence.includes(`${said.loaded(2)}; ${said.couldNotLoad("text.json")}`), `the load's sentence is ${JSON.stringify(sentence)}`);
      await expectCounts(probe, 2, 2, "after the load");
      await playUntilHeard(probe, "the first file, assigned");
      await stopAndSilence(probe, "Space, to stop");
    },
  },

  "load-cancelled": {
    title: "A chooser left open and never answered says nothing and refuses nothing — Play, Save and a second Load files… go on; Chromium's chooser cancelled over CDP says nothing was loaded; no worker, nothing held",
    fixture: "missing-patch",
    query: "save-to=private",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await toLoadFiles(probe);
      const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
      await probe.press("Enter", "Enter on Load files…, the chooser left open");
      await chooser;
      const writes = await writesFor(probe, 1500);
      probe.check(writes.length === 0, `a chooser left unanswered said ${JSON.stringify(writes)}`);
      await expectCounts(probe, 0, 0, "with the chooser open");
      // An open chooser is no operation: Play goes on to the missing sentence.
      await playFails(probe, said.missing("patches/missing.json"), "Play with a chooser left open");
      await nameTheNextPrivateFile(probe, "chooser-open.evil");
      const saved = await probe.press("Control+s", "Control+S with a chooser left open");
      await untilWritten(probe, files.saved("chooser-open.evil"), "Save with a chooser left open", writesOf(saved));
      if (probe.browserName === "chromium") {
        probe.page.off("filechooser", probe.takesChoosers);
        await probe.cdp.send("Page.setInterceptFileChooserDialog", { enabled: true, cancel: true });
        await toLoadFiles(probe);
        const pressed = await probe.press("Enter", "Enter on Load files…, the chooser cancelled");
        await untilWritten(probe, `${said.nothingLoaded}.`, "the cancelled chooser", writesOf(pressed));
        await probe.cdp.send("Page.setInterceptFileChooserDialog", { enabled: false });
        probe.page.on("filechooser", probe.takesChoosers);
      }
      await expectCounts(probe, 0, 0, "after the chooser");
      await untilNoWorker(probe, "after the chooser");
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "a second Load files…");
    },
  },

  "load-wrong-kind": {
    title: "lead.txt holding a good patch is refused by its name, unread, nothing listed and nothing held; a kit's text under a .json name is read as the patch loader reads it, as the desktop's is, and listed by its name inside; a patch's text under an .evilkit name is refused in the kit loader's words",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const writes = await loadAndSay(probe, [made("lead.txt", LEAD)], `${said.nothingLoaded}; ${said.notNamedAs("lead.txt", "json")}.`, "loading lead.txt");
      probe.check(!saidIn(writes, said.loading), `lead.txt was inspected: ${JSON.stringify(writes)}`);
      await expectCounts(probe, 0, 0, "after lead.txt");
      // The patch loader takes any text whose fields it knows, and a kit's name is one of them.
      const kit = await loadAndSay(probe, [made("kit.json", DRUMS)], said.loaded(1), "a kit's text under kit.json");
      const kitSentence = kit.find((write) => write.includes(said.loaded(1))) ?? "";
      probe.check(kitSentence === `${said.loaded(1)}.`, `a kit's text under kit.json was said as ${JSON.stringify(kitSentence)}`);
      await expectCounts(probe, 1, 1, "after kit.json");
      const shown = await soundShown(probe);
      probe.check(shown.includes("Fixture"), `the sound after kit.json is not the kit's own name, Fixture: ${shown}`);
      await openSaying(probe, join(probes, "fixtures", "large-kit.evil"), "Opened large-kit.evil, 1 track", "opening large-kit.evil");
      const patch = await loadAndSay(probe, [made("lead.evilkit", LEAD)], `${said.nothingLoaded}; ${said.couldNotLoad("lead.evilkit")}`, "a patch's text under lead.evilkit", "evilkit");
      const patchSentence = patch.find((write) => write.includes(said.couldNotLoad("lead.evilkit"))) ?? "";
      probe.check(patchSentence.includes("could not read drum bank: missing field `format`"), `a patch's text under lead.evilkit was refused as ${JSON.stringify(patchSentence)}`);
      await expectCounts(probe, 1, 1, "after lead.evilkit");
    },
  },

  "load-too-many-and-too-large": {
    title: "A pick of sixty-five files is refused whole, unread and with no worker; a file one byte over the limit is refused unread by its name and size, beside a good one that loads",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const many = Array.from({ length: LOADED_PICK_LIMIT + 1 }, (_, index) => made(`many-${index}.json`, LEAD));
      const writes = await loadAndSay(probe, many, said.tooMany, "sixty-five files");
      probe.check(!saidIn(writes, said.loading), `the files over the pick's limit were inspected: ${JSON.stringify(writes)}`);
      await expectCounts(probe, 0, 0, "after sixty-five files");
      await untilNoWorker(probe, "after sixty-five files");
      if (!roomFor(probe, LOADED_LIMIT_BYTES + 1)) return;
      const over = made("over.json", Buffer.alloc(LOADED_LIMIT_BYTES + 1, 0x20));
      try {
        const both = await loadAndSay(probe, [over, made("missing.json", LEAD)], said.loaded(1), "a file over the limit beside a good one");
        const sentence = both.find((write) => write.includes(said.loaded(1))) ?? "";
        probe.check(sentence.includes(`; ${said.tooLarge("over.json")}.`), `the load's sentence is ${JSON.stringify(sentence)}`);
        await expectCounts(probe, 1, 1, "after the file over the limit");
      } finally {
        rmSync(over, { force: true });
      }
    },
  },

  "load-same-name": {
    title: "A second missing.json replaces the first, said; Play sounds the second; the page holds one file; two of one name in one pick: the second refused, the first assigned",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "the first missing.json");
      const first = join(SOUNDS, "first");
      const second = join(SOUNDS, "second");
      mkdirSync(first, { recursive: true });
      mkdirSync(second, { recursive: true });
      writeFileSync(join(second, "missing.json"), patchNamed("Replacement"));
      const writes = await loadAndSay(probe, [join(second, "missing.json")], said.replaces("missing.json"), "the second missing.json");
      probe.check(saidIn(writes, said.loaded(1)), `the replacement was not loaded: ${JSON.stringify(writes)}`);
      await expectCounts(probe, 1, 1, "after the replacement");
      await playUntilHeard(probe, "the replacement");
      await stopAndSilence(probe, "Space, to stop");
      writeFileSync(join(first, "missing.json"), LEAD);
      const twice = await loadAndSay(probe, [join(first, "missing.json"), join(second, "missing.json")], said.pickedTwice("missing.json"), "one name picked twice");
      probe.check(saidIn(twice, said.loaded(1)), `the first of the two was not loaded: ${JSON.stringify(twice)}`);
      await expectCounts(probe, 1, 1, "after one name picked twice");
    },
  },

  "load-by-last-component": {
    title: "References patches/lead.json, ../x/lead.json, lead.json and patches\\lead.json on four tracks are all satisfied by one loaded lead.json, posted once, and the load says which it serves; Lead.json is not",
    fixture: "clean",
    async run(probe) {
      const references = ["patches/lead.json", "../x/lead.json", "lead.json", "patches\\lead.json"];
      await openFile(probe, made("four-leads.evil", projectNaming("four-leads", references)), "four-leads.evil", 4);
      const writes = await loadAndSay(probe, [made("lead.json", LEAD)], said.loaded(1), "loading lead.json");
      const sentence = writes.find((write) => write.includes(said.loaded(1))) ?? "";
      probe.check(sentence.includes("lead.json serves "), `the load does not say which references lead.json serves: ${JSON.stringify(sentence)}`);
      await probe.pressUntil("Alt+PageDown", "Song,", 6);
      await playUntilHeard(probe, "four references, one file");
      await stopAndSilence(probe, "Space, to stop");
      await expectCounts(probe, 1, 1, "after the play");
      await openSaying(probe, made("capital.evil", projectNaming("capital", ["patches/Lead.json"])), "Opened capital.evil, 1 track.", "opening capital.evil");
      await probe.pressUntil("Alt+PageDown", "Song,", 6);
      await playFails(probe, said.missing("patches/Lead.json"), "Play of Lead.json");
    },
  },

  "loaded-across-documents": {
    title: "New, then Open of another project naming the same file: still loaded, the opening says one of its sounds is a file loaded earlier, and it plays",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      const asked = await newProject(probe);
      if (saidIn(writesOf(asked), "Discard unsaved changes?")) await answerYes(probe, "New over the load's assignment");
      await wait(500);
      await expectCounts(probe, 1, 1, "after New");
      const path = made("again.evil", projectNaming("again", ["somewhere/missing.json"]));
      await openSaying(probe, path, `Opened again.evil, 1 track${said.loadedEarlier(1)}`, "opening again.evil");
      await expectCounts(probe, 1, 1, "after the Open");
      await probe.pressUntil("Alt+PageDown", "Song,", 6);
      await playUntilHeard(probe, "the file loaded before the Open");
      await stopAndSilence(probe, "Space, to stop");
    },
  },

  "loaded-file-changed": {
    title: "The picked file rewritten to another good patch of the same length and its time put back, then longer, then removed, each before Play: the sentence that names it, the entry kept; put back, Play is heard in Firefox, and Chromium's own answer is printed",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const path = made("missing.json", LEAD);
      await loadAndSay(probe, [path], said.loaded(1), "loading missing.json");
      await probe.pressUntil("Alt+PageDown", "Song,", 6);
      for (const [label, rewrite] of [
        ["rewritten at the same length", () => rewriteKeepingItsTime(path, sameLengthOtherwise(LEAD, "Lead"))],
        // Firefox keeps the size a file was picked at and reads no further, so a file grown only
        // past its end reads as the one inspected; this one differs within that size.
        ["rewritten longer", () => writeFileSync(path, patchNamed("Lead, rewritten longer"))],
        ["removed", () => rmSync(path)],
      ]) {
        rewrite();
        await playFails(probe, said.changed("missing.json"), `Play with the file ${label}`);
        const read = (await published(probe)).readBytes;
        if (read !== undefined && label === "rewritten longer") {
          probe.check(Number(read) <= LEAD.length + 1, `the worker read ${read} bytes of a file picked at ${LEAD.length}`);
        }
        await expectCounts(probe, 1, 1, `with the file ${label}`);
      }
      writeFileSync(path, LEAD);
      if (probe.browserName === "firefox") {
        await playUntilHeard(probe, "the file put back");
        await stopAndSilence(probe, "Space, to stop");
      } else {
        await probe.page.keyboard.press("Space");
        const writes = await writesFor(probe, 5000);
        probe.log(`    Chromium, the file put back: ${JSON.stringify(writes)}`);
        await probe.page.keyboard.press("Space");
      }
    },
  },

  "loaded-file-changed-among-several": {
    title: "Two files given to one render, the second rewritten at its own length: the sentence names the second",
    fixture: "clean",
    async run(probe) {
      await openFile(probe, made("two-leads.evil", projectNaming("two-leads", ["first.json", "second.json"])), "two-leads.evil", 2);
      const second = made("second.json", patchNamed("Second"));
      await loadAndSay(probe, [made("first.json", LEAD), second], said.loaded(2), "loading two files");
      await probe.pressUntil("Alt+PageDown", "Song,", 6);
      await playUntilHeard(probe, "both files");
      await stopAndSilence(probe, "Space, to stop");
      rewriteKeepingItsTime(second, sameLengthOtherwise(patchNamed("Second"), "Second"));
      await playFails(probe, said.changed("second.json"), "Play with the second rewritten");
    },
  },

  "load-cancelled-while-inspecting": {
    title: "Space during the inspections of sixty-four files at the limit ends them: Loading cancelled, the files inspected before it listed and every other let go, the worker gone; Save during them refused",
    fixture: "missing-patch",
    deadlineSeconds: 240,
    async run(probe) {
      if (!roomFor(probe, LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "missing-patch", 1);
      const { directory, paths: slow } = slowPick("cancelled", "Cancelled", LOADED_PICK_LIMIT);
      try {
        const writes = await loadAndSay(probe, slow, said.loading, "loading sixty-four files at the limit");
        await toTheSong(probe);
        const pressed = await probe.press("Control+s", "Control+S during the inspections");
        const refused = await untilWritten(probe, said.stillLoading, "Save during the inspections", writesOf(pressed));
        await probe.page.keyboard.press("Space");
        const after = await untilWritten(probe, "Loading cancelled", "Space during the inspections", [...writes, ...refused]);
        // The files are inspected one after another; those done before Space are kept and said.
        const ended = after.find((write) => write.startsWith("Loading cancelled")) ?? "";
        const kept = /^Loading cancelled; loaded (\d+) user instrument\(s\) into your library/.exec(ended);
        const listed = kept ? Number(kept[1]) : 0;
        probe.check(ended === said.cancelled || kept !== null, `the cancel said ${JSON.stringify(ended)}`);
        probe.check(listed < LOADED_PICK_LIMIT, `the cancel ended nothing: all ${listed} files were loaded`);
        probe.log(`    Space ended the inspections with ${listed} of ${LOADED_PICK_LIMIT} files inspected and listed`);
        // The cancel ends the worker in its own frame: one left to finish its inspection would
        // be gone within the wait an answer is given.
        probe.check((await counts(probe)).workers === 0, "after the cancel: a worker is still running");
        await expectCounts(probe, listed, listed, "after the cancel");
      } finally {
        rmSync(directory, { recursive: true, force: true });
      }
    },
  },

  "forget": {
    title: "Forget library entry lets the file go, the page's held count falls, and Play of the track that named it says the missing sentence",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      await probe.pressUntil("Shift+Tab", "Sound: ", 40);
      await probe.press("Enter", "Enter on the sound, opening the library");
      await probe.pressUntil("Tab", "Forget library entry, button", 60);
      const pressed = await probe.press("Enter", "Enter on Forget library entry");
      await untilWritten(probe, said.forgot("Lead"), "forgetting the entry", writesOf(pressed));
      await expectCounts(probe, 0, 0, "after Forget");
      await probe.pressUntil("Tab", "Close window, button", 60);
      await probe.press("Enter", "Enter on Close window");
      await playFails(probe, said.missing("patches/missing.json"), "Play after Forget");
    },
  },

  "reload-forgets": {
    title: "After a load, a reload lists no user sound and the storage holds none; with the desktop's key planted in storage beforehand, none is listed either",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      // eframe saves the application when its canvas loses focus, and otherwise only every
      // thirty seconds: its save at a page's unload listens for an event no browser sends.
      await probe.page.evaluate(() => document.activeElement?.blur());
      await wait(1500);
      const saved = await probe.page.evaluate(() => localStorage.getItem("midi-evil.sound-library.v1"));
      probe.check(saved === null || !saved.includes("missing.json"), `the storage holds the loaded sound: ${saved}`);
      // The desktop's key, in eframe's own form for it.
      await probe.page.evaluate(() => localStorage.setItem("midi-evil.sound-library.v1", '[(name:"Planted",reference:"/home/someone/planted.json",kind:Synth,user:true)]'));
      await probe.open(probe.url);
      await expectFixture(probe, "missing-patch", 1);
      await expectCounts(probe, 0, 0, "after the reload");
      await probe.pressUntil("Shift+Tab", "Next sound", 40);
      const next = await probe.press("Enter", "Next sound after the reload");
      probe.check(!writesOf(next).some((write) => write.includes("Planted") || write.includes("Lead")), `a remembered sound was listed after the reload: ${JSON.stringify(next.writes)}`);
      await wait(1500);
      const stored = await probe.page.evaluate(() => localStorage.getItem("midi-evil.sound-library.v1"));
      probe.check(stored === null || !stored.includes("missing.json"), `the storage holds the loaded sound: ${stored}`);
    },
  },

  "saved-reference": {
    title: "A project naming patches/missing.json, its patch loaded and assigned to that track, still names patches/missing.json when saved",
    fixture: "missing-patch",
    query: "save-to=download",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      const downloaded = probe.page.waitForEvent("download", { timeout: ANSWER_MILLISECONDS });
      await probe.press("Control+s", "Control+S");
      const download = await downloaded;
      const text = readFileSync(await download.path(), "utf8");
      const project = JSON.parse(text);
      probe.check(project.instruments[0].source.patch === "patches/missing.json", `the saved project names ${JSON.stringify(project.instruments[0].source)}`);
      await probe.press("Escape", "Escape on the question");
    },
  },
};

// Rows of what a load does beside its own sentences: what the estimate charges, which track is
// assigned, how the library cycles and what leaving the page leaves.
Object.assign(ROWS, {
  "load-over-the-worker": {
    title: "Two patches within the limit each, together over the worker's bound for one Play: refused before a worker in the too-much sentence; so are Export MIDI… and Track stems… of a project whose every track naming them is muted, each in its command's frame; one of them named by three instruments, refused; named by one, heard",
    fixture: "missing-patch",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      const each = 60 * 1048576;
      if (!roomFor(probe, 2 * each)) return;
      await expectFixture(probe, "missing-patch", 1);
      const first = made("over-a.json", paddedPatch("Over A", each));
      const second = made("over-b.json", paddedPatch("Over B", each));
      try {
        await loadAndSay(probe, [first, second], said.loaded(2), "loading two patches of 60 MiB");
        await untilNoWorker(probe, "after the load");
        // Each posted file is charged once, and once more for each instrument parsing it.
        for (const [name, references] of [["both.evil", ["over-a.json", "over-b.json"]], ["thrice.evil", ["over-a.json", "over-a.json", "over-a.json"]]]) {
          await openSaying(probe, made(name, projectNaming(name.replace(".evil", ""), references)), `Opened ${name}, ${references.length} tracks`, `opening ${name}`);
          await toTheSong(probe);
          await probe.page.keyboard.press("Space");
          const writes = await untilWritten(probe, said.tooMuchToPlay, `Play of ${name}`);
          probe.check(!saidIn(writes, "Rendering"), `Play of ${name} began a render: ${JSON.stringify(writes)}`);
          probe.check((await counts(probe)).workers === 0, `Play of ${name} started a worker`);
        }
        // An export loads every instrument's file, and a stem sounds its track muted or not.
        const muted = JSON.parse(projectNaming("muted", ["over-a.json", "over-b.json"]).toString("utf8"));
        for (const track of muted.tracks) track.muted = true;
        await openSaying(probe, made("muted.evil", Buffer.from(JSON.stringify(muted))), "Opened muted.evil, 2 tracks", "opening muted.evil");
        for (const [item, name] of [["Export MIDI…", "over.mid"], ["Track stems…", "Stems.zip"]]) {
          await nameTheNextPrivateFile(probe, name);
          const since = await pageNow(probe);
          const pressed = await makeFromTheMenu(probe, item);
          await untilWritten(probe, madeSentence.tooMuch, `${item} of muted.evil`, writesOf(pressed));
          const longest = await longestFrame(probe, since);
          probe.log(`    ${item} of muted.evil: its longest frame ${Math.round(longest)} ms`);
          probe.check(longest <= COMMAND_FRAME_MILLISECONDS, `${item} of muted.evil: a frame took ${Math.round(longest)} ms, over ${COMMAND_FRAME_MILLISECONDS}`);
          probe.check((await counts(probe)).workers === 0, `${item} of muted.evil started a worker`);
        }
        await openSaying(probe, made("once.evil", projectNaming("once", ["over-a.json"])), "Opened once.evil, 1 track", "opening once.evil");
        await playUntilHeard(probe, "one of them named once");
        await stopAndSilence(probe, "Space, to stop the patch named once");
      } finally {
        rmSync(first, { force: true });
        rmSync(second, { force: true });
      }
    },
  },

  "load-target-moved": {
    title: "Another track selected while the picked files are inspected: the track selected at the pick is the one assigned, and the other is unchanged",
    fixture: "missing-patch",
    deadlineSeconds: 240,
    async run(probe) {
      if (!roomFor(probe, 2 * LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "missing-patch", 1);
      await openSaying(probe, made("two-tracks.evil", projectNaming("two-tracks", ["patches/missing.json", "other.json"])), "Opened two-tracks.evil, 2 tracks", "opening two-tracks.evil");
      const firstBefore = await trackSaid(probe, "ArrowUp", "Up, to the first track");
      probe.check(firstBefore.startsWith("Song, track 1 of 2"), `the first track is not selected: ${firstBefore}`);
      const secondBefore = await trackSaid(probe, "ArrowDown", "Down, the second track before the load");
      await trackSaid(probe, "ArrowUp", "Up, back to the first track");
      // The slow files come after the one assigned, so the inspections outlast the move.
      const slow = [made("slow-a.json", paddedPatch("Slow A", LOADED_LIMIT_BYTES - 1024)), made("slow-b.json", paddedPatch("Slow B", LOADED_LIMIT_BYTES - 1024))];
      try {
        // A file neither track names, so its assignment shows in the track's reference.
        const writes = await loadFiles(probe, [made("moved.json", patchNamed("Moved")), ...slow]);
        await untilWritten(probe, said.loading, "the inspections beginning", writes);
        const moved = await trackSaid(probe, "ArrowDown", "Down, during the inspections");
        probe.check(moved.startsWith("Song, track 2 of 2"), `Down during the inspections did not reach the second track: ${moved}`);
        await untilWritten(probe, said.loaded(3), "the load's sentence", [], HEARD_MILLISECONDS);
        const firstAfter = await trackSaid(probe, "ArrowUp", "Up, the first track after the load");
        const secondAfter = await trackSaid(probe, "ArrowDown", "Down, the second track after the load");
        probe.check(secondAfter.split(", unique timeline")[0] === secondBefore.split(", unique timeline")[0], `the second track was changed: ${secondBefore} became ${secondAfter}`);
        probe.check(/sound moved/i.test(firstAfter), `the first track was not assigned the first file: ${firstAfter}`);
      } finally {
        for (const path of slow) rmSync(path, { force: true });
      }
    },
  },

  "load-target-moved-otherwise": {
    title: "While the picked files are inspected, Next on the noted track, the noted track deleted where another shares its instrument, and an edit and its undo: each time nothing is assigned, every file is listed and the sentence says the track's sound is unchanged",
    fixture: "missing-patch",
    deadlineSeconds: 900,
    async run(probe) {
      if (!roomFor(probe, LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "missing-patch", 1);
      // Every name the pick has left beside moved.json.
      const { directory, paths: slow } = slowPick("moved-otherwise", "Slow", LOADED_PICK_LIMIT - 1);
      const shared = JSON.parse(projectNaming("shared", ["patches/missing.json"]).toString("utf8"));
      shared.tracks.push({ ...shared.tracks[0], name: "Lead 2" });
      const cases = [
        ["Next on the noted track", made("next.evil", projectNaming("next", ["patches/missing.json", "other.json"])), "Opened next.evil, 2 tracks", async () => {
          await probe.pressUntil("Shift+Tab", "Next sound, button", 40);
          await probe.press("Enter", "Enter on Next sound during the inspections");
        }],
        ["the noted track deleted", made("shared.evil", Buffer.from(JSON.stringify(shared))), "Opened shared.evil, 2 tracks", async () => {
          await probe.pressUntil("Tab", "Track actions", 80);
          await probe.press("Enter", "Enter on Track actions");
          await probe.pressUntil("Tab", "Delete track", 20);
          const deleted = await probe.press("Enter", "Enter on Delete track during the inspections");
          await untilWritten(probe, "1 track left", "deleting the noted track", writesOf(deleted));
        }],
        ["an edit and its undo", made("undone.evil", projectNaming("undone", ["patches/missing.json"])), "Opened undone.evil, 1 track", async () => {
          await probe.pressUntil("Tab", "Mute track, check box", 20);
          const muted = await probe.press("Enter", "Enter on Mute track during the inspections");
          probe.check(muted.unsaved, `Mute track during the inspections did not edit: ${JSON.stringify(muted.writes)}`);
          const undone = await probe.press("Control+z", "Control+Z during the inspections");
          probe.check(writesOf(undone).some((write) => write.startsWith("Undid")), `Control+Z during the inspections undid nothing: ${JSON.stringify(undone.writes)}`);
        }],
      ];
      try {
        for (const [label, path, opened, during] of cases) {
          await openSaying(probe, path, opened, `opening for ${label}`);
          await trackSaid(probe, "ArrowUp", `Up, to the first track, for ${label}`);
          const writes = await loadFiles(probe, [made("moved.json", patchNamed("Moved")), ...slow]);
          await untilWritten(probe, said.loading, `the inspections beginning, for ${label}`, writes);
          await during();
          const ended = await untilWritten(probe, said.intoTheLibrary(LOADED_PICK_LIMIT), `the load's sentence after ${label}`, [], 300000);
          probe.check(!saidIn(ended, said.loaded(LOADED_PICK_LIMIT)), `after ${label} the load said it assigned: ${JSON.stringify(ended)}`);
          await expectCounts(probe, LOADED_PICK_LIMIT, LOADED_PICK_LIMIT, `after ${label}`);
          const first = await trackSaid(probe, "ArrowUp", `Up, the first track after ${label}`);
          probe.check(!/sound moved/i.test(first), `after ${label} the first track was assigned the first file: ${first}`);
        }
      } finally {
        rmSync(directory, { recursive: true, force: true });
      }
    },
  },

  "cycle-past-a-kept-reference": {
    title: "A track naming patches/lead.json, with lead.json and bass.json loaded: Next and Previous each come round to where they began, reaching every sound once a turn, the lead listed once",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await openSaying(probe, made("kept.evil", projectNaming("kept", ["patches/lead.json"])), "Opened kept.evil, 1 track", "opening kept.evil");
      await loadAndSay(probe, [made("lead.json", patchNamed("Kept Lead")), made("bass.json", patchNamed("Loaded Bass"))], said.loaded(2), "loading lead.json and bass.json");
      for (const button of ["Next sound", "Previous sound"]) {
        const names = await aTurn(probe, button, 200);
        const repeated = names.filter((name, index) => names.indexOf(name) !== index);
        probe.check(repeated.length === 0, `${button} reached ${JSON.stringify(repeated)} more than once a turn`);
        for (const loaded of ["Kept Lead", "Loaded Bass"]) {
          const times = names.filter((name) => name === loaded).length;
          probe.check(times === 1, `${button} reached ${loaded} ${times} times a turn, not once: ${JSON.stringify(names)}`);
        }
        probe.log(`    ${button}: ${names.length} sounds a turn`);
      }
    },
  },

  "load-page-left": {
    title: "Leaving the page while the picked files are inspected ends the inspection: on return nothing is held, loaded or listed, and no worker runs",
    fixture: "missing-patch",
    deadlineSeconds: 240,
    async run(probe) {
      if (!roomFor(probe, 2 * LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "missing-patch", 1);
      const slow = [made("left-a.json", paddedPatch("Left A", LOADED_LIMIT_BYTES - 1024)), made("left-b.json", paddedPatch("Left B", LOADED_LIMIT_BYTES - 1024))];
      try {
        const writes = await loadFiles(probe, slow);
        await untilWritten(probe, said.loading, "the inspections beginning", writes);
        probe.page.on("dialog", (dialog) => dialog.accept());
        await probe.open(probe.url);
        await expectFixture(probe, "missing-patch", 1);
        await expectCounts(probe, 0, 0, "on return");
        await untilNoWorker(probe, "on return");
        const names = await aTurn(probe, "Next sound", 200);
        probe.check(!names.some((name) => name.startsWith("Left ")), `a file picked before leaving is listed on return: ${JSON.stringify(names)}`);
      } finally {
        for (const path of slow) rmSync(path, { force: true });
      }
    },
  },
});

// Rows at the limits and beside the other operations: a name too long to list, a pick of the
// most files at once, a factory sound, a kit at the limit played twenty times, a load while
// something else is under way, the made files that take a loaded file, and a loaded file a
// waiting request still sends.
Object.assign(ROWS, {
  "load-long-name": {
    title: "A good patch whose name inside is 30 MiB of text: refused in the inspection's words, nothing listed or held, no worker left; the frames and the browser's growth within their bounds",
    fixture: "missing-patch",
    deadlineSeconds: 240,
    async run(probe) {
      const bytes = 30 * MEBIBYTE;
      if (!roomFor(probe, bytes)) return;
      await expectFixture(probe, "missing-patch", 1);
      const path = made("long.json", patchNamed("n".repeat(bytes)));
      try {
        const measure = await measuring(probe);
        const writes = await loadAndSay(probe, [path], said.couldNotLoad("long.json"), "loading long.json");
        await measure.judged("the load of long.json");
        const sentence = writes.find((write) => write.includes(said.couldNotLoad("long.json"))) ?? "";
        probe.check(sentence === `${said.nothingLoaded}; ${said.couldNotLoad("long.json")}its name is longer than the browser lists.`, `long.json was refused as ${JSON.stringify(sentence.slice(0, 300))}`);
        const { worker } = await memories(probe);
        probe.log(`    the inspection's worker: ${worker.toFixed(1)} MiB against ${(REQUEST_TIMES_OVER * bytes / MEBIBYTE).toFixed(1)}`);
        probe.check(worker <= REQUEST_TIMES_OVER * bytes / MEBIBYTE, `the inspection's worker reached ${worker.toFixed(1)} MiB, over its file's estimate`);
        await expectCounts(probe, 0, 0, "after long.json");
        await untilNoWorker(probe, "after long.json");
      } finally {
        rmSync(path, { force: true });
      }
    },
  },

  "load-many": {
    title: "Sixty-four files in one pick, eight at the limit: every one listed, each inspection's worker within one file's estimate, the growth within its bound, the time printed; a second such pick with its last file removed once picked: sixty-three listed and that one refused; two files of one name in a pick: the second refused, the first assigned",
    fixture: "missing-patch",
    deadlineSeconds: 600,
    async run(probe) {
      if (!roomFor(probe, 2 * LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "missing-patch", 1);
      const directory = join(SOUNDS, "many");
      rmSync(directory, { recursive: true, force: true });
      mkdirSync(directory, { recursive: true });
      // One file at the limit, linked under every name a pick gives it: the disk holds it once.
      const large = join(directory, "large.json");
      writeFileSync(large, paddedPatch("Many Large", LOADED_LIMIT_BYTES));
      const pick = (prefix) => Array.from({ length: LOADED_PICK_LIMIT }, (_, index) => {
        const path = join(directory, `${prefix}-${String(index).padStart(2, "0")}.json`);
        if (index % 8 === 0) linkSync(large, path);
        else writeFileSync(path, patchNamed(`${prefix} ${index}`));
        return path;
      });
      try {
        await hearWorkerMemories(probe);
        const first = pick("a");
        const measure = await measuring(probe);
        const bound = REQUEST_TIMES_OVER * LOADED_LIMIT_BYTES / MEBIBYTE;
        // Each inspection's worker judged as it answers: one over its bound ends the wait.
        const writes = await loadFiles(probe, first);
        const until = Date.now() + 600000;
        let heard = [];
        while (!saidIn(writes, said.loaded(LOADED_PICK_LIMIT)) && Date.now() < until) {
          await wait(100);
          writes.push(...(await probe.read()).writes.map(plain));
          heard = await workerMemoriesHeard(probe);
          if (heard.some((mebibytes) => mebibytes > bound)) break;
        }
        const most = Math.max(0, ...heard);
        probe.log(`    the inspections' workers: ${heard.length} figures heard, the most ${most.toFixed(1)} MiB against one file's estimate, ${bound.toFixed(1)}`);
        if (!probe.check(most <= bound, `an inspection's worker reached ${most.toFixed(1)} MiB, over one file's estimate of ${bound.toFixed(1)}`)) return;
        probe.check(saidIn(writes, said.loaded(LOADED_PICK_LIMIT)), `sixty-four files were not said loaded within 600 s: ${JSON.stringify(writes.slice(-3))}`);
        await measure.judged("sixty-four files, eight at the limit", { frames: false });
        await expectCounts(probe, LOADED_PICK_LIMIT, LOADED_PICK_LIMIT, "after sixty-four files");

        const second = pick("b");
        const removed = second.at(-1);
        const secondWrites = await loadFiles(probe, second);
        // Read last, after seven files at the limit: gone before its turn comes.
        rmSync(removed, { force: true });
        const said63 = await untilWritten(probe, said.loaded(LOADED_PICK_LIMIT - 1), "the second pick", secondWrites, 600000);
        const sentence = said63.find((write) => write.includes(said.loaded(LOADED_PICK_LIMIT - 1))) ?? "";
        probe.check(sentence.includes(said.couldNotLoad("b-63.json")), `the second pick's sentence does not refuse b-63.json: ${JSON.stringify(sentence)}`);
        await expectCounts(probe, 2 * LOADED_PICK_LIMIT - 1, 2 * LOADED_PICK_LIMIT - 1, "after the second pick");

        mkdirSync(join(directory, "one"), { recursive: true });
        mkdirSync(join(directory, "two"), { recursive: true });
        const twins = [join(directory, "one", "twin.json"), join(directory, "two", "twin.json")];
        writeFileSync(twins[0], patchNamed("Twin One"));
        writeFileSync(twins[1], patchNamed("Twin Two"));
        const twice = await loadAndSay(probe, twins, said.pickedTwice("twin.json"), "two files of one name");
        const twinSentence = twice.find((write) => write.includes(said.pickedTwice("twin.json"))) ?? "";
        probe.check(twinSentence === `${said.loaded(1)}; ${said.pickedTwice("twin.json")}.`, `two files of one name were said as ${JSON.stringify(twinSentence)}`);
        const shown = await soundShown(probe);
        probe.check(shown.includes("Twin One"), `the first of two files of one name was not assigned: ${shown}`);
      } finally {
        rmSync(directory, { recursive: true, force: true });
      }
    },
  },

  "load-factory": {
    title: "Next onto a factory patch, the library searched for it: the instrument's program and sends are the preset's, saved so, and it is heard",
    fixture: "missing-patch",
    query: "save-to=download",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await openTheLibrary(probe);
      await probe.pressUntil("Tab", "Search sounds or file paths", 20);
      await probe.page.keyboard.type("Reactor Wobble");
      await closeTheLibrary(probe);
      await probe.pressUntil("Shift+Tab", "Next sound, button", 40);
      const next = await probe.press("Enter", "Enter on Next sound");
      probe.check(writesOf(next).some((write) => write.startsWith("Reactor Wobble, ")), `Next did not reach Reactor Wobble: ${JSON.stringify(next.writes)}`);
      const downloaded = probe.page.waitForEvent("download", { timeout: ANSWER_MILLISECONDS });
      await probe.press("Control+s", "Control+S");
      const download = await downloaded;
      const project = JSON.parse(readFileSync(await download.path(), "utf8"));
      await probe.press("Escape", "Escape on the question");
      const instrument = project.instruments[project.tracks[0].instrument];
      probe.check(instrument.source.patch === "reactor-wobble", `the track's patch is ${JSON.stringify(instrument.source)}`);
      probe.check(instrument.midi_program === 39, `the instrument's program is ${instrument.midi_program}, not the preset's 39`);
      probe.check(JSON.stringify(instrument.send_gains) === JSON.stringify([0.14, 0.08]), `the instrument's sends are ${JSON.stringify(instrument.send_gains)}, not the preset's [0.14, 0.08]`);
      await playUntilHeard(probe, "the factory patch");
      await stopAndSilence(probe, "Space, to stop the factory patch");
    },
  },

  "load-at-the-limit": {
    heavy: true,
    title: "A kit at the limit, inspected and played in a song at the estimate's bound: the growth, the worker's memory and the page's own within their bounds, the pick's and the inspection's frames within the frame bound, the times printed; a bar more is too much; twenty Plays, and the browser and the page do not climb",
    fixture: "large-kit",
    deadlineSeconds: 900,
    async run(probe) {
      if (!roomFor(probe, LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "large-kit", 1);
      // The most beats the estimate admits, and two bars more.
      let beats = 4;
      while (kitSongEstimate(kitSong("at-the-limit", "large.evilkit", beats + 4), beats + 4, LOADED_LIMIT_BYTES) <= WORKER_BOUND_MEBIBYTES - 1) beats += 4;
      const song = kitSong("at-the-limit", "large.evilkit", beats);
      const estimate = kitSongEstimate(song, beats, LOADED_LIMIT_BYTES);
      probe.log(`    the song: ${beats} hits, ${((beats - 0.5) / 120).toFixed(2)} minutes, estimated at ${estimate.toFixed(1)} MiB`);
      const kit = made("large.evilkit", kitOfSize(LOADED_LIMIT_BYTES));
      try {
        await openSaying(probe, made("at-the-limit.evil", song), "Opened at-the-limit.evil, 1 track", "opening at-the-limit.evil");
        const before = await memories(probe);
        const loading = await measuring(probe);
        await loadAndSay(probe, [kit], said.loaded(1), "the kit at the limit", "evilkit");
        await loading.judged("the pick and the inspection of the kit at the limit");
        const inspected = await memories(probe);
        probe.log(`    the inspection's worker ${inspected.worker.toFixed(1)} MiB; the page ${before.page.toFixed(1)} MiB before the pick, ${inspected.page.toFixed(1)} after`);
        // The page never holds the file: its own memory grows by less than half of it.
        probe.check(inspected.page - before.page < LOADED_LIMIT_BYTES / MEBIBYTE / 2, `the page's memory grew by ${(inspected.page - before.page).toFixed(1)} MiB over the pick and the inspection`);

        const playing = await measuring(probe);
        await playUntilHeard(probe, "the song at the limit");
        await playing.judged("Play of the song at the limit");
        const played = await memories(probe);
        probe.log(`    Play's worker ${played.worker.toFixed(1)} MiB against its estimate of ${estimate.toFixed(1)}`);
        probe.check(played.worker <= estimate, `Play's worker reached ${played.worker.toFixed(1)} MiB, over its estimate of ${estimate.toFixed(1)}`);
        await stopAndSilence(probe, "Space, to stop the song at the limit");

        const plays = 20;
        const after = [];
        const startedAt = Date.now();
        for (let play = 1; play <= plays; play += 1) {
          await playUntilHeard(probe, `Play ${play} of ${plays}`);
          await stopAndSilence(probe, `Space, to stop Play ${play}`);
          after.push({ resident: Math.round(browserResidentKibibytes() / 1024), page: (await memories(probe)).page });
        }
        probe.log(`    ${plays} Plays in ${((Date.now() - startedAt) / 1000).toFixed(0)} s; after each, the browser and the page in MiB: ${JSON.stringify(after.map(({ resident, page }) => [resident, Math.round(page)]))}`);
        const firstPage = after[0].page;
        const lastPage = after.at(-1).page;
        probe.check(lastPage - firstPage < LOADED_LIMIT_BYTES / MEBIBYTE / 2, `the page's memory climbed by ${(lastPage - firstPage).toFixed(1)} MiB from the first Play to the last`);
        // A stopped worker's memory is given back some while after its Play, so the browser's
        // resident memory saws up and down by most of a render. A copy kept per Play makes the last
        // ten Plays' mean ten copies more than the first ten's; half of that is a climb.
        const mean = (stretch) => stretch.reduce((sum, { resident }) => sum + resident, 0) / stretch.length;
        const climbed = Math.round(mean(after.slice(plays / 2)) - mean(after.slice(0, plays / 2)));
        probe.check(climbed < (plays / 4) * LOADED_LIMIT_BYTES / MEBIBYTE, `the browser's mean climbed by ${climbed} MiB from the first ten Plays to the last ten`);

        const over = kitSong("a-bar-more", "large.evilkit", beats + 8);
        await openSaying(probe, made("a-bar-more.evil", over), "Opened a-bar-more.evil, 1 track", "opening a-bar-more.evil");
        await toTheSong(probe);
        await probe.page.keyboard.press("Space");
        await untilWritten(probe, said.tooMuchToPlay, "Play of two bars more");
        probe.check((await counts(probe)).workers === 0, "Play of two bars more started a worker");
      } finally {
        rmSync(kit, { force: true });
      }
    },
  },

  "long-release-many-tracks": {
    heavy: true,
    title: "Tracks of a one-second note on a loaded patch of fifty seconds' release: a track more than the estimate admits, and five hundred and twelve, refused at Play, no worker, the frame within its bound; the most it admits heard, the worker's peak within the estimate",
    fixture: "missing-patch",
    deadlineSeconds: 900,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const patch = longReleasePatch();
      const longRefused = (tracks) => playRefused(probe, `long-${tracks}.evil`, longReleaseSong(`long-${tracks}`, tracks), tracks, `Play of ${tracks} tracks`);
      await loadAndSay(probe, [made("long.json", patch)], said.loaded(1), "loading long.json");
      await untilNoWorker(probe, "after the load");
      const tracks = mostLongReleaseTracks(patch.length);
      // A track more first: uncharged, its tails are about a gibibyte, where five hundred and
      // twelve tracks' would be several. Admitted, it renders: the row ends there.
      if (!(await longRefused(tracks + 1))) return;
      if (!(await longRefused(512))) return;

      const song = longReleaseSong(`long-${tracks}`, tracks);
      const estimate = longReleaseEstimate(song, tracks, patch.length);
      await openSaying(probe, made(`long-${tracks}.evil`, song), `Opened long-${tracks}.evil, ${tracks} tracks`, `opening long-${tracks}.evil`);
      await playUntilHeard(probe, `the ${tracks} tracks the estimate admits`, LONG_RELEASE_HEARD_MILLISECONDS);
      const played = await memories(probe);
      probe.log(`    MEASURED: ${tracks} tracks: the worker's peak ${played.worker.toFixed(1)} MiB against its estimate of ${estimate.toFixed(1)}`);
      probe.check(played.worker <= estimate, `the ${tracks} tracks' worker reached ${played.worker.toFixed(1)} MiB, over its estimate of ${estimate.toFixed(1)}`);
      await stopAndSilence(probe, `Space, to stop the ${tracks} tracks`);
    },
  },

  "long-render-says-so": {
    title: "The most long-release tracks the estimate admits, played: some ten seconds on, one sentence says the render goes on and how many tracks are done, the transport read by I says the same, and Space stops it",
    fixture: "missing-patch",
    heavy: true,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const patch = longReleasePatch();
      await loadAndSay(probe, [made("long.json", patch)], said.loaded(1), "loading long.json");
      await untilNoWorker(probe, "after the load");
      const tracks = mostLongReleaseTracks(patch.length);
      await openSaying(probe, made(`long-${tracks}.evil`, longReleaseSong(`long-${tracks}`, tracks)), `Opened long-${tracks}.evil, ${tracks} tracks`, `opening long-${tracks}.evil`);
      await toTheSong(probe);
      const playedAt = Date.now();
      await probe.page.keyboard.press("Space");
      let writes = await untilWritten(probe, "Still rendering", "ten seconds into the render", [], 20000);
      probe.log(`    MEASURED: said ${((Date.now() - playedAt) / 1000).toFixed(1)} s after Play: ${JSON.stringify(writes)}`);
      const counts = /Still rendering, (\d+) of (\d+) tracks done\./;
      // A slow machine may truly say none are done at ten seconds, and some at a later sentence.
      for (let sentences = 1; sentences < 6 && writes.some((write) => counts.exec(write)?.[1] === "0"); sentences += 1) {
        writes = await untilWritten(probe, "Still rendering", "ten seconds later", [], 20000);
      }
      const counted = writes.map((write) => counts.exec(write)).find(Boolean);
      probe.check(Boolean(counted), `the sentence said during the render counts no tracks: ${JSON.stringify(writes)}`);
      const [, done, of] = (counted ?? [null, 0, 0]).map(Number);
      probe.check(done > 0 && done < of && of === tracks, `the sentence counts ${done} of ${of} tracks, of the song's ${tracks}`);
      const transport = await readTransport(probe, "I, while the song renders");
      probe.check(transport.playing === "rendering" && new RegExp(`rendering, (\\d+ of ${tracks} tracks done|mixing ${tracks} tracks), tempo`).test(transport.text), `I, while the song renders, reads ${transport.text}`);
      await probe.page.keyboard.press("Space");
      await untilWritten(probe, "Render stopped.", "Space, to stop the render", [], 5000);
      await untilNoWorker(probe, "after the render was stopped");
    },
  },

  "tail-from-a-route-and-a-delay": {
    heavy: true,
    title: "Tracks of a one-second note on a loaded patch whose release a route raises to eleven seconds and whose delay rings a minute: a track more than the estimate admits refused at Play, no worker, the frame within its bound; the most it admits heard, the worker's peak within the estimate",
    fixture: "missing-patch",
    deadlineSeconds: 900,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const patch = routedDelayPatch();
      await loadAndSay(probe, [made("routed.json", patch)], said.loaded(1), "loading routed.json");
      await untilNoWorker(probe, "after the load");
      const tracks = mostLongReleaseTracks(patch.length, ROUTED_TAIL, "routed.json");
      const over = tracks + 1;
      if (!(await playRefused(probe, `routed-${over}.evil`, longReleaseSong(`routed-${over}`, over, "routed.json"), over, `Play of ${over} routed tracks`))) return;

      const song = longReleaseSong(`routed-${tracks}`, tracks, "routed.json");
      const estimate = longReleaseEstimate(song, tracks, patch.length, ROUTED_TAIL);
      await openSaying(probe, made(`routed-${tracks}.evil`, song), `Opened routed-${tracks}.evil, ${tracks} tracks`, `opening routed-${tracks}.evil`);
      await playUntilHeard(probe, `the ${tracks} routed tracks the estimate admits`, LONG_DELAY_HEARD_MILLISECONDS);
      const played = await memories(probe);
      probe.log(`    MEASURED: ${tracks} routed tracks: the worker's peak ${played.worker.toFixed(1)} MiB against its estimate of ${estimate.toFixed(1)}`);
      probe.check(played.worker <= estimate, `the ${tracks} routed tracks' worker reached ${played.worker.toFixed(1)} MiB, over its estimate of ${estimate.toFixed(1)}`);
      await stopAndSilence(probe, `Space, to stop the ${tracks} routed tracks`);
    },
  },

  "kept-voices-long-release": {
    heavy: true,
    title: "One track of 128 one-second notes, each of its own pitch and velocity, on a loaded patch of fifty seconds' release, spread as far as the estimate admits: heard, the worker's peak within the estimate though no two voices are alike",
    fixture: "missing-patch",
    deadlineSeconds: 600,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const patch = longReleasePatch();
      await loadAndSay(probe, [made("long.json", patch)], said.loaded(1), "loading long.json");
      await untilNoWorker(probe, "after the load");
      let beats = 1;
      while (keptVoicesEstimate(keptVoicesSong("most", beats + 1), beats + 1, patch.length) <= WORKER_BOUND_MEBIBYTES - 1) beats += 1;
      const song = keptVoicesSong(`voices-${beats}`, beats);
      const estimate = keptVoicesEstimate(song, beats, patch.length);
      probe.log(`    the song: ${KEPT_VOICES} notes ${beats} beats apart, ${(((KEPT_VOICES - 1) * beats / 2 + 1 + LONG_RELEASE_TAIL_SECONDS) / 60).toFixed(2)} minutes, estimated at ${estimate.toFixed(1)} MiB`);
      await openSaying(probe, made(`voices-${beats}.evil`, song), `Opened voices-${beats}.evil, 1 track`, `opening voices-${beats}.evil`);
      const failure = await heardOrFailed(probe, `the ${KEPT_VOICES} voices`, KEPT_VOICES_HEARD_MILLISECONDS);
      if (!probe.check(failure === null, `the ${KEPT_VOICES} voices were not heard: ${failure}`)) return;
      const played = await memories(probe);
      probe.log(`    MEASURED: ${KEPT_VOICES} voices: the worker's peak ${played.worker.toFixed(1)} MiB against its estimate of ${estimate.toFixed(1)}`);
      probe.check(played.worker <= estimate, `the ${KEPT_VOICES} voices' worker reached ${played.worker.toFixed(1)} MiB, over its estimate of ${estimate.toFixed(1)}`);
      await stopAndSilence(probe, `Space, to stop the ${KEPT_VOICES} voices`);
    },
  },

  "long-tails-in-a-zip": {
    title: "Track stems… of tracks of a one-second note on a loaded patch of fifty seconds' release, each stem well within the worker and the stems without their tails a fiftieth of the zip's limit, but with them over it: refused before a place is asked for, in the size's sentence, the command's frame within its bound",
    fixture: "missing-patch",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const patch = longReleasePatch();
      await loadAndSay(probe, [made("long.json", patch)], said.loaded(1), "loading long.json");
      await untilNoWorker(probe, "after the load");
      const stemBytes = (seconds) => ZIP_STEM_OVERHEAD_BYTES + Math.ceil(seconds * STEM_BYTES_A_SECOND);
      const withTails = stemBytes(1 + LONG_RELEASE_TAIL_SECONDS);
      // The fewest stems whose archive, counted with no names at all, passes the limit.
      const tracks = Math.floor(ZIP_LIMIT_BYTES / withTails) + 1;
      probe.log(`    ${tracks} stems: ${((tracks * withTails) / 1048576).toFixed(0)} MiB with their tails, ${((tracks * stemBytes(1)) / 1048576).toFixed(0)} MiB without`);
      await openSaying(probe, made(`tails-${tracks}.evil`, longReleaseSong(`tails-${tracks}`, tracks)), `Opened tails-${tracks}.evil, ${tracks} tracks`, `opening tails-${tracks}.evil`);
      await expectRefusedBeforeAPlace(probe, "Track stems…", zipSentence.tooLarge("stems", ZIP_LIMIT_BYTES / 1048576), "the long tails' stems");
    },
  },

  "over-the-laid-out-work": {
    heavy: true,
    title: "One part of a hundred notes on 40,000 one-tick repeats and an event of the track's own, one over the laid-out work's ceiling: refused at Play, Render WAV… and Export MIDI… with no worker and the frame within its bound; without the event, at the ceiling, Play heard and the WAV made, each worker's peak within its estimate; and Export MIDI… made of a part at the ceiling of one send's automation a tick, which emits no MIDI event, and one note",
    fixture: "missing-patch",
    query: "save-to=private",
    deadlineSeconds: 600,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const at = { repeats: RENDER_LIMIT_EVENTS / WORK_PATTERN_NOTES };
      const over = { ...at, direct: 1 };
      probe.log(`    the work at the ceiling: ${workEvents(at)} events; over it: ${workEvents(over)}`);
      if (!(await playRefused(probe, "work-over.evil", workSong("work-over", over), 1, "Play of the work an event over the ceiling"))) return;
      if (!(await makingRefused(probe, "Render WAV…", "work-over.wav", "Render WAV… of the work an event over the ceiling"))) return;
      if (!(await makingRefused(probe, "Export MIDI…", "work-over.mid", "Export MIDI… of the work an event over the ceiling"))) return;

      await openSaying(probe, made("work-at.evil", workSong("work-at", at)), "Opened work-at.evil, 1 track", "opening work-at.evil");
      await playUntilHeard(probe, "Play of the work at the ceiling", LONG_RELEASE_HEARD_MILLISECONDS);
      await peakWithin(probe, workEstimate(at), "Play of the work at the ceiling");
      await stopAndSilence(probe, "Space, to stop the work at the ceiling");
      await untilNoWorker(probe, "after the work at the ceiling played");
      await makeToAPrivateFile(probe, "Render WAV…", "work-at.wav", madeSentence.rendered("work-at.wav"), "Render WAV… of the work at the ceiling", LONG_RELEASE_HEARD_MILLISECONDS);
      await peakWithin(probe, workEstimate(at, { wav: true }), "the WAV of the work at the ceiling");

      // A send's automation lays out as an event and is not a MIDI one, so the export at the
      // ceiling writes one note, far inside the exporter's own limits.
      const automated = JSON.parse(workSong("work-automated", { repeats: RENDER_LIMIT_EVENTS - 1, direct: 1 }).toString("utf8"));
      automated.patterns[0] = { name: "Send", length_ticks: 1, mixer_automation: [{ tick: 0, parameter: { send_gain: { bus: 0 } }, value: 0.5 }] };
      await openSaying(probe, made("work-automated.evil", Buffer.from(JSON.stringify(automated))), "Opened work-automated.evil, 1 track", "opening work-automated.evil");
      const writes = await makeToAPrivateFile(probe, "Export MIDI…", "work-automated.mid", /Exported|Could not export|Too much/, "Export MIDI… of the automation at the ceiling", LONG_RELEASE_HEARD_MILLISECONDS);
      probe.log(`    Export MIDI… of the automation at the ceiling: ${JSON.stringify(writes.slice(-1))}`);
      probe.check(writes.some((write) => madeSentence.exported("work-automated.mid").test(write)), `Export MIDI… of the automation at the ceiling was not made: ${JSON.stringify(writes.slice(-2))}`);
    },
  },

  "work-beside-a-long-song": {
    heavy: true,
    title: "A song at the estimate's minutes' limit beside a part at the laid-out work's ceiling: refused at Play by the estimate, no worker, the frame within its bound; the longest song the estimate admits beside the most work heard, the worker's peak within the estimate",
    fixture: "missing-patch",
    deadlineSeconds: 600,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      const besideTheWork = (beats) => Math.floor((RENDER_LIMIT_EVENTS - beats) / WORK_PATTERN_NOTES);
      const songBeats = mostBeatsBeside(() => 0);
      const refused = { beats: songBeats, repeats: besideTheWork(songBeats) };
      probe.log(`    a song of ${songBeats} beats, estimated alone at ${workEstimate({ beats: songBeats, repeats: 0 }).toFixed(1)} MiB, beside ${workEvents(refused) - songBeats} events of work: ${workEvents(refused)} in all, estimated at ${workEstimate(refused).toFixed(1)}`);
      if (!(await playRefused(probe, "work-beside.evil", workSong("work-beside", refused), 1, "Play of the work beside a song at the limit"))) return;

      const mostBeats = mostBeatsBeside(besideTheWork);
      const admitted = { beats: mostBeats, repeats: besideTheWork(mostBeats) };
      const estimate = workEstimate(admitted);
      probe.log(`    the most admitted: a song of ${mostBeats} beats beside ${workEvents(admitted) - mostBeats} events of work, estimated at ${estimate.toFixed(1)} MiB`);
      await openSaying(probe, made("work-most.evil", workSong("work-most", admitted)), "Opened work-most.evil, 1 track", "opening work-most.evil");
      await playUntilHeard(probe, "Play of the most work beside a song", LONG_RELEASE_HEARD_MILLISECONDS);
      await peakWithin(probe, estimate, "Play of the most work beside a song");
      await stopAndSilence(probe, "Space, to stop the most work beside a song");
    },
  },

  "load-while-busy": {
    title: "Load files… during Play's render, a save's write and a take is refused in the sentence each uses, no chooser opened; during an inspection, Save, Open…, New, Render WAV… and a second Load files… are refused in the loading sentence, and Space ends it",
    fixture: "one-track-at-the-limit",
    // The hand-over slowed, so the render is still Play's when the button is pressed.
    query: "save-to=private&hand-over-every=60",
    deadlineSeconds: 300,
    async run(probe) {
      let choosers = 0;
      const counted = () => { choosers += 1; };
      probe.page.on("filechooser", counted);
      const refusedLoad = async (sentence, label) => {
        const pressed = await probe.press("Enter", `Enter on Load files…, ${label}`);
        await untilWritten(probe, sentence, `Load files… ${label}`, writesOf(pressed));
        await wait(500);
        probe.check(choosers === 0, `Load files… ${label} opened a chooser`);
      };

      await toTheTransport(probe);
      await probe.press("Space", "Space, a long render");
      await untilPhase(probe, "rendering", "Play", 5000);
      await toLoadFiles(probe);
      await refusedLoad(madeSentence.renderingFirst, "during Play's render");
      await toTheTransport(probe);
      await probe.press("Space", "Space, stopping");
      await untilPhase(probe, "stopped", "Stop", 10000);

      await openWith(probe, "fixture=missing-patch&save-to=private&write=slow");
      probe.page.on("filechooser", counted);
      await nameTheNextPrivateFile(probe, "slow.evil");
      await enterTheEditor(probe);
      await probe.press("Control+s", "Control+S, a slow write");
      await writesFor(probe, 800);
      await toLoadFiles(probe);
      await refusedLoad(madeSentence.stillSaving("slow.evil"), "during the save's write");
      await gateWordFor(probe, "write");

      await openWith(probe, "fixture=clean&save-to=private");
      probe.page.on("filechooser", counted);
      await enterTheEditor(probe);
      await record(probe);
      await toLoadFiles(probe);
      // The button itself is refused during a take, in the words every control refused then says.
      await refusedLoad("Not while recording.", "during a take");
      probe.check((await transportPhase(probe)) === "recording", "the take did not go on");
      await stopTake(probe);
      probe.page.off("filechooser", counted);

      // The inspection held for the gate's word, which never comes: Space ends it.
      await openWith(probe, "fixture=missing-patch&save-to=private&inspection=slow");
      await expectFixture(probe, "missing-patch", 1);
      const writes = await loadFiles(probe, [made("busy.json", patchNamed("Busy"))]);
      await untilWritten(probe, said.loading, "the inspection beginning", writes);
      if (!(await untilWaitedFor(probe, "inspection", "the inspection"))) return;
      const again = await probe.press("Enter", "Enter on Load files… during the inspection");
      await untilWritten(probe, said.stillLoading, "a second Load files… during the inspection", writesOf(again));
      await nameTheNextPrivateFile(probe, "during.evil");
      const saved = await probe.press("Control+s", "Control+S during the inspection");
      await untilWritten(probe, said.stillLoading, "Save during the inspection", writesOf(saved));
      for (const item of ["Open…", "New", "Render WAV…"]) {
        await projectMenu(probe, item);
        const pressed = await probe.press("Enter", `Enter on ${item} during the inspection`);
        await untilWritten(probe, said.stillLoading, `${item} during the inspection`, writesOf(pressed));
      }
      await toTheSong(probe);
      probe.check((await counts(probe)).workers === 1, "the inspection's worker was not running when Space was pressed");
      const cancelled = await probe.press("Space", "Space during the inspection");
      await untilWritten(probe, said.cancelled, "Space during the inspection", writesOf(cancelled));
      await untilNoWorker(probe, "after Space");
      await expectCounts(probe, 0, 0, "after Space");
    },
  },

  "export-midi-with-a-loaded-patch": {
    title: "Export MIDI of a muted track on a loaded patch: refused before the load in the missing sentence, and after it the native export's bytes",
    fixture: "missing-patch-muted",
    query: "save-to=download",
    async run(probe) {
      await expectFixture(probe, "missing-patch-muted", 2);
      const before = await makeFromTheMenu(probe, "Export MIDI…");
      await untilWritten(probe, "missing.json is not among the files given", "Export MIDI before the load", writesOf(before));
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      const downloaded = await makeByDownload(probe, "Export MIDI…");
      const expected = readFileSync(MUTED_PATCH_EXPORT);
      probe.check(downloaded.bytes.equals(expected), `the export is ${downloaded.bytes.length} bytes and not the native export's ${expected.length}`);
    },
  },

  "zip-with-a-loaded-kit": {
    title: "Track stems… of a drum track on a loaded kit: refused before the load in the missing sentence; after it one entry, a WAV whose header reads back, of the kit's sound",
    fixture: "large-kit",
    query: "save-to=download",
    async run(probe) {
      await expectFixture(probe, "large-kit", 1);
      const before = await zipCommand(probe, "Track stems…");
      await untilWritten(probe, "large.evilkit is not among the files given", "Track stems… before the load", writesOf(before), 60000);
      await loadAndSay(probe, [made("large.evilkit", DRUMS)], said.loaded(1), "loading large.evilkit", "evilkit");
      const zipped = await zipByDownload(probe, "Track stems…", zipSentence.downloading("Stems.zip", 1), "the stems of the loaded kit");
      const zip = readZip(zipped.bytes);
      probe.check(!zip.problem, `the stems' zip is not whole: ${zip.problem}`);
      if (zip.problem) return;
      probe.check(zip.entries.length === 1, `the stems' zip holds ${zip.entries.length} entries, not one`);
      const [entry] = zip.entries;
      const problem = wavProblem(entry);
      probe.check(problem === null, `the kit's stem: ${problem}`);
      if (problem) return;
      let loudest = 0;
      for (let at = 44; at + 1 < entry.data.length; at += 2) loudest = Math.max(loudest, Math.abs(entry.data.readInt16LE(at)));
      probe.log(`    ${entry.name}: ${entry.size} bytes, its loudest sample ${loudest}`);
      probe.check(loudest > 1000, `the kit's stem is silent: its loudest sample is ${loudest}`);
    },
  },

  "export-midi-beside-loaded-kits": {
    title: "Export MIDI… of two drum tracks on two kits: made before the kits are loaded, and made again once both are loaded at the limit, the same bytes; the export never reads a kit, so loading them neither refuses it nor changes it",
    fixture: "large-kit",
    query: "save-to=private",
    deadlineSeconds: 240,
    async run(probe) {
      if (!roomFor(probe, LOADED_LIMIT_BYTES)) return;
      await expectFixture(probe, "large-kit", 1);
      const first = made("first.evilkit", kitOfSize(LOADED_LIMIT_BYTES));
      const second = join(SOUNDS, "second.evilkit");
      rmSync(second, { force: true });
      linkSync(first, second);
      const exported = async (name, label) => {
        await nameTheNextPrivateFile(probe, name);
        const pressed = await makeFromTheMenu(probe, "Export MIDI…");
        const ended = new RegExp(`${madeSentence.exported(name).source}|${madeSentence.tooMuch.replace(".", "\\.")}`);
        const writes = await untilMatched(probe, ended, label, writesOf(pressed));
        probe.check(!saidIn(writes, madeSentence.tooMuch), `${label} was refused: ${JSON.stringify(writes.slice(-3))}`);
        return privateBytes(probe, name);
      };
      try {
        await openSaying(probe, made("two-kits.evil", twoKits()), "Opened two-kits.evil, 2 tracks", "opening two-kits.evil");
        const before = await exported("before.mid", "Export MIDI… before the kits are loaded");
        const loading = await loadFiles(probe, [first, second], "evilkit");
        await untilMatched(probe, /Loaded 2 user instrument\(s\)/, "loading two kits at the limit", loading, HEARD_MILLISECONDS);
        await expectCounts(probe, 2, 2, "after the two kits");
        const after = await exported("after.mid", "Export MIDI… beside the two loaded kits");
        probe.check(before !== null && after !== null && before.equals(after), `the export beside the loaded kits (${after?.length} bytes) is not the one before them (${before?.length} bytes)`);
      } finally {
        rmSync(first, { force: true });
        rmSync(second, { force: true });
      }
    },
  },

  "section-past-a-changed-file": {
    title: "A loaded file only a track after the repeated section plays, removed from the disk: Play of the section is heard and says no failure; Play of the whole song fails naming the file",
    fixture: "missing-patch",
    deadlineSeconds: 180,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await openSaying(probe, made("later.evil", aTrackAfterTheSection()), "Opened later.evil, 2 tracks", "opening later.evil");
      // The later track selected, so the load serves it and changes no other.
      await trackSaid(probe, "ArrowDown", "Down, to the later track");
      const later = made("later.json", LEAD);
      await loadAndSay(probe, [later], said.loaded(1), "loading later.json");
      rmSync(later, { force: true });
      await setTransportBox(probe, "Start bar", "1");
      await setTransportBox(probe, "Loop end bar", "3");
      await probe.pressUntil("Tab", "Repeat section");
      await probe.press("Space", "Space on Repeat section, on");
      await toTheSong(probe);
      await probe.read();
      await playUntilHeard(probe, "the section before the later track");
      const written = await writesFor(probe, 500);
      probe.check(!written.some((write) => write.includes(COULD_NOT_RENDER)), `the section failed over a file only a later track plays: ${JSON.stringify(written.slice(-3))}`);
      await stopAndSilence(probe, "Space, to stop the section");
      await probe.pressUntil("Shift+Tab", "Repeat section");
      await probe.press("Space", "Space on Repeat section, off");
      await playFails(probe, said.changed("later.json"), "Play of the whole song");
    },
  },

  "zip-forget-while-it-begins": {
    title: "A loaded kit forgotten while Track stems… waits for its store to open, after its request was taken: the zip is made of the kit, one entry whose WAV header reads back and sounds",
    fixture: "large-kit",
    query: "save-to=download&zip-begin=held",
    deadlineSeconds: 180,
    async run(probe) {
      await expectFixture(probe, "large-kit", 1);
      await loadAndSay(probe, [made("large.evilkit", DRUMS)], said.loaded(1), "loading large.evilkit", "evilkit");
      const downloaded = probe.page.waitForEvent("download", { timeout: 60000 }).catch(() => null);
      const pressed = await zipCommand(probe, "Track stems…");
      if (!(await untilWaitedFor(probe, "begin", "the zip's store"))) return;
      await forgetInTheLibrary(probe, "Fixture");
      // The page lets the file go: the zip's request already holds it.
      await expectCounts(probe, 0, 0, "forgotten while the zip begins");
      await gateWordFor(probe, "begin");
      const ended = new RegExp(`${zipSentence.downloading("Stems.zip", 1)}|could not be read`);
      const writes = await untilMatched(probe, ended, "the zip over a forgotten kit", writesOf(pressed), 60000);
      if (!probe.check(saidIn(writes, zipSentence.downloading("Stems.zip", 1)), `the zip over a forgotten kit was not made: ${JSON.stringify(writes.slice(-3))}`)) return;
      const download = await downloaded;
      if (!probe.check(download !== null, "the zip over a forgotten kit was said but never downloaded")) return;
      const zip = readZip(readFileSync(await download.path()));
      await download.delete();
      if (!probe.check(!zip.problem && zip.entries.length === 1, `the zip over a forgotten kit is not one whole entry: ${zip.problem ?? `${zip.entries.length} entries`}`)) return;
      const [entry] = zip.entries;
      const problem = wavProblem(entry);
      if (!probe.check(problem === null, `the forgotten kit's stem: ${problem}`)) return;
      let loudest = 0;
      for (let at = 44; at + 1 < entry.data.length; at += 2) loudest = Math.max(loudest, Math.abs(entry.data.readInt16LE(at)));
      probe.check(loudest > 1000, `the forgotten kit's stem is silent: its loudest sample is ${loudest}`);
      await untilNoWorker(probe, "after the zip");
      probe.check((await counts(probe)).loaded === 0, "the forgotten kit is listed again");
    },
  },

  "cycle-past-two-references": {
    title: "Two tracks naming a/lead.json and b/lead.json, with lead.json and bass.json loaded: Next and Previous from the first come round to where they began, the lead and the bass each reached once a turn, the lead listed once",
    fixture: "missing-patch",
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await openSaying(probe, made("aliases.evil", projectNaming("aliases", ["a/lead.json", "b/lead.json"])), "Opened aliases.evil, 2 tracks", "opening aliases.evil");
      await loadAndSay(probe, [made("lead.json", patchNamed("Aliased Lead")), made("bass.json", patchNamed("Loaded Bass"))], said.loaded(2), "loading lead.json and bass.json");
      await trackSaid(probe, "ArrowUp", "Up, to the first track");
      for (const button of ["Next sound", "Previous sound"]) {
        const names = await aTurn(probe, button, 200);
        for (const loaded of ["Aliased Lead", "Loaded Bass"]) {
          const times = names.filter((name) => name === loaded).length;
          probe.check(times === 1, `${button} reached ${loaded} ${times} times a turn, not once: ${JSON.stringify(names)}`);
        }
      }
    },
  },

  "forget-while-a-file-waits": {
    title: "A loaded file forgotten while Render WAV… waits for its place, which will send it: the WAV is made of it once the place is given, its header read back, and the file let go after",
    fixture: "missing-patch",
    query: "save-to=private&place=slow",
    deadlineSeconds: 180,
    async run(probe) {
      await expectFixture(probe, "missing-patch", 1);
      await loadAndSay(probe, [made("missing.json", LEAD)], said.loaded(1), "loading missing.json");
      await nameTheNextPrivateFile(probe, "waits.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWaitedFor(probe, "place", "Render WAV…'s place");
      await forgetInTheLibrary(probe, "Lead");
      await gateWordFor(probe, "place");
      await untilMatched(probe, madeSentence.rendered("waits.wav"), "the WAV over a forgotten file", writesOf(pressed), 60000);
      const bytes = await privateBytes(probe, "waits.wav");
      const problem = bytes === null ? "there is no waits.wav" : wavProblem({ name: "waits.wav", data: bytes, size: bytes.length });
      probe.check(problem === null, `the WAV: ${problem}`);
      const until = Date.now() + 5000;
      while ((await counts(probe)).held !== 0 && Date.now() < until) await wait(50);
      await expectCounts(probe, 0, 0, "after the WAV");
    },
  },
});

export const SOUNDS_ROWS = ROWS;
