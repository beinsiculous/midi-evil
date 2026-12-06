// The files group: New, Open, Save and Save As in the browser, each row in a fresh page of the
// gate's bundle, judged by what the page writes, where its focus is, what the gate's bundle
// publishes on the canvas, and the bytes that reach a file. A file is given through Playwright's
// file chooser, a download is read from Playwright's download, and a write is read back from the
// origin's private file system, where the gate's `?save-to=private` writes in place of the save
// picker no driver reaches. The gate speaks to the bundle through two functions of its page:
// `midiEvilGateWord(what)` lets a read, a write's close or a download that `?read=slow`,
// `?write=slow` or `?download=slow` holds go on, and `midiEvilGateNextFile(name)` names the
// private file the next place asked for is to be. Files a row makes on disk are under the
// repository's target/web-files/. web-app-probe.mjs runs them.

import { mkdirSync, readFileSync, truncateSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { KEYS, chooseAndHearIt, record, refreshAndHear, sendNote, sentence as midiSentence, start } from "./web-app-midi-rows.mjs";
import { FRAME_BOUND_MILLISECONDS, firstSoundSince, longestFrame } from "./web-app-playing-rows.mjs";
import { enterTheEditor, plain } from "./web-app-rows.mjs";

const probes = dirname(fileURLToPath(import.meta.url));
const FIXTURES = join(probes, "fixtures");
const MADE = join(probes, "..", "..", "..", "target", "web-files");
// The most bytes the browser opens, as crates/midi-evil/src/files_elsewhere.rs holds it.
const OPEN_LIMIT_BYTES = 19 * 1048576;
const ANSWER_MILLISECONDS = 10000;
const HEARD_MILLISECONDS = 30000;

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

// The sentences crates/midi-evil/src/speech/files.rs and app/files.rs say.
const sentence = {
  opening: (name) => `Opening ${name}…`,
  opened: (name, tracks) => `Opened ${name}, ${tracks} ${tracks === 1 ? "track" : "tracks"}.`,
  discardQuestion: "Unsaved changes. Discard unsaved changes?",
  discarded: "Discarded the unsaved changes. ",
  keptNothingOpened: "Kept the unsaved changes; nothing opened.",
  keptNoNewProject: "Kept the unsaved changes; no new project.",
  nothingOpened: "Nothing opened.",
  newProject: "New project, 1 track.",
  saving: (name) => `Saving ${name}…`,
  saved: (name) => `Saved ${name}.`,
  savedAsItWas: (name) => `Saved ${name} as it was when Save was pressed; later changes are unsaved.`,
  savedNoLongerOpen: (name) => `Saved ${name}; it is no longer the open project.`,
  stillSaving: (name) => `Still saving ${name}; wait for it to finish.`,
  stillOpening: (name) => `Opening ${name}; wait for it to finish.`,
  wasItKept: (name) => `Was the file kept? ${name} was handed to the browser to download.`,
  notMarked: (name) => `${name} was not marked as saved.`,
  changedQuestion: (name) => `File changed. ${name} has changed since it was saved here. Replace it?`,
  notSaved: "Not saved.",
  couldNotSave: (name) => `Could not save ${name}:`,
  couldNotConfirm: (name) => `Could not confirm that ${name} was saved: the write did not finish.`,
  stillWrittenByAnEarlierSave: (name) => `${name} is still being written by an earlier save; choose another name.`,
  landedAfterAll: (name) => `The earlier save of ${name} finished after all; it holds the project as it was then.`,
  notGiven: (name) => `Could not open ${name}: the browser did not give the file.`,
  tooLarge: (name) => `Could not open ${name}: it is larger than the browser opens (19 MiB).`,
  notAProject: (name) => `Could not open ${name}: it is not a MIDI Evil project.`,
  couldNotOpen: (name) => `Could not open ${name}: `,
  linkNotKept: "Its MIDI link was not kept in the copy.",
  pickerWouldNotAsk: (name) => `The browser would not ask where ${name} goes; try again.`,
  pickerRefused: "The browser would not ask where to save, so a new file is downloaded, now and for the rest of this visit; a file already chosen is still written where it is.",
};

function fixturePath(name) {
  return join(FIXTURES, `${name}.evil`);
}

// A file under target/web-files/, written fresh.
function made(name, bytes) {
  mkdirSync(MADE, { recursive: true });
  const path = join(MADE, name);
  writeFileSync(path, bytes);
  return path;
}

// What the gate's bundle publishes on the canvas, by the name of its data attribute.
function published(probe) {
  return probe.page.evaluate(() => ({ ...document.getElementById("midi-evil-canvas").dataset }));
}

// Reads, pressing nothing, until a write holding `text` arrives; every write read is returned,
// after those already read.
async function untilWritten(probe, text, label, already = [], milliseconds = ANSWER_MILLISECONDS) {
  const said = [...already];
  const until = Date.now() + milliseconds;
  while (!saidIn(said, text) && Date.now() < until) {
    await wait(30);
    said.push(...(await probe.read()).writes.map(plain));
  }
  probe.check(saidIn(said, text), `${label}: nothing holding ${JSON.stringify(text)} was written within ${milliseconds / 1000} s: ${JSON.stringify(said)}`);
  return said;
}

// Reads, pressing nothing, for `milliseconds`: every write.
async function writesFor(probe, milliseconds) {
  const until = Date.now() + milliseconds;
  const said = [];
  while (Date.now() < until) {
    await wait(30);
    said.push(...(await probe.read()).writes.map(plain));
  }
  return said;
}

function saidIn(writes, text) {
  return writes.some((write) => write.includes(text));
}

// Whether `first` was said, and said before `then`, across the writes read in order.
function saidBefore(writes, first, then) {
  const told = writes.join(" ");
  const firstAt = told.indexOf(first);
  return firstAt >= 0 && firstAt < told.indexOf(then);
}

function writesOf(state) {
  return state.writes.map(plain);
}

function gateWord(probe, what) {
  return probe.page.evaluate((word) => window.midiEvilGateWord(word), what);
}

function nameTheNextPrivateFile(probe, name) {
  return probe.page.evaluate((file) => window.midiEvilGateNextFile(file), name);
}

// A file of the origin's private file system, as text; null when there is none.
function privateText(probe, name) {
  return probe.page.evaluate(async (file) => {
    try {
      const directory = await navigator.storage.getDirectory();
      return await (await (await directory.getFileHandle(file)).getFile()).text();
    } catch {
      return null;
    }
  }, name);
}

function writePrivate(probe, name, text) {
  return probe.page.evaluate(
    async ([file, contents]) => {
      const directory = await navigator.storage.getDirectory();
      const writable = await (await directory.getFileHandle(file, { create: true })).createWritable();
      await writable.write(contents);
      await writable.close();
    },
    [name, text],
  );
}

function privateNames(probe) {
  return probe.page.evaluate(async () => {
    const names = [];
    for await (const name of (await navigator.storage.getDirectory()).keys()) names.push(name);
    return names.sort();
  });
}

// The row's page again, fresh, with the files' stand-ins `query` names in place of its own; its
// fixture and any control's setting kept.
function reopenWith(probe, query) {
  const url = new URL(probe.url);
  for (const name of ["save-to", "picker", "framed", "place", "look", "look-at-choice", "read", "write", "stamp", "download"]) url.searchParams.delete(name);
  for (const [name, value] of new URLSearchParams(query)) url.searchParams.set(name, value);
  return probe.open(url.toString());
}

// The project the document is, by the Project name field; focus is left in the editor.
async function expectProjectName(probe, name) {
  const named = await probe.pressUntil("Tab", "Project name");
  probe.check(plain(named.current).endsWith(`text field, ${name}`), `the open project is not ${name}: ${named.current}`);
  await probe.press("Escape");
}

function noteCount(text) {
  return JSON.parse(text).tracks.reduce((sum, track) => sum + track.notes.length, 0);
}

function inTheEditor(probe) {
  return probe.last.activeId === "midi-evil-canvas" || probe.last.activeId === "midi-evil-text-entry";
}

// Into the editor from the page unless focus is in it already, then to a Project menu item by
// Tab, which Enter presses.
async function projectMenu(probe, item) {
  if (!inTheEditor(probe)) await enterTheEditor(probe);
  await probe.pressUntil("Tab", "Project, button");
  const opened = await probe.press("Enter", "Enter on Project");
  probe.check(plain(opened.current).includes("menu open"), "the Project menu does not say it is open");
  return probe.pressUntil("Tab", `${item}, button`, 20);
}

// Project › Open…, and the chooser it opens, which the row answers.
async function beginOpen(probe) {
  await projectMenu(probe, "Open…");
  const chooser = probe.page.waitForEvent("filechooser", { timeout: ANSWER_MILLISECONDS });
  // The menu closes, and says so; nothing is said of a file until one is given.
  const pressed = await probe.press("Enter", "Enter on Open…");
  probe.check(!saidIn(writesOf(pressed), "Open"), `Open said ${JSON.stringify(pressed.writes)} before a file was chosen`);
  return chooser;
}

async function openFile(probe, path, name, tracks, label = `opening ${name}`) {
  const chooser = await beginOpen(probe);
  await chooser.setFiles(path);
  return untilWritten(probe, sentence.opened(name, tracks), label);
}

async function newProject(probe) {
  await projectMenu(probe, "New");
  return probe.press("Enter", "Enter on New");
}

async function saveAs(probe) {
  await projectMenu(probe, "Save as…");
  return probe.press("Enter", "Enter on Save as…");
}

function save(probe, label = "Control+S") {
  return probe.press("Control+s", label);
}

// Into the roll of the arranger's first track unless focus is there, and a note added: an edit.
async function edit(probe, label = "an edit") {
  if (!inTheEditor(probe)) await enterTheEditor(probe);
  if (!plain(probe.last.current).startsWith("Piano roll")) {
    await probe.pressUntil("Alt+PageDown", "Song,");
    const opened = await probe.press("Enter", "Enter, into the roll");
    probe.check(plain(opened.current).startsWith("Piano roll"), `Enter in the arranger reached ${opened.current}`);
  }
  const added = await probe.press("Enter", `Enter in the roll, ${label}`);
  probe.check(added.unsaved, `after ${label} the page does not say unsaved`);
  return added;
}

// The question is open and said by its title and sentence, and the page's focus is on its No.
async function expectQuestion(probe, writes, text, label) {
  probe.check(saidIn(writes, text), `${label}: the question ${JSON.stringify(text)} was not said: ${JSON.stringify(writes)}`);
  const state = await probe.read();
  probe.check(plain(state.current).startsWith("No, button"), `${label}: the question's No does not have focus: ${state.current}`);
  await probe.expectFocus("No, button");
}

function answerNo(probe, label) {
  return probe.press("Enter", `Enter on No, ${label}`);
}

async function answerYes(probe, label) {
  const yes = await probe.press("Shift+Tab", `Shift+Tab to Yes, ${label}`);
  probe.check(plain(yes.current).startsWith("Yes, button"), `${label}: Shift+Tab from No reached ${yes.current}, not Yes`);
  return probe.press("Enter", `Enter on Yes, ${label}`);
}

// A save that downloads, and the download Playwright catches.
async function saveByDownload(probe, saving = () => save(probe)) {
  const downloaded = probe.page.waitForEvent("download", { timeout: ANSWER_MILLISECONDS });
  const pressed = await saving();
  const download = await downloaded;
  return { download, name: download.suggestedFilename(), pressed };
}

async function downloadedText(download) {
  return readFileSync(await download.path(), "utf8");
}

// A file that is not a project, or is too large to open: refused, nothing opened or held, and
// the edit made before it still unsaved.
async function expectRefused(probe, path, name, refusal, { read = true } = {}) {
  const chooser = await beginOpen(probe);
  await chooser.setFiles(path);
  let writes = await untilWritten(probe, sentence.discardQuestion, `${name} over an edit`);
  const yes = await answerYes(probe, `${name}'s discard question`);
  writes = await untilWritten(probe, refusal, name, [...writes, ...writesOf(yes)]);
  if (!read) probe.check(!saidIn(writes, sentence.opening(name)), `${name} was read`);
  probe.check(!saidIn(writes, "Opened"), `${name} was opened`);
  probe.check((await published(probe)).heldFiles === "0", `${name} is still held`);
  probe.check((await probe.read()).unsaved, `refusing ${name} changed the document`);
}

// The page closed as a person closes it: whether it asked before it was left. The close comes
// straight after the row's last input, with nothing evaluated between them.
async function closingAsks(probe, label) {
  let asked = false;
  probe.page.on("dialog", async (dialog) => {
    asked = asked || dialog.type() === "beforeunload";
    await dialog.accept();
  });
  await probe.page.close({ runBeforeUnload: true });
  const until = Date.now() + 3000;
  while (!probe.page.isClosed() && Date.now() < until) await wait(30);
  probe.log(`    ${label}: closing the page ${asked ? "asked" : "did not ask"}`);
  return asked;
}

const ROWS = {
  "open-a-project": {
    title: "Open from the menu (the browser keeps Control+O): the chosen file is opened with no further input, and plays",
    fixture: "clean",
    async run(probe) {
      const chooser = await beginOpen(probe);
      const accept = await (await chooser.element()).evaluate((input) => input.accept);
      probe.check(accept === ".evil,.rmp", `the chooser accepts ${JSON.stringify(accept)}, not .evil and .rmp`);
      await chooser.setFiles(fixturePath("bach"));
      // Nothing is pressed from here: the settlement wakes the application.
      const writes = await untilWritten(probe, sentence.opened("bach.evil", 2), "the chosen file, with no input after it");
      probe.check(saidBefore(writes, sentence.opening("bach.evil"), sentence.opened("bach.evil", 2)), `opening was not said first: ${JSON.stringify(writes)}`);
      probe.check(!probe.last.unsaved, "an opened project is unsaved");
      const after = await published(probe);
      probe.check(after.heldFiles === "0", "the opened file is still held");
      probe.check(after.keptPlaces === "0", "an opened file is kept as a place to save to");
      const song = await probe.pressUntil("Alt+PageDown", "Song,");
      probe.check(plain(song.current).startsWith("Song, track 1 of 2,"), `the project opened is not bach's two tracks: ${song.current}`);
      const since = await probe.page.evaluate(() => performance.now());
      await probe.press("Space", "Space, to play");
      const until = Date.now() + HEARD_MILLISECONDS;
      let heardAt = Infinity;
      while (heardAt === Infinity && Date.now() < until) {
        await wait(100);
        heardAt = await firstSoundSince(probe, since);
      }
      probe.check(heardAt !== Infinity, "Play after the Open: the tap heard nothing");
      await probe.press("Space", "Space, to stop");
    },
  },

  "open-cancelled": {
    title: "A cancelled chooser: Chromium's, cancelled over CDP, says nothing was opened; Firefox's, never answered, says nothing; the application answers keys, and a second Open works",
    fixture: "clean",
    async run(probe) {
      if (probe.browserName === "chromium") {
        // The probe's own taking of choosers is off for the one the browser is to cancel: a
        // chooser the probe takes is never the browser's to answer.
        probe.page.off("filechooser", probe.takesChoosers);
        await probe.cdp.send("Page.setInterceptFileChooserDialog", { enabled: true, cancel: true });
        await projectMenu(probe, "Open…");
        const pressed = await probe.press("Enter", "Enter on Open…, the chooser cancelled");
        await untilWritten(probe, sentence.nothingOpened, "the cancelled chooser", writesOf(pressed));
        await probe.cdp.send("Page.setInterceptFileChooserDialog", { enabled: false });
        probe.page.on("filechooser", probe.takesChoosers);
      } else {
        await beginOpen(probe);
        const writes = await writesFor(probe, 1500);
        probe.check(writes.length === 0, `a chooser left unanswered said ${JSON.stringify(writes)}`);
      }
      const moved = await probe.pressUntil("Alt+PageDown", "Song,", 6);
      probe.check(plain(moved.current).startsWith("Song,"), `the application does not answer keys: ${moved.current}`);
      const writes = await openFile(probe, fixturePath("bach"), "bach.evil", 2, "a second Open");
      probe.check(!saidIn(writes, sentence.discardQuestion), "the second Open asked");
    },
  },

  "open-over-unsaved": {
    title: "Open over unsaved work: the question before anything is read, focus on No; No keeps the edit, Yes adopts",
    fixture: "three-notes",
    async run(probe) {
      await edit(probe);
      let chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      let writes = await untilWritten(probe, sentence.discardQuestion, "the file given over an edit");
      probe.check(!saidIn(writes, sentence.opening("bach.evil")), "the file was read before the question was answered");
      await expectQuestion(probe, writes, sentence.discardQuestion, "Open over an edit");
      const kept = await answerNo(probe, "the discard question");
      writes = await untilWritten(probe, sentence.keptNothingOpened, "No", writesOf(kept));
      writes.push(...(await writesFor(probe, 500)));
      probe.check(!saidIn(writes, "Opening"), `No read the file: ${JSON.stringify(writes)}`);
      probe.check((await probe.read()).unsaved, "No lost the edit's unsaved mark");
      probe.check((await published(probe)).heldFiles === "0", "the file asked about is still held after No");
      chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      writes = await untilWritten(probe, sentence.discardQuestion, "the file given again");
      const adopted = await answerYes(probe, "the discard question");
      await untilWritten(probe, `${sentence.discarded}${sentence.opened("bach.evil", 2)}`, "Yes", writesOf(adopted));
      probe.check(!(await probe.read()).unsaved, "the adopted project is unsaved");
    },
  },

  "open-then-new": {
    title: "Open, then New before the file is given: the file given afterwards goes nowhere",
    fixture: "bach",
    async run(probe) {
      // From bach's two tracks, so the new project's one track is not the fixture's.
      const chooser = await beginOpen(probe);
      const created = await newProject(probe);
      probe.check(saidIn(writesOf(created), sentence.newProject), `New said ${JSON.stringify(created.writes)}`);
      await chooser.setFiles(fixturePath("bach"));
      const writes = await writesFor(probe, 1500);
      probe.check(!saidIn(writes, "Opened") && !saidIn(writes, "Opening"), `the file given after New was opened: ${JSON.stringify(writes)}`);
      probe.check((await published(probe)).heldFiles === "0", "the file given after New is held");
      const song = await probe.pressUntil("Alt+PageDown", "Song,");
      probe.check(plain(song.current).startsWith("Song, track 1 of 1,"), `the new project did not stay: ${song.current}`);
    },
  },

  "open-the-same-file-twice": {
    title: "The same file chosen twice: both are opened",
    fixture: "clean",
    async run(probe) {
      await openFile(probe, fixturePath("bach"), "bach.evil", 2, "the first Open");
      await openFile(probe, fixturePath("bach"), "bach.evil", 2, "the second Open of the same file");
    },
  },

  "open-then-edit": {
    title: "An edit while the chosen file is read (?read=slow): the question, and No keeps the edit",
    fixture: "three-notes",
    query: "read=slow",
    async run(probe) {
      const chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      await untilWritten(probe, sentence.opening("bach.evil"), "the file given");
      await edit(probe, "an edit during the read");
      await gateWord(probe, "read");
      const writes = await untilWritten(probe, sentence.discardQuestion, "the read released after an edit");
      await expectQuestion(probe, writes, sentence.discardQuestion, "the read released after an edit");
      const kept = await answerNo(probe, "the question asked again");
      await untilWritten(probe, sentence.keptNothingOpened, "No", writesOf(kept));
      probe.check((await probe.read()).unsaved, "No lost the edit made during the read");
      await expectProjectName(probe, "three-notes");
    },
  },

  "open-a-file-that-grew": {
    title: "A file rewritten past the limit while the question is open: refused, the document intact (Chromium will not read it; Firefox reads only the length it was chosen at)",
    fixture: "three-notes",
    async run(probe) {
      const path = made("grew.evil", readFileSync(fixturePath("bach")));
      await edit(probe);
      const chooser = await beginOpen(probe);
      await chooser.setFiles(path);
      await untilWritten(probe, sentence.discardQuestion, "the file given over an edit");
      writeFileSync(path, Buffer.alloc(OPEN_LIMIT_BYTES + 1024, 0x20));
      const answered = await answerYes(probe, "the discard question");
      const writes = await untilWritten(probe, "Could not open grew.evil:", "the grown file", writesOf(answered));
      probe.log(`    the grown file was refused with: ${JSON.stringify(writes.filter((write) => write.includes("Could not open")))}`);
      const refusal = probe.browserName === "chromium" ? "The requested file could not be read" : "could not parse project JSON";
      probe.check(saidIn(writes, `Could not open grew.evil: ${refusal}`), `the grown file was not refused as ${probe.browserName} refuses it: ${JSON.stringify(writes)}`);
      probe.check(!saidIn(writes, "Opened"), "the grown file was opened");
      probe.check((await published(probe)).heldFiles === "0", "the grown file is still held");
      probe.check((await probe.read()).unsaved, "the edit's unsaved mark was lost");
      await expectProjectName(probe, "three-notes");
    },
  },

  "open-not-a-project": {
    title: "A file that is JSON but not a project is refused, and changes nothing",
    fixture: "three-notes",
    async run(probe) {
      await edit(probe);
      await expectRefused(probe, made("not-a-project.evil", '{"format": "a shopping list"}'), "not-a-project.evil", sentence.couldNotOpen("not-a-project.evil"));
    },
  },

  "open-not-text": {
    title: "A file that is not text is refused, and changes nothing",
    fixture: "three-notes",
    async run(probe) {
      await edit(probe);
      await expectRefused(probe, made("not-text.evil", Buffer.from([0xff, 0xfe, 0x00, 0x41])), "not-text.evil", sentence.notAProject("not-text.evil"));
    },
  },

  "open-too-large": {
    title: "A sparse file a byte over the limit is refused unread, and changes nothing",
    fixture: "three-notes",
    async run(probe) {
      await edit(probe);
      const path = made("too-large.evil", "");
      truncateSync(path, OPEN_LIMIT_BYTES + 1);
      const chooser = await beginOpen(probe);
      await chooser.setFiles(path);
      const writes = await untilWritten(probe, sentence.tooLarge("too-large.evil"), "too-large.evil");
      probe.check(!saidIn(writes, sentence.opening("too-large.evil")) && !saidIn(writes, sentence.discardQuestion), `the file over the limit was read or asked about: ${JSON.stringify(writes)}`);
      probe.check((await published(probe)).heldFiles === "0", "the file over the limit is still held");
      probe.check((await probe.read()).unsaved, "refusing the file changed the document");
    },
  },

  "save-by-download": {
    title: "Save by downloading (the page's own where it has no save picker; by ?save-to=download where it has one): the bytes reopen equal; Yes clears the mark; No keeps it and the page asks before it is left; a cancelled download answered No is still unsaved",
    fixture: "three-notes",
    asksHowThePageSaves: true,
    query: ({ savesBy }) => (savesBy === "writing" ? "save-to=download" : null),
    async run(probe) {
      await edit(probe);
      const first = await saveByDownload(probe);
      probe.check(first.name === "three-notes.evil", `the download is named ${first.name}`);
      let writes = await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the download", writesOf(first.pressed));
      await expectQuestion(probe, writes, sentence.wasItKept("three-notes.evil"), "the kept-question");
      probe.check((await probe.read()).unsaved, "the page stopped saying unsaved before the answer");
      const yes = await answerYes(probe, "the kept-question");
      await untilWritten(probe, sentence.saved("three-notes.evil"), "Yes", writesOf(yes));
      probe.check(!(await probe.read()).unsaved, "Yes did not clear the unsaved mark");
      const text = await downloadedText(first.download);
      probe.check(noteCount(text) === 4, "the download does not hold the edit");
      // The downloaded bytes opened and downloaded again: the same bytes.
      await openFile(probe, made("three-notes.evil", text), "three-notes.evil", 1, "the download reopened");
      const again = await saveByDownload(probe);
      probe.check((await downloadedText(again.download)) === text, "the reopened download saved to other bytes");
      await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the second download", writesOf(again.pressed));
      await answerNo(probe, "a clean document's kept-question");
      probe.check(!(await probe.read()).unsaved, "No marked a clean document unsaved");
      // No on an edited document keeps it unsaved, and the page asks before it is left.
      await edit(probe, "an edit after the reopen");
      const third = await saveByDownload(probe);
      await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the third download", writesOf(third.pressed));
      const no = await answerNo(probe, "an edited document's kept-question");
      await untilWritten(probe, sentence.notMarked("three-notes.evil"), "No", writesOf(no));
      probe.check((await probe.read()).unsaved, "No cleared the unsaved mark");
      probe.check(await probe.pageAnswersUnsaved(), "after No the page does not ask before it is left");
      // A download the driver cancels, answered No: still unsaved. The page is told nothing.
      const cancelled = await saveByDownload(probe);
      await cancelled.download.cancel();
      writes = await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the cancelled download", writesOf(cancelled.pressed));
      probe.check(!saidIn(writes, "Could not"), `the page was told of the cancel: ${JSON.stringify(writes)}`);
      await answerNo(probe, "a cancelled download's kept-question");
      probe.check((await probe.read()).unsaved, "a cancelled download answered No is not unsaved");
      probe.log("    a cancelled download told the page nothing: its question was asked as any other's");
    },
  },

  "save-by-writing": {
    title: "Save by writing (?save-to=private): the bytes read back, the sentence and the mark come with no input, and a second Save writes the same place",
    fixture: "three-notes",
    query: "save-to=private",
    async run(probe) {
      await edit(probe);
      const pressed = await save(probe);
      // Nothing is pressed from here: the write's close wakes the application.
      const writes = await untilWritten(probe, sentence.saved("private-1.evil"), "the write, with no input after it", writesOf(pressed));
      probe.check(saidBefore(writes, sentence.saving("private-1.evil"), sentence.saved("private-1.evil")), `saving was not said first: ${JSON.stringify(writes)}`);
      probe.check(!(await probe.read()).unsaved, "after the close the page still says unsaved");
      const first = await privateText(probe, "private-1.evil");
      probe.check(first !== null && noteCount(first) === 4, "the written file does not hold the edit");
      await edit(probe, "a second edit");
      const second = await save(probe, "Control+S again");
      await untilWritten(probe, sentence.saved("private-1.evil"), "the second Save", writesOf(second));
      const names = await privateNames(probe);
      probe.check(JSON.stringify(names) === JSON.stringify(["private-1.evil"]), `the second Save made another file: ${JSON.stringify(names)}`);
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 5, "the second Save did not write the same place");
      probe.check((await published(probe)).keptPlaces === "1", "the place written is not the one kept");
      // Save As keeps its own place in place of the first; an Open keeps none.
      const savedAs = await saveAs(probe);
      await untilWritten(probe, sentence.saved("private-2.evil"), "Save As", writesOf(savedAs));
      probe.check((await published(probe)).keptPlaces === "1", "Save As kept a second place, or none");
      await openFile(probe, fixturePath("bach"), "bach.evil", 2, "an Open after the saves");
      probe.check((await published(probe)).keptPlaces === "0", "the place of a project no longer open is still kept");
    },
  },

  "save-while-the-place-is-chosen": {
    title: "An edit while the place is chosen (?place=slow): what is written is the project when Save was pressed, and the edit stays unsaved",
    fixture: "three-notes",
    query: "save-to=private&place=slow",
    async run(probe) {
      await edit(probe);
      await save(probe);
      await edit(probe, "an edit while the place is chosen");
      await gateWord(probe, "place");
      await untilWritten(probe, sentence.savedAsItWas("private-1.evil"), "the place chosen after an edit");
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 4, "what was written is not the project when Save was pressed");
      probe.check((await probe.read()).unsaved, "the edit made while the place was chosen is not unsaved");
    },
  },

  "save-as-then-edit": {
    title: "Save As, an edit, the close (?write=slow): unsaved, the edit kept, and the next Save writes the file Save As chose",
    fixture: "three-notes",
    query: "save-to=private&write=slow",
    async run(probe) {
      const pressed = await saveAs(probe);
      await untilWritten(probe, sentence.saving("private-1.evil"), "Save As", writesOf(pressed));
      await edit(probe, "an edit during the write");
      await gateWord(probe, "write");
      await untilWritten(probe, sentence.savedAsItWas("private-1.evil"), "the close after an edit");
      probe.check((await probe.read()).unsaved, "after the close with an edit between, the page does not say unsaved");
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 3, "the file Save As wrote holds the later edit");
      probe.check((await published(probe)).keptPlaces === "1", "the place Save As chose is not kept");
      const second = await save(probe, "Control+S, to the place Save As chose");
      await untilWritten(probe, sentence.saving("private-1.evil"), "the next Save", writesOf(second));
      await gateWord(probe, "write");
      await untilWritten(probe, sentence.saved("private-1.evil"), "the next Save's close");
      const names = await privateNames(probe);
      probe.check(JSON.stringify(names) === JSON.stringify(["private-1.evil"]), `the next Save did not write the file Save As chose: ${JSON.stringify(names)}`);
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 4, "the edit made during the first write was lost");
      probe.check(!(await probe.read()).unsaved, "after the next Save the page still says unsaved");
    },
  },

  "save-then-new": {
    title: "New during a slow write: the new document untouched, the file whole, and the sentence says it is no longer open",
    fixture: "three-notes",
    query: "save-to=private&write=slow",
    async run(probe) {
      await edit(probe);
      const pressed = await save(probe);
      await untilWritten(probe, sentence.saving("private-1.evil"), "the save", writesOf(pressed));
      const asked = await newProject(probe);
      await expectQuestion(probe, writesOf(asked), sentence.discardQuestion, "New during the write");
      const created = await answerYes(probe, "New's question");
      probe.check(saidIn(writesOf(created), `${sentence.discarded}${sentence.newProject}`), `New said ${JSON.stringify(created.writes)}`);
      await gateWord(probe, "write");
      await untilWritten(probe, sentence.savedNoLongerOpen("private-1.evil"), "the close after New");
      probe.check(!(await probe.read()).unsaved, "the new document is unsaved");
      const text = await privateText(probe, "private-1.evil");
      probe.check(text !== null && noteCount(text) === 4, "the written file is not whole");
      probe.check((await published(probe)).keptPlaces === "0", "the place of the document no longer open is kept");
      // The new project's roll is empty: the closed write put none of the saved notes back.
      const shown = await probe.read();
      probe.check(plain(shown.current).startsWith("Piano roll, empty"), `the open document is not the new project: ${shown.current}`);
      // The new document's Save asks for its own place, and the closed file is left as it was.
      await edit(probe, "an edit to the new project");
      const saved = await save(probe, "Control+S on the new project");
      await untilWritten(probe, sentence.saving("private-2.evil"), "the new project's save", writesOf(saved));
      await gateWord(probe, "write");
      await untilWritten(probe, sentence.saved("private-2.evil"), "the new project's close");
      probe.check(noteCount(await privateText(probe, "private-2.evil")) === 1, "the new project's file does not hold its one note");
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 4, "the new project's save changed the closed file");
    },
  },

  "save-over-a-changed-file": {
    title: "A kept file rewritten between two Saves: the question; No leaves the other bytes, Yes replaces them",
    fixture: "three-notes",
    query: "save-to=private",
    async run(probe) {
      await edit(probe);
      const first = await save(probe);
      await untilWritten(probe, sentence.saved("private-1.evil"), "the first save", writesOf(first));
      const theirs = "someone else's bytes, of another length";
      await writePrivate(probe, "private-1.evil", theirs);
      await edit(probe, "an edit after the file changed");
      const pressed = await save(probe, "Control+S over the changed file");
      const writes = await untilWritten(probe, sentence.changedQuestion("private-1.evil"), "the changed file", writesOf(pressed));
      await expectQuestion(probe, writes, sentence.changedQuestion("private-1.evil"), "the changed file");
      const no = await answerNo(probe, "the changed file's question");
      await untilWritten(probe, sentence.notSaved, "No", writesOf(no));
      probe.check((await privateText(probe, "private-1.evil")) === theirs, "No wrote over the other bytes");
      probe.check((await probe.read()).unsaved, "No cleared the unsaved mark");
      const again = await save(probe, "Control+S again");
      await untilWritten(probe, sentence.changedQuestion("private-1.evil"), "the changed file, again", writesOf(again));
      const yes = await answerYes(probe, "the changed file's question");
      await untilWritten(probe, sentence.saved("private-1.evil"), "Yes", writesOf(yes));
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 5, "Yes did not replace the other bytes");
    },
  },

  "save-when-the-look-never-answers": {
    title: "A kept place whose file is never looked at (?look=never): asked about at the deadline, and Yes writes it",
    fixture: "three-notes",
    query: "save-to=private&look=never&files-deadline-ms=1500",
    async run(probe) {
      await edit(probe);
      const first = await save(probe);
      await untilWritten(probe, sentence.saved("private-1.evil"), "the first save", writesOf(first));
      await edit(probe, "an edit after the first save");
      const pressed = await save(probe, "Control+S to the kept place");
      const writes = await untilWritten(probe, sentence.changedQuestion("private-1.evil"), "the look past its deadline", writesOf(pressed));
      await expectQuestion(probe, writes, sentence.changedQuestion("private-1.evil"), "the look past its deadline");
      const yes = await answerYes(probe, "the question after the look");
      await untilWritten(probe, sentence.saved("private-1.evil"), "Yes", writesOf(yes));
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 5, "Yes did not write the kept place");
      probe.check(!(await probe.read()).unsaved, "after Yes's write the page still says unsaved");
    },
  },

  "save-when-the-stamp-is-unreadable": {
    title: "A write whose file's time could not be recorded (?stamp=unreadable-once): Saved, and the next Save there asks",
    fixture: "three-notes",
    query: "save-to=private&stamp=unreadable-once",
    async run(probe) {
      await edit(probe);
      const first = await save(probe);
      await untilWritten(probe, sentence.saved("private-1.evil"), "the write left unrecorded", writesOf(first));
      probe.check(!(await probe.read()).unsaved, "a write that closed is not saved");
      await edit(probe, "an edit after it");
      const pressed = await save(probe, "Control+S to the place");
      const writes = await untilWritten(probe, sentence.changedQuestion("private-1.evil"), "the next Save", writesOf(pressed));
      await expectQuestion(probe, writes, sentence.changedQuestion("private-1.evil"), "the next Save");
      const yes = await answerYes(probe, "the question");
      await untilWritten(probe, sentence.saved("private-1.evil"), "Yes", writesOf(yes));
      probe.check(noteCount(await privateText(probe, "private-1.evil")) === 5, "Yes did not write the place");
    },
  },

  "save-refused-while-saving": {
    title: "A second Save while one is writing is refused in a sentence",
    fixture: "three-notes",
    query: "save-to=private&write=slow",
    async run(probe) {
      await edit(probe);
      const pressed = await save(probe);
      await untilWritten(probe, sentence.saving("private-1.evil"), "the save", writesOf(pressed));
      probe.check((await probe.read()).unsaved, "a save in flight is not unsaved work");
      const again = await save(probe, "Control+S during the write");
      await untilWritten(probe, sentence.stillSaving("private-1.evil"), "the second Save", writesOf(again));
      await gateWord(probe, "write");
      await untilWritten(probe, sentence.saved("private-1.evil"), "the close");
      probe.check(JSON.stringify(await privateNames(probe)) === JSON.stringify(["private-1.evil"]), "the refused Save wrote");
    },
  },

  "save-fails": {
    title: "A write that fails (?write=fails): the sentence, still unsaved, the old content intact, and the next Save asks",
    fixture: "three-notes",
    query: "save-to=private&write=fails",
    async run(probe) {
      await writePrivate(probe, "existing.evil", "the old content");
      await nameTheNextPrivateFile(probe, "existing.evil");
      await edit(probe);
      const pressed = await save(probe);
      await untilWritten(probe, sentence.couldNotSave("existing.evil"), "the failed write", writesOf(pressed));
      probe.check((await probe.read()).unsaved, "a failed write cleared the unsaved mark");
      probe.check((await privateText(probe, "existing.evil")) === "the old content", "the failed write changed the old content");
      const next = await save(probe, "Control+S after the failure");
      // A place is asked for again: the next private file, not the one that failed.
      await untilWritten(probe, sentence.couldNotSave("private-1.evil"), "the next Save, which asks", writesOf(next));
    },
  },

  "save-a-bad-name": {
    title: "A project opened as theme?.rmp is downloaded as theme_.evil, and the name offered is that under ?save-to=private too",
    fixture: "clean",
    query: "save-to=download",
    async run(probe) {
      const path = made("theme?.rmp", readFileSync(fixturePath("bach")));
      await openFile(probe, path, "theme?.rmp", 2, "theme?.rmp");
      const downloaded = await saveByDownload(probe);
      probe.check(downloaded.name === "theme_.evil", `the download is named ${downloaded.name}`);
      probe.check((await published(probe)).offeredName === "theme_.evil", "the name offered is not theme_.evil");
      await untilWritten(probe, sentence.wasItKept("theme_.evil"), "the download", writesOf(downloaded.pressed));
      await answerNo(probe, "the kept-question");
      await reopenWith(probe, "save-to=private");
      await openFile(probe, path, "theme?.rmp", 2, "theme?.rmp, writing");
      const pressed = await save(probe);
      await untilWritten(probe, sentence.saved("private-1.evil"), "the write", writesOf(pressed));
      probe.check((await published(probe)).offeredName === "theme_.evil", "under ?save-to=private the name offered is not theme_.evil");
    },
  },

  "save-a-linked-project": {
    title: "A project with a MIDI link, downloaded: the bytes carry no link, and the sentence says so",
    fixture: "clean",
    query: "save-to=download",
    async run(probe) {
      const project = JSON.parse(readFileSync(fixturePath("three-notes"), "utf8"));
      project.source_midi = "/home/someone/song.mid";
      await openFile(probe, made("linked.evil", JSON.stringify(project)), "linked.evil", 1, "the linked project");
      const downloaded = await saveByDownload(probe);
      const link = JSON.parse(await downloadedText(downloaded.download)).source_midi ?? null;
      probe.check(link === null, `the download carries the link: ${link}`);
      await untilWritten(probe, sentence.wasItKept("linked.evil"), "the download", writesOf(downloaded.pressed));
      const yes = await answerYes(probe, "the kept-question");
      await untilWritten(probe, `${sentence.saved("linked.evil")} ${sentence.linkNotKept}`, "Yes", writesOf(yes));
      probe.check(!(await probe.read()).unsaved, "the copy without its link, kept, is not saved");
    },
  },

  "save-abandoned": {
    title: "A write that never closes: abandoned at its deadline; a Save to the same file refused, to another written; the late close said",
    fixture: "three-notes",
    query: "save-to=private&write=never&files-deadline-ms=1500",
    async run(probe) {
      await edit(probe);
      const pressed = await save(probe);
      await untilWritten(probe, sentence.couldNotConfirm("private-1.evil"), "the write past its deadline", writesOf(pressed));
      probe.check((await probe.read()).unsaved, "an abandoned write cleared the unsaved mark");
      probe.check((await published(probe)).abandonedWrites === "1", "the abandoned write is not kept");
      await nameTheNextPrivateFile(probe, "private-1.evil");
      const same = await save(probe, "Control+S to the same file");
      await untilWritten(probe, sentence.stillWrittenByAnEarlierSave("private-1.evil"), "the same file", writesOf(same));
      const another = await save(probe, "Control+S to another file");
      await untilWritten(probe, sentence.saving("private-2.evil"), "another file", writesOf(another));
      // The word lets both held closes go on: the abandoned write's and the other file's.
      await gateWord(probe, "write");
      const writes = await untilWritten(probe, sentence.landedAfterAll("private-1.evil"), "the late close");
      await untilWritten(probe, sentence.saved("private-2.evil"), "the other file's close", writes);
      probe.check(!(await probe.read()).unsaved, "after the other file's close the page still says unsaved");
      probe.check((await published(probe)).abandonedWrites === "0", "the settled write is still kept");
    },
  },

  "open-never-read": {
    title: "A read that never answers (?read=never): said at its deadline, and Save works after it",
    fixture: "three-notes",
    query: "read=never&save-to=private&files-deadline-ms=1500",
    async run(probe) {
      const chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      await untilWritten(probe, sentence.notGiven("bach.evil"), "the read past its deadline");
      probe.check((await published(probe)).heldFiles === "0", "the file never read is still held");
      await edit(probe);
      const pressed = await save(probe);
      await untilWritten(probe, sentence.saved("private-1.evil"), "Save after it", writesOf(pressed));
    },
  },

  "save-when-the-picker-refuses": {
    title: "A picker that refuses to open on a page that is not framed ends the save and turns nothing; refused again, none chosen or cancelled between, it turns the save, and the visit, to downloads, said once; one chosen between, the next is asked for again; framed (?framed=yes), the first refusal turns them",
    fixture: "three-notes",
    query: "picker=refuses",
    savesBy: ["writing"],
    async run(probe) {
      await edit(probe);
      const refused = await save(probe, "Control+S, the picker refusing on a page not framed");
      const unframed = await untilWritten(probe, sentence.pickerWouldNotAsk("three-notes.evil"), "the unframed refusal", writesOf(refused));
      probe.check(!saidIn(unframed, sentence.pickerRefused), "the unframed refusal turned the visit to downloads");
      probe.check((await published(probe)).savesBy === "writing", "the unframed refusal turned the visit to downloads");
      probe.check((await probe.read()).unsaved, "the unframed refusal marked the document saved");
      // A picker that always refuses must still let the page save.
      const again = await saveByDownload(probe, () => save(probe, "Control+S, the picker refusing a second time in a row"));
      let writes = await untilWritten(probe, sentence.pickerRefused, "the second refusal in a row", writesOf(again.pressed));
      await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the second refusal's download", writes);
      probe.check((await published(probe)).savesBy !== "writing", "the second refusal in a row did not turn the visit to downloads");
      await answerNo(probe, "the second refusal's kept-question");

      await reopenWith(probe, "picker=refuses-unless-named&save-to=private");
      await edit(probe);
      let pressed = await save(probe, "Control+S, the picker refusing");
      await untilWritten(probe, sentence.pickerWouldNotAsk("three-notes.evil"), "the first refusal", writesOf(pressed));
      await nameTheNextPrivateFile(probe, "chosen.evil");
      pressed = await save(probe, "Control+S, a place chosen after a refusal");
      await untilWritten(probe, sentence.saved("chosen.evil"), "the place chosen", writesOf(pressed));
      pressed = await saveAs(probe);
      writes = await untilWritten(probe, sentence.pickerWouldNotAsk("chosen.evil"), "a refusal after a place was chosen", writesOf(pressed));
      writes.push(...(await writesFor(probe, 500)));
      probe.check(!saidIn(writes, sentence.pickerRefused), "a refusal after a place was chosen turned the visit to downloads");
      probe.check((await published(probe)).savesBy === "writing", "a refusal after a place was chosen turned the visit to downloads");

      await reopenWith(probe, "picker=refuses&framed=yes");
      await edit(probe);
      const first = await saveByDownload(probe);
      writes = await untilWritten(probe, sentence.pickerRefused, "the refused picker", writesOf(first.pressed));
      await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the download", writes);
      await answerNo(probe, "the kept-question");
      const second = await saveByDownload(probe);
      writes = await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the second download", writesOf(second.pressed));
      probe.check(!saidIn(writes, sentence.pickerRefused), "the refusal was said again");
      await answerNo(probe, "the second kept-question");
    },
  },

  "one-at-a-time": {
    title: "One file operation at a time: Save during a held read refused; a file given during a slow write adopted only after it; while the kept-question is open, Open is not reached",
    fixture: "three-notes",
    query: "read=slow&save-to=private",
    async run(probe) {
      let chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      await untilWritten(probe, sentence.opening("bach.evil"), "the held read");
      const refused = await save(probe, "Control+S during the read");
      await untilWritten(probe, sentence.stillOpening("bach.evil"), "Save during the read", writesOf(refused));
      await gateWord(probe, "read");
      await untilWritten(probe, sentence.opened("bach.evil", 2), "the released read");

      await reopenWith(probe, "save-to=private&write=slow");
      await edit(probe);
      const saving = await save(probe);
      await untilWritten(probe, sentence.saving("private-1.evil"), "the slow write", writesOf(saving));
      chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      let writes = await writesFor(probe, 800);
      probe.check(
        !saidIn(writes, "Opening") && !saidIn(writes, "Opened") && !saidIn(writes, sentence.discardQuestion),
        `a file given during the write was read or asked about: ${JSON.stringify(writes)}`,
      );
      await gateWord(probe, "write");
      writes = await untilWritten(probe, sentence.opened("bach.evil", 2), "the file given during the write", writes);
      probe.check(saidBefore(writes, sentence.saved("private-1.evil"), sentence.opening("bach.evil")), `the file was adopted before "Saved private-1.evil.": ${JSON.stringify(writes)}`);

      // While the kept-question holds the application, Tab stays within it: Open is never
      // reached, so no file can be given before the answer. After it, Open works.
      await reopenWith(probe, "save-to=download");
      await edit(probe);
      const downloaded = await saveByDownload(probe);
      writes = await untilWritten(probe, sentence.wasItKept("three-notes.evil"), "the download", writesOf(downloaded.pressed));
      await expectQuestion(probe, writes, sentence.wasItKept("three-notes.evil"), "the kept-question");
      for (let count = 0; count < 4; count += 1) {
        const state = await probe.press("Tab", "Tab in the kept-question");
        probe.check(/^(Yes|No), button/.test(plain(state.current)), `Tab left the kept-question for ${state.current}`);
      }
      await probe.press("Escape", "Escape, which is No");
      chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      await untilWritten(probe, sentence.discardQuestion, "a file given after the answer");
      await answerNo(probe, "the discard question");
    },
  },

  "open-while-recording": {
    title: "A take, Open, Yes: the take ends; notes sent and a take begun during the held read: asked again, and No keeps the take",
    fixture: "clean",
    query: "read=slow",
    standIn: {},
    async run(probe) {
      await start(probe, { inputs: [KEYS] });
      await refreshAndHear(probe, midiSentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      await record(probe);
      await sendNote(probe, KEYS, 60);
      await wait(200);
      await sendNote(probe, KEYS, 60, false);
      const chooser = await beginOpen(probe);
      await chooser.setFiles(fixturePath("bach"));
      await untilWritten(probe, sentence.discardQuestion, "Open during a take");
      const yes = await answerYes(probe, "the discard question");
      await untilWritten(probe, sentence.opening("bach.evil"), "Yes during a take", writesOf(yes));
      probe.check((await published(probe)).transportPhase !== "recording", "Yes did not end the take");
      await record(probe);
      await sendNote(probe, KEYS, 64);
      await wait(200);
      await sendNote(probe, KEYS, 64, false);
      await gateWord(probe, "read");
      await untilWritten(probe, sentence.discardQuestion, "the read released during a take");
      const no = await answerNo(probe, "the question asked again");
      await untilWritten(probe, sentence.keptNothingOpened, "No", writesOf(no));
      probe.check((await published(probe)).transportPhase === "recording", "No ended the take");
    },
  },

  leaving: {
    title: "Leaving asks after a click and an edit, during a slow write of an edited and of a clean document, and after an edit with no frame before it; not after a completed save",
    fixture: "three-notes",
    query: "save-to=private&write=slow",
    async run(probe) {
      // Every step ends on input and then the close, with nothing evaluated between them.
      const clickTheCanvas = async () => {
        const box = await probe.page.locator("#midi-evil-canvas").boundingBox();
        await probe.page.mouse.click(box.x + box.width / 2, box.y + box.height - 10);
      };
      await clickTheCanvas();
      await probe.settle();
      await probe.read();
      await edit(probe);
      probe.check(await closingAsks(probe, "after a click and an edit"), "after a click and an edit, closing did not ask");

      await probe.open(probe.url);
      await edit(probe);
      const pressed = await save(probe);
      await untilWritten(probe, sentence.saving("private-1.evil"), "the slow write", writesOf(pressed));
      await probe.page.keyboard.press("Home");
      probe.check(await closingAsks(probe, "during a slow write"), "during a slow write, closing did not ask");

      // A document with nothing unsaved is unsaved work while it is being written.
      await probe.open(probe.url);
      await enterTheEditor(probe);
      probe.check(!probe.last.unsaved, "the fixture opened unsaved");
      const clean = await save(probe, "Control+S on a clean document");
      await untilWritten(probe, sentence.saving("private-1.evil"), "the clean document's slow write", writesOf(clean));
      probe.check((await probe.read()).unsaved, "a clean document being written does not say unsaved");
      await probe.page.keyboard.press("Home");
      probe.check(await closingAsks(probe, "a clean document during a slow write"), "a clean document during a slow write, closing did not ask");

      await probe.open(probe.url);
      await edit(probe);
      const saved = await save(probe);
      await untilWritten(probe, sentence.saving("private-1.evil"), "a write", writesOf(saved));
      await gateWord(probe, "write");
      await untilWritten(probe, sentence.saved("private-1.evil"), "the close");
      await clickTheCanvas();
      probe.check(!(await closingAsks(probe, "after a completed save")), "after a completed save, closing asked");

      await probe.open(probe.url);
      await enterTheEditor(probe);
      await probe.pressUntil("Alt+PageDown", "Song,");
      await probe.press("Enter", "Enter, into the roll");
      await probe.page.keyboard.press("Enter");
      probe.check(await closingAsks(probe, "an edit with no frame before the close"), "an edit with no frame before the close did not ask");
    },
  },

  "question-by-keyboard": {
    title: "The question by keyboard: Tab stays within it, Space presses and plays nothing, undo does nothing, Escape is No, focus returns to the roll; a click on its sentence then Enter is No; a click on the menu behind it does nothing",
    fixture: "three-notes",
    async run(probe) {
      // The click on the Project menu, aimed before any question: it draws the menu.
      await enterTheEditor(probe);
      const unclicked = await underTheProjectMenu(probe);
      await clickTheProjectMenu(probe);
      await probe.settle(300);
      probe.check(!(await underTheProjectMenu(probe)).equals(unclicked), "the click at the Project menu drew no menu");
      await probe.press("Escape", "Escape, closing the menu");
      await probe.settle(300);
      await edit(probe);
      let asked = await newProject(probe);
      await expectQuestion(probe, writesOf(asked), sentence.discardQuestion, "New over an edit");
      const undone = await probe.press("Control+z", "Control+Z behind the question");
      probe.check(undone.writes.length === 0 && undone.unsaved, `undo behind the question changed the project: ${JSON.stringify(undone.writes)}`);
      // Save is the application's from anywhere, the question's button included.
      const saved = await probe.press("Control+s", "Control+S behind the question");
      await probe.settle(300);
      const afterSave = [...writesOf(saved), ...writesOf(await probe.read())];
      probe.check(afterSave.length === 0, `Control+S behind the question ran a command: ${JSON.stringify(afterSave)}`);
      let state = await probe.press("Tab", "Tab in the question");
      probe.check(plain(state.current).startsWith("Yes, button"), `Tab from No reached ${state.current}, not Yes`);
      state = await probe.press("Tab", "Tab again in the question");
      probe.check(plain(state.current).startsWith("No, button"), `Tab from Yes reached ${state.current}, not No`);
      state = await probe.press("Shift+Tab", "Shift+Tab in the question");
      probe.check(plain(state.current).startsWith("Yes, button"), `Shift+Tab from No reached ${state.current}, not Yes`);
      state = await probe.press("Shift+Tab", "Shift+Tab again");
      probe.check(plain(state.current).startsWith("No, button"), `Shift+Tab from Yes reached ${state.current}, not No`);
      const escaped = await probe.press("Escape", "Escape, which is No");
      probe.check(saidIn(writesOf(escaped), sentence.keptNoNewProject), `Escape said ${JSON.stringify(escaped.writes)}`);
      await probe.settle();
      state = await probe.read();
      // Asked from the menu, whose button is gone once the question closes: focus goes to the roll.
      probe.check(plain(state.current).startsWith("Piano roll"), `focus did not return to the roll: ${state.current}`);
      await probe.expectFocus("Piano roll");
      asked = await newProject(probe);
      await expectQuestion(probe, writesOf(asked), sentence.discardQuestion, "New asked again");
      const spaced = await probe.press("Space", "Space on No");
      probe.check(saidIn(writesOf(spaced), sentence.keptNoNewProject), `Space on No said ${JSON.stringify(spaced.writes)}`);
      probe.check((await published(probe)).transportPhase === "stopped", "Space on the question played");
      await probe.settle();
      probe.check(plain((await probe.read()).current).startsWith("Piano roll"), "focus did not return to the roll a second time");
      // The question's sentence, clicked, then Enter: No. The Project menu, clicked behind it:
      // nothing. The question is drawn at the canvas's centre, its sentence the centre's line.
      asked = await newProject(probe);
      await expectQuestion(probe, writesOf(asked), sentence.discardQuestion, "New asked a third time");
      const box = await probe.page.locator("#midi-evil-canvas").boundingBox();
      await probe.page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
      await probe.settle();
      const clicked = await probe.read();
      probe.check(clicked.writes.length === 0, `a click on the question's sentence said ${JSON.stringify(clicked.writes)}`);
      const beforeTheClick = await underTheProjectMenu(probe);
      await clickTheProjectMenu(probe);
      await probe.settle(300);
      const behind = await probe.read();
      probe.check(behind.writes.length === 0, `a click on the Project menu behind the question said ${JSON.stringify(behind.writes)}`);
      probe.check((await underTheProjectMenu(probe)).equals(beforeTheClick), "a click behind the question drew the Project menu");
      const entered = await probe.press("Enter", "Enter after the clicks");
      probe.check(saidIn(writesOf(entered), sentence.keptNoNewProject), `Enter after the clicks said ${JSON.stringify(entered.writes)}`);
    },
  },

  "question-over-a-window": {
    title: "The question over the Keyboard notes window: Tab and Shift+Tab stay between Yes and No, and a click on the window does nothing until the question is answered",
    fixture: "three-notes",
    async run(probe) {
      await edit(probe);
      await projectMenu(probe, "Keyboard notes…");
      const opened = await probe.press("Enter", "Enter on Keyboard notes…");
      probe.check(saidIn(writesOf(opened), "The Keyboard notes window is open"), `Keyboard notes… said ${JSON.stringify(opened.writes)}`);
      const asked = await newProject(probe);
      await expectQuestion(probe, writesOf(asked), sentence.discardQuestion, "New with the window open");
      for (const [key, button] of [["Tab", "Yes"], ["Tab", "No"], ["Shift+Tab", "Yes"], ["Shift+Tab", "No"]]) {
        const state = await probe.press(key, `${key} in the question`);
        probe.check(plain(state.current).startsWith(`${button}, button`), `${key} in the question reached ${state.current}, not ${button}`);
      }
      const box = await probe.page.locator("#midi-evil-canvas").boundingBox();
      const clickTheWindow = () => probe.page.mouse.click(box.x + KEYBOARD_NOTES_TEXT_AT[0], box.y + KEYBOARD_NOTES_TEXT_AT[1]);
      await clickTheWindow();
      await probe.settle(300);
      const behind = await probe.read();
      probe.check(behind.writes.length === 0, `a click on the window behind the question said ${JSON.stringify(behind.writes)}`);
      await probe.expectFocus("No, button");
      const escaped = await probe.press("Escape", "Escape, which is No");
      await untilWritten(probe, sentence.keptNoNewProject, "Escape", writesOf(escaped));
      // The same click, the question answered, reaches the window: the click above was aimed.
      await clickTheWindow();
      await probe.settle(300);
      const reached = await probe.read();
      probe.check(plain(reached.current).startsWith("Keyboard notes, one chord a line"), `the click on the window, after the answer, reached ${reached.current}`);
    },
  },

  "save-frames": {
    title: "From Save to its completion, no frame over the bound, for bach and one-track-at-the-limit",
    fixture: "bach",
    query: "save-to=private",
    async run(probe) {
      for (const fixture of ["bach", "one-track-at-the-limit"]) {
        if (fixture !== "bach") {
          const url = new URL(probe.url);
          url.searchParams.set("fixture", fixture);
          await probe.open(url.toString());
        }
        await enterTheEditor(probe);
        const since = await probe.page.evaluate(() => performance.now());
        const pressed = await save(probe);
        await untilWritten(probe, sentence.saved("private-1.evil"), `${fixture}'s save`, writesOf(pressed));
        const longest = await longestFrame(probe, since);
        probe.log(`    ${fixture}: the longest frame from Save to its completion: ${Math.round(longest)} ms`);
        probe.check(longest <= FRAME_BOUND_MILLISECONDS, `${fixture}: a frame from Save to its completion took ${Math.round(longest)} ms, over ${FRAME_BOUND_MILLISECONDS}`);
      }
    },
  },

  "the-largest-project": {
    title: "Printed, not bounded: the 150,000-note project's Save and Open, their longest frames and the application's memory",
    query: "generate=notes-150000&save-to=private",
    async run(probe) {
      const memory = async () => Number((await published(probe)).wasmMemory) / 1048576;
      await enterTheEditor(probe);
      const before = await memory();
      let since = await probe.page.evaluate(() => performance.now());
      const pressed = await save(probe);
      await untilWritten(probe, sentence.saved("private-1.evil"), "the save", writesOf(pressed), 60000);
      probe.log(`    Save: longest frame ${Math.round(await longestFrame(probe, since))} ms; wasm memory ${before.toFixed(1)} → ${(await memory()).toFixed(1)} MiB`);
      const text = await privateText(probe, "private-1.evil");
      const opened = await memory();
      since = await probe.page.evaluate(() => performance.now());
      await openFile(probe, made("notes-150000.evil", text), "notes-150000.evil", 1, "the largest project");
      probe.log(`    Open of ${text.length} bytes: longest frame ${Math.round(await longestFrame(probe, since))} ms; wasm memory ${opened.toFixed(1)} → ${(await memory()).toFixed(1)} MiB`);
    },
  },
};

