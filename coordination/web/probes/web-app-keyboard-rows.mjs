// The Keyboard view in the browser: letters, the pointer's controls and a MIDI device played live
// through the page's audio worklet, crates/evil-web/live-worklet.js, each row judged by what the
// audio tap hears — which pitch, how bright, and without a gap — by what the page says, and by
// what the gate's bundle publishes of the live sound: its standing, the nodes it made and how
// often its script was asked for. The fixture has a Lead, heard at the pitch struck, a Low, heard
// an octave under it, and a drum track. Every sound is a light one: Playwright's Firefox has no
// optimizing compiler, and no row here judges how long a block of audio takes it.
//
// A failure is made where it would arise: the gate's server refuses a file or serves another
// release's, and what no server can do — an answer that never comes, a script that registers
// late — is done to the browser's own calls, before the view is first shown, which is when the
// page first makes them.

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expectFixture, pressByTab, step } from "./web-app-matrix-rows.mjs";
import { chooseAndHearIt, KEYS, notesInTheRoll, record, refreshAndHear, sendNote, sentence as midiSentence, start as startWithMidi } from "./web-app-midi-rows.mjs";
import { expectSilence, longestFrame } from "./web-app-playing-rows.mjs";
import { fingersOf } from "./web-app-fingers.mjs";
import { plain, walkEveryStop } from "./web-app-rows.mjs";

const FILES = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "target", "web-sounds");
// What the letter A strikes in the octaves first shown, and where each track is heard.
const LEAD_A = 48;
const LOW_A = 36;
const HEARD = 0.01;
const READY_MILLISECONDS = 8000;
// Past the ten seconds a start is given.
const GIVEN_UP_MILLISECONDS = 14000;
// The limits, as crates/midi-evil/src/files_elsewhere.rs holds them, and how long the project
// limit there lets a frame be held.
const LIVE_PATCH_LIMIT_BYTES = 32 * 1048576;
const LIVE_NUMBERS_LIMIT_BYTES = 8 * 1048576;
const PARSE_BOUND_MILLISECONDS = 500;

// The sentences crates/midi-evil/src/speech/keyboard.rs says.
const LOADING = "Keyboard sound is loading.";
const READY = "Keyboard sound is ready.";
const NOT_STARTED = "Could not start keyboard audio: ";
const NOT_IN_TIME = `${NOT_STARTED}the audio worklet did not start in time`;
const DID_NOT_LOAD = `${NOT_STARTED}the audio worklet did not load: `;
const ANOTHER_RELEASE = `${NOT_STARTED}the audio worklet belongs to another release of this page; reload the page`;
const STOPPED = `${NOT_STARTED}the audio worklet stopped unexpectedly`;
const TOO_LARGE = "This sound's samples are too large to play from the keyboard here. It still plays in the song.";
const NO_ROOM = "This sound cannot be played from the keyboard here: the browser has no more memory for this sound";
const PRESS_ANY_KEY = "Press any key to turn the sound on.";
const SELECT_A_SYNTH = "Select a synth instrument to edit and play it.";
const ALL_NOTES_OFF = "All notes off.";

const RETRY = "Retry instrument, button";
const LETTERS = "Letter keys play notes";

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const onThePage = (probe, steer, ...values) => probe.page.evaluate(steer, ...values);
const pageNow = (probe) => onThePage(probe, () => performance.now());

function liveSound(probe) {
  return onThePage(probe, () => {
    const { liveSound, liveNodesMade, liveScriptsAsked } = document.getElementById("midi-evil-canvas").dataset;
    return { standing: liveSound, nodesMade: Number(liveNodesMade), scriptsAsked: Number(liveScriptsAsked) };
  });
}

async function untilStanding(probe, standing, milliseconds = READY_MILLISECONDS) {
  const until = Date.now() + milliseconds;
  let live = await liveSound(probe);
  while (live.standing !== standing && Date.now() < until) {
    await wait(50);
    live = await liveSound(probe);
  }
  return probe.check(live.standing === standing, `the live sound is ${live.standing}, not ${standing}, within ${milliseconds / 1000} s`);
}

// Reads until a write holds `text`, pressing nothing: what fails or comes up must be said by
// itself. Every write is returned.
export async function untilSaid(probe, text, label, milliseconds = READY_MILLISECONDS, already = []) {
  const writes = already.map(plain);
  const until = Date.now() + milliseconds;
  while (!writes.some((write) => write.includes(text)) && Date.now() < until) {
    await probe.settle(20);
    writes.push(...(await probe.read()).writes.map(plain));
  }
  probe.check(writes.some((write) => write.includes(text)), `${label}: nothing holding ${JSON.stringify(text)} was said: ${JSON.stringify(writes)}`);
  return writes;
}

// The KEYBOARD tab, by Tab from wherever the focus is.
export function showTheKeyboard(probe) {
  return pressByTab(probe, "Keyboard, toggle button");
}

// The fixture, the view, and its sound up.
async function intoTheKeyboard(probe) {
  await expectFixture(probe, "keyboard", 3);
  await showTheKeyboard(probe);
  await untilStanding(probe, "ready");
}

// The track `item`, "02  Low", chosen in the rack. Forwards: from the KEYBOARD tab the rack is a few
// stops on, and a start held for a row is given ten seconds.
export async function chooseTheTrack(probe, item) {
  const [number, name] = item.split(/\s+/);
  await probe.pressUntil("Tab", `${number} `, 90);
  const chosen = await probe.press("Enter", `Enter on track ${item}`);
  const current = plain(chosen.current);
  probe.check(current.startsWith(`${number}   ${name}, toggle button, pressed`), `after Enter on track ${item} the current element says ${chosen.current}`);
  return chosen;
}

// The Keyboard on a touch screen, its sizes a finger's from the first tap, which lands beside every
// control; with where the view draws each mark then. A tap that misses its mark is heard to.
async function fingersOnTheKeyboard(probe, viewport = { width: 1440, height: 900 }) {
  await probe.open(probe.url, { touch: true, viewport: { width: 1440, height: 900 } });
  await intoTheKeyboard(probe);
  await probe.page.setViewportSize(viewport);
  await expectAHeardAt(probe, LEAD_A, "a letter, which wakes the sound");
  await expectSilent(probe, "before the fingers");
  const fingers = await fingersOf(probe);
  const { top } = await onThePage(probe, () => ({ top: document.getElementById("midi-evil-canvas").getBoundingClientRect().top }));
  const at = (x, y) => ({ x, y: top + y });
  await fingers.press(1, at(viewport.width - 90, viewport.height - 178));
  await fingers.lift(1);
  await probe.settle(300);
  if (viewport.width < 1120) return { fingers, low: at(37, 960), more: at(787, 131) };
  return { fingers, low: at(297, 660), high: at(517, 660), sustain: at(874, 142), allNotesOff: at(985, 142) };
}

// Which of the two marks' notes, a C and the G above it, is heard.
async function expectTheChord(probe, label, lowIsHeard, highIsHeard) {
  await wait(400);
  const { peak, beside } = await listen(probe, [LEAD_A, LEAD_A + 7]);
  probe.log(`    ${label}: loudest ${peak.toFixed(4)}, C and G beside the strongest ${beside.map((strength) => strength.toFixed(3))}`);
  for (const [name, strength, isHeard] of [["C", beside[0], lowIsHeard], ["G", beside[1], highIsHeard]]) {
    // C alone has a quarter of its strength at G, an overtone's.
    probe.check(isHeard ? strength > 0.6 : strength < 0.35, `${label}: ${name} is ${isHeard ? "not " : ""}heard: ${strength.toFixed(3)}`);
  }
}

