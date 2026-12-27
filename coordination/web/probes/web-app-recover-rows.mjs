// The recover group's rows: Recover rhythm from WAV in the browser, whose recording is picked and
// held, never read by the application, drafted in a render worker of its own that reads the file
// itself, and adopted as a document never saved. Each runs in a fresh page of the gate's bundle,
// judged by what the page writes, what the gate's bundle publishes on the canvas — the workers
// running, the files held, the application's wasm memory and the bytes the worker's read said —
// the frames the tap times, and the browser's resident memory by /proc. A recording the row makes
// is a `Blob` made by the row's own script in the page and given to the pick waiting through
// `midiEvilGateGiveFile`, never by the application. web-app-probe.mjs runs them.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { isDeepStrictEqual } from "node:util";

import {
  ANSWER_MILLISECONDS, answerNo, answerYes, edit, expectQuestion, fixturePath, gateWord, inTheEditor,
  nameTheNextPrivateFile, privateText, projectMenu, published, save, saidIn, sentence as files,
  untilWritten, wait, writesFor, writesOf,
} from "./web-app-files-rows.mjs";
import { record, stopTake } from "./web-app-midi-rows.mjs";
import { FRAME_BOUND_MILLISECONDS } from "./web-app-playing-rows.mjs";
import { counted, plain } from "./web-app-rows.mjs";
import { browserResidentKibibytes } from "./web-app-worker-rows.mjs";

const probes = dirname(fileURLToPath(import.meta.url));
const repository = join(probes, "..", "..", "..");
const PULSE = join(repository, "wasm-tests", "fixtures", "pulse.wav");
// The desktop's draft of pulse.wav at 120 beats per minute and a sixteenth's grid.
const PULSE_DRAFT = JSON.parse(readFileSync(join(repository, "wasm-tests", "fixtures", "expected", "pulse-draft.json"), "utf8"));
// The limits, as crates/midi-evil/src/files_elsewhere.rs holds them.
const RECOVER_LIMIT_BYTES = 64 * 1048576;
const MEBIBYTE = 1048576;
// What a draft at the limit may grow the browser's resident memory by, at its peak.
const RESIDENT_BOUND_MEBIBYTES = 1024;
// The frame that reads a draft's answer and the frame that adopts it, each within this.
const ANSWER_FRAME_BOUND_MILLISECONDS = 500;
// The most the application's own wasm memory may grow by over a draft whose project is small.
const APPLICATION_MEMORY_MARGIN_MEBIBYTES = 1;
// How long a draft at the limit may take before the row gives up on it; the time is printed.
const DRAFT_AT_THE_LIMIT_MILLISECONDS = 120000;
// The gate's shrunk limits for the worker's refusals: two minutes at 48 kHz, and a project's text
// of 4,096 bytes.
const SHRUNK_FRAMES = 2 * 60 * 48000;
const SHRUNK_TEXT_BYTES = 4096;

// The sentences crates/midi-evil/src/speech/recovery.rs, speech/files.rs and app/files.rs say.
const said = {
  windowOpen: "The Recover rhythm from WAV window is open; Tab reaches it.",
  chose: (name) => `Chose ${name}.`,
  nothingChosen: "Nothing chosen.",
  analyzing: "Analyzing the audio and creating the draft…",
  created: (notes, beatsPerMinute) => `Draft created: ${counted(notes, "note")} at ${beatsPerMinute} beats per minute; Open recovered draft opens it.`,
  createdAny: "Draft created: ",
  couldNotCreate: "Could not create the draft: ",
  cancelled: "Draft cancelled.",
  stillDrafting: "Creating the draft; cancel it or wait for it to finish.",
  notAWav: (name) => `Could not recover a rhythm from ${name}: it is not a .wav file.`,
  tooLarge: (name) => `Could not recover a rhythm from ${name}: it is larger than the browser recovers from (${RECOVER_LIMIT_BYTES / MEBIBYTE} MiB).`,
  changed: (name) => `Could not create the draft: ${name} has changed or cannot be read; choose it again.`,
  notReadInTime: (name) => `Could not create the draft: ${name} was not read in time.`,
  tooLong: (name, minutes) => `Could not create the draft: ${name} is longer than the browser recovers from (${minutes} minutes at its rate).`,
  textTooLarge: (mebibytes) => `Could not create the draft: it is larger than the browser opens (${mebibytes} MiB).`,
  opened: (name) => `Opened ${name}, 1 track.`,
  renderingFirst: "Rendering; stop it first.",
  recordingFirst: "Recording; stop the take first.",
};

// The window's controls, by the names they are reached by; the title bar is not one where windows
// are not moved.
const WINDOW_STOPS = ["Close window", "Choose WAV…", "Detect tempo automatically", "Draft tempo in beats per minute", "Quantize grid", "Create draft", "Cancel", "Open recovered draft"];

function pageNow(probe) {
  return probe.page.evaluate(() => performance.now());
}

// The control's name, the current element's text up to its first comma.
function stopName(current) {
  return plain(current).split(",")[0];
}

// Project › Recover rhythm from WAV…, and the window it opens.
async function openTheWindow(probe) {
  await projectMenu(probe, "Recover rhythm from WAV…");
  const pressed = await probe.press("Enter", "Enter on Recover rhythm from WAV…");
  return untilWritten(probe, said.windowOpen, "opening the window", writesOf(pressed));
}

// Tab to the control `name`, unless the focus is on it already; Shift+Tab to a control of the
// window before the one with the focus, rather than round every stop of the editor.
function toControl(probe, name) {
  const current = stopName(probe.last.current);
  if (inTheEditor(probe) && current === name) return probe.last;
  const [from, to] = [WINDOW_STOPS.indexOf(current), WINDOW_STOPS.indexOf(name)];
  if (inTheEditor(probe) && from >= 0 && to >= 0 && to < from) {
    return probe.pressUntil("Shift+Tab", `${name},`, WINDOW_STOPS.length + 2);
  }
  return probe.pressUntil("Tab", `${name},`, 90);
}

