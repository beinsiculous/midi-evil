// The midi group: the MIDI input and a take in the browser, each row from a fixture of the gate's
// bundle. Every row but one plays the browser's MIDI with the stand-in of
// web-app-midi-stand-in.mjs, steered through `window.midiEvilMidi`, so every state of access, of
// the list and of an opening has a row in both browsers; the one row through the machine's own
// MIDI Through port is the real thing, and runs only while `midiThroughIsClear`. What the page
// says is read as the other groups read it: the current element and the live region's writes.
// web-app-probe.mjs runs them.

import { readFileSync } from "node:fs";

import { expectFixture } from "./web-app-matrix-rows.mjs";
import { expectSilence, logged, readTransport, setTransportBox, transportOf } from "./web-app-playing-rows.mjs";
import { counted, plain } from "./web-app-rows.mjs";

const NOT_ASKED = "Press Refresh MIDI inputs to look for a MIDI input.";
const UNSUPPORTED = "This browser has no MIDI input.";
const WAITING = "Waiting for the browser's permission for MIDI.";
const REFUSED = "The browser refused MIDI input; allow it in the browser's settings for this page.";
const NONE_FOUND = "No MIDI input found.";
const GONE = "The selected MIDI input is no longer available.";
const RECORDING_STARTED = "Recording the unique timeline with the independent recording clock.";
const WITHOUT_PREVIEW = "Recording with the independent clock; audio preview unavailable: ";
const TOO_MUCH = "Too much to play in the browser build yet.";
const NOT_RUNNING = "the browser is not playing the sound.";
export const KEYS = { id: "stand-in-keys", name: "Stand-in Keys" };
const PADS = { id: "stand-in-pads", name: "Stand-in Pads" };
// An answer from the browser is said within the application's next wake, a tenth of a second.
const ANSWER_MILLISECONDS = 1000;
// A take begins with its song, which is rendered in a worker first.
const TAKE_BEGINS_MILLISECONDS = 30000;
const TAKE_WAITS = "Rendering; the take begins when the song does.";

const wait = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

function midi(probe, steer, ...values) {
  return probe.page.evaluate(steer, ...values);
}

export const sentence = {
  inputs: (count) => `MIDI inputs: ${count}.`,
  recordingFrom: (name) => `Recording MIDI from ${name}`,
  recorded: (notes, controllers) => `Recorded ${counted(notes, "note")} and ${counted(controllers, "controller event")}; Undo removes the take.`,
};

// Frames and reads until a write holding `text` has arrived — among `already`, the writes the
// step before read, or within `milliseconds` more, pressing nothing; every write is returned.
async function waitForWrite(probe, text, milliseconds = ANSWER_MILLISECONDS, label = text, already = []) {
  const until = Date.now() + milliseconds;
  const writes = already.map(plain);
  if (writes.some((write) => write.includes(text))) return writes;
  while (Date.now() < until) {
    await probe.settle(20);
    writes.push(...(await probe.read()).writes.map(plain));
    if (writes.some((write) => write.includes(text))) return writes;
  }
  probe.fail(`${label}: nothing holding ${JSON.stringify(text)} was written within ${milliseconds} ms: ${JSON.stringify(writes)}`);
  return writes;
}

// Frames and reads for `milliseconds`, pressing nothing: every write.
async function writesFor(probe, milliseconds) {
  const until = Date.now() + milliseconds;
  const writes = [];
  while (Date.now() < until) {
    await probe.settle(20);
    writes.push(...(await probe.read()).writes.map(plain));
  }
  return writes;
}

// The fixture, and the stand-in's inputs added before anything is asked.
export async function start(probe, { project = "clean", tracks = 1, inputs = [], answer = "grant" } = {}) {
  await midi(probe, ([given, how]) => {
    window.midiEvilMidi.answer = how;
    for (const input of given) window.midiEvilMidi.addInput(input.id, input.name, input);
  }, [inputs, answer]);
  return expectFixture(probe, project, tracks);
}

async function refresh(probe, label = "Enter on Refresh MIDI inputs") {
  await probe.pressUntil("Tab", "Refresh MIDI inputs, button");
  return probe.press("Enter", label);
}

// Refresh, and the answer the stand-in gives at once.
export async function refreshAndHear(probe, answer) {
  const pressed = await refresh(probe);
  const writes = await waitForWrite(probe, answer, ANSWER_MILLISECONDS, "Refresh", pressed.writes);
  probe.check(writes[0] === WAITING, `Refresh first wrote ${JSON.stringify(writes[0])}, not that it waits`);
  return writes;
}

// An input as the open list names it: a device may be called as a view is.
const listed = (input) => `${input.name}, MIDI input, toggle button`;

// The port list opened by Enter, Tab to the input whose name begins `name`, and Enter on it;
// the list closes and focus is back on it.
async function choose(probe, name) {
  await probe.pressUntil("Tab", "MIDI input port, combo box");
  await probe.press("Enter", "Enter on the MIDI input port");
  await probe.pressUntil("Tab", name, 10);
  const chosen = await probe.press("Enter", `Enter on ${name}`);
  probe.check(plain(chosen.current).startsWith("MIDI input port, combo box"), `after choosing ${name} the current element says ${chosen.current}`);
  return chosen;
}

