// The zip group's rows: Track stems… and Arrangement parts…, each one zip the render worker writes
// into a file of the origin's private file system and the page writes or downloads as the `Blob`
// the disk backs. Each runs in a fresh page of the gate's bundle. A zip a row reads is read by the
// row's own reader, stored entries only, its directory held to its local headers and every CRC
// counted again; one written to disk is tested and extracted by `unzip`. An entry is proved against
// the same scope the native test of the same fixture renders, by the entries both read from one
// tracked file. web-app-probe.mjs runs them, in the zip group.

import { execFileSync } from "node:child_process";
import {
  closeSync, mkdirSync, openSync, readFileSync, readSync, readdirSync, rmSync, statSync, statfsSync, writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  ANSWER_MILLISECONDS, edit, nameTheNextPrivateFile, openFile, projectMenu, published, save, saidIn,
  sentence as files, untilWritten, wait, writesFor, writesOf,
} from "./web-app-files-rows.mjs";
import { expectPlayWorks, privateBytes, privateSize, sampleResident } from "./web-app-made-files-rows.mjs";
import { FRAME_BOUND_MILLISECONDS, longestFrame } from "./web-app-playing-rows.mjs";
import { browserResidentKibibytes } from "./web-app-worker-rows.mjs";

const probes = dirname(fileURLToPath(import.meta.url));
const repository = join(probes, "..", "..", "..");
// What the zip fixture's stems and parts hold: the batch, the name, the size and the CRC-32 of
// each entry as the desktop makes it and as wasm does. The worker crate's native test holds the
// desktop's column against the desktop's renders, and wasm-tests the wasm column the browser's
// zips are held to here: wasm's mathematics library rounds a few samples a step apart.
const ENTRIES = join(repository, "wasm-tests", "fixtures", "expected", "zip-four-tracks-entries.txt");
// The hostile names' entries, by batch, as the worker crate's native test holds them.
const HOSTILE_ENTRIES = join(repository, "wasm-tests", "fixtures", "expected", "zip-hostile-names-entries.txt");
// Where a row's zips are tested and extracted: under target/, never the machine's temporary
// directory, and removed when the row ends.
const UNZIPPED = join(repository, "target", "web-files", "zips");
// The private file system's directory the page keeps for made zips, as made_zips.rs names it.
const MADE_ZIPS = "made-zips";
const AN_HOUR_MILLISECONDS = 3600000;
// How long a removal is tried again for before it is left for later: a stopped worker's handle is
// free within about two seconds in Chromium.
const REMOVED_WITHIN_MILLISECONDS = 6000;
// How soon a stopped batch's worker is gone.
const STOPPED_WORKER_GONE_MILLISECONDS = 1000;
const MADE_MILLISECONDS = 180000;
// The command's frame, before its place is asked for, however much the project holds.
const COMMAND_FRAME_MILLISECONDS = 500;
// How far the whole browser may grow over a batch at a limit, as platform/zip.rs bounds it.
const GROWTH_BOUND_MEBIBYTES = 1024;
// The most the estimate lets one entry's render cost the worker, as platform/zip.rs bounds it.
const ENTRY_BOUND_MEBIBYTES = 768;
// What the estimate charges a minute of an entry rendered from the song's start, and the
// worker's base, as platform/zip.rs charges them.
const ENTRY_MEBIBYTES_A_MINUTE = 59.5 + 15.5 + 31.2;
const WORKER_BASE_MEBIBYTES = 2;
// The room a row at the bytes' limit needs on the disk under target/: the zip in the private
// file system, and its copy in the place or the downloads, with a gibibyte to spare.
const LIMIT_ROW_DISK_GIBIBYTES = 8;
// How long a batch at a limit may take: the specification's ten minutes for the many entries
// and the dense pattern, and twenty for 3 GiB, past which the row runs at 1 GiB instead.
const TEN_MINUTES_MILLISECONDS = 600000;
const AT_THE_LIMIT_MILLISECONDS = 1200000;

// The sentences crates/midi-evil/src/speech/files.rs says of the zips.
const sentence = {
  rendering: "Rendering in the background…",
  stems: (count, name) => `Rendered ${count} track stems to ${name}`,
  parts: (count, name) => `Rendered ${count} arrangement parts to ${name}`,
  downloading: (name, count) => `Downloading ${name}: ${count} track stems`,
  skipped: (count) => `, skipped ${count} with no notes`,
  controllers: "CC/RPN event(s) preserved for MIDI export but not rendered",
  nothing: "No track or arrangement part with notes to export.",
  tooLarge: (what, mebibytes) => `The ${what} would make a zip larger than the browser makes (${mebibytes} MiB).`,
  tooMany: (count, what) => `More than ${count} ${what}; the browser's zip does not hold them.`,
  noRoom: "Not enough room in the browser's storage to make the zip.",
  noStore: "This window keeps no storage to make a zip in; a normal window does.",
  stillWriting: (name) => `Still writing ${name} from before.`,
  tooMuch: "Too much to render in the browser build yet.",
  mayBeEmpty: (name) => `${name} may have been left empty.`,
  renderStopped: "Render stopped.",
  pageLeft: "the render stopped when the page was left",
  couldNotRender: "Could not render audio: ",
  openProjectsFile: (name) => `${name} is the open project's file; choose another.`,
  couldNotConfirm: (name) => `Could not confirm that ${name} was written: the write did not finish.`,
  landedAfterAll: (name) => `The earlier write of ${name} finished after all.`,
};

// A stored zip of `size` bytes read from its end record through its directory to each local
// header and each entry's bytes, every entry's CRC counted again: it yields each [from, length] it
// needs and is given the bytes there, so a Buffer in hand and a file in the page are read by the
// same checks. It returns the entries, each with where its bytes start, or the first way the zip
// is not one. The page is given its source, so it reaches nothing outside itself.
function* zipReading(size) {
  const table = Array.from({ length: 256 }, (_, index) => {
    let crc = index;
    for (let bit = 0; bit < 8; bit += 1) crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
    return crc >>> 0;
  });
  const crcOf = (bytes) => {
    let crc = 0xffffffff;
    for (let index = 0; index < bytes.length; index += 1) crc = table[(crc ^ bytes[index]) & 0xff] ^ (crc >>> 8);
    return (crc ^ 0xffffffff) >>> 0;
  };
  const latin1 = (bytes) => {
    let text = "";
    for (let index = 0; index < bytes.length; index += 1) text += String.fromCharCode(bytes[index]);
    return text;
  };
  const viewOf = (bytes) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const entries = [];
  const failed = (problem) => ({ problem, entries });
  if (size < 22) return failed(`${size} bytes are no zip`);
  const end = viewOf(yield [size - 22, 22]);
  if (end.getUint32(0, true) !== 0x06054b50) return failed("no end record where the zip ends");
  const count = end.getUint16(10, true);
  const directorySize = end.getUint32(12, true);
  const directoryOffset = end.getUint32(16, true);
  if (directoryOffset + directorySize !== size - 22) return failed("the directory does not end where the end record begins");
  const directoryBytes = yield [directoryOffset, directorySize];
  const directory = viewOf(directoryBytes);
  let at = 0;
  for (let index = 0; index < count; index += 1) {
    if (at + 46 > directorySize || directory.getUint32(at, true) !== 0x02014b50) return failed(`directory record ${index + 1} has no signature`);
    const method = directory.getUint16(at + 10, true);
    const time = directory.getUint16(at + 12, true);
    const date = directory.getUint16(at + 14, true);
    const crc = directory.getUint32(at + 16, true);
    const storedSize = directory.getUint32(at + 20, true);
    const entrySize = directory.getUint32(at + 24, true);
    const nameLength = directory.getUint16(at + 28, true);
    const local = directory.getUint32(at + 42, true);
    const name = latin1(directoryBytes.subarray(at + 46, at + 46 + nameLength));
    at += 46 + nameLength + directory.getUint16(at + 30, true) + directory.getUint16(at + 32, true);
    if (method !== 0 || storedSize !== entrySize) return failed(`${name} is not stored`);
    if (local + 30 > directoryOffset) return failed(`${name}'s local header is not before the directory`);
    const header = viewOf(yield [local, 30]);
    if (header.getUint32(0, true) !== 0x04034b50) return failed(`${name}'s local header has no signature`);
    if (header.getUint16(8, true) !== method) return failed(`${name}'s local method is not its directory's`);
    if (header.getUint32(14, true) !== crc) return failed(`${name}'s local CRC is not its directory's`);
    if (header.getUint32(18, true) !== storedSize || header.getUint32(22, true) !== entrySize) {
      return failed(`${name}'s local size is not its directory's`);
    }
    const localNameLength = header.getUint16(26, true);
    if (latin1(yield [local + 30, localNameLength]) !== name) return failed(`${name}'s local name differs`);
    const start = local + 30 + localNameLength + header.getUint16(28, true);
    if (start + entrySize > directoryOffset) return failed(`${name} runs past the zip's entries`);
    if (crcOf(yield [start, entrySize]) !== crc) return failed(`${name}'s CRC is not its bytes'`);
    entries.push({ name, size: entrySize, crc, date, time, start });
  }
  if (at !== directorySize) return failed("the directory holds more than its records");
  return { problem: null, entries };
}