// Back into the editor at its first stop, as the next Tab would come round into it in a browser
// with a window around the page.
async function comeRoundIntoTheEditor(probe) {
  await probe.page.evaluate(() => document.getElementById("midi-evil-enter-first").focus());
  await probe.settle();
  const state = await probe.read();
  probe.describe("coming round into the editor", state);
  return state;
}

// The window's stops, read by Tab from its close button for as long as Tab stays in it.
async function windowStops(probe) {
  await toControl(probe, "Close window");
  const stops = ["Close window"];
  for (let count = 0; count < WINDOW_STOPS.length; count += 1) {
    const state = await probe.press("Tab");
    const name = stopName(state.current);
    if (!inTheEditor(probe) || !WINDOW_STOPS.includes(name) || stops.includes(name)) break;
    stops.push(name);
  }
  // The window's last stop is the editor's: the Tab past it leaves the page's editor.
  if (!inTheEditor(probe)) await comeRoundIntoTheEditor(probe);
  probe.log(`    the window's stops: ${stops.join(" · ")}`);
  return stops;
}

// Choose WAV… pressed: the chooser it opens, and what was written.
async function beginChoosing(probe) {
  await toControl(probe, "Choose WAV…");
  const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
  const pressed = await probe.press("Enter", "Enter on Choose WAV…");
  return { chooser: await chooser, writes: writesOf(pressed) };
}

// A file from the disk given through the browser's own chooser.
async function chooseFile(probe, path, name) {
  const { chooser, writes } = await beginChoosing(probe);
  const accept = await (await chooser.element()).evaluate((input) => input.accept);
  probe.check(accept === ".wav", `the recording's chooser accepts ${JSON.stringify(accept)}, not .wav`);
  await chooser.setFiles(path);
  return untilWritten(probe, said.chose(name), `choosing ${name}`, writes);
}

// The channels and the bits a sample of a WAV the row's script makes: clicks are always sixteen-bit
// stereo.
function shapeOf(recording) {
  if (recording.kind === "clicks") return { channels: 2, bits: 16 };
  return { channels: recording.channels ?? 1, bits: recording.bits ?? 16 };
}

// A recording the row's script makes in the page, given to the pick waiting; `expected` is what
// the page then says. A WAV made is read back from its own header, which must name the shape it
// was made in and hold the samples written, and be within a frame of the bytes asked for: what
// was written, and what was made.
async function giveRecording(probe, recording, expected = said.chose(recording.name)) {
  const { writes } = await beginChoosing(probe);
  const shape = shapeOf(recording);
  const made = await probe.page.evaluate(makeAndGive, { ...recording, ...shape });
  probe.check(made.given, `no pick was waiting for ${recording.name}`);
  if (made.channels !== undefined) {
    const blockAlign = (shape.channels * shape.bits) / 8;
    made.frames = made.dataBytes / blockAlign;
    probe.log(`    ${recording.name}: made ${made.size} bytes, its header ${made.channels} channels of ${made.bits} bits, ${made.dataBytes} bytes of data, ${made.frames} frames`);
    probe.check(made.channels === shape.channels && made.bits === shape.bits, `${recording.name}: its header names ${made.channels} channels of ${made.bits} bits, not ${shape.channels} of ${shape.bits}`);
    if (recording.claimedFrames === undefined) probe.check(made.dataBytes === made.samplesBytes, `${recording.name}: its header claims ${made.dataBytes} bytes of data, not the ${made.samplesBytes} written`);
    if (recording.bytes !== undefined) probe.check(made.size <= recording.bytes && made.size > recording.bytes - blockAlign, `${recording.name}: made ${made.size} bytes, not within a frame of ${recording.bytes}`);
  }
  return { writes: await untilWritten(probe, expected, `giving ${recording.name}`, writes), made };
}