export async function chooseAndHearIt(probe, input) {
  const chosen = await choose(probe, listed(input));
  return waitForWrite(probe, sentence.recordingFrom(input.name), ANSWER_MILLISECONDS, `choosing ${input.name}`, chosen.writes);
}

// Record reached by Tab and pressed with Enter; `pressedAt` is when the Enter was sent. The take
// waits for its song, rendered in its worker, and the transport reads recording once it has begun
// — with the song, or at once without it; `begun` are the writes made until then.
export async function record(probe) {
  await probe.pressUntil("Tab", "Record, toggle button");
  const pressedAt = Date.now();
  const pressed = await probe.press("Enter", "Enter on Record");
  pressed.pressedAt = pressedAt;
  probe.check(plain(pressed.current).startsWith("Stop take, toggle button"), `after Record the button reads ${pressed.current}`);
  pressed.begun = [...pressed.writes.map(plain)];
  const until = Date.now() + TAKE_BEGINS_MILLISECONDS;
  while ((await transportPhase(probe)) !== "recording" && Date.now() < until) {
    await probe.settle(20);
    pressed.begun.push(...(await probe.read()).writes.map(plain));
  }
  probe.check((await transportPhase(probe)) === "recording", `the take never began within ${TAKE_BEGINS_MILLISECONDS / 1000} s`);
  return pressed;
}

// The transport's phase, as the gate's bundle publishes it.
function transportPhase(probe) {
  return probe.page.evaluate(() => document.getElementById("midi-evil-canvas").dataset.transportPhase);
}

export async function stopTake(probe) {
  await probe.pressUntil("Tab", "Stop take, toggle button");
  const stopped = await probe.press("Enter", "Enter on Stop take");
  return stopped.writes.map(plain);
}

export function sendNote(probe, input, pitch, on = true) {
  return midi(probe, ([id, bytes]) => window.midiEvilMidi.send(id, bytes), [input.id, on ? [0x90, pitch, 100] : [0x80, pitch, 0]]);
}

// A note sent from `input` and Stop take: the take holds it, and only it.
async function expectANoteInTheTake(probe, input, label) {
  await sendNote(probe, input, 72);
  await wait(250);
  await sendNote(probe, input, 72, false);
  await wait(100);
  const said = await stopTake(probe);
  probe.check(said.some((write) => write.includes(sentence.recorded(1, 0))), `${label}: Stop take said ${JSON.stringify(said)}, not that the take holds the one note sent`);
}

function listenerLog(probe, input) {
  return midi(probe, (id) => window.midiEvilMidi.listenerLog.filter((entry) => entry.id === id), input.id);
}

// The roll of the arranger's first track — entered from the arranger, unless it has focus
// already — walked from its first note to its last: each note's pitch, bar and beat, and length
// in beats, as the roll names it.
export async function notesInTheRoll(probe) {
  if (!plain(probe.last.current).startsWith("Piano roll")) {
    await probe.pressUntil("Alt+PageDown", "Song,");
    const opened = await probe.press("Enter", "Enter, into the roll");
    probe.check(plain(opened.current).startsWith("Piano roll"), `Enter in the arranger reached ${opened.current}`);
  }
  let state = await probe.press("Home", "Home, the first note");
  const notes = [];
  for (let count = 0; count < 20; count += 1) {
    const found = /^Piano roll, (.+?), bar (\d+) beat ([\d.]+), ([\d.]+) beats?, velocity (\d+)/.exec(plain(state.current));
    if (!found) break;
    const note = { pitch: found[1], bar: Number(found[2]), beat: Number(found[3]), beats: Number(found[4]) };
    if (notes.length && JSON.stringify(notes.at(-1)) === JSON.stringify(note)) break;
    notes.push(note);
    state = await probe.press("ArrowRight", "Right, the next note");
  }
  probe.log(`    the roll holds: ${JSON.stringify(notes)}`);
  return notes;
}

// Where a note starts, in seconds, at the clean fixture's 120 beats a minute in 4 4.
export function secondsOf(note) {
  return ((note.bar - 1) * 4 + note.beat - 1) * 0.5;
}

// I, as fast as the page answers it: the next write the key makes, waited for frame by frame.
async function transportNow(probe) {
  const before = await probe.page.evaluate(() => window.midiEvilGate.writes.length);
  await probe.page.keyboard.press("i");
  const handle = await probe.page.waitForFunction(
    (count) => window.midiEvilGate.writes.slice(count).find((write) => write.startsWith("Transport, ")) ?? null,
    before,
    { timeout: 5000, polling: "raf" },
  );
  return transportOf(await handle.jsonValue());
}

const LIMITS_ON_A_PORT = {
  // Chromium answers a request without system-exclusive only when both are granted.
  permissions: ["midi", "midi-sysex"],
  // Firefox answers itself, as if the person allowed it, with no prompt and no add-on.
  firefoxUserPrefs: { "midi.prompt.testing": true, "media.navigator.permission.disabled": true },
};