const LEAD_TRACK = "01  Lead";
const LOW_TRACK = "02  Low";
const DRUM_TRACK = "03  Drums";

// The take ended by the button Record left the focus on, which Tab would only come round to after
// every other stop.
export async function endTheTake(probe) {
  probe.check(plain(probe.last.current).startsWith("Stop take, toggle button"), `during the take the focus is on ${probe.last.current}`);
  return (await probe.press("Enter", "Enter on Stop take")).writes.map(plain);
}

export async function strike(probe, key) {
  await probe.page.keyboard.down(key);
  await probe.settle(0);
}

export async function letGo(probe, key) {
  await probe.page.keyboard.up(key);
  await probe.settle(0);
}

// How strong `pitch`, a MIDI note, is in the samples: Goertzel's sum under a Hann window.
function strengthAt(samples, sampleRate, pitch) {
  const turn = (2 * Math.PI * 440 * 2 ** ((pitch - 69) / 12)) / sampleRate;
  const coefficient = 2 * Math.cos(turn);
  let [last, before] = [0, 0];
  samples.forEach((sample, index) => {
    const windowed = sample * (0.5 - 0.5 * Math.cos((2 * Math.PI * index) / samples.length));
    [last, before] = [windowed + coefficient * last - before, last];
  });
  return Math.sqrt(Math.max(last * last + before * before - coefficient * last * before, 0)) / samples.length;
}

// What is heard from now for half a second and a little: the loudest sample, the strongest
// quarter of a semitone, how strong each pitch asked for is beside it, and how bright the sound
// is — its steps from one sample to the next beside its samples.
export async function listen(probe, pitches = []) {
  const since = await pageNow(probe);
  await wait(800);
  const recording = await onThePage(probe, (from) => window.midiEvilAudio.recording(from), since);
  if (!probe.check(Boolean(recording), "the tap recorded nothing")) return { peak: 0, strongest: null, beside: [], brightness: 0 };
  const samples = recording.samples.slice(-Math.round(recording.sampleRate / 2));
  const peak = samples.reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
  if (peak <= HEARD) return { peak, strongest: null, beside: pitches.map(() => 0), brightness: 0 };
  let strongest = { pitch: 0, strength: 0 };
  for (let pitch = 24; pitch <= 96; pitch += 0.25) {
    const strength = strengthAt(samples, recording.sampleRate, pitch);
    if (strength > strongest.strength) strongest = { pitch, strength };
  }
  const power = (values) => values.reduce((sum, value) => sum + value * value, 0);
  const steps = samples.slice(1).map((sample, index) => sample - samples[index]);
  return {
    peak,
    strongest: strongest.pitch,
    beside: pitches.map((pitch) => strengthAt(samples, recording.sampleRate, pitch) / strongest.strength),
    brightness: Math.sqrt(power(steps) / power(samples)),
  };
}

async function expectHeardAt(probe, pitch, label) {
  const heard = await listen(probe);
  probe.log(`    ${label}: heard ${heard.strongest === null ? "nothing" : `at ${heard.strongest}`}, loudest ${heard.peak.toFixed(4)}, brightness ${heard.brightness.toFixed(4)}`);
  if (heard.strongest === null) probe.fail(`${label}: the tap heard nothing (loudest ${heard.peak.toFixed(5)})`);
  else probe.check(Math.abs(heard.strongest - pitch) <= 0.25, `${label}: heard at pitch ${heard.strongest}, not ${pitch}`);
  return heard;
}

// Silence, once what was let go has died away.
export async function expectSilent(probe, label) {
  await wait(500);
  const since = await pageNow(probe);
  await wait(800);
  return expectSilence(probe, since, label);
}

// The letter A, struck, heard at `pitch` and let go.
async function expectAHeardAt(probe, pitch, label) {
  await strike(probe, "a");
  await expectHeardAt(probe, pitch, label);
  await letGo(probe, "a");
}

async function expectASilent(probe, label) {
  await strike(probe, "a");
  await expectSilent(probe, label);
  await letGo(probe, "a");
}

// For a page that publishes nothing of its live sound, as a visitor's does not: the letter A
// struck again and again until it is heard, for as long as a start is given.
export async function expectALetterHeardWithinReason(probe) {
  const until = Date.now() + 10000;
  let peak = 0;
  while (peak <= HEARD && Date.now() < until) {
    const since = await pageNow(probe);
    await strike(probe, "a");
    await wait(400);
    peak = await onThePage(probe, (from) => window.midiEvilAudio.peakBetween(from), since);
    await letGo(probe, "a");
  }
  probe.check(peak > HEARD, `the letter A was not heard within ten seconds (loudest ${peak.toFixed(5)})`);
}

async function server(probe, path) {
  const response = await fetch(new URL(`/__gate/${path}`, probe.settings.gateUrl));
  if (!response.ok) throw new probe.ToolingFailure(`the gate's server would not ${path}: HTTP ${response.status}`);
}

// Chromium's own line about the file the server refused, which the row asked for.
function forgetTheRefusedFile(probe) {
  probe.errors = probe.errors.filter((error) => !/Failed to load resource.*404/.test(error));
}

// Holds every registration of the live sound's script, from now until `releaseTheScript`.
function holdTheScript(probe) {
  return onThePage(probe, () => {
    const addModule = AudioWorklet.prototype.addModule;
    const released = new Promise((resolve) => {
      window.midiEvilReleaseTheScript = resolve;
    });
    AudioWorklet.prototype.addModule = function (...given) {
      return addModule.apply(this, given).then(() => released);
    };
  });
}

const releaseTheScript = (probe) => onThePage(probe, () => window.midiEvilReleaseTheScript());

// Retry, reached by Tab from the view, pressed: it says the sound is loading and that the focus is
// on the piano, and the sound that comes up is said with nothing pressed.
async function retry(probe, standing = "ready") {
  await probe.pressUntil("Tab", RETRY, 90);
  const pressed = await probe.press("Enter", "Enter on Retry instrument");
  const said = await untilSaid(probe, LOADING, "Retry", 2000, pressed.writes);
  if (standing !== "ready") return;
  await untilSaid(probe, READY, "the sound coming up after Retry", READY_MILLISECONDS, said);
  await untilStanding(probe, "ready");
  await probe.expectFocus("Piano: ");
}

// The view shown while the start is broken: the failure is said by itself, once, a strike says it
// again and starts nothing.
async function expectTheFailure(probe, text, milliseconds = READY_MILLISECONDS) {
  const shown = await showTheKeyboard(probe);
  await untilSaid(probe, text, "the view shown", milliseconds, shown.writes);
  const before = await liveSound(probe);
  await strike(probe, "a");
  await letGo(probe, "a");
  await untilSaid(probe, text, "a letter struck after the failure", 2000);
  const after = await liveSound(probe);
  probe.check(after.scriptsAsked === before.scriptsAsked && after.nodesMade === before.nodesMade, `a letter struck after the failure started it again: ${JSON.stringify([before, after])}`);
}

