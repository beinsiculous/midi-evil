// The files group's rows of MIDI in and out and of a WAV: Import MIDI, whose file is read on the
// page as Open's is, and Export MIDI, Render WAV and Render section WAV, whose file the render
// worker makes and the page writes or downloads as the `Blob` it arrived as, never as bytes in the
// application's memory. Each runs in a fresh page of the gate's bundle, judged as the files rows
// are: by what the page writes, what the gate's bundle publishes on the canvas, and the bytes that
// reach a file of the origin's private file system or a download. A made file's place is always
// named first (`midiEvilGateNextFile`), since the private file system stands in for the picker.
// web-app-probe.mjs runs them, in the files group.

import { readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  ANSWER_MILLISECONDS, answerNo, answerYes, closingAsks, edit, expectQuestion, inTheEditor, made,
  nameTheNextPrivateFile, newProject,
  privateText, projectMenu, published, reopenWith, save, saidBefore, saidIn, sentence as files, untilWritten,
  wait, writePrivate, writesFor, writesOf,
} from "./web-app-files-rows.mjs";
import { record, stopTake } from "./web-app-midi-rows.mjs";
import { FRAME_BOUND_MILLISECONDS, longestFrame, setTransportBox } from "./web-app-playing-rows.mjs";
import { enterTheEditor, plain } from "./web-app-rows.mjs";
import { browserResidentKibibytes } from "./web-app-worker-rows.mjs";

const probes = dirname(fileURLToPath(import.meta.url));
const repository = join(probes, "..", "..", "..");
// The public-domain MIDI file the native export's fixture was made from, and that export.
const BACH_MIDI = join(repository, "examples", "public-domain", "bach-invention-02", "bach-invention-02.mid");
const BACH_EXPORT = join(repository, "wasm-tests", "fixtures", "expected", "bach-export.mid");
// missing-patch-muted's native export, given its patch as ?give=patch gives it.
const MUTED_PATCH_EXPORT = join(repository, "wasm-tests", "fixtures", "expected", "missing-patch-muted-export.mid");
// The most bytes of a MIDI file the browser imports, as crates/midi-evil/src/files_elsewhere.rs
// holds it.
const IMPORT_LIMIT_BYTES = 4 * 1048576;
const IMPORT_TRACK_LIMIT = 512;
// The most notes Export MIDI makes a file of, for the gate's one-minute project of short notes:
// one more is more events than the engine reads.
const EXPORT_NOTE_LIMIT = 131067;
// The end bar of the longest section of quiet-for-a-section a WAV admits, as platform.rs's
// QUIET_SECTION_END_BAR holds it.
const QUIET_SECTION_END_BAR = 576;
// The most the worker is estimated to hold, as platform.rs's BROWSER_WORKER_MEBIBYTES.
const WORKER_LIMIT_MEBIBYTES = 1024;
// How long a made file of a fixture at the limit may take, from its command to its end.
const MADE_MILLISECONDS = 120000;

// The sentences crates/midi-evil/src/speech/files.rs and app/files.rs say of these commands.
const sentence = {
  importing: (name) => `Importing ${name}…`,
  imported: (name, tracks) => `Imported ${name}, ${tracks} ${tracks === 1 ? "track" : "tracks"}, `,
  keptNothingImported: "Kept the unsaved changes; nothing imported.",
  notMidiName: (name) => `Could not import ${name}: it is not a .mid or .midi file.`,
  tooManyTracks: (name) => `Could not import ${name}: it has more tracks than the browser imports (${IMPORT_TRACK_LIMIT}).`,
  tooLarge: (name) => `Could not import ${name}: it is larger than the browser imports (${IMPORT_LIMIT_BYTES / 1048576} MiB).`,
  changed: (name) => `Could not import ${name}: it changed while it was being imported.`,
  couldNotImport: (name) => `Could not import ${name}: `,
  exporting: "Exporting in the background…",
  rendering: "Rendering in the background…",
  exported: (name) => new RegExp(`Exported \\d+ notes from \\d+ tracks to ${name.replace(".", "\\.")}\\.`),
  rendered: (name) => new RegExp(`Rendered \\d+ notes from \\d+ tracks to ${name.replace(".", "\\.")}`),
  downloading: (name) => new RegExp(`Downloading ${name.replace(".", "\\.")}: \\d+ notes from \\d+ tracks`),
  nothingExported: "Nothing exported.",
  renderStopped: "Render stopped.",
  projectsName: (name) => `${name} is a project's name; choose another.`,
  pickerWouldNotAsk: (name) => `The browser would not ask where ${name} goes; try again.`,
  couldNotLook: (name) => `Could not look at ${name}: `,
  mayBeEmpty: (name) => `${name} may have been left empty.`,
  changedQuestion: (name) => `File changed. ${name} has changed since it was chosen. Replace it?`,
  nothingRendered: "Nothing rendered.",
  exportStopped: "Export stopped.",
  couldNotExport: "Could not export MIDI: ",
  outOfMemory: "the render ran out of memory or stopped unexpectedly",
  tooMuch: "Too much to render in the browser build yet.",
  recordingFirst: "Recording; stop the take first.",
  stillExporting: (name) => `Exporting ${name}; stop it or wait for it to finish.`,
  stillReading: (name) => `Importing ${name}; wait for it to finish.`,
  stillSaving: (name) => `Still saving ${name}; wait for it to finish.`,
  // The desktop's notice, appended to its sentence's full stop as the desktop appends it.
  nativeOnly: (events) => `; ${events} typed effect/send automation event(s) remain in the .evil project and are not MIDI events`,
  couldNotConfirm: (name) => `Could not confirm that ${name} was written: the write did not finish.`,
  landedAfterAll: (name) => `The earlier write of ${name} finished after all.`,
  didNotFinish: (name) => `The earlier write of ${name} did not finish.`,
  openProjectsFile: (name) => `${name} is the open project's file; choose another.`,
  stillWrittenByAnEarlierSave: (name) => `${name} is still being written by an earlier save; choose another name.`,
  renderingFirst: "Rendering; stop it first.",
  choosingWhere: (name) => `Choosing where ${name} goes; finish that first.`,
  stillWriting: (name) => `Writing ${name}; wait for it to finish.`,
  stillRendering: (name) => `Rendering ${name}; stop it or wait for it to finish.`,
};

function matched(writes, pattern) {
  return writes.some((write) => (pattern instanceof RegExp ? pattern.test(write) : write.includes(pattern)));
}

// Reads, pressing nothing, until a write matches `pattern`; every write read is returned.
async function untilMatched(probe, pattern, label, already = [], milliseconds = MADE_MILLISECONDS) {
  const said = [...already];
  const until = Date.now() + milliseconds;
  while (!matched(said, pattern) && Date.now() < until) {
    await wait(50);
    said.push(...(await probe.read()).writes.map(plain));
  }
  probe.check(matched(said, pattern), `${label}: nothing matching ${pattern} was written within ${milliseconds / 1000} s: ${JSON.stringify(said.slice(-6))}`);
  return said;
}

// A file of the origin's private file system, as its bytes; null when there is none.
async function privateBytes(probe, name) {
  const encoded = await probe.page.evaluate(async (file) => {
    try {
      const directory = await navigator.storage.getDirectory();
      const bytes = new Uint8Array(await (await (await directory.getFileHandle(file)).getFile()).arrayBuffer());
      let text = "";
      for (let start = 0; start < bytes.length; start += 32768) text += String.fromCharCode(...bytes.subarray(start, start + 32768));
      return btoa(text);
    } catch {
      return null;
    }
  }, name);
  return encoded === null ? null : Buffer.from(encoded, "base64");
}

// A private file's size in bytes; null when there is none.
function privateSize(probe, name) {
  return probe.page.evaluate(async (file) => {
    try {
      return (await (await (await navigator.storage.getDirectory()).getFileHandle(file)).getFile()).size;
    } catch {
      return null;
    }
  }, name);
}

// A WAV's sample frames, from its data chunk's size: sixteen bits, two channels.
function wavFrames(bytes) {
  let position = 12;
  while (position + 8 <= bytes.length) {
    const id = bytes.toString("ascii", position, position + 4);
    const size = bytes.readUInt32LE(position + 4);
    if (id === "data") return size / 4;
    position += 8 + size + (size % 2);
  }
  return null;
}

// Project › Import MIDI…, and the chooser it opens.
async function beginImport(probe) {
  await projectMenu(probe, "Import MIDI…");
  const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
  const pressed = await probe.press("Enter", "Enter on Import MIDI…");
  probe.check(!saidIn(writesOf(pressed), "Import"), `Import said ${JSON.stringify(pressed.writes)} before a file was chosen`);
  return chooser;
}

async function importFile(probe, path, name, tracks, label = `importing ${name}`) {
  const chooser = await beginImport(probe);
  const accept = await (await (await chooser).element()).evaluate((input) => input.accept);
  probe.check(accept === ".mid,.midi", `the import's chooser accepts ${JSON.stringify(accept)}, not .mid,.midi`);
  await (await chooser).setFiles(path);
  return untilWritten(probe, sentence.imported(name, tracks), label);
}

// A Project menu command that makes a file: the menu, then Enter on it.
async function makeFromTheMenu(probe, item) {
  await projectMenu(probe, item);
  return probe.press("Enter", `Enter on ${item}`);
}

