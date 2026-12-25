// The Synth view in the browser: every stop of its pages, an edit heard from the keyboard under it,
// its commands, and its files and resampled sections, which the page keeps. Each row is judged by
// what the audio tap hears, by what the page says and by what the gate's bundle publishes of the
// live sound: how often the patch crossed to the worklet, and its samples. The fixture `synth` has a
// Lead, whose one note of two seconds is the song, a Low and a drum track; `long` lasts longer than
// a sample may. A file is given through Playwright's chooser and written to the origin's private
// file system, as in web-app-files-rows.mjs.

import { answerNo, answerYes, expectQuestion, made, nameTheNextPrivateFile, privateText, published } from "./web-app-files-rows.mjs";
import { chooseTheTrack, expectSilent, letGo, listen, strike, untilSaid } from "./web-app-keyboard-rows.mjs";
import { expectFixture, pressByTab } from "./web-app-matrix-rows.mjs";
import { tone } from "./web-app-pads-rows.mjs";
import { longestFrame } from "./web-app-playing-rows.mjs";
import { plain, walkEveryStop } from "./web-app-rows.mjs";

const HEARD = 0.01;
const READY_MILLISECONDS = 8000;
// The longest a frame may be held while a file is opened, loaded or saved.
const FILE_BOUND_MILLISECONDS = 500;

const TAB = "SYNTH, toggle button";
const VOICE_PAGE = "Voice and filter page, toggle button";
const SAMPLES_PAGE = "Samples page, toggle button";
const LETTERS = "Letter keys play notes";
const CUTOFF = "Filter cutoff, slider";
const COMPARE = "Compare, toggle button";
const RESET = "Reset, button";
const UNDO_RESET = "Undo reset, button";
const SAVE = "Save & assign…, button";
const LOAD = "Load a sample into Osc A, button";
const REPLACE = "Replace the sample of Osc A, button";
const RESAMPLE = "Resample section into Osc A, button";
const RECORD = "Record microphone into Osc A";
const COMPARING = "Comparing with the opened patch. Your edits are kept aside.";
const STOPPED_COMPARING = "Stopped comparing. Your edits are back.";
const SAVE_TO_KEEP = "Save & assign to keep it.";
const RESAMPLED = /^Resampled [\d.]+ seconds into oscillator A\. Save & assign to keep it\.$/;

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
const onThePage = (probe, steer, ...values) => probe.page.evaluate(steer, ...values);
const pageNow = (probe) => onThePage(probe, () => performance.now());

// How the keyboard's sound stands, and what of it has crossed to the worklet.
async function liveSound(probe) {
  const { liveSound: standing, liveSoundsSent, liveSoundSamplesSent } = await published(probe);
  return { standing, soundsSent: Number(liveSoundsSent), samplesSent: Number(liveSoundSamplesSent) };
}

async function untilReady(probe) {
  const until = Date.now() + READY_MILLISECONDS;
  let live = await liveSound(probe);
  while (live.standing !== "ready" && Date.now() < until) {
    await wait(50);
    live = await liveSound(probe);
  }
  return probe.check(live.standing === "ready", `the live sound is ${live.standing}, not ready, within ${READY_MILLISECONDS / 1000} s`);
}

async function intoTheSynth(probe, fixture = "synth", tracks = 3) {
  await expectFixture(probe, fixture, tracks);
  await pressByTab(probe, TAB);
  await untilReady(probe);
}

async function press(probe, name, key = "Enter") {
  await probe.pressUntil("Tab", name, 200);
  return (await probe.press(key, `${key} on ${name}`)).writes.map(plain);
}

async function command(probe, name, text, key = "Enter") {
  return untilSaid(probe, text, name, READY_MILLISECONDS, await press(probe, name, key));
}

async function commandWithFile(probe, name, path, text, milliseconds = READY_MILLISECONDS) {
  await probe.pressUntil("Tab", name, 200);
  const chooser = probe.page.waitForEvent("filechooser", { timeout: 10000 });
  const pressed = await probe.press("Enter", `Enter on ${name}`);
  await (await chooser).setFiles(path);
  return untilSaid(probe, text, `${name}, given a file`, milliseconds, pressed.writes);
}

// To New, Load patch…, Reset or Undo reset, which stand before Compare, in a menu of their own where
// the view is narrow.
async function toTheDocumentCommand(probe, name) {
  await probe.pressUntil("Tab", COMPARE, 200);
  const before = await probe.press("Shift+Tab", "Shift+Tab from Compare");
  if (plain(before.current).startsWith("Patch, button")) {
    await probe.press("Enter", "Enter on Patch");
    await probe.pressUntil("Tab", name, 20);
  } else if (!plain(before.current).startsWith(name)) {
    await probe.pressUntil("Shift+Tab", name, 10);
  }
}

