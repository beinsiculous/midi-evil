// The Mixer view in the browser: the native gate's Mixer rows on their fixture, mixer.evil, and
// what only the browser can show of them — each value heard with its unit, a refused control that
// is still a stop and says why, the last render's levels, and the bars that move while the song
// plays, held against what the audio tap hears. The
// fixture has two tracks named Lead and one named Master, so every strip's controls say their
// channel; the first Lead's instrument holds two Delays and a Bitcrush, which its track automates.
// Every row but the bars' waits on what the page says, never on time alone.

import { hold, pressByTab, expectFixture, step } from "./web-app-matrix-rows.mjs";
import { FRAME_BOUND_MILLISECONDS, longestFrame, playAndHear } from "./web-app-playing-rows.mjs";
import { closeTheList, escapeThenChoose, plain, walkEveryStop } from "./web-app-rows.mjs";

const LEAD = "Lead, channel 1";
const LEAD_GAIN = `${LEAD}, gain`;
const LEAD_LEVELS = `${LEAD}, levels`;
const NOTHING_PLAYED = "Nothing played yet.";

// The fixture, then the MIXER tab, and the region chord to the editor, which lands on the selected
// channel's name.
async function intoTheMixer(probe) {
  await expectFixture(probe, "Mixer", 3);
  return showTheMixer(probe);
}

async function showTheMixer(probe) {
  await pressByTab(probe, "MIXER, toggle button");
  return probe.pressUntil("Alt+PageDown", `${LEAD}, show inserts, toggle button`);
}

const toTheFader = (probe) => probe.pressUntil("Tab", `${LEAD_GAIN}, slider`);

// A button reached by `chord` and pressed with Enter: what it said, and the control then focused,
// by what the page says and by the focused element's description.
async function pressAndLandOn(probe, chord, name, said, landed) {
  await probe.pressUntil(chord, `${name}, `, 90);
  const pressed = await probe.press("Enter", `Enter on ${name}`);
  probe.expectWrites(pressed, [said], name);
  probe.check(plain(pressed.current).startsWith(landed), `after ${name} the current element says ${pressed.current}, not ${landed}`);
  await probe.expectFocus(landed);
  return pressed;
}

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

// The bars' own rows. Each strip paints two and the output two after them. A bar has risen once it
// is past three quarters of its widest, and fallen once it is under two fifths.
const RISEN = 0.75;
const FALLEN = 0.4;
const BARS_AGREE_SECONDS = 0.1;
// A bar's whole length, which is sixty decibels.
const BAR_WIDTH = 112;

const pageNow = (probe) => probe.page.evaluate(() => performance.now());

// PLAY pressed with Enter from the toolbar, so the Mixer stays shown; the page's clock just before.
async function playInTheMixer(probe, project, tracks) {
  await expectFixture(probe, project, tracks);
  await pressByTab(probe, "MIXER, toggle button");
  await probe.pressUntil("Shift+Tab", "PLAY, button", 90);
  const pressedAt = await pageNow(probe);
  await probe.press("Enter", "Enter on PLAY");
  return pressedAt;
}

// Every frame that painted bars since `since`: the page's clock, the audio's, each bar's width
// and the transport's phase.
function barsSince(probe, since) {
  return probe.page.evaluate((from) => window.midiEvilGateBars.filter(([paintedAt]) => paintedAt >= from), since);
}

// Waits until the tap has heard the song for `seconds`.
async function heardFor(probe, since, seconds) {
  const until = Date.now() + 30000;
  for (;;) {
    const heard = await probe.page.evaluate((from) => {
      const chunks = window.midiEvilAudio.chunks.filter((chunk) => chunk.arrivedAt >= from);
      const first = chunks.find((chunk) => chunk.peak > 0.01);
      return first ? (chunks.at(-1).frame - first.frame) / first.sampleRate : 0;
    }, since);
    if (heard >= seconds) return true;
    if (Date.now() > until) return probe.fail(`the tap heard ${heard.toFixed(2)} s of the song in 30 s, not ${seconds}`);
    await wait(100);
  }
}