// A patch of one looped sample, a sine `semitones` above the pitch it is struck at; `shortest`, the wave
// that takes longest to read: square, stereo, and one digit a value.
function samplePatch(name, { semitones = 7, seconds = 0.1, padTo = 0, shortest = false, sampleName = name } = {}) {
  const sampleRate = shortest ? 192000 : 48000;
  // Whole periods, so the loop has no click.
  const hertz = 440 * 2 ** (semitones / 12);
  const frames = Math.round((Math.round(seconds * hertz) * sampleRate) / hertz);
  const samples = Array.from({ length: frames }, (_, frame) => {
    const wave = Math.sin((2 * Math.PI * hertz * frame) / sampleRate);
    return shortest ? Number(wave > 0) : 0.5 * wave;
  });
  const patch = {
    name,
    sample_rate: 48000,
    oscillators: [{
      waveform: "sample", start_frequency_hz: 440, end_frequency_hz: 440, amplitude: 0.8, detune_cents: 0, pulse_width: 0.5,
      sample: { name: sampleName, samples, ...(shortest ? { right_samples: samples } : {}), sample_rate: sampleRate, root_frequency_hz: 440, loop_enabled: true, direction: "forward", loop_start_frame: 0, loop_end_frame: null },
    }],
    envelope: { attack_seconds: 0.01, decay_seconds: 0.05, sustain_level: 0.8, release_seconds: 0.1 },
  };
  const text = JSON.stringify(patch);
  return text.length >= padTo ? text : `${text.slice(0, -1)}${" ".repeat(padTo - text.length)}}`;
}

// Load files… given one patch, which the track in hand then plays.
async function loadThePatch(probe, name, text) {
  mkdirSync(FILES, { recursive: true });
  const path = join(FILES, name);
  writeFileSync(path, text);
  await probe.pressUntil("Tab", "Load files…, button", 90);
  const chooser = probe.page.waitForEvent("filechooser", { timeout: 10000 });
  const pressed = await probe.press("Enter", "Enter on Load files…");
  await (await chooser).setFiles(path);
  return untilSaid(probe, "Loaded 1 user instrument(s)", `loading ${name}`, 60000, pressed.writes);
}

// Holds every read of a file on the page's own thread until `midiEvilReleaseTheRead`.
function holdTheRead(probe) {
  return onThePage(probe, () => {
    const read = Blob.prototype.arrayBuffer;
    const released = new Promise((resolve) => {
      window.midiEvilReleaseTheRead = resolve;
    });
    Blob.prototype.arrayBuffer = async function () {
      await released;
      return read.call(this);
    };
  });
}