// Run in the page: a WAV, or bytes that are none, as a `Blob`, given to the pick waiting by the
// gate's stand-in. `kind` is `noise` (random samples, of `frames` or as many as `bytes` holds),
// `clicks` (sixteen-bit stereo, a decaying click every half second, as many frames as `bytes`
// holds), `bytes` (the bytes given) or `not-a-wav` (random bytes); `claimedFrames` makes the
// header claim more than the file holds, `extensible` writes the extensible format's header, and
// `size` is the size the pick says, when it is not the file's own. `channels` and `bits` are as
// `shapeOf` gives them. Answers whether a pick took the file, its size and, for a WAV, what its
// header names and how many bytes of samples follow it.
function makeAndGive(recording) {
  const { kind, name, size, rate = 48000, bits, channels, extensible = false } = recording;
  const random = (length) => {
    const bytes = new Uint8Array(length);
    for (let start = 0; start < length; start += 65536) crypto.getRandomValues(bytes.subarray(start, Math.min(start + 65536, length)));
    return bytes;
  };
  const header = (frames, claimedFrames = frames) => {
    const blockAlign = (channels * bits) / 8;
    const formatSize = extensible ? 40 : 16;
    const buffer = new ArrayBuffer(20 + formatSize + 8);
    const view = new DataView(buffer);
    const text = (at, letters) => [...letters].forEach((letter, index) => view.setUint8(at + index, letter.charCodeAt(0)));
    const dataBytes = claimedFrames * blockAlign;
    text(0, "RIFF");
    view.setUint32(4, 4 + 8 + formatSize + 8 + dataBytes, true);
    text(8, "WAVE");
    text(12, "fmt ");
    view.setUint32(16, formatSize, true);
    view.setUint16(20, extensible ? 0xfffe : 1, true);
    view.setUint16(22, channels, true);
    view.setUint32(24, rate, true);
    view.setUint32(28, rate * blockAlign, true);
    view.setUint16(32, blockAlign, true);
    view.setUint16(34, bits, true);
    if (extensible) {
      view.setUint16(36, 22, true);
      view.setUint16(38, bits, true);
      view.setUint32(40, channels === 2 ? 3 : 4, true);
      // The PCM sub-format's GUID.
      [1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71].forEach((byte, index) => view.setUint8(44 + index, byte));
    }
    text(20 + formatSize, "data");
    view.setUint32(24 + formatSize, dataBytes, true);
    return new Uint8Array(buffer);
  };
  const headerBytes = 20 + (extensible ? 40 : 16) + 8;
  const blockAlign = (channels * bits) / 8;
  let parts;
  if (kind === "noise") {
    const frames = recording.frames ?? Math.floor((recording.bytes - headerBytes) / blockAlign);
    const claimed = recording.claimedFrames ?? frames;
    parts = [header(frames, claimed), random(frames * blockAlign)];
  } else if (kind === "clicks") {
    const frames = Math.floor((recording.bytes - headerBytes) / blockAlign);
    const samples = new Int16Array(frames * 2);
    const click = rate / 100;
    for (let start = 0; start < frames; start += rate / 2) {
      for (let offset = 0; offset < click && start + offset < frames; offset += 1) {
        const value = Math.round(20000 * Math.exp(-offset / (click / 4)) * Math.sin((offset * 1000 * 2 * Math.PI) / rate));
        samples[(start + offset) * 2] = value;
        samples[(start + offset) * 2 + 1] = value;
      }
    }
    parts = [header(frames), new Uint8Array(samples.buffer)];
  } else if (kind === "bytes") {
    parts = [new Uint8Array(recording.bytes)];
  } else {
    parts = [random(recording.bytes)];
  }
  const blob = new Blob(parts);
  const made = { size: blob.size };
  if (kind === "noise" || kind === "clicks") {
    const view = new DataView(parts[0].buffer);
    made.channels = view.getUint16(22, true);
    made.bits = view.getUint16(34, true);
    made.dataBytes = view.getUint32(24 + view.getUint32(16, true), true);
    made.samplesBytes = parts[1].length;
  }
  made.given = window.midiEvilGateGiveFile(blob, name, size ?? null);
  return made;
}

// Whether a check box's description reads checked: "not checked" and "unchecked" hold "checked"
// too.
function isChecked(description) {
  const text = plain(description);
  return !/not checked|unchecked/.test(text) && /checked/.test(text);
}

// Detect tempo automatically switched to `wanted`.
async function detectTempo(probe, wanted) {
  const box = await toControl(probe, "Detect tempo automatically");
  if (isChecked(box.current) !== wanted) {
    const toggled = await probe.press("Space", "Space on Detect tempo automatically");
    probe.check(isChecked(toggled.current) === wanted, `the checkbox reads ${toggled.current}, not ${wanted ? "checked" : "not checked"}`);
  }
}

// Create draft pressed: when, by the page's clock, and what was written.
async function create(probe) {
  await toControl(probe, "Create draft");
  const began = await pageNow(probe);
  const pressed = await probe.press("Enter", "Enter on Create draft");
  const writes = writesOf(pressed);
  probe.check(saidIn(writes, said.analyzing), `Create draft said ${JSON.stringify(writes)}, not ${JSON.stringify(said.analyzing)}`);
  return { began, writes };
}

// Created and drafted: every write until `ended` was said.
function untilDrafted(probe, ended, writes, label, milliseconds = 30000) {
  return untilWritten(probe, ended, label, writes, milliseconds);
}

// The frames from `began` to `ended`: none over the bound but the one that reads the answer, and
// that one within its own.
async function expectDraftFrames(probe, began, ended, label) {
  const over = await probe.page.evaluate(([from, to, milliseconds]) => window.midiEvilAudio.framesOver(milliseconds, from, to), [began, ended, FRAME_BOUND_MILLISECONDS]);
  probe.log(`    ${label}: frames over ${FRAME_BOUND_MILLISECONDS} ms from Create draft to its answer: ${over.length ? JSON.stringify(over) : "none"}`);
  probe.check(over.length <= 1, `${label}: ${over.length} frames over ${FRAME_BOUND_MILLISECONDS} ms while it was drafted: ${JSON.stringify(over)}`);
  const longest = Math.max(0, ...over.map((frame) => Math.max(frame.ran, frame.stamped)));
  probe.check(longest <= ANSWER_FRAME_BOUND_MILLISECONDS, `${label}: the frame that read the answer took ${longest} ms`);
}

// Open recovered draft pressed, and what was written.
async function adopt(probe) {
  await toControl(probe, "Open recovered draft");
  return writesOf(await probe.press("Enter", "Enter on Open recovered draft"));
}

// The document saved to the private file `name`, and its project as JSON.
async function savedProject(probe, name) {
  await nameTheNextPrivateFile(probe, name);
  const saved = await save(probe);
  await untilWritten(probe, files.saved(name), `saving ${name}`, writesOf(saved));
  const text = await privateText(probe, name);
  return text === null ? null : JSON.parse(text);
}

async function untilNoWorker(probe, label, milliseconds = 5000) {
  const until = Date.now() + milliseconds;
  let live = (await published(probe)).liveWorkers;
  while (live !== "0" && Date.now() < until) {
    await wait(30);
    live = (await published(probe)).liveWorkers;
  }
  probe.check(live === "0", `${label}: ${live} workers are left running`);
}

