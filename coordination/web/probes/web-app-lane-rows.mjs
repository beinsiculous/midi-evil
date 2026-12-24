// The automation lanes in the browser: the native gate's lane rows, and what only the browser can
// show of them. Each row opens its fixture on the gate's bundle, shows the panel with the side
// panel's Automation button, and reaches the lane by the browser's region chord or by Tab. Every
// row waits on what the page says, never on time alone. The twenty-thousand-point lane is made by
// the gate's bundle from `?generate=lane-points-20000`, a pitch bend every 120 ticks, so nothing
// of its size is checked in.

import { FRAME_BOUND_MILLISECONDS, logFramesOver, longestFrame } from "./web-app-playing-rows.mjs";
import { hold, showTheLanes, step } from "./web-app-matrix-rows.mjs";
import { closeTheList, escapeThenChoose, plain } from "./web-app-rows.mjs";

const PITCH_BEND = "Automation lane, Pitch bend";
const CHANNEL_GAIN = "Mixer automation lane, Channel gain";
const GENERATED = "lane-points-20000";

// The pitch-bend lane, reached from the roll by the region chord, on its count of points.
async function intoTheLane(probe, project, points) {
  await showTheLanes(probe, project, 1);
  return step(probe, "Alt+PageDown", `${PITCH_BEND}, ${points}`);
}

// A button under the lane, reached by Tab or Shift+Tab and pressed with Enter: what it said, and
// the focus still on it, by what the page says and by the focused element's description.
async function pressTheButton(probe, chord, name, said) {
  await probe.pressUntil(chord, `${name}, button`);
  const pressed = await probe.press("Enter", `Enter on ${name}`);
  probe.expectWrites(pressed, [said], name);
  probe.check(plain(pressed.current).startsWith(`${name}, button`), `after ${name} the current element says ${pressed.current}`);
  await probe.expectFocus(`${name}, button`);
  return pressed;
}

// A list the lane's controls open, reached by Shift+Tab from the lane and opened with Enter: the
// first Tab into it is one of its items; then the item wanted, chosen with Enter, which
// closes the list and gives the focus back to its combo box.
async function chooseFromTheList(probe, list, item) {
  await probe.pressUntil("Shift+Tab", `${list}, combo box`, 12);
  const opened = await probe.press("Enter", `Enter on ${list}`);
  probe.check(plain(opened.current).includes("menu open"), `${list} does not say it is open: ${opened.current}`);
  const entered = await probe.press("Tab", `Tab into the open ${list}`);
  probe.check(plain(entered.current).includes(", toggle button"), `the first stop in the open ${list} is ${JSON.stringify(entered.current)}, not one of its items`);
  if (!plain(entered.current).startsWith(`${item}, toggle button`)) await probe.pressUntil("Tab", `${item}, toggle button`, 20);
  const chosen = await probe.press("Enter", `Enter on ${item}`);
  probe.check(plain(chosen.current).startsWith(`${list}, combo box, ${item}`), `after choosing ${item} the current element says ${chosen.current}, not the closed ${list}`);
  await probe.expectFocus(`${list}, combo box, ${item}`);
  return chosen;
}

// Every frame from `from` to `to`, as the audio tap's frame recorder timed them: how many, the
// middle one and the one the slowest twentieth starts at, in milliseconds.
async function framesBetween(probe, from, to) {
  const frames = await probe.page.evaluate(([since, until]) => window.midiEvilAudio.framesOver(0, since, until), [from, to]);
  const durations = frames.map((frame) => Math.max(frame.ran, frame.stamped)).sort((first, second) => first - second);
  const at = (fraction) => durations[Math.min(durations.length - 1, Math.floor(durations.length * fraction))] ?? 0;
  return { count: durations.length, middle: at(0.5), slowestTwentieth: at(0.95) };
}

