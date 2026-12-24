// The Mixer view in the browser: the native gate's Mixer rows on their fixture, mixer.evil, and
// what only the browser can show of them — each value heard with its unit, a refused control that
// is still a stop and says why, and the last render's levels in place of the live meters. The
// fixture has two tracks named Lead and one named Master, so every strip's controls say their
// channel; the first Lead's instrument holds two Delays and a Bitcrush, which its track automates.
// Every row waits on what the page says, never on time alone.

import { hold, pressByTab, expectFixture, step } from "./web-app-matrix-rows.mjs";
import { playAndHear } from "./web-app-playing-rows.mjs";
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
};