async function untilPhase(probe, wanted, milliseconds = 30000) {
  const until = Date.now() + milliseconds;
  let phase = (await published(probe)).transportPhase;
  while (phase !== wanted && Date.now() < until) {
    await wait(30);
    phase = (await published(probe)).transportPhase;
  }
  probe.check(phase === wanted, `the transport's phase reads ${phase}, not ${wanted}`);
  return phase === wanted;
}

// Play pressed, heard to play, and stopped.
async function playsAndStops(probe, label) {
  await toControl(probe, "Play");
  await probe.press("Enter", `Enter on Play, ${label}`);
  if (await untilPhase(probe, "playing")) {
    await probe.press("Enter", `Enter on Stop, ${label}`);
    await untilPhase(probe, "stopped", 3000);
  }
}

// The page again, fresh, with `query` and any control's setting.
function reopen(probe, query) {
  const parts = [query, probe.settings.gateQuery].filter(Boolean);
  return probe.open(`${probe.settings.gateUrl}?${parts.join("&")}`);
}

// The pulse drafted at 120 and a sixteenth's grid, from the open window: every write.
async function draftThePulse(probe) {
  await chooseFile(probe, PULSE, "pulse.wav");
  await detectTempo(probe, false);
  const { writes } = await create(probe);
  return untilDrafted(probe, said.created(PULSE_DRAFT.note_count, "120.0"), writes, "drafting pulse.wav");
}

const pulseBytes = () => [...readFileSync(PULSE)];