// A stored zip in hand, read by `zipReading`: its entries with their bytes, or the first way it
// is not one.
function readZip(bytes) {
  const reading = zipReading(bytes.length);
  let step = reading.next();
  while (!step.done) step = reading.next(bytes.subarray(step.value[0], step.value[0] + step.value[1]));
  if (step.value.problem) return { problem: step.value.problem };
  return { entries: step.value.entries.map((entry) => ({ ...entry, data: bytes.subarray(entry.start, entry.start + entry.size) })) };
}

// A WAV entry's header, read back: RIFF, WAVE, two channels of sixteen bits, and a data chunk of
// the bytes it holds.
function wavProblem(entry) {
  const data = entry.data;
  if (data.toString("ascii", 0, 4) !== "RIFF" || data.toString("ascii", 8, 12) !== "WAVE") return `${entry.name} is not a WAV`;
  if (data.readUInt16LE(22) !== 2 || data.readUInt16LE(34) !== 16) return `${entry.name} is not two channels of sixteen bits`;
  if (data.toString("ascii", 36, 40) !== "data" || data.readUInt32LE(40) !== entry.size - 44) return `${entry.name}'s data chunk is not its bytes`;
  return null;
}

// The DOS date of a moment by the page's local clock, as a zip carries it.
function dosDate(parts) {
  return ((parts.year - 1980) << 9) | (parts.month << 5) | parts.day;
}

function pageDate(probe) {
  return probe.page.evaluate(() => {
    const now = new Date();
    return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
  });
}

// The tracked entries of one batch of the zip fixture, by wasm's CRC.
function trackedEntries(batch) {
  return readFileSync(ENTRIES, "utf8")
    .trim()
    .split("\n")
    .map((line) => line.split(" "))
    .filter(([label]) => label === batch)
    .map(([, name, size, , wasmCrc]) => ({ name, size: Number(size), crc: parseInt(wasmCrc, 16) }));
}

// Checks a zip whole and its entries the tracked ones, each a WAV; gives the entries.
function expectTheTrackedZip(probe, bytes, batch, label) {
  const read = readZip(bytes);
  if (!probe.check(!read.problem, `${label}: ${read.problem}`)) return [];
  const found = read.entries.map(({ name, size, crc }) => `${name} ${size} ${crc.toString(16)}`);
  const wanted = trackedEntries(batch).map(({ name, size, crc }) => `${name} ${size} ${crc.toString(16)}`);
  probe.check(JSON.stringify(found) === JSON.stringify(wanted), `${label}: the entries ${JSON.stringify(found)} are not the tracked ${JSON.stringify(wanted)}`);
  for (const entry of read.entries) {
    const problem = wavProblem(entry);
    probe.check(!problem, `${label}: ${problem}`);
  }
  return read.entries;
}

// A zip on disk tested and extracted by `unzip`, each extracted file its entry's size; removed
// after.
function expectUnzipped(probe, bytes, entries, label) {
  rmSync(UNZIPPED, { recursive: true, force: true });
  mkdirSync(UNZIPPED, { recursive: true });
  const path = join(UNZIPPED, "made.zip");
  writeFileSync(path, bytes);
  try {
    execFileSync("unzip", ["-tq", path], { stdio: "pipe" });
    execFileSync("unzip", ["-q", "-o", "-d", join(UNZIPPED, "extracted"), path], { stdio: "pipe" });
    const extracted = readdirSync(join(UNZIPPED, "extracted")).sort();
    probe.check(JSON.stringify(extracted) === JSON.stringify(entries.map((entry) => entry.name).sort()), `${label}: unzip extracted ${JSON.stringify(extracted)}`);
    for (const entry of entries) {
      const size = statSync(join(UNZIPPED, "extracted", entry.name)).size;
      probe.check(size === entry.size, `${label}: ${entry.name} extracted as ${size} bytes, not ${entry.size}`);
    }
  } catch (error) {
    probe.fail(`${label}: unzip refused the zip: ${String(error.stderr ?? error.message).trim().slice(0, 300)}`);
  } finally {
    rmSync(UNZIPPED, { recursive: true, force: true });
  }
}

// A zip on disk too large to read whole: its end record and directory read from the file, every
// entry's CRC tested by unzip, its names unique; gives the names.
function expectWholeOnDisk(probe, path, label) {
  const size = statSync(path).size;
  const names = [];
  const descriptor = openSync(path, "r");
  try {
    const end = Buffer.alloc(22);
    readSync(descriptor, end, 0, 22, size - 22);
    if (!probe.check(end.readUInt32LE(0) === 0x06054b50, `${label}: no end record where the zip ends`)) return names;
    const count = end.readUInt16LE(10);
    const directorySize = end.readUInt32LE(12);
    const offset = end.readUInt32LE(16);
    if (!probe.check(offset + directorySize === size - 22, `${label}: the directory does not end where the end record begins`)) return names;
    const directory = Buffer.alloc(directorySize);
    readSync(descriptor, directory, 0, directorySize, offset);
    let at = 0;
    for (let index = 0; index < count; index += 1) {
      if (!probe.check(directory.readUInt32LE(at) === 0x02014b50, `${label}: directory record ${index + 1} has no signature`)) return names;
      const nameLength = directory.readUInt16LE(at + 28);
      names.push(directory.toString("latin1", at + 46, at + 46 + nameLength));
      at += 46 + nameLength + directory.readUInt16LE(at + 30) + directory.readUInt16LE(at + 32);
    }
  } finally {
    closeSync(descriptor);
  }
  probe.check(new Set(names).size === names.length, `${label}: an entry's name repeats`);
  try {
    execFileSync("unzip", ["-tq", path], { stdio: "pipe", maxBuffer: 64 * 1048576 });
  } catch (error) {
    probe.fail(`${label}: unzip refused the zip: ${String(error.stderr ?? error.message).trim().slice(0, 300)}`);
  }
  return names;
}

// Whether the disk under target/ has the room a row at a limit needs; says so when it has not.
function expectDiskRoom(probe, gibibytes) {
  const room = statfsSync(join(repository, "target"));
  const free = (room.bavail * room.bsize) / 1073741824;
  return probe.check(free >= gibibytes, `the disk under target/ has ${free.toFixed(1)} GiB free, not the ${gibibytes} this row needs`);
}

// A batch at a limit measured: the browser's resident memory sampled from before `work` until it
// ends, the page's frames over the playing bound meanwhile, the worker's memory and the time; the
// growth held to its bound and the worker to `workerBoundMebibytes`, everything printed.
async function measured(probe, label, workerBoundMebibytes, work) {
  const startMebibytes = Math.round(browserResidentKibibytes() / 1024);
  const most = sampleResident();
  const since = await probe.page.evaluate(() => performance.now());
  const began = Date.now();
  const result = await work();
  const seconds = (Date.now() - began) / 1000;
  const peakMebibytes = most();
  const over = await probe.page.evaluate(
    ([from, bound]) => window.midiEvilAudio.framesOver(bound, from),
    [since, FRAME_BOUND_MILLISECONDS],
  );
  const workerMebibytes = Number((await published(probe)).workerMemory ?? 0) / 1048576;
  probe.log(
    `    ${label}: ${seconds.toFixed(1)} s; the browser ${startMebibytes} MiB at the start, ${peakMebibytes} MiB at its peak; ` +
      `the worker's memory ${workerMebibytes.toFixed(1)} MiB against ${workerBoundMebibytes.toFixed(1)}; ` +
      `${over.length} frames over ${FRAME_BOUND_MILLISECONDS} ms${over.length ? `: ${JSON.stringify(over.slice(0, 20))}` : ""}`,
  );
  probe.check(peakMebibytes - startMebibytes <= GROWTH_BOUND_MEBIBYTES, `${label}: the browser grew by ${peakMebibytes - startMebibytes} MiB, over ${GROWTH_BOUND_MEBIBYTES}`);
  probe.check(workerMebibytes <= workerBoundMebibytes, `${label}: the worker's memory reached ${workerMebibytes.toFixed(1)} MiB, over ${workerBoundMebibytes.toFixed(1)}`);
  return { ...result, seconds };
}

// How many places the page has asked for.
async function placesAsked(probe) {
  return Number((await published(probe)).placesAsked ?? 0);
}

// The command's frame alone, the place held by the gate until it is asked for: held to its bound,
// and the place then given unless `give` is false. True when it was within it. A download asks no
// place, and its request is gathered and posted in the frames after, which are not the command's.
// `judged: false` prints the frame without holding it to the bound, for a row whose project is
// drawn slowly enough to fill the frame by itself and whose command another row already judges.
async function expectCommandFrame(probe, item, label, { give = true, judged = true } = {}) {
  const asked = await placesAsked(probe);
  const since = await probe.page.evaluate(() => performance.now());
  const pressed = await zipCommand(probe, item);
  const until = Date.now() + ANSWER_MILLISECONDS;
  while ((await placesAsked(probe)) === asked && Date.now() < until) await wait(30);
  probe.check((await placesAsked(probe)) > asked, `${label}: no place was asked for within ${ANSWER_MILLISECONDS / 1000} s`);
  const longest = await longestFrame(probe, since);
  const quiet = await longestFrame(probe, since - 2000, since);
  probe.log(`    ${label}: the command's longest frame ${Math.round(longest)} ms; the page's longest in the two seconds before ${Math.round(quiet)} ms`);
  const within = !judged || probe.check(longest <= COMMAND_FRAME_MILLISECONDS, `${label}: the command's frame took ${Math.round(longest)} ms, over ${COMMAND_FRAME_MILLISECONDS}`);
  if (give) await gateWord(probe, "place");
  return { within, writes: writesOf(pressed) };
}