// A port whose opening resolves pending, as `opening` leaves it: not said to record, no
// listener, until the probe brings its device back; then said, listening, and recording.
async function anOpeningThatResolvesPending(probe) {
  await start(probe, { inputs: [{ ...KEYS, opening: "pending-listed" }] });
  await refreshAndHear(probe, sentence.inputs(1));
  const chosen = await choose(probe, listed(KEYS));
  const meanwhile = [...chosen.writes.map(plain), ...(await writesFor(probe, 1000))];
  probe.check(!meanwhile.some((write) => write.includes("Recording MIDI from")), `a pending port was said to record: ${JSON.stringify(meanwhile)}`);
  probe.check(!(await midi(probe, (id) => window.midiEvilMidi.listening(id), KEYS.id)), "a pending port has a listener");
  await midi(probe, (id) => window.midiEvilMidi.makeOpen(id), KEYS.id);
  await waitForWrite(probe, sentence.recordingFrom(KEYS.name), ANSWER_MILLISECONDS, "the port opening");
  probe.check(await midi(probe, (id) => window.midiEvilMidi.listening(id), KEYS.id), "the port that opened has no listener");
  await record(probe);
  await expectANoteInTheTake(probe, KEYS, "the port that opened late");
}

export const MIDI_ROWS = {
  "nothing-asked-before-refresh": {
    title: "nothing is asked before Refresh on a page that has been played and edited; the control's description is then the not-asked sentence; one Refresh asks once",
    fixture: "three-notes",
    async run(probe) {
      await start(probe, { project: "three-notes" });
      await probe.press("Space", "Space, to play");
      await wait(1500);
      await probe.press("Space", "Space, to stop");
      const roll = await probe.press("Enter", "Enter, into the roll");
      probe.check(plain(roll.current).startsWith("Piano roll"), `Enter reached ${roll.current}`);
      const edited = await probe.press("Enter", "Enter, a note added");
      probe.check(edited.unsaved, "the page was not edited");
      probe.check((await midi(probe, () => window.midiEvilMidi.requests)) === 0, "the page asked for MIDI before Refresh");
      const port = await probe.pressUntil("Tab", "MIDI input port, combo box");
      probe.check(plain(port.current).includes(NOT_ASKED), `the port list reads ${port.current}`);
      const button = await probe.pressUntil("Tab", "Refresh MIDI inputs, button");
      probe.check(plain(button.current).includes(NOT_ASKED), `Refresh reads ${button.current}`);
      await probe.expectFocus(NOT_ASKED);
      const pressed = await probe.press("Enter", "Enter on Refresh MIDI inputs");
      const writes = await waitForWrite(probe, NONE_FOUND, ANSWER_MILLISECONDS, "Refresh", pressed.writes);
      probe.check(writes[0] === WAITING, `Refresh first wrote ${JSON.stringify(writes)}`);
      const asked = await midi(probe, () => ({ requests: window.midiEvilMidi.requests, options: window.midiEvilMidi.requestOptions }));
      probe.check(asked.requests === 1, `one Refresh asked ${asked.requests} times`);
      probe.check(asked.options[0]?.sysex === false, `the request asked for system-exclusive: ${JSON.stringify(asked.options)}`);
    },
  },

  unsupported: {
    title: "unsupported: with no requestMIDIAccess the control says so from the start, and Refresh says so",
    fixture: "clean",
    standIn: { supported: false },
    async run(probe) {
      await expectFixture(probe, "clean", 1);
      const button = await probe.pressUntil("Tab", "Refresh MIDI inputs, button");
      probe.check(plain(button.current).includes(UNSUPPORTED), `Refresh reads ${button.current}`);
      const pressed = await probe.press("Enter", "Enter on Refresh MIDI inputs");
      probe.expectWrites(pressed, [UNSUPPORTED], "Refresh");
    },
  },

  refused: {
    title: "refused: the sentence; a second Refresh asks again and says the same",
    fixture: "clean",
    async run(probe) {
      await start(probe, { answer: "refuse" });
      await refreshAndHear(probe, REFUSED);
      const again = await refreshAndHear(probe, REFUSED);
      probe.check(again.filter((write) => write === REFUSED).length === 1, `the second Refresh wrote ${JSON.stringify(again)}`);
      const requests = await midi(probe, () => window.midiEvilMidi.requests);
      probe.check(requests === 2, `two Refreshes asked ${requests} times`);
    },
  },

  asking: {
    title: "asking: left unanswered, the sentence; a second Refresh says it again and asks nothing; the page answers keys; answered with no input, the list is said within a second with nothing pressed",
    fixture: "clean",
    async run(probe) {
      await start(probe, { answer: "hold" });
      const first = await refresh(probe);
      probe.expectWrites(first, [WAITING], "the first Refresh");
      const second = await probe.press("Enter", "Enter on Refresh MIDI inputs again");
      probe.expectWrites(second, [WAITING], "the second Refresh");
      const requests = await midi(probe, () => window.midiEvilMidi.requests);
      probe.check(requests === 1, `two Refreshes while asking asked ${requests} times`);
      await probe.pressUntil("Alt+PageDown", "Song,");
      const transport = await readTransport(probe, "I, while the browser has not answered");
      probe.check(transport.playing === "stopped", `the page did not answer I: ${transport.text}`);
      const answeredAt = Date.now();
      await midi(probe, () => window.midiEvilMidi.answerRequests("grant"));
      await waitForWrite(probe, NONE_FOUND, ANSWER_MILLISECONDS, "the answer");
      probe.log(`    the answer was said ${Date.now() - answeredAt} ms after the browser gave it`);
    },
  },

  "granted-with-two-inputs": {
    title: "granted with two inputs: the list holds both by name; choosing one is announced when it opens, and only it listens",
    fixture: "clean",
    async run(probe) {
      await start(probe, { inputs: [KEYS, PADS] });
      await refreshAndHear(probe, sentence.inputs(2));
      await probe.pressUntil("Tab", "MIDI input port, combo box");
      await probe.press("Enter", "Enter on the MIDI input port");
      const seen = [];
      for (let count = 0; count < 4; count += 1) seen.push(plain((await probe.press("Tab")).current));
      for (const input of [KEYS, PADS]) {
        probe.check(seen.some((text) => text.startsWith(listed(input))), `the open list does not hold ${input.name}: ${JSON.stringify(seen)}`);
      }
      const escaped = await probe.press("Escape", "Escape, the list closed");
      probe.check(plain(escaped.current).startsWith("MIDI input port, combo box, MIDI input: off"), `after Escape the current element says ${escaped.current}, not the closed list`);
      await probe.expectFocus("MIDI input port, combo box");
      await chooseAndHearIt(probe, PADS);
      const listening = await midi(probe, ([keys, pads]) => [window.midiEvilMidi.listening(keys), window.midiEvilMidi.listening(pads)], [KEYS.id, PADS.id]);
      probe.check(!listening[0] && listening[1], `listening, keys and pads: ${JSON.stringify(listening)}`);
    },
  },

  "a-port-that-will-not-open": {
    title: "a port that will not open: its sentence, and nothing is chosen",
    fixture: "clean",
    async run(probe) {
      await start(probe, { inputs: [{ ...KEYS, opening: "fail" }] });
      await refreshAndHear(probe, sentence.inputs(1));
      const chosen = await choose(probe, listed(KEYS));
      const writes = await waitForWrite(probe, "Could not open the MIDI input: ", ANSWER_MILLISECONDS, "the failed opening", chosen.writes);
      probe.check(!writes.some((write) => write.startsWith("Recording MIDI from")), `a port that failed was said to record: ${JSON.stringify(writes)}`);
      const after = await probe.read();
      probe.check(plain(after.current).startsWith("MIDI input port, combo box, MIDI input: off"), `after the failure the port list reads ${after.current}`);
      probe.check((await listenerLog(probe, KEYS)).length === 0, "a listener was set on a port that failed to open");
    },
  },

  "an-opening-whose-device-left": {
    title: "an opening that resolves with its device gone, the port reading disconnected: the port is said to be gone, once, nothing is chosen and no listener is set; when the device is back it is listed again, and chosen again it is said to record and a note sent after is in the take",
    fixture: "clean",
    async run(probe) {
      await start(probe, { inputs: [{ ...KEYS, opening: "pending" }] });
      await refreshAndHear(probe, sentence.inputs(1));
      const chosen = await choose(probe, listed(KEYS));
      const meanwhile = [...(await waitForWrite(probe, GONE, ANSWER_MILLISECONDS, "the device leaving", chosen.writes)), ...(await writesFor(probe, 1000))];
      probe.check(meanwhile.filter((write) => write.includes(GONE)).length === 1, `the port going was not said once: ${JSON.stringify(meanwhile)}`);
      probe.check(!meanwhile.some((write) => write.includes("Recording MIDI from")), `a port whose device left was said to record: ${JSON.stringify(meanwhile)}`);
      probe.check((await listenerLog(probe, KEYS)).length === 0, "a port whose device left was given a listener");
      await midi(probe, (id) => window.midiEvilMidi.makeOpen(id), KEYS.id);
      await waitForWrite(probe, sentence.inputs(1), ANSWER_MILLISECONDS, "the device coming back");
      probe.check(!(await midi(probe, (id) => window.midiEvilMidi.listening(id), KEYS.id)), "a port nobody chose again has a listener");
      await chooseAndHearIt(probe, KEYS);
      await record(probe);
      await expectANoteInTheTake(probe, KEYS, "the port chosen again");
    },
  },

  "an-opening-that-resolves-pending-while-listed": {
    title: "an opening that resolves with the port still pending while it reads connected is not said to record; when the port then opens it is, and a note sent after is in the take",
    fixture: "clean",
    run: anOpeningThatResolvesPending,
  },

  "an-opening-answered-after-off": {
    title: "an opening answered after Off was chosen changes nothing and sets no listener",
    fixture: "clean",
    async run(probe) {
      await start(probe, { inputs: [{ ...KEYS, opening: "hold" }] });
      await refreshAndHear(probe, sentence.inputs(1));
      await choose(probe, listed(KEYS));
      await choose(probe, "Off, toggle button");
      await midi(probe, (id) => window.midiEvilMidi.answerOpening(id, "open"), KEYS.id);
      const writes = await writesFor(probe, 1000);
      probe.check(writes.length === 0, `an answer for a choice that ended wrote ${JSON.stringify(writes)}`);
      probe.check((await listenerLog(probe, KEYS)).length === 0, "an answer for a choice that ended set a listener");
    },
  },

  "off-then-a-message": {
    title: "Off, then a message: after Off, and after another port is chosen, the first port has no listener; it sends, and the page goes on answering keys and logs nothing",
    fixture: "clean",
    async run(probe) {
      const since = Date.now();
      await start(probe, { inputs: [KEYS, PADS] });
      await refreshAndHear(probe, sentence.inputs(2));
      await chooseAndHearIt(probe, KEYS);
      await choose(probe, "Off, toggle button");
      probe.check(!(await midi(probe, (id) => window.midiEvilMidi.listening(id), KEYS.id)), "after Off the first port still has a listener");
      await sendNote(probe, KEYS, 60);
      await chooseAndHearIt(probe, KEYS);
      await chooseAndHearIt(probe, PADS);
      probe.check(!(await midi(probe, (id) => window.midiEvilMidi.listening(id), KEYS.id)), "after another port was chosen the first still has a listener");
      await sendNote(probe, KEYS, 61);
      const sentToNobody = await midi(probe, () => window.midiEvilMidi.sentToNobody);
      probe.check(sentToNobody === 2, `${sentToNobody} of the two messages reached no listener`);
      await probe.pressUntil("Alt+PageDown", "Song,");
      const transport = await readTransport(probe, "I, after the messages");
      probe.check(transport.playing === "stopped", `the page did not answer I: ${transport.text}`);
      const lines = logged(probe, since);
      probe.check(lines.length === 0, `the page logged ${JSON.stringify(lines.map((line) => line.text.slice(0, 200)))}`);
    },
  },

  "the-same-port-again-while-it-opens": {
    title: "the same port again while it opens: A, Off, A, then both answers, in either order: one listener, and one note sent is one note in the take",
    fixture: "clean",
    deadlineSeconds: 120,
    async run(probe) {
      for (const order of [[0, 1], [1, 0]]) {
        if (order[0] === 1) await probe.open(probe.url);
        await start(probe, { inputs: [{ ...KEYS, opening: "hold" }] });
        await refreshAndHear(probe, sentence.inputs(1));
        await choose(probe, listed(KEYS));
        await choose(probe, "Off, toggle button");
        await choose(probe, listed(KEYS));
        const held = await midi(probe, (id) => window.midiEvilMidi.heldOpenings(id), KEYS.id);
        probe.check(held === 2, `${held} openings asked for, not two`);
        // Each answer is of the opening at that place among those still waiting.
        for (const [step, which] of order.entries()) {
          await midi(probe, ([id, place]) => window.midiEvilMidi.answerOpening(id, "open", place), [KEYS.id, step === 0 ? which : 0]);
          await writesFor(probe, 300);
        }
        const log = await listenerLog(probe, KEYS);
        probe.check(log.length === 1 && log[0].set, `answered in the order ${order}, the listeners set and taken off: ${JSON.stringify(log)}`);
        await record(probe);
        await expectANoteInTheTake(probe, KEYS, `answered in the order ${order}`);
      }
    },
  },

  "refresh-during-a-take": {
    title: "Refresh during a take: the browser is asked nothing, and the take goes on with one listener",
    fixture: "clean",
    async run(probe) {
      await start(probe, { inputs: [KEYS] });
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      await record(probe);
      const pressed = await refresh(probe, "Enter on Refresh MIDI inputs, during the take");
      probe.expectWrites(pressed, [sentence.inputs(1)], "Refresh during the take");
      const asked = await midi(probe, (id) => ({ requests: window.midiEvilMidi.requests, opens: window.midiEvilMidi.opens.length, log: window.midiEvilMidi.listenerLog.filter((entry) => entry.id === id) }), KEYS.id);
      probe.check(asked.requests === 1 && asked.opens === 1, `Refresh during the take asked again: ${JSON.stringify(asked)}`);
      probe.check(asked.log.length === 1 && asked.log[0].set, `the listeners set and taken off: ${JSON.stringify(asked.log)}`);
      await expectANoteInTheTake(probe, KEYS, "Refresh during the take");
    },
  },

  "a-take": {
    title: "a take: the input chosen, Record, two notes a second apart, a bend and a controller, Stop take; the roll reads two notes about a second apart, the first within a tenth of a second of the transport's position when it was sent, and the take is one undo entry",
    fixture: "clean",
    deadlineSeconds: 90,
    async run(probe) {
      await start(probe, { inputs: [KEYS] });
      // Unquantized, so where a note lands is where it was played; two bars repeated, so the
      // second note cannot come round to the start again.
      const quantize = await probe.pressUntil("Shift+Tab", "Quantize recording to 1/16");
      if (!plain(quantize.current).includes("not checked")) await probe.press("Space", "Space, quantize off");
      await setTransportBox(probe, "Loop end bar", "3");
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      const recording = await record(probe);
      probe.check(recording.writes.map(plain).some((write) => write.includes(TAKE_WAITS)), `Record wrote ${JSON.stringify(recording.writes)}`);
      probe.check(recording.begun.some((write) => write.includes(RECORDING_STARTED)), `the take began saying ${JSON.stringify(recording.begun)}`);
      await probe.pressUntil("Alt+PageDown", "Song,");
      // The moment the transport crosses into its next beat is a position known to within one
      // read; the note is sent then.
      let previous = await transportNow(probe);
      let current = previous;
      const until = Date.now() + 5000;
      while (current.beat === previous.beat && current.bar === previous.bar && Date.now() < until) {
        previous = current;
        current = await transportNow(probe);
      }
      probe.check(current.playing === "recording", `the transport reads ${current.text}`);
      await sendNote(probe, KEYS, 72);
      const sentAt = Date.now();
      probe.log(`    the first note was sent as the transport read ${current.text}, ${current.seconds} s`);
      await wait(200);
      await sendNote(probe, KEYS, 72, false);
      await midi(probe, (id) => {
        window.midiEvilMidi.send(id, [0xe0, 0, 0x50]);
        window.midiEvilMidi.send(id, [0xb0, 1, 90]);
      }, KEYS.id);
      await wait(Math.max(0, 1000 - (Date.now() - sentAt)));
      await sendNote(probe, KEYS, 76);
      await wait(200);
      await sendNote(probe, KEYS, 76, false);
      await wait(100);
      const said = await stopTake(probe);
      probe.check(said.some((write) => write.includes(sentence.recorded(2, 2))), `Stop take said ${JSON.stringify(said)}, not that the take is two notes and two controller events`);
      const notes = await notesInTheRoll(probe);
      const first = notes.find((note) => note.pitch === "C 5");
      const second = notes.find((note) => note.pitch === "E 5");
      if (probe.check(Boolean(first && second), `the roll does not hold the two notes sent: ${JSON.stringify(notes)}`)) {
        const off = secondsOf(first) - current.seconds;
        probe.log(`    the first note is ${(off * 1000).toFixed(0)} ms after the beat it was sent on; the second ${(secondsOf(second) - secondsOf(first)).toFixed(3)} s after the first`);
        probe.check(off >= -0.02 && off <= 0.1, `the first note is ${(off * 1000).toFixed(0)} ms from where the transport read when it was sent`);
        const apart = secondsOf(second) - secondsOf(first);
        probe.check(apart >= 0.85 && apart <= 1.15, `the two notes are ${apart.toFixed(3)} s apart, not about a second`);
      }
      const undone = await probe.press("Control+z", "Control+Z, the take undone");
      probe.check(undone.writes.length === 1, `Undo wrote ${JSON.stringify(undone.writes)}`);
      const left = await notesInTheRoll(probe);
      probe.check(left.length === 1 && left[0].pitch === "C 4", `one undo left ${JSON.stringify(left)}, not the fixture's one note`);
    },
  },

  "record-over-the-limit": {
    title: "Record over the limit: the take goes on, the independent clock's sentence is said with the reason, nothing is heard, the transport button reads Stop, and Space ends the take with the note sent in it",
    fixture: "chords-over-the-limit",
    async run(probe) {
      await start(probe, { project: "chords-over-the-limit", tracks: 4, inputs: [KEYS] });
      await setTransportBox(probe, "Loop end bar", "249");
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      const startedAt = await probe.page.evaluate(() => performance.now());
      const pressed = await record(probe);
      probe.expectWrites(pressed, [`${WITHOUT_PREVIEW}${TOO_MUCH}`], "Record over the limit");
      await probe.pressUntil("Alt+PageDown", "Song,");
      const transport = await readTransport(probe, "I, during the take");
      probe.check(transport.playing === "recording", `during the take the transport reads ${transport.text}`);
      await expectSilence(probe, startedAt, "Record over the limit");
      // A take with no preview is still the transport running: its button is Stop, and Space
      // ends the take.
      const button = await probe.pressUntil("Tab", "Stop, button");
      probe.check(plain(button.current).startsWith("Stop, button"), `during the take the transport button reads ${button.current}`);
      await probe.pressUntil("Alt+PageDown", "Song,");
      await sendNote(probe, KEYS, 72);
      await wait(250);
      await sendNote(probe, KEYS, 72, false);
      await wait(100);
      const ended = await probe.press("Space", "Space, to end the take");
      probe.check(ended.writes.map(plain).some((write) => write.includes(sentence.recorded(1, 0))), `Space during the take wrote ${JSON.stringify(ended.writes)}, not that the take ended with its note`);
      const stopped = await readTransport(probe, "I, after Space");
      probe.check(stopped.playing === "stopped", `after Space the transport reads ${stopped.text}`);
    },
  },

  "record-with-a-context-that-never-starts": {
    title: "Record with a context that never starts: within four seconds the independent clock's sentence is said with the reason, the take goes on, and a note sent is in it",
    fixture: "clean",
    async run(probe) {
      await midi(probe, () => window.midiEvilAudio.holdSuspended());
      await start(probe, { inputs: [KEYS] });
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      const pressed = await record(probe);
      await waitForWrite(probe, `${WITHOUT_PREVIEW}${NOT_RUNNING}`, 4500, "a context that never starts", pressed.begun);
      const seconds = (Date.now() - pressed.pressedAt) / 1000;
      probe.log(`    the sentence was said within ${seconds.toFixed(1)} s of Record`);
      probe.check(seconds <= 4.5, `the sentence took ${seconds.toFixed(1)} s, more than four`);
      await probe.pressUntil("Alt+PageDown", "Song,");
      const transport = await readTransport(probe, "I, the take going on");
      probe.check(transport.playing === "recording", `the transport reads ${transport.text}`);
      await expectANoteInTheTake(probe, KEYS, "a context that never starts");
    },
  },

  "record-with-a-constructor-that-throws": {
    title: "Record with a constructor that throws: the independent clock's sentence is said with the reason, the take goes on, and a note sent is in it",
    fixture: "clean",
    async run(probe) {
      await midi(probe, () => {
        window.midiEvilAudio.constructorThrows = true;
      });
      await start(probe, { inputs: [KEYS] });
      await refreshAndHear(probe, sentence.inputs(1));
      await chooseAndHearIt(probe, KEYS);
      const pressed = await record(probe);
      await waitForWrite(probe, `${WITHOUT_PREVIEW}the browser made no audio context: `, 2000, "a constructor that throws", pressed.begun);
      await probe.pressUntil("Alt+PageDown", "Song,");
      const transport = await readTransport(probe, "I, the take going on");
      probe.check(transport.playing === "recording", `the transport reads ${transport.text}`);
      await expectANoteInTheTake(probe, KEYS, "a constructor that throws");
    },
  },

  "r20-undo-during-a-take": {
    title: "R-20 in the browser: a take started with the cursor on a note, and Undo during it: the take ends and the cursor keeps its note",
    fixture: "bach",
    async run(probe) {
      await expectFixture(probe, "bach-invention-02", 2);
      await probe.press("Enter", "Enter, into the roll");
      await probe.press("ArrowRight");
      const cursor = await probe.press("ArrowRight");
      probe.check(plain(cursor.current).startsWith("Piano roll, B 4, bar 1 beat 1.75"), `the cursor is on ${cursor.current}`);
      await probe.pressUntil("Shift+Tab", "Record, toggle button", 150);
      await probe.press("Enter", "Enter on Record");
      await probe.pressUntil("Alt+PageDown", "Piano roll");
      const recording = await readTransport(probe, "I, the take started");
      probe.check(recording.playing === "recording", `after Record the transport reads ${recording.text}`);
      const undone = await probe.press("Control+z", "Control+Z during the take");
      probe.check(plain(undone.current).startsWith("Piano roll, B 4, bar 1 beat 1.75"), `after Undo the roll reads ${undone.current}`);
      const stopped = await readTransport(probe, "I, after Undo");
      probe.check(stopped.playing === "stopped", `after Undo the transport reads ${stopped.text}`);
    },
  },

  "the-list-changing-around-the-chosen-port": {
    title: "the list changing around the chosen port: the first of two removed while the second is chosen, one added ahead of it, one of the same name — each said, and the chosen one goes on recording with its one listener",
    fixture: "clean",
    async run(probe) {
      await start(probe, { inputs: [KEYS, PADS] });
      await refreshAndHear(probe, sentence.inputs(2));
      await chooseAndHearIt(probe, PADS);
      await midi(probe, (id) => window.midiEvilMidi.removeInput(id), KEYS.id);
      await waitForWrite(probe, sentence.inputs(1), ANSWER_MILLISECONDS, "the first removed");
      await midi(probe, () => window.midiEvilMidi.addInput("stand-in-drums", "Stand-in Drums", { ahead: true }));
      await waitForWrite(probe, sentence.inputs(2), ANSWER_MILLISECONDS, "one added ahead");
      await midi(probe, ([id, name]) => window.midiEvilMidi.addInput(id, name), ["stand-in-pads-twin", PADS.name]);
      const twin = await waitForWrite(probe, sentence.inputs(3), ANSWER_MILLISECONDS, "one of the same name");
      probe.check(!twin.some((write) => write.includes(GONE)), `the chosen port was said to go: ${JSON.stringify(twin)}`);
      const log = await listenerLog(probe, PADS);
      probe.check(log.length === 1 && log[0].set, `the chosen port's listeners set and taken off: ${JSON.stringify(log)}`);
      const port = await probe.pressUntil("Tab", "MIDI input port, combo box");
      probe.check(plain(port.current).includes(PADS.name), `the port list reads ${port.current}`);
      await record(probe);
      await midi(probe, (id) => window.midiEvilMidi.send(id, [0x90, 40, 100]), "stand-in-pads-twin");
      await expectANoteInTheTake(probe, PADS, "the list changed around it");
    },
  },

  "the-chosen-port-removed-with-a-note-held": {
    title: "the chosen port removed with a note held, taken out of the browser's list or kept in it reading disconnected: said once, its listener taken off, and after Stop take the note has its end, where the take stopped",
    fixture: "clean",
    deadlineSeconds: 120,
    async run(probe) {
      for (const kept of [false, true]) {
        const how = kept ? "kept in the list, disconnected" : "taken out of the list";
        if (kept) await probe.open(probe.url);
        await start(probe, { inputs: [KEYS, PADS] });
        // Four bars repeated, so the note held is not cut where the section comes round.
        await setTransportBox(probe, "Loop end bar", "5");
        await refreshAndHear(probe, sentence.inputs(2));
        await chooseAndHearIt(probe, KEYS);
        await record(probe);
        await sendNote(probe, KEYS, 72);
        await wait(300);
        await midi(probe, ([id, keep]) => window.midiEvilMidi.removeInput(id, { kept: keep }), [KEYS.id, kept]);
        const writes = await writesFor(probe, 1500);
        const gone = writes.filter((write) => write.includes(GONE)).length;
        probe.check(gone === 1, `${how}: the port going was said ${gone} times: ${JSON.stringify(writes)}`);
        const log = await listenerLog(probe, KEYS);
        probe.check(log.length === 2 && log[0].set && !log[1].set, `${how}: the listeners set and taken off: ${JSON.stringify(log)}`);
        const port = await probe.pressUntil("Tab", "MIDI input port, combo box");
        probe.check(plain(port.current).includes(GONE), `${how}: the port list reads ${port.current}, not that the port went`);
        const said = await stopTake(probe);
        probe.check(said.some((write) => write.includes(sentence.recorded(1, 0))), `${how}: Stop take said ${JSON.stringify(said)}`);
        const notes = await notesInTheRoll(probe);
        const held = notes.find((note) => note.pitch === "C 5");
        // Held for seconds, so its end is where the take stopped, or where the section came round
        // before it did — not a sixteenth, which is all a note with no end at all would be given.
        probe.check(Boolean(held) && held.beats >= 3, `${how}: the held note was not given its end where the take stopped: ${JSON.stringify(notes)}`);
      }
    },
  },

  "through-the-machines-midi-through-port": {
    title: "a real port: the machine's MIDI Through, asked for with the browser's own MIDI, chosen, a note sent into it by the probe looped back into a take",
    fixture: "clean",
    standIn: false,
    realPort: true,
    ...LIMITS_ON_A_PORT,
    async run(probe) {
      await expectFixture(probe, "clean", 1);
      await probe.pressUntil("Tab", "Refresh MIDI inputs, button");
      // Again, seconds before the page asks: the browser's own subscriptions come after.
      if (!midiThroughIsClear(probe.log, probe.ToolingFailure)) {
        throw new probe.ToolingFailure("the machine's MIDI Through port went while the row ran");
      }
      const pressed = await probe.press("Enter", "Enter on Refresh MIDI inputs");
      const writes = await waitForWrite(probe, "MIDI inputs: ", 5000, "the browser's answer", pressed.writes);
      probe.log(`    the browser answered: ${JSON.stringify(writes)}`);
      const chosen = await choose(probe, "Midi Through");
      const opened = await waitForWrite(probe, "Recording MIDI from Midi Through", 5000, "the port opening", chosen.writes);
      probe.log(`    ${JSON.stringify(opened)}`);
      await record(probe);
      // The probe's own access, beside the page's: a note into MIDI Through's output, which the
      // kernel loops back to its input and to nothing else.
      const sent = await probe.page.evaluate(async () => {
        const access = await navigator.requestMIDIAccess({ sysex: false });
        const output = [...access.outputs.values()].find((port) => port.name.includes("Midi Through"));
        if (!output) return "no MIDI Through output";
        output.send([0x90, 72, 100]);
        await new Promise((resolve) => setTimeout(resolve, 250));
        output.send([0x80, 72, 0]);
        await new Promise((resolve) => setTimeout(resolve, 150));
        return output.name;
      });
      probe.log(`    sent through ${sent}`);
      const said = await stopTake(probe);
      probe.check(said.some((write) => write.includes(sentence.recorded(1, 0))), `Stop take said ${JSON.stringify(said)}, not that the take holds the note looped back`);
    },
  },
};