export const LANE_ROWS = {
  "lane-reach-by-tab": {
    title: "The pitch-bend lane reached by Tab from the roll; Right, End and Home, and the edges of both; Escape clears the cursor, and again leaves the lane",
    fixture: "lanes",
    async run(probe) {
      await showTheLanes(probe, "Lanes", 1);
      const lane = await probe.pressUntil("Tab", `${PITCH_BEND}, 3 points`);
      probe.check(plain(lane.current).includes("Tab leaves the lane"), `the lane reached by Tab does not say how to leave it: ${lane.current}`);
      await probe.expectFocus(`${PITCH_BEND}, 3 points`);
      await step(probe, "ArrowRight", `${PITCH_BEND}, point 1 of 3, bar 1 beat 1, bend 0`);
      await step(probe, "End", `${PITCH_BEND}, point 3 of 3, bar 1 beat 3, bend -1024`);
      await step(probe, "End", `${PITCH_BEND}, point 3 of 3, bar 1 beat 3, bend -1024`, ["Nothing after this one."]);
      await step(probe, "Home", `${PITCH_BEND}, point 1 of 3, bar 1 beat 1, bend 0`);
      await step(probe, "Home", `${PITCH_BEND}, point 1 of 3, bar 1 beat 1, bend 0`, ["Nothing before this one."]);
      await step(probe, "Escape", `${PITCH_BEND}, 3 points`, ["No point selected."]);
      const left = await step(probe, "Escape", "Nothing in the editor has focus");
      probe.check(!plain(left.current).includes("Automation lane"), `the second Escape stayed on the lane: ${left.current}`);
    },
  },

  "lane-buttons-without-chords": {
    title: "The buttons under the lane, pressed with no chord of the lane's: a refused Delete point says why; Next point, Point later, Add point and Delete point each say the point they leave, its place, time and value, and the focus stays on the button",
    fixture: "lanes",
    async run(probe) {
      await showTheLanes(probe, "Lanes", 1);
      await pressTheButton(probe, "Tab", "Delete point", "Select a point first.");
      await pressTheButton(probe, "Shift+Tab", "Next point", "Point 1 of 3, bar 1 beat 1, bend 0");
      await pressTheButton(probe, "Tab", "Point later", "Point 1 of 3, bar 1 beat 1.25, bend 0");
      await pressTheButton(probe, "Tab", "Add point", "Added. Point 2 of 4, bar 1 beat 1.5, bend 0");
      await pressTheButton(probe, "Tab", "Delete point", "Removed. Point 2 of 3, bar 1 beat 2, bend 1024");
    },
  },

  "lane-pitch-bend-edits": {
    title: "The pitch-bend lane, by its keys: add, move in value and in time, and delete, each heard; Control+Left at the start says it cannot",
    fixture: "lanes",
    async run(probe) {
      await intoTheLane(probe, "Lanes", "3 points");
      await step(probe, "ArrowRight", `${PITCH_BEND}, point 1 of 3, bar 1 beat 1, bend 0`);
      await step(probe, "Control+ArrowLeft", `${PITCH_BEND}, point 1 of 3, bar 1 beat 1, bend 0`, ["Cannot move earlier."]);
      await step(probe, "Enter", `${PITCH_BEND}, point 2 of 4, bar 1 beat 1.25, bend 0`, ["Added."]);
      await step(probe, "ArrowUp", `${PITCH_BEND}, point 2 of 4, bar 1 beat 1.25, bend 128`, [`${PITCH_BEND}, point 2 of 4, bar 1 beat 1.25, bend 128`]);
      await step(probe, "Shift+ArrowUp", `${PITCH_BEND}, point 2 of 4, bar 1 beat 1.25, bend 1152`, ["bend 1152"]);
      await step(probe, "ArrowDown", `${PITCH_BEND}, point 2 of 4, bar 1 beat 1.25, bend 1024`, ["bend 1024"]);
      await step(probe, "Control+ArrowRight", `${PITCH_BEND}, point 2 of 4, bar 1 beat 1.5, bend 1024`, ["bar 1 beat 1.5"]);
      await step(probe, "Delete", `${PITCH_BEND}, point 2 of 3, bar 1 beat 2, bend 1024`, ["Removed."]);
    },
  },

  "lane-mixer-edits": {
    title: "The mixer lane, chosen from the lane kinds by keys: add, move in value and in time, and delete, each heard",
    fixture: "lanes",
    async run(probe) {
      await intoTheLane(probe, "Lanes", "3 points");
      await chooseFromTheList(probe, "Automation lane kind", "Mixer (native)");
      await probe.pressUntil("Alt+PageDown", `${CHANNEL_GAIN}, 1 point`);
      await step(probe, "ArrowRight", `${CHANNEL_GAIN}, point 1 of 1, bar 1 beat 1, value 0.5`);
      await step(probe, "ArrowUp", `${CHANNEL_GAIN}, point 1 of 1, bar 1 beat 1, value 0.51`, ["value 0.51"]);
      await step(probe, "Shift+ArrowUp", `${CHANNEL_GAIN}, point 1 of 1, bar 1 beat 1, value 0.61`, ["value 0.61"]);
      await step(probe, "Enter", `${CHANNEL_GAIN}, point 2 of 2, bar 1 beat 1.25, value 0.61`, ["Added."]);
      await step(probe, "Control+ArrowRight", `${CHANNEL_GAIN}, point 2 of 2, bar 1 beat 1.5, value 0.61`, ["bar 1 beat 1.5"]);
      await step(probe, "ArrowDown", `${CHANNEL_GAIN}, point 2 of 2, bar 1 beat 1.5, value 0.6`, ["value 0.6"]);
      await step(probe, "Delete", `${CHANNEL_GAIN}, point 1 of 1, bar 1 beat 1, value 0.61`, ["Removed."]);
    },
  },

  "lane-lists-closed-by-escape-and-by-keys": {
    title: "Each list the lane's controls open — the lane kinds, the controllers, the ramp grids and the mixer parameters — closed by Escape and by a choice made with Enter: the list closes and the focus is back on its combo box, which reads what was chosen",
    fixture: "lanes",
    async run(probe) {
      await intoTheLane(probe, "Lanes", "3 points");
      await probe.pressUntil("Shift+Tab", "Automation lane kind, combo box", 12);
      await escapeThenChoose(probe, "Automation lane kind", "Controller (CC/RPN)", "Controller (CC/RPN)");
      await probe.pressUntil("Tab", "Controller, combo box", 4);
      await escapeThenChoose(probe, "Controller", "CC 11 · Expression · rendered", "Expression · rendered");
      await probe.pressUntil("Tab", "Ramp grid, combo box", 4);
      await escapeThenChoose(probe, "Ramp grid", "1/8", "1/8");
      await probe.pressUntil("Shift+Tab", "Automation lane kind, combo box", 6);
      await closeTheList(probe, "Automation lane kind", "Mixer (native)", "Enter");
      await probe.pressUntil("Tab", "Mixer parameter, combo box", 4);
      await escapeThenChoose(probe, "Mixer parameter", "Channel pan", "Channel pan");
    },
  },

  "lane-undo": {
    title: "Undo after a lane edit: a delete undone puts the point and the cursor back and says so; an add made with no point selected, undone, says the selection was reset",
    fixture: "lanes",
    async run(probe) {
      await intoTheLane(probe, "Lanes", "3 points");
      await step(probe, "ArrowRight", `${PITCH_BEND}, point 1 of 3`);
      await step(probe, "ArrowRight", `${PITCH_BEND}, point 2 of 3, bar 1 beat 2, bend 1024`);
      await step(probe, "Delete", `${PITCH_BEND}, point 2 of 2, bar 1 beat 3, bend -1024`, ["Removed."]);
      await step(probe, "Control+z", `${PITCH_BEND}, point 2 of 3, bar 1 beat 2, bend 1024`, ["Undid the last edit."]);
      await step(probe, "Escape", `${PITCH_BEND}, 3 points`, ["No point selected."]);
      await step(probe, "Enter", `${PITCH_BEND}, point 2 of 4, bar 1 beat 1.25, bend 0`, ["Added."]);
      await step(probe, "Control+z", `${PITCH_BEND}, 3 points`, ["The selection was reset."]);
    },
  },

  "lane-hold-right": {
    title: "Right held across thirty points of the twenty-thousand-point lane: nothing said while it is held, and one name at rest",
    query: `generate=${GENERATED}`,
    async run(probe) {
      await intoTheLane(probe, GENERATED, "20000 points");
      await step(probe, "ArrowRight", `${PITCH_BEND}, point 1 of 20000, bar 1 beat 1, bend 0`);
      const right = await hold(probe, "ArrowRight", 30);
      const resting = `${PITCH_BEND}, point 32 of 20000, bar 2 beat 4.75, bend 0`;
      probe.check(plain(right.rested.current).startsWith(resting), `Right held rests at ${right.rested.current}`);
      probe.expectWrites(right.rested, [resting], "Right released");
    },
  },

  "lane-held-nudge-timed": {
    title: "Up held on a point of the twenty-thousand-point lane, timed from the press to the release: the frame the slowest twentieth starts at within the page's frame bound, and the longest within twice it, both printed; one name at rest. The longest alone is not judged against the bound: one late frame in a headless Firefox that draws at thirty a second is its scheduler's, not the lane's",
    query: `generate=${GENERATED}`,
    async run(probe) {
      await intoTheLane(probe, GENERATED, "20000 points");
      await step(probe, "ArrowRight", `${PITCH_BEND}, point 1 of 20000, bar 1 beat 1, bend 0`);
      const pressedAt = await probe.page.evaluate(() => performance.now());
      const up = await hold(probe, "ArrowUp", 20);
      const resting = `${PITCH_BEND}, point 1 of 20000, bar 1 beat 1, bend 2688`;
      probe.check(plain(up.rested.current).startsWith(resting), `Up held rests at ${up.rested.current}`);
      probe.expectWrites(up.rested, [resting], "Up released");
      const frames = await framesBetween(probe, pressedAt, up.releasedAt);
      const longest = await longestFrame(probe, pressedAt, up.releasedAt);
      const longestBound = FRAME_BOUND_MILLISECONDS * 2;
      probe.log(`    the held nudge on 20,000 points, from the press to the release: ${frames.count} frames; the middle ${Math.round(frames.middle)} ms; the slowest twentieth from ${Math.round(frames.slowestTwentieth)} ms, bound ${FRAME_BOUND_MILLISECONDS} ms; the longest ${Math.round(longest)} ms, bound ${longestBound} ms`);
      await logFramesOver(probe, pressedAt, up.releasedAt);
      probe.check(frames.slowestTwentieth <= FRAME_BOUND_MILLISECONDS, `the slowest twentieth of the held nudge's frames on 20,000 points starts at ${Math.round(frames.slowestTwentieth)} ms, over ${FRAME_BOUND_MILLISECONDS}`);
      probe.check(longest <= longestBound, `a frame of the held nudge on 20,000 points took ${Math.round(longest)} ms, over ${longestBound}`);
    },
  },
};