// Export MIDI or a WAV, written to the private file `name`: the place named, the command, and
// its end; every write is returned.
async function makeToAPrivateFile(probe, item, name, ended, label = `${item} to ${name}`, milliseconds = MADE_MILLISECONDS) {
  await nameTheNextPrivateFile(probe, name);
  const pressed = await makeFromTheMenu(probe, item);
  return untilMatched(probe, ended, label, writesOf(pressed), milliseconds);
}

// Export MIDI or a WAV by download: the command, the download Playwright catches, and its bytes.
async function makeByDownload(probe, item, label = `${item} by download`) {
  const downloaded = probe.page.waitForEvent("download", { timeout: MADE_MILLISECONDS });
  const pressed = await makeFromTheMenu(probe, item);
  const download = await downloaded;
  const name = download.suggestedFilename();
  const writes = await untilMatched(probe, sentence.downloading(name), label, writesOf(pressed));
  return { name, bytes: readFileSync(await download.path()), writes, pressed };
}

function heldFiles(probe) {
  return published(probe).then((state) => Number(state.heldFiles));
}

function wasmMebibytes(probe) {
  return published(probe).then((state) => Number(state.wasmMemory) / 1048576);
}

// What a private file was made empty by a picker that made it, as a picked one may be: read back.
async function expectEmpty(probe, name, label) {
  // By its size: a file written whole may be far larger than the page can hand back as text.
  const size = await privateSize(probe, name);
  probe.check(size === 0 || size === null, `${label}: ${name} holds ${size} bytes, not nothing`);
}

// A Standard MIDI File of `tracks` tracks, a note each, as the native test of the limit makes it.
function midiOfTracks(tracks) {
  const header = Buffer.from([0x4d, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 1, tracks >> 8, tracks & 0xff, 0x01, 0xe0]);
  const events = Buffer.from([0x00, 0x90, 0x3c, 0x64, 0x78, 0x80, 0x3c, 0x00, 0x00, 0xff, 0x2f, 0x00]);
  const track = Buffer.concat([Buffer.from("MTrk", "ascii"), Buffer.from([0, 0, 0, events.length]), events]);
  return Buffer.concat([header, ...Array.from({ length: tracks }, () => track)]);
}

// The page opened again on `query`'s project and settings in place of the row's own. A negative
// control's `files-control` is kept, so that it is in force on every page the row opens.
function openWith(probe, query) {
  const url = new URL(probe.url);
  for (const name of ["fixture", "generate", "give", "save-to", "picker", "framed", "place", "look", "look-at-choice", "read", "write", "stamp", "download", "files-deadline-ms", "render", "first-request"]) {
    url.searchParams.delete(name);
  }
  for (const [name, value] of new URLSearchParams(query)) url.searchParams.set(name, value);
  return probe.open(url.toString());
}

// The browser's resident memory sampled every fifth of a second until the returned function is
// called, which gives the most it read, in mebibytes; its `soFar` gives the most read until then
// and goes on sampling.
export function sampleResident() {
  let most = browserResidentKibibytes();
  const timer = setInterval(() => {
    most = Math.max(most, browserResidentKibibytes());
  }, 200);
  // A row that stops before it reads the most must not keep the probe from ending.
  timer.unref();
  const mostSoFar = () => Math.round(Math.max(most, browserResidentKibibytes()) / 1024);
  const stopped = () => {
    clearInterval(timer);
    return mostSoFar();
  };
  // A mark along the way, the sampling going on.
  stopped.soFar = mostSoFar;
  return stopped;
}

function transportPhase(probe) {
  return published(probe).then((state) => state.transportPhase);
}

async function untilPhase(probe, wanted, label, milliseconds = MADE_MILLISECONDS) {
  const until = Date.now() + milliseconds;
  while ((await transportPhase(probe)) !== wanted && Date.now() < until) await wait(50);
  const phase = await transportPhase(probe);
  probe.check(phase === wanted, `${label}: the transport reads ${phase}, not ${wanted}, after ${milliseconds / 1000} s`);
}

// Into the editor, then to the transport's readout by the region chord, which every view has and
// where Space presses nothing but Play: on a page nothing has yet focused, Space and the chord
// reach nothing.
async function toTheTransport(probe) {
  if (!inTheEditor(probe)) await enterTheEditor(probe);
  await probe.pressUntil("Alt+PageDown", "Transport,");
}

// Play works: Space is the document's again, not refused by a file still being made. It begins
// a render — a song that plays is played and stopped; one that cannot be rendered is stopped while
// it renders, or says why it cannot be played.
async function expectPlayWorks(probe, label) {
  await toTheTransport(probe);
  const pressed = await probe.press("Space", `Space, ${label}`);
  const said = writesOf(pressed);
  const until = Date.now() + 10000;
  let phase = await transportPhase(probe);
  while (phase === "stopped" && said.length === 0 && Date.now() < until) {
    await wait(50);
    said.push(...(await probe.read()).writes.map(plain));
    phase = await transportPhase(probe);
  }
  probe.check(!said.some((write) => /stop it first|finish that first|wait for it to finish|stop the take first/.test(write)), `Play ${label} was refused: ${JSON.stringify(said)}`);
  probe.check(phase !== "stopped" || said.length > 0, `Play ${label} did nothing`);
  probe.log(`    Play ${label}: the transport read ${phase}; said ${JSON.stringify(said.slice(0, 2))}`);
  if (phase !== "stopped") {
    await probe.press("Space", `Space, stopping ${label}`);
    await untilPhase(probe, "stopped", `Stop ${label}`, 10000);
  }
}

// The section from bar 1 to `endBar`, repeated, as the transport's range.
async function setTheSection(probe, endBar) {
  await setTransportBox(probe, "Loop end bar", String(endBar));
  const toggle = await probe.pressUntil("Shift+Tab", "Repeat section");
  if (plain(toggle.current).includes("not checked")) await probe.press("Space", "Space on Repeat section");
}

