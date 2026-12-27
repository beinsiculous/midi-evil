// The Pads view in the browser: its cursor, its letters, its rolls and its commands, played live
// through the page's audio worklet, crates/evil-web/live-worklet.js, and its files, which the page
// keeps. Each row is judged by what the audio tap hears, by what the page says, and by what the
// gate's bundle publishes of the pads' sound: its standing, the banks and samples it was sent and
// the repeats it was heard to make. The fixture `pads` has one track, a drum track on the Maxwell
// kit, at a hundred and twenty beats a minute; `pads-kits` has another two, both on a
// drums.evilkit that no visit has loaded. A file is given through Playwright's chooser and written
// to the origin's private file system, as in web-app-files-rows.mjs.

import { readFileSync, truncateSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { answerNo, answerYes, expectQuestion, gateWord, made, nameTheNextPrivateFile, privateText } from "./web-app-files-rows.mjs";
import { chooseTheTrack, endTheTake, expectSilent, letGo, strike, untilSaid } from "./web-app-keyboard-rows.mjs";
import { expectFixture, pressByTab, step } from "./web-app-matrix-rows.mjs";
import { record } from "./web-app-midi-rows.mjs";
import { longestFrame } from "./web-app-playing-rows.mjs";
import { fingersOf } from "./web-app-fingers.mjs";
import { plain, walkEveryStop } from "./web-app-rows.mjs";

const DRUMS = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "wasm-tests", "fixtures", "drums.evilkit");
// The limits crates/midi-evil/src/files_elsewhere.rs holds a bank to, and the longest it lets a
// frame be held while one is opened.
const BANK_LIMIT_BYTES = 48 * 1048576;
const BANK_SAMPLE_LIMIT = 2880000;
const OPENING_BOUND_MILLISECONDS = 500;
// A sixteenth at the fixtures' tempo, which is what a held pad repeats at.
const REPEAT_MILLISECONDS = 125;

const HEARD = 0.01;
const READY_MILLISECONDS = 8000;

const TAB = "Pads, toggle button";
const LETTERS = "Letter keys play pads";
const EDIT_PAGE = "Edit pad page, toggle button";
const OUTPUT_PAGE = "Output page, toggle button";
const PLAY_PAGE = "Play page, toggle button";
const SAVE_PROJECT = "Save project, button";
const REPLACE_UNSAVED = "Unsaved drum bank. Replace this bank and discard its unsaved changes?";
const NEW_BANK = "New bank, every pad empty.";
const CANVAS = "Pad 1, Z";

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const onThePage = (probe, steer, ...values) => probe.page.evaluate(steer, ...values);
const pageNow = (probe) => onThePage(probe, () => performance.now());

// What the gate's bundle publishes of the pads' sound.
function padsSound(probe) {
  return onThePage(probe, () => {
    const { livePads, livePadsKitsSent, livePadsSamplesSent, livePadsInputsSent, livePadsRepeatsHeard } = document.getElementById("midi-evil-canvas").dataset;
    return {
      standing: livePads,
      kitsSent: Number(livePadsKitsSent),
      samplesSent: Number(livePadsSamplesSent),
      inputsSent: Number(livePadsInputsSent),
      repeatsHeard: Number(livePadsRepeatsHeard),
    };
  });
}

async function untilStanding(probe, standing, milliseconds = READY_MILLISECONDS) {
  const until = Date.now() + milliseconds;
  let sound = await padsSound(probe);
  while (sound.standing !== standing && Date.now() < until) {
    await wait(50);
    sound = await padsSound(probe);
  }
  return probe.check(sound.standing === standing, `the pads' sound is ${sound.standing}, not ${standing}, within ${milliseconds / 1000} s`);
}

// The fixture, the view, and its sound up.
async function intoThePads(probe) {
  await expectFixture(probe, "pads", 1);
  await pressByTab(probe, TAB);
  await untilStanding(probe, "ready");
}

// The loudest heard in the half second after `strikeIt`, which strikes or presses.
async function loudestAfter(probe, strikeIt, milliseconds = 500) {
  const since = await pageNow(probe);
  await strikeIt();
  await wait(milliseconds);
  return onThePage(probe, (from) => window.midiEvilAudio.peakBetween(from), since);
}

async function expectKeyHeard(probe, key, label) {
  const peak = await loudestAfter(probe, async () => {
    await strike(probe, key);
    await letGo(probe, key);
  });
  probe.log(`    ${label}: loudest ${peak.toFixed(4)}`);
  return probe.check(peak > HEARD, `${label}: the tap heard nothing (loudest ${peak.toFixed(5)})`);
}

async function expectKeySilent(probe, key, label) {
  await expectSilent(probe, `before ${label}`);
  // From the strike on: a drum is over in the half second `expectSilent` waits first.
  const peak = await loudestAfter(probe, async () => {
    await strike(probe, key);
    await letGo(probe, key);
  });
  return probe.check(peak <= HEARD, `${label}: the tap heard ${peak.toFixed(5)}, not silence`);
}

// The fixture's project on the Pads view with the sound up, for a row with more than one track.
async function intoThePadsOf(probe, project, tracks) {
  await expectFixture(probe, project, tracks);
  await pressByTab(probe, TAB);
  await untilStanding(probe, "ready");
}

// A stop of the view reached by Tab and pressed: every write from the press on.
async function press(probe, name) {
  await probe.pressUntil("Tab", name, 150);
  const pressed = await probe.press("Enter", `Enter on ${name}`);
  return pressed.writes.map(plain);
}

// The same, whose answer is a sentence that holds `text`.
async function command(probe, name, text) {
  return untilSaid(probe, text, name, READY_MILLISECONDS, await press(probe, name));
}

// The same, whose answer is a chooser given `path`: every write until one holds `text`.
async function commandWithFile(probe, name, path, text, milliseconds = READY_MILLISECONDS) {
  await probe.pressUntil("Tab", name, 150);
  const chooser = probe.page.waitForEvent("filechooser", { timeout: 10000 });
  const pressed = await probe.press("Enter", `Enter on ${name}`);
  await (await chooser).setFiles(path);
  return untilSaid(probe, text, `${name}, given a file`, milliseconds, pressed.writes);
}