const ROWS = {
  "recover-pulse": {
    title: "pulse.wav chosen through the browser's chooser and drafted at 120 and 1/16: the sentences; the frames; Open recovered draft adopts it unsaved, the page asks before it is left, it is the desktop's draft when saved, and it plays",
    fixture: "clean",
    query: "save-to=private",
    deadlineSeconds: 120,
    async run(probe) {
      await openTheWindow(probe);
      const stops = await windowStops(probe);
      probe.check(!stops.includes("Create draft"), "Create draft is reached with nothing chosen");
      await chooseFile(probe, PULSE, "pulse.wav");
      probe.check((await published(probe)).heldFiles === "1", "the recording chosen is not the one file held");
      await detectTempo(probe, false);
      const { began, writes } = await create(probe);
      const drafted = await untilDrafted(probe, said.created(PULSE_DRAFT.note_count, "120.0"), writes, "drafting pulse.wav");
      await expectDraftFrames(probe, began, await pageNow(probe), "pulse.wav");
      probe.check(drafted.filter((write) => write.includes(said.createdAny)).length === 1, `the draft was said more than once: ${JSON.stringify(drafted)}`);
      await untilNoWorker(probe, "after the draft");
      const { heldFiles, readBytes } = await published(probe);
      probe.check(heldFiles === "1", `${heldFiles} files are held once the draft is made, not the recording alone`);
      const size = readFileSync(PULSE).length;
      probe.check(readBytes === String(size), `the worker's read said ${readBytes} bytes of pulse.wav's ${size}`);
      probe.check(!(await probe.read()).unsaved, "the draft made, not yet opened, marked the document unsaved");
      probe.check(!(await probe.pageAnswersUnsaved()), "a draft made and not opened asks before the page is left");
      const adopted = await untilWritten(probe, said.opened(PULSE_DRAFT.project.name), "Open recovered draft", await adopt(probe));
      probe.check(!saidIn(adopted, files.discardQuestion), "adopting over saved work asked");
      const state = await probe.read();
      probe.check(state.unsaved, "the adopted draft is not unsaved");
      probe.check(await probe.pageAnswersUnsaved(), "the adopted draft does not ask before the page is left");
      const project = await savedProject(probe, `${PULSE_DRAFT.project.name}.evil`);
      probe.check(isDeepStrictEqual(project, PULSE_DRAFT.project), `the saved draft is not the desktop's: ${JSON.stringify(project)?.slice(0, 300)}`);
      await playsAndStops(probe, "the adopted draft");
    },
  },

  "recover-detects-tempo": {
    title: "pulse.wav drafted with the tempo detected: the sentence's figures are the desktop's first tempo candidate's, and the adopted project is at that tempo",
    fixture: "clean",
    query: "save-to=private",
    deadlineSeconds: 90,
    async run(probe) {
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      await detectTempo(probe, true);
      const { writes } = await create(probe);
      const detected = PULSE_DRAFT.tempo_candidates[0].bpm;
      const drafted = await untilDrafted(probe, said.createdAny, writes, "drafting pulse.wav, its tempo detected");
      const sentence = drafted.find((write) => write.includes(said.createdAny)) ?? "";
      probe.log(`    the page said: ${sentence}`);
      const found = /Draft created: (\d+) notes? at ([\d.]+) beats per minute/.exec(sentence);
      probe.check(found?.[2] === detected.toFixed(1), `the draft's tempo is ${found?.[2]}, not the desktop's first candidate's ${detected.toFixed(1)}`);
      await untilWritten(probe, said.opened(PULSE_DRAFT.project.name), "Open recovered draft", await adopt(probe));
      const project = await savedProject(probe, `${PULSE_DRAFT.project.name}.evil`);
      // The draft's project keeps its tempo to the hundred-thousandth, as the desktop's does.
      probe.check(Math.abs(project?.tempo_bpm - detected) < 0.00001, `the adopted project's tempo is ${project?.tempo_bpm}, not ${detected}`);
      const notes = project?.tracks?.reduce((sum, track) => sum + track.notes.length, 0);
      probe.check(String(notes) === found?.[1], `the adopted project holds ${notes} notes; the sentence said ${found?.[1]}`);
    },
  },

  "recover-asks-before-adopting": {
    title: "with an unsaved document: Open recovered draft asks; No keeps it and gives focus back to the button; Yes adopts the draft; a draft's answer arriving while New's question is open is said after the question closes",
    fixture: "clean",
    query: "draft-read=slow",
    deadlineSeconds: 120,
    async run(probe) {
      await edit(probe, "an edit before the window");
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      await detectTempo(probe, false);
      const { writes } = await create(probe);
      // The draft is begun, and New asked over the edit before the slow read lets it answer.
      await projectMenu(probe, "New");
      const asked = writesOf(await probe.press("Enter", "Enter on New, during the draft"));
      await expectQuestion(probe, asked, files.discardQuestion, "New during a draft");
      await untilNoWorker(probe, "the draft while New's question is open", 30000);
      const meanwhile = [...writes, ...asked, ...(await writesFor(probe, 500))];
      probe.check(!saidIn(meanwhile, said.createdAny), `the draft's answer was said while the question was open: ${JSON.stringify(meanwhile)}`);
      const kept = writesOf(await answerNo(probe, "New's question"));
      await untilWritten(probe, said.created(PULSE_DRAFT.note_count, "120.0"), "the draft's answer once the question closed", kept);
      probe.check((await probe.read()).unsaved, "No to New's question lost the edit");
      const first = await adopt(probe);
      await expectQuestion(probe, first, files.discardQuestion, "Open recovered draft over an edit");
      const no = writesOf(await answerNo(probe, "Open recovered draft's question"));
      await untilWritten(probe, files.keptNothingOpened, "No to Open recovered draft", no);
      probe.check((await probe.read()).unsaved, "No to Open recovered draft lost the edit");
      // Focus comes back to the window's button that asked, the frame after the answer's sentence.
      await probe.settle();
      await probe.expectFocus("Open recovered draft, button");
      const second = await adopt(probe);
      await expectQuestion(probe, second, files.discardQuestion, "Open recovered draft again");
      const yes = writesOf(await answerYes(probe, "Open recovered draft's question"));
      await untilWritten(probe, `${files.discarded}${said.opened(PULSE_DRAFT.project.name)}`, "Yes to Open recovered draft", yes);
      probe.check((await probe.read()).unsaved, "the adopted draft is not unsaved");
    },
  },

  "recover-refused-when-picked": {
    title: "a file over the bytes and take.mp3 each refused in its sentence, the recording and draft from before still there and still opened; TAKE.WAV accepted; a recording chosen over unsaved work asks nothing",
    fixture: "clean",
    deadlineSeconds: 120,
    async run(probe) {
      await openTheWindow(probe);
      await draftThePulse(probe);
      await giveRecording(probe, { kind: "noise", name: "over.wav", bytes: RECOVER_LIMIT_BYTES + 1, bits: 8 }, said.tooLarge("over.wav"));
      await giveRecording(probe, { kind: "bytes", name: "take.mp3", bytes: pulseBytes() }, said.notAWav("take.mp3"));
      probe.check((await published(probe)).heldFiles === "1", "a refused recording is still held, or the one before was let go");
      const stops = await windowStops(probe);
      probe.check(stops.includes("Open recovered draft"), "the draft from before was dropped by a refused recording");
      await untilWritten(probe, said.opened(PULSE_DRAFT.project.name), "the draft from before, opened", await adopt(probe));
      probe.check((await probe.read()).unsaved, "the adopted draft is not unsaved");
      const { writes: chosen } = await giveRecording(probe, { kind: "bytes", name: "TAKE.WAV", bytes: pulseBytes() });
      probe.check(!saidIn(chosen, files.discardQuestion), "a recording chosen over unsaved work asked");
      probe.check((await published(probe)).heldFiles === "1", "TAKE.WAV is not the one file held");
      const { writes: atTheLimit } = await giveRecording(probe, { kind: "noise", name: "at-the-limit.wav", bytes: RECOVER_LIMIT_BYTES, bits: 8 });
      probe.check(!saidIn(atTheLimit, "larger than"), "a recording of exactly the limit was refused");
    },
  },

  "recover-refused-by-the-worker": {
    title: "with the worker's limits shrunk: a WAV over the frames as 8-bit mono and as extensible stereo; a draft whose text is over its limit; bytes that are no WAV; a header claiming more than the file holds — each its sentence, and no draft to open",
    fixture: "clean",
    query: `draft-frames=${SHRUNK_FRAMES}&draft-text-bytes=${SHRUNK_TEXT_BYTES}`,
    deadlineSeconds: 300,
    async run(probe) {
      await openTheWindow(probe);
      await detectTempo(probe, false);
      const refused = async (recording, sentence) => {
        await giveRecording(probe, recording);
        const { writes } = await create(probe);
        const drafted = await untilDrafted(probe, sentence, writes, recording.name);
        probe.check(!saidIn(drafted, said.createdAny), `${recording.name} was drafted: ${JSON.stringify(drafted)}`);
        probe.check(!(await windowStops(probe)).includes("Open recovered draft"), `${recording.name} left a draft to open`);
        await untilNoWorker(probe, recording.name);
      };
      await refused({ kind: "noise", name: "mono.wav", bits: 8, channels: 1, frames: SHRUNK_FRAMES + 1 }, said.tooLong("mono.wav", 2));
      await refused({ kind: "noise", name: "extensible.wav", bits: 16, channels: 2, frames: SHRUNK_FRAMES + 1, extensible: true }, said.tooLong("extensible.wav", 2));
      await refused({ kind: "noise", name: "two-minutes.wav", bits: 8, channels: 1, frames: SHRUNK_FRAMES }, said.textTooLarge(SHRUNK_TEXT_BYTES / MEBIBYTE | 0));
      // The decoder's own words, as the desktop says them: hound's, for a file with no RIFF tag.
      await refused({ kind: "not-a-wav", name: "noise.wav", bytes: 4096 }, `${said.couldNotCreate}Ill-formed WAVE file`);
      await refused({ kind: "noise", name: "claims-more.wav", bits: 16, channels: 1, frames: 1000, claimedFrames: 100000 }, said.couldNotCreate);
    },
  },

  "recover-cancelled": {
    title: "the window's Cancel, Play's button, Space with no control focused and closing the window each end the draft and its worker, the recording held until the window closes; Play works after",
    fixture: "three-notes",
    query: "draft-read=held",
    deadlineSeconds: 150,
    async run(probe) {
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      const cancelled = async (label, how) => {
        await create(probe);
        await wait(300);
        probe.check((await published(probe)).liveWorkers === "1", `${label}: no worker is drafting`);
        const writes = await how();
        await untilWritten(probe, said.cancelled, label, writes);
        await untilNoWorker(probe, label);
        probe.check((await published(probe)).transportPhase === "stopped", `${label}: something plays`);
      };
      await cancelled("the window's Cancel", async () => {
        const state = await probe.read();
        if (stopName(state.current) !== "Cancel") await toControl(probe, "Cancel");
        return writesOf(await probe.press("Enter", "Enter on Cancel"));
      });
      probe.check((await published(probe)).heldFiles === "1", "the recording was let go by Cancel");
      await cancelled("Play's button", async () => {
        await toControl(probe, "Cancel the work");
        return writesOf(await probe.press("Enter", "Enter on Play's Cancel"));
      });
      // While a window is open the editors hear none of their keys, the roll's Space among them;
      // Space with no control focused is the transport's, and cancels as Play's button does.
      await cancelled("Space with no control focused", async () => {
        const released = await probe.press("Escape", "Escape, letting go of the focused control");
        return [...writesOf(released), ...writesOf(await probe.press("Space", "Space with no control focused"))];
      });
      await playsAndStops(probe, "after three cancels");
      await cancelled("closing the window", async () => {
        await toControl(probe, "Close window");
        return writesOf(await probe.press("Enter", "Enter on Close window"));
      });
      probe.check((await published(probe)).heldFiles === "0", "the recording is still held once the window closed");
      await playsAndStops(probe, "after closing the window");
    },
  },

  "recover-file-gone": {
    title: "the worker's read made to fail, to come up short and to be held past its deadline: the sentence each time; a file larger than the size it was picked with: the read says the picked size and one byte, no more",
    fixture: "clean",
    query: "draft-read=fails",
    deadlineSeconds: 150,
    async run(probe) {
      const size = readFileSync(PULSE).length;
      const failed = async (label, sentence, recording = { kind: "bytes", name: "pulse.wav", bytes: pulseBytes() }) => {
        await openTheWindow(probe);
        await detectTempo(probe, false);
        await giveRecording(probe, recording);
        const { writes } = await create(probe);
        const drafted = await untilDrafted(probe, sentence, writes, label, 20000);
        probe.check(!saidIn(drafted, said.createdAny), `${label}: a draft was made`);
        await untilNoWorker(probe, label);
      };
      await failed("a read that fails", said.changed("pulse.wav"));
      await reopen(probe, "fixture=clean&draft-read=short");
      await failed("a read a byte short", said.changed("pulse.wav"));
      probe.check((await published(probe)).readBytes === String(size - 1), `the short read said ${(await published(probe)).readBytes} bytes, not ${size - 1}`);
      await reopen(probe, "fixture=clean&draft-read=held&deadline-ms=1000");
      await failed("a read held past its deadline", said.notReadInTime("pulse.wav"));
      await reopen(probe, "fixture=clean");
      const grown = [...pulseBytes(), ...new Array(MEBIBYTE).fill(7)];
      await failed("a file larger than it was picked", said.changed("pulse.wav"), { kind: "bytes", name: "pulse.wav", bytes: grown, size });
      const { readBytes } = await published(probe);
      probe.check(readBytes === String(size + 1), `the worker read ${readBytes} bytes of a file picked at ${size} bytes, not ${size + 1}`);
    },
  },

  "recover-one-at-a-time": {
    title: "during a draft Record, Save and Export are refused in its sentence and Choose WAV… and the checkbox are disabled; New during a draft lets it finish; Open during a draft opens when it ends; a draft and its adopting during a Save are refused in the Save's sentence; a draft during a render is refused in its; a draft begun while a sound plays stops it; a draft and its adopting during a take are refused in the take's",
    fixture: "three-notes",
    query: "draft-read=slow",
    standIn: {},
    deadlineSeconds: 420,
    async run(probe) {
      // During a draft, whose read begins late: the window's settings disabled, and Record,
      // Save and Export refused.
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      await detectTempo(probe, false);
      await create(probe);
      const stops = await windowStops(probe);
      probe.check(!stops.includes("Choose WAV…") && !stops.includes("Detect tempo automatically"), `during a draft the window's stops are ${stops.join(", ")}`);
      probe.check(stops.includes("Cancel"), "during a draft the window has no Cancel");
      const refusedMeanwhile = [];
      for (const [label, attempt] of [
        ["Save", () => save(probe, "Control+S, during a draft")],
        ["Export MIDI", async () => { await projectMenu(probe, "Export MIDI…"); return probe.press("Enter", "Enter on Export MIDI…, during a draft"); }],
        ["Record", async () => { await toControl(probe, "Record"); return probe.press("Enter", "Enter on Record, during a draft"); }],
      ]) {
        const tried = writesOf(await attempt());
        refusedMeanwhile.push(...tried);
        probe.check(saidIn(tried, said.stillDrafting), `${label} during a draft said ${JSON.stringify(tried)}`);
      }
      probe.check((await published(probe)).transportPhase === "stopped", "Record during a draft began a take");
      await untilWritten(probe, said.createdAny, "the draft the refused commands let finish", refusedMeanwhile, 30000);
      // New during a draft lets it finish.
      await reopen(probe, "fixture=three-notes&draft-read=slow");
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      await create(probe);
      await projectMenu(probe, "New");
      const renewed = writesOf(await probe.press("Enter", "Enter on New, during a draft"));
      const afterNew = await untilWritten(probe, files.newProject, "New during a draft", renewed);
      await untilWritten(probe, said.createdAny, "the draft New let finish", afterNew, 30000);
      // A project picked by Open during a draft opens once it ends.
      await reopen(probe, "fixture=three-notes&draft-read=slow");
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      await create(probe);
      await projectMenu(probe, "Open…");
      const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
      const opening = writesOf(await probe.press("Enter", "Enter on Open…, during a draft"));
      await (await chooser).setFiles(fixturePath("clean"));
      const beforeTheEnd = [...opening, ...(await writesFor(probe, 1000))];
      probe.check(!saidIn(beforeTheEnd, files.opened("clean.evil", 1)), "Open during a draft opened before the draft ended");
      const ended = await untilWritten(probe, said.createdAny, "the draft Open waited for", beforeTheEnd, 30000);
      probe.check(!saidIn(ended.slice(0, ended.findIndex((write) => write.includes(said.createdAny))), files.opened("clean.evil", 1)), "Open during a draft opened before the draft ended");
      await untilWritten(probe, files.opened("clean.evil", 1), "Open once the draft ended", ended);
      // A draft, and its adopting, during a Save: refused in the Save's sentence.
      await reopen(probe, "fixture=three-notes&save-to=private&write=slow");
      await edit(probe, "an edit to save");
      await openTheWindow(probe);
      await draftThePulse(probe);
      await nameTheNextPrivateFile(probe, "three-notes.evil");
      await save(probe, "Control+S, its write held");
      await toControl(probe, "Create draft");
      const duringSave = writesOf(await probe.press("Enter", "Enter on Create draft, during a Save"));
      probe.check(saidIn(duringSave, files.stillSaving("three-notes.evil")), `Create draft during a Save said ${JSON.stringify(duringSave)}`);
      const adoptDuringSave = await adopt(probe);
      probe.check(saidIn(adoptDuringSave, files.stillSaving("three-notes.evil")), `Open recovered draft during a Save said ${JSON.stringify(adoptDuringSave)}`);
      await gateWord(probe, "write");
      await untilWritten(probe, files.saved("three-notes.evil"), "the held Save", [], 10000);
      // During a render, during a sound, and during a take.
      await reopen(probe, "fixture=one-track-at-the-limit");
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      await toControl(probe, "Play");
      await probe.press("Enter", "Enter on Play, a long render");
      await untilPhase(probe, "rendering", 5000);
      // Back from Play round to the window's last stop: a few stops, well within the render.
      await probe.pressUntil("Shift+Tab", "Create draft,", 12);
      const duringRender = writesOf(await probe.press("Enter", "Enter on Create draft, during a render"));
      probe.check(saidIn(duringRender, said.renderingFirst), `Create draft during a render said ${JSON.stringify(duringRender)}`);
      await untilPhase(probe, "playing", 120000);
      await toControl(probe, "Create draft");
      const whilePlaying = writesOf(await probe.press("Enter", "Enter on Create draft, while a sound plays"));
      await untilPhase(probe, "stopped", 3000);
      await untilWritten(probe, said.createdAny, "the draft begun while a sound played", whilePlaying, 30000);
      const taken = await record(probe);
      await toControl(probe, "Create draft");
      const duringTake = writesOf(await probe.press("Enter", "Enter on Create draft, during a take"));
      probe.check(saidIn(duringTake, said.recordingFirst), `Create draft during a take said ${JSON.stringify(duringTake)}`);
      const adoptDuringTake = await adopt(probe);
      probe.check(saidIn(adoptDuringTake, said.recordingFirst), `Open recovered draft during a take said ${JSON.stringify(adoptDuringTake)}; the take began with ${JSON.stringify(taken.begun)}`);
      await stopTake(probe);
    },
  },

  "recover-again": {
    title: "a second recording chosen after a draft: the first's report and draft are gone; a draft that fails leaves no draft to open",
    fixture: "clean",
    deadlineSeconds: 90,
    async run(probe) {
      await openTheWindow(probe);
      await draftThePulse(probe);
      probe.check((await windowStops(probe)).includes("Open recovered draft"), "the first draft cannot be opened");
      await giveRecording(probe, { kind: "bytes", name: "second.wav", bytes: pulseBytes() });
      probe.check(!(await windowStops(probe)).includes("Open recovered draft"), "the first recording's draft is still there once a second was chosen");
      probe.check((await published(probe)).heldFiles === "1", "the first recording was not let go");
      await giveRecording(probe, { kind: "not-a-wav", name: "bad.wav", bytes: 4096 });
      const { writes } = await create(probe);
      await untilDrafted(probe, said.couldNotCreate, writes, "bad.wav");
      probe.check(!(await windowStops(probe)).includes("Open recovered draft"), "a failed draft left a draft to open");
    },
  },

  "recover-at-the-limit": {
    heavy: true,
    title: "noise as 8-bit mono, 16-bit stereo and 32-bit stereo, and clicks as 16-bit stereo, each at the bytes' limit, made by the row's script: the frames, the browser's resident peak, the application's wasm memory, the time, and the frame that adopts it",
    fixture: "clean",
    deadlineSeconds: 600,
    async run(probe) {
      const shapes = [
        { kind: "noise", name: "mono8.wav", bits: 8, channels: 1, bytes: RECOVER_LIMIT_BYTES },
        { kind: "noise", name: "stereo16.wav", bits: 16, channels: 2, bytes: RECOVER_LIMIT_BYTES },
        { kind: "noise", name: "stereo32.wav", bits: 32, channels: 2, bytes: RECOVER_LIMIT_BYTES },
        { kind: "clicks", name: "clicks.wav", bytes: RECOVER_LIMIT_BYTES },
      ];
      for (const [index, shape] of shapes.entries()) {
        if (index > 0) await reopen(probe, "fixture=clean");
        await openTheWindow(probe);
        await detectTempo(probe, shape.kind !== "clicks");
        const memoryBefore = Number((await published(probe)).wasmMemory);
        const { made } = await giveRecording(probe, shape);
        await wait(1500);
        const residentBefore = browserResidentKibibytes();
        let residentPeak = residentBefore;
        const watching = setInterval(() => {
          residentPeak = Math.max(residentPeak, browserResidentKibibytes());
        }, 50);
        let drafted;
        let began;
        try {
          ({ began } = await create(probe));
          drafted = await untilDrafted(probe, said.createdAny, [], shape.name, DRAFT_AT_THE_LIMIT_MILLISECONDS);
        } finally {
          clearInterval(watching);
        }
        const ended = await pageNow(probe);
        const grown = (residentPeak - residentBefore) / 1024;
        const memoryAfter = Number((await published(probe)).wasmMemory);
        const sentence = drafted.find((write) => write.includes(said.createdAny)) ?? drafted.at(-1);
        probe.log(`    MEASURED: ${shape.name}: ${sentence}; ${((ended - began) / 1000).toFixed(1)} s from Create draft to its answer; the browser's resident memory ${(residentBefore / 1024).toFixed(0)} MiB before, +${grown.toFixed(0)} MiB at its peak; the application's wasm memory ${(memoryBefore / MEBIBYTE).toFixed(1)} → ${(memoryAfter / MEBIBYTE).toFixed(1)} MiB`);
        probe.check(saidIn(drafted, said.createdAny), `${shape.name}: no draft was made`);
        probe.check(grown < RESIDENT_BOUND_MEBIBYTES, `${shape.name}: the browser's resident memory grew ${grown.toFixed(0)} MiB at its peak`);
        await expectDraftFrames(probe, began, ended, shape.name);
        if (shape.kind === "clicks") {
          // A click every half second of the frames decoded: a header that named fewer frames, or
          // another shape, would leave fewer notes.
          const clicks = Math.ceil(made.frames / ((shape.rate ?? 48000) / 2));
          const notes = Number(/Draft created: (\d+) notes?/.exec(sentence)?.[1]);
          probe.check(Math.abs(notes - clicks) <= 1, `the clicks: ${notes} notes drafted of ${clicks} clicks made`);
          const memoryGrown = (memoryAfter - memoryBefore) / MEBIBYTE;
          probe.check(memoryGrown <= APPLICATION_MEMORY_MARGIN_MEBIBYTES, `the clicks: the application's wasm memory grew ${memoryGrown.toFixed(1)} MiB over the draft`);
        }
        await untilNoWorker(probe, shape.name);
        const adopting = await pageNow(probe);
        await untilWritten(probe, "Opened ", `${shape.name}, adopted`, await adopt(probe), 10000);
        const longest = await probe.page.evaluate(([from]) => window.midiEvilAudio.longestFrameBetween(from), [adopting]);
        probe.log(`    ${shape.name}: the longest frame from Open recovered draft on: ${Math.round(longest)} ms`);
        probe.check(longest <= ANSWER_FRAME_BOUND_MILLISECONDS, `${shape.name}: a frame adopting the draft took ${Math.round(longest)} ms`);
      }
    },
  },

  "recover-by-keyboard": {
    title: "the window walked by Tab alone, every control named; while the discard question is open Tab never leaves it for the window",
    fixture: "clean",
    deadlineSeconds: 90,
    async run(probe) {
      // The edit first: while a window is open the editors hear none of their keys.
      await edit(probe, "an edit before the window");
      await openTheWindow(probe);
      await chooseFile(probe, PULSE, "pulse.wav");
      const closed = await windowStops(probe);
      probe.check(closed.includes("Create draft") && closed.includes("Choose WAV…") && closed.includes("Quantize grid"), `the window's stops are ${closed.join(", ")}`);
      await detectTempo(probe, false);
      const opened = await windowStops(probe);
      probe.check(opened.includes("Draft tempo in beats per minute"), `with the tempo given the window's stops are ${opened.join(", ")}`);
      const { writes } = await create(probe);
      await untilDrafted(probe, said.createdAny, writes, "drafting pulse.wav");
      // Every stop of the window, named: its focused element read as the browser has it.
      await toControl(probe, "Close window");
      for (let count = 0; count < WINDOW_STOPS.length; count += 1) {
        const state = await probe.press("Tab");
        const name = stopName(state.current);
        if (!inTheEditor(probe) || !WINDOW_STOPS.includes(name)) break;
        // A field's stop is the page's text entry, named for it.
        if (state.activeId === "midi-evil-text-entry") await probe.expectFocus(name, name);
        else await probe.expectFocus(name);
      }
      if (!inTheEditor(probe)) await comeRoundIntoTheEditor(probe);
      const asked = await adopt(probe);
      await expectQuestion(probe, asked, files.discardQuestion, "Open recovered draft over an edit");
      for (let count = 0; count < 6; count += 1) {
        const state = await probe.press("Tab", "Tab, the question open");
        probe.check(["Yes", "No"].includes(stopName(state.current)), `Tab with the question open reached ${state.current}`);
      }
      await answerNo(probe, "the question");
    },
  },
};

export const RECOVER_ROWS = ROWS;