export const KEYBOARD_ROWS = {
  "keyboard-letters-are-heard": {
    title: "A, D and G held are a chord, C, E and G, heard as long as they are held and silent once let go; one audio context and one processor",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      for (const key of ["a", "d", "g"]) await strike(probe, key);
      const heard = await listen(probe, [48, 52, 55, 50]);
      probe.log(`    the chord: loudest ${heard.peak.toFixed(4)}, C, E, G and the D between beside the strongest ${heard.beside.map((strength) => strength.toFixed(3))}`);
      probe.check(heard.peak > HEARD, `the chord: the tap heard nothing (loudest ${heard.peak.toFixed(5)})`);
      probe.check(heard.beside.slice(0, 3).every((strength) => strength > 0.4), `the chord does not hold C, E and G: ${heard.beside}`);
      probe.check(heard.beside[3] < 0.1, `the chord holds a D nobody struck: ${heard.beside}`);
      for (const key of ["a", "d", "g"]) await letGo(probe, key);
      await expectSilent(probe, "the chord let go");
      probe.expectWrites(await probe.read(), [], "a chord struck and let go");
      const { constructed, processors } = await onThePage(probe, () => ({ constructed: window.midiEvilAudio.constructed, processors: window.midiEvilAudio.liveProcessors }));
      probe.check(constructed === 1 && processors === 1, `${constructed} contexts and ${processors} processors, not one of each`);
      const kitsSent = await onThePage(probe, () => document.getElementById("midi-evil-canvas").dataset.livePadsKitsSent);
      probe.check(kitsSent === "0", `the keyboard's sound was counted as ${kitsSent} of the pads' banks`);
    },
  },

  "keyboard-switch-off": {
    title: "Letter keys play notes switched off: a letter is silent; on again, it is heard",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      const letters = await probe.pressUntil("Tab", LETTERS, 90);
      const off = await probe.press("Space", "Space on the switch");
      probe.check(plain(off.current) !== plain(letters.current), `the switch still says ${off.current}`);
      await expectASilent(probe, "a letter with the switch off");
      await probe.press("Space", "Space on the switch again");
      await expectAHeardAt(probe, LEAD_A, "a letter with the switch on");
    },
  },

  "keyboard-octave": {
    title: "X and Z move the letters an octave, each said, and so do the two buttons; the letter A is heard where they put it",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      probe.expectWrites(await probe.press("x"), ["C4 to B6."], "X");
      await expectAHeardAt(probe, LEAD_A + 12, "A after X");
      probe.expectWrites(await probe.press("z"), ["C3 to B5."], "Z");
      await expectAHeardAt(probe, LEAD_A, "A after Z");
      await pressByTab(probe, "Octave down, button", ["C2 to B4."]);
      await expectAHeardAt(probe, LEAD_A - 12, "A after Octave down");
    },
  },

  "keyboard-bend": {
    title: "the bend moved by keys to its end under a held letter: the pitch heard rises by two semitones, and Center returns it",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await strike(probe, "a");
      await expectHeardAt(probe, LEAD_A, "A held");
      await probe.pressUntil("Tab", "Pitch bend, slider", 90);
      const bent = await probe.press("End");
      probe.check(plain(bent.current).includes("plus 2.00 semitones"), `the bend at its end says ${bent.current}`);
      await expectHeardAt(probe, LEAD_A + 2, "A bent up");
      await probe.pressUntil("Tab", "Center pitch bend, button", 3);
      probe.expectWrites(await probe.press("Enter"), ["Pitch bend centered."], "Center");
      await expectHeardAt(probe, LEAD_A, "A after Center");
      await letGo(probe, "a");
    },
  },

  "keyboard-pads-and-knob": {
    title: "a pad's axis moved by keys under a held letter darkens it, and Center brings it back; the knob moves by its keys and centers",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await strike(probe, "a");
      const centered = await expectHeardAt(probe, LEAD_A, "A held");
      await probe.pressUntil("Tab", "XY 1 X, Filter cutoff", 90);
      await probe.press("Home");
      const dark = await listen(probe);
      probe.log(`    brightness ${centered.brightness.toFixed(4)}, and with the pad at its start ${dark.brightness.toFixed(4)}`);
      probe.check(dark.brightness < centered.brightness * 0.7, `the pad at its start is heard as bright: ${dark.brightness.toFixed(4)} beside ${centered.brightness.toFixed(4)}`);
      await probe.pressUntil("Tab", "Center XY 1, button", 5);
      probe.expectWrites(await probe.press("Enter"), ["XY 1 centered."], "Center XY 1");
      const again = await listen(probe);
      probe.check(Math.abs(again.brightness / centered.brightness - 1) < 0.1, `after Center the brightness is ${again.brightness.toFixed(4)}, not ${centered.brightness.toFixed(4)}`);
      await letGo(probe, "a");
      const knob = await probe.pressUntil("Tab", "Performance knob", 20);
      const moved = await probe.press("ArrowUp");
      probe.check(plain(moved.current) !== plain(knob.current), `the knob still says ${moved.current}`);
      await probe.pressUntil("Tab", "Center performance knob, button", 3);
      probe.expectWrites(await probe.press("Enter"), ["Performance knob centered."], "Center on the knob");
    },
  },

  "keyboard-silence": {
    title: "a note the pedal holds after its letter is let go: Escape ends it and says so, and so does All notes off",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      for (const [label, silence] of [
        ["Escape", () => probe.press("Escape")],
        ["All notes off", () => pressByTab(probe, "All notes off, button")],
      ]) {
        // Each of them lifts the pedal too.
        await probe.pressUntil("Tab", "Sustain", 90);
        await probe.press("Space", "Space on Sustain");
        await strike(probe, "a");
        await letGo(probe, "a");
        await expectHeardAt(probe, LEAD_A, `A let go under the pedal, before ${label}`);
        probe.expectWrites(await silence(), [ALL_NOTES_OFF], label);
        await expectSilent(probe, `after ${label}`);
      }
    },
  },

  "keyboard-apostrophe-is-the-browsers": {
    title: "the apostrophe, which a browser finds text with, is left to it and plays nothing, while the semicolon beside it plays",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      const since = await pageNow(probe);
      const pressed = await probe.press("'", "the apostrophe");
      const key = pressed.keys.find((record) => record.key === "'");
      probe.check(key && !key.cancelled, `the apostrophe was cancelled: ${JSON.stringify(pressed.keys)}`);
      probe.check(key && !key.reached, "the apostrophe reached the application");
      await wait(700);
      await expectSilence(probe, since, "the apostrophe");
      const semicolon = await probe.press(";", "the semicolon");
      probe.check(semicolon.keys.find((record) => record.key === ";")?.cancelled, "the semicolon was left to the browser");
      await strike(probe, ";");
      await expectHeardAt(probe, 64, "the semicolon");
      await letGo(probe, ";");
    },
  },

  "keyboard-over-a-busy-page": {
    title: "a note held while the page answers nothing for 300 ms goes on without a gap",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await strike(probe, "a");
      await wait(300);
      const since = await pageNow(probe);
      await wait(200);
      await onThePage(probe, () => window.midiEvilAudio.block(300));
      await wait(500);
      const held = await longestFrame(probe, since);
      probe.check(held >= 290, `the page was never held: its longest frame was ${Math.round(held)} ms`);
      const recording = await onThePage(probe, (from) => window.midiEvilAudio.recording(from), since);
      // A tenth of a second at a time would hide a short gap; the letter's own period is under 8 ms.
      const hop = Math.round(recording.sampleRate / 100);
      let [quiet, longest] = [0, 0];
      for (let at = 0; at + hop <= recording.samples.length; at += hop) {
        const peak = recording.samples.slice(at, at + hop).reduce((most, sample) => Math.max(most, Math.abs(sample)), 0);
        quiet = peak > HEARD ? 0 : quiet + 10;
        longest = Math.max(longest, quiet);
      }
      probe.log(`    the page was held ${Math.round(held)} ms; the longest silence in ${(recording.samples.length / recording.sampleRate).toFixed(2)} s was ${longest} ms`);
      probe.check(recording.samples.length / recording.sampleRate > 0.8, "the tap recorded under 0.8 s");
      probe.check(longest === 0, `the held note had a gap of ${longest} ms`);
      await letGo(probe, "a");
    },
  },

  "keyboard-worklet-refused": {
    title: "the worklet's module refused by the server: said by itself, again at a letter, and started by nothing but Retry, which brings it up",
    fixture: "keyboard",
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await server(probe, "refuse?name=evil_live_worklet.wasm");
      try {
        await expectTheFailure(probe, `${DID_NOT_LOAD}the server answered 404`);
      } finally {
        await server(probe, "refuse");
      }
      forgetTheRefusedFile(probe);
      await retry(probe);
      await expectAHeardAt(probe, LEAD_A, "A after Retry");
      const live = await liveSound(probe);
      probe.check(live.scriptsAsked === 1, `the script that registered was asked for ${live.scriptsAsked} times`);
    },
  },

  "keyboard-script-refused": {
    title: "the worklet's script refused by the server: said, and Retry asks for it again and brings the sound up",
    fixture: "keyboard",
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await server(probe, "refuse?name=live-worklet.js");
      try {
        await expectTheFailure(probe, DID_NOT_LOAD);
      } finally {
        await server(probe, "refuse");
      }
      forgetTheRefusedFile(probe);
      await retry(probe);
      await expectAHeardAt(probe, LEAD_A, "A after Retry");
      const live = await liveSound(probe);
      probe.check(live.scriptsAsked === 2, `the script that failed was asked for ${live.scriptsAsked} times in all, not twice`);
    },
  },

  "keyboard-no-answer": {
    title: "a worklet that never answers: given up after ten seconds, said by itself; Retry brings the sound up, and one processor runs",
    fixture: "keyboard",
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await onThePage(probe, () => {
        const Native = AudioWorkletNode;
        window.AudioWorkletNode = class extends Native {
          constructor(...given) {
            super(...given);
            this.port.addEventListener("message", (event) => event.stopImmediatePropagation());
          }
        };
        window.midiEvilLetItAnswer = () => {
          window.AudioWorkletNode = Native;
        };
      });
      await expectTheFailure(probe, NOT_IN_TIME, GIVEN_UP_MILLISECONDS);
      await onThePage(probe, () => window.midiEvilLetItAnswer());
      await retry(probe);
      await expectAHeardAt(probe, LEAD_A, "A after Retry");
      const processors = await onThePage(probe, () => window.midiEvilAudio.liveProcessors);
      probe.check(processors === 1, `${processors} processors run after one was given up, not one`);
    },
  },

  "keyboard-registered-late": {
    title: "a script that registers after its time ran out: Retry waits for that same registration, asks for no other, and it is used",
    fixture: "keyboard",
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await holdTheScript(probe);
      await expectTheFailure(probe, NOT_IN_TIME, GIVEN_UP_MILLISECONDS);
      await retry(probe, "loading");
      await releaseTheScript(probe);
      await untilSaid(probe, READY, "the script registering late");
      await untilStanding(probe, "ready");
      await expectAHeardAt(probe, LEAD_A, "A after the script registered late");
      const live = await liveSound(probe);
      probe.check(live.scriptsAsked === 1 && live.nodesMade === 1, `the script was asked for ${live.scriptsAsked} times and ${live.nodesMade} nodes were made, not one of each`);
    },
  },

  "keyboard-another-release": {
    title: "the worklet's script, then its module, of another release: each says to reload the page, and nothing plays",
    fixture: "keyboard",
    async run(probe) {
      for (const which of ["live-script", "live-module"]) {
        if (which === "live-module") await probe.open(probe.url);
        await expectFixture(probe, "keyboard", 3);
        await server(probe, `release?which=${which}`);
        try {
          await expectTheFailure(probe, ANOTHER_RELEASE);
        } finally {
          await server(probe, "release");
        }
        await expectASilent(probe, `a letter with another release's ${which}`);
      }
    },
  },

  "keyboard-track-changed-while-loading": {
    title: "the track changed while the sound is loading: what comes up is the track now in hand's",
    fixture: "keyboard",
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await holdTheScript(probe);
      await showTheKeyboard(probe);
      await untilStanding(probe, "loading");
      await chooseTheTrack(probe, LOW_TRACK);
      await releaseTheScript(probe);
      await untilStanding(probe, "ready");
      await expectAHeardAt(probe, LOW_A, "A once the sound is up");
    },
  },

  "keyboard-sustain-while-loading": {
    title: "a letter struck while the sound is loading is not heard, said once; Sustain switched on meanwhile is in force once it is up",
    fixture: "keyboard",
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await holdTheScript(probe);
      await showTheKeyboard(probe);
      await untilStanding(probe, "loading");
      await strike(probe, "a");
      await letGo(probe, "a");
      await strike(probe, "s");
      await letGo(probe, "s");
      const said = await untilSaid(probe, LOADING, "a letter struck while loading", 2000);
      await probe.pressUntil("Tab", "Sustain", 90);
      const switched = await probe.press("Space", "Space on Sustain");
      const loading = [...said, ...switched.writes.map(plain)].filter((write) => write.includes(LOADING));
      probe.check(loading.length === 1, `that it is loading was said ${loading.length} times: ${JSON.stringify(loading)}`);
      const since = await pageNow(probe);
      await releaseTheScript(probe);
      await untilSaid(probe, READY, "the sound coming up");
      await untilStanding(probe, "ready");
      await wait(700);
      await expectSilence(probe, since, "the letters struck while it was loading");
      await strike(probe, "a");
      await letGo(probe, "a");
      await wait(500);
      await expectHeardAt(probe, LEAD_A, "A let go under the pedal switched on while loading");
      await probe.press("Escape");
    },
  },

  "keyboard-twenty-visits": {
    title: "twenty visits to the view and three Retries after a worklet stopped: one processor runs, and it plays",
    fixture: "keyboard",
    deadlineSeconds: 300,
    async run(probe) {
      await expectFixture(probe, "keyboard", 3);
      await showTheKeyboard(probe);
      await untilStanding(probe, "ready");
      for (let visit = 1; visit <= 20; visit += 1) {
        await probe.pressUntil("Shift+Tab", "Song, toggle button", 90);
        await probe.press("Enter", `Enter on SONG, visit ${visit}`);
        await showTheKeyboard(probe);
        await untilStanding(probe, "ready");
        if (visit % 6 === 0) {
          await onThePage(probe, () => window.midiEvilAudio.stopTheLiveSound());
          await untilSaid(probe, STOPPED, `the worklet stopping on visit ${visit}`);
          await retry(probe);
        }
      }
      await wait(500);
      const live = await liveSound(probe);
      const processors = await onThePage(probe, () => window.midiEvilAudio.liveProcessors);
      probe.check(live.nodesMade === 4, `${live.nodesMade} nodes were made for one start and three Retries`);
      probe.check(processors === 1, `${processors} processors run after twenty visits and three Retries, not one`);
      await expectAHeardAt(probe, LEAD_A, "A on the twentieth visit");
      // Firefox's own line about the error the row had the processor throw.
      probe.errors = probe.errors.filter((error) => !error.includes("the gate stops the live sound"));
    },
  },

  "keyboard-two-sources-one-pitch": {
    title: "one pitch held by a letter and by a MIDI key: the letter let go, it goes on; the MIDI key let go, it ends",
    fixture: "keyboard",
    standIn: true,
    async run(probe) {
      await startWithMidi(probe, { project: "keyboard", tracks: 3, inputs: [KEYS] });
      await refreshAndHear(probe, midiSentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      await showTheKeyboard(probe);
      await untilStanding(probe, "ready");
      await strike(probe, "a");
      await sendNote(probe, KEYS, LEAD_A);
      await letGo(probe, "a");
      await wait(400);
      await expectHeardAt(probe, LEAD_A, "the letter let go while the MIDI key is held");
      await sendNote(probe, KEYS, LEAD_A, false);
      await expectSilent(probe, "both let go");
    },
  },

  "keyboard-escape-while-held": {
    title: "Escape while a letter is held ends it, its repeats strike nothing, and it plays when struck again",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await strike(probe, "a");
      await expectHeardAt(probe, LEAD_A, "A held");
      probe.expectWrites(await probe.press("Escape"), [ALL_NOTES_OFF], "Escape");
      await wait(500);
      const since = await pageNow(probe);
      for (let repeat = 0; repeat < 10; repeat += 1) {
        await probe.page.keyboard.down("a");
        await wait(80);
      }
      await expectSilence(probe, since, "A still held after Escape");
      await letGo(probe, "a");
      await expectAHeardAt(probe, LEAD_A, "A struck again");
    },
  },

  "keyboard-left-between-two-frames": {
    title: "the page left and come back to between two frames: what is held ends there, in the sound and in the take, and Sustain is off for the letters after",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      // First, since the start of a take puts the keyboard at rest.
      await record(probe);
      await probe.pressUntil("Tab", "Sustain", 90);
      const switched = plain((await probe.press("Space", "Space on Sustain")).current);
      probe.check(switched.startsWith("Sustain, check box, checked"), `Sustain switched on reads ${JSON.stringify(switched)}`);
      const struck = await pageNow(probe);
      await strike(probe, "a");
      await expectHeardAt(probe, LEAD_A, "A held under Sustain");
      const left = await onThePage(probe, () => {
        window.dispatchEvent(new FocusEvent("blur"));
        window.dispatchEvent(new FocusEvent("focus"));
        return performance.now();
      });
      await expectSilent(probe, "A still held, after the leaving");
      const letGoAt = await pageNow(probe);
      await letGo(probe, "a");
      await strike(probe, "s");
      await expectHeardAt(probe, LEAD_A + 2, "S struck after the leaving");
      await letGo(probe, "s");
      await expectSilent(probe, "S let go after the leaving");
      const sustain = plain((await probe.read()).current);
      probe.check(sustain.startsWith("Sustain, check box, not checked"), `after the leaving the switch reads ${JSON.stringify(sustain)}`);
      await probe.pressUntil("Shift+Tab", "Stop take, toggle button", 90);
      const said = await endTheTake(probe);
      probe.check(said.some((write) => write.includes(midiSentence.recorded(2, 0))), `Stop take said ${JSON.stringify(said)}, not that the take holds the two letters`);
      await probe.pressUntil("Shift+Tab", "Song, toggle button", 90);
      await probe.press("Enter", "Enter on SONG");
      // The take comes round to its first bar after four seconds, so the later letter may stand first.
      const held = (await notesInTheRoll(probe)).find((note) => note.pitch === "C 3");
      // Two beats a second. A note that ended with its letter lasts past the middle.
      const middle = ((left + letGoAt) / 2 - struck) / 500;
      probe.check(held?.beats < middle, `the letter held as the page was left is ${JSON.stringify(held)} in the take, not a C 3 of less than ${middle.toFixed(2)} beats`);
    },
  },
  "keyboard-another-track": {
    title: "another track chosen with the sound up: the next letter sounds as that track, needs no loading, and is in the take",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await expectAHeardAt(probe, LEAD_A, "A on the Lead");
      await chooseTheTrack(probe, LOW_TRACK);
      await untilStanding(probe, "ready", 3000);
      await record(probe);
      await expectAHeardAt(probe, LOW_A, "A on the Low track");
      const said = await endTheTake(probe);
      probe.check(said.some((write) => write.includes(midiSentence.recorded(1, 0))), `Stop take said ${JSON.stringify(said)}, not that the take holds the one letter`);
      const live = await liveSound(probe);
      probe.check(live.nodesMade === 1, `${live.nodesMade} nodes were made for two tracks`);
    },
  },

  "keyboard-samples-too-large": {
    title: "an edit whose samples are over the limit is refused, said, and leaves the sound as it was; a track's patch over it is silent, says why at each strike and records nothing",
    fixture: "keyboard",
    query: "live-sample-limit-bytes=100000",
    async run(probe) {
      await intoTheKeyboard(probe);
      await onThePage(probe, () => window.midiEvilGateEditLivePatch(50000));
      await untilSaid(probe, TOO_LARGE, "the edit over the limit", 3000);
      await expectAHeardAt(probe, LEAD_A, "A after the refused edit");
      const loaded = await loadThePatch(probe, "over-the-limit.json", samplePatch("Over the limit", { seconds: 1 }));
      await untilSaid(probe, TOO_LARGE, "a track's patch over the limit", 5000, loaded);
      await untilStanding(probe, "refused");
      await record(probe);
      await probe.read();
      await expectASilent(probe, "A on a refused patch");
      await untilSaid(probe, TOO_LARGE, "a letter struck on a refused patch", 2000);
      const said = await endTheTake(probe);
      probe.check(!said.some((write) => write.includes("Recorded 1 note")), `the take holds a note nobody heard: ${JSON.stringify(said)}`);
    },
  },

  "keyboard-suspended-with-midi": {
    title: "a MIDI key while the browser keeps the sound off says to press any key; a key turns it on, and the next MIDI key is heard",
    fixture: "keyboard",
    standIn: true,
    async run(probe) {
      await startWithMidi(probe, { project: "keyboard", tracks: 3, inputs: [KEYS] });
      await refreshAndHear(probe, midiSentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      await showTheKeyboard(probe);
      await untilStanding(probe, "ready");
      await onThePage(probe, () => window.midiEvilAudio.holdSuspended());
      const until = Date.now() + 3000;
      while ((await onThePage(probe, () => window.midiEvilAudio.state())) !== "suspended" && Date.now() < until) await wait(50);
      await sendNote(probe, KEYS, LEAD_A);
      await untilSaid(probe, PRESS_ANY_KEY, "a MIDI key with the sound off", 3000);
      await sendNote(probe, KEYS, LEAD_A, false);
      await onThePage(probe, () => window.midiEvilAudio.release());
      await probe.press("Shift", "Shift, any key");
      await untilStanding(probe, "ready");
      await sendNote(probe, KEYS, LEAD_A);
      await expectHeardAt(probe, LEAD_A, "a MIDI key once a key was pressed");
      await sendNote(probe, KEYS, LEAD_A, false);
    },
  },

  "keyboard-drum-track": {
    title: "a drum track chosen goes to the pads; the Keyboard shown with it in hand says to select a synth and its letters are silent; back on a synth they play",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await chooseTheTrack(probe, DRUM_TRACK);
      await probe.pressUntil("Shift+Tab", "Pads, toggle button, pressed", 90);
      const shown = await showTheKeyboard(probe);
      await untilSaid(probe, SELECT_A_SYNTH, "the Keyboard shown with a drum track in hand", 2000, shown.writes);
      await expectASilent(probe, "A on a drum track");
      await chooseTheTrack(probe, LEAD_TRACK);
      await untilStanding(probe, "ready");
      await expectAHeardAt(probe, LEAD_A, "A back on the Lead");
    },
  },

  "keyboard-take": {
    title: "a take from letters alone, with no MIDI device: two letters are two notes of the roll, a C and a D",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await record(probe);
      for (const key of ["a", "s"]) {
        await strike(probe, key);
        await wait(400);
        await letGo(probe, key);
        await wait(300);
      }
      const said = await endTheTake(probe);
      probe.check(said.some((write) => write.includes(midiSentence.recorded(2, 0))), `Stop take said ${JSON.stringify(said)}, not that the take holds the two letters`);
      await probe.pressUntil("Shift+Tab", "Song, toggle button", 90);
      await probe.press("Enter", "Enter on SONG");
      const pitches = (await notesInTheRoll(probe)).map((note) => note.pitch);
      probe.check(JSON.stringify(pitches) === JSON.stringify(["C 3", "D 3"]), `the roll holds ${JSON.stringify(pitches)}, not a C 3 and a D 3`);
    },
  },

  "keyboard-by-two-fingers": {
    title: "two fingers hold two notes, one lifts and the other goes on; a second finger works Sustain and All notes off meanwhile; a tap too short for a frame is heard",
    fixture: "keyboard",
    async run(probe) {
      const { fingers, low, high, sustain, allNotesOff } = await fingersOnTheKeyboard(probe);
      const expectBeside = (label, lowIsHeard, highIsHeard) => expectTheChord(probe, label, lowIsHeard, highIsHeard);
      await fingers.press(1, low);
      await expectBeside("the first finger", true, false);
      await fingers.press(2, high);
      await expectBeside("two fingers", true, true);
      await fingers.lift(1);
      await expectBeside("the first finger lifted", false, true);
      await fingers.press(1, low);
      await fingers.lift(2);
      await expectBeside("the first down again and the second lifted", true, false);
      await fingers.press(2, sustain);
      await fingers.lift(2);
      await probe.settle(100);
      await fingers.lift(1);
      await expectBeside("Sustain pressed by a second finger, then every finger lifted", true, false);
      await fingers.press(1, high);
      await fingers.press(2, allNotesOff);
      await fingers.lift(2);
      await expectSilent(probe, "All notes off pressed by a second finger, the first still down");
      await fingers.lift(1);
      const since = await pageNow(probe);
      const pressed = fingers.press(1, low);
      await fingers.lift(1);
      await pressed;
      await wait(400);
      const peak = await onThePage(probe, (from) => window.midiEvilAudio.peakBetween(from), since);
      probe.log(`    a tap with no time in it: loudest ${peak.toFixed(4)}`);
      probe.check(peak > HEARD, `a tap with no time between its press and its lift: the tap heard nothing (loudest ${peak.toFixed(5)})`);
      await expectSilent(probe, "the short tap over");
    },
  },

  "keyboard-turned-under-a-chord": {
    title: "the screen turned while two fingers hold two notes ends both; the lifts that follow leave nothing sounding, and a letter plays",
    fixture: "keyboard",
    async run(probe) {
      const { fingers, low, high } = await fingersOnTheKeyboard(probe);
      await fingers.press(1, low);
      await fingers.press(2, high);
      await expectTheChord(probe, "two fingers", true, true);
      await probe.page.setViewportSize({ width: 820, height: 1180 });
      await expectSilent(probe, "the screen turned under the chord");
      await fingers.lift(1);
      await fingers.lift(2);
      await expectSilent(probe, "both fingers lifted");
      await expectAHeardAt(probe, LEAD_A, "a letter, the screen turned");
      await expectSilent(probe, "the letter let go");
    },
  },

  "keyboard-under-a-panel": {
    title: "a finger holds a note while another opens the More panel in the piano's place: the note ends, the finger's lift and the panel closed leave nothing sounding, and letters play with the panel open and closed",
    fixture: "keyboard",
    async run(probe) {
      const { fingers, low, more } = await fingersOnTheKeyboard(probe, { width: 820, height: 1180 });
      await fingers.press(1, low);
      await expectTheChord(probe, "the finger on the piano", true, false);
      await fingers.press(2, more);
      await fingers.lift(2);
      await expectSilent(probe, "the More panel opened over the piano");
      const { current } = await probe.read();
      probe.check(plain(current).startsWith("More, toggle button, pressed"), `after a finger on More the current element says ${current}`);
      await fingers.lift(1);
      await expectSilent(probe, "the finger lifted from where the piano was");
      await expectAHeardAt(probe, LEAD_A, "a letter, the panel open");
      await expectSilent(probe, "that letter let go");
      const closed = await probe.press("Escape");
      probe.check(plain(closed.current).startsWith("More, toggle button, not pressed"), `after Escape the current element says ${closed.current}`);
      await expectSilent(probe, "the panel closed");
      await expectAHeardAt(probe, LEAD_A, "a letter, the panel closed");
    },
  },

  "keyboard-on-a-phone": {
    title: "a phone upright and on its side, a small one and a large: two fingers are two notes; XY & bend, the More panel and the screen turned, each under a held chord, end it; the keys beside or under the pads play, and so does a letter with the keys away",
    fixture: "keyboard",
    deadlineSeconds: 180,
    async run(probe) {
      await probe.open(probe.url, { touch: true, viewport: { width: 1440, height: 900 } });
      await intoTheKeyboard(probe);
      await expectAHeardAt(probe, LEAD_A, "a letter, which wakes the sound");
      const fingers = await fingersOf(probe);
      const tap = async (at) => {
        await fingers.press(2, at);
        await fingers.lift(2);
        await probe.settle(300);
      };
      // Where each form draws the C and the G of its first octave, alone and beside the pads or
      // under them, and its two buttons, in pixels of the page. The narrowest has no keys while
      // the pads are out.
      const forms = [
        [{ width: 390, height: 664 }, { low: [30, 560], high: [245, 560], lowOut: [30, 560], highOut: [245, 560], deck: [315, 216], more: [360, 68] }],
        [{ width: 664, height: 390 }, { low: [29, 320], high: [217, 320], lowOut: [368, 320], highOut: [545, 320], deck: [314, 112], more: [640, 66] }],
        [{ width: 320, height: 568 }, { low: [26, 470], high: [204, 470], deck: [48, 264], more: [290, 68] }],
        [{ width: 568, height: 320 }, { low: [48, 255], high: [363, 255], lowOut: [272, 255], highOut: [449, 255], deck: [321, 112], more: [540, 66] }],
      ];
      const marks = Object.fromEntries(forms.map(([size, places]) => [size.width, Object.fromEntries(Object.entries(places).map(([name, [x, y]]) => [name, { x, y }]))]));
      // The first tap, on the line under the view, makes every size a finger's.
      await probe.page.setViewportSize(forms[0][0]);
      await tap({ x: 330, y: 604 });
      const chord = async (label, low, high) => {
        await fingers.press(1, low);
        await fingers.press(3, high);
        await expectTheChord(probe, label, true, true);
      };
      const letGoOfBoth = async (label) => {
        await fingers.lift(1);
        await fingers.lift(3);
        await expectSilent(probe, label);
      };
      for (const [index, [size]] of forms.entries()) {
        const where = `${size.width} by ${size.height}`;
        const at = marks[size.width];
        await probe.page.setViewportSize(size);
        await probe.settle(300);
        await chord(`${where}, two fingers`, at.low, at.high);
        await letGoOfBoth(`${where}, both lifted`);
        await chord(`${where}, before the pads are out`, at.low, at.high);
        await tap(at.deck);
        await expectSilent(probe, `${where}, the pads brought out under the chord`);
        await letGoOfBoth(`${where}, both lifted from where the keys were`);
        if (at.lowOut) {
          await chord(`${where}, the pads out`, at.lowOut, at.highOut);
          await letGoOfBoth(`${where}, both lifted, the pads out`);
        } else {
          await expectAHeardAt(probe, LEAD_A, `${where}, a letter with the keys away`);
        }
        await tap(at.deck);
        await chord(`${where}, before More`, at.low, at.high);
        await tap(at.more);
        await expectSilent(probe, `${where}, the More panel opened over the keys`);
        await letGoOfBoth(`${where}, both lifted from the panel`);
        await tap(at.more);
        await chord(`${where}, before the screen turns`, at.low, at.high);
        await probe.page.setViewportSize({ width: size.height, height: size.width });
        await expectSilent(probe, `${where}, turned under the chord`);
        await letGoOfBoth(`${where}, both lifted, turned`);
        if (index === forms.length - 1) await expectAHeardAt(probe, LEAD_A, "a letter at the end");
      }
    },
  },

  "keyboard-walk": {
    title: "every stop of the view walked both ways: each named, no two alike, each reached again on the way back",
    fixture: "keyboard",
    deadlineSeconds: 240,
    async run(probe) {
      await intoTheKeyboard(probe);
      const stops = [new Map(), new Map()];
      let way = 0;
      let inTheView = false;
      await walkEveryStop(probe, "the Keyboard", (state) => {
        const text = plain(state.current);
        const name = text.split(/, (?:button|slider|spin button|toggle button|combo box|check box|text field|switch)\b/)[0];
        probe.check(name !== "" && !/^(button|slider|spin button|combo box|check box|text field|switch)\b/.test(name), `a stop has no name: ${JSON.stringify(text)}`);
        if (way === 0 && name === LETTERS) inTheView = true;
        if (way === 1 && !inTheView) return;
        if (inTheView) {
          probe.check(!stops[way].has(name) || way === 1, `two stops of the Keyboard are named ${JSON.stringify(name)}`);
          stops[way].set(name, text);
        }
        if (way === 1 && name === LETTERS) inTheView = false;
        if (state.edge === "last") way = 1;
      });
      const [there, back] = stops.map((walked) => [...walked.keys()]);
      probe.log(`    ${there.length} stops in the Keyboard:\n      ${[...stops[0].values()].map((text) => text.slice(0, 140)).join("\n      ")}`);
      for (const name of [LETTERS, "Octave down", "Octave up", "Velocity", "Sustain", "All notes off", "Pitch bend", "Center pitch bend", "Center XY 1", "Center XY 2", "Performance knob", "Center performance knob"]) {
        probe.check(there.includes(name), `the walk never reached ${name}`);
      }
      const missed = there.filter((name) => !back.includes(name));
      probe.check(missed.length === 0, `the walk back missed ${JSON.stringify(missed)}`);
    },
  },

  "keyboard-loaded-patch": {
    title: "a patch with a sample given through Load files… to the track in hand is read and heard at its sample's pitch, and a letter let go ends it",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await loadThePatch(probe, "fifth.json", samplePatch("A fifth above"));
      await untilStanding(probe, "ready");
      await expectAHeardAt(probe, LEAD_A + 7, "A on the loaded patch");
      await expectSilent(probe, "A let go on the loaded patch");
    },
  },

  "keyboard-loaded-track-changed-while-read": {
    title: "the track changed while its loaded patch is read: the read's late end changes nothing, and the track in hand plays",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      await holdTheRead(probe);
      await loadThePatch(probe, "late.json", samplePatch("Read late"));
      await strike(probe, "a");
      await letGo(probe, "a");
      await untilSaid(probe, LOADING, "a letter struck while the patch is read", 2000);
      await chooseTheTrack(probe, LOW_TRACK);
      await untilStanding(probe, "ready");
      await onThePage(probe, () => window.midiEvilReleaseTheRead());
      await probe.settle(300);
      await expectAHeardAt(probe, LOW_A, "A after the read ended late");
    },
  },

  "keyboard-loaded-too-large": {
    title: "a loaded patch a byte over the most the view reads is not read: it says why, plays nothing, and another track plays",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      const since = await pageNow(probe);
      const loaded = await loadThePatch(probe, "too-large.json", samplePatch("Too large", { padTo: LIVE_PATCH_LIMIT_BYTES + 1 }));
      await untilSaid(probe, TOO_LARGE, "a loaded patch over the limit", 3000, loaded);
      await expectASilent(probe, "A on a patch over the limit");
      const reads = await longestFrame(probe, since);
      probe.log(`    the longest frame was ${Math.round(reads)} ms`);
      await chooseTheTrack(probe, LOW_TRACK);
      await untilStanding(probe, "ready");
      await expectAHeardAt(probe, LOW_A, "A on another track");
    },
  },

  "keyboard-loaded-too-long-for-its-notes": {
    title: "a loaded patch small enough to read, whose copies for the notes at once would take more memory than the live sound has: it says so and plays nothing, the live sound goes on, and another track plays",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      const text = samplePatch("Long name", { sampleName: "N".repeat(LIVE_NUMBERS_LIMIT_BYTES - 200000) });
      probe.check(text.length <= LIVE_NUMBERS_LIMIT_BYTES, `the patch is ${text.length} bytes, over what the view reads`);
      const loaded = await loadThePatch(probe, "long-name.json", text);
      await untilSaid(probe, NO_ROOM, "a loaded patch with no room for its notes", 10000, loaded);
      await expectASilent(probe, "A on a patch with no room for its notes");
      await chooseTheTrack(probe, LOW_TRACK);
      await untilStanding(probe, "ready");
      await expectAHeardAt(probe, LOW_A, "A on another track");
    },
  },

  "keyboard-loaded-with-many-samples": {
    title: "a loaded patch near the most the view reads, of two hundred and fifty-six samples that differ in their last value alone, is heard, and no frame of the page is held longer than half a second",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      const text = patchOfManySamples();
      probe.check(text.length <= LIVE_NUMBERS_LIMIT_BYTES, `the patch is ${text.length} bytes, over what the view reads`);
      const since = await pageNow(probe);
      await loadThePatch(probe, "many-samples.json", text);
      await untilStanding(probe, "ready", 20000);
      const longest = await longestFrame(probe, since);
      probe.log(`    ${text.length} bytes; the longest frame was ${Math.round(longest)} ms`);
      probe.check(longest <= PARSE_BOUND_MILLISECONDS, `a frame took ${Math.round(longest)} ms, over ${PARSE_BOUND_MILLISECONDS}`);
      await expectAHeardAt(probe, LEAD_A, "A on the patch of many samples");
    },
  },

  "keyboard-loaded-at-the-limit": {
    title: "a loaded patch as large as the view reads, all of it samples, written as numbers and then as text, is heard, and no frame of the page is held longer than half a second",
    fixture: "keyboard",
    async run(probe) {
      await intoTheKeyboard(probe);
      for (const [name, text] of [
        ["numbers-at-the-limit.json", patchOfBytes(LIVE_NUMBERS_LIMIT_BYTES)],
        ["at-the-limit.json", patchOfText(LIVE_PATCH_LIMIT_BYTES)],
      ]) {
        const since = await pageNow(probe);
        await loadThePatch(probe, name, text);
        await untilStanding(probe, "ready", 20000);
        const longest = await longestFrame(probe, since);
        probe.log(`    ${name}: the longest frame was ${Math.round(longest)} ms`);
        probe.check(longest <= PARSE_BOUND_MILLISECONDS, `${name}: a frame took ${Math.round(longest)} ms, over ${PARSE_BOUND_MILLISECONDS}`);
        await expectAHeardAt(probe, LEAD_A + 7, `A on ${name}`);
      }
    },
  },
};