const ROWS = {
  "import-a-midi-file": {
    title: "Import MIDI: bach's MIDI file imported with the desktop's sentence, two tracks, unsaved, and the page asks before it is left",
    fixture: "clean",
    async run(probe) {
      const path = made("bach.mid", readFileSync(BACH_MIDI));
      const since = await probe.page.evaluate(() => performance.now());
      const writes = await importFile(probe, path, "bach.mid", 2);
      probe.log(`    bach.mid imported: the longest frame from the file to its sentence ${Math.round(await longestFrame(probe, since))} ms, the adopting frame among them`);
      probe.check(saidBefore(writes, sentence.importing("bach.mid"), "Imported bach.mid"), `the import was not said before its end: ${JSON.stringify(writes)}`);
      probe.check((await probe.read()).unsaved, "the imported project is not unsaved");
      probe.check((await heldFiles(probe)) === 0, "the imported file is still held");
      const song = await probe.pressUntil("Alt+PageDown", "Song,");
      probe.check(/^Song, track 1 of 2,/.test(plain(song.current)), `the imported song is not two tracks: ${song.current}`);
      probe.check(await closingAsks(probe, "an imported project"), "leaving an imported project did not ask");
    },
  },

  "import-over-unsaved": {
    title: "Import over unsaved work: the question, No keeps the edit and says so; Yes imports",
    fixture: "three-notes",
    async run(probe) {
      const path = made("bach.mid", readFileSync(BACH_MIDI));
      await edit(probe);
      let chooser = await beginImport(probe);
      await chooser.setFiles(path);
      let writes = await untilWritten(probe, files.discardQuestion, "the MIDI file given over an edit");
      probe.check(!saidIn(writes, sentence.importing("bach.mid")), "the file was read before the question was answered");
      await expectQuestion(probe, writes, files.discardQuestion, "Import over an edit");
      const kept = await answerNo(probe, "the discard question");
      writes = await untilWritten(probe, sentence.keptNothingImported, "No", writesOf(kept));
      probe.check((await probe.read()).unsaved, "No lost the edit's unsaved mark");
      probe.check((await heldFiles(probe)) === 0, "the file asked about is still held after No");
      chooser = await beginImport(probe);
      await chooser.setFiles(path);
      await untilWritten(probe, files.discardQuestion, "the file given again");
      const adopted = await answerYes(probe, "the discard question");
      await untilWritten(probe, `${files.discarded}Imported bach.mid, 2 tracks`, "Yes", writesOf(adopted));
    },
  },

  "import-then-edit": {
    title: "An edit while the MIDI file is read (?read=slow): the question again, and No keeps the edit",
    fixture: "three-notes",
    query: "read=slow",
    async run(probe) {
      const path = made("bach.mid", readFileSync(BACH_MIDI));
      const chooser = await beginImport(probe);
      await chooser.setFiles(path);
      await untilWritten(probe, sentence.importing("bach.mid"), "the file given");
      await edit(probe, "an edit during the read");
      await gateWordRead(probe);
      const writes = await untilWritten(probe, files.discardQuestion, "the read released after an edit");
      await expectQuestion(probe, writes, files.discardQuestion, "the read released after an edit");
      const kept = await answerNo(probe, "the question asked again");
      await untilWritten(probe, sentence.keptNothingImported, "No", writesOf(kept));
      probe.check((await probe.read()).unsaved, "No lost the edit made during the read");
    },
  },

  "import-then-new": {
    title: "Import, then New before the file is given: the file given afterwards goes nowhere",
    fixture: "bach",
    async run(probe) {
      const path = made("bach.mid", readFileSync(BACH_MIDI));
      const chooser = await beginImport(probe);
      const created = await newProject(probe);
      probe.check(saidIn(writesOf(created), files.newProject), `New said ${JSON.stringify(created.writes)}`);
      await chooser.setFiles(path);
      const writes = await writesFor(probe, 1500);
      probe.check(!saidIn(writes, "Import"), `the file given after New was imported: ${JSON.stringify(writes)}`);
      probe.check((await heldFiles(probe)) === 0, "the file given after New is held");
    },
  },

  "import-refused": {
    title: "A MIDI file too large, not named .mid, not MIDI, or grown while asked about: refused in its own words, the edit kept",
    fixture: "three-notes",
    async run(probe) {
      await edit(probe);
      // Refused by its name or size before anything is asked; otherwise asked about, then read.
      const refuse = async (path, name, refusal, label, { asked = false } = {}) => {
        const chooser = await beginImport(probe);
        await chooser.setFiles(path);
        let writes = [];
        if (asked) {
          writes = await untilWritten(probe, files.discardQuestion, `${label} over an edit`);
          writes.push(...writesOf(await answerYes(probe, `${label}'s discard question`)));
        }
        writes = await untilWritten(probe, refusal, label, writes);
        probe.check(asked || !saidIn(writes, files.discardQuestion), `${label} was asked about before it was refused`);
        probe.check(!saidIn(writes, "Imported"), `${label} was imported`);
        probe.check((await heldFiles(probe)) === 0, `${label} is still held`);
        probe.check((await probe.read()).unsaved, `refusing ${label} changed the document`);
        return writes;
      };
      const large = made("large.mid", Buffer.alloc(IMPORT_LIMIT_BYTES + 1));
      let writes = await refuse(large, "large.mid", sentence.tooLarge("large.mid"), "a file one byte over the limit");
      probe.check(!saidIn(writes, sentence.importing("large.mid")), "the file over the limit was read");
      writes = await refuse(made("song.txt", readFileSync(BACH_MIDI)), "song.txt", sentence.notMidiName("song.txt"), "a file not named .mid");
      probe.check(!saidIn(writes, sentence.importing("song.txt")), "the file not named .mid was read");
      await refuse(made("noise.mid", Buffer.from("not a MIDI file at all")), "noise.mid", sentence.couldNotImport("noise.mid"), "a file that is not MIDI", { asked: true });

      const grew = made("grew.mid", readFileSync(BACH_MIDI));
      const chooser = await beginImport(probe);
      await chooser.setFiles(grew);
      await untilWritten(probe, files.discardQuestion, "the file that is to grow");
      // Rewritten, not only lengthened: Firefox reads only the length a file was chosen at, so a
      // file that kept its first bytes would import as it was.
      writeFileSync(grew, Buffer.alloc(IMPORT_LIMIT_BYTES + 1024));
      const yes = await answerYes(probe, "the grown file's question");
      writes = await writesFor(probe, 3000);
      writes.unshift(...writesOf(yes));
      probe.check(!saidIn(writes, "Imported"), `the file that grew was imported: ${JSON.stringify(writes)}`);
      probe.check(saidIn(writes, "Could not import grew.mid"), `the file that grew was not refused: ${JSON.stringify(writes)}`);
      probe.check((await probe.read()).unsaved, "the file that grew changed the document");
    },
  },

  "import-too-many-tracks": {
    title: "A MIDI file of 513 tracks refused before it is imported, in the import's words, the document untouched; one of 512 imported",
    fixture: "clean",
    async run(probe) {
      const over = made("many-513.mid", midiOfTracks(IMPORT_TRACK_LIMIT + 1));
      let chooser = await beginImport(probe);
      await chooser.setFiles(over);
      const writes = await untilWritten(probe, sentence.tooManyTracks("many-513.mid"), "a file of 513 tracks");
      probe.check(!saidIn(writes, "Imported"), `the file of 513 tracks was imported: ${JSON.stringify(writes)}`);
      probe.check(!(await probe.read()).unsaved, "refusing the file of 513 tracks changed the document");
      probe.check((await heldFiles(probe)) === 0, "the refused file is still held");
      await expectNameAndPlace(probe, "clean");

      const limit = made("many-512.mid", midiOfTracks(IMPORT_TRACK_LIMIT));
      const since = await probe.page.evaluate(() => performance.now());
      chooser = await beginImport(probe);
      await chooser.setFiles(limit);
      await untilWritten(probe, sentence.imported("many-512.mid", IMPORT_TRACK_LIMIT), "a file of 512 tracks");
      probe.log(`    512 tracks imported: the longest frame from the file to its sentence ${Math.round(await longestFrame(probe, since))} ms`);
    },
  },

  "import-then-save": {
    title: "An imported project's first Save asks where, writes the project, and says its MIDI link was not kept; a file at the limit's frame and memory printed",
    fixture: "clean",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      const path = made("bach.mid", readFileSync(BACH_MIDI));
      await importFile(probe, path, "bach.mid", 2);
      const pressed = await save(probe);
      const writes = await untilWritten(probe, "Saved private-1.evil", "the first Save of an import", writesOf(pressed));
      probe.check(saidIn(writes, files.linkNotKept), `the Save did not say the link was not kept: ${JSON.stringify(writes)}`);
      const text = await privateText(probe, "private-1.evil");
      probe.check(text !== null && JSON.parse(text).tracks.length === 2, "the Save did not write the imported project");
      probe.check(!(await probe.read()).unsaved, "the saved import is still unsaved");

      // The densest shape at the limit: its adopting frame and the memory, printed.
      const notes = Math.floor((IMPORT_LIMIT_BYTES - 100) / 8);
      const atTheLimit = made("at-the-limit.mid", denseMidi(notes));
      const before = await wasmMebibytes(probe);
      const since = await probe.page.evaluate(() => performance.now());
      await importFile(probe, atTheLimit, "at-the-limit.mid", 1, "a file at the limit");
      const frame = await longestFrame(probe, since);
      probe.log(`    a ${statSync(atTheLimit).size}-byte MIDI file at the limit: its longest frame ${Math.round(frame)} ms; wasm memory ${before.toFixed(1)} → ${(await wasmMebibytes(probe)).toFixed(1)} MiB`);
    },
  },

  "open-then-import": {
    title: "A chooser to open left pending, then Import: one pick, the later; a file then given to the first goes nowhere",
    fixture: "clean",
    async run(probe) {
      const path = made("bach.mid", readFileSync(BACH_MIDI));
      await projectMenu(probe, "Open…");
      const opening = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
      await probe.press("Enter", "Enter on Open…");
      const firstChooser = await opening;
      const importing = await beginImport(probe);
      await importing.setFiles(path);
      await untilWritten(probe, sentence.imported("bach.mid", 2), "the later pick");
      await firstChooser.setFiles(path).catch(() => {});
      const writes = await writesFor(probe, 1500);
      probe.check(!saidIn(writes, "Open") && !saidIn(writes, "Import"), `the first chooser's file went somewhere: ${JSON.stringify(writes)}`);
      probe.check((await heldFiles(probe)) === 0, "a file is held after both picks");
    },
  },

  "export-midi": {
    title: "Export MIDI by writing and by download: the native export's bytes, Untitled.mid offered, the document untouched clean or unsaved; a project's name refused",
    fixture: "bach",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      const expected = readFileSync(BACH_EXPORT);
      await nameTheNextPrivateFile(probe, "bach.mid");
      const pressed = await makeFromTheMenu(probe, "Export MIDI…");
      const since = await probe.page.evaluate(() => performance.now());
      let writes = await untilMatched(probe, sentence.exported("bach.mid"), "Export MIDI of bach", writesOf(pressed));
      const longest = await longestFrame(probe, since);
      probe.log(`    bach's export: the longest frame after the command's to its end ${Math.round(longest)} ms`);
      probe.check(longest <= FRAME_BOUND_MILLISECONDS, `a frame of bach's export took ${Math.round(longest)} ms, over ${FRAME_BOUND_MILLISECONDS}`);
      probe.check(saidBefore(writes, sentence.exporting, "Exported"), `the export's stage was not said before its end: ${JSON.stringify(writes)}`);
      probe.check((await published(probe)).offeredName === "Untitled.mid", `the name offered is ${(await published(probe)).offeredName}, not Untitled.mid`);
      const bytes = await privateBytes(probe, "bach.mid");
      probe.check(bytes !== null && bytes.equals(expected), `the exported file is ${bytes?.length} bytes and not the native export's ${expected.length}`);
      probe.check(!(await probe.read()).unsaved, "an export of a clean document made it unsaved");
      probe.check((await heldFiles(probe)) === 0, "the exported file is still held");

      await edit(probe);
      await makeToAPrivateFile(probe, "Export MIDI…", "edited.mid", sentence.exported("edited.mid"), "the export of an unsaved document");
      probe.check((await probe.read()).unsaved, "an export of an unsaved document marked it saved");
      await expectNameAndPlace(probe, "bach-invention-02");

      writes = await makeToAPrivateFile(probe, "Export MIDI…", "other.evil", sentence.projectsName("other.evil"), "a place named as a project");
      probe.check(!matched(writes, /Exported/), "a place named as a project was written");
      await expectEmpty(probe, "other.evil", "a place named as a project");

      await reopenWith(probe, "save-to=download");
      const downloaded = await makeByDownload(probe, "Export MIDI…");
      probe.check(downloaded.name === "Untitled.mid", `the download is named ${downloaded.name}`);
      probe.check(downloaded.bytes.equals(expected), `the downloaded file is ${downloaded.bytes.length} bytes and not the native export's`);
      probe.check(!(await probe.read()).unsaved, "a downloaded export made the document unsaved");
      probe.check((await heldFiles(probe)) === 1, "the download is not the one Blob kept");
    },
  },

  "export-midi-large": {
    title: "Export MIDI of the most notes the export admits: written, its counts said; no frame from the command to its end over the bound or a quarter over Play's longest for the same project; both memories printed; a note more fails in the export's words",
    query: `generate=notes-${EXPORT_NOTE_LIMIT}&save-to=private`,
    deadlineSeconds: 300,
    async run(probe) {
      // Play hands the worker the same request, so its longest frame is what the page pays to send
      // this project: Firefox spends about a hundred milliseconds on it, Play or export alike.
      await toTheTransport(probe);
      const playedSince = await probe.page.evaluate(() => performance.now());
      await probe.press("Space", "Space, the large project");
      await untilPhase(probe, "playing", "Play of the large project", 60000);
      const playLongest = await longestFrame(probe, playedSince);
      await probe.press("Space", "Space, stopping the large project");
      await untilPhase(probe, "stopped", "Stop of the large project", 10000);
      probe.log(`    Play of the large project: longest frame ${Math.round(playLongest)} ms`);
      const before = await wasmMebibytes(probe);
      const since = await probe.page.evaluate(() => performance.now());
      const writes = await makeToAPrivateFile(probe, "Export MIDI…", "large.mid", sentence.exported("large.mid"), "the large export");
      probe.check(matched(writes, new RegExp(`Exported ${EXPORT_NOTE_LIMIT} notes from 1 tracks to large\\.mid\\.`)), `the large export's counts: ${JSON.stringify(writes.slice(-2))}`);
      const longest = await longestFrame(probe, since);
      const state = await published(probe);
      probe.log(`    the large export: longest frame ${Math.round(longest)} ms; wasm memory ${before.toFixed(1)} → ${(Number(state.wasmMemory) / 1048576).toFixed(1)} MiB; the worker's ${(Number(state.workerMemory ?? 0) / 1048576).toFixed(1)} MiB; ${await privateSize(probe, "large.mid")} bytes`);
      const allowed = Math.max(FRAME_BOUND_MILLISECONDS, playLongest * 1.25);
      probe.check(longest <= allowed, `a frame from Export MIDI to its end took ${Math.round(longest)} ms, over ${Math.round(allowed)}`);

      await openWith(probe, `generate=notes-${EXPORT_NOTE_LIMIT + 1}&save-to=private`);
      const over = await makeToAPrivateFile(probe, "Export MIDI…", "over.mid", sentence.couldNotExport, "a note more than the export admits");
      probe.check(matched(over, `${sentence.couldNotExport}MIDI export is too large for the engine`), `a note more failed otherwise: ${JSON.stringify(over.slice(-2))}`);
      await expectEmpty(probe, "over.mid", "the export that failed");
    },
  },

  "export-midi-says-what-stays": {
    title: "Export MIDI of native-only automation: the notice that it stays in the project, written and downloaded",
    fixture: "native-only-automation",
    query: "save-to=private",
    async run(probe) {
      const notice = sentence.nativeOnly(3);
      const writes = await makeToAPrivateFile(probe, "Export MIDI…", "automated.mid", sentence.exported("automated.mid"));
      probe.check(matched(writes, `Exported 3 notes from 1 tracks to automated.mid.${notice}`), `the written export did not give the notice: ${JSON.stringify(writes.slice(-2))}`);
      await reopenWith(probe, "save-to=download");
      const downloaded = await makeByDownload(probe, "Export MIDI…");
      probe.check(matched(downloaded.writes, `Downloading Untitled.mid: 3 notes from 1 tracks${notice}`), `the download did not give the notice: ${JSON.stringify(downloaded.writes.slice(-2))}`);
    },
  },

  "export-midi-of-what-cannot-be": {
    title: "Export MIDI of 20,000 notes in 20,000 parts fails at the worker's maximum in a render's words, the page alive and its edit kept, every frame but the one that ends the full worker within the bound; of sixteen melodic tracks in the export's words; of 100,000 parts too short to keep a note, stopped by Space if not ended in five seconds; frames within the bound and Play working after each",
    query: "generate=parts-20000-of-20000-notes&save-to=private",
    deadlineSeconds: 400,
    async run(probe) {
      await edit(probe, "an edit before the export");
      await nameTheNextPrivateFile(probe, "huge.mid");
      let pressed = await makeFromTheMenu(probe, "Export MIDI…");
      let since = await probe.page.evaluate(() => performance.now());
      let writes = await untilMatched(probe, sentence.couldNotExport, "the export past the worker's maximum", writesOf(pressed), 300000);
      probe.check(matched(writes, `${sentence.couldNotExport}${sentence.outOfMemory}`), `the export past the worker's maximum failed otherwise: ${JSON.stringify(writes.slice(-2))}`);
      // The frame in which the page ends the worker at its maximum is printed and not bounded:
      // Chromium tears down a full worker's memory on the page's thread, the browser's own work,
      // which no code of the page's can shorten or move. Every other frame keeps the bound.
      const endedAt = Number((await published(probe)).workerEndedAt);
      const { ending, longest: otherwise } = await framesBesideAnEnding(probe, since, endedAt);
      probe.log(`    20,000 × 20,000: the frame that ended the worker ${Math.round(ending)} ms; the longest other frame after the command's to the failure ${Math.round(otherwise)} ms, ${JSON.stringify(await framesOver(probe, since))} over the bound; the browser's resident memory after ${Math.round(browserResidentKibibytes() / 1024)} MiB`);
      probe.check(Number.isFinite(endedAt) && endedAt >= since, "the page did not say when it ended the worker");
      probe.check(otherwise <= FRAME_BOUND_MILLISECONDS, `a frame of the export past the worker's maximum, not the one that ended it, took ${Math.round(otherwise)} ms`);
      let longest;
      probe.check((await probe.read()).unsaved, "the edit made before the failed export is gone");
      await expectEmpty(probe, "huge.mid", "the export that failed");
      await expectPlayWorks(probe, "after the export past the worker's maximum");

      await openWith(probe, "generate=sixteen-melodic-tracks&save-to=private");
      writes = await makeToAPrivateFile(probe, "Export MIDI…", "sixteen.mid", sentence.couldNotExport, "sixteen melodic tracks");
      probe.check(matched(writes, `${sentence.couldNotExport}project has `), `sixteen melodic tracks failed otherwise: ${JSON.stringify(writes.slice(-2))}`);
      await expectPlayWorks(probe, "after sixteen melodic tracks");

      await openWith(probe, "generate=parts-100000-too-short&save-to=private");
      await nameTheNextPrivateFile(probe, "short.mid");
      pressed = await makeFromTheMenu(probe, "Export MIDI…");
      since = await probe.page.evaluate(() => performance.now());
      writes = await untilMatched(probe, sentence.exporting, "the export of parts too short", writesOf(pressed));
      const began = Date.now();
      while (!matched(writes, /Exported|Could not export/) && Date.now() - began < 5000) {
        await wait(100);
        writes.push(...(await probe.read()).writes.map(plain));
      }
      if (!matched(writes, /Exported|Could not export/)) {
        const stopped = await probe.press("Space", "Space, five seconds into the export");
        writes = await untilMatched(probe, /Export stopped\.|Exported|Could not export/, "Space during the export", writesOf(stopped), ANSWER_MILLISECONDS);
        if (matched(writes, sentence.exportStopped)) {
          probe.log(`    100,000 parts too short: stopped by Space after five seconds`);
        } else {
          // The export ended on its own as Space was pressed, and Space, the document's again,
          // played: the playback is stopped.
          probe.log(`    100,000 parts too short: ended on its own at five seconds: ${JSON.stringify(writes.slice(-1))}`);
          await writesFor(probe, 300);
          if ((await transportPhase(probe)) !== "stopped") {
            await probe.press("Space", "Space, stopping what the late Space played");
            await untilPhase(probe, "stopped", "the playback the late Space began", 10000);
          }
        }
      } else {
        probe.log(`    100,000 parts too short: ended within five seconds: ${JSON.stringify(writes.slice(-1))}`);
      }
      longest = await longestFrame(probe, since);
      const shortEndedAt = Number((await published(probe)).workerEndedAt);
      const beside = await framesBesideAnEnding(probe, since, shortEndedAt);
      probe.log(`    100,000 parts too short: the longest frame ${Math.round(longest)} ms; the frame that ended the worker, ${Math.round(shortEndedAt - since)} ms after the command, ${Math.round(beside.ending)} ms; the longest other ${Math.round(beside.longest)} ms; over 30 ms: ${JSON.stringify(await probe.page.evaluate((from) => window.midiEvilAudio.framesOver(30, from), since))}`);
      probe.check(longest <= FRAME_BOUND_MILLISECONDS, `a frame of the export of parts too short took ${Math.round(longest)} ms`);
      await expectPlayWorks(probe, "after the export of parts too short");
    },
  },

  "export-midi-with-a-muted-patch": {
    title: "Export MIDI of a muted track on a patch file the application holds: the native export's bytes",
    fixture: "missing-patch-muted",
    query: "give=patch&save-to=download",
    async run(probe) {
      const downloaded = await makeByDownload(probe, "Export MIDI…");
      const expected = readFileSync(MUTED_PATCH_EXPORT);
      probe.check(downloaded.bytes.equals(expected), `the export is ${downloaded.bytes.length} bytes and not the native export's ${expected.length}`);
    },
  },

  "export-then-save": {
    title: "After an export and after a WAV, written: Save asks where when the document has no place, then writes to its own; the made files are as they were made",
    fixture: "bach",
    query: "save-to=private",
    async run(probe) {
      await makeToAPrivateFile(probe, "Export MIDI…", "made.mid", sentence.exported("made.mid"));
      const exported = await privateBytes(probe, "made.mid");
      await nameTheNextPrivateFile(probe, "bach.evil");
      let pressed = await save(probe, "Control+S after the export");
      await untilWritten(probe, files.saved("bach.evil"), "the Save after the export", writesOf(pressed));
      probe.check((await privateBytes(probe, "made.mid")).equals(exported), "the Save after the export changed the exported file");
      const saved = JSON.parse(await privateText(probe, "bach.evil"));
      probe.check(saved.tracks.length === 2, "the Save after the export did not write the project");

      await edit(probe, "an edit before the WAV");
      await makeToAPrivateFile(probe, "Render WAV…", "made.wav", sentence.rendered("made.wav"));
      const rendered = await privateBytes(probe, "made.wav");
      pressed = await save(probe, "Control+S after the WAV");
      await untilWritten(probe, files.saved("bach.evil"), "the Save after the WAV, to the document's own place", writesOf(pressed));
      probe.check((await privateBytes(probe, "made.wav")).equals(rendered), "the Save after the WAV changed the WAV");
      probe.check(!(await probe.read()).unsaved, "the Save after the WAV left the document unsaved");
    },
  },

  "make-a-file-when-the-picker-refuses": {
    title: "A picker that refuses on a page that is not framed ends the command in its sentence and turns nothing, and refused again in a row, by Save, turns the visit to downloads; framed, it downloads, the refusal said before the stage",
    fixture: "bach",
    query: "picker=refuses",
    savesBy: ["writing"],
    async run(probe) {
      const pressed = await makeFromTheMenu(probe, "Export MIDI…");
      let writes = await untilWritten(probe, sentence.pickerWouldNotAsk("Untitled.mid"), "the unframed refusal", writesOf(pressed));
      writes.push(...(await writesFor(probe, 1000)));
      probe.check(!saidIn(writes, sentence.exporting) && !matched(writes, /Downloading/), `the unframed refusal made a file: ${JSON.stringify(writes)}`);
      probe.check((await published(probe)).savesBy === "writing", "the unframed refusal turned the visit to downloads");
      // The next command to ask for a place, Save, is refused again in a row: it downloads.
      const saveDownloaded = probe.page.waitForEvent("download", { timeout: 30000 });
      const saving = await save(probe, "Control+S after the refusal");
      writes = await untilWritten(probe, files.pickerRefused, "the second refusal in a row", writesOf(saving));
      await saveDownloaded;
      probe.check(!saidIn(writes, sentence.pickerWouldNotAsk("bach.evil")), "the second refusal in a row asked for a place again");
      probe.check((await published(probe)).savesBy !== "writing", "the second refusal in a row did not turn the visit to downloads");
      await untilWritten(probe, files.wasItKept("bach.evil"), "the Save's download", writes);
      await answerNo(probe, "the Save's kept-question");

      await reopenWith(probe, "picker=refuses&framed=yes");
      const downloaded = await makeByDownload(probe, "Export MIDI…");
      writes = downloaded.writes;
      probe.check(saidBefore(writes, files.pickerRefused, sentence.exporting), `the framed refusal was not said before the stage: ${JSON.stringify(writes)}`);
      probe.check(downloaded.bytes.equals(readFileSync(BACH_EXPORT)), "the framed refusal's download is not the native export's bytes");
    },
  },

  "render-wav": {
    title: "Render WAV by writing and by download: bach's bytes equal the bytes made in place; the sentence; a project's name refused",
    fixture: "bach",
    query: "save-to=private",
    async run(probe) {
      const writes = await makeToAPrivateFile(probe, "Render WAV…", "bach.wav", sentence.rendered("bach.wav"));
      probe.check(saidBefore(writes, sentence.rendering, "Rendered"), `the render's stage was not said before its end: ${JSON.stringify(writes)}`);
      const written = await privateBytes(probe, "bach.wav");
      probe.check((await heldFiles(probe)) === 0, "the rendered file is still held");
      await makeToAPrivateFile(probe, "Render WAV…", "song.evil", sentence.projectsName("song.evil"), "a place named as a project");

      await reopenWith(probe, "save-to=download");
      const downloaded = await makeByDownload(probe, "Render WAV…");
      probe.check(downloaded.name === "Untitled.wav", `the download is named ${downloaded.name}`);
      probe.check(written !== null && downloaded.bytes.equals(written), "the written and the downloaded WAV differ");

      await reopenWith(probe, "save-to=download&render=in-place");
      const inPlace = await makeByDownload(probe, "Render WAV…", "the WAV made in place");
      probe.check(inPlace.bytes.equals(downloaded.bytes), `the worker's WAV (${downloaded.bytes.length} bytes) is not the one made in place (${inPlace.bytes.length} bytes)`);
      probe.log(`    bach's WAV: ${downloaded.bytes.length} bytes, ${wavFrames(downloaded.bytes)} frames, equal to the bytes made in place`);
    },
  },

  "render-section-wav": {
    title: "Render section WAV of bach's first three bars: Section.wav offered, and only the range's frames",
    fixture: "bach",
    query: "save-to=download",
    async run(probe) {
      const whole = await makeByDownload(probe, "Render WAV…");
      await setTheSection(probe, 3);
      const section = await makeByDownload(probe, "Render section WAV…");
      probe.check(section.name === "Section.wav", `the section is offered as ${section.name}`);
      const sectionFrames = wavFrames(section.bytes);
      probe.log(`    the section: ${sectionFrames} frames of the whole's ${wavFrames(whole.bytes)}`);
      // Three bars of four beats at 64 beats a minute, at 48 kHz.
      const rangeFrames = 3 * 4 * (60 / 64) * 48000;
      probe.check(sectionFrames === rangeFrames, `the section has ${sectionFrames} frames, not the range's ${rangeFrames}`);
    },
  },

  "render-wav-stopped": {
    title: "Space during a long render: the render's stopped sentence, the file empty, the may-be-empty sentence, no Blob held; and none held after a render written",
    fixture: "one-track-at-the-wav-limit",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      await nameTheNextPrivateFile(probe, "stopped.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.rendering, "the long render", writesOf(pressed));
      const stopped = await probe.press("Space", "Space, during the render");
      const writes = await untilWritten(probe, sentence.renderStopped, "Space", writesOf(stopped));
      await untilWritten(probe, sentence.mayBeEmpty("stopped.wav"), "the stopped render's place", writes);
      await expectEmpty(probe, "stopped.wav", "the stopped render");
      probe.check((await heldFiles(probe)) === 0, "a Blob is held after the stopped render");

      await nameTheNextPrivateFile(probe, "cancelled.wav");
      const again = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.rendering, "the render to cancel", writesOf(again));
      // From the toolbar's start, where the transport's button is a few presses on.
      await probe.pressUntil("Tab", "CANCEL, button");
      const cancelled = await probe.press("Enter", "Enter on CANCEL, during the render");
      await untilWritten(probe, sentence.mayBeEmpty("cancelled.wav"), "CANCEL", writesOf(cancelled));
      await expectEmpty(probe, "cancelled.wav", "the cancelled render");
      probe.check((await heldFiles(probe)) === 0, "a Blob is held after the cancelled render");

      const url = new URL(probe.url);
      url.searchParams.set("fixture", "bach");
      await probe.open(url.toString());
      await makeToAPrivateFile(probe, "Render WAV…", "whole.wav", sentence.rendered("whole.wav"));
      await writesFor(probe, 500);
      probe.check((await heldFiles(probe)) === 0, "a Blob is held after a render written");
    },
  },

  "render-wav-over-a-changed-file": {
    title: "A place changed by another while the WAV is made: the Replace question; No leaves it as the other left it and says nothing of empty",
    fixture: "one-track-at-the-wav-limit",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      await nameTheNextPrivateFile(probe, "changed.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.rendering, "the render", writesOf(pressed));
      await writePrivate(probe, "changed.wav", "another's content");
      const writes = await untilWritten(probe, sentence.changedQuestion("changed.wav"), "the render over a changed file", [], MADE_MILLISECONDS);
      await expectQuestion(probe, writes, sentence.changedQuestion("changed.wav"), "the Replace question");
      const kept = await answerNo(probe, "the Replace question");
      const after = [...writesOf(kept), ...(await writesFor(probe, 800))];
      probe.check(!saidIn(after, sentence.mayBeEmpty("changed.wav")), `No said the file may be empty: ${JSON.stringify(after)}`);
      probe.check((await privateText(probe, "changed.wav")) === "another's content", "No did not leave the file as the other left it");
      probe.check((await heldFiles(probe)) === 0, "a Blob is held after No");
    },
  },

  "render-wav-then-play": {
    title: "Play and Record while the place is asked for start nothing; a Save during the slow write is refused in the write's words; New during the write lets it finish",
    fixture: "bach",
    query: "save-to=private&place=slow&write=slow",
    async run(probe) {
      await nameTheNextPrivateFile(probe, "held.wav");
      await makeFromTheMenu(probe, "Render WAV…");
      const played = await probe.press("Space", "Space while the place is asked for");
      await untilWritten(probe, sentence.choosingWhere("Untitled.wav"), "Play while the place is asked for", writesOf(played));
      probe.check((await published(probe)).transportPhase === "stopped", "Play started while the place was asked for");
      await probe.pressUntil("Tab", "Record, toggle button");
      const recorded = await probe.press("Enter", "Enter on Record while the place is asked for");
      await untilWritten(probe, sentence.choosingWhere("Untitled.wav"), "Record while the place is asked for", writesOf(recorded));
      probe.check(plain(recorded.current).startsWith("Record, toggle button"), `Record while the place is asked for left its button reading ${recorded.current}`);
      await writesFor(probe, 300);
      probe.check((await published(probe)).transportPhase === "stopped", "Record began a take while the place was asked for");
      await gateWordFor(probe, "place");
      // Saved again until the render has become the held write, which takes Firefox longer; until
      // then each Save is refused in the words of the stage the file is at.
      const giveUpAt = Date.now() + 60000;
      for (;;) {
        const saved = await save(probe, "Control+S during the write");
        const writes = [...writesOf(saved), ...(await writesFor(probe, 1500))];
        if (saidIn(writes, sentence.stillWriting("held.wav"))) break;
        // The stage names the file offered, and the file chosen once the choice has arrived.
        const choosing = saidIn(writes, sentence.choosingWhere("Untitled.wav")) || saidIn(writes, sentence.choosingWhere("held.wav"));
        const refused = choosing || saidIn(writes, sentence.stillRendering("held.wav"));
        probe.check(refused, `Save before the write was not refused in its stage's words: ${JSON.stringify(writes)}`);
        if (Date.now() > giveUpAt) {
          probe.check(false, "the render did not become the held write within a minute");
          return;
        }
      }
      const created = await newProject(probe);
      await gateWordFor(probe, "write");
      await untilMatched(probe, sentence.rendered("held.wav"), "the write after New", writesOf(created));
      probe.check((await privateSize(probe, "held.wav")) > 44, "the write New let finish is not whole");
    },
  },

  "render-wav-at-the-limit": {
    title: "WAVs as long as the term admits, by download — one track, the longest quiet section, four tracks of chords, and the chords again while the last is kept: the application's memory where it was within the request and 1 MiB, the worker's peak within its limit, one Blob held after each; the memories printed",
    fixture: "one-track-at-the-wav-limit",
    query: "save-to=download",
    deadlineSeconds: 400,
    async run(probe) {
      const renders = [
        { fixture: "one-track-at-the-wav-limit", item: "Render WAV…", minutes: 1156 / 120, playFirst: true },
        { fixture: "quiet-for-a-section", item: "Render section WAV…", minutes: QUIET_SECTION_END_BAR / 30, section: QUIET_SECTION_END_BAR, playFirst: true },
        { fixture: "chords-at-the-wav-limit", item: "Render WAV…", minutes: (160 * 2.5) / 60, playFirst: true },
        { fixture: "chords-at-the-wav-limit", item: "Render WAV…", minutes: (160 * 2.5) / 60, again: true },
      ];
      for (const render of renders) {
        const turn = `${render.fixture}${render.again ? ", again while the last download is kept" : ""}`;
        if (!render.again) await openWith(probe, `fixture=${render.fixture}&save-to=download`);
        if (render.section) await setTheSection(probe, render.section);
        let renderPeak = null;
        if (render.playFirst) {
          await toTheTransport(probe);
          await probe.press("Space", `Space, ${render.fixture}'s render`);
          await untilPhase(probe, "playing", `Play of ${render.fixture}`);
          renderPeak = Number((await published(probe)).workerMemory ?? 0) / 1048576;
          await probe.press("Space", "Space, stopping the playback");
          await untilPhase(probe, "stopped", "Stop", 5000);
        }
        const requestMebibytes = statSync(join(probes, "fixtures", `${render.fixture}.evil`)).size / 1048576;
        const before = await wasmMebibytes(probe);
        const residentBefore = Math.round(browserResidentKibibytes() / 1024);
        const mostResident = sampleResident();
        const since = await probe.page.evaluate(() => performance.now());
        const downloaded = await makeByDownload(probe, render.item, `${turn}: the WAV at the limit`);
        const longest = await longestFrame(probe, since);
        const residentMost = mostResident();
        const after = await wasmMebibytes(probe);
        const state = await published(probe);
        const wavPeak = Number(state.workerMemory ?? 0) / 1048576;
        const measured = renderPeak === null ? "" : `; Play's worker peaked at ${renderPeak.toFixed(1)} MiB, so the WAV's bytes cost ${((wavPeak - renderPeak) / render.minutes).toFixed(2)} MiB a minute of ${render.minutes.toFixed(2)}`;
        probe.log(`    ${turn}: ${downloaded.bytes.length} bytes, ${wavFrames(downloaded.bytes)} frames; longest frame ${Math.round(longest)} ms; wasm memory ${before.toFixed(1)} → ${after.toFixed(1)} MiB; the worker's peak ${wavPeak.toFixed(1)} MiB${measured}; the browser's resident memory ${residentBefore} MiB before, at most ${residentMost} MiB through the making, posting and download, ${Math.round(browserResidentKibibytes() / 1024)} MiB after`);
        probe.check(after - before <= requestMebibytes + 1, `${turn}: the application's wasm memory grew by ${(after - before).toFixed(1)} MiB, more than the request's ${requestMebibytes.toFixed(1)} and 1`);
        probe.check(wavPeak <= WORKER_LIMIT_MEBIBYTES, `${turn}: the worker peaked at ${wavPeak.toFixed(1)} MiB, over its ${WORKER_LIMIT_MEBIBYTES}`);
        probe.check(Number(state.heldFiles) === 1, `${turn}: ${state.heldFiles} Blobs held, not the one download kept`);
        if (render.fixture === "one-track-at-the-wav-limit") {
          probe.check(longest <= FRAME_BOUND_MILLISECONDS, `${turn}: a frame from Render WAV to its end took ${Math.round(longest)} ms`);
        }
      }
    },
  },

  "render-wav-while-rendering": {
    title: "Render WAV while Play renders or hands its sound over is refused in the render's words, and the render goes on",
    fixture: "one-track-at-the-limit",
    // The hand-over slowed, so the render is still Play's when the menu's command arrives,
    // however soon the worker finishes.
    query: "save-to=private&hand-over-every=60",
    async run(probe) {
      await toTheTransport(probe);
      await probe.press("Space", "Space, a long render");
      await untilPhase(probe, "rendering", "Play", 5000);
      await nameTheNextPrivateFile(probe, "refused.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.renderingFirst, "Render WAV while rendering", writesOf(pressed));
      probe.check((await privateSize(probe, "refused.wav")) === null, "a place was asked for while Play rendered");
      const phase = await transportPhase(probe);
      probe.check(phase === "rendering" || phase === "handing-over", `the render Render WAV refused did not go on: the transport is ${phase}`);
      await toTheTransport(probe);
      await probe.press("Space", "Space, stopping");
      await untilPhase(probe, "stopped", "Stop", 10000);
    },
  },

  "render-wav-while-playing": {
    title: "Render WAV while bach plays: the playback stopped, the WAV made",
    fixture: "bach",
    query: "save-to=private",
    async run(probe) {
      await toTheTransport(probe);
      await probe.press("Space", "Space, bach");
      await untilPhase(probe, "playing", "Play");
      await nameTheNextPrivateFile(probe, "playing.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      probe.check((await transportPhase(probe)) === "stopped", "the playback was not stopped by Render WAV");
      await untilMatched(probe, sentence.rendered("playing.wav"), "the WAV made over the playback", writesOf(pressed));
    },
  },

  "render-wav-during-a-take": {
    title: "Render WAV during a take is refused in the take's words, and the take goes on",
    fixture: "clean",
    query: "save-to=private",
    async run(probe) {
      await record(probe);
      await nameTheNextPrivateFile(probe, "take.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.recordingFirst, "Render WAV during a take", writesOf(pressed));
      probe.check((await privateSize(probe, "take.wav")) === null, "a place was asked for during the take");
      probe.check((await transportPhase(probe)) === "recording", "the take did not go on");
      await stopTake(probe);
    },
  },

  "render-wav-too-much": {
    title: "A WAV too long for the worker, sounding or of a long quiet section, is refused before a place is asked for; Play of one-track-at-the-limit still plays",
    fixture: "one-track-at-the-limit",
    query: "save-to=private",
    async run(probe) {
      await nameTheNextPrivateFile(probe, "long.wav");
      let pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.tooMuch, "a sounding WAV too long", writesOf(pressed));
      probe.check((await privateSize(probe, "long.wav")) === null, "a place was asked for the WAV too long");
      await toTheTransport(probe);
      await probe.press("Space", "Space, one-track-at-the-limit");
      await untilPhase(probe, "playing", "Play of one-track-at-the-limit");
      await probe.press("Space", "Space, stopping the playback");
      await untilPhase(probe, "stopped", "Stop", 5000);

      await openWith(probe, "fixture=quiet-for-a-section&save-to=private");
      await setTheSection(probe, QUIET_SECTION_END_BAR + 1);
      await nameTheNextPrivateFile(probe, "silence.wav");
      pressed = await makeFromTheMenu(probe, "Render section WAV…");
      await untilWritten(probe, sentence.tooMuch, "a quiet section too long", writesOf(pressed));
      probe.check((await privateSize(probe, "silence.wav")) === null, "a place was asked for the quiet section too long");
    },
  },

  "export-a-new-name": {
    title: "A place whose file is not there when chosen: written with no question; one another makes while the WAV is made: the Replace question, chosen's words",
    fixture: "bach",
    query: "save-to=private&place=absent",
    deadlineSeconds: 300,
    async run(probe) {
      const writes = await makeToAPrivateFile(probe, "Export MIDI…", "fresh.mid", sentence.exported("fresh.mid"));
      probe.check(!saidIn(writes, "File changed"), `the new name was asked about: ${JSON.stringify(writes)}`);
      const bytes = await privateBytes(probe, "fresh.mid");
      probe.check(bytes !== null && bytes.equals(readFileSync(BACH_EXPORT)), "the export to a new name is not the native export's bytes");

      await openWith(probe, "fixture=one-track-at-the-wav-limit&save-to=private&place=absent");
      await nameTheNextPrivateFile(probe, "late.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.rendering, "the render", writesOf(pressed));
      probe.check((await privateSize(probe, "late.wav")) === null, "the chosen file is there before it is written");
      await writePrivate(probe, "late.wav", "another's content");
      const asked = await untilWritten(probe, sentence.changedQuestion("late.wav"), "a file made by another while the WAV was made", [], MADE_MILLISECONDS);
      await expectQuestion(probe, asked, sentence.changedQuestion("late.wav"), "the Replace question");
      const kept = await answerNo(probe, "the Replace question");
      await untilWritten(probe, sentence.nothingRendered, "No", writesOf(kept));
      probe.check((await privateText(probe, "late.wav")) === "another's content", "No did not leave the other's file");
    },
  },

  "one-at-a-time-more": {
    title: "One file operation at a time: at each stage of a made file, Export, Render, Save and Import start nothing in the stage's words; a made file refused during an import's read and a Save's write; an Import given during a made file waits for it",
    fixture: "bach",
    query: "save-to=private&place=slow&write=slow",
    deadlineSeconds: 400,
    async run(probe) {
      const refusedBy = async (stageSentence, label) => {
        for (const item of ["Export MIDI…", "Render WAV…"]) {
          const pressed = await makeFromTheMenu(probe, item);
          await untilWritten(probe, stageSentence, `${item} ${label}`, writesOf(pressed));
        }
        const saving = await save(probe, `Control+S ${label}`);
        await untilWritten(probe, stageSentence, `Save ${label}`, writesOf(saving));
      };
      // Asked: the place held for the gate's word.
      await nameTheNextPrivateFile(probe, "held.mid");
      await makeFromTheMenu(probe, "Export MIDI…");
      await refusedBy(sentence.choosingWhere("Untitled.mid"), "while the place is asked for");
      // Written: the write held for the gate's word.
      await gateWordFor(probe, "place");
      await untilMatched(probe, sentence.exporting, "the export, once placed");
      await writesFor(probe, 1500);
      await refusedBy(sentence.stillWriting("held.mid"), "during the write");
      // An import given now waits for the write, then imports.
      const chooser = await beginImport(probe);
      await chooser.setFiles(made("bach.mid", readFileSync(BACH_MIDI)));
      const waited = await writesFor(probe, 800);
      probe.check(!saidIn(waited, "Import"), `the import began during the write: ${JSON.stringify(waited)}`);
      await gateWordFor(probe, "write");
      const released = await untilMatched(probe, sentence.exported("held.mid"), "the write released");
      await untilWritten(probe, sentence.imported("bach.mid", 2), "the import that waited", released);

      // Made: the longest WAV admitted, begun again for each command, since it can end in the time
      // three commands take.
      for (const command of ["Export MIDI…", "Render WAV…", "Save"]) {
        await openWith(probe, "fixture=one-track-at-the-wav-limit&save-to=private");
        await nameTheNextPrivateFile(probe, "long.wav");
        const rendering = await makeFromTheMenu(probe, "Render WAV…");
        await untilWritten(probe, sentence.rendering, "the long render", writesOf(rendering));
        const pressed = command === "Save" ? await save(probe, "Control+S while the WAV is made") : await makeFromTheMenu(probe, command);
        await untilWritten(probe, sentence.stillRendering("long.wav"), `${command} while the WAV is made`, writesOf(pressed));
        await probe.press("Space", "Space, stopping the render");
      }

      // A made file during an import's read and during a Save's write.
      await openWith(probe, "fixture=bach&save-to=private&read=slow");
      const importing = await beginImport(probe);
      await importing.setFiles(made("bach.mid", readFileSync(BACH_MIDI)));
      await untilWritten(probe, sentence.importing("bach.mid"), "the slow read");
      for (const item of ["Export MIDI…", "Render WAV…"]) {
        const pressed = await makeFromTheMenu(probe, item);
        await untilWritten(probe, sentence.stillReading("bach.mid"), `${item} during the read`, writesOf(pressed));
      }
      await gateWordRead(probe);
      await openWith(probe, "fixture=bach&save-to=private&write=slow");
      await nameTheNextPrivateFile(probe, "bach.evil");
      // Into the editor first: on a page nothing has yet focused, Control+S reaches nothing.
      await enterTheEditor(probe);
      await save(probe, "Control+S, a slow write");
      await writesFor(probe, 800);
      for (const item of ["Export MIDI…", "Render WAV…"]) {
        const pressed = await makeFromTheMenu(probe, item);
        await untilWritten(probe, sentence.stillSaving("bach.evil"), `${item} during the Save's write`, writesOf(pressed));
      }
      await gateWordFor(probe, "write");
    },
  },

  "a-look-fails": {
    title: "A chosen place whose look fails, and one whose look never answers: the sentence, the may-be-empty sentence, the command over",
    fixture: "bach",
    query: "save-to=private&look-at-choice=fails",
    async run(probe) {
      let writes = await makeToAPrivateFile(probe, "Export MIDI…", "looked.mid", sentence.couldNotLook("looked.mid"), "a look that fails");
      await untilWritten(probe, sentence.mayBeEmpty("looked.mid"), "the failed look's place", writes);
      probe.check(!saidIn(writes, sentence.exporting), "the export went on after the look failed");
      await reopenWith(probe, "save-to=private&look-at-choice=never&files-deadline-ms=1500");
      writes = await makeToAPrivateFile(probe, "Export MIDI…", "never.mid", sentence.couldNotLook("never.mid"), "a look that never answers");
      await untilWritten(probe, sentence.mayBeEmpty("never.mid"), "the unanswered look's place", writes);
      const again = await makeToAPrivateFile(probe, "Export MIDI…", "after.mid", /Could not look at after\.mid|Exported/, "the next export");
      probe.check(again.length > 0, "the command after the unanswered look did not run");
    },
  },

  "a-file-abandoned": {
    title: "An export's and a WAV's write past the deadline: the sentence; that file refused for a later one and another made meanwhile; released, each lands whole and its body is let go",
    fixture: "bach",
    query: "save-to=private&write=never&files-deadline-ms=1500",
    async run(probe) {
      await makeToAPrivateFile(probe, "Export MIDI…", "slow.mid", sentence.couldNotConfirm("slow.mid"), "the export's write past its deadline");
      let writes = await makeToAPrivateFile(probe, "Render WAV…", "slow.wav", sentence.couldNotConfirm("slow.wav"), "the WAV's write past its deadline");
      probe.check((await published(probe)).abandonedWrites === "2", "the abandoned writes are not kept");
      writes = await makeToAPrivateFile(probe, "Render WAV…", "slow.wav", sentence.stillWrittenByAnEarlierSave("slow.wav"), "the same file again");
      await makeToAPrivateFile(probe, "Export MIDI…", "slow.mid", sentence.stillWrittenByAnEarlierSave("slow.mid"), "the export's file again");
      const other = await makeToAPrivateFile(probe, "Export MIDI…", "other.mid", /Exported|Could not confirm that other\.mid/, "another file meanwhile");
      await gateWordFor(probe, "write");
      writes = await untilWritten(probe, sentence.landedAfterAll("slow.wav"), "the released write", [], MADE_MILLISECONDS);
      writes = await untilWritten(probe, sentence.landedAfterAll("slow.mid"), "the export's released write", writes, MADE_MILLISECONDS);
      // Written past its deadline too, other.mid holds its body until its own write lands.
      if (matched(other, sentence.couldNotConfirm("other.mid"))) {
        await untilWritten(probe, sentence.landedAfterAll("other.mid"), "the other file's released write", writes, MADE_MILLISECONDS);
      }
      probe.check((await privateSize(probe, "slow.wav")) > 44, "the released write is not whole");
      probe.check((await privateBytes(probe, "slow.mid"))?.equals(readFileSync(BACH_EXPORT)), "the export's released write is not whole");
      probe.check((await heldFiles(probe)) === 0, "the abandoned write's body is held after it landed");
    },
  },

  "a-file-over-the-open-project": {
    title: "A project saved under a MIDI file's name, then Export MIDI to that same file: refused in its sentence and nothing of empty; the project's file as it was saved, the document saved, and its next Save to its own place",
    fixture: "bach",
    query: "save-to=private",
    async run(probe) {
      await edit(probe, "an edit before the project's save");
      await nameTheNextPrivateFile(probe, "song.mid");
      const saving = await save(probe, "Control+S, the project saved as song.mid");
      await untilWritten(probe, files.saved("song.mid"), "the project's save", writesOf(saving));
      const saved = await privateBytes(probe, "song.mid");
      const writes = await makeToAPrivateFile(probe, "Export MIDI…", "song.mid", sentence.openProjectsFile("song.mid"), "Export MIDI over the project's file", ANSWER_MILLISECONDS);
      writes.push(...(await writesFor(probe, 800)));
      probe.check(!matched(writes, sentence.mayBeEmpty("song.mid")) && !matched(writes, /Exported/), `the refusal said more: ${JSON.stringify(writes)}`);
      probe.check(saved !== null && (await privateBytes(probe, "song.mid"))?.equals(saved), "the project's file is not as it was saved");
      probe.check(!(await probe.read()).unsaved, "the refusal left the document unsaved");
      probe.check((await heldFiles(probe)) === 0, "a Blob is held after the refusal");
      // The roll is still the view, so the region chord comes back round to it.
      await probe.pressUntil("Alt+PageDown", "Piano roll", 6);
      await edit(probe, "an edit after the refusal");
      const again = await save(probe, "Control+S after the refusal");
      await untilWritten(probe, files.saved("song.mid"), "the next Save to the project's own place", writesOf(again));
      probe.check(!(await privateBytes(probe, "song.mid"))?.equals(saved), "the next Save did not write the project's own file");
    },
  },

  "a-file-abandoned-during-its-comparison": {
    title: "An export given up on while its place is looked at again: when the look answers, the write is said not to have finished, its body is let go, and the same file can be chosen again",
    fixture: "bach",
    query: "save-to=private&look-at-choice=slow&files-deadline-ms=1500",
    async run(probe) {
      await nameTheNextPrivateFile(probe, "late.mid");
      const exporting = await makeFromTheMenu(probe, "Export MIDI…");
      await untilMatched(probe, sentence.couldNotConfirm("late.mid"), "the export past its deadline during the look", writesOf(exporting), 30000);
      await gateWordFor(probe, "look");
      await untilWritten(probe, sentence.didNotFinish("late.mid"), "the look answered after the deadline", [], 30000);
      probe.check((await heldFiles(probe)) === 0, "the abandoned write's body is held after it settled");
      probe.check((await published(probe)).abandonedWrites === "0", "the abandoned write is kept after it settled");
      await nameTheNextPrivateFile(probe, "late.mid");
      const pressed = await makeFromTheMenu(probe, "Export MIDI…");
      // The look is held again; the word is given until it is looked for and the export ends.
      const said = writesOf(pressed);
      const until = Date.now() + MADE_MILLISECONDS;
      while (!matched(said, sentence.exported("late.mid")) && !matched(said, /Could not|still being written/) && Date.now() < until) {
        await gateWordFor(probe, "look");
        said.push(...(await writesFor(probe, 100)));
      }
      probe.check(matched(said, sentence.exported("late.mid")), `the same file chosen again was not written: ${JSON.stringify(said)}`);
      probe.check((await privateBytes(probe, "late.mid"))?.equals(readFileSync(BACH_EXPORT)), "the file chosen again is not the native export's bytes");
      probe.check((await heldFiles(probe)) === 0, "the export's body is held after it was written");
    },
  },

  "leaving-while-a-file-is-made": {
    title: "A clean document: the page asks before it is left during a render and during a slow write; after, it does not",
    fixture: "one-track-at-the-wav-limit",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      await nameTheNextPrivateFile(probe, "leaving.wav");
      const pressed = await makeFromTheMenu(probe, "Render WAV…");
      await untilWritten(probe, sentence.rendering, "the render", writesOf(pressed));
      probe.check(await closingAsks(probe, "during a render"), "leaving during a render did not ask");
      await openWith(probe, "fixture=bach&save-to=private&write=slow");
      await nameTheNextPrivateFile(probe, "slow.mid");
      const exporting = await makeFromTheMenu(probe, "Export MIDI…");
      await untilWritten(probe, sentence.exporting, "the export", writesOf(exporting));
      await writesFor(probe, 1500);
      probe.check(await closingAsks(probe, "during a slow write"), "leaving during a slow write did not ask");
      await openWith(probe, "fixture=bach&save-to=private");
      await makeToAPrivateFile(probe, "Export MIDI…", "done.mid", sentence.exported("done.mid"));
      await probe.press("Escape", "Escape, the last input before the close");
      probe.check(!(await closingAsks(probe, "after the export")), "leaving after the export asked");
    },
  },

  "shown": {
    title: "The newly shown commands: each reached by Tab in the Project menu, named; Relink is not",
    fixture: "bach",
    async run(probe) {
      for (const item of ["Import MIDI…", "Export MIDI…", "Render WAV…", "Render section WAV…"]) {
        const reached = await projectMenu(probe, item);
        probe.check(plain(reached.current).startsWith(`${item}, button`), `Tab did not reach ${item}: ${reached.current}`);
        await probe.press("Escape", "Escape, closing the menu");
      }
      await projectMenu(probe, "Render section WAV…");
      let state = probe.last;
      for (let count = 0; count < 12; count += 1) {
        state = await probe.press("Tab", "Tab past the menu's last commands");
        probe.check(!plain(state.current).startsWith("Relink MIDI…"), "Tab reached Relink MIDI…, which the browser leaves out");
      }
    },
  },
};

// A Standard MIDI File of one track holding `notes` notes, each eight bytes of events.
function denseMidi(notes) {
  const events = Buffer.alloc(notes * 8 + 4);
  for (let index = 0; index < notes; index += 1) {
    const at = index * 8;
    events.set([0x00, 0x90, 60 + (index % 24), 0x40, 0x10, 0x80, 60 + (index % 24), 0x00], at);
  }
  events.set([0x00, 0xff, 0x2f, 0x00], notes * 8);
  const header = Buffer.from([0x4d, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xe0]);
  const trackHeader = Buffer.alloc(8);
  trackHeader.write("MTrk", 0, "ascii");
  trackHeader.writeUInt32BE(events.length, 4);
  return Buffer.concat([header, trackHeader, events]);
}

// The longest frame since `since` that ends after the page ended a worker at `endedAt` and begins
// within a bound of it, which is the frame the ending held whichever side of the tap's callback
// the ending fell; and the longest of every other frame since `since`.
function framesBesideAnEnding(probe, since, endedAt) {
  return probe.page.evaluate(([bound, from, ended]) => {
    const frames = window.midiEvilAudio.frames;
    const waits = [];
    for (let index = 1; index < frames.length; index += 1) {
      const [before, after] = [frames[index - 1], frames[index]];
      if (after.ran >= from) waits.push({ began: before.ran, ended: after.ran, took: Math.max(after.ran - before.ran, after.stamped - before.stamped) });
    }
    let ending = null;
    for (const wait of waits) {
      if (wait.ended >= ended && wait.began <= ended + bound && (ending === null || wait.took > ending.took)) ending = wait;
    }
    let longest = 0;
    for (const wait of waits) if (wait !== ending) longest = Math.max(longest, wait.took);
    return { ending: ending?.took ?? 0, longest };
  }, [FRAME_BOUND_MILLISECONDS, since, endedAt]);
}

// The frames since `since` longer than the bound, each with when it ended after `since`.
function framesOver(probe, since) {
  return probe.page.evaluate(([bound, from]) => window.midiEvilAudio.framesOver(bound, from), [FRAME_BOUND_MILLISECONDS, since]);
}

function gateWordRead(probe) {
  return gateWordFor(probe, "read");
}

function gateWordFor(probe, what) {
  return probe.page.evaluate((word) => window.midiEvilGateWord(word), what);
}

// The project the document is, and its place: the name as it was.
async function expectNameAndPlace(probe, name) {
  const named = await probe.pressUntil("Tab", "Project name");
  probe.check(plain(named.current).endsWith(`text field, ${name}`), `the open project is not ${name}: ${named.current}`);
  await probe.press("Escape");
}

export const MADE_FILES_ROWS = ROWS;

// What the zip group's rows and the sounds group's share with these.
export {
  expectPlayWorks, gateWordFor, makeByDownload, makeFromTheMenu, makeToAPrivateFile, openWith, privateBytes, privateSize,
  sentence as madeSentence, toTheTransport, untilMatched, untilPhase,
};