// The times a series of [seconds, height] rises past RISEN of its highest and falls under FALLEN.
function turns(series) {
  const highest = series.reduce((most, [, height]) => Math.max(most, height), 0);
  const found = [];
  let risen = false;
  for (const [seconds, height] of series) {
    if (highest > 0 && !risen && height > RISEN * highest) found.push({ to: "rises", seconds });
    else if (risen && height < FALLEN * highest) found.push({ to: "falls", seconds });
    else continue;
    risen = !risen;
  }
  return found;
}

// What a bar would show of what the tap recorded: its loudest in every 64 frames, falling by the
// meters' own share between, as a width on their scale from sixty decibels down.
function barsHeard({ samples, sampleRate, firstFrame }) {
  const series = [];
  let level = 0;
  for (let start = 0; start + 64 <= samples.length; start += 64) {
    let loudest = 0;
    for (let sample = start; sample < start + 64; sample += 1) loudest = Math.max(loudest, Math.abs(samples[sample]));
    level = Math.max(loudest, level * 0.65);
    series.push([(firstFrame + start + 64) / sampleRate, level > 1e-6 ? Math.min(1, Math.max(0, 1 + Math.log10(level) / 3)) : 0]);
  }
  return series;
}

const told = (found) => found.map(({ to, seconds }) => `${to} at ${seconds.toFixed(3)}`).join(", ") || "never moves";