// Leaving, as the browser says it when it keeps the page: pagehide, then pageshow again; and, once
// asked, on the next worker's answer, after the page's own listener has heard it and before the
// application has asked for it.
function leavingInstalled(probe) {
  return probe.page.evaluate(() => {
    window.midiEvilGateLeave = () => {
      window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }));
      window.dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
    };
    window.midiEvilGateLeaveOnAnswer = false;
    const nativeAdd = Worker.prototype.addEventListener;
    Worker.prototype.addEventListener = function (name, listener, ...rest) {
      const added = nativeAdd.call(this, name, listener, ...rest);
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
}

// Whether the page waits for the gate's word `word` within the answer's time.
async function untilWaitedFor(probe, word, label) {
  const waited = async () => ((await published(probe)).wordsWaited ?? "").split(",").includes(word);
  const until = Date.now() + ANSWER_MILLISECONDS;
  while (!(await waited()) && Date.now() < until) await wait(30);
  return probe.check(await waited(), `${label}: the page never waited for the word ${word}`);
}

// A zip of stems into the private place Stems.zip ended by the page's leaving: said to have stopped
// as the page was left, no worker running, no file held, the place empty and the private file gone.
async function expectLeft(probe, pressed, label) {
  const writes = await untilWritten(probe, "Stems.zip", label, writesOf(pressed), MADE_MILLISECONDS);
  probe.check(matched(writes, sentence.pageLeft), `${label}: not stopped as the page was left: ${JSON.stringify(writes.slice(-3))}`);
  await untilNoWorker(probe, label);
  const size = await privateSize(probe, "Stems.zip");
  probe.check(size === 0 || size === null, `${label}: Stems.zip holds ${size} bytes, not nothing`);
  // A loaded sound file the gate gave is held for the visit; nothing else is.
  const { heldFiles, loadedFiles } = await published(probe);
  probe.check(heldFiles === loadedFiles, `${label}: ${heldFiles} files are held beside ${loadedFiles} loaded`);
  await untilNoMadeZips(probe, label);
}

// A download as it lands under target/: its path, and what was said by then.
async function downloadOf(probe, item, said, label, milliseconds) {
  const downloaded = probe.page.waitForEvent("download", { timeout: milliseconds });
  const pressed = await zipCommand(probe, item);
  const download = await downloaded;
  const path = await download.path();
  const writes = await untilSaid(probe, said, label, writesOf(pressed), milliseconds);
  return { download, path, writes };
}

// A private zip checked in the page, too large to carry out of it, by `zipReading` reading the
// file where it needs to; gives its size, the entries' names, and the first way it is not whole.
function privateZipChecked(probe, name) {
  return probe.page.evaluate(
    async ([file, source]) => {
      const zipReading = (0, eval)(`(${source})`);
      let blob;
      try {
        blob = await (await (await navigator.storage.getDirectory()).getFileHandle(file)).getFile();
      } catch {
        return { problem: `${file} is not there`, names: [] };
      }
      const reading = zipReading(blob.size);
      let step = reading.next();
      while (!step.done) {
        const [from, length] = step.value;
        step = reading.next(new Uint8Array(await blob.slice(from, from + length).arrayBuffer()));
      }
      return { problem: step.value.problem, names: step.value.entries.map((entry) => entry.name), size: blob.size };
    },
    [name, zipReading.toString()],
  );
}

// A private zip whole in the page's own reading, of `count` entries named uniquely.
async function expectPrivateZipWhole(probe, name, count, label) {
  const checked = await privateZipChecked(probe, name);
  probe.check(!checked.problem, `${label}: ${checked.problem}`);
  probe.check(checked.names.length === count, `${label}: ${checked.names.length} entries, not ${count}`);
  probe.check(new Set(checked.names).size === checked.names.length, `${label}: an entry's name repeats`);
  return checked;
}

// Every made zip's file removed from the private directory, for a row that leaves gibibytes.
function removeMadeZips(probe) {
  return probe.page.evaluate(async (directory) => {
    try {
      await (await navigator.storage.getDirectory()).removeEntry(directory, { recursive: true });
    } catch {
      // Nothing there is nothing to remove.
    }
  }, MADE_ZIPS);
}

function removePrivate(probe, name) {
  return probe.page.evaluate(async (file) => {
    try {
      await (await navigator.storage.getDirectory()).removeEntry(file);
    } catch {
      // Nothing there is nothing to remove.
    }
  }, name);
}

function matched(writes, pattern) {
  return writes.some((write) => (pattern instanceof RegExp ? pattern.test(write) : write.includes(pattern)));
}

async function untilSaid(probe, text, label, already = [], milliseconds = MADE_MILLISECONDS) {
  return untilWritten(probe, text, label, already, milliseconds);
}

// A long batch's end, made or not — either sentence names its place — and then the made one.
async function untilMade(probe, made, name, label, already, milliseconds) {
  const writes = await untilWritten(probe, name, label, already, milliseconds);
  probe.check(matched(writes, made), `${label}: ${JSON.stringify(writes.slice(-2))}, not ${JSON.stringify(made)}`);
  return writes;
}

// A zip's command from the Project menu: Enter on it, and what it said.
async function zipCommand(probe, item) {
  await projectMenu(probe, item);
  return probe.press("Enter", `Enter on ${item}`);
}

// The made zips' directory, by name; none when there is no directory.
function madeZips(probe, page = probe.page) {
  return page.evaluate(async (directory) => {
    try {
      const made = await (await navigator.storage.getDirectory()).getDirectoryHandle(directory);
      const names = [];
      for await (const name of made.keys()) names.push(name);
      return names.sort();
    } catch {
      return [];
    }
  }, MADE_ZIPS);
}

async function untilNoMadeZips(probe, label, milliseconds = REMOVED_WITHIN_MILLISECONDS) {
  const until = Date.now() + milliseconds;
  let names = await madeZips(probe);
  while (names.length > 0 && Date.now() < until) {
    await wait(100);
    names = await madeZips(probe);
  }
  probe.check(names.length === 0, `${label}: the private directory still holds ${JSON.stringify(names)} after ${milliseconds / 1000} s`);
}

async function liveWorkers(probe) {
  return Number((await published(probe)).liveWorkers);
}

async function untilNoWorker(probe, label, milliseconds = 5000) {
  const until = Date.now() + milliseconds;
  while ((await liveWorkers(probe)) > 0 && Date.now() < until) await wait(50);
  const left = await liveWorkers(probe);
  probe.check(left === 0, `${label}: ${left} workers are left running`);
}

// A refusal before any place: its sentence, and no place offered.
async function expectRefusedBeforeAPlace(probe, item, refusal, label) {
  const offered = (await published(probe)).offeredName ?? null;
  const since = await probe.page.evaluate(() => performance.now());
  const pressed = await zipCommand(probe, item);
  const writes = await untilSaid(probe, refusal, label, writesOf(pressed), ANSWER_MILLISECONDS);
  const now = (await published(probe)).offeredName ?? null;
  probe.check(now === offered, `${label}: a place was asked for, offered as ${now}`);
  probe.check(!matched(writes, sentence.rendering), `${label}: it began rendering: ${JSON.stringify(writes)}`);
  const longest = await longestFrame(probe, since);
  probe.log(`    ${label}: the command's longest frame ${Math.round(longest)} ms`);
  probe.check(longest <= COMMAND_FRAME_MILLISECONDS, `${label}: the command's frame took ${Math.round(longest)} ms, over ${COMMAND_FRAME_MILLISECONDS}`);
  return writes;
}

// A zip refused, or failed, once its place was chosen: its sentence and the place's, no worker
// left, the place empty and nothing left in the private directory.
async function expectEndedAfterThePlace(probe, item, name, ending, label) {
  await nameTheNextPrivateFile(probe, name);
  const pressed = await zipCommand(probe, item);
  const writes = await untilSaid(probe, sentence.mayBeEmpty(name), label, writesOf(pressed), 60000);
  probe.check(matched(writes, ending), `${label}: nothing holding ${JSON.stringify(ending)}: ${JSON.stringify(writes.slice(-4))}`);
  await untilNoWorker(probe, label);
  const size = await privateSize(probe, name);
  probe.check(size === 0 || size === null, `${label}: ${name} holds ${size} bytes, not nothing`);
  await untilNoMadeZips(probe, label);
  return writes;
}

// The page again on its own fixture with `query` for the zips' settings, a negative control's own
// setting kept.
function openWith(probe, query) {
  const url = new URL(probe.url);
  for (const name of [...url.searchParams.keys()]) {
    if (name.startsWith("zip-") && !["zip-control", "zip-breakage"].includes(name)) url.searchParams.delete(name);
  }
  for (const name of ["save-to", "place", "write", "files-deadline-ms", "give", "generate", "fixture"]) url.searchParams.delete(name);
  for (const [name, value] of new URLSearchParams(query)) url.searchParams.set(name, value);
  return probe.open(url.toString());
}