// Pad 1 of the bank in hand emptied: an edit that is heard.
async function clearPadOne(probe) {
  await press(probe, EDIT_PAGE);
  await command(probe, "Clear pad, button", "cleared.");
}

// Control+S in this view saves the bank.
async function saveTheBank(probe, as) {
  await nameTheNextPrivateFile(probe, as);
  return (await probe.press("Control+s", "Control+S on the Pads")).writes.map(plain);
}

// The toolbar's Save, which here asks for a place, since Control+S is the bank's: the project as the bank's save left it.
async function saveTheProject(probe, as, whileItIsWritten = async () => {}) {
  await nameTheNextPrivateFile(probe, as);
  await probe.pressUntil("Tab", SAVE_PROJECT, 150);
  const pressed = await probe.press("Enter", "Enter on Save project");
  const said = await untilSaid(probe, `Saving ${as}…`, "the project's save", READY_MILLISECONDS, pressed.writes);
  await whileItIsWritten();
  return untilSaid(probe, `Saved ${as}.`, "the project's save", READY_MILLISECONDS, said);
}

async function savedBank(probe, name) {
  const text = await privateText(probe, name);
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

// A tone of `seconds`, in 16 bits, as the file of `kind`: a WAV's little ends first, an AIFF's big
// ones. An AIFF is at 48,000.
// `unlike`: the right channel is half as loud, so that neither can be held for the other.
export function tone(kind, seconds, { channels = 1, hertz = 440, rate = 48000, unlike = false } = {}) {
  const frames = Math.round(seconds * rate);
  const samples = Buffer.alloc(frames * channels * 2);
  const wav = kind === "wav";
  for (let frame = 0; frame < frames; frame += 1) {
    const value = Math.round(16000 * Math.sin((2 * Math.PI * hertz * frame) / rate));
    for (let channel = 0; channel < channels; channel += 1) {
      const at = (frame * channels + channel) * 2;
      const level = unlike && channel === 1 ? Math.trunc(value / 2) : value;
      if (wav) samples.writeInt16LE(level, at);
      else samples.writeInt16BE(level, at);
    }
  }
  const words = (...parts) => Buffer.concat(parts.map((part) => (typeof part === "string" ? Buffer.from(part, "latin1") : part)));
  const number = (value, bytes) => {
    const room = Buffer.alloc(bytes);
    if (wav) room.writeUIntLE(value, 0, bytes);
    else room.writeUIntBE(value, 0, bytes);
    return room;
  };
  if (wav) {
    const form = words(number(1, 2), number(channels, 2), number(rate, 4), number(2 * rate * channels, 4), number(2 * channels, 2), number(16, 2));
    return words("RIFF", number(36 + samples.length, 4), "WAVEfmt ", number(16, 4), form, "data", number(samples.length, 4), samples);
  }
  // 48,000 as the 80-bit number an AIFF's rate is.
  const form = words(number(channels, 2), number(frames, 4), number(16, 2), Buffer.from([0x40, 0x0e, 0xbb, 0x80, 0, 0, 0, 0, 0, 0]));
  return words("FORM", number(46 + samples.length, 4), "AIFFCOMM", number(18, 4), form, "SSND", number(8 + samples.length, 4), Buffer.alloc(8), samples);
}

// A bank whose only pad has `count` samples, each written with `digits` digits.
function bankOf(count, digits) {
  const kit = JSON.parse(readFileSync(DRUMS, "utf8"));
  kit.pads = kit.pads.map((pad, slot) => (slot === 0 ? pad : null));
  kit.pads[0].voice.samples = [];
  const [before, after] = JSON.stringify(kit).split('"samples":[]');
  const written = Array.from({ length: 1000 }, (_, index) => (0.5 * Math.sin((2 * Math.PI * index) / 100)).toFixed(digits)).join(",");
  const thousands = Array.from({ length: Math.floor(count / 1000) }, () => written);
  const rest = Array.from({ length: count % 1000 }, () => "0");
  return `${before}"samples":[${[...thousands, ...rest].join(",")}]${after}`;
}

// From now, what the pads' worklet says of `kind` waits for `releaseWhatItSays`. The view must not
// have been shown yet, since the page listens to the one node it makes.
function letTheWorkletBeHeld(probe) {
  return onThePage(probe, () => {
    const Native = AudioWorkletNode;
    const held = [];
    let kind = null;
    let telling = false;
    window.AudioWorkletNode = class extends Native {
      constructor(...given) {
        super(...given);
        this.port.addEventListener("message", (event) => {
          if (telling || event.data?.kind !== kind) return;
          event.stopImmediatePropagation();
          held.push(() => this.port.dispatchEvent(new MessageEvent("message", { data: event.data })));
        });
      }
    };
    window.midiEvilHoldWhatItSays = (what) => {
      kind = what;
    };
    window.midiEvilReleaseWhatItSays = () => {
      kind = null;
      telling = true;
      const told = held.splice(0);
      for (const tell of told) tell();
      telling = false;
      return told.length;
    };
  });
}

const holdWhatItSays = (probe, kind) => onThePage(probe, (what) => window.midiEvilHoldWhatItSays(what), kind);
const releaseWhatItSays = (probe) => onThePage(probe, () => window.midiEvilReleaseWhatItSays());

// The longest silence since `since`, a hundredth of a second at a time, in milliseconds.
async function longestSilence(probe, since) {
  const recording = await onThePage(probe, (from) => window.midiEvilAudio.recording(from), since);
  const hop = Math.round(recording.sampleRate / 100);
  let [quiet, longest] = [0, 0];
  for (let at = 0; at + hop <= recording.samples.length; at += hop) {
    const peak = recording.samples.slice(at, at + hop).reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
    quiet = peak > HEARD ? 0 : quiet + 10;
    longest = Math.max(longest, quiet);
  }
  return { longest, seconds: recording.samples.length / recording.sampleRate };
}

const notesRecorded = (said) => Number(/Recorded (\d+) notes?/.exec(said.join(" "))?.[1] ?? 0);

export const PADS_ROWS = {
  "pads-cursor": {
    title: "the pads are one stop: an arrow moves the cursor and says the pad, strikes nothing, stops at an edge and says so, and Enter plays the pad the cursor is on",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await probe.pressUntil("Tab", CANVAS, 90);
      const since = await pageNow(probe);
      await step(probe, "ArrowRight", "Pad 2, X, Lab Snare", ["Pad 2, X, Lab Snare"]);
      await step(probe, "ArrowUp", "Pad 6, S, Mid Tom", ["Pad 6, S, Mid Tom"]);
      await step(probe, "Home", "Pad 5, A, Low Tom", ["Pad 5, A, Low Tom"]);
      await step(probe, "ArrowLeft", "Pad 5, A", ["First pad of the row."]);
      await step(probe, "End", "Pad 8, F, Clap Trap", ["Pad 8, F, Clap Trap"]);
      await wait(400);
      const moved = await onThePage(probe, (from) => window.midiEvilAudio.peakBetween(from), since);
      probe.check(moved <= HEARD, `moving the cursor sounded, loudest ${moved.toFixed(4)}`);
      const played = await loudestAfter(probe, () => probe.press("Enter", "Enter on pad 8"));
      probe.log(`    Enter on pad 8: loudest ${played.toFixed(4)}`);
      probe.check(played > HEARD, `Enter on a pad: the tap heard nothing (loudest ${played.toFixed(5)})`);
      probe.expectWrites(await probe.read(), [], "a pad played by Enter");
    },
  },

  "pads-letters": {
    title: "the bank crosses to the worklet once; a letter plays its pad from any stop of the view, says nothing, and in the bank's name is typed and silent",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await expectKeyHeard(probe, "z", "Z on the tab");
      const sent = await padsSound(probe);
      probe.log(`    ${JSON.stringify(sent)}`);
      probe.check(sent.kitsSent === 1 && sent.samplesSent > 0, `${sent.kitsSent} banks and ${sent.samplesSent} sounds crossed, not one bank with its sounds`);
      await pressByTab(probe, "Edit pad page, toggle button");
      await probe.pressUntil("Tab", "Save WAV, button", 90);
      await expectKeyHeard(probe, "x", "X on a button");
      probe.expectWrites(await probe.read(), [], "letters that play");
      await probe.pressUntil("Shift+Tab", "Bank name", 90);
      await expectKeySilent(probe, "z", "Z in the bank's name");
      const typed = plain((await probe.read()).current);
      probe.check(typed.includes("z"), `Z in the bank's name was not typed: ${typed}`);
    },
  },

  "pads-switch-off": {
    title: "Letter keys play pads switched off: a letter is silent; on again, it is heard",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      const letters = await probe.pressUntil("Tab", LETTERS, 90);
      const off = await probe.press("Space", "Space on the switch");
      probe.check(plain(off.current) !== plain(letters.current), `the switch still says ${off.current}`);
      await expectKeySilent(probe, "z", "a letter with the switch off");
      await probe.press("Space", "Space on the switch again");
      await expectKeyHeard(probe, "z", "a letter with the switch on");
    },
  },

  "pads-roll-in-a-take": {
    title: "a pad held with Repeat rolls in the song's time through a take, and every strike heard is in the take",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await probe.pressUntil("Tab", "Repeat held pads", 90);
      await probe.press("Space", "Space on Repeat held pads");
      await record(probe);
      await strike(probe, "z");
      await wait(1000);
      await letGo(probe, "z");
      await wait(300);
      const heard = (await padsSound(probe)).repeatsHeard;
      const said = await endTheTake(probe);
      probe.log(`    ${heard} repeats heard; Stop take said ${JSON.stringify(said)}`);
      const recorded = notesRecorded(said);
      probe.check(recorded >= 7, `a second of sixteenths at 120 left ${recorded} notes in the take`);
      probe.check(recorded === heard + 1, `the take holds ${recorded} notes for one strike and ${heard} repeats heard`);
    },
  },

  "pads-edit-is-heard": {
    title: "a pad muted, let sound again and turned down to nothing is heard so at its next strike, and no sample crosses again for it",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await expectKeyHeard(probe, "z", "Z before any edit");
      const before = await padsSound(probe);
      await press(probe, OUTPUT_PAGE);
      await probe.pressUntil("Tab", "Pad 1, mute", 90);
      const muted = await probe.press("Space", "Space on pad 1's mute");
      probe.check(muted.writes.some((write) => /^Pad 1, .+, muted\./.test(plain(write))), `the mute said ${JSON.stringify(muted.writes)}`);
      await expectKeySilent(probe, "z", "Z on a muted pad");
      await probe.press("Space", "Space on pad 1's mute again");
      await expectKeyHeard(probe, "z", "Z let sound again");
      await probe.pressUntil("Shift+Tab", "Pad 1, gain, slider", 90);
      await probe.press("Home", "Home on pad 1's gain");
      await expectKeySilent(probe, "z", "Z at no gain");
      const after = await padsSound(probe);
      probe.log(`    ${JSON.stringify(before)}\n    ${JSON.stringify(after)}`);
      probe.check(after.kitsSent > before.kitsSent && after.samplesSent === before.samplesSent, `the edits sent ${after.kitsSent - before.kitsSent} kits and ${after.samplesSent - before.samplesSent} samples`);
    },
  },

  "pads-commands": {
    title: "each command by keyboard says what it did, with the pad's number and name, or why it could not, and keeps the focus; Save WAV writes the pad's sound",
    fixture: "pads",
    query: "save-to=private",
    async run(probe) {
      await intoThePads(probe);
      await press(probe, EDIT_PAGE);
      await command(probe, "Crop to trim, button", "is not trimmed, so there is nothing to crop.");
      await probe.pressUntil("Shift+Tab", "Pad 1, trim end, slider", 90);
      await probe.press("PageDown", "Page Down on the trim's end");
      for (const [name, text] of [
        ["Crop to trim, button", " cropped to "],
        ["Normalize, button", "normalized."],
        ["Apply effect to sample, button", " applied to pad 1, "],
        ["Clear pad, button", " cleared."],
      ]) {
        const said = await command(probe, name, text);
        probe.check(said.filter((write) => write.includes("ad 1")).length === 1, `${name} said ${JSON.stringify(said)}`);
        probe.check(plain((await probe.read()).current).startsWith(name), `after ${name} the focus is on ${probe.last.current}`);
      }
      await expectKeySilent(probe, "z", "Z on the cleared pad");
      await command(probe, "Normalize, button", "Pad 1 is empty. Load a WAV or AIFF first.");
      await command(probe, "Save WAV, button", "Pad 1 is empty. Load a WAV or AIFF first.");
      await probe.pressUntil("Tab", CANVAS, 150);
      await probe.press("ArrowRight", "Right, to pad 2");
      await nameTheNextPrivateFile(probe, "strike.wav");
      await command(probe, "Save WAV, button", "Pad 2, Lab Snare, saved as strike.wav.");
      const text = await privateText(probe, "strike.wav");
      probe.check(text?.startsWith("RIFF") && text.length > 1000, `strike.wav holds ${text?.length} characters beginning ${JSON.stringify(text?.slice(0, 4))}`);
      await press(probe, PLAY_PAGE);
      const asked = await command(probe, "Lab kit, button", REPLACE_UNSAVED);
      await expectQuestion(probe, asked, REPLACE_UNSAVED, "Lab kit over the edits");
      const yes = await answerYes(probe, "Lab kit's question");
      await untilSaid(probe, "Lab kit, 16 pads with a sound. Save bank links it to track 1.", "Lab kit", READY_MILLISECONDS, yes.writes);
      await expectKeyHeard(probe, "z", "Z on the lab kit");
    },
  },

  "pads-undo": {
    title: "Undo sample edit gives a cleared pad back whole, heard again, and says so; pressed again it says there is nothing to undo",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await clearPadOne(probe);
      await expectKeySilent(probe, "z", "Z on the cleared pad");
      await command(probe, "Undo sample edit, button", "Undid the clearing of pad 1, ");
      await expectKeyHeard(probe, "z", "Z after the undo");
      const again = await probe.press("Enter", "Enter on Undo sample edit again");
      probe.expectWrites(again, ["No sample edit to undo."], "Undo with nothing to undo");
      probe.check(plain(again.current).startsWith("Undo sample edit, button"), `after it the focus is on ${again.current}`);
    },
  },

  "pads-load-audio": {
    title: "a WAV and an AIFF loaded into two pads are heard, with no frame over half a second; one longer than the bank has room for is refused with the figures, and the pad stays",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await press(probe, EDIT_PAGE);
      const load = "Load WAV/AIFF, button";
      const since = await pageNow(probe);
      await commandWithFile(probe, load, made("tone.wav", tone("wav", 5, { channels: 2 })), "Pad 1, tone, loaded, stereo, 5 seconds.");
      await expectKeyHeard(probe, "z", "Z on the loaded WAV");
      await probe.press("Escape", "Escape, to silence it");
      await probe.pressUntil("Tab", CANVAS, 150);
      await probe.press("ArrowRight", "Right, to pad 2");
      await commandWithFile(probe, load, made("bell.aiff", tone("aiff", 0.5)), "Pad 2, bell, loaded, mono, 0.5 seconds.");
      await expectKeyHeard(probe, "x", "X on the loaded AIFF");
      const longest = await longestFrame(probe, since);
      probe.log(`    the longest frame was ${Math.round(longest)} ms`);
      probe.check(longest <= OPENING_BOUND_MILLISECONDS, `a frame took ${Math.round(longest)} ms while the files were loaded`);
      const said = await commandWithFile(probe, load, made("long.wav", tone("wav", 30, { channels: 2 })), "long.wav: this bank has room for ");
      probe.check(said.some((write) => /^Could not load long\.wav: this bank has room for [\d,]+ samples of the 2,880,000 it may hold here, and the file has more\.$/.test(write)), `the sound with no room said ${JSON.stringify(said)}`);
      await probe.pressUntil("Tab", "Pad 2, name", 150);
      probe.check(plain(probe.last.current).includes("bell"), `after the refusal pad 2 is ${probe.last.current}`);
    },
  },

  "pads-save-and-link": {
    title: "Control+S on the view saves the bank as it is now, and says to load it again next time; the project then names it",
    fixture: "pads",
    query: "save-to=private",
    async run(probe) {
      await intoThePads(probe);
      await clearPadOne(probe);
      const saved = await saveTheBank(probe, "mine.evilkit");
      await untilSaid(probe, "Saved mine.evilkit. Load it again with this project next time.", "the save", READY_MILLISECONDS, saved);
      const bank = await savedBank(probe, "mine.evilkit");
      probe.check(bank?.format === "midi-evil-drumkit" && bank.pads[0] === null && bank.pads[1] !== null, "mine.evilkit does not hold the bank with its first pad empty");
      await expectKeySilent(probe, "z", "Z after the save");
      await expectKeyHeard(probe, "x", "X after the save");
      await saveTheProject(probe, "song.evil");
      const project = JSON.parse(await privateText(probe, "song.evil"));
      probe.check(project.instruments[0].source.kit === "mine.evilkit", `the project's kit is ${project.instruments[0].source.kit}`);
    },
  },

  "pads-bank-too-large": {
    title: "a bank is refused unread for its bytes, and read no further than the most samples it may hold, each with the figure, and the bank in hand plays on; one inside both is opened and heard with no frame over half a second",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      const sparse = made("sparse.evilkit", "");
      truncateSync(sparse, BANK_LIMIT_BYTES + 1);
      const refused = await commandWithFile(probe, "Open bank, button", sparse, "Could not open sparse.evilkit: it is larger than the browser opens as a bank (48 MiB).");
      probe.check(!refused.some((write) => write.includes("Opening")), `the bank over the bytes was read: ${JSON.stringify(refused)}`);
      await commandWithFile(probe, "Open bank, button", made("many.evilkit", bankOf(BANK_SAMPLE_LIMIT + 1, 0)), "Could not open many.evilkit: it holds more than 2,880,000 samples, the most a bank may hold here.");
      await expectKeyHeard(probe, "x", "X after both refusals");
      const within = bankOf(1000000, 8);
      const since = await pageNow(probe);
      await commandWithFile(probe, "Open bank, button", made("within.evilkit", within), "Opened within.evilkit, 1 pad with a sound. Save bank links it to track 1.");
      await untilStanding(probe, "ready");
      const longest = await longestFrame(probe, since);
      probe.log(`    a bank of 1,000,000 samples in ${(within.length / 1048576).toFixed(1)} MiB: the longest frame was ${Math.round(longest)} ms`);
      probe.check(longest <= OPENING_BOUND_MILLISECONDS, `a frame took ${Math.round(longest)} ms while the bank was opened`);
      await expectKeyHeard(probe, "z", "Z on the opened bank");
    },
  },

  "pads-late-answer": {
    title: "a bank whose file is read only after another was begun changes nothing, and says so",
    fixture: "pads",
    query: "read=slow",
    async run(probe) {
      await intoThePads(probe);
      await commandWithFile(probe, "Open bank, button", made("mine.evilkit", readFileSync(DRUMS)), "Opening mine.evilkit…");
      await command(probe, "New bank, button", NEW_BANK);
      await gateWord(probe, "read");
      await untilSaid(probe, "mine.evilkit was not opened: another bank is shown now.", "the read released after New bank");
      const pads = await probe.pressUntil("Tab", CANVAS, 150);
      probe.check(plain(pads.current).startsWith(`${CANVAS}, empty`), `after the late answer pad 1 is ${pads.current}`);
      await expectKeySilent(probe, "z", "Z on the new bank");
    },
  },

  "pads-edited-while-loading": {
    title: "a pad edited while its file is read: the question, focus on No; No keeps the pad, Yes loads the file",
    fixture: "pads",
    query: "read=slow",
    async run(probe) {
      await intoThePads(probe);
      await press(probe, EDIT_PAGE);
      const question = "Changed meanwhile. Pad 1 changed while the file was read. Replace it?";
      const path = made("tone.wav", tone("wav", 0.5));
      await commandWithFile(probe, "Load WAV/AIFF, button", path, "Loading tone.wav…");
      await command(probe, "Clear pad, button", "cleared.");
      await gateWord(probe, "read");
      let asked = await untilSaid(probe, question, "the read released after an edit");
      await expectQuestion(probe, asked, question, "the read released after an edit");
      const no = await answerNo(probe, "the question");
      await untilSaid(probe, "Kept pad 1. Nothing loaded.", "No", READY_MILLISECONDS, no.writes);
      await expectKeySilent(probe, "z", "Z after No");
      await commandWithFile(probe, "Load WAV/AIFF, button", path, "Loading tone.wav…");
      await command(probe, "Undo sample edit, button", "Undid the clearing of pad 1, ");
      await gateWord(probe, "read");
      asked = await untilSaid(probe, question, "the second read released after an edit");
      const yes = await answerYes(probe, "the question again");
      await untilSaid(probe, "Pad 1, tone, loaded, mono, 0.5 seconds.", "Yes", READY_MILLISECONDS, yes.writes);
      await expectKeyHeard(probe, "z", "Z after Yes");
    },
  },

  "pads-save-then-another-track": {
    title: "another track chosen while a bank is written: the bank is linked to the track it was begun for, and is saved there",
    fixture: "pads-kits",
    query: "save-to=private&write=slow",
    deadlineSeconds: 180,
    async run(probe) {
      await intoThePadsOf(probe, "pads-kits", 3);
      await clearPadOne(probe);
      const saving = await saveTheBank(probe, "mine.evilkit");
      await untilSaid(probe, "Saving mine.evilkit…", "the save", READY_MILLISECONDS, saving);
      await chooseTheTrack(probe, "02  Perc");
      await gateWord(probe, "write");
      await untilSaid(probe, "Saved mine.evilkit. Load it again with this project next time.", "the write ended");
      await chooseTheTrack(probe, "01  Drums");
      await untilStanding(probe, "ready");
      await expectKeySilent(probe, "z", "Z on the saved bank");
      await expectKeyHeard(probe, "x", "X on the saved bank");
      await saveTheProject(probe, "song.evil", () => gateWord(probe, "write"));
      const kits = JSON.parse(await privateText(probe, "song.evil")).instruments.map((instrument) => instrument.source.kit);
      probe.check(JSON.stringify(kits) === JSON.stringify(["mine.evilkit", "drums.evilkit", "drums.evilkit"]), `the project's kits are ${JSON.stringify(kits)}`);
    },
  },

  "pads-two-takes": {
    title: "a pad held over the end of a take: every strike until then is in it, and those the worklet tells of only during the next take are not in that one",
    fixture: "pads",
    async run(probe) {
      await letTheWorkletBeHeld(probe);
      await intoThePads(probe);
      await probe.pressUntil("Tab", "Repeat held pads", 90);
      await probe.press("Space", "Space on Repeat held pads");
      await record(probe);
      const struckAt = await pageNow(probe);
      await strike(probe, "z");
      await wait(900);
      await holdWhatItSays(probe, "repeats");
      await wait(600);
      const endedAt = await pageNow(probe);
      const first = notesRecorded(await endTheTake(probe));
      await letGo(probe, "z");
      const due = 1 + Math.floor((endedAt - struckAt) / REPEAT_MILLISECONDS);
      probe.check(first >= due - 1 && first <= due + 2, `the first take holds ${first} notes, and ${due} were due`);
      await record(probe);
      const late = await releaseWhatItSays(probe);
      await wait(300);
      // On a busy machine a letter may be held into its first repeats, which are the take's too.
      const secondAt = await pageNow(probe);
      await strike(probe, "x");
      await letGo(probe, "x");
      const heldFor = (await pageNow(probe)) - secondAt;
      const most = 1 + Math.floor(heldFor / REPEAT_MILLISECONDS);
      await wait(300);
      const second = notesRecorded(await endTheTake(probe));
      probe.log(`    the second take's letter was held for at most ${heldFor.toFixed(0)} ms`);
      probe.log(`    the first take has ${first} notes for ${due} due; ${late} notices came in the second, which has ${second}`);
      probe.check(late >= 3, `only ${late} notices were late`);
      probe.check(second >= 1 && second <= most, `the second take holds ${second} notes for its one strike, and ${most} at most were due`);
    },
  },

  "pads-save-during-a-roll": {
    title: "the project saved during a roll in a take: every strike until then is in the file, the last of them too, though the worklet has not told of them",
    fixture: "pads",
    query: "save-to=private",
    async run(probe) {
      await letTheWorkletBeHeld(probe);
      await intoThePads(probe);
      await probe.pressUntil("Tab", "Repeat held pads", 90);
      await probe.press("Space", "Space on Repeat held pads");
      await record(probe);
      await nameTheNextPrivateFile(probe, "song.evil");
      await probe.pressUntil("Tab", SAVE_PROJECT, 150);
      const struckAt = await pageNow(probe);
      await strike(probe, "z");
      await wait(800);
      await holdWhatItSays(probe, "repeats");
      await wait(700);
      const savedAt = await pageNow(probe);
      const pressed = await probe.press("Enter", "Enter on Save project");
      await letGo(probe, "z");
      await untilSaid(probe, "Saved song.evil.", "the save", READY_MILLISECONDS, pressed.writes);
      const project = JSON.parse(await privateText(probe, "song.evil"));
      const count = project.tracks[0].notes.length;
      const due = 1 + Math.floor((savedAt - struckAt) / REPEAT_MILLISECONDS);
      probe.log(`    ${count} notes in the file; ${due} were due by the save`);
      probe.check(count >= due - 1 && count <= due + 2, `the file holds ${count} notes, and ${due} were due when it was saved`);
    },
  },

  "pads-tap-while-loading": {
    title: "a pad tapped while another's file is read, and tapped again while the bank it changed is on its way to the worklet, is heard at once",
    fixture: "pads",
    query: "read=slow",
    async run(probe) {
      await letTheWorkletBeHeld(probe);
      await intoThePads(probe);
      await press(probe, EDIT_PAGE);
      await probe.pressUntil("Tab", CANVAS, 150);
      await probe.press("ArrowRight", "Right, to pad 2");
      await commandWithFile(probe, "Load WAV/AIFF, button", made("tone.wav", tone("wav", 0.5)), "Loading tone.wav…");
      await expectKeyHeard(probe, "z", "Z while a file is read");
      await gateWord(probe, "read");
      await untilSaid(probe, "Pad 2, tone, loaded, mono, 0.5 seconds.", "the read released");
      await untilStanding(probe, "ready");
      await holdWhatItSays(probe, "answer");
      const before = await padsSound(probe);
      await probe.pressUntil("Shift+Tab", "Pad 1, gain, slider", 90);
      await probe.press("ArrowDown", "Down on pad 1's gain");
      await expectKeyHeard(probe, "z", "Z while a bank is on its way");
      const between = await padsSound(probe);
      probe.check(between.kitsSent === before.kitsSent + 1, `${between.kitsSent - before.kitsSent} banks were on their way, not one`);
      probe.check((await releaseWhatItSays(probe)) === 1, "the bank on its way was not the one held");
    },
  },

  "pads-crop-during-a-roll": {
    title: "a pad cropped while it rolls falls silent and stays so, its key still down; struck again it is heard",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await probe.pressUntil("Tab", "Repeat held pads", 90);
      await probe.press("Space", "Space on Repeat held pads");
      await press(probe, EDIT_PAGE);
      await probe.pressUntil("Tab", "Pad 1, trim end, slider", 90);
      await probe.press("PageDown", "Page Down on the trim's end");
      await probe.pressUntil("Tab", "Crop to trim, button", 90);
      await strike(probe, "z");
      await wait(600);
      const rolled = (await padsSound(probe)).repeatsHeard;
      probe.check(rolled >= 3, `the pad repeated ${rolled} times before the crop`);
      const cropped = await probe.press("Enter", "Enter on Crop to trim");
      probe.check(cropped.writes.some((write) => plain(write).includes(" cropped to ")), `the crop said ${JSON.stringify(cropped.writes)}`);
      await expectSilent(probe, "after the crop, Z still down");
      await letGo(probe, "z");
      await expectKeyHeard(probe, "z", "Z struck again");
    },
  },

  "pads-new-bank-unsaved": {
    title: "New bank over unsaved changes: the question, focus on No; No keeps the bank, Yes empties every pad",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await clearPadOne(probe);
      await press(probe, PLAY_PAGE);
      const asked = await command(probe, "New bank, button", REPLACE_UNSAVED);
      await expectQuestion(probe, asked, REPLACE_UNSAVED, "New bank over an edit");
      const no = await answerNo(probe, "New bank's question");
      await untilSaid(probe, "Kept the unsaved bank.", "No", READY_MILLISECONDS, no.writes);
      await expectKeyHeard(probe, "x", "X after No");
      await command(probe, "New bank, button", REPLACE_UNSAVED);
      const yes = await answerYes(probe, "New bank's question");
      await untilSaid(probe, NEW_BANK, "Yes", READY_MILLISECONDS, yes.writes);
      await expectKeySilent(probe, "x", "X after Yes");
    },
  },

  "pads-kit-not-loaded": {
    title: "a track whose kit the visit has not loaded shows no bank, says so and plays nothing; Load files gives it, and it is shown and heard",
    fixture: "pads-kits",
    async run(probe) {
      await intoThePadsOf(probe, "pads-kits", 3);
      const chosen = await chooseTheTrack(probe, "02  Perc");
      await untilSaid(probe, "drums.evilkit is not loaded. Load it to play and edit this track's pads.", "the track chosen", READY_MILLISECONDS, chosen.writes);
      await expectKeySilent(probe, "z", "Z with no bank");
      await commandWithFile(probe, "Load files for this track, button", DRUMS, "Loaded 1 user instrument(s)", 60000);
      await untilStanding(probe, "ready");
      const pads = plain((await probe.read()).current);
      probe.check(pads.startsWith(`${CANVAS}, Kick`), `the bank shown, the focus is on ${pads}`);
      await expectKeyHeard(probe, "z", "Z on the loaded kit");
    },
  },

  "pads-name-already-used": {
    title: "a bank saved under a name other tracks use: the question, naming them; No goes back to the bank's name and writes nothing, Yes writes it",
    fixture: "pads-kits",
    query: "save-to=private",
    async run(probe) {
      await intoThePadsOf(probe, "pads-kits", 3);
      await clearPadOne(probe);
      const question = "Kit of other tracks. drums.evilkit is also the kit of Perc and Fills. Replace it for them too?";
      const asked = await untilSaid(probe, question, "the save", READY_MILLISECONDS, await saveTheBank(probe, "drums.evilkit"));
      await expectQuestion(probe, asked, question, "the save under a name in use");
      const no = await answerNo(probe, "the question");
      await untilSaid(probe, "Not saved. Change the bank's name to save it under another.", "No", READY_MILLISECONDS, no.writes);
      probe.check(plain((await probe.read()).current).startsWith("Bank name, text field"), `after No the focus is on ${probe.last.current}`);
      probe.check((await savedBank(probe, "drums.evilkit")) === null, "No wrote the bank");
      await untilSaid(probe, question, "the save again", READY_MILLISECONDS, await saveTheBank(probe, "drums.evilkit"));
      const yes = await answerYes(probe, "the question again");
      await untilSaid(probe, "Saved drums.evilkit. Load it again with this project next time.", "Yes", READY_MILLISECONDS, yes.writes);
      probe.check((await savedBank(probe, "drums.evilkit"))?.pads[0] === null, "Yes did not write the bank");
    },
  },

  "pads-drag-a-large-pad": {
    title: "the tuning of a pad of twenty seconds changed forty times while it sounds: no gap in the sound, and none of its samples crosses again",
    fixture: "pads",
    async run(probe) {
      await intoThePads(probe);
      await press(probe, EDIT_PAGE);
      await commandWithFile(probe, "Load WAV/AIFF, button", made("drone.wav", tone("wav", 20)), "Pad 1, drone, loaded, mono, 20 seconds.");
      await untilStanding(probe, "ready");
      await probe.pressUntil("Tab", "Pad 1, tuning, slider", 150);
      await strike(probe, "z");
      await letGo(probe, "z");
      await wait(300);
      const before = await padsSound(probe);
      const since = await pageNow(probe);
      // A key held repeats as a drag moves: a change at every frame.
      for (let change = 0; change < 40; change += 1) {
        await probe.page.keyboard.down("ArrowRight");
        await wait(30);
      }
      await probe.page.keyboard.up("ArrowRight");
      await wait(300);
      const [silence, longest, after] = [await longestSilence(probe, since), await longestFrame(probe, since), await padsSound(probe)];
      probe.log(`    ${after.kitsSent - before.kitsSent} changes sent; the longest silence in ${silence.seconds.toFixed(2)} s was ${silence.longest} ms, the longest frame ${Math.round(longest)} ms`);
      probe.check(after.kitsSent - before.kitsSent >= 10, `only ${after.kitsSent - before.kitsSent} changes were sent`);
      probe.check(after.samplesSent === before.samplesSent, `${after.samplesSent - before.samplesSent} arrays of samples crossed again`);
      probe.check(silence.seconds > 1 && silence.longest === 0, `the pad had a gap of ${silence.longest} ms in ${silence.seconds.toFixed(2)} s`);
    },
  },

  "pads-by-touch": {
    title: "with a browser that lets a page sound only as a finger lifts, as Safari does, the first tap wakes the sound and the next plays its pad",
    fixture: "pads",
    async run(probe) {
      await probe.open(probe.url, { touch: true });
      await intoThePads(probe);
      await onThePage(probe, () => window.midiEvilAudio.resumesOnlyAsAFingerLifts());
      await wait(500);
      const state = () => onThePage(probe, () => window.midiEvilAudio.state());
      const before = await state();
      probe.check(before === "suspended", `before the tap the sound is ${before}, not suspended`);
      const { x, y } = await onThePage(probe, () => {
        const canvas = document.getElementById("midi-evil-canvas").getBoundingClientRect();
        return { x: canvas.left + canvas.width * 0.62, y: canvas.top + canvas.height * 0.66 };
      });
      await probe.page.touchscreen.tap(x, y);
      await wait(1000);
      const after = await state();
      probe.check(after === "running", `after a tap the sound is ${after}, not running`);
      const peak = await loudestAfter(probe, () => probe.page.touchscreen.tap(x, y));
      const { current } = await probe.read();
      probe.log(`    ${plain(current).slice(0, 40)}: loudest ${peak.toFixed(4)}`);
      probe.check(/^Pad \d+, /.test(plain(current)), `the tap was not on a pad: ${JSON.stringify(plain(current).slice(0, 80))}`);
      probe.check(peak > HEARD, `the second tap: the tap heard nothing (loudest ${peak.toFixed(5)})`);
    },
  },

  "pads-by-two-fingers": {
    title: "two fingers on two pads are two strikes, and so are two on one pad, the first held all the while; the first plays as it comes down though the focus was outside the editor; two quick taps leave the Play page shown",
    fixture: "pads",
    async run(probe) {
      await probe.open(probe.url, { touch: true });
      await intoThePads(probe);
      await expectKeyHeard(probe, "z", "a letter, which wakes the sound");
      const fingers = await fingersOf(probe);
      const pad = (across, up) =>
        onThePage(probe, ([across, up]) => {
          const canvas = document.getElementById("midi-evil-canvas").getBoundingClientRect();
          return { x: canvas.left + canvas.width * across, y: canvas.top + canvas.height * up };
        }, [across, up]);
      // On a pad both before the first finger lifts and after, when what is pressed grows for one.
      const [first, second] = [await pad(0.5, 0.66), await pad(0.64, 0.66)];
      const now = async () => plain((await probe.read()).current).slice(0, 12);
      await onThePage(probe, () => document.getElementById("midi-evil-heading").focus());
      await wait(700);
      const arriving = await loudestAfter(probe, () => fingers.press(1, first));
      probe.log(`    the first finger, the focus elsewhere until then: loudest ${arriving.toFixed(4)}`);
      probe.check(arriving > HEARD, `the first finger, still down: the tap heard nothing (loudest ${arriving.toFixed(5)})`);
      const under = await now();
      const heldThrough = async (label, at) => {
        await wait(700);
        const peak = await loudestAfter(probe, async () => {
          await fingers.press(2, at);
          await wait(30);
          await fingers.lift(2);
        });
        probe.log(`    ${label}: loudest ${peak.toFixed(4)}`);
        probe.check(peak > HEARD, `${label}: the tap heard nothing (loudest ${peak.toFixed(5)})`);
      };
      await heldThrough("a second finger on another pad", second);
      const other = await now();
      probe.check(/^Pad \d+, /.test(under) && /^Pad \d+, /.test(other) && under !== other, `the fingers were not on two pads: ${JSON.stringify([under, other])}`);
      await heldThrough("a second finger on the first one's pad", first);
      await heldThrough("and again", first);
      await fingers.lift(1);
      for (let tap = 0; tap < 2; tap += 1) {
        await fingers.press(1, first);
        await wait(40);
        await fingers.lift(1);
        await wait(60);
      }
      await probe.settle(100);
      const page = await probe.pressUntil("Shift+Tab", EDIT_PAGE, 150);
      probe.log(`    after two quick taps: ${plain(page.current).slice(0, 90)}`);
      probe.check(plain(page.current).startsWith(`${EDIT_PAGE}, not pressed`), `two quick taps opened the pad's page: ${plain(page.current).slice(0, 60)}`);
    },
  },

  "pads-on-a-phone": {
    title: "a phone upright and on its side: two fingers on two pads are two strikes; the bank and its controls come in the pads' place under a held pad, where a letter still plays, and go again",
    fixture: "pads",
    deadlineSeconds: 120,
    async run(probe) {
      await probe.open(probe.url, { touch: true });
      await intoThePads(probe);
      await expectKeyHeard(probe, "z", "a letter, which wakes the sound");
      const fingers = await fingersOf(probe);
      // Two pads and the button of the bank, in pixels of the page.
      const forms = [
        [{ width: 390, height: 664 }, { first: [50, 540], second: [240, 540], bank: [66, 216] }],
        [{ width: 568, height: 320 }, { first: [170, 270], second: [395, 270], bank: [58, 112] }],
      ];
      const place = ([x, y]) => ({ x, y });
      const now = async () => plain((await probe.read()).current);
      const strikeWith = async (finger, at, label) => {
        await wait(900);
        const peak = await loudestAfter(probe, () => fingers.press(finger, place(at)));
        probe.log(`    ${label}: loudest ${peak.toFixed(4)}`);
        probe.check(peak > HEARD, `${label}: the tap heard nothing (loudest ${peak.toFixed(5)})`);
        return (await now()).slice(0, 12);
      };
      await probe.page.setViewportSize(forms[0][0]);
      await fingers.press(1, { x: 330, y: 604 });
      await fingers.lift(1);
      await probe.settle(300);
      for (const [size, at] of forms) {
        const where = `${size.width} by ${size.height}`;
        await probe.page.setViewportSize(size);
        await probe.settle(300);
        const under = await strikeWith(1, at.first, `${where}, the first finger`);
        const other = await strikeWith(2, at.second, `${where}, a second finger, the first held`);
        probe.check(/^Pad \d+, /.test(under) && /^Pad \d+, /.test(other) && under !== other, `${where}: the fingers were not on two pads: ${JSON.stringify([under, other])}`);
        await fingers.lift(2);
        await fingers.press(2, place(at.bank));
        await fingers.lift(2);
        await probe.settle(300);
        const opened = await now();
        probe.check(/^Bank.*toggle button, pressed/.test(opened), `${where}: after a finger on the bank's button the current element says ${opened.slice(0, 80)}`);
        await fingers.lift(1);
        await expectKeySilent(probe, "p", `${where}, a key that is no pad's`);
        await expectKeyHeard(probe, "z", `${where}, a letter with the pads away`);
        await fingers.press(2, place(at.bank));
        await fingers.lift(2);
        await probe.settle(300);
        const back = await strikeWith(1, at.first, `${where}, the pads back`);
        probe.check(back === under, `${where}: the pads back, the finger is on ${back} and was on ${under}`);
        await fingers.lift(1);
      }
    },
  },

  "pads-walk": {
    title: "every stop of the view's three pages walked both ways: each named, no two of a page alike, each reached again on the way back",
    fixture: "pads",
    deadlineSeconds: 600,
    async run(probe) {
      await intoThePads(probe);
      for (const [page, expected] of [
        [PLAY_PAGE, ["Open bank", "Save bank", "New bank", "Lab kit", "Repeat held pads", "Auto beat rate", "Velocity", "Bank gain", "Silence all"]],
        [EDIT_PAGE, ["Pad 1, name", "Pad 1, trim start", "Pad 1, tuning", "Load WAV/AIFF", "Save WAV", "Crop to trim", "Normalize", "Undo sample edit", "Sample effect", "Clear pad"]],
        [OUTPUT_PAGE, ["Pad 1, pan", "Pad 1, mute", "Pad 1, send to bus 3", "Bus 1, gain", "Bus 3, mute"]],
      ]) {
        await press(probe, page);
        const stops = [new Map(), new Map()];
        let way = 0;
        let inTheView = false;
        await probe.page.evaluate(() => document.getElementById("midi-evil-enter-first").focus());
        await probe.settle();
        await probe.read();
        await walkEveryStop(probe, page, (state) => {
          const text = plain(state.current);
          const name = text.split(/, (?:button|slider|spin button|toggle button|combo box|check box|text field|switch)\b/)[0];
          probe.check(name !== "" && !/^(button|slider|spin button|combo box|check box|text field|switch)\b/.test(name), `a stop has no name: ${JSON.stringify(text)}`);
          if (way === 0 && name === LETTERS) inTheView = true;
          if (inTheView) {
            probe.check(!stops[way].has(name) || way === 1, `two stops of the Pads are named ${JSON.stringify(name)}`);
            stops[way].set(name, text);
          }
          if (way === 1 && name === LETTERS) inTheView = false;
          if (state.edge === "last") way = 1;
        });
        const [there, back] = stops.map((walked) => [...walked.keys()]);
        probe.log(`    ${there.length} stops:\n      ${[...stops[0].values()].map((text) => text.slice(0, 140)).join("\n      ")}`);
        for (const name of ["Bank name", ...expected]) probe.check(there.includes(name), `${page}: the walk never reached ${name}`);
        const missed = there.filter((name) => !back.includes(name));
        probe.check(missed.length === 0, `${page}: the walk back missed ${JSON.stringify(missed)}`);
      }
    },
  },
};