export const MIXER_ROWS = {
  "mixer-fader-keys": {
    title: "The region chord lands on the selected channel's name; its fader by every key it takes, each value heard with its unit, and nothing said past an end",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await probe.expectFocus(`${LEAD}, show inserts, toggle button`);
      const fader = await toTheFader(probe);
      probe.check(plain(fader.current).includes("50 percent"), `the fader reached by Tab says ${fader.current}`);
      for (const [chord, value] of [
        ["ArrowUp", 51], ["ArrowRight", 52], ["ArrowDown", 51], ["ArrowLeft", 50],
        ["PageUp", 60], ["PageDown", 50], ["Home", 0], ["End", 100],
      ]) {
        await step(probe, chord, `${LEAD_GAIN}, slider, ${value} percent`, [`${value} percent`]);
      }
      await step(probe, "ArrowUp", `${LEAD_GAIN}, slider, 100 percent`, []);
      await probe.expectFocus(LEAD_GAIN);
    },
  },

  "mixer-held-fader-is-one-edit": {
    title: "Right held on a fader: nothing said while it is held and one value at rest; one Control+Z takes the whole hold back",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await toTheFader(probe);
      const right = await hold(probe, "ArrowRight", 8);
      probe.check(plain(right.rested.current).startsWith(`${LEAD_GAIN}, slider, 59 percent`), `Right held rests at ${right.rested.current}`);
      probe.expectWrites(right.rested, ["59 percent"], "Right released");
      await step(probe, "Control+z", `${LEAD_GAIN}, slider, 50 percent`, ["Undid the last edit."]);
    },
  },

  "mixer-description-scrolls": {
    title: "Page Down and Page Up on a fader with the full description open scroll the description and leave the fader's value alone; closed again, they are the fader's",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await toTheFader(probe);
      const toggle = () => probe.page.evaluate(() => document.getElementById("midi-evil-whole-toggle").click());
      const scrolled = () => probe.page.evaluate(() => {
        const current = document.getElementById("midi-evil-current");
        return { top: current.scrollTop, over: current.scrollHeight - current.clientHeight, shown: current.clientHeight, says: current.textContent };
      });
      // Narrow, and shown a line at a time, so a short description has more to scroll to.
      await probe.page.evaluate(() => {
        Object.assign(document.getElementById("midi-evil-current").style, { minHeight: "0", maxHeight: "1.5em", maxWidth: "10em" });
      });
      await toggle();
      const open = await scrolled();
      probe.check(open.over > 1, `the description has nothing to scroll: ${JSON.stringify(open)}`);
      await step(probe, "PageDown", `${LEAD_GAIN}, slider, 50 percent`, []);
      probe.check((await scrolled()).top > 0, "Page Down did not scroll the description");
      await step(probe, "PageUp", `${LEAD_GAIN}, slider, 50 percent`, []);
      probe.check((await scrolled()).top === 0, "Page Up did not scroll the description back");
      await toggle();
      await step(probe, "PageDown", `${LEAD_GAIN}, slider, 40 percent`, ["40 percent"]);
    },
  },

  "mixer-typed-percent": {
    title: "62 typed into a fader's field sets 62 percent",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await toTheFader(probe);
      await probe.pressUntil("Tab", `${LEAD_GAIN}, value`, 2);
      await probe.press("Control+a");
      await probe.type("62");
      await probe.press("Enter", "Enter, ending the edit");
      const fader = await probe.pressUntil("Shift+Tab", `${LEAD_GAIN}, slider`, 3);
      probe.check(plain(fader.current).includes("62 percent"), `after 62 typed the fader says ${fader.current}`);
    },
  },

  "mixer-mute-and-channels": {
    title: "Mute and unmute, and another channel chosen, each said, the focus staying where it was; the region chord then lands on the channel chosen",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await probe.pressUntil("Tab", `${LEAD}, mute`);
      await step(probe, "Space", `${LEAD}, mute`, ["Lead muted."]);
      await step(probe, "Space", `${LEAD}, mute`, ["Lead unmuted."]);
      await pressAndLandOn(probe, "Tab", "Lead, channel 2, show inserts", "Lead, channel 2 of 3. No inserts.", "Lead, channel 2, show inserts, toggle button");
      await probe.press("Alt+PageUp");
      await probe.pressUntil("Alt+PageDown", "Lead, channel 2, show inserts, toggle button", 1);
    },
  },

  "mixer-inserts": {
    title: "Inserts moved, added and removed: each said, the focus following the insert; a Move at an end and a fifth insert refused with a reason from a control that is still a stop",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await pressAndLandOn(probe, "Tab", "Move insert 1, Delay, earlier", "Already the first insert.", "Move insert 1, Delay, earlier, button");
      await pressAndLandOn(probe, "Tab", "Move insert 2, Delay, later", "Delay is now insert 3 of 3.", "Move insert 3, Delay, earlier, button");
      await probe.pressUntil("Tab", "Add insert, combo box", 40);
      const added = await closeTheList(probe, "Add insert", "Reverb", "Enter");
      probe.expectWrites(added, ["Added Reverb as insert 4 of 4."], "Reverb chosen");
      const refused = await probe.press("Enter", "Enter on the refused Add insert");
      probe.expectWrites(refused, ["All four insert slots are in use."], "a fifth insert");
      await probe.expectFocus("Add insert, combo box");
      await pressAndLandOn(probe, "Shift+Tab", "Remove insert 4, Reverb", "Removed insert 4, Reverb. 3 inserts left.", "Remove insert 3, Delay, button");
      await pressAndLandOn(probe, "Shift+Tab", "Remove insert 2, Bitcrush", "Removed insert 2, Bitcrush. 2 inserts left. Its automation stays and drives nothing.", "Remove insert 2, Delay, button");
      await step(probe, "Enter", "Remove insert 1, Delay, button", ["Removed insert 2, Delay. 1 insert left."]);
      await step(probe, "Enter", "Add insert, combo box", ["Removed insert 1, Delay. No inserts left."]);
      await step(probe, "Control+z", "Add insert, combo box", ["Undid the last edit."]);
    },
  },

  "mixer-walk": {
    title: "Every stop of the view walked both ways: each named, and no two alike; a fold says it is hidden and Tab walks past what it hides",
    fixture: "mixer",
    deadlineSeconds: 240,
    async run(probe) {
      await intoTheMixer(probe);
      await probe.pressUntil("Tab", "Insert 1, Delay, shown, button", 60);
      await step(probe, "Enter", "Insert 1, Delay, hidden, button");
      await step(probe, "Tab", "Insert 2, Delay, shown, button");
      await step(probe, "Shift+Tab", "Insert 1, Delay, hidden, button");
      await step(probe, "Enter", "Insert 1, Delay, shown, button");
      await probe.press("Alt+PageDown", "the region chord, round to the toolbar");
      const stops = new Map();
      let inTheMixer = false;
      let forwards = true;
      await walkEveryStop(probe, "the Mixer", (state) => {
        const text = plain(state.current);
        const name = text.split(/, (?:button|slider|spin button|toggle button|combo box|check box|text field|switch)\b/)[0];
        probe.check(name !== "" && !/^(button|slider|spin button|combo box|check box|text field)/.test(name), `a stop has no name: ${JSON.stringify(text)}`);
        if (name === `${LEAD}, show inserts`) inTheMixer = forwards;
        if (inTheMixer) {
          probe.check(!stops.has(name), `two stops of the Mixer are named ${JSON.stringify(name)}`);
          stops.set(name, text);
        }
        if (state.edge === "last") {
          inTheMixer = false;
          forwards = false;
        }
      });
      probe.log(`    ${stops.size} stops in the Mixer:\n      ${[...stops.values()].map((text) => text.slice(0, 110)).join("\n      ")}`);
      probe.check(stops.size > 60, `only ${stops.size} stops were found in the Mixer`);
    },
  },

  "mixer-lists": {
    title: "Each list of the view closed by Escape and by a choice: the list closes, the focus is back on it, and it reads what was chosen",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      await probe.pressUntil("Tab", "Sample rate, combo box", 60);
      await escapeThenChoose(probe, "Sample rate", "96000 Hz", "96000 Hz");
      probe.expectWrites(probe.last, ["Sample rate 96000 hertz."], "a sample rate chosen");
      await probe.pressUntil("Tab", "Insert 1, Delay, mode, combo box", 60);
      await escapeThenChoose(probe, "Insert 1, Delay, mode", "Ping-pong", "Ping-pong");
      await probe.pressUntil("Tab", "Send A effect, combo box", 60);
      await escapeThenChoose(probe, "Send A effect", "Reverb", "Reverb");
      probe.expectWrites(probe.last, ["Send A effect: Reverb."], "a send's effect chosen");
      await probe.pressUntil("Tab", "Send A, Reverb, room size, slider", 6);
    },
  },

  "mixer-levels": {
    title: "A levels button says nothing has played; after the song is heard and stopped it says the last render's peak, on focus and again when pressed",
    fixture: "mixer",
    async run(probe) {
      await intoTheMixer(probe);
      const before = await probe.pressUntil("Tab", LEAD_LEVELS);
      probe.check(plain(before.current).includes(NOTHING_PLAYED), `before Play the levels read ${before.current}`);
      probe.expectWrites(await probe.press("Enter", "Enter on the levels"), [NOTHING_PLAYED], "the levels pressed");
      await probe.pressUntil("Alt+PageDown", "Transport,");
      await pressByTab(probe, "SONG, toggle button");
      await probe.pressUntil("Alt+PageDown", "Song,");
      await playAndHear(probe, "Space, to play");
      await probe.press("Space", "Space, to stop");
      await showTheMixer(probe);
      const reading = /Peak −\d+\.\d decibels.*No clipping in the last render\./;
      const after = await probe.pressUntil("Tab", LEAD_LEVELS);
      probe.check(reading.test(plain(after.current)), `after Play the levels read ${after.current}`);
      const pressed = await probe.press("Enter", "Enter on the levels");
      probe.check(pressed.writes.length === 1 && reading.test(plain(pressed.writes[0])), `the levels pressed wrote ${JSON.stringify(pressed.writes)}`);
      const output = await probe.pressUntil("Tab", "Output levels", 60);
      probe.check(reading.test(plain(output.current)), `the output's levels read ${output.current}`);
    },
  },

  "mixer-bars-move": {
    title: "The song loud, silent and loud with the Mixer shown: the output's bars and each channel's rise, fall and rise again as it is heard, and nothing of it is said",
    query: "generate=loud-silent-loud",
    async run(probe) {
      const since = await playInTheMixer(probe, "loud-silent-loud", 2);
      if (!(await heardFor(probe, since, 4))) return;
      const frames = await barsSince(probe, since);
      const recording = await probe.page.evaluate((from) => window.midiEvilAudio.recording(from), since);
      probe.check(recording.contiguous, `the tap lost frames: ${JSON.stringify(recording.gaps)}`);
      const shown = barsHeard(recording);
      const heard = turns(shown).slice(0, 3);
      probe.log(`    heard: ${told(heard)}; ${frames.length} frames painted bars`);
      probe.check(heard.map(({ to }) => to).join() === "rises,falls,rises", `the song heard ${told(heard)}, and not loud, silent and loud`);
      const bars = frames[0]?.[2].length ?? 0;
      probe.check(bars === 6, `a frame painted ${bars} bars, not two for each of two channels and two for the output`);
      for (let bar = 0; bar < bars; bar += 1) {
        const name = bar < 4 ? `channel ${1 + Math.floor(bar / 2)}, bar ${1 + (bar % 2)}` : `the output, bar ${bar - 3}`;
        const painted = turns(frames.map(([, seconds, widths]) => [seconds, widths[bar]])).slice(0, 3);
        const apart = heard.map(({ to, seconds }, place) => (painted[place]?.to === to ? Math.abs(painted[place].seconds - seconds) : Infinity));
        probe.log(`    ${name}: ${told(painted)}`);
        probe.check(apart.every((gap) => gap <= BARS_AGREE_SECONDS), `${name} ${told(painted)}, where the song heard ${told(heard)}`);
      }
      const widest = Math.max(...frames.map(([, , widths]) => widths[4] ?? 0)) / BAR_WIDTH;
      const loudest = shown.reduce((most, [, height]) => Math.max(most, height), 0);
      probe.log(`    the output's bar at its widest: ${widest.toFixed(3)} of its length; the song heard: ${loudest.toFixed(3)}`);
      // The page paints some thirty times a second and can miss a note's sharpest moment, so the bar
      // may fall five decibels short of the loudest heard, and never passes it.
      probe.check(widest <= loudest + 0.02 && widest >= loudest - 0.08, `the output's bar was ${widest.toFixed(3)} full at its widest, where the song heard fills ${loudest.toFixed(3)}`);
      const { writes } = await probe.read();
      probe.check(!writes.some((write) => /decibel|level|peak/i.test(plain(write))), `the bars were announced: ${JSON.stringify(writes)}`);
    },
  },

  "mixer-bars-stop": {
    title: "Stop with the Mixer shown: every bar is empty in the first frame that is stopped and from then on",
    query: "generate=eight-sounding-tracks",
    async run(probe) {
      const since = await playInTheMixer(probe, "eight-sounding-tracks", 8);
      if (!(await heardFor(probe, since, 1))) return;
      const playing = await barsSince(probe, since);
      probe.check(playing.some(([, , widths]) => widths.every((width) => width > 0)), "no frame painted every bar while the song played");
      const pressedAt = await pageNow(probe);
      await probe.press("Enter", "Enter on STOP");
      await probe.settle(300);
      // A frame of its own, since a stopped Mixer has no reason to draw one.
      await probe.press("Tab", "Tab, after Stop");
      const after = await barsSince(probe, pressedAt);
      const stopped = after.slice(after.findIndex(([, , , phase]) => phase === "stopped"));
      probe.check(after.some(([, , , phase]) => phase === "stopped"), "no frame after Enter on STOP was stopped");
      probe.check(stopped.length > 0, "no frame was painted after Stop");
      const left = stopped.filter(([, , widths]) => widths.some((width) => width > 0));
      probe.check(left.length === 0, `after Stop ${left.length} of ${stopped.length} frames still painted a bar: ${JSON.stringify(left[0]?.[2])}`);
    },
  },

  "mixer-bars-cost": {
    title: "Eight channels playing with the Mixer shown: no frame is longer than the page's bound",
    query: "generate=eight-sounding-tracks",
    async run(probe) {
      const since = await playInTheMixer(probe, "eight-sounding-tracks", 8);
      if (!(await heardFor(probe, since, 1))) return;
      // Past the sound's first second, in which the worker that rendered it is ended.
      const from = (await pageNow(probe)) + 500;
      await wait(4500);
      const until = await pageNow(probe);
      const longest = await longestFrame(probe, from, until);
      const frames = (await barsSince(probe, from)).length;
      probe.log(`    ${frames} frames painted bars in ${((until - from) / 1000).toFixed(1)} s; the longest took ${Math.round(longest)} ms`);
      probe.check(frames > 60, `only ${frames} frames painted bars`);
      probe.check(longest <= FRAME_BOUND_MILLISECONDS, `a frame took ${Math.round(longest)} ms while the bars moved`);
    },
  },
};