// The page reloaded in its own browser context, whose private file system it keeps, at `url`,
// once the start's question and sweep have ended.
async function reloadAt(probe, url, page = probe.page) {
  await page.goto(url, { waitUntil: "load" });
  await page.waitForFunction(() => document.getElementById("midi-evil-current")?.textContent !== "Loading the editor", null, { timeout: 60000 });
  await untilSwept(probe, 0, `the start at ${url}`, page);
}

// How many sweeps of the made zips' directory the page has ended: the start's, and each before a
// made file begins.
function sweepsEnded(page) {
  return page.evaluate(() => window.midiEvilGateSweepsEnded?.() ?? 0);
}

// Waits until the page has ended more sweeps than `already`.
async function untilSwept(probe, already, label, page = probe.page) {
  const until = Date.now() + ANSWER_MILLISECONDS;
  while ((await sweepsEnded(page)) <= already && Date.now() < until) await wait(30);
  probe.check((await sweepsEnded(page)) > already, `${label}: the sweep did not end within ${ANSWER_MILLISECONDS / 1000} s`);
}

function moveClock(probe, milliseconds) {
  return probe.page.evaluate((ahead) => window.midiEvilGateMoveClock(ahead), milliseconds);
}

function gateWord(probe, what) {
  return probe.page.evaluate((word) => window.midiEvilGateWord(word), what);
}

// A zip by download: the command, the download Playwright catches, its bytes, and the writes.
async function zipByDownload(probe, item, said, label) {
  const downloaded = probe.page.waitForEvent("download", { timeout: MADE_MILLISECONDS });
  const pressed = await zipCommand(probe, item);
  const download = await downloaded;
  const bytes = readFileSync(await download.path());
  const writes = await untilSaid(probe, said, label, writesOf(pressed));
  await download.delete();
  return { name: download.suggestedFilename(), bytes, writes };
}

const FOUR_TRACKS = "fixture=zip-four-tracks&give=patch";