// Whether the machine's MIDI Through port is there with nothing subscribed to it, so that what
// the real-port row sends reaches the browser's own input and nothing of the person's. Read from
// the kernel's own table of sequencer clients, without opening anything. Returns false when the
// machine has no MIDI Through port at all, which leaves the row unrun; anything subscribed to
// it, or a table that cannot be read, refuses the row as the tooling's failure.
// `table` is the kernel's table as text, read from /proc unless given.
export function midiThroughIsClear(log, ToolingFailure, table = sequencerTable(ToolingFailure)) {
  const clients = table.split(/\n(?=Client\s+\d+ :)/);
  const through = clients.find((client) => /^Client\s+\d+ : "Midi Through"/.test(client));
  if (!through) return false;
  if (/Connecting To|Connected From/.test(through)) {
    throw new ToolingFailure(`the real-port row is refused, not failed: something of the machine's is subscribed to MIDI Through, so a note sent into it would not loop back to the browser alone:\n${through.trim()}`);
  }
  log("    the machine's MIDI Through port is there, and nothing is subscribed to it");
  return true;
}

// A machine with no sequencer at all has no table, and so no MIDI Through port: an empty table.
function sequencerTable(ToolingFailure) {
  try {
    return readFileSync("/proc/asound/seq/clients", "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return "";
    throw new ToolingFailure(`the real-port row is refused, not failed: the kernel's sequencer table could not be read (${error.message})`);
  }
}