// A sine that is heard, beside the most samples a patch may hold: a stereo one for every key.
function patchOfManySamples() {
  const oscillator = { start_frequency_hz: 440, end_frequency_hz: 440, amplitude: 0.5, detune_cents: 0, pulse_width: 0.5 };
  const sampleRate = { sample_rate: 48000, root_frequency_hz: 440 };
  const alike = Array.from({ length: 15000 }, () => 0);
  const endingIn = (last) => [...alike, last / 1000];
  return JSON.stringify({
    name: "Many samples",
    sample_rate: 48000,
    oscillators: [
      { ...oscillator, waveform: "sine" },
      {
        ...oscillator,
        waveform: "sample",
        amplitude: 0.01,
        sample_zones: Array.from({ length: 128 }, (_, key) => ({
          low_key: key,
          high_key: key,
          sample: { name: "", samples: endingIn(2 * key + 1), right_samples: endingIn(2 * key + 2), ...sampleRate },
        })),
      },
    ],
    envelope: { attack_seconds: 0.01, decay_seconds: 0.05, sustain_level: 0.8, release_seconds: 0.1 },
  });
}

// A sampled patch whose text is exactly `bytes`: as many samples as it can hold, then spaces.
function patchOfBytes(bytes) {
  const sizes = [1, 2].map((seconds) => samplePatch("At the limit", { seconds, shortest: true }).length);
  const aSecond = sizes[1] - sizes[0];
  let seconds = Math.floor(((bytes - sizes[0]) / aSecond + 1) * 100) / 100;
  let text = samplePatch("At the limit", { seconds, shortest: true });
  while (text.length > bytes) {
    seconds -= 0.05;
    text = samplePatch("At the limit", { seconds, shortest: true });
  }
  return `${text.slice(0, -1)}${" ".repeat(bytes - text.length)}}`;
}

// A stereo patch as the workstation writes it, its samples as text, of `bytes` and no more.
function patchOfText(bytes) {
  const { oscillators, ...patch } = JSON.parse(samplePatch("At the limit"));
  const [period] = [oscillators[0].sample.samples];
  const frames = Math.floor(((bytes - 2000) / 2) * (3 / 4) / 4 / period.length) * period.length;
  const channel = (level) => Buffer.from(Float32Array.from({ length: frames }, (_, frame) => level * period[frame % period.length]).buffer).toString("base64");
  oscillators[0].sample = { ...oscillators[0].sample, samples: 0, right_samples: 1, sample_rate: 192000, root_frequency_hz: 1760 };
  const text = JSON.stringify({ ...patch, oscillators, audio: [channel(1), channel(0.5)] });
  return `${text.slice(0, -1)}${" ".repeat(bytes - text.length)}}`;
}