const ROWS = {
  "zip-stems": {
    title: "Track stems… of four tracks: three entries under evil-render's names, the muted one sounding, every CRC true, the tracked entries, each a WAV; skipped 1; the controller left out said; dated at the command, the clock moved before the place; unzip takes it; the unplayed instrument's file not in the request; its private file removed once written; the download's entries the same",
    query: `${FOUR_TRACKS}&save-to=private&place=slow&zip-prefill=yes`,
    async run(probe) {
      const commanded = await pageDate(probe);
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const pressed = await zipCommand(probe, "Track stems…");
      // The command's frame has run once its place is waited for; the clock moves only then.
      await untilWaitedFor(probe, "place", "the stems' place");
      await moveClock(probe, 3 * 24 * AN_HOUR_MILLISECONDS);
      await gateWord(probe, "place");
      const writes = await untilSaid(probe, sentence.stems(3, "Stems.zip"), "the stems", writesOf(pressed), 60000);
      const said = writes.find((write) => write.includes(sentence.stems(3, "Stems.zip"))) ?? "";
      probe.check(said.includes(sentence.skipped(1)), `the stems' sentence does not say one was skipped: ${said}`);
      probe.check(said.includes(sentence.controllers), `the stems' sentence does not say the controller was left out: ${said}`);
      probe.check(saidIn(writes, sentence.rendering), `the stems' stage was not said: ${JSON.stringify(writes)}`);
      const bytes = await privateBytes(probe, "Stems.zip");
      if (!probe.check(bytes !== null, "Stems.zip was not written")) return;
      const entries = expectTheTrackedZip(probe, bytes, "stems", "the written stems");
      const wanted = dosDate(commanded);
      for (const entry of entries) {
        probe.check(entry.date === wanted, `${entry.name} is dated ${entry.date}, not the command's ${wanted}`);
      }
      expectUnzipped(probe, bytes, entries, "the written stems");
      probe.log(`    the stems: ${bytes.length} bytes, ${entries.map((entry) => entry.name).join(", ")}`);
      // The muted track's patch goes with the request; the instrument nothing plays does not.
      const given = ((await published(probe)).givenReferences ?? "").split("\n");
      probe.check(given.includes("patches/missing.json"), `the muted track's patch was not in the request: ${JSON.stringify(given)}`);
      probe.check(!given.includes("patches/unplayed.json"), `the unplayed instrument's file was in the request: ${JSON.stringify(given)}`);
      await untilNoMadeZips(probe, "after the write settled");
      const { heldFiles, loadedFiles } = await published(probe);
      probe.check(heldFiles === loadedFiles, `a Blob is held after the zip was written, beside the ${loadedFiles} loaded files`);

      await openWith(probe, `${FOUR_TRACKS}&save-to=download`);
      const downloaded = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the stems by download");
      probe.check(downloaded.name === "Stems.zip", `the download is named ${downloaded.name}`);
      expectTheTrackedZip(probe, downloaded.bytes, "stems", "the downloaded stems");
    },
  },

  "zip-parts": {
    title: "Arrangement parts… of the same: the one part with notes under evil-render's name, the tracked entry, skipped 1; written whole",
    query: `${FOUR_TRACKS}&save-to=private`,
    async run(probe) {
      await nameTheNextPrivateFile(probe, "Parts.zip");
      const pressed = await zipCommand(probe, "Arrangement parts…");
      const writes = await untilSaid(probe, sentence.parts(1, "Parts.zip"), "the parts", writesOf(pressed));
      probe.check(matched(writes, `${sentence.parts(1, "Parts.zip")}${sentence.skipped(1)}`), `the parts' sentence: ${JSON.stringify(writes.slice(-2))}`);
      const bytes = await privateBytes(probe, "Parts.zip");
      if (!probe.check(bytes !== null, "Parts.zip was not written")) return;
      const entries = expectTheTrackedZip(probe, bytes, "parts", "the written parts");
      expectUnzipped(probe, bytes, entries, "the written parts");
      await untilNoMadeZips(probe, "after the parts' write settled");
    },
  },

  "zip-nothing-to-export": {
    title: "No note anywhere: the desktop's sentence and no place asked for; parts whose patterns have no note: the sentence after the place, may be empty, no worker left",
    query: "generate=zip-silent&save-to=private",
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.nothing, "stems of a silent project");
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.nothing, "parts of a silent project");
      await openWith(probe, "generate=zip-empty-parts&save-to=private");
      await expectEndedAfterThePlace(probe, "Arrangement parts…", "Parts.zip", sentence.nothing, "parts of empty patterns");
    },
  },

  "zip-over-the-limit-estimated": {
    title: "The bytes' limit shrunk to a mebibyte: refused before a place in its sentence; shrunk for the worker alone: refused by it after the place, the number said, no worker left, nothing written",
    query: `${FOUR_TRACKS}&save-to=private&zip-limit-bytes=1048576`,
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooLarge("stems", 1), "stems over the limit");
      await openWith(probe, `${FOUR_TRACKS}&save-to=private&zip-worker-limit-bytes=1048576`);
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", sentence.tooLarge("stems", 1), "stems over the worker's limit");
    },
  },

  "zip-too-many-entries": {
    title: "The entries' limit shrunk to two: refused before a place, the tracks named; shrunk for the worker alone: refused by it after the place, no worker left, nothing written",
    query: `${FOUR_TRACKS}&save-to=private&zip-limit-entries=2`,
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooMany(2, "tracks"), "more stems than the limit");
      await openWith(probe, `${FOUR_TRACKS}&save-to=private&zip-worker-limit-entries=2`);
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", sentence.tooMany(2, "tracks"), "more stems than the worker's limit");
    },
  },

  "zip-long-muted-stem": {
    title: "A short sounding track beside a muted one over the worker's bound alone: stems refused before a place; parts too, the long track's part short and late",
    query: "generate=zip-long-muted&save-to=private",
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooMuch, "the long muted stem");
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.tooMuch, "the late short part");
    },
  },

  "zip-too-many-events": {
    title: "A muted minute's part repeating a one-tick pattern of a hundred notes: over the laid-out work's bound, refused before a place with the command's frame within its bound",
    query: "generate=zip-repeating-pattern&save-to=private",
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooMuch, "the repeated pattern's stems");
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.tooMuch, "the repeated pattern's part");
    },
  },

  "zip-events-over-tempo": {
    title: "1.3 million events over twenty thousand tempo changes, within every other bound: refused for the tempo map's work before a place",
    query: "generate=zip-tempo-work&save-to=private",
    deadlineSeconds: 180,
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooMuch, "the stems over the tempo map");
    },
  },

  "zip-dense-pattern": {
    title: "A hundred thousand parts of a twenty-thousand-note pattern: the command's frame within its bound, the pattern read once and not once a part, refused before a place for its entries",
    query: "generate=parts-100000-too-short&save-to=private",
    deadlineSeconds: 180,
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.tooMany(5000, "arrangement parts"), "the dense pattern's parts");
    },
  },

  "zip-cancelled": {
    title: "Space during the batch: Render stopped, the place may be empty, no worker left, the private file removed within seconds, Play works after",
    query: "generate=zip-slow&save-to=private",
    deadlineSeconds: 240,
    async run(probe) {
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const pressed = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.rendering, "the long batch", writesOf(pressed), ANSWER_MILLISECONDS);
      await wait(500);
      const stopped = await probe.press("Space", "Space, during the batch");
      const writes = await untilSaid(probe, sentence.renderStopped, "Space", writesOf(stopped), ANSWER_MILLISECONDS);
      // A stop ends the worker at once, long before the batch could finish of itself.
      await untilNoWorker(probe, "the stopped batch", STOPPED_WORKER_GONE_MILLISECONDS);
      await untilSaid(probe, sentence.mayBeEmpty("Stems.zip"), "the stopped batch's place", writes, ANSWER_MILLISECONDS);
      await untilNoMadeZips(probe, "the stopped batch");
      await expectPlayWorks(probe, "after the stopped batch");
    },
  },

  "zip-entry-fails": {
    title: "The second entry's render failed by the gate's worker: the sentence names that entry, nothing written, no worker left; a muted track's patch not given: the render's sentence names it",
    query: `${FOUR_TRACKS}&save-to=private&zip-breakage=fail-entry-2`,
    async run(probe) {
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", `${sentence.couldNotRender}02-bass.wav: `, "the second entry failed");
      await openWith(probe, "fixture=zip-four-tracks&save-to=private");
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", "patches/missing.json", "the muted track's patch missing");
    },
  },

  "zip-store-full": {
    title: "The worker's store full partway, writing short and then throwing the quota's error: each the room's sentence, the place may be empty, no worker left, the private directory empty",
    query: `${FOUR_TRACKS}&save-to=private&zip-store-limit-bytes=600000`,
    async run(probe) {
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", sentence.noRoom, "a store that writes short");
      await openWith(probe, `${FOUR_TRACKS}&save-to=private&zip-store-limit-bytes=600000&zip-store-throws=yes`);
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", sentence.noRoom, "a store that throws");
    },
  },

  "zip-no-store": {
    title: "No private file system: the window's sentence before any place; the command given before the page has asked: the same sentence after the place; the store's quota error: the room's sentence after the place; any other error: the browser's words after the place",
    query: `${FOUR_TRACKS}&save-to=private&zip-no-store=yes`,
    async run(probe) {
      await untilSwept(probe, 0, "the start's question with no store");
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.noStore, "stems with no store");
      await openWith(probe, `${FOUR_TRACKS}&save-to=private&zip-no-store=yes&zip-store-question=slow`);
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", sentence.noStore, "stems before the store answered");
      // Only the window's refusal is no store, and only it is kept for the session: the quota's
      // error is no room, after the place, and any other the browser's words.
      // Neither is kept: the command given again asks for its place again, and ends as before.
      await openWith(probe, `${FOUR_TRACKS}&save-to=private&zip-store-error=QuotaExceededError`);
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", sentence.noRoom, "a store whose quota refuses the zips' directory");
      await expectEndedAfterThePlace(probe, "Track stems…", "Again.zip", sentence.noRoom, "a store whose quota refuses the zips' directory, again");
      await openWith(probe, `${FOUR_TRACKS}&save-to=private&zip-store-error=InvalidStateError`);
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", "the gate refuses the private file system", "a store that fails otherwise");
      await expectEndedAfterThePlace(probe, "Track stems…", "Again.zip", "the gate refuses the private file system", "a store that fails otherwise, again");
    },
  },

  "zip-removed-after": {
    title: "A downloaded zip's file kept with its mark through a later made file inside the hour and a reload, removed at the first beginning past the hour, by the sweep before a made file begins for a page's download from before its reload, and by the sweep of a page an hour on; one whose mark cannot be written is not handed over; a zip's write abandoned at its deadline and settling later: a zip beside it not refused, the place whole, the private file gone only then",
    query: `${FOUR_TRACKS}&save-to=download`,
    async run(probe) {
      const first = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the first download");
      expectTheTrackedZip(probe, first.bytes, "stems", "the first download");
      const kept = await madeZips(probe);
      probe.check(kept.length === 2 && kept[1] === `${kept[0]}.mark`, `after the download the private directory holds ${JSON.stringify(kept)}, not a zip and its mark`);
      const sweptInsideTheHour = await sweepsEnded(probe.page);
      const wav = probe.page.waitForEvent("download", { timeout: MADE_MILLISECONDS });
      await zipCommand(probe, "Render WAV…");
      await (await wav).delete();
      await untilSwept(probe, sweptInsideTheHour, "the sweep before the WAV inside the hour");
      probe.check(JSON.stringify(await madeZips(probe)) === JSON.stringify(kept), `a made file inside the hour removed the download's file: ${JSON.stringify(await madeZips(probe))}`);
      await moveClock(probe, AN_HOUR_MILLISECONDS + 1);
      const second = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the download past the hour");
      expectTheTrackedZip(probe, second.bytes, "stems", "the download past the hour");
      const after = await madeZips(probe);
      probe.check(after.length === 2 && !after.includes(kept[0]), `past the hour the first download's file is not gone: ${JSON.stringify(after)}`);
      await reloadAt(probe, probe.url);
      probe.check(JSON.stringify(await madeZips(probe)) === JSON.stringify(after), `a reload's sweep took a download inside its hour: ${JSON.stringify(await madeZips(probe))}`);
      // The download an earlier page handed over, past its hour when this page's next made file
      // begins: found in the directory, as this page never held it.
      await moveClock(probe, AN_HOUR_MILLISECONDS + 1);
      const sweptPastTheHour = await sweepsEnded(probe.page);
      const late = probe.page.waitForEvent("download", { timeout: MADE_MILLISECONDS });
      await zipCommand(probe, "Render WAV…");
      await (await late).delete();
      await untilSwept(probe, sweptPastTheHour, "the sweep before the WAV past the hour");
      probe.check((await madeZips(probe)).length === 0, `the earlier page's download past its hour is still there after a made file began: ${JSON.stringify(await madeZips(probe))}`);

      const third = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the download before the page an hour on");
      expectTheTrackedZip(probe, third.bytes, "stems", "the download before the page an hour on");
      const anHourOn = new URL(probe.url);
      anHourOn.searchParams.set("zip-clock-ahead-ms", String(AN_HOUR_MILLISECONDS + 1));
      await reloadAt(probe, anHourOn.toString());
      probe.check((await madeZips(probe)).length === 0, `the sweep of a page an hour on left ${JSON.stringify(await madeZips(probe))}`);

      await openWith(probe, `${FOUR_TRACKS}&save-to=download&zip-mark=fails`);
      let handed = false;
      probe.page.on("download", () => {
        handed = true;
      });
      const pressed = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, "the gate failed the mark", "the download whose mark failed", writesOf(pressed), 30000);
      await writesFor(probe, 500);
      probe.check(!handed, "a download whose mark could not be written was handed over");
      await untilNoMadeZips(probe, "the download whose mark failed");

      await openWith(probe, `${FOUR_TRACKS}&save-to=private&write=slow&files-deadline-ms=1500`);
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const abandoning = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.couldNotConfirm("Stems.zip"), "the zip's write abandoned at its deadline", writesOf(abandoning), 60000);
      const unsettled = await madeZips(probe);
      probe.check(unsettled.length === 1, `while the abandoned write is unsettled the private directory holds ${JSON.stringify(unsettled)}, not its zip`);
      // The abandoned body is on disk, not in memory: a zip beside it is not refused.
      await nameTheNextPrivateFile(probe, "Again.zip");
      const beside = await zipCommand(probe, "Track stems…");
      const besideWrites = await untilSaid(probe, sentence.rendering, "a zip beside the abandoned zip's write", writesOf(beside), ANSWER_MILLISECONDS);
      probe.check(!matched(besideWrites, sentence.stillWriting("Stems.zip")), `a zip beside the abandoned zip's write was refused: ${JSON.stringify(besideWrites)}`);
      probe.check((await madeZips(probe)).includes(unsettled[0]), "the abandoned write's private file went before the write settled");
      await gateWord(probe, "write");
      await untilSaid(probe, sentence.landedAfterAll("Stems.zip"), "the abandoned zip's write settled", [], ANSWER_MILLISECONDS);
      const landed = await privateBytes(probe, "Stems.zip");
      if (probe.check(landed !== null, "the abandoned zip's place holds nothing")) expectTheTrackedZip(probe, landed, "stems", "the abandoned zip's place");
      const until = Date.now() + REMOVED_WITHIN_MILLISECONDS;
      while ((await madeZips(probe)).includes(unsettled[0]) && Date.now() < until) await wait(100);
      probe.check(!(await madeZips(probe)).includes(unsettled[0]), "the abandoned write's private file is still there after it settled");
    },
  },

  "zip-mark-unread": {
    title: "A downloaded zip whose mark cannot be read: kept with its mark by a reload's sweep inside its hour and by the sweep before a made file begins past it; gone with its mark at a start past the hour once the mark reads",
    query: `${FOUR_TRACKS}&save-to=download`,
    async run(probe) {
      const download = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the download");
      expectTheTrackedZip(probe, download.bytes, "stems", "the download");
      const kept = await madeZips(probe);
      probe.check(kept.length === 2 && kept[1] === `${kept[0]}.mark`, `after the download the private directory holds ${JSON.stringify(kept)}, not a zip and its mark`);
      const unread = new URL(probe.url);
      unread.searchParams.set("zip-mark-read", "fails");
      await reloadAt(probe, unread.toString());
      const atTheStart = await madeZips(probe);
      probe.check(JSON.stringify(atTheStart) === JSON.stringify(kept), `a reload's sweep that could not read the mark took the download inside its hour: ${JSON.stringify(atTheStart)}`);
      await moveClock(probe, AN_HOUR_MILLISECONDS + 1);
      const swept = await sweepsEnded(probe.page);
      const wav = probe.page.waitForEvent("download", { timeout: MADE_MILLISECONDS });
      await zipCommand(probe, "Render WAV…");
      await (await wav).delete();
      await untilSwept(probe, swept, "the sweep before the WAV past the hour, the mark unread");
      const atTheBeginning = await madeZips(probe);
      probe.check(JSON.stringify(atTheBeginning) === JSON.stringify(kept), `the sweep before a made file began, past the hour and unable to read the mark, took the download: ${JSON.stringify(atTheBeginning)}`);
      const readAnHourOn = new URL(probe.url);
      readAnHourOn.searchParams.set("zip-clock-ahead-ms", String(AN_HOUR_MILLISECONDS + 1));
      await reloadAt(probe, readAnHourOn.toString());
      const pastTheHour = await madeZips(probe);
      probe.check(pastTheHour.length === 0, `the sweep of a page an hour on, the mark read, left ${JSON.stringify(pastTheHour)}`);
    },
  },

  "zip-page-left": {
    title: "The page left and come back to, as a back-and-forward cache keeps it, while stems are made into a private place: as the worker answers and before the zip's file is taken, while the zip begins, and while its file is taken; each says it stopped as the page was left, leaves no worker and no file held, its place empty and its private file removed",
    query: `${FOUR_TRACKS}&save-to=private`,
    deadlineSeconds: 180,
    async run(probe) {
      await leavingInstalled(probe);
      await probe.page.evaluate(() => (window.midiEvilGateLeaveOnAnswer = true));
      await nameTheNextPrivateFile(probe, "Stems.zip");
      await expectLeft(probe, await zipCommand(probe, "Track stems…"), "the zip left as its worker answered");
      for (const [setting, word, label] of [
        ["zip-begin=held", "begin", "the zip left while it began"],
        ["zip-take=held", "take", "the zip left while its file was taken"],
      ]) {
        await openWith(probe, `${FOUR_TRACKS}&save-to=private&${setting}`);
        await leavingInstalled(probe);
        await nameTheNextPrivateFile(probe, "Stems.zip");
        const pressed = await zipCommand(probe, "Track stems…");
        if (!(await untilWaitedFor(probe, word, label))) continue;
        await probe.page.evaluate(() => window.midiEvilGateLeave());
        await gateWord(probe, word);
        await expectLeft(probe, pressed, label);
      }
    },
  },

  "zip-twice": {
    title: "A WAV's download let go as a zip's worker begins; a WAV's write abandoned unsettled, then a zip: refused before a place in its sentence, and once it settles, asked for; a zip downloaded, then another, both whole and both kept",
    query: "generate=zip-slow&save-to=download",
    deadlineSeconds: 240,
    async run(probe) {
      const wav = probe.page.waitForEvent("download", { timeout: MADE_MILLISECONDS });
      await zipCommand(probe, "Render WAV…");
      await (await wav).delete();
      await writesFor(probe, 500);
      probe.check(Number((await published(probe)).heldFiles) === 1, `the WAV's download is not kept: ${(await published(probe)).heldFiles} held`);
      const pressed = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.rendering, "the zip after the WAV", writesOf(pressed), ANSWER_MILLISECONDS);
      const held = Number((await published(probe)).heldFiles);
      probe.check(held === 0, `the WAV's download is still held as the zip's worker runs: ${held}`);
      await probe.press("Space", "Space, stopping the zip");
      await untilNoWorker(probe, "the stopped zip");

      await openWith(probe, "fixture=zip-four-tracks&give=patch&save-to=private&write=slow&files-deadline-ms=1500");
      await nameTheNextPrivateFile(probe, "mix.wav");
      const rendering = await zipCommand(probe, "Render WAV…");
      await untilSaid(probe, sentence.couldNotConfirm("mix.wav"), "the WAV's write held", writesOf(rendering), ANSWER_MILLISECONDS);
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.stillWriting("mix.wav"), "a zip beside the unsettled write");
      await gateWord(probe, "write");
      await untilSaid(probe, sentence.landedAfterAll("mix.wav"), "the WAV's write settled", [], ANSWER_MILLISECONDS);
      await nameTheNextPrivateFile(probe, "Stems.zip");
      // Every write is held here, the zip's own among them: that it begins is all this asks.
      const after = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.rendering, "the zip once the write settled", writesOf(after), ANSWER_MILLISECONDS);
      const offered = (await published(probe)).offeredName;
      probe.check(offered === "Stems.zip", `once the write settled the zip's place was not asked for: ${offered}`);

      await openWith(probe, `${FOUR_TRACKS}&save-to=download`);
      const first = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the first of two downloads");
      const second = await zipByDownload(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the second of two downloads");
      expectTheTrackedZip(probe, first.bytes, "stems", "the first of two downloads");
      expectTheTrackedZip(probe, second.bytes, "stems", "the second of two downloads");
      const kept = await madeZips(probe);
      probe.check(kept.length === 4, `after two downloads the private directory holds ${JSON.stringify(kept)}, not two zips and their marks`);
      probe.check((await published(probe)).zipsDownloaded === "2", `after two downloads ${(await published(probe)).zipsDownloaded} are kept for their hour`);
    },
  },

  "zip-leftovers-swept": {
    title: "Files left in the private directory: one unlocked without a mark gone after start; one another page locks kept; one with a new mark kept, and gone with its mark at a start an hour on; a second page opened during a batch leaves the batch whole",
    query: "generate=zip-slow&save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      const context = probe.page.context();
      const holder = await context.newPage();
      await reloadAt(probe, probe.url, holder);
      await holder.evaluate(() => {
        window.midiEvilGateHeldLock = new Promise((granted) => {
          navigator.locks.request("held.zip", () => {
            granted();
            return new Promise(() => {});
          });
        });
        return window.midiEvilGateHeldLock;
      });
      await probe.page.evaluate(async (directory) => {
        const made = await (await navigator.storage.getDirectory()).getDirectoryHandle(directory, { create: true });
        for (const name of ["unmarked.zip", "held.zip", "marked.zip", "marked.zip.mark"]) {
          const writable = await (await made.getFileHandle(name, { create: true })).createWritable();
          await writable.write(name.endsWith(".mark") ? "" : "left behind");
          await writable.close();
        }
      }, MADE_ZIPS);
      await reloadAt(probe, probe.url);
      const swept = await madeZips(probe);
      probe.check(JSON.stringify(swept) === JSON.stringify(["held.zip", "marked.zip", "marked.zip.mark"]), `after start the private directory holds ${JSON.stringify(swept)}`);
      const anHourOn = new URL(probe.url);
      anHourOn.searchParams.set("zip-clock-ahead-ms", String(AN_HOUR_MILLISECONDS + 1));
      await reloadAt(probe, anHourOn.toString());
      const later = await madeZips(probe);
      probe.check(JSON.stringify(later) === JSON.stringify(["held.zip"]), `at a start an hour on the private directory holds ${JSON.stringify(later)}`);
      await holder.close();

      await reloadAt(probe, probe.url);
      await probe.read();
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const pressed = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.rendering, "the batch", writesOf(pressed), ANSWER_MILLISECONDS);
      const second = await context.newPage();
      await reloadAt(probe, probe.url, second);
      await second.close();
      const beside = [...writesOf(pressed), ...writesOf(await probe.read())];
      probe.check(!matched(beside, /Rendered|Could not/), `the batch ended before the second page had swept: ${JSON.stringify(beside)}`);
      const writes = await untilSaid(probe, sentence.stems(10, "Stems.zip"), "the batch beside a second page", beside);
      probe.check(!matched(writes, sentence.couldNotRender), `the batch beside a second page failed: ${JSON.stringify(writes.slice(-2))}`);
      const size = await privateSize(probe, "Stems.zip");
      probe.check(size > 200 * 1048576, `the batch beside a second page is ${size} bytes`);
    },
  },

  "zip-hostile-names": {
    title: "Tracks and patterns named with separators, .., a leading dot, control characters, beyond ASCII, 300 bytes and two of one name: each batch's entries evil-render's names as the native test holds them, unique, each a WAV, unzip takes it",
    query: "fixture=zip-hostile-names&save-to=private",
    async run(probe) {
      const tracked = readFileSync(HOSTILE_ENTRIES, "utf8").trim().split("\n").map((line) => line.split(" "));
      for (const [batch, item, name, said] of [
        ["stems", "Track stems…", "Stems.zip", sentence.stems(8, "Stems.zip")],
        ["parts", "Arrangement parts…", "Parts.zip", sentence.parts(8, "Parts.zip")],
      ]) {
        await nameTheNextPrivateFile(probe, name);
        const pressed = await zipCommand(probe, item);
        await untilSaid(probe, said, `the hostile names' ${batch}`, writesOf(pressed));
        const bytes = await privateBytes(probe, name);
        if (!probe.check(bytes !== null, `${name} was not written`)) continue;
        const read = readZip(bytes);
        if (!probe.check(!read.problem, `the hostile names' ${batch}: ${read.problem}`)) continue;
        const found = read.entries.map((entry) => entry.name);
        const wanted = tracked.filter(([label]) => label === batch).map(([, entryName]) => entryName);
        probe.check(JSON.stringify(found) === JSON.stringify(wanted), `the hostile names' ${batch} are ${JSON.stringify(found)}, not the tracked ${JSON.stringify(wanted)}`);
        probe.check(new Set(found).size === found.length, `the hostile names' ${batch} repeat a name: ${JSON.stringify(found)}`);
        for (const entry of read.entries) {
          const problem = wavProblem(entry);
          probe.check(!problem, `the hostile names' ${batch}: ${problem}`);
        }
        expectUnzipped(probe, bytes, read.entries, `the hostile names' ${batch}`);
        await untilNoMadeZips(probe, `after the hostile names' ${batch}`);
      }
    },
  },

  "zip-direct-notes-only": {
    title: "A muted track of direct notes over the worker's bound and no part: stems refused before a place, parts nothing to export; a project whose every note is in a part: its stems made whole",
    query: "generate=zip-direct-notes-only&save-to=private",
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooMuch, "the long muted track's stems");
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.nothing, "parts of a project with none");
      await openWith(probe, "generate=zip-notes-in-parts&save-to=private");
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const pressed = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.stems(3, "Stems.zip"), "stems of notes all in parts", writesOf(pressed));
      const bytes = await privateBytes(probe, "Stems.zip");
      if (!probe.check(bytes !== null, "the stems of notes in parts were not written")) return;
      const read = readZip(bytes);
      if (!probe.check(!read.problem, `the stems of notes in parts: ${read.problem}`)) return;
      probe.check(read.entries.length === 3, `the stems of notes in parts hold ${read.entries.length} entries, not 3`);
      for (const entry of read.entries) {
        const problem = wavProblem(entry);
        probe.check(!problem, `the stems of notes in parts: ${problem}`);
      }
    },
  },

  "zip-long-note-in-a-short-part": {
    title: "An early one-beat part whose note lasts eight minutes, past the worker's bound: stems and parts each refused before a place",
    query: "generate=zip-long-note&save-to=private",
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Track stems…", sentence.tooMuch, "the long note's stems");
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.tooMuch, "the long note's short part");
    },
  },

  "zip-worker-stops": {
    title: "The worker trapping as it reaches the second entry: the stop's sentence with the panic's, the place may be empty, no worker left, the private directory empty, Play works after",
    query: `${FOUR_TRACKS}&save-to=private&zip-breakage=panic-entry-2`,
    async run(probe) {
      const writes = await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", `${sentence.couldNotRender}the render stopped unexpectedly`, "the worker trapping mid-batch");
      probe.check(matched(writes, "the gate asked for a panic"), `the stop's sentence does not carry the panic's: ${JSON.stringify(writes.slice(-4))}`);
      await expectPlayWorks(probe, "after the worker stopped");
    },
  },

  "zip-downloaded": {
    title: "The same stems written and downloaded: the download named Stems.zip and said, its entries the written zip's, whole by this reader and by unzip where it landed, and its file kept beside its mark for the hour",
    query: `${FOUR_TRACKS}&save-to=private`,
    async run(probe) {
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const pressed = await zipCommand(probe, "Track stems…");
      await untilSaid(probe, sentence.stems(3, "Stems.zip"), "the written stems", writesOf(pressed));
      const writtenBytes = await privateBytes(probe, "Stems.zip");
      if (!probe.check(writtenBytes !== null, "Stems.zip was not written")) return;
      const written = expectTheTrackedZip(probe, writtenBytes, "stems", "the written stems");

      await openWith(probe, `${FOUR_TRACKS}&save-to=download`);
      const { download, path, writes } = await downloadOf(probe, "Track stems…", sentence.downloading("Stems.zip", 3), "the downloaded stems", MADE_MILLISECONDS);
      probe.check(download.suggestedFilename() === "Stems.zip", `the download is named ${download.suggestedFilename()}`);
      probe.check(matched(writes, sentence.downloading("Stems.zip", 3)), `the download was not said: ${JSON.stringify(writes.slice(-3))}`);
      const downloaded = expectTheTrackedZip(probe, readFileSync(path), "stems", "the downloaded stems");
      const entries = (list) => JSON.stringify(list.map(({ name, size, crc }) => [name, size, crc]));
      probe.check(entries(downloaded) === entries(written), `the downloaded entries ${entries(downloaded)} are not the written ${entries(written)}`);
      const names = expectWholeOnDisk(probe, path, "the downloaded stems where they landed");
      probe.check(names.length === 3, `unzip's zip holds ${names.length} entries`);
      await download.delete();
      probe.check((await published(probe)).zipsDownloaded === "1", `${(await published(probe)).zipsDownloaded} downloads are kept for their hour, not 1`);
      const kept = await madeZips(probe);
      probe.check(kept.length === 2 && kept[1] === `${kept[0]}.mark`, `after the download the private directory holds ${JSON.stringify(kept)}, not a zip and its mark`);
    },
  },

  "zip-begin-never-settles": {
    title: "A zip's beginning that never settles before its worker exists: failed at the start's deadline as a worker that never started, the place may be empty, no worker left, nothing written",
    query: `${FOUR_TRACKS}&save-to=private&zip-begin=never&deadline-ms=3000`,
    async run(probe) {
      await expectEndedAfterThePlace(probe, "Track stems…", "Stems.zip", `${sentence.couldNotRender}the render worker did not start in time`, "the beginning that never settles");
    },
  },

  "zip-shared-long-name": {
    title: "Four times the parts the zip holds, a beat apart, every one of one pattern on one track named by 64 KiB of separators: refused before a place with the command's frame within its bound, the track's name slugged once",
    query: "generate=zip-shared-long-name-20000-64&save-to=private",
    deadlineSeconds: 180,
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.tooMany(5000, "arrangement parts"), "the long shared names' parts");
    },
  },

  "zip-dense-pattern-repeats": {
    title: "A thousand three-second parts from bar 101, each repeating 288 times a ten-tick pattern of ten thousand notes: 2.88 million events a part, admitted, the place asked for with the command's frame within its bound, the events counted from the pattern and its repeats and never laid out",
    query: "generate=zip-repeats-1000-10000-10-2880&save-to=private&place=slow",
    async run(probe) {
      await nameTheNextPrivateFile(probe, "Parts.zip");
      // Only the frame is measured: the batch, of billions of events, is never given its place.
      await expectCommandFrame(probe, "Arrangement parts…", "the repeated pattern's parts", { give: false });
      const offered = (await published(probe)).offeredName;
      probe.check(offered === "Parts.zip", `the repeated pattern's parts were not admitted to a place: offered ${offered}`);
    },
  },

  "zip-dense-pattern-made": {
    title: "Five hundred parts sharing a pattern of ten thousand notes, no tempo change: the batch made whole within ten minutes of its place, the time and the command's frame printed",
    query: "generate=zip-dense-500-10000-0&save-to=private&place=slow",
    persistent: true,
    deadlineSeconds: 900,
    async run(probe) {
      if (!expectDiskRoom(probe, 2)) return;
      await nameTheNextPrivateFile(probe, "Parts.zip");
      // The frame is the repeats row's to judge: here five hundred parts are drawn in the same
      // frames, and drawing them alone comes near the bound in a persistent profile.
      const { writes } = await expectCommandFrame(probe, "Arrangement parts…", "the dense pattern's parts", { judged: false });
      const began = Date.now();
      await untilMade(probe, sentence.parts(500, "Parts.zip"), "Parts.zip", "the dense pattern's parts", writes, TEN_MINUTES_MILLISECONDS);
      const seconds = (Date.now() - began) / 1000;
      const checked = await expectPrivateZipWhole(probe, "Parts.zip", 500, "the dense pattern's parts");
      probe.log(`    the dense pattern's 500 parts made in ${seconds.toFixed(1)} s, ${checked.size} bytes`);
      probe.check(seconds <= TEN_MINUTES_MILLISECONDS / 1000, `the dense pattern's parts took ${seconds.toFixed(1)} s, over ten minutes`);
      await removePrivate(probe, "Parts.zip");
      await removeMadeZips(probe);
    },
  },

  "zip-dense-pattern-tempo": {
    title: "Five thousand parts sharing a pattern of ten thousand notes over a hundred thousand tempo changes: refused for the tempo map's work before a place, the command's frame within its bound",
    query: "generate=zip-dense-5000-10000-100000&save-to=private",
    deadlineSeconds: 180,
    async run(probe) {
      await expectRefusedBeforeAPlace(probe, "Arrangement parts…", sentence.tooMuch, "the dense pattern over the tempo map");
    },
  },

  "zip-many-entries": {
    heavy: true,
    title: "The entries' limit of one-note parts on a project saved near the open limit, one among them at the worker's bound on an entry: the command's frame within its bound, the zip whole, the browser and the worker within their bounds, the time printed",
    query: "generate=zip-many-entries&save-to=private&place=slow",
    persistent: true,
    deadlineSeconds: 1500,
    async run(probe) {
      if (!expectDiskRoom(probe, 4)) return;
      await nameTheNextPrivateFile(probe, "Parts.zip");
      await measured(probe, "the many entries", ENTRY_BOUND_MEBIBYTES, async () => {
        const { writes } = await expectCommandFrame(probe, "Arrangement parts…", "the many entries");
        await untilMade(probe, sentence.parts(5000, "Parts.zip"), "Parts.zip", "the many entries", writes, TEN_MINUTES_MILLISECONDS);
      });
      const checked = await expectPrivateZipWhole(probe, "Parts.zip", 5000, "the many entries");
      probe.log(`    the many entries' zip: ${checked.size} bytes`);
      await removePrivate(probe, "Parts.zip");
      await removeMadeZips(probe);
    },
  },

  "zip-at-the-limit": {
    heavy: true,
    title: "Thirty-nine stems of seven minutes, about 3 GiB, written and then downloaded: each within twenty minutes, the browser's growth within a gibibyte, the worker's memory within the costliest stem's estimate, the time and the frames over 50 ms printed; the written file the download's size and its private file gone once the write settled; the download whole by unzip",
    query: "generate=zip-at-the-limit&save-to=private",
    persistent: true,
    deadlineSeconds: 3600,
    async run(probe) {
      if (!expectDiskRoom(probe, LIMIT_ROW_DISK_GIBIBYTES)) return;
      // The costliest stem: seven minutes from the song's start, its request apart, which is a few
      // mebibytes and charged three times over.
      const costliest = ENTRY_MEBIBYTES_A_MINUTE * 7 + WORKER_BASE_MEBIBYTES;
      const workerBound = Math.min(costliest + 3 * 4, ENTRY_BOUND_MEBIBYTES);
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const write = await measured(probe, "the write at the limit", workerBound, async () => {
        const pressed = await zipCommand(probe, "Track stems…");
        await untilMade(probe, sentence.stems(39, "Stems.zip"), "Stems.zip", "the write at the limit", writesOf(pressed), AT_THE_LIMIT_MILLISECONDS);
      });
      probe.check(write.seconds <= AT_THE_LIMIT_MILLISECONDS / 1000, `the write at the limit took ${write.seconds} s, over twenty minutes`);
      const written = await expectPrivateZipWhole(probe, "Stems.zip", 39, "the write at the limit");
      const writtenSize = written.size;
      probe.log(`    the written zip: ${writtenSize} bytes`);
      probe.check(writtenSize > 2.75 * 1073741824 && writtenSize <= 3 * 1073741824, `the written zip is ${writtenSize} bytes, not about 3 GiB`);
      await untilNoMadeZips(probe, "after the write at the limit settled", 60000);
      await removePrivate(probe, "Stems.zip");

      await openWith(probe, "generate=zip-at-the-limit&save-to=download");
      await measured(probe, "the download at the limit", workerBound, async () => {
        const { download, path } = await downloadOf(probe, "Track stems…", sentence.downloading("Stems.zip", 39), "the download at the limit", AT_THE_LIMIT_MILLISECONDS);
        const size = statSync(path).size;
        probe.check(size === writtenSize, `the download is ${size} bytes, the written zip ${writtenSize}`);
        const names = expectWholeOnDisk(probe, path, "the download at the limit");
        probe.check(names.length === 39, `the download at the limit holds ${names.length} entries, not 39`);
        await download.delete();
      });
      await removeMadeZips(probe);
    },
  },

  "zip-twice-at-the-limit": {
    heavy: true,
    title: "The largest WAV downloaded, then the project at the zip's limit opened and its stems downloaded: the WAV let go as the zip's worker begins, the browser's growth over both within a gibibyte, the zip whole by unzip",
    query: "generate=zip-at-the-limit&save-to=private",
    persistent: true,
    deadlineSeconds: 3600,
    async run(probe) {
      if (!expectDiskRoom(probe, LIMIT_ROW_DISK_GIBIBYTES)) return;
      // The project at the limit, as the application saves it, to be opened beside the WAV.
      await edit(probe, "an edit before the project at the limit is saved");
      await nameTheNextPrivateFile(probe, "zip-at-the-limit.evil");
      const saving = await save(probe, "Control+S, the project at the limit");
      await untilWritten(probe, files.saved("zip-at-the-limit.evil"), "the project at the limit saved", writesOf(saving));
      const project = await privateBytes(probe, "zip-at-the-limit.evil");
      await removePrivate(probe, "zip-at-the-limit.evil");
      if (!probe.check(project !== null, "the project at the limit was not saved")) return;
      rmSync(UNZIPPED, { recursive: true, force: true });
      mkdirSync(UNZIPPED, { recursive: true });
      const projectPath = join(UNZIPPED, "zip-at-the-limit.evil");
      writeFileSync(projectPath, project);
      try {
        await openWith(probe, "fixture=one-track-at-the-wav-limit&save-to=download");
        const startMebibytes = Math.round(browserResidentKibibytes() / 1024);
        const most = sampleResident();
        const wav = probe.page.waitForEvent("download", { timeout: AT_THE_LIMIT_MILLISECONDS });
        await zipCommand(probe, "Render WAV…");
        await (await wav).delete();
        await writesFor(probe, 500);
        const afterTheWav = most.soFar();
        probe.check(Number((await published(probe)).heldFiles) === 1, `the WAV's download is not kept: ${(await published(probe)).heldFiles} held`);
        await openFile(probe, projectPath, "zip-at-the-limit.evil", 39);
        const afterTheOpen = most.soFar();
        probe.check(Number((await published(probe)).heldFiles) === 1, `opening the project let the WAV's download go before any zip began: ${(await published(probe)).heldFiles} held`);
        const downloaded = probe.page.waitForEvent("download", { timeout: AT_THE_LIMIT_MILLISECONDS });
        const pressed = await zipCommand(probe, "Track stems…");
        const writes = await untilSaid(probe, sentence.rendering, "the zip after the WAV", writesOf(pressed), ANSWER_MILLISECONDS);
        probe.check(Number((await published(probe)).heldFiles) === 0, `the WAV's download is still held as the zip's worker runs: ${(await published(probe)).heldFiles}`);
        const download = await downloaded;
        const path = await download.path();
        await untilSaid(probe, sentence.downloading("Stems.zip", 39), "the zip after the WAV", writes, AT_THE_LIMIT_MILLISECONDS);
        // One sampling from before the WAV to the zip's end, the project's opening beside the held
        // WAV inside it.
        const peak = most();
        probe.log(`    the browser ${startMebibytes} MiB before the WAV, ${afterTheWav} MiB at its peak through it, ${afterTheOpen} MiB through the project's opening, ${peak} MiB at the peak through the zip`);
        probe.check(peak - startMebibytes <= GROWTH_BOUND_MEBIBYTES, `the browser grew by ${peak - startMebibytes} MiB over the WAV and the zip, over ${GROWTH_BOUND_MEBIBYTES}`);
        const names = expectWholeOnDisk(probe, path, "the zip after the WAV");
        probe.check(names.length === 39, `the zip after the WAV holds ${names.length} entries, not 39`);
        await download.delete();
        await removeMadeZips(probe);
      } finally {
        rmSync(UNZIPPED, { recursive: true, force: true });
      }
    },
  },

  "zip-own-project-refused": {
    title: "A project saved as Stems.zip, then Track stems… to that same file: refused in its sentence, the project's file as it was saved",
    query: `${FOUR_TRACKS}&save-to=private`,
    async run(probe) {
      await edit(probe, "an edit before the project's save");
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const saving = await save(probe, "Control+S, the project saved as Stems.zip");
      await untilWritten(probe, files.saved("Stems.zip"), "the project's save", writesOf(saving));
      const saved = await privateBytes(probe, "Stems.zip");
      await nameTheNextPrivateFile(probe, "Stems.zip");
      const pressed = await zipCommand(probe, "Track stems…");
      const writes = await untilSaid(probe, sentence.openProjectsFile("Stems.zip"), "stems over the project's file", writesOf(pressed), ANSWER_MILLISECONDS);
      writes.push(...(await writesFor(probe, 800)));
      probe.check(!matched(writes, sentence.mayBeEmpty("Stems.zip")) && !matched(writes, /Rendered/), `the refusal said more: ${JSON.stringify(writes)}`);
      probe.check(saved !== null && (await privateBytes(probe, "Stems.zip"))?.equals(saved), "the project's file is not as it was saved");
      await untilNoMadeZips(probe, "the refusal");
    },
  },
};

export const ZIP_ROWS = ROWS;

// What the sounds group's rows share with these.
export { expectRefusedBeforeAPlace, readZip, sentence as zipSentence, untilWaitedFor, wavProblem, zipByDownload, zipCommand };