// Where the Project menu's button is on the canvas, at the gate's window size.
const PROJECT_MENU_AT = [225, 34];

async function clickTheProjectMenu(probe) {
  const canvas = await probe.page.locator("#midi-evil-canvas").boundingBox();
  await probe.page.mouse.click(canvas.x + PROJECT_MENU_AT[0], canvas.y + PROJECT_MENU_AT[1]);
}

// The pixels the Project menu is drawn over when it opens: a menu opened by a click says nothing,
// so it is seen.
async function underTheProjectMenu(probe) {
  const canvas = await probe.page.locator("#midi-evil-canvas").boundingBox();
  return probe.page.screenshot({ clip: { x: canvas.x + PROJECT_MENU_AT[0] - 30, y: canvas.y + PROJECT_MENU_AT[1] + 20, width: 200, height: 160 } });
}
// Where the Keyboard notes window's text is on the canvas, at the gate's window size.
const KEYBOARD_NOTES_TEXT_AT = [260, 230];

export const FILES_ROWS = ROWS;

// What the rows of files made in the worker share with these.
export {
  ANSWER_MILLISECONDS, answerNo, answerYes, closingAsks, edit, expectQuestion, fixturePath, gateWord, inTheEditor, made,
  MADE, nameTheNextPrivateFile, newProject, openFile, privateNames, privateText, projectMenu, published, reopenWith, save, saidBefore,
  saidIn, sentence, untilWritten, wait, writePrivate, writesFor, writesOf,
};