async function documentCommand(probe, name, text) {
  await toTheDocumentCommand(probe, name);
  const pressed = await probe.press("Enter", `Enter on ${name}`);
  return untilSaid(probe, text, name, READY_MILLISECONDS, pressed.writes);
}

// Over a patch New has made, which is work not saved.
async function openThePatch(probe, path, text) {
  await toTheDocumentCommand(probe, "Load patch…, button");
  const asked = await probe.press("Enter", "Enter on Load patch…");
  await expectQuestion(probe, asked.writes, "Replace this patch and discard its unsaved changes?", "Load patch… over a new patch");
  const chooser = probe.page.waitForEvent("filechooser", { timeout: 10000 });
  const pressed = await answerYes(probe, "Load patch… over a new patch");
  await (await chooser).setFiles(path);
  return untilSaid(probe, text, "Load patch…, given a file", READY_MILLISECONDS, pressed.writes);
}

// The letter A struck, listened to and let go.
async function hearA(probe, label, pitches = []) {
  await probe.pressUntil("Tab", LETTERS, 200);
  await strike(probe, "a");
  const heard = await listen(probe, pitches);
  await letGo(probe, "a");
  probe.log(`    ${label}: heard at ${heard.strongest}, loudest ${heard.peak.toFixed(4)}, brightness ${heard.brightness.toFixed(4)}`);
  probe.check(heard.peak > HEARD, `${label}: the tap heard nothing (loudest ${heard.peak.toFixed(5)})`);
  return heard;
}

async function expectFramesWithin(probe, since, what) {
  const longest = await longestFrame(probe, since);
  probe.log(`    ${what}: the longest frame was ${Math.round(longest)} ms`);
  probe.check(longest <= FILE_BOUND_MILLISECONDS, `a frame took ${Math.round(longest)} ms while ${what}`);
}

// Holds what is posted to a worker from now until `releaseTheRender`, as a slow render does.
function holdTheRender(probe) {
  return onThePage(probe, () => {
    const post = Worker.prototype.postMessage;
    let waiting = [];
    Worker.prototype.postMessage = function (...message) {
      if (waiting) waiting.push(() => post.apply(this, message));
      else post.apply(this, message);
    };
    window.midiEvilReleaseTheRender = () => {
      const posts = waiting;
      waiting = null;
      for (const each of posts) each();
      Worker.prototype.postMessage = post;
      return posts.length;
    };
  });
}

const releaseTheRender = (probe) => onThePage(probe, () => window.midiEvilReleaseTheRender());

// The number a slider reads, which has the focus.
const valueOf = (text) => Number(plain(text).match(/, ([\d.]+) hertz/)?.[1]);

export const SYNTH_ROWS = {
  "synth-walk": {
    title: "every stop of the view's five pages walked both ways: each named, no two of a page alike, each reached again on the way back",
    fixture: "synth",
    deadlineSeconds: 900,
    async run(probe) {
      await intoTheSynth(probe);
      for (const [page, expected] of [
        [VOICE_PAGE, ["Save & assign…", "Compare", "Add oscillator", "Osc A waveform", "Osc A level", "Filter cutoff", "Amplitude envelope attack", "Voice glide"]],
        [SAMPLES_PAGE, ["Load a sample into Osc A", "Resample section into Osc A"]],
        ["Modulation page, toggle button", ["Add LFO"]],
        ["Insert effects page, toggle button", ["Delay"]],
        ["Performance page, toggle button", ["Add route"]],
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
            probe.check(!stops[way].has(name) || way === 1, `two stops of the Synth view are named ${JSON.stringify(name)}`);
            stops[way].set(name, text);
          }
          if (way === 1 && name === LETTERS) inTheView = false;
          if (state.edge === "last") way = 1;
        });
        const [there, back] = stops.map((walked) => [...walked.keys()]);
        probe.log(`    ${there.length} stops:\n      ${[...stops[0].values()].map((text) => text.slice(0, 140)).join("\n      ")}`);
        for (const name of [LETTERS, ...expected]) probe.check(there.includes(name), `${page}: the walk never reached ${name}`);
        const missed = there.filter((name) => !back.includes(name));
        probe.check(missed.length === 0, `${page}: the walk back missed ${JSON.stringify(missed)}`);
      }
    },
  },

  "synth-edit-is-heard": {
    title: "the filter's cutoff dragged down over a sampled patch is heard at the next note, and the drag sends the patch's fields and none of its samples",
    fixture: "synth",
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, SAMPLES_PAGE);
      await commandWithFile(probe, LOAD, made("tone.wav", tone("wav", 5, { hertz: 1760 })), "Loaded tone into oscillator A.");
      await untilReady(probe);
      const open = await hearA(probe, "A before the edit");
      await press(probe, VOICE_PAGE);
      await probe.pressUntil("Tab", CUTOFF, 200);
      const before = await liveSound(probe);
      // A key held repeats as a drag moves: a change at every frame.
      for (let change = 0; change < 40; change += 1) {
        await probe.page.keyboard.down("ArrowDown");
        await wait(30);
      }
      await probe.page.keyboard.up("ArrowDown");
      await probe.press("Home", "Home on the cutoff");
      const after = await liveSound(probe);
      probe.log(`    ${after.soundsSent - before.soundsSent} patches sent, with ${after.samplesSent - before.samplesSent} arrays of samples`);
      probe.check(after.soundsSent - before.soundsSent >= 5, `only ${after.soundsSent - before.soundsSent} changes were sent`);
      probe.check(after.samplesSent === before.samplesSent, `${after.samplesSent - before.samplesSent} arrays of samples crossed again`);
      await probe.pressUntil("Tab", LETTERS, 200);
      await strike(probe, "a");
      const closed = await listen(probe);
      await letGo(probe, "a");
      probe.log(`    A after it: loudest ${closed.peak.toFixed(4)}, brightness ${closed.brightness.toFixed(4)}`);
      probe.check(closed.peak < open.peak / 2 || closed.brightness < open.brightness / 1.5, `A is heard as loud and as bright after the edit: ${closed.peak.toFixed(4)} and ${closed.brightness.toFixed(4)}, ${open.peak.toFixed(4)} and ${open.brightness.toFixed(4)} before`);
    },
  },

  "synth-add-and-remove": {
    title: "an LFO added and removed says which and how many, the focus on what was added and then on what is left",
    fixture: "synth",
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, "Modulation page, toggle button");
      await command(probe, "Add LFO, button", "Added LFO 1. 1 LFO.");
      probe.check(plain(probe.last.current).startsWith("LFO 1"), `after adding it the focus is on ${probe.last.current}`);
      await command(probe, "Add LFO, button", "Added LFO 2. 2 LFOs.");
      await command(probe, "Remove LFO 2, button", "Removed LFO 2. 1 LFO left.");
      await command(probe, "Remove LFO 1, button", "Removed LFO 1. No LFOs left.");
      await probe.expectFocus("Add LFO, button");
    },
  },

  "synth-compare": {
    title: "Compare says the edits are kept aside, a slider then says how to edit and stays; pressed again the edits are back",
    fixture: "synth",
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, VOICE_PAGE);
      const opened = valueOf((await probe.pressUntil("Tab", CUTOFF, 200)).current);
      const edited = valueOf((await probe.press("Home", "Home on the cutoff")).current);
      probe.check(edited < opened, `the cutoff went from ${opened} to ${edited}`);
      await command(probe, COMPARE, COMPARING);
      const compared = valueOf((await probe.pressUntil("Tab", CUTOFF, 200)).current);
      probe.check(compared === opened, `compared, the cutoff is ${compared}, not ${opened} as opened`);
      const refused = await probe.press("ArrowUp", "Up on the cutoff while comparing");
      await untilSaid(probe, "Stop comparing to edit.", "an edit while comparing", 2000, refused.writes);
      await command(probe, COMPARE, STOPPED_COMPARING);
      const back = valueOf((await probe.pressUntil("Tab", CUTOFF, 200)).current);
      probe.check(back === edited, `after it the cutoff is ${back}, not ${edited} as edited`);
    },
  },

  "synth-reset-undo": {
    title: "Reset gives the patch back as it was opened and says how to take that back; Undo reset does",
    fixture: "synth",
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, VOICE_PAGE);
      const opened = valueOf((await probe.pressUntil("Tab", CUTOFF, 200)).current);
      const edited = valueOf((await probe.press("Home", "Home on the cutoff")).current);
      await documentCommand(probe, RESET, "to how it was opened. Undo reset takes that back.");
      const reset = valueOf((await probe.pressUntil("Tab", CUTOFF, 200)).current);
      probe.check(reset === opened, `after Reset the cutoff is ${reset}, not ${opened}`);
      await documentCommand(probe, UNDO_RESET, "Undid the reset. Your edits are back.");
      const back = valueOf((await probe.pressUntil("Tab", CUTOFF, 200)).current);
      probe.check(back === edited, `after Undo reset the cutoff is ${back}, not ${edited}`);
    },
  },

  "synth-samples": {
    title: "a WAV loaded into oscillator A and an AIFF into one of its key zones are heard; the longest sounds the browser takes hold no frame half a second, and one past what a draft may hold is refused with the figures",
    fixture: "synth",
    deadlineSeconds: 300,
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, SAMPLES_PAGE);
      await commandWithFile(probe, LOAD, made("tone.wav", tone("wav", 5, { channels: 2, unlike: true })), `Loaded tone into oscillator A. ${SAVE_TO_KEEP}`);
      await untilReady(probe);
      await hearA(probe, "A on the loaded WAV");
      await command(probe, "Add key zone, button", "Split the keyboard into zones 1 and 2");
      await commandWithFile(probe, "Load a sample into zone 1, button", made("bell.aiff", tone("aiff", 0.5)), `Loaded bell into zone 1. ${SAVE_TO_KEEP}`);
      await untilReady(probe);
      await hearA(probe, "A on the zone's AIFF");
      const long = [1, 2, 3].map((which) => made(`long-${which}.wav`, tone("wav", 30, { channels: 2, unlike: true, rate: 192000, hertz: 220 * which })));
      const since = await pageNow(probe);
      await commandWithFile(probe, "Load a sample into zone 1, button", long[0], "Loaded long-1 into zone 1.", 30000);
      await commandWithFile(probe, "Load a sample into zone 2, button", long[1], "Loaded long-2 into zone 2.", 30000);
      await untilReady(probe);
      await command(probe, "Add key zone, button", "3 zones.");
      const said = await commandWithFile(probe, "Load a sample into zone 3, button", long[2], "long-3.wav was not used: with it this draft would hold ", 30000);
      probe.check(said.some((write) => /^long-3\.wav was not used: with it this draft would hold [\d.]+ MiB of samples, and a draft here holds 96 MiB at the most\.$/.test(write)), `the sound past the limit said ${JSON.stringify(said)}`);
      await expectFramesWithin(probe, since, "two samples of 46 MiB each were loaded and a third refused");
      probe.log(`    the application's memory: ${(Number((await published(probe)).wasmMemory) / 1048576).toFixed(0)} MiB`);
      await hearA(probe, "A on the first long sound");
    },
  },

  "synth-open-and-save": {
    title: "a sample of thirty seconds in slices, saved, holds its audio once in the file and is its track's sound; opened again it is the same and is heard, with no frame over half a second",
    fixture: "synth",
    query: "save-to=private",
    deadlineSeconds: 300,
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, SAMPLES_PAGE);
      await commandWithFile(probe, LOAD, made("long.wav", tone("wav", 30, { channels: 2, unlike: true, rate: 96000 })), "Loaded long into oscillator A.", 30000);
      await command(probe, "Slice Osc A sample across keys, button", "Sliced Osc A sample into ");
      const since = await pageNow(probe);
      await nameTheNextPrivateFile(probe, "Lead.json");
      const saved = await untilSaid(probe, "Saved Lead.json and assigned it to Lead. The project names the sound and does not hold it: load it again with the project next time.", "the save", 30000, await press(probe, SAVE));
      probe.check(!saved.some((write) => write.includes("still unsaved")), `the save said ${JSON.stringify(saved)}`);
      await expectFramesWithin(probe, since, "the patch was saved");
      const text = await privateText(probe, "Lead.json");
      const patch = JSON.parse(text || "{}");
      const zones = patch.oscillators?.[0]?.sample_zones ?? [];
      probe.log(`    ${((text ?? "").length / 1048576).toFixed(1)} MiB, ${zones.length} zones, ${patch.audio?.length} channels of audio`);
      probe.check(zones.length > 1 && patch.audio?.length === 2, `the file has ${zones.length} zones and ${patch.audio?.length} channels of audio, not two`);
      await documentCommand(probe, "New, button", "New patch. Save & assign gives it to Lead.");
      const opening = await pageNow(probe);
      await openThePatch(probe, made("Lead.json", text ?? ""), "as a draft. Save & assign gives it to Lead.");
      await untilReady(probe);
      await expectFramesWithin(probe, opening, "the patch was opened");
      probe.log(`    the application's memory: ${(Number((await published(probe)).wasmMemory) / 1048576).toFixed(0)} MiB`);
      await hearA(probe, "A on the patch opened again");
      await press(probe, SAMPLES_PAGE);
      await probe.pressUntil("Tab", `Remove zone ${zones.length}, button`, 250);
    },
  },

  "synth-resample": {
    title: "the section resampled into oscillator A is heard from the letters, and its worker is ended",
    fixture: "synth",
    async run(probe) {
      await intoTheSynth(probe);
      // The song's E 5 sounds an octave down too, and is heard as far under itself as the C 3 struck
      // is under the sample's root: a G that none of the draft's own oscillators sounds.
      const G2 = 43;
      const before = await hearA(probe, "A before it", [G2]);
      await press(probe, SAMPLES_PAGE);
      const since = await pageNow(probe);
      const said = await untilSaid(probe, SAVE_TO_KEEP, "the section resampled", 30000, await press(probe, RESAMPLE));
      probe.check(said.includes("Resampling the section."), `the resample began with ${JSON.stringify(said)}`);
      probe.check(said.some((write) => RESAMPLED.test(write)), `the resample said ${JSON.stringify(said)}`);
      await expectFramesWithin(probe, since, "the section was resampled");
      const { heldSounds, liveWorkers } = await published(probe);
      probe.check(heldSounds === "0" && liveWorkers === "0", `after it the page holds ${heldSounds} sounds and ${liveWorkers} workers`);
      await untilReady(probe);
      const heard = await hearA(probe, "A on the section", [G2]);
      probe.log(`    its G beside the strongest: ${before.beside[0].toFixed(3)} before, ${heard.beside[0].toFixed(3)} after`);
      probe.check(before.beside[0] < 0.01 && heard.beside[0] > 0.04, `the section is not heard at its pitch: its G is ${heard.beside[0].toFixed(3)} beside the strongest, and was ${before.beside[0].toFixed(3)}`);
      await expectSilent(probe, "the letter let go");
      const replaces = await probe.pressUntil("Tab", REPLACE, 200);
      probe.check(plain(replaces.current).startsWith("Replace the sample of Osc A"), "oscillator A has no sample");
    },
  },

  "synth-resample-too-long": {
    title: "a song longer than a sample may be is refused with its length before anything is rendered",
    fixture: "long",
    async run(probe) {
      await intoTheSynth(probe, "long", 1);
      await press(probe, SAMPLES_PAGE);
      const said = await command(probe, RESAMPLE, "A sample holds 30. Set a loop end to take less.");
      probe.check(!said.some((write) => write.includes("Resampling")), `it began: ${JSON.stringify(said)}`);
      probe.check((await published(probe)).liveWorkers === "0", "a worker was started");
      await probe.pressUntil("Shift+Tab", LOAD, 200);
    },
  },

  "synth-resample-edited-meanwhile": {
    title: "a sound loaded into oscillator A while a section renders for it: the question, focus on No; No keeps the sound, Yes puts the section there",
    fixture: "synth",
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, SAMPLES_PAGE);
      const question = "Changed meanwhile. Oscillator A changed while the section rendered. Replace its sample?";
      for (const [load, reply] of [[LOAD, "No"], [REPLACE, "Yes"]]) {
        await holdTheRender(probe);
        await command(probe, RESAMPLE, "Resampling the section.");
        await commandWithFile(probe, load, made(`${reply}.wav`, tone("wav", 0.5)), `Loaded ${reply} into oscillator A.`);
        probe.check((await releaseTheRender(probe)) === 1, "the render was not the one held");
        const asked = await untilSaid(probe, question, "the section rendered over a loaded sound", 30000);
        await expectQuestion(probe, asked, question, "the section rendered over a loaded sound");
        const answered = reply === "No" ? await answerNo(probe, "the question") : await answerYes(probe, "the question again");
        await untilSaid(probe, reply === "No" ? "Kept oscillator A as it is. The section was not used." : "seconds into oscillator A.", reply, READY_MILLISECONDS, answered.writes);
      }
      await untilReady(probe);
      await hearA(probe, "A after Yes");
    },
  },

  "synth-no-microphone": {
    title: "the Samples page has no microphone, says how audio comes in without one, and the page's desktop-only list names it",
    fixture: "synth",
    deadlineSeconds: 240,
    async run(probe) {
      await intoTheSynth(probe);
      await press(probe, SAMPLES_PAGE);
      let resamples = false;
      await walkEveryStop(probe, SAMPLES_PAGE, (state) => {
        const text = plain(state.current);
        if (text.startsWith("Resample section into Osc A")) resamples = true;
        if (/microphone/i.test(text.split(",")[0])) probe.fail(`the walk reached ${text.split(",")[0]}, which the browser leaves out`);
      });
      probe.check(resamples, `the walk never reached ${RESAMPLE}`);
      const listed = await onThePage(probe, () => document.body.textContent.includes("Recording the microphone into a synth patch"));
      probe.check(listed, "the page's desktop-only list does not name the microphone");
    },
  },
};
